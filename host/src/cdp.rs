//! Mesin server: satu Chromium headless per akun, dikendalikan lewat DevTools Protocol
//! di loopback. Profil tiap akun terpisah, jadi sesi login cukup sekali di server dan
//! semua klien melihat keadaan yang sama lewat screencast.

use crate::{
    api::now_ms,
    engine::{Chat, Engine, EngineError, GroupSideChat, Message},
    net::{self, Exit, NetError, Routes, Tunnel},
    relay::Relay,
    view::{Event, Input, View},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use muse_core::{
    alert::{Alert, Line, Watch},
    backup::SavedCookie,
    model::{Quota, Task},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    process::{Child, Command},
    sync::{broadcast, mpsc, oneshot, watch, OwnedSemaphorePermit, Semaphore},
    time,
};

const HOME: &str = "https://muse.ai/";
/// Batas profil Chrome aktif di server (RAM terbatas).
const MAX_OPEN: usize = 2;
const MAX_VIEWS: usize = 2;
const SETTLE_MS: i64 = 12_000;
const ASK_LIMIT: Duration = Duration::from_secs(8 * 60);
const NO_REACTION: Duration = Duration::from_secs(45);

const ALLOWED: [&str; 7] = [
    "muse.ai",
    "agent.meta.ai",
    "meta.com",
    "facebook.com",
    "instagram.com",
    "accounts.google.com",
    "appleid.apple.com",
];

fn allowed(url: &url::Url) -> bool {
    let Some(host) = url.host_str() else { return url.as_str() == "about:blank" };
    url.scheme() == "https"
        && ALLOWED.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

fn allowed_str(text: &str) -> bool {
    text == "about:blank" || url::Url::parse(text).is_ok_and(|u| allowed(&u))
}

fn debug(message: &str) {
    if std::env::var_os("MW_DEBUG").is_some() {
        eprintln!("[mw-debug] {message}");
    }
}

fn on_muse_url(text: &str) -> bool {
    url::Url::parse(text).is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("muse.ai"))
}

// ---------- Klien WebSocket minimal untuk CDP di loopback ----------

enum OutFrame {
    Text(String),
    Pong(Vec<u8>),
}

struct Cdp {
    out: mpsc::Sender<OutFrame>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    events: broadcast::Sender<(Option<String>, String, Value)>,
    next: AtomicU64,
}

impl Cdp {
    async fn connect(ws_url: &str) -> Result<Arc<Self>, String> {
        let url = url::Url::parse(ws_url).map_err(|e| e.to_string())?;
        let host = url.host_str().ok_or("host CDP kosong")?;
        let port = url.port().ok_or("port CDP kosong")?;
        let mut stream = TcpStream::connect((host, port)).await.map_err(|e| e.to_string())?;
        let mut key = [0u8; 16];
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
        let path = if url.path().is_empty() { "/" } else { url.path() };
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            STANDARD.encode(key)
        );
        stream.write_all(request.as_bytes()).await.map_err(|e| e.to_string())?;
        // Baca kepala balasan sampai baris kosong; sisa byte adalah awal frame.
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read_exact(&mut byte).await.is_err() || head.len() > 8192 {
                return Err("jabat tangan CDP gagal".into());
            }
            head.push(byte[0]);
        }
        if !head.starts_with(b"HTTP/1.1 101") {
            return Err("CDP menolak WebSocket".into());
        }
        let (mut read, mut write) = stream.into_split();
        let (out, mut out_rx) = mpsc::channel::<OutFrame>(256);
        tokio::spawn(async move {
            while let Some(frame) = out_rx.recv().await {
                let (opcode, payload) = match &frame {
                    OutFrame::Text(text) => (0x1u8, text.as_bytes()),
                    OutFrame::Pong(data) => (0xA, data.as_slice()),
                };
                let mut mask = [0u8; 4];
                if getrandom::fill(&mut mask).is_err() {
                    break;
                }
                let mut head = vec![0x80 | opcode];
                match payload.len() {
                    n if n < 126 => head.push(0x80 | n as u8),
                    n if n <= 0xFFFF => {
                        head.push(0x80 | 126);
                        head.extend((n as u16).to_be_bytes());
                    }
                    n => {
                        head.push(0x80 | 127);
                        head.extend((n as u64).to_be_bytes());
                    }
                }
                head.extend(mask);
                let masked: Vec<u8> = payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]).collect();
                if write.write_all(&head).await.is_err() || write.write_all(&masked).await.is_err() {
                    break;
                }
            }
        });
        let cdp = Arc::new(Self {
            out,
            pending: Mutex::default(),
            events: broadcast::channel(8192).0,
            next: AtomicU64::new(1),
        });
        let reader = cdp.clone();
        tokio::spawn(async move {
            let mut message: Vec<u8> = Vec::new();
            loop {
                let mut head = [0u8; 2];
                if read.read_exact(&mut head).await.is_err() {
                    break;
                }
                let fin = head[0] & 0x80 != 0;
                let opcode = head[0] & 0x0F;
                let masked = head[1] & 0x80 != 0;
                let mut len = (head[1] & 0x7F) as u64;
                if len == 126 {
                    let mut b = [0u8; 2];
                    if read.read_exact(&mut b).await.is_err() {
                        break;
                    }
                    len = u16::from_be_bytes(b) as u64;
                } else if len == 127 {
                    let mut b = [0u8; 8];
                    if read.read_exact(&mut b).await.is_err() {
                        break;
                    }
                    len = u64::from_be_bytes(b);
                }
                if len > 64 * 1024 * 1024 {
                    break;
                }
                let mut mask = [0u8; 4];
                if masked && read.read_exact(&mut mask).await.is_err() {
                    break;
                }
                let mut payload = vec![0u8; len as usize];
                if read.read_exact(&mut payload).await.is_err() {
                    break;
                }
                if masked {
                    for (i, b) in payload.iter_mut().enumerate() {
                        *b ^= mask[i % 4];
                    }
                }
                match opcode {
                    0x9 => {
                        let _ = reader.out.try_send(OutFrame::Pong(payload));
                    }
                    0x8 => break,
                    0x1 | 0x2 | 0x0 => {
                        message.extend(payload);
                        if fin {
                            let text = String::from_utf8_lossy(&message).into_owned();
                            message.clear();
                            reader.dispatch(&text);
                        }
                    }
                    _ => {}
                }
            }
            // Semua penunggu diberi tahu sambungan putus.
            let pending: Vec<_> = reader.pending.lock().unwrap().drain().collect();
            for (_, tx) in pending {
                let _ = tx.send(Err("CDP putus".into()));
            }
        });
        Ok(cdp)
    }

    fn dispatch(&self, text: &str) {
        let Ok(value) = serde_json::from_str::<Value>(text) else { return };
        if let Some(id) = value["id"].as_u64() {
            if let Some(tx) = self.pending.lock().unwrap().remove(&id) {
                let result = match value.get("error") {
                    Some(error) => Err(error["message"].as_str().unwrap_or("galat CDP").to_string()),
                    None => Ok(value["result"].clone()),
                };
                let _ = tx.send(result);
            }
        } else if let Some(method) = value["method"].as_str() {
            let session = value["sessionId"].as_str().map(str::to_string);
            let _ = self.events.send((session, method.to_string(), value["params"].clone()));
        }
    }

    async fn call(&self, session: Option<&str>, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        if self.out.send(OutFrame::Text(message.to_string())).await.is_err() {
            self.pending.lock().unwrap().remove(&id);
            return Err("CDP putus".into());
        }
        match time::timeout(Duration::from_secs(15), rx).await {
            Ok(Ok(result)) => result,
            _ => {
                self.pending.lock().unwrap().remove(&id);
                Err(format!("{method}: waktu habis"))
            }
        }
    }

    /// Perintah tanpa menunggu hasil (masukan pengguna, ack frame). Dikirim lewat antrean
    /// keluar yang sama agar urutannya terjaga: stopScreencast tidak boleh tiba setelah start.
    fn fire(&self, session: &str, method: &str, params: Value) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let message = json!({ "id": id, "method": method, "params": params, "sessionId": session });
        let _ = self.out.try_send(OutFrame::Text(message.to_string()));
    }
}

// ---------- Satu Chromium per akun ----------

#[derive(Clone)]
struct Frame {
    session: i64,
    jpeg: Vec<u8>,
}

struct Page {
    session: String,
    target: String,
}

struct BrowserState {
    cdp: Arc<Cdp>,
    page: Mutex<Page>,
    main_target: Mutex<String>,
    notes: broadcast::Sender<Event>,
    main_frame: Mutex<String>,
    /// Screencast sedang diminta penonton; dimulai ulang tiap halaman berpindah,
    /// karena cast yang mulai di about:blank mati saat navigasi.
    cast_active: std::sync::atomic::AtomicBool,
    frames: watch::Sender<Option<Frame>>,
    url: watch::Sender<String>,
}

impl BrowserState {
    fn session(&self) -> String {
        self.page.lock().unwrap().session.clone()
    }
    fn url(&self) -> String {
        self.url.borrow().clone()
    }
    fn on_muse(&self) -> bool {
        on_muse_url(&self.url())
    }
    async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let session = self.session();
        self.cdp.call(Some(&session), method, params).await
    }
    fn fire(&self, method: &str, params: Value) {
        self.cdp.fire(&self.session(), method, params);
    }
    async fn navigate(&self, url: &str) -> Result<(), EngineError> {
        self.call("Page.navigate", json!({ "url": url })).await.map_err(|_| EngineError::Timeout)?;
        Ok(())
    }
}

/// Skrip awal halaman: timer latar (seperti host Windows) + jembatan clipboard salin.
fn init_script() -> String {
    format!(
        "{}\n(() => {{ if (window.__mwClipHook) return; window.__mwClipHook = true;\n\
         document.addEventListener('copy', () => {{ const t = document.getSelection()?.toString();\n\
         if (t) window.__mwClip = t; }}, true); }})();",
        include_str!("scripts/background.js")
    )
}

async fn setup_page(state: &Arc<BrowserState>, session: &str) {
    let cdp = &state.cdp;
    let _ = cdp.call(Some(session), "Page.enable", json!({})).await;
    let _ = cdp.call(Some(session), "Runtime.enable", json!({})).await;
    // Network.enable sengaja tidak di sini: kejadiannya membanjiri saluran CDP.
    // Hanya dokumen utama yang disaring; aset Muse dari CDN tetap lewat.
    let _ = cdp
        .call(
            Some(session),
            "Fetch.enable",
            json!({ "patterns": [{ "urlPattern": "*", "resourceType": "Document", "requestStage": "Request" }] }),
        )
        .await;
    let _ = cdp
        .call(Some(session), "Page.addScriptToEvaluateOnNewDocument", json!({ "source": init_script() }))
        .await;
    let _ = cdp.call(Some(session), "Emulation.setFocusEmulationEnabled", json!({ "enabled": true })).await;
    if let Ok(tree) = cdp.call(Some(session), "Page.getFrameTree", json!({})).await {
        if let Some(id) = tree["frameTree"]["frame"]["id"].as_str() {
            *state.main_frame.lock().unwrap() = id.to_string();
        }
    }
}

/// Menangani kejadian CDP: frame, perpindahan halaman, popup login, tautan keluar.
fn watch_events(state: Arc<BrowserState>) {
    let mut events = state.cdp.events.subscribe();
    tokio::spawn(async move {
        loop {
            let (session, method, params) = match events.recv().await {
                Ok(event) => event,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            };
            match method.as_str() {
                "Page.screencastFrame" => {
                    if session.as_deref() != Some(state.session().as_str()) {
                        continue;
                    }
                    if let (Some(id), Some(data)) = (params["sessionId"].as_i64(), params["data"].as_str()) {
                        if let Ok(jpeg) = STANDARD.decode(data) {
                            state.frames.send_replace(Some(Frame { session: id, jpeg }));
                        }
                    }
                }
                "Page.frameNavigated" => {
                    debug(&format!(
                        "frameNavigated sesi cocok={}",
                        session.as_deref() == Some(state.session().as_str())
                    ));
                    if session.as_deref() != Some(state.session().as_str()) {
                        continue;
                    }
                    let frame = &params["frame"];
                    if frame.get("parentId").is_none() {
                        if let Some(id) = frame["id"].as_str() {
                            *state.main_frame.lock().unwrap() = id.to_string();
                        }
                        if let Some(url) = frame["url"].as_str() {
                            state.url.send_replace(url.to_string());
                        }
                        if state.cast_active.load(Ordering::Relaxed) {
                            state.fire(
                                "Page.startScreencast",
                                json!({ "format": "jpeg", "quality": QUALITY_STILL, "everyNthFrame": 1 }),
                            );
                        }
                    }
                }
                "Fetch.requestPaused" => {
                    let state = state.clone();
                    tokio::spawn(async move {
                        let request_id = params["requestId"].clone();
                        let url = params["request"]["url"].as_str().unwrap_or_default().to_string();
                        let session = session.as_deref();
                        // Dokumen iframe (pixel, embed) bukan perpindahan halaman utama.
                        let main = state.main_frame.lock().unwrap().clone();
                        let subframe =
                            !main.is_empty() && params["frameId"].as_str().is_some_and(|id| id != main);
                        if subframe || allowed_str(&url) {
                            let _ = state
                                .cdp
                                .call(session, "Fetch.continueRequest", json!({ "requestId": request_id }))
                                .await;
                        } else {
                            // Hanya host yang dicatat; alamat lengkap bisa memuat token login.
                            eprintln!(
                                "perpindahan halaman ditolak: {}",
                                url::Url::parse(&url)
                                    .ok()
                                    .and_then(|u| u.host_str().map(str::to_string))
                                    .unwrap_or_else(|| "tanpa host".into())
                            );
                            let _ = state
                                .cdp
                                .call(
                                    session,
                                    "Fetch.failRequest",
                                    json!({ "requestId": request_id, "errorReason": "BlockedByClient" }),
                                )
                                .await;
                            let _ = state.notes.send(Event::Link(url));
                        }
                    });
                }
                "Target.targetCreated" => {
                    let info = &params["targetInfo"];
                    // Hanya popup yang dibuka halaman (login); halaman prerender/speculation
                    // yang dibuat Chrome sendiri tidak boleh mengambil alih tampilan.
                    if info["type"] != "page" || info.get("openerId").is_none() {
                        continue;
                    }
                    let target = info["targetId"].as_str().unwrap_or_default().to_string();
                    if target.is_empty() || target == state.page.lock().unwrap().target {
                        continue;
                    }
                    let url = info["url"].as_str().unwrap_or_default().to_string();
                    let state = state.clone();
                    tokio::spawn(async move {
                        if !url.is_empty() && url != "about:blank" && !allowed_str(&url) {
                            let _ = state
                                .cdp
                                .call(None, "Target.closeTarget", json!({ "targetId": target }))
                                .await;
                            let _ = state.notes.send(Event::Link(url));
                            return;
                        }
                        // Popup login Muse: jadikan halaman aktif agar ikut disiarkan.
                        let Ok(attached) = state
                            .cdp
                            .call(
                                None,
                                "Target.attachToTarget",
                                json!({ "targetId": target, "flatten": true }),
                            )
                            .await
                        else {
                            return;
                        };
                        let Some(session) = attached["sessionId"].as_str().map(str::to_string) else {
                            return;
                        };
                        setup_page(&state, &session).await;
                        debug(&format!(
                            "popup diambil alih: {}",
                            url.split('/').take(3).collect::<Vec<_>>().join("/")
                        ));
                        *state.page.lock().unwrap() = Page { session, target };
                        if !url.is_empty() {
                            state.url.send_replace(url);
                        }
                        let _ = state.notes.send(Event::Popup);
                    });
                }
                "Target.targetDestroyed" => {
                    let target = params["targetId"].as_str().unwrap_or_default().to_string();
                    if target != state.page.lock().unwrap().target {
                        continue;
                    }
                    // Popup ditutup: kembali ke halaman utama akun.
                    let main = state.main_target.lock().unwrap().clone();
                    if main.is_empty() || main == target {
                        state.url.send_replace("about:blank".into());
                        continue;
                    }
                    let state = state.clone();
                    tokio::spawn(async move {
                        if let Ok(attached) = state
                            .cdp
                            .call(None, "Target.attachToTarget", json!({ "targetId": main, "flatten": true }))
                            .await
                        {
                            if let Some(session) = attached["sessionId"].as_str().map(str::to_string) {
                                setup_page(&state, &session).await;
                                *state.page.lock().unwrap() = Page { session, target: main };
                                let _ = state.notes.send(Event::Popup);
                            }
                        }
                    });
                }
                _ => {}
            }
        }
    });
}

pub struct Browser {
    state: Arc<BrowserState>,
    child: Mutex<Option<Child>>,
    frames: watch::Receiver<Option<Frame>>,
}

impl Browser {
    fn alive(&self) -> bool {
        self.child.lock().unwrap().as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }
    async fn close(&self) {
        let _ = time::timeout(Duration::from_secs(3), self.state.cdp.call(None, "Browser.close", json!({})))
            .await;
        let child = self.child.lock().unwrap().take();
        if let Some(mut child) = child {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

#[derive(Default)]
struct Slot {
    opened_ms: i64,
    last_used_ms: i64,
    busy: usize,
    viewer: u64,
    viewers: usize,
    read_ms: i64,
    group: Option<String>,
    asking: bool,
    anchor: Option<Message>,
    approval: bool,
    moving: Arc<tokio::sync::Mutex<()>>,
    watch: Watch,
    browser: Option<Arc<Browser>>,
    relay: Option<Relay>,
}

impl Slot {
    fn seen(&self) -> bool {
        self.viewers > 0 || now_ms() - self.read_ms < 6_000
    }
}

#[derive(Clone, Default)]
struct Slots(Arc<Mutex<HashMap<String, Slot>>>);

impl Slots {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Slot>> {
        self.0.lock().unwrap_or_else(|err| {
            eprintln!("Kunci daftar browser dipulihkan setelah tugas gagal");
            self.0.clear_poison();
            err.into_inner()
        })
    }
}

#[derive(Clone)]
struct WindowSlot {
    slots: Slots,
    id: String,
    moving: Arc<tokio::sync::Mutex<()>>,
}

impl WindowSlot {
    fn with<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> Option<R> {
        self.slots.lock().get_mut(&self.id).filter(|s| Arc::ptr_eq(&s.moving, &self.moving)).map(f)
    }
    fn mark(&self, undo: fn(&mut Slot)) -> Mark {
        Mark { window: self.clone(), undo }
    }
}

pub struct Mark {
    window: WindowSlot,
    undo: fn(&mut Slot),
}

impl Drop for Mark {
    fn drop(&mut self) {
        self.window.with(self.undo);
    }
}

pub struct Lease {
    window: WindowSlot,
    browser: Arc<Browser>,
    settles_at_ms: i64,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.window.with(|slot| {
            slot.busy = slot.busy.saturating_sub(1);
            slot.last_used_ms = now_ms();
        });
    }
}

#[derive(Default)]
struct Routing {
    on: bool,
    own: HashMap<String, Arc<Tunnel>>,
    direct: HashSet<String>,
}

/// Mesin Chromium headless untuk host server.
pub struct CdpEngine {
    profiles: PathBuf,
    chrome: PathBuf,
    slots: Slots,
    views: Arc<Semaphore>,
    opening: tokio::sync::Mutex<()>,
    tunnel: Arc<Tunnel>,
    network: Mutex<Routing>,
}

impl CdpEngine {
    pub fn new(profiles: PathBuf, chrome: PathBuf) -> Self {
        let tunnel = Arc::new(Tunnel::new(profiles.with_file_name("vpn"), "wireproxy".into()));
        Self {
            profiles,
            chrome,
            slots: Slots::default(),
            views: Arc::new(Semaphore::new(MAX_VIEWS)),
            opening: tokio::sync::Mutex::default(),
            tunnel,
            network: Mutex::default(),
        }
    }

    async fn lease(&self, id: &str) -> Result<Lease, EngineError> {
        for _ in 0..120 {
            if let Some(lease) = self.try_lease(id).await? {
                return Ok(lease);
            }
            time::sleep(Duration::from_millis(250)).await;
        }
        Err(EngineError::Timeout)
    }

    async fn personal(&self, id: &str, start_first: bool) -> Result<Lease, EngineError> {
        let mut lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        let leave = lease.window.with(|s| !s.asking && s.group.is_some()).ok_or(EngineError::Timeout)?;
        if leave && lease.browser.state.on_muse() {
            ready(&lease).await?;
            self.go_home(&lease, start_first).await?;
            lease.settles_at_ms = now_ms() + SETTLE_MS;
        }
        Ok(lease)
    }

    async fn in_group(&self, id: &str, group: &str) -> Result<Lease, EngineError> {
        if !self.slots.lock().contains_key(id) {
            return Err(EngineError::GroupClosed);
        }
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        let (asking, open, anchor) = lease
            .window
            .with(|s| (s.asking, s.group.as_deref() == Some(group), s.anchor.clone()))
            .ok_or(EngineError::Timeout)?;
        match (asking, open) {
            (true, true) => Ok(lease),
            (true, false) => Err(EngineError::InGroup),
            (false, false) => Err(EngineError::GroupClosed),
            (false, true) => {
                ready(&lease).await?;
                let chat = read_now(&lease.browser).await?;
                if anchor.is_some_and(|a| same_chat(&chat, &a)) {
                    Ok(lease)
                } else {
                    Err(EngineError::GroupClosed)
                }
            }
        }
    }

    async fn go_home(&self, lease: &Lease, start_first: bool) -> Result<(), EngineError> {
        switch_chat(&lease.browser, if start_first { "open" } else { "main" }).await?;
        time::sleep(Duration::from_secs(1)).await;
        lease
            .window
            .with(|s| {
                s.opened_ms = now_ms();
                s.group = None;
            })
            .ok_or(EngineError::Timeout)
    }

    fn asking(&self, id: &str) -> bool {
        self.slots.lock().get(id).is_some_and(|s| s.asking)
    }

    /// Browser untuk pekerjaan grup: menunggu akun bebas dari grup lain sampai `end`.
    async fn group_lease(&self, id: &str, end: time::Instant) -> Result<Lease, EngineError> {
        loop {
            if !self.asking(id) {
                if let Some(lease) = self.try_lease(id).await? {
                    return Ok(lease);
                }
            }
            if time::Instant::now() > end {
                return Err(EngineError::Timeout);
            }
            time::sleep(Duration::from_secs(1)).await;
        }
    }

    async fn try_lease(&self, id: &str) -> Result<Option<Lease>, EngineError> {
        let _opening = self.opening.lock().await;
        let vpn = match self.route(id).await {
            Ok(vpn) => vpn,
            Err(code) => {
                self.close(id).await?;
                return Err(EngineError::Network(code));
            }
        };
        // Browser yang mati sendiri dibuka ulang.
        let dead = self.slots.lock().get(id).is_some_and(|s| s.browser.as_ref().is_none_or(|b| !b.alive()));
        if dead {
            self.close(id).await?;
        }
        if !self.slots.lock().contains_key(id) {
            if self.slots.lock().len() >= MAX_OPEN {
                let Some(old) = self.idle_to_close() else { return Ok(None) };
                self.close(&old).await?;
            }
            let relay = if self.has_vpn() {
                Some(Relay::start(vpn.clone()).await.map_err(|_| EngineError::Timeout)?)
            } else {
                None
            };
            let proxy = relay.as_ref().map(Relay::proxy);
            let browser = self.launch(id, proxy.as_deref()).await?;
            self.slots.lock().insert(
                id.into(),
                Slot {
                    opened_ms: now_ms(),
                    group: Some(String::new()),
                    browser: Some(browser),
                    relay,
                    ..Default::default()
                },
            );
        }
        let mut slots = self.slots.lock();
        let slot = slots.get_mut(id).ok_or(EngineError::Timeout)?;
        if let Some(relay) = &slot.relay {
            relay.switch(vpn);
        }
        slot.busy += 1;
        slot.last_used_ms = now_ms();
        let browser = slot.browser.clone().ok_or(EngineError::Timeout)?;
        let settles_at_ms = slot.opened_ms + SETTLE_MS;
        let window = WindowSlot { slots: self.slots.clone(), id: id.into(), moving: slot.moving.clone() };
        Ok(Some(Lease { window, browser, settles_at_ms }))
    }

    fn idle_to_close(&self) -> Option<String> {
        let slots = self.slots.lock();
        slots
            .iter()
            .filter(|(_, s)| s.busy == 0 && s.viewers == 0 && !s.asking)
            .min_by_key(|(_, s)| s.last_used_ms)
            .map(|(id, _)| id.clone())
    }

    fn tunnel_of(&self, id: &str) -> Option<Arc<Tunnel>> {
        let network = self.network.lock().unwrap();
        if network.direct.contains(id) {
            return None;
        }
        network.own.get(id).cloned().or_else(|| network.on.then(|| self.tunnel.clone()))
    }

    fn has_vpn(&self) -> bool {
        let network = self.network.lock().unwrap();
        network.on || !network.own.is_empty()
    }

    async fn route(&self, id: &str) -> Result<Option<String>, NetError> {
        match self.tunnel_of(id) {
            Some(tunnel) => tunnel.ensure().await.map(Some),
            None => Ok(None),
        }
    }

    async fn reroute(&self, id: &str) {
        let blocked = {
            let slots = self.slots.lock();
            slots.get(id).and_then(|s| s.relay.as_ref()).map(Relay::block).is_some()
        };
        if blocked {
            if let Ok(vpn) = self.route(id).await {
                let browser = {
                    let mut slots = self.slots.lock();
                    match slots.get_mut(id) {
                        Some(slot) => {
                            if let Some(relay) = &slot.relay {
                                relay.switch(vpn);
                            }
                            slot.opened_ms = now_ms();
                            slot.group = Some(String::new());
                            slot.anchor = None;
                            slot.browser.clone()
                        }
                        None => None,
                    }
                };
                if let Some(browser) = browser {
                    if browser.state.navigate(HOME).await.is_ok() {
                        return;
                    }
                }
            }
        }
        let _ = self.close(id).await;
    }

    async fn close(&self, id: &str) -> Result<(), EngineError> {
        let slot = self.slots.lock().remove(id);
        if let Some(browser) = slot.and_then(|s| s.browser) {
            browser.close().await;
        }
        Ok(())
    }

    async fn launch(&self, id: &str, proxy: Option<&str>) -> Result<Arc<Browser>, EngineError> {
        let profile = self.profiles.join(id);
        fs::create_dir_all(&profile).map_err(|_| EngineError::Timeout)?;
        let _ = fs::set_permissions(&profile, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_file(profile.join("DevToolsActivePort"));
        let mut command = Command::new(&self.chrome);
        command
            .args([
                "--headless=new",
                "--disable-gpu",
                "--disable-dev-shm-usage",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--mute-audio",
                "--password-store=basic",
                "--remote-debugging-address=127.0.0.1",
                "--remote-debugging-port=0",
                "--window-size=1280,900",
                "--autoplay-policy=no-user-gesture-required",
                "--disable-features=Translate,MediaRouter",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if std::env::var_os("MW_CHROME_NO_SANDBOX").is_some() {
            command.arg("--no-sandbox");
        }
        if let Some(proxy) = proxy {
            command.args(net::chromium_proxy_args(proxy));
        }
        command.arg("about:blank");
        let child = command.spawn().map_err(|e| {
            eprintln!("gagal menjalankan Chromium: {e}");
            EngineError::Timeout
        })?;
        // Port CDP dipilih Chromium dan ditulis di profil; hanya loopback yang mendengarkan.
        let port_file = profile.join("DevToolsActivePort");
        let mut ws_url = None;
        for _ in 0..100 {
            if let Ok(text) = fs::read_to_string(&port_file) {
                let mut lines = text.lines();
                if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
                    ws_url = Some(format!("ws://127.0.0.1:{port}{path}"));
                    break;
                }
            }
            time::sleep(Duration::from_millis(100)).await;
        }
        let Some(ws_url) = ws_url else {
            let mut child = child;
            let _ = child.kill().await;
            return Err(EngineError::Timeout);
        };
        let cdp = Cdp::connect(&ws_url).await.map_err(|e| {
            eprintln!("CDP tidak tersambung: {e}");
            EngineError::Timeout
        })?;
        let targets =
            cdp.call(None, "Target.getTargets", json!({})).await.map_err(|_| EngineError::Timeout)?;
        let target = targets["targetInfos"]
            .as_array()
            .and_then(|list| list.iter().find(|t| t["type"] == "page"))
            .and_then(|t| t["targetId"].as_str().map(str::to_string))
            .ok_or(EngineError::Timeout)?;
        let attached = cdp
            .call(None, "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))
            .await
            .map_err(|_| EngineError::Timeout)?;
        let session = attached["sessionId"].as_str().map(str::to_string).ok_or(EngineError::Timeout)?;
        let (frames_tx, frames) = watch::channel(None);
        let (url_tx, _) = watch::channel("about:blank".to_string());
        let state = Arc::new(BrowserState {
            cdp: cdp.clone(),
            page: Mutex::new(Page { session: session.clone(), target: target.clone() }),
            main_target: Mutex::new(target),
            notes: broadcast::channel(16).0,
            main_frame: Mutex::default(),
            cast_active: std::sync::atomic::AtomicBool::new(false),
            frames: frames_tx,
            url: url_tx,
        });
        setup_page(&state, &session).await;
        let _ = cdp.call(None, "Target.setDiscoverTargets", json!({ "discover": true })).await;
        watch_events(state.clone());
        state.navigate(HOME).await?;
        debug("browser akun terbuka");
        Ok(Arc::new(Browser { state, child: Mutex::new(Some(child)), frames }))
    }
}

// ---------- Skrip halaman (sama dengan host Windows) ----------

/// Menjalankan skrip yang mengembalikan string JSON.
pub async fn eval(browser: &Browser, js: &str) -> Result<Value, String> {
    let result = browser
        .state
        .call("Runtime.evaluate", json!({ "expression": js, "returnByValue": true, "awaitPromise": true }))
        .await?;
    if result.get("exceptionDetails").is_some() {
        return Err("skrip halaman gagal".into());
    }
    let text = result["result"]["value"].as_str().ok_or("hasil bukan string")?;
    serde_json::from_str(text).map_err(|e| e.to_string())
}

async fn ready(lease: &Lease) -> Result<Value, EngineError> {
    let browser = &lease.browser;
    for _ in 0..40 {
        {
            if let Ok(chat) = eval(browser, &read_chat(80)).await {
                let empty = chat["messages"].as_array().is_none_or(Vec::is_empty);
                if chat["ok"] == true && !(empty && now_ms() < lease.settles_at_ms) {
                    return Ok(chat);
                }
                if chat["loggedIn"] == false {
                    return Err(EngineError::NeedsLogin);
                }
                if chat["emptyStart"] == true && now_ms() >= lease.settles_at_ms {
                    return match read_quota(browser).await?["loggedIn"].as_bool() {
                        Some(true) => Ok(json!({ "ok": true, "messages": [] })),
                        Some(false) => Err(EngineError::NeedsLogin),
                        None => Err(EngineError::PageChanged),
                    };
                }
            }
        }
        time::sleep(Duration::from_millis(500)).await;
    }
    if !browser.state.on_muse() {
        return Err(away(browser));
    }
    let check = read_quota(browser).await?;
    Err(if check["loggedIn"] == false { EngineError::NeedsLogin } else { EngineError::PageChanged })
}

fn away(browser: &Browser) -> EngineError {
    if allowed_str(&browser.state.url()) {
        EngineError::NeedsLogin
    } else {
        EngineError::Timeout
    }
}

async fn read_quota(browser: &Browser) -> Result<Value, EngineError> {
    for _ in 0..60 {
        if browser.state.on_muse() {
            if let Ok(value) = eval(browser, include_str!("scripts/quota.js")).await {
                if value["pending"] == false {
                    return Ok(value);
                }
            }
        }
        time::sleep(Duration::from_millis(500)).await;
    }
    Err(if browser.state.on_muse() { EngineError::Timeout } else { away(browser) })
}

async fn switch_chat(browser: &Browser, action: &str) -> Result<(), EngineError> {
    act(browser, &include_str!("scripts/main_chat.js").replace("__ACTION__", action)).await
}

async fn act(browser: &Browser, js: &str) -> Result<(), EngineError> {
    let mut last = String::new();
    let mut attempts = 25;
    let mut loading = 40;
    while attempts > 0 {
        attempts -= 1;
        match eval(browser, js).await {
            Ok(v) if v["ok"] == true => return Ok(()),
            Ok(v) => {
                if v["loading"] == true && loading > 0 {
                    loading -= 1;
                    attempts += 1;
                }
                last = v["error"].to_string();
            }
            Err(e) => last = e,
        }
        time::sleep(Duration::from_millis(300)).await;
    }
    eprintln!("aksi halaman Muse gagal: {last}");
    Err(EngineError::PageChanged)
}

fn read_chat(limit: usize) -> String {
    include_str!("scripts/read_chat.js").replace("__LIMIT__", &limit.to_string())
}

async fn fill(browser: &Browser, text: &str, append: bool) -> Result<(), EngineError> {
    let js = include_str!("scripts/send.js").replace("__APPEND__", &append.to_string());
    act(browser, &js.replace("__TEXT__", &Value::from(text).to_string())).await
}

async fn submit(browser: &Browser, text: &str) -> Result<(), EngineError> {
    fill(browser, text, false).await?;
    act(browser, include_str!("scripts/submit.js")).await
}

async fn read_now(browser: &Browser) -> Result<Chat, EngineError> {
    if !browser.state.on_muse() {
        return Err(EngineError::NeedsLogin);
    }
    let chat = eval(browser, &read_chat(80)).await.map_err(|_| EngineError::Timeout)?;
    if chat["ok"] == true {
        Ok(to_chat(&chat))
    } else {
        Err(EngineError::PageChanged)
    }
}

fn same_chat(chat: &Chat, anchor: &Message) -> bool {
    chat.messages
        .iter()
        .any(|m| (!m.id.is_empty() && m.id == anchor.id) || (m.role == anchor.role && m.text == anchor.text))
}

async fn empty_chat(browser: &Browser) -> Result<(), EngineError> {
    for _ in 0..20 {
        time::sleep(Duration::from_millis(500)).await;
        if read_now(browser).await.is_ok_and(|c| c.messages.is_empty()) {
            time::sleep(Duration::from_secs(2)).await;
            return Ok(());
        }
    }
    Err(EngineError::PageChanged)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawQuota {
    plan_label: String,
    plan_value: String,
    plan_used_percent: Option<u8>,
    reset_text: Option<String>,
    extra_value: Option<String>,
    extra_used_percent: Option<u8>,
}

fn to_quota(value: Value, now_ms: i64) -> Option<Quota> {
    let raw: RawQuota = serde_json::from_value(value).ok()?;
    Some(Quota {
        plan_label: raw.plan_label,
        plan_value: raw.plan_value,
        plan_used_percent: raw.plan_used_percent,
        reset_text: raw.reset_text,
        extra_value: raw.extra_value,
        extra_used_percent: raw.extra_used_percent,
        updated_at_ms: now_ms,
    })
}

fn to_chat(value: &Value) -> Chat {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let messages = value["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    Chat {
        working: value["working"] == true,
        pending_approval: value["pendingApproval"] == true,
        messages: messages
            .iter()
            .map(|m| Message { id: text(&m["id"]), role: text(&m["role"]), text: text(&m["text"]) })
            .collect(),
    }
}

// ---------- Screencast ----------

const PROBE: &str = r#"JSON.stringify({
  href: location.href,
  login: Boolean(document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')),
  editing: Boolean(document.activeElement?.matches('input, textarea, [contenteditable="true"], [role="textbox"]')),
  clip: window.__mwClip || '',
})"#;

async fn uncover(browser: Arc<Browser>) {
    let mut found = false;
    for _ in 0..10 {
        time::sleep(Duration::from_millis(500)).await;
        if !browser.state.on_muse() {
            continue;
        }
        match eval(&browser, include_str!("scripts/status_panel.js")).await {
            Ok(state) if state["open"] == true => found = true,
            Ok(_) if found => return,
            _ => {}
        }
    }
}

/// Kualitas diam tinggi; saat penonton bergerak turun sebentar agar latensi rendah.
const QUALITY_STILL: u8 = 85;
const QUALITY_MOVING: u8 = 60;
const FRAME_GAP: Duration = Duration::from_millis(33);

pub struct CdpView<L> {
    browser: Arc<Browser>,
    frames: watch::Receiver<Option<Frame>>,
    events: mpsc::Receiver<Event>,
    shown: Option<(i64, time::Instant)>,
    active: Box<dyn Fn() -> bool + Send + Sync>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
    width: u32,
    size: (u32, u32, f64),
    moving_until: time::Instant,
    last_frame: time::Instant,
    quality: u8,
    uncover: Option<tokio::task::JoinHandle<()>>,
    activity: Option<tokio::task::JoinHandle<()>>,
    feedback: mpsc::Sender<Event>,
    _lease: L,
}

impl<L: Send + 'static> CdpView<L> {
    fn start(
        browser: Arc<Browser>,
        active: Box<dyn Fn() -> bool + Send + Sync>,
        admin: bool,
        lease: L,
    ) -> Result<Self, EngineError> {
        let mut frames = browser.frames.clone();
        frames.mark_unchanged();
        let (tx, events) = mpsc::channel(16);
        let feedback = tx.clone();
        let mut notes = browser.state.notes.subscribe();
        let relay = tx.clone();
        let forward = tokio::spawn(async move {
            while let Ok(note) = notes.recv().await {
                if relay.send(note).await.is_err() {
                    break;
                }
            }
        });
        // Halaman login hanya disiarkan ke admin; penonton lain berhenti dengan perlu_login.
        let page = browser.clone();
        let watch_task = tokio::spawn(async move {
            let mut editing = false;
            let mut clip = String::new();
            loop {
                if !page.alive() {
                    let _ = tx.send(Event::End("putus")).await;
                    break;
                }
                // location.href dibaca langsung: kejadian frameNavigated bisa hilang
                // saat saluran CDP banjir, dan probe tidak boleh bergantung padanya.
                match eval(&page, PROBE).await {
                    Ok(state) => {
                        if let Some(href) = state["href"].as_str() {
                            page.state.url.send_replace(href.to_string());
                        }
                        if !page.state.on_muse() || (state["login"] == true && !admin) {
                            if !admin {
                                let _ = tx.send(Event::End("perlu_login")).await;
                                break;
                            }
                        } else {
                            if editing != (state["editing"] == true) {
                                editing = !editing;
                                let _ = tx.send(Event::Editing(editing)).await;
                            }
                            let copied = state["clip"].as_str().unwrap_or_default();
                            if !copied.is_empty() && copied != clip {
                                clip = copied.to_string();
                                let _ = tx.send(Event::Clipboard(clip.clone())).await;
                            }
                        }
                    }
                    Err(e) if !page.state.on_muse() && !admin => {
                        debug(&format!("probe eval gagal: {e}"));
                        let _ = tx.send(Event::End("perlu_login")).await;
                        break;
                    }
                    Err(e) => debug(&format!("probe eval gagal: {e}")),
                }
                time::sleep(Duration::from_millis(700)).await;
            }
        });
        browser.state.cast_active.store(true, Ordering::Relaxed);
        browser.state.fire("Page.enable", json!({}));
        browser.state.fire("Emulation.setFocusEmulationEnabled", json!({ "enabled": true }));
        browser.state.fire("Page.stopScreencast", json!({}));
        browser.state.fire(
            "Page.startScreencast",
            json!({ "format": "jpeg", "quality": QUALITY_STILL, "everyNthFrame": 1 }),
        );
        Ok(Self {
            browser,
            frames,
            events,
            shown: None,
            active,
            tasks: vec![forward, watch_task],
            width: 0,
            size: (1280, 900, 1.0),
            moving_until: time::Instant::now(),
            last_frame: time::Instant::now(),
            quality: QUALITY_STILL,
            uncover: None,
            activity: None,
            feedback,
            _lease: lease,
        })
    }

    fn restart_cast(&self, quality: u8) {
        let (w, h, dpr) = self.size;
        self.browser.state.fire("Page.stopScreencast", json!({}));
        self.browser.state.fire(
            "Page.startScreencast",
            json!({
                "format": "jpeg", "quality": quality, "everyNthFrame": 1,
                "maxWidth": (w as f64 * dpr) as u32, "maxHeight": (h as f64 * dpr) as u32,
            }),
        );
    }
}

impl<L: Send + 'static> View for CdpView<L> {
    async fn next(&mut self) -> Event {
        loop {
            if !(self.active)() {
                return Event::End("dipindah");
            }
            if self.last_frame.elapsed() > Duration::from_secs(3) {
                self.last_frame = time::Instant::now();
                self.restart_cast(self.quality);
            }
            // Kembali ke kualitas tinggi setelah gerakan berhenti.
            if self.quality != QUALITY_STILL && time::Instant::now() >= self.moving_until {
                self.quality = QUALITY_STILL;
                self.restart_cast(QUALITY_STILL);
            }
            tokio::select! {
                biased;
                event = self.events.recv() => return event.unwrap_or(Event::End("putus")),
                changed = self.frames.changed() => {
                    if changed.is_err() {
                        return Event::End("putus");
                    }
                    if let Some(frame) = self.frames.borrow_and_update().clone() {
                        self.last_frame = time::Instant::now();
                        self.shown = Some((frame.session, time::Instant::now() + FRAME_GAP));
                        return Event::Frame(frame.jpeg);
                    }
                }
                () = time::sleep_until(self.shown.map_or_else(time::Instant::now, |s| s.1)), if self.shown.is_some() => {
                    if let Some((session, _)) = self.shown.take() {
                        self.browser.state.fire("Page.screencastFrameAck", json!({ "sessionId": session }));
                    }
                }
                () = time::sleep(Duration::from_millis(250)) => {}
            }
        }
    }

    fn input(&mut self, input: Input) {
        if !(self.active)() || self.tasks.iter().any(|t| t.is_finished()) {
            return;
        }
        if let Input::NetworkActivity = input {
            if self.activity.as_ref().is_some_and(|task| !task.is_finished()) {
                return;
            }
            if let Some(task) = self.uncover.take() {
                task.abort();
            }
            let browser = self.browser.clone();
            let feedback = self.feedback.clone();
            self.activity = Some(tokio::spawn(async move {
                let mut found = false;
                for attempt in 0..12 {
                    if !browser.state.on_muse() {
                        break;
                    }
                    let js = include_str!("scripts/network_activity.js")
                        .replace("__OPEN_PANEL__", if attempt == 0 { "true" } else { "false" });
                    let Ok(state) = eval(&browser, &js).await else { break };
                    match state["status"].as_str() {
                        Some("selected" | "open") => {
                            found = true;
                            break;
                        }
                        Some("waiting") => time::sleep(Duration::from_millis(300)).await,
                        _ => break,
                    }
                }
                let _ = feedback.send(Event::NetworkActivity(found)).await;
            }));
            return;
        }
        match &input {
            Input::Size { w, h, dpr } => {
                self.size = (*w, *h, if dpr.is_finite() { dpr.clamp(1.0, 2.0) } else { 1.0 });
                if self.width != *w && self.activity.is_none() {
                    self.width = *w;
                    if let Some(task) = self.uncover.take() {
                        task.abort();
                    }
                    self.uncover = Some(tokio::spawn(uncover(self.browser.clone())));
                }
                for (method, params) in input.commands() {
                    self.browser.state.fire(method, params);
                }
                self.restart_cast(self.quality);
                return;
            }
            Input::Mouse { .. } | Input::Wheel { .. } => {
                self.moving_until = time::Instant::now() + Duration::from_millis(900);
                if self.quality != QUALITY_MOVING {
                    self.quality = QUALITY_MOVING;
                    self.restart_cast(QUALITY_MOVING);
                }
            }
            _ => {}
        }
        for (method, params) in input.commands() {
            self.browser.state.fire(method, params);
        }
    }
}

impl<L> Drop for CdpView<L> {
    fn drop(&mut self) {
        for task in [self.uncover.take(), self.activity.take()].into_iter().flatten() {
            task.abort();
        }
        for task in &self.tasks {
            task.abort();
        }
        if (self.active)() {
            self.browser.state.cast_active.store(false, Ordering::Relaxed);
            self.browser.state.fire("Page.stopScreencast", json!({}));
            self.browser.state.fire("Emulation.clearDeviceMetricsOverride", json!({}));
        }
    }
}

// ---------- Engine ----------

#[derive(Debug, Clone, Default)]
struct CurrentChat {
    known: bool,
    is_main: bool,
    /// Judul obrolan sampingan yang terbuka, untuk diagnosis; keputusan hanya memakai `is_main`.
    #[allow(dead_code)]
    title: String,
}

/// Obrolan yang sedang terbuka. Panel dibuka bila perlu; belum diketahui berarti `known` salah
/// dan `is_main` benar, sehingga pemanggil menolak mengirim (fail-closed).
async fn current_chat(browser: &Browser) -> CurrentChat {
    current_chat_tries(browser, 16).await
}

async fn current_chat_tries(browser: &Browser, tries: usize) -> CurrentChat {
    for _ in 0..tries {
        if browser.state.on_muse() {
            if let Ok(v) = eval(browser, include_str!("scripts/current_chat.js")).await {
                if v["known"] == true {
                    return CurrentChat {
                        known: true,
                        is_main: v["isMain"] == true,
                        title: v["title"].as_str().unwrap_or_default().into(),
                    };
                }
            }
        }
        time::sleep(Duration::from_millis(400)).await;
    }
    CurrentChat { known: false, is_main: true, title: String::new() }
}

/// Terbukti berada di obrolan sampingan, bukan obrolan utama.
async fn is_side_chat(browser: &Browser) -> bool {
    let current = current_chat(browser).await;
    current.known && !current.is_main
}

/// Gerbang terakhir sebelum pesan grup dikirim.
async fn require_side_chat(browser: &Browser) -> Result<(), EngineError> {
    if is_side_chat(browser).await {
        Ok(())
    } else {
        Err(EngineError::MainChat)
    }
}

/// Judul obrolan sampingan grup: satu baris persis nama grup.
fn group_title(title: &str) -> String {
    let title = title.lines().next().unwrap_or_default().trim();
    if title.is_empty() {
        "Grup".into()
    } else {
        title.chars().take(60).collect()
    }
}

/// Halaman yang sedang menjawab/dilihat memakai rAF latar cepat; sisanya lambat agar ringan.
/// Batas waktunya membuat tanda ini kedaluwarsa sendiri bila pemulihan terlewat.
async fn set_raf_fast(browser: &Browser, fast: bool) {
    let js = if fast {
        "window.__mwFastUntil = Date.now() + 600000; '{}'"
    } else {
        "window.__mwFastUntil = 0; '{}'"
    };
    let _ = eval(browser, js).await;
}

/// Membuka ulang obrolan sampingan lama lewat pencarian panel dan memastikan tempatnya benar.
/// Dengan `exact`, hanya baris berjudul persis `query` yang diklik (judul = nama grup).
/// Salah klik dicoba ke baris hasil berikutnya; mendarat di obrolan utama selalu ditolak.
/// Baris berjudul persis yang tunggal boleh diterima tanpa penanda cocok hanya bila pemetaan
/// grup ini sudah ada (`adopt_title`), agar obrolan pribadi bernama sama tidak diambil alih.
async fn reopen_search(
    browser: &Browser,
    query: &str,
    exact: bool,
    anchor: Option<&Message>,
    adopt_title: bool,
) -> bool {
    if query.trim().is_empty() {
        return false;
    }
    let script = |index: i64| {
        include_str!("scripts/reopen_chat.js")
            .replace("__QUERY__", &Value::from(query).to_string())
            .replace("__INDEX__", &index.to_string())
            .replace("__EXACT__", &exact.to_string())
    };
    let mut index = 0i64;
    let mut none = 0;
    for _ in 0..40 {
        let Ok(state) = eval(browser, &script(index)).await else { break };
        match state["state"].as_str() {
            Some("clicked") => {
                let rows = state["rows"].as_i64().unwrap_or(0);
                time::sleep(Duration::from_millis(1500)).await;
                let current = current_chat(browser).await;
                if current.known && !current.is_main {
                    let anchored = match anchor {
                        Some(a) => read_now(browser).await.is_ok_and(|chat| same_chat(&chat, a)),
                        None => false,
                    };
                    // Penanda bisa sudah tergeser keluar dari bacaan terakhir; judul persis
                    // yang tunggal pada pemetaan yang sudah ada cukup membuktikan tempatnya.
                    if anchored || (exact && adopt_title && (rows == 1 || anchor.is_none())) {
                        return true;
                    }
                }
                index += 1;
                if index > 5 {
                    break;
                }
            }
            Some("none" | "exhausted") => {
                none += 1;
                if none >= 3 {
                    break;
                }
                time::sleep(Duration::from_millis(700)).await;
            }
            Some("login") => break,
            _ => time::sleep(Duration::from_millis(500)).await,
        }
    }
    // Pencarian dibersihkan agar pemakaian pribadi tidak terganggu.
    let _ = eval(browser, &script(-1)).await;
    false
}

/// Memastikan obrolan sampingan grup terbuka di halaman ini, atau membuat yang baru berjudul
/// nama grup. Hasilnya `(sudah_ada, penanda_lama)`; penanda lama hanya dikembalikan bila
/// obrolannya terbukti sampingan dan berisi penanda itu. Entri lama yang belum terverifikasi
/// dicoba dibuka lagi lewat judul lalu penanda, tetapi ditolak bila mendarat di obrolan utama;
/// bila penandanya hanya ada di obrolan utama, obrolan sampingan baru dibuat di sini dan
/// pemetaan lama diganti pemanggil setelah pengiriman terverifikasi. Pesan lama tidak dihapus.
async fn ensure_group_chat(
    lease: &Lease,
    group: &str,
    title: &str,
    saved: Option<GroupSideChat>,
    slot_anchor: Option<Message>,
) -> Result<(bool, Option<Message>), EngineError> {
    let title = group_title(title);
    // Judul persis tanpa penanda cocok hanya dipercaya pada pemetaan yang sudah terverifikasi;
    // pemetaan lama harus membuktikan dirinya lewat penanda di obrolan sampingan.
    let adopt_title = saved.as_ref().is_some_and(|s| s.verified_side);
    // Obrolan lama bisa masih berjudul nama grup sebelum diganti nama.
    let saved_title = saved.as_ref().map(|s| group_title(&s.title)).filter(|t| t != &title);
    let anchor = slot_anchor.or_else(|| saved.as_ref().and_then(|s| s.anchor.clone()));
    let mut known = false;
    if let Some(anchor) = &anchor {
        // Isi yang sama di obrolan utama tidak membuktikan apa pun: harus terbukti sampingan.
        known = is_side_chat(&lease.browser).await
            && read_now(&lease.browser).await.is_ok_and(|chat| same_chat(&chat, anchor));
    }
    if !known {
        if let Some(saved_title) = &saved_title {
            known = reopen_search(&lease.browser, saved_title, true, anchor.as_ref(), adopt_title).await;
        }
    }
    if !known {
        known = reopen_search(&lease.browser, &title, true, anchor.as_ref(), adopt_title).await;
    }
    if !known {
        if let Some(anchor) = &anchor {
            // Potongan pertama pesan penanda cukup khas, tanpa mengirim isi penuh ke pencarian.
            let query: String = anchor.text.lines().next().unwrap_or_default().chars().take(60).collect();
            known = reopen_search(&lease.browser, &query, false, Some(anchor), false).await;
        }
    }
    if known {
        lease
            .window
            .with(|s| {
                s.group = Some(group.into());
                s.anchor = anchor.clone();
            })
            .ok_or(EngineError::Timeout)?;
        return Ok((true, anchor));
    }
    // Belum diketahui sampai obrolan barunya benar-benar terbuka dan terbukti sampingan.
    lease.window.with(|s| {
        s.group = Some(String::new());
        s.anchor = None;
    });
    switch_chat(&lease.browser, "new").await?;
    empty_chat(&lease.browser).await?;
    require_side_chat(&lease.browser).await?;
    lease.window.with(|s| s.group = Some(group.into())).ok_or(EngineError::Timeout)?;
    Ok((false, None))
}

/// Mengirim pesan grup setelah gerbang obrolan sampingan diperiksa ulang tepat sebelum kirim.
/// Pesan pertama obrolan baru diawali baris persis nama grup agar judul otomatisnya nama grup.
/// Hasilnya ID pesan sebelum pengiriman, untuk mengenali penanda pesan yang baru terkirim.
async fn submit_group(
    lease: &Lease,
    known: bool,
    title: &str,
    text: &str,
    fresh: &str,
    files: &Value,
) -> Result<Vec<String>, EngineError> {
    require_side_chat(&lease.browser).await?;
    let before: Vec<_> = read_now(&lease.browser).await?.messages.into_iter().map(|m| m.id).collect();
    let title = group_title(title);
    let body = if known {
        text.to_string()
    } else if fresh.lines().next().map(str::trim) == Some(title.as_str()) {
        fresh.to_string()
    } else {
        format!("{title}\n\n{fresh}")
    };
    fill(&lease.browser, &body, false).await?;
    if !files.as_array().is_none_or(Vec::is_empty) {
        act(&lease.browser, &include_str!("scripts/attach.js").replace("__FILES__", &files.to_string()))
            .await?;
        // Muse mengunggah lampiran dulu; tombol kirim yang ditekan terlalu cepat diabaikan.
        time::sleep(Duration::from_secs(6)).await;
    }
    require_side_chat(&lease.browser).await?;
    act(&lease.browser, include_str!("scripts/submit.js")).await?;
    Ok(before)
}

/// Menunggu pesan yang baru terkirim terbaca sebagai penanda, tanpa menunggu jawabannya.
/// Penanda hanya diakui bila halaman masih terbukti di obrolan sampingan.
async fn capture_anchor(lease: &Lease, before: &[String]) -> Result<Option<Message>, EngineError> {
    for _ in 0..24 {
        time::sleep(Duration::from_millis(500)).await;
        let Ok(chat) = read_now(&lease.browser).await else { continue };
        if let Some(asked) = chat.messages.iter().find(|m| m.role == "user" && !before.contains(&m.id)) {
            require_side_chat(&lease.browser).await?;
            let asked = asked.clone();
            lease.window.with(|s| s.anchor = Some(asked.clone()));
            return Ok(Some(asked));
        }
    }
    Ok(None)
}

/// Isi `ask`: memastikan obrolan sampingan grup, mengirim, lalu menunggu jawabannya selesai.
async fn ask_inner(
    lease: &Lease,
    group: &str,
    title: &str,
    text: &str,
    fresh: &str,
    saved: Option<GroupSideChat>,
    end: time::Instant,
) -> Result<(String, Option<Message>), EngineError> {
    let moving = lease.window.moving.clone();
    let moved = moving.lock().await;
    ready(lease).await?;
    let slot_anchor = lease
        .window
        .with(|slot| {
            slot.asking = true;
            slot.anchor.clone().filter(|_| slot.group.as_deref() == Some(group))
        })
        .ok_or(EngineError::Timeout)?;
    let _mark = lease.window.mark(|s| {
        s.asking = false;
        s.approval = false;
    });
    // Penonton bisa saja sudah berpindah obrolan, jadi catatannya dicocokkan dengan halaman.
    // Penanda persisten dipakai bila jendela baru dibuka / aplikasi baru restart.
    let (known, anchor) = ensure_group_chat(lease, group, title, saved, slot_anchor).await?;
    let before = submit_group(lease, known, title, text, fresh, &Value::Null).await?;

    let mut moved = Some(moved);
    let mut asked: Option<Message> = None;
    let (mut reads, mut away) = (0, 0);
    let (mut answer, mut steady) = (String::new(), 0);
    let mut active = time::Instant::now();
    while time::Instant::now() < end {
        time::sleep(Duration::from_millis(1500)).await;
        let Ok(chat) = read_now(&lease.browser).await else { continue };
        reads += 1;
        if asked.is_none() {
            asked = chat.messages.iter().find(|m| m.role == "user" && !before.contains(&m.id)).cloned();
            if asked.is_some() {
                // Pesan yang ternyata mendarat di obrolan utama tidak diakui sebagai penanda grup.
                require_side_chat(&lease.browser).await?;
            }
            lease.window.with(|s| s.anchor = asked.clone().or(s.anchor.take()));
        }
        // Penonton baru boleh masuk setelah pertanyaannya dikenali.
        if asked.is_some() || reads == 10 {
            moved.take();
        }
        // Isi obrolan lain tidak boleh terbaca sebagai jawaban grup.
        if asked.as_ref().is_some_and(|a| !same_chat(&chat, a)) {
            away += 1;
            active = time::Instant::now();
            if away >= 10 && lease.window.with(|s| s.viewers) == Some(0) {
                // Hanya alamat halaman dan jumlah pesan: isi obrolan tidak ikut dicatat.
                let path = url::Url::parse(&lease.browser.state.url())
                    .map(|u| u.path().to_string())
                    .unwrap_or_default();
                eprintln!("obrolan grup berpindah: {path}, {} pesan terbaca", chat.messages.len());
                return Err(EngineError::Moved);
            }
            continue;
        }
        away = 0;
        lease.window.with(|s| s.approval = chat.pending_approval);
        let new: Vec<_> = chat
            .messages
            .iter()
            .filter(|m| m.role != "user" && !before.contains(&m.id))
            .map(|m| m.text.as_str())
            .collect();
        let text = new.join("\n\n");
        if chat.working || chat.pending_approval || text != answer {
            active = time::Instant::now();
        } else if text.is_empty() && active.elapsed() > NO_REACTION {
            // Misalnya saat Muse menandai pesannya "Delivery not confirmed".
            return Err(EngineError::NoReaction);
        }
        let idle = !text.is_empty() && !chat.working && !chat.pending_approval && text == answer;
        steady = if idle { steady + 1 } else { 0 };
        answer = text;
        // Muse kadang mengirim beberapa gelembung dengan jeda singkat.
        if steady == 3 {
            return Ok((answer, asked.clone().or(anchor.clone())));
        }
    }
    Err(EngineError::Timeout)
}

impl Engine for CdpEngine {
    type View = CdpView<(Lease, OwnedSemaphorePermit, Mark)>;

    async fn view(&self, id: &str, group: Option<&str>, admin: bool) -> Result<Self::View, EngineError> {
        debug("view diminta");
        let wait = time::timeout(Duration::from_secs(5), self.views.clone().acquire_owned());
        let turn = wait.await.ok().and_then(Result::ok).ok_or(EngineError::Busy)?;
        let lease = match group {
            Some(group) => self.in_group(id, group).await?,
            // Admin boleh melihat halaman login untuk login sekali di server.
            None if admin => self.lease(id).await?,
            None => self.personal(id, true).await?,
        };
        // Admin yang sedang login tidak perlu menunggu halaman chat siap.
        if !(admin && group.is_none() && !lease.browser.state.on_muse()) {
            match ready(&lease).await {
                Ok(_) => {}
                Err(EngineError::NeedsLogin) if admin && group.is_none() => {}
                Err(e) => return Err(e),
            }
        }
        let viewer = lease
            .window
            .with(|slot| {
                slot.viewer += 1;
                slot.viewers += 1;
                slot.viewer
            })
            .ok_or(EngineError::Timeout)?;
        let window = lease.window.clone();
        let active = move || window.with(|s| s.viewer == viewer).unwrap_or(false);
        let mark = lease.window.mark(|s| s.viewers = s.viewers.saturating_sub(1));
        debug(&format!(
            "view mulai disiarkan, url={} sesi={}",
            lease.browser.state.url(),
            &lease.browser.state.session()[..8.min(lease.browser.state.session().len())]
        ));
        CdpView::start(lease.browser.clone(), Box::new(active), admin, (lease, turn, mark))
    }

    fn approvals(&self, group: &str) -> Vec<String> {
        let slots = self.slots.lock();
        slots
            .iter()
            .filter(|(_, s)| s.approval && s.group.as_deref() == Some(group))
            .map(|(id, _)| id.clone())
            .collect()
    }

    async fn quota(&self, id: &str) -> Result<Quota, EngineError> {
        let lease = self.lease(id).await?;
        for _ in 0..3 {
            let value = read_quota(&lease.browser).await?;
            if value["loggedIn"] == false {
                return Err(EngineError::NeedsLogin);
            }
            if value["ok"] == true {
                return to_quota(value, now_ms()).ok_or(EngineError::PageChanged);
            }
            eprintln!("kuota belum terbaca: {}", value["error"]);
            time::sleep(Duration::from_secs(2)).await;
        }
        Err(EngineError::PageChanged)
    }

    async fn read(&self, id: &str) -> Result<Chat, EngineError> {
        let lease = self.personal(id, true).await?;
        let chat = ready(&lease).await.map(|v| to_chat(&v));
        lease.window.with(|s| s.read_ms = now_ms());
        chat
    }

    async fn send(&self, id: &str, text: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        submit(&lease.browser, text).await
    }

    async fn fill(&self, id: &str, text: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        fill(&lease.browser, text, true).await
    }

    async fn export(&self, id: &str) -> Result<Vec<Message>, EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        let scroll =
            |bottom: bool| include_str!("scripts/earlier.js").replace("__BOTTOM__", &bottom.to_string());
        let read = read_chat(100_000);
        let (mut all, mut still) = (Vec::new(), 0);
        for _ in 0..600 {
            let page = eval(&lease.browser, &read).await.map_err(|_| EngineError::Timeout)?;
            let messages = to_chat(&page).messages;
            still = if messages.len() == all.len() { still + 1 } else { 0 };
            all = messages;
            if still == 10 {
                break;
            }
            act(&lease.browser, &scroll(false)).await?;
            time::sleep(Duration::from_millis(600)).await;
        }
        let _ = act(&lease.browser, &scroll(true)).await;
        Ok(all)
    }

    async fn tasks(&self, id: &str) -> Result<Vec<Task>, EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.lease(id).await?;
        ready(&lease).await?;
        let mut last = String::new();
        for _ in 0..40 {
            match eval(&lease.browser, include_str!("scripts/tasks.js")).await {
                Ok(v) if v["ok"] == true => {
                    return serde_json::from_value(v["tasks"].clone()).map_err(|_| EngineError::PageChanged);
                }
                Ok(v) => last = v["error"].to_string(),
                Err(e) => last = e,
            }
            time::sleep(Duration::from_millis(500)).await;
        }
        eprintln!("tugas terjadwal tidak terbaca: {last}");
        Err(EngineError::PageChanged)
    }

    async fn ask(
        &self,
        id: &str,
        group: &str,
        title: &str,
        text: &str,
        fresh: &str,
        saved: Option<GroupSideChat>,
    ) -> Result<(String, Option<Message>), EngineError> {
        let end = time::Instant::now() + ASK_LIMIT;
        let lease = self.group_lease(id, end).await?;
        set_raf_fast(&lease.browser, true).await;
        let result = ask_inner(&lease, group, title, text, fresh, saved, end).await;
        set_raf_fast(&lease.browser, false).await;
        result
    }

    async fn group_send(
        &self,
        id: &str,
        group: &str,
        title: &str,
        text: &str,
        fresh: &str,
        saved: Option<GroupSideChat>,
        files: &Value,
    ) -> Result<Option<Message>, EngineError> {
        let end = time::Instant::now() + ASK_LIMIT;
        let lease = self.group_lease(id, end).await?;
        set_raf_fast(&lease.browser, true).await;
        let result = async {
            let moving = lease.window.moving.clone();
            let _moving = moving.lock().await;
            ready(&lease).await?;
            let slot_anchor = lease
                .window
                .with(|slot| {
                    slot.asking = true;
                    slot.anchor.clone().filter(|_| slot.group.as_deref() == Some(group))
                })
                .ok_or(EngineError::Timeout)?;
            let _mark = lease.window.mark(|s| {
                s.asking = false;
                s.approval = false;
            });
            let (known, anchor) = ensure_group_chat(&lease, group, title, saved, slot_anchor).await?;
            let before = submit_group(&lease, known, title, text, fresh, files).await?;
            // Penanda lama tetap sah bila pesan baru belum sempat terbaca di obrolan yang sama.
            Ok(capture_anchor(&lease, &before).await?.or(anchor))
        }
        .await;
        set_raf_fast(&lease.browser, false).await;
        result
    }

    async fn set_network(&self, routes: Routes) {
        let _opening = self.opening.lock().await;
        let ids: Vec<_> = self.slots.lock().keys().cloned().collect();
        let before: Vec<_> = ids.iter().map(|id| self.tunnel_of(id)).collect();
        let mut old = std::mem::take(&mut self.network.lock().unwrap().own);
        let on = routes.global.is_some();
        let mut changed = Vec::new();
        if self.tunnel.set(routes.global).await {
            changed.push(self.tunnel.clone());
        }
        let mut own = HashMap::new();
        for (id, plan) in routes.own {
            let tunnel = old.remove(&id).unwrap_or_else(|| {
                Arc::new(Tunnel::new(self.profiles.with_file_name("vpn"), format!("akun-{id}")))
            });
            if tunnel.set(Some(plan)).await {
                changed.push(tunnel.clone());
            }
            own.insert(id, tunnel);
        }
        for tunnel in old.into_values() {
            tunnel.set(None).await;
        }
        *self.network.lock().unwrap() = Routing { on, own, direct: routes.direct.into_iter().collect() };
        for (id, before) in ids.iter().zip(before) {
            let same = match (&before, &self.tunnel_of(id)) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) && !changed.iter().any(|c| Arc::ptr_eq(c, b)),
                _ => false,
            };
            if !same {
                self.reroute(id).await;
            }
        }
    }

    async fn vpn_requests(&self) -> Vec<String> {
        let ids: Vec<_> = {
            let slots = self.slots.lock();
            let network = self.network.lock().unwrap();
            let has_vpn = |id: &String| network.on || network.own.contains_key(id);
            slots.keys().filter(|id| network.direct.contains(*id) && has_vpn(id)).cloned().collect()
        };
        let mut asked = Vec::new();
        for id in ids {
            let browser = self.slots.lock().get(&id).and_then(|s| s.browser.clone());
            if let Some(browser) = browser {
                if browser.state.on_muse()
                    && eval(&browser, include_str!("scripts/waitlist.js"))
                        .await
                        .is_ok_and(|v| v["clicked"] == true)
                {
                    asked.push(id);
                }
            }
        }
        asked
    }

    async fn test_network(&self, id: Option<&str>) -> Result<Exit, EngineError> {
        let own = id.and_then(|id| self.network.lock().unwrap().own.get(id).cloned());
        own.unwrap_or_else(|| self.tunnel.clone()).test().await.map_err(EngineError::Network)
    }

    async fn install_vpn(&self) -> Result<(), EngineError> {
        self.tunnel.install().await.map_err(EngineError::Network)
    }

    fn vpn_installed(&self) -> bool {
        self.tunnel.installed()
    }

    async fn alerts(&self) -> Vec<crate::engine::ActivityAlert> {
        let open: Vec<_> = self.slots.lock().keys().cloned().collect();
        if open.iter().any(|id| self.tunnel_of(id).is_some()) {
            let _opening = self.opening.lock().await;
            for id in open {
                match self.route(&id).await {
                    Ok(vpn) => {
                        if let Some(relay) = self.slots.lock().get(&id).and_then(|s| s.relay.as_ref()) {
                            relay.switch(vpn);
                        }
                    }
                    Err(code) => {
                        eprintln!("VPN tidak siap ({code}), akun yang memakainya ditutup");
                        let _ = self.close(&id).await;
                    }
                }
            }
        }
        let ids: Vec<_> = {
            let slots = self.slots.lock();
            slots
                .iter()
                .filter(|(_, s)| {
                    now_ms() > s.opened_ms + SETTLE_MS
                        && (s.asking || s.viewers > 0 || now_ms() - s.read_ms < 120_000)
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        let mut found = Vec::new();
        for id in ids {
            let browser = self.slots.lock().get(&id).and_then(|s| s.browser.clone());
            let Some(browser) = browser else { continue };
            let Ok(chat) = read_now(&browser).await else { continue };
            let lines: Vec<_> = chat
                .messages
                .into_iter()
                .map(|m| Line { id: m.id, mine: m.role == "user", text: m.text })
                .collect();
            let mut slots = self.slots.lock();
            let Some(slot) = slots.get_mut(&id) else { continue };
            let alert = slot.watch.step(chat.working, chat.pending_approval, &lines);
            let group = slot.group.clone().filter(|id| !id.is_empty());
            match alert {
                Some(Alert::Replied(_)) if group.is_some() => {}
                Some(event) => {
                    found.push(crate::engine::ActivityAlert { account: id, group, event, seen: slot.seen() })
                }
                _ => {}
            }
        }
        found
    }

    async fn warm_up(&self, ids: Vec<String>) {
        for id in ids.iter().take(1) {
            let _ = self.lease(id).await;
        }
    }

    fn notify(&self, _title: &str, _body: &str, hash: &str) {
        // Tanpa layar di server; tanda belum dibaca tetap muncul di semua klien.
        eprintln!("notifikasi untuk klien: {hash}");
    }

    async fn new_chat(&self, id: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        switch_chat(&lease.browser, "new").await
    }

    async fn main_chat(&self, id: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.lease(id).await?;
        ready(&lease).await?;
        self.go_home(&lease, false).await
    }

    async fn auto_approve(&self) {
        let browsers: Vec<_> = self
            .slots
            .lock()
            .iter()
            .filter_map(|(id, s)| s.browser.clone().map(|b| (id.clone(), b)))
            .collect();
        for (id, browser) in browsers {
            if !browser.state.on_muse() {
                continue;
            }
            if eval(&browser, include_str!("scripts/approve.js"))
                .await
                .is_ok_and(|v| v["clicked"].as_u64() > Some(0))
            {
                eprintln!("persetujuan Muse ditekan otomatis untuk {id}");
            }
        }
    }

    async fn glance(&self) -> Vec<(String, Value)> {
        let browsers: Vec<_> = self
            .slots
            .lock()
            .iter()
            .filter_map(|(id, s)| s.browser.clone().map(|b| (id.clone(), b)))
            .collect();
        let mut seen = Vec::new();
        for (id, browser) in browsers {
            if !browser.state.on_muse() {
                continue;
            }
            if let Ok(value) = eval(&browser, include_str!("scripts/glance.js")).await {
                if value["ok"] == true {
                    seen.push((id, value));
                }
            }
        }
        seen
    }

    async fn peer_states(&self) -> Vec<(String, Value)> {
        let ids: Vec<_> = self.slots.lock().keys().cloned().collect();
        let mut states = Vec::new();
        let script = include_str!("scripts/peers.js").replace("__PEER_ACTION__", "null");
        for id in ids {
            let browser = self.slots.lock().get(&id).and_then(|s| s.browser.clone());
            if let Some(browser) = browser {
                if browser.state.on_muse() {
                    if let Ok(value) = eval(&browser, &script).await {
                        if value.is_object() {
                            states.push((id, value));
                        }
                    }
                }
            }
        }
        states
    }

    async fn show_peers(
        &self,
        id: &str,
        contact: Option<&str>,
        share: bool,
        _background: bool,
    ) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let mut js = include_str!("scripts/network_activity.js").replace("__OPEN_PANEL__", "false");
        let mut navigate = contact.is_some() || share;
        for _ in 0..24 {
            if lease.browser.state.on_muse() {
                if let Ok(value) = eval(&lease.browser, &js).await {
                    if matches!(value["status"].as_str(), Some("open" | "selected")) {
                        if !navigate {
                            return Ok(());
                        }
                        navigate = false;
                        let action = json!({ "name": contact, "share": share });
                        js = include_str!("scripts/peers.js").replace("__PEER_ACTION__", &action.to_string());
                    }
                    if value["status"] == "unavailable" {
                        return Err(EngineError::NeedsLogin);
                    }
                }
            }
            time::sleep(Duration::from_millis(350)).await;
        }
        Err(EngineError::PageChanged)
    }

    async fn peer_chat(&self, id: &str, contact: &str, file: &Value) -> Result<Value, EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let js = include_str!("scripts/peer_chat.js")
            .replace("__FILE__", &file.to_string())
            .replace("__CONTACT__", &Value::from(contact).to_string());
        // Ketua yang sedang berada di obrolan sampingan grup tidak dipindahkan ke /connections:
        // dialog Muse Network dibuka dari halaman itu dan ditutup lagi setelah dibaca.
        let in_group = lease
            .window
            .with(|s| s.group.as_deref().is_some_and(|g| !g.is_empty()))
            .ok_or(EngineError::Timeout)?;
        if !in_group {
            lease.window.with(|s| s.group = Some(String::new()));
        }
        for attempt in 0..if file.is_null() { 60 } else { 120 } {
            if !in_group
                && attempt == 12
                && lease.browser.state.on_muse()
                && !lease.browser.state.url().contains("/connections")
            {
                lease.browser.state.navigate(&format!("{HOME}connections")).await?;
                time::sleep(Duration::from_secs(1)).await;
            }
            if lease.browser.state.on_muse() {
                if let Ok(value) = eval(&lease.browser, &js).await {
                    match value["status"].as_str() {
                        Some("ok") => {
                            if in_group {
                                let close =
                                    "(document.querySelector('[data-slot=\"dialog-close\"]')?.click(), '{}')";
                                let _ = eval(&lease.browser, close).await;
                            }
                            return Ok(value);
                        }
                        Some("unavailable") => return Err(EngineError::NeedsLogin),
                        _ => {}
                    }
                }
            }
            time::sleep(Duration::from_millis(350)).await;
        }
        Err(EngineError::PageChanged)
    }

    async fn avatar(&self, id: &str) -> Option<String> {
        // Hanya dari browser yang sudah terbuka; tidak membuka akun baru.
        let browser = self.slots.lock().get(id).and_then(|s| s.browser.clone())?;
        if !browser.state.on_muse() {
            return None;
        }
        let value = eval(&browser, include_str!("scripts/avatar.js")).await.ok()?;
        value["avatar"].as_str().filter(|a| a.starts_with("data:image/")).map(str::to_string)
    }

    async fn actions(&self, id: &str, click: &Value, here: bool) -> Result<Value, EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = if here { self.lease(id).await? } else { self.personal(id, false).await? };
        if !here {
            ready(&lease).await?;
        } else if !lease.browser.state.on_muse() {
            return Err(EngineError::NeedsLogin);
        }
        let js = include_str!("scripts/actions.js").replace("__CLICK__", &click.to_string());
        let value = eval(&lease.browser, &js).await.map_err(|_| EngineError::Timeout)?;
        if value["ok"] == true {
            Ok(value)
        } else {
            Err(EngineError::PageChanged)
        }
    }

    async fn send_files(&self, id: &str, text: &str, files: &Value) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        fill(&lease.browser, text, false).await?;
        act(&lease.browser, &include_str!("scripts/attach.js").replace("__FILES__", &files.to_string()))
            .await?;
        // Muse mengunggah lampiran dulu; tombol kirim yang ditekan terlalu cepat diabaikan.
        time::sleep(Duration::from_secs(6)).await;
        act(&lease.browser, include_str!("scripts/submit.js")).await
    }

    async fn connect(&self, id: &str, step: &Value) -> Result<Value, EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        lease.window.with(|s| s.group = Some(String::new())).ok_or(EngineError::Timeout)?;
        let url = match step["do"].as_str() {
            Some("link" | "pending" | "confirm") => Some(format!("{HOME}connections")),
            Some("read") => step["url"].as_str().map(str::to_string),
            _ => None,
        };
        if let Some(url) = url {
            lease.browser.state.navigate(&url).await?;
            time::sleep(Duration::from_secs(1)).await;
        }
        let js = include_str!("scripts/connect.js").replace("__STEP__", &step.to_string());
        let mut seen = Value::Null;
        for _ in 0..60 {
            if lease.browser.state.on_muse() {
                if let Ok(value) = eval(&lease.browser, &js).await {
                    match value["status"].as_str() {
                        Some("ok") => return Ok(value),
                        Some("unavailable") => return Err(EngineError::NeedsLogin),
                        _ => seen = value,
                    }
                }
            }
            time::sleep(Duration::from_millis(350)).await;
        }
        // Hanya path dan label tombol: tautan undangan tidak pernah ikut.
        eprintln!("sambung {} gagal: {} {}", step["do"], seen["path"], seen["buttons"]);
        Err(EngineError::PageChanged)
    }

    fn set_layout(&self, _covered: bool, _folded: bool) {
        // Panel tertanam hanya ada di jendela Windows.
    }

    async fn show_pip(&self, id: &str) -> Result<(), EngineError> {
        // Di server tidak ada jendela kecil; klien memakai screencast akun ini.
        let _lease = self.lease(id).await?;
        Ok(())
    }

    async fn open_invite(&self, id: &str, url: url::Url) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        lease.browser.state.navigate(url.as_str()).await
    }

    async fn show_login(&self, id: &str) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        if !lease.browser.state.on_muse() && !allowed_str(&lease.browser.state.url()) {
            lease.browser.state.navigate(HOME).await?;
        } else if lease.browser.state.url() == "about:blank" {
            lease.browser.state.navigate(HOME).await?;
        }
        Ok(())
    }

    async fn show_window(&self, id: &str, group: Option<&str>) -> Result<(), EngineError> {
        // Di server tidak ada jendela; klien memakai screencast.
        let lease = match group {
            Some(group) => self.in_group(id, group).await?,
            None => self.personal(id, true).await?,
        };
        ready(&lease).await?;
        Ok(())
    }

    async fn reap_idle(&self) {
        let now = now_ms();
        let stale: Vec<String> = {
            let slots = self.slots.lock();
            slots
                .iter()
                .filter(|(_, s)| {
                    s.busy == 0
                        && s.viewers == 0
                        && !s.asking
                        && now - s.last_used_ms > 5 * 60_000
                        && now - s.opened_ms > 5 * 60_000
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        for id in stale {
            let _ = self.close(&id).await;
        }
    }

    async fn remove(&self, id: &str) -> Result<(), EngineError> {
        let _opening = self.opening.lock().await;
        self.close(id).await?;
        let dir = self.profiles.join(id);
        for _ in 0..40 {
            if !dir.exists() || fs::remove_dir_all(&dir).is_ok() {
                return Ok(());
            }
            time::sleep(Duration::from_millis(500)).await;
        }
        Err(EngineError::Timeout)
    }

    async fn cookies(&self, id: &str) -> Result<Vec<SavedCookie>, EngineError> {
        let lease = self.lease(id).await?;
        let _ = lease.browser.state.call("Network.enable", json!({})).await;
        let found = lease
            .browser
            .state
            .call("Network.getCookies", json!({ "urls": [HOME] }))
            .await
            .map_err(|_| EngineError::Timeout)?;
        Ok(found["cookies"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|c| SavedCookie {
                name: c["name"].as_str().unwrap_or_default().into(),
                value: c["value"].as_str().unwrap_or_default().into(),
                domain: c["domain"].as_str().unwrap_or("muse.ai").into(),
                path: c["path"].as_str().unwrap_or("/").into(),
                secure: c["secure"].as_bool().unwrap_or(true),
                http_only: c["httpOnly"].as_bool().unwrap_or(true),
                expires: c["expires"].as_f64().filter(|e| *e > 0.0).map(|e| e as i64),
            })
            .collect())
    }

    async fn set_cookies(&self, id: &str, cookies: Vec<SavedCookie>) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        let _ = lease.browser.state.call("Network.enable", json!({})).await;
        for c in cookies {
            let mut params = json!({
                "name": c.name, "value": c.value, "domain": c.domain, "path": c.path,
                "secure": c.secure, "httpOnly": c.http_only,
            });
            if let Some(expires) = c.expires {
                params["expires"] = json!(expires);
            }
            lease.browser.state.call("Network.setCookie", params).await.map_err(|_| EngineError::Timeout)?;
        }
        lease.browser.state.navigate(HOME).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_muse_and_login_hosts_are_allowed() {
        for url in [
            "https://muse.ai/",
            "https://www.facebook.com/login",
            "https://auth.meta.com/hatch/session/bootstrap/",
            "https://agent.meta.ai/oidc/start",
            "about:blank",
        ] {
            assert!(allowed_str(url), "{url}");
        }
        for url in [
            "http://muse.ai/",
            "https://evilmuse.ai/",
            "https://muse.ai.evil.example/",
            "https://example.com/?muse.ai",
            "https://www.meta.ai/",
            "file:///etc/passwd",
        ] {
            assert!(!allowed_str(url), "{url}");
        }
    }
}
