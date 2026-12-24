use crate::{
    api::now_ms,
    engine::{Chat, Engine, EngineError, GroupSideChat, Message},
    net::{self, Exit, NetError, Routes, Tunnel},
    relay::Relay,
    view::{Event, LiveView, Screen},
};
use muse_core::{
    alert::{Alert, Line, Watch},
    backup::SavedCookie,
    model::{Quota, Task},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    webview::{cookie::time::OffsetDateTime, Cookie, NewWindowResponse, WebviewBuilder},
    AppHandle, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl, Window, WindowBuilder,
    WindowEvent,
};
use tokio::{
    sync::{broadcast, oneshot, OwnedSemaphorePermit, Semaphore},
    time,
};

const HOME: &str = "https://muse.ai/";
/// Dua akun utama hidup permanen; slot ketiga untuk akun sesekali/grup.
const MAX_OPEN: usize = 3;
/// Akun yang terakhir dipakai sebanyak ini tidak pernah ditutup reap.
const KEEP_WARM: usize = 2;
/// Sisakan satu jendela untuk memperbarui kuota akun lain selama menyiarkan.
const MAX_VIEWS: usize = 2;
/// Setelah halaman dibuka, riwayat chat masih kosong selama beberapa detik.
const SETTLE_MS: i64 = 12_000;

/// Batas menunggu satu jawaban grup, termasuk menunggu giliran jendela.
const ASK_LIMIT: Duration = Duration::from_secs(8 * 60);
/// Muse biasanya mulai bekerja dalam beberapa detik.
const NO_REACTION: Duration = Duration::from_secs(45);

/// Muse dan penyedia login yang dipakainya.
const ALLOWED: [&str; 7] = [
    "muse.ai",
    // Perantara login resmi Muse, sesuai aturan form-action di halamannya.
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

fn label(id: &str) -> String {
    format!("acc-{id}")
}

/// Lebar rel navigasi (92) + panel akun (340) di UI panel tertanam.
const PANEL_X: f64 = 432.0;
const RAIL_X: f64 = 92.0;

/// Tata letak jendela utama: panel web penuh di belakang, halaman akun menimpa area kanan.
#[derive(Clone, Default)]
struct ShellState {
    /// Akun yang halamannya sedang ditampilkan di area kanan.
    account: Option<String>,
    /// Panel menutupi seluruh jendela (tab lain, mode teks, atau dialog terbuka).
    covered: bool,
    /// Daftar akun dilipat, halaman akun mulai setelah rel navigasi.
    folded: bool,
    /// Geometri + keadaan terakhir yang sudah diterapkan, agar resize beruntun tidak mengulang kerja.
    layout_key: String,
    /// Geometri area akun terakhir (x, lebar, tinggi); sama berarti switch cukup toggle visibilitas.
    geom: (i64, i64, i64),
}

type Shell = Arc<Mutex<ShellState>>;

/// Menata ulang webview anak mengikuti ukuran jendela utama dan keadaan panel.
fn apply_layout(app: &AppHandle, shell: &Shell) {
    let Some(win) = app.get_window("main") else { return };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else { return };
    let (w, h) = (size.width as f64 / scale, size.height as f64 / scale);
    if w < 100.0 || h < 100.0 {
        return;
    }
    let state = shell.lock().unwrap().clone();
    let mut labels: Vec<_> = app.webviews().keys().cloned().collect();
    labels.sort();
    let key =
        format!("{w:.0}x{h:.0}|{:?}|{}|{}|{}", state.account, state.covered, state.folded, labels.join(","));
    {
        let mut shell = shell.lock().unwrap();
        if shell.layout_key == key {
            return;
        }
        shell.layout_key = key;
    }
    let x = if state.folded { RAIL_X } else { PANEL_X }.min(w - 200.0);
    let geom = (x as i64, (w - x) as i64, h as i64);
    let resized = {
        let mut shell = shell.lock().unwrap();
        let changed = shell.geom != geom;
        shell.geom = geom;
        changed
    };
    if resized {
        if let Some(panel) = app.get_webview("panel") {
            let _ = panel.set_position(LogicalPosition::new(0.0, 0.0));
            let _ = panel.set_size(LogicalSize::new(w, h));
        }
    }
    // Tampilkan akun tujuan dulu, baru sembunyikan yang lain: tanpa frame kosong.
    // Akun tersembunyi tetap disiapkan pada geometri yang sama agar switch
    // berikutnya murni toggle visibilitas, tanpa resize/repaint ulang.
    let mut others = Vec::new();
    for (name, view) in app.webviews() {
        let Some(id) = name.strip_prefix("acc-") else { continue };
        if state.account.as_deref() == Some(id) && !state.covered {
            if resized {
                let _ = view.set_position(LogicalPosition::new(x, 0.0));
                let _ = view.set_size(LogicalSize::new(w - x, h));
            }
            let _ = view.show();
        } else {
            others.push(view);
        }
    }
    for view in others {
        if resized {
            let _ = view.set_position(LogicalPosition::new(x, 0.0));
            let _ = view.set_size(LogicalSize::new(w - x, h));
        }
        let _ = view.hide();
    }
}

#[derive(Default)]
struct Slot {
    opened_ms: i64,
    last_used_ms: i64,
    busy: usize,
    /// Naik setiap kali ada penonton baru.
    viewer: u64,
    screen: Option<Arc<Screen>>,
    /// Siaran yang sedang berjalan.
    viewers: usize,
    /// Terakhir dibaca lewat mode teks.
    read_ms: i64,
    /// Grup pemilik obrolan sampingan yang sedang terbuka. Kosong (`""`) berarti obrolannya belum diketahui,
    /// misalnya karena Muse memulihkan obrolan terakhir saat jendela baru dibuka.
    group: Option<String>,
    asking: bool,
    /// Pertanyaan terakhir `group`, untuk memastikan obrolannya masih yang terbuka.
    anchor: Option<Message>,
    /// Muse menunggu persetujuan selagi menjawab grup.
    approval: bool,
    /// Dipegang selama berpindah obrolan, agar dua perpindahan tidak bertabrakan.
    moving: Arc<tokio::sync::Mutex<()>>,
    watch: Watch,
    /// Ada bila VPN dipakai saat jendela dibuka, agar jalurnya bisa berganti tanpa menutup jendela.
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
            eprintln!("Kunci daftar jendela dipulihkan setelah tugas gagal");
            self.0.clear_poison();
            err.into_inner()
        })
    }
}

/// Kunci perpindahan dibuat sekali per jendela. Akun yang dibuka ulang mendapat kunci baru.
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

/// Mengembalikan tanda hanya pada jendela asal, juga bila tugas dibatalkan.
pub struct Mark {
    window: WindowSlot,
    undo: fn(&mut Slot),
}

impl Drop for Mark {
    fn drop(&mut self) {
        self.window.with(self.undo);
    }
}

/// Satu jendela WebView2 per akun, masing-masing dengan folder sesi sendiri.
#[derive(Clone)]
pub struct MuseEngine {
    app: AppHandle,
    profiles: PathBuf,
    slots: Slots,
    views: Arc<Semaphore>,
    opening: Arc<tokio::sync::Mutex<()>>,
    tunnel: Arc<Tunnel>,
    network: Arc<Mutex<Routing>>,
    shell: Shell,
}

#[derive(Clone, Default)]
struct Routing {
    /// VPN global menyala.
    on: bool,
    /// VPN khusus milik akun, yang didahulukan dari VPN global.
    own: HashMap<String, Arc<Tunnel>>,
    /// Akun yang tetap memakai internet biasa.
    direct: HashSet<String>,
}

/// Menjaga jendela tetap terbuka selama dipakai.
pub struct Lease {
    window: WindowSlot,
    win: Webview,
    settles_at_ms: i64,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.window.with(release);
    }
}

fn release(slot: &mut Slot) {
    slot.busy = slot.busy.saturating_sub(1);
    slot.last_used_ms = now_ms();
}

impl MuseEngine {
    pub fn new(app: AppHandle, profiles: PathBuf) -> Self {
        let tunnel = Arc::new(Tunnel::new(profiles.with_file_name("vpn"), "wireproxy".into()));
        Self {
            app,
            profiles,
            slots: Slots::default(),
            views: Arc::new(Semaphore::new(MAX_VIEWS)),
            opening: Arc::default(),
            tunnel,
            network: Arc::default(),
            shell: Shell::default(),
        }
    }

    /// Satu-satunya jendela aplikasi; panel dan halaman akun adalah webview anak di dalamnya.
    /// Dibuat tersembunyi agar akun tetap bisa berjalan di latar untuk HP.
    fn main_window(&self) -> tauri::Result<Window> {
        if let Some(win) = self.app.get_window("main") {
            return Ok(win);
        }
        let win = WindowBuilder::new(&self.app, "main")
            .title("muse-workspace")
            .inner_size(1280.0, 840.0)
            .min_inner_size(900.0, 600.0)
            .visible(false)
            .build()?;
        let (app, shell) = (self.app.clone(), self.shell.clone());
        let handle = win.clone();
        win.on_window_event(move |event| match event {
            // Menutup jendela hanya menyembunyikannya ke tray; sesi akun tetap hidup.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = handle.hide();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                apply_layout(&app, &shell);
            }
            _ => {}
        });
        Ok(win)
    }

    /// Menampilkan halaman akun di area kanan jendela utama, menyatu dengan panel.
    fn present(&self, id: &str) -> Result<(), EngineError> {
        let win = self.main_window().map_err(|_| EngineError::Timeout)?;
        {
            let mut shell = self.shell.lock().unwrap();
            shell.account = Some(id.into());
            shell.covered = false;
        }
        apply_layout(&self.app, &self.shell);
        // Switch antar akun hangat: jendela sudah tampil, cukup toggle visibilitas
        // + fokus ke webview tujuan (agar ketik/copy-paste langsung jalan).
        if !win.is_visible().unwrap_or(false) {
            win.unminimize().ok();
            win.show().map_err(|_| EngineError::Timeout)?;
        }
        if !win.is_focused().unwrap_or(false) {
            let _ = win.set_focus();
        }
        if let Some(view) = self.app.get_webview(&label(id)) {
            let _ = view.set_focus();
        }
        Ok(())
    }

    /// Membuat panel sebagai child webview pertama jendela utama, tanpa menampilkannya.
    ///
    /// Urutan z-order child webview di Windows mengikuti urutan pembuatan
    /// (yang terakhir dibuat paling atas) dan show/hide tidak mengubahnya.
    /// Panel harus dibuat sebelum akun mana pun agar halaman akun selalu
    /// menimpa area kanan panel; bila panel dibuat belakangan, panel penuh
    /// menutupi halaman akun dan area kanan terlihat blank putih.
    pub fn prepare_panel(&self, code: &str) {
        self.ensure_panel(code, "akun");
    }

    fn ensure_panel(&self, code: &str, tab: &str) -> Option<Window> {
        let win = self.main_window().ok()?;
        match self.app.get_webview("panel") {
            Some(panel) => {
                let _ = panel.eval(format!("go({tab:?})"));
            }
            None => {
                let url = format!("http://localhost:{}/#code={code}&tab={tab}&embed=1", crate::api::PORT);
                let builder =
                    WebviewBuilder::new("panel", WebviewUrl::External(url.parse().expect("URL tetap")))
                        .data_directory(self.profiles.join("_panel"))
                        .on_navigation(|url| {
                            url.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1")
                        })
                        .on_new_window(|url, _| {
                            if url.scheme() == "https" {
                                let _ = open::that(url.as_str());
                            }
                            NewWindowResponse::Deny
                        });
                let (w, h) = win
                    .inner_size()
                    .ok()
                    .zip(win.scale_factor().ok())
                    .map_or((1280.0, 840.0), |(s, f)| (s.width as f64 / f, s.height as f64 / f));
                if let Err(e) = win.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(w, h))
                {
                    eprintln!("panel gagal dibuka: {e}");
                    return None;
                }
            }
        }
        apply_layout(&self.app, &self.shell);
        Some(win)
    }

    /// Membuka panel akun di jendela utama (dari tray / klik ikon), bukan browser terpisah.
    pub fn open_panel(&self, code: &str, tab: &str) {
        let Some(win) = self.ensure_panel(code, tab) else { return };
        win.unminimize().ok();
        let _ = win.show().and_then(|()| win.set_focus());
    }

    /// Catat durasi switch ke `switch.log` di folder data (tanpa ID akun/sesi).
    fn log_switch(&self, kind: &str, warm: bool, started: std::time::Instant) {
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        eprintln!("switch {kind} warm={warm} {ms:.1}ms");
        if let Some(dir) = self.profiles.parent() {
            use std::io::Write;
            if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir.join("switch.log")) {
                let _ = writeln!(f, "{} {kind} warm={warm} {ms:.1}", now_ms());
            }
        }
    }

    /// Ukur toggle A->B dan B->A hanya bila MW_BENCH_SWITCH disetel saat start.
    /// Berjalan selagi jendela utama tersembunyi: hanya visibilitas webview anak
    /// yang ditoggle, jendela tidak ditampilkan dan fokus tidak direbut.
    async fn bench_switch(&self, pair: &[String]) {
        if pair.len() < 2 || std::env::var_os("MW_BENCH_SWITCH").is_none() {
            return;
        }
        // Tunggu kedua SPA benar-benar siap agar yang diukur toggle halaman hidup.
        for id in pair {
            if let Ok(lease) = self.lease(id).await {
                let _ = time::timeout(Duration::from_secs(30), ready(&lease)).await;
            }
        }
        time::sleep(Duration::from_secs(1)).await;
        for round in 0..3 {
            for id in pair {
                let started = std::time::Instant::now();
                {
                    let mut shell = self.shell.lock().unwrap();
                    shell.account = Some(id.clone());
                    shell.covered = false;
                }
                apply_layout(&self.app, &self.shell);
                self.log_switch(&format!("bench{round}"), true, started);
                time::sleep(Duration::from_millis(400)).await;
            }
        }
        // Kembalikan ke keadaan netral: panel penuh, akun tetap hidup di latar.
        {
            let mut shell = self.shell.lock().unwrap();
            shell.account = None;
        }
        apply_layout(&self.app, &self.shell);
    }

    async fn lease(&self, id: &str) -> Result<Lease, EngineError> {
        // Bila semua jendela sedang dipakai, tunggu salah satunya selesai.
        for _ in 0..120 {
            if let Some(lease) = self.try_lease(id).await? {
                return Ok(lease);
            }
            time::sleep(Duration::from_millis(250)).await;
        }
        Err(EngineError::Timeout)
    }

    /// Seperti `lease`, untuk pemakaian langsung oleh pemilik.
    /// Obrolan sampingan milik grup ditinggalkan dulu, agar pesannya tidak salah tempat.
    async fn personal(&self, id: &str, start_first: bool) -> Result<Lease, EngineError> {
        let mut lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        let leave = lease.window.with(|s| !s.asking && s.group.is_some()).ok_or(EngineError::Timeout)?;
        if leave {
            ready(&lease).await?;
            self.go_home(&lease, start_first).await?;
            lease.settles_at_ms = now_ms() + SETTLE_MS;
        }
        Ok(lease)
    }

    /// Seperti `lease`, tetapi hanya bila obrolan sampingan `group` masih terbuka.
    async fn in_group(&self, id: &str, group: &str) -> Result<Lease, EngineError> {
        // Jendela baru tidak pernah berisi obrolan grup, jadi tidak perlu dibuka.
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
                let chat = read_now(&lease.win).await?;
                if is_side_chat(&lease.win).await && anchor.is_some_and(|a| same_chat(&chat, &a)) {
                    Ok(lease)
                } else {
                    Err(EngineError::GroupClosed)
                }
            }
        }
    }

    async fn go_home(&self, lease: &Lease, start_first: bool) -> Result<(), EngineError> {
        switch_chat(&lease.win, if start_first { "open" } else { "main" }).await?;
        // Tunggu kondisi, bukan tidur tetap: obrolan utama terbukti terbuka
        // (atau obrolan pertama terbukti sampingan untuk `open`).
        for _ in 0..20 {
            let current = current_chat_tries(&lease.win, 1).await;
            if current.known && current.is_main != start_first {
                break;
            }
            time::sleep(Duration::from_millis(100)).await;
        }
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

    /// Jendela untuk pekerjaan grup: menunggu akun bebas dari grup lain sampai `end`.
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
        let mut screen = None;
        let mut relay = None;
        let vpn = match self.route(id).await {
            Ok(vpn) => vpn,
            Err(code) => {
                // Jendela yang sudah terbuka pun tidak boleh terus dipakai.
                self.close(id).await?;
                return Err(EngineError::Network(code));
            }
        };
        let win = match self.app.get_webview(&label(id)) {
            Some(win) => win,
            None => {
                if self.slots.lock().len() >= MAX_OPEN {
                    let Some(old) = self.idle_to_close() else { return Ok(None) };
                    self.close(&old).await?;
                }
                let failed = |e| {
                    eprintln!("gagal membuka jendela akun: {e}");
                    EngineError::Timeout
                };
                if self.has_vpn() {
                    relay = Some(Relay::start(vpn.clone()).await.map_err(|_| EngineError::Timeout)?);
                }
                let proxy = relay.as_ref().map(Relay::proxy);
                let notes = broadcast::channel(16).0;
                let mut built = self.build(id, &notes, proxy.as_deref());
                // WebView2 menolak argumen baru selama proses lama akun ini belum benar-benar berhenti.
                for _ in 0..10 {
                    if built.is_ok() {
                        break;
                    }
                    time::sleep(Duration::from_secs(1)).await;
                    built = self.build(id, &notes, proxy.as_deref());
                }
                let win = built.map_err(failed)?;
                screen = Some(Arc::new(Screen::new(&win, notes).map_err(failed)?));
                win
            }
        };
        let mut slots = self.slots.lock();
        if screen.is_some() {
            slots.insert(
                id.into(),
                Slot { opened_ms: now_ms(), group: Some(String::new()), screen, relay, ..Default::default() },
            );
        }
        let slot = slots.get_mut(id).ok_or(EngineError::Timeout)?;
        if let Some(relay) = &slot.relay {
            // Alamat VPN berubah bila wireproxy dinyalakan ulang.
            relay.switch(vpn);
        }
        slot.busy += 1;
        slot.last_used_ms = now_ms();
        let settles_at_ms = slot.opened_ms + SETTLE_MS;
        let window = WindowSlot { slots: self.slots.clone(), id: id.into(), moving: slot.moving.clone() };
        Ok(Some(Lease { window, win, settles_at_ms }))
    }

    /// Akun menganggur terlama; yang terlihat dan dua akun hangat dipilih terakhir.
    fn idle_to_close(&self) -> Option<String> {
        let slots = self.slots.lock();
        let shown = self.shell.lock().unwrap().account.clone();
        let mut ranked: Vec<&String> = slots.keys().collect();
        ranked.sort_by_key(|id| std::cmp::Reverse(slots[*id].last_used_ms));
        let warm: std::collections::HashSet<&String> = ranked.iter().take(KEEP_WARM).copied().collect();
        slots
            .iter()
            .filter(|(_, s)| s.busy == 0)
            .min_by_key(|(id, s)| (shown.as_deref() == Some(id.as_str()), warm.contains(id), s.last_used_ms))
            .map(|(id, _)| id.clone())
    }

    /// VPN untuk akun ini, atau `None` bila memakai internet biasa.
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

    /// Alamat proxy yang sudah dipastikan hidup. `None` berarti akun ini memakai internet biasa.
    async fn route(&self, id: &str) -> Result<Option<String>, NetError> {
        match self.tunnel_of(id) {
            Some(tunnel) => tunnel.ensure().await.map(Some),
            None => Ok(None),
        }
    }

    /// Memakai jalur baru di jendela yang sama. Jendela tanpa perantara, atau yang VPN-nya mati, ditutup.
    async fn reroute(&self, id: &str) {
        let blocked = {
            let slots = self.slots.lock();
            let relay = slots.get(id).and_then(|s| s.relay.as_ref());
            relay.map(Relay::block).is_some()
        };
        if blocked {
            if let Ok(vpn) = self.route(id).await {
                if let Some(slot) = self.slots.lock().get_mut(id) {
                    if let Some(relay) = &slot.relay {
                        relay.switch(vpn);
                    }
                    slot.opened_ms = now_ms();
                    slot.group = Some(String::new());
                    slot.anchor = None;
                }
                let win = self.app.get_webview(&label(id));
                if win.is_some_and(|w| w.navigate(HOME.parse().expect("URL tetap")).is_ok()) {
                    return;
                }
            }
        }
        let _ = self.close(id).await;
    }

    async fn close(&self, id: &str) -> Result<(), EngineError> {
        self.slots.lock().remove(id);
        {
            let mut shell = self.shell.lock().unwrap();
            if shell.account.as_deref() == Some(id) {
                shell.account = None;
            }
        }
        let Some(win) = self.app.get_webview(&label(id)) else { return Ok(()) };
        win.close().map_err(|_| EngineError::Timeout)?;
        for _ in 0..50 {
            if self.app.get_webview(&label(id)).is_none() {
                return Ok(());
            }
            time::sleep(Duration::from_millis(100)).await;
        }
        Err(EngineError::Timeout)
    }

    /// Halaman akun sebagai webview anak jendela utama, tersembunyi sampai ditampilkan.
    fn build(
        &self,
        id: &str,
        notes: &broadcast::Sender<Event>,
        proxy: Option<&str>,
    ) -> tauri::Result<Webview> {
        let (links, popups) = (notes.clone(), notes.clone());
        let home = WebviewUrl::External(HOME.parse().expect("URL tetap"));
        let mut builder = WebviewBuilder::new(label(id), home)
            .data_directory(self.profiles.join(id))
            .initialization_script(include_str!("scripts/background.js"))
            .on_navigation(move |url| {
                let ok = allowed(url);
                if !ok {
                    // Hanya host, karena alamat lengkapnya bisa memuat token login.
                    eprintln!("perpindahan halaman ditolak: {}", url.host_str().unwrap_or("tanpa host"));
                    let _ = links.send(Event::Link(url.to_string()));
                }
                ok
            })
            .on_new_window(move |url, _| {
                if allowed(&url) {
                    let _ = popups.send(Event::Popup);
                    NewWindowResponse::Allow
                } else {
                    let _ = popups.send(Event::Link(url.to_string()));
                    NewWindowResponse::Deny
                }
            });
        if let Some(proxy) = proxy {
            builder = builder.additional_browser_args(&net::browser_args(proxy));
        }
        let win = self.main_window()?;
        let view =
            win.add_child(builder, LogicalPosition::new(PANEL_X, 0.0), LogicalSize::new(858.0, 840.0))?;
        let _ = view.hide();
        Ok(view)
    }
}

/// Skrip hanya boleh berjalan di muse.ai, bukan di halaman penyedia login.
fn on_muse(win: &Webview) -> bool {
    win.url().is_ok_and(|u| u.scheme() == "https" && u.host_str() == Some("muse.ai"))
}

/// Di luar muse.ai bisa berarti halaman login, atau halaman galat karena jaringan mati.
fn away(win: &Webview) -> EngineError {
    match win.url() {
        Ok(url) if url.scheme() == "https" && allowed(&url) => EngineError::NeedsLogin,
        _ => EngineError::Timeout,
    }
}

/// Menjalankan skrip yang mengembalikan string JSON.
pub async fn eval(win: &Webview, js: &str) -> Result<Value, String> {
    let (tx, rx) = oneshot::channel();
    let tx = Mutex::new(Some(tx));
    win.eval_with_callback(js, move |raw| {
        if let Some(tx) = tx.lock().expect("kunci tidak pernah rusak").take() {
            let _ = tx.send(raw);
        }
    })
    .map_err(|e| e.to_string())?;
    let raw = time::timeout(Duration::from_secs(5), rx)
        .await
        .map_err(|_| "waktu skrip habis")?
        .map_err(|_| "jendela tertutup")?;
    let text: String = serde_json::from_str(&raw).map_err(|_| format!("hasil bukan string: {raw}"))?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Menunggu halaman chat siap, lalu mengembalikan isinya.
async fn ready(lease: &Lease) -> Result<Value, EngineError> {
    let win = &lease.win;
    // Halaman Muse Network tidak punya kotak pesan maupun daftar obrolan.
    if on_muse(win) && win.url().is_ok_and(|url| url.path().starts_with("/connections")) {
        win.navigate(HOME.parse().expect("URL tetap")).map_err(|_| EngineError::PageChanged)?;
        time::sleep(Duration::from_secs(2)).await;
    }
    for _ in 0..160 {
        if on_muse(win) {
            if let Ok(chat) = eval(win, &read_chat(80)).await {
                let empty = chat["messages"].as_array().is_none_or(Vec::is_empty);
                if chat["ok"] == true && !(empty && now_ms() < lease.settles_at_ms) {
                    return Ok(chat);
                }
                if chat["loggedIn"] == false {
                    return Err(EngineError::NeedsLogin);
                }
                if chat["emptyStart"] == true && now_ms() >= lease.settles_at_ms {
                    // Tanpa riwayat, pastikan sesi aktif sebelum halaman boleh disiarkan.
                    return match read_quota(win).await?["loggedIn"].as_bool() {
                        Some(true) => Ok(serde_json::json!({ "ok": true, "messages": [] })),
                        Some(false) => Err(EngineError::NeedsLogin),
                        None => Err(EngineError::PageChanged),
                    };
                }
            }
        }
        time::sleep(Duration::from_millis(120)).await;
    }
    if !on_muse(win) {
        return Err(away(win));
    }
    let check = read_quota(win).await?;
    Err(if check["loggedIn"] == false { EngineError::NeedsLogin } else { EngineError::PageChanged })
}

/// Memanggil `quota.js` sampai hasilnya siap.
async fn read_quota(win: &Webview) -> Result<Value, EngineError> {
    for _ in 0..60 {
        if on_muse(win) {
            if let Ok(value) = eval(win, include_str!("scripts/quota.js")).await {
                if value["pending"] == false {
                    return Ok(value);
                }
            }
        }
        time::sleep(Duration::from_millis(500)).await;
    }
    Err(if on_muse(win) { EngineError::Timeout } else { away(win) })
}

async fn switch_chat(win: &Webview, action: &str) -> Result<(), EngineError> {
    act(win, &include_str!("scripts/main_chat.js").replace("__ACTION__", action)).await
}

/// Menjalankan skrip aksi `{ok, error}`, diulang sebentar karena halaman butuh waktu bereaksi.
async fn act(win: &Webview, js: &str) -> Result<(), EngineError> {
    let mut last = String::new();
    let mut attempts = 25;
    // Beri panel tambahan waktu hingga 12 detik selama daftar obrolan masih dimuat.
    let mut loading = 40;
    while attempts > 0 {
        attempts -= 1;
        match eval(win, js).await {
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

async fn fill(win: &Webview, text: &str, append: bool) -> Result<(), EngineError> {
    // Teks diganti terakhir, agar isinya tidak ikut dianggap penanda.
    let js = include_str!("scripts/send.js").replace("__APPEND__", &append.to_string());
    act(win, &js.replace("__TEXT__", &Value::from(text).to_string())).await
}

async fn submit(win: &Webview, text: &str) -> Result<(), EngineError> {
    fill(win, text, false).await?;
    act(win, include_str!("scripts/submit.js")).await
}

/// Membaca chat apa adanya, tanpa menunggu.
async fn read_now(win: &Webview) -> Result<Chat, EngineError> {
    if !on_muse(win) {
        return Err(EngineError::NeedsLogin);
    }
    let chat = eval(win, &read_chat(80)).await.map_err(|_| EngineError::Timeout)?;
    if chat["ok"] == true {
        Ok(to_chat(&chat))
    } else {
        Err(EngineError::PageChanged)
    }
}

/// Muse bisa mengganti ID pesan setelah pesannya sampai di server, jadi teksnya ikut diperiksa.
fn same_chat(chat: &Chat, anchor: &Message) -> bool {
    chat.messages
        .iter()
        .any(|m| (!m.id.is_empty() && m.id == anchor.id) || (m.role == anchor.role && m.text == anchor.text))
}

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
async fn current_chat(win: &Webview) -> CurrentChat {
    current_chat_tries(win, 16).await
}

async fn current_chat_tries(win: &Webview, tries: usize) -> CurrentChat {
    for _ in 0..tries {
        if on_muse(win) {
            if let Ok(v) = eval(win, include_str!("scripts/current_chat.js")).await {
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
async fn is_side_chat(win: &Webview) -> bool {
    let current = current_chat(win).await;
    current.known && !current.is_main
}

/// Gerbang terakhir sebelum pesan grup dikirim.
async fn require_side_chat(win: &Webview) -> Result<(), EngineError> {
    if is_side_chat(win).await {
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
async fn set_raf_fast(win: &Webview, fast: bool) {
    let js = if fast {
        "window.__mwFastUntil = Date.now() + 600000; '{}'"
    } else {
        "window.__mwFastUntil = 0; '{}'"
    };
    let _ = eval(win, js).await;
}

/// Memastikan obrolan baru sudah terbuka, agar pesan grup tidak masuk ke obrolan utama.
async fn empty_chat(win: &Webview) -> Result<(), EngineError> {
    for _ in 0..20 {
        time::sleep(Duration::from_millis(500)).await;
        if read_now(win).await.is_ok_and(|c| c.messages.is_empty()) {
            // Pesan yang dikirim terlalu cepat kadang tidak sampai ke server Muse.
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

/// Membuka ulang obrolan sampingan lama lewat pencarian panel dan memastikan tempatnya benar.
/// Dengan `exact`, hanya baris berjudul persis `query` yang diklik (judul = nama grup).
/// Salah klik dicoba ke baris hasil berikutnya; mendarat di obrolan utama selalu ditolak.
/// Baris berjudul persis yang tunggal boleh diterima tanpa penanda cocok hanya bila pemetaan
/// grup ini sudah ada (`adopt_title`), agar obrolan pribadi bernama sama tidak diambil alih.
async fn reopen_search(
    win: &Webview,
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
        let Ok(state) = eval(win, &script(index)).await else { break };
        match state["state"].as_str() {
            Some("clicked") => {
                let rows = state["rows"].as_i64().unwrap_or(0);
                time::sleep(Duration::from_millis(1500)).await;
                let current = current_chat(win).await;
                if current.known && !current.is_main {
                    let anchored = match anchor {
                        Some(a) => read_now(win).await.is_ok_and(|chat| same_chat(&chat, a)),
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
    let _ = eval(win, &script(-1)).await;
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
        known = is_side_chat(&lease.win).await
            && read_now(&lease.win).await.is_ok_and(|chat| same_chat(&chat, anchor));
    }
    if !known {
        if let Some(saved_title) = &saved_title {
            known = reopen_search(&lease.win, saved_title, true, anchor.as_ref(), adopt_title).await;
        }
    }
    if !known {
        known = reopen_search(&lease.win, &title, true, anchor.as_ref(), adopt_title).await;
    }
    if !known {
        if let Some(anchor) = &anchor {
            // Potongan pertama pesan penanda cukup khas, tanpa mengirim isi penuh ke pencarian.
            let query: String = anchor.text.lines().next().unwrap_or_default().chars().take(60).collect();
            known = reopen_search(&lease.win, &query, false, Some(anchor), false).await;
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
    switch_chat(&lease.win, "new").await?;
    empty_chat(&lease.win).await?;
    require_side_chat(&lease.win).await?;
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
    require_side_chat(&lease.win).await?;
    let before: Vec<_> = read_now(&lease.win).await?.messages.into_iter().map(|m| m.id).collect();
    let title = group_title(title);
    let body = if known {
        text.to_string()
    } else if fresh.lines().next().map(str::trim) == Some(title.as_str()) {
        fresh.to_string()
    } else {
        format!("{title}\n\n{fresh}")
    };
    fill(&lease.win, &body, false).await?;
    if !files.as_array().is_none_or(Vec::is_empty) {
        act(&lease.win, &include_str!("scripts/attach.js").replace("__FILES__", &files.to_string())).await?;
        // Muse mengunggah lampiran dulu; tombol kirim yang ditekan terlalu cepat diabaikan.
        time::sleep(Duration::from_secs(6)).await;
    }
    require_side_chat(&lease.win).await?;
    act(&lease.win, include_str!("scripts/submit.js")).await?;
    Ok(before)
}

/// Menunggu pesan yang baru terkirim terbaca sebagai penanda, tanpa menunggu jawabannya.
/// Penanda hanya diakui bila halaman masih terbukti di obrolan sampingan.
async fn capture_anchor(lease: &Lease, before: &[String]) -> Result<Option<Message>, EngineError> {
    for _ in 0..24 {
        time::sleep(Duration::from_millis(500)).await;
        let Ok(chat) = read_now(&lease.win).await else { continue };
        if let Some(asked) = chat.messages.iter().find(|m| m.role == "user" && !before.contains(&m.id)) {
            require_side_chat(&lease.win).await?;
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
        let Ok(chat) = read_now(&lease.win).await else { continue };
        reads += 1;
        if asked.is_none() {
            asked = chat.messages.iter().find(|m| m.role == "user" && !before.contains(&m.id)).cloned();
            if asked.is_some() {
                // Pesan yang ternyata mendarat di obrolan utama tidak diakui sebagai penanda grup.
                require_side_chat(&lease.win).await?;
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
                let path = lease.win.url().map(|u| u.path().to_string()).unwrap_or_default();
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

impl Engine for MuseEngine {
    type View = LiveView<(Lease, OwnedSemaphorePermit, Mark)>;

    async fn view(&self, id: &str, group: Option<&str>, local: bool) -> Result<Self::View, EngineError> {
        let wait = time::timeout(Duration::from_secs(5), self.views.clone().acquire_owned());
        let turn = wait.await.ok().and_then(Result::ok).ok_or(EngineError::Busy)?;
        let lease = match group {
            Some(group) => self.in_group(id, group).await?,
            None => self.personal(id, true).await?,
        };
        ready(&lease).await?;
        let (screen, viewer) = lease
            .window
            .with(|slot| {
                let screen = slot.screen.clone().ok_or(EngineError::PageChanged)?;
                slot.viewer += 1;
                slot.viewers += 1;
                Ok((screen, slot.viewer))
            })
            .ok_or(EngineError::Timeout)??;
        let window = lease.window.clone();
        let active = move || window.with(|s| s.viewer == viewer).unwrap_or(false);
        let mark = lease.window.mark(|s| s.viewers = s.viewers.saturating_sub(1));
        LiveView::start(lease.win.clone(), &screen, on_muse, Box::new(active), local, (lease, turn, mark))
    }

    fn approvals(&self, group: &str) -> Vec<String> {
        let slots = self.slots.lock();
        let waiting = slots.iter().filter(|(_, s)| s.approval && s.group.as_deref() == Some(group));
        waiting.map(|(id, _)| id.clone()).collect()
    }

    async fn quota(&self, id: &str) -> Result<Quota, EngineError> {
        let lease = self.lease(id).await?;
        // Tepat setelah halaman dibuka, skrip yang memuat aksi kuota bisa belum tersedia.
        for _ in 0..3 {
            let value = read_quota(&lease.win).await?;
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
        submit(&lease.win, text).await
    }

    async fn fill(&self, id: &str, text: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        fill(&lease.win, text, true).await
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
        // Halaman menyimpan semua pesan yang pernah dimuat, jadi pembacaan terakhir yang terlengkap.
        // Berhenti setelah beberapa detik jumlahnya tidak bertambah.
        for _ in 0..600 {
            let page = eval(&lease.win, &read).await.map_err(|_| EngineError::Timeout)?;
            let messages = to_chat(&page).messages;
            still = if messages.len() == all.len() { still + 1 } else { 0 };
            all = messages;
            if still == 10 {
                break;
            }
            act(&lease.win, &scroll(false)).await?;
            time::sleep(Duration::from_millis(600)).await;
        }
        let _ = act(&lease.win, &scroll(true)).await;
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
            match eval(&lease.win, include_str!("scripts/tasks.js")).await {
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
        set_raf_fast(&lease.win, true).await;
        let result = ask_inner(&lease, group, title, text, fresh, saved, end).await;
        set_raf_fast(&lease.win, false).await;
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
        set_raf_fast(&lease.win, true).await;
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
        set_raf_fast(&lease.win, false).await;
        result
    }

    async fn set_network(&self, routes: Routes) {
        let _opening = self.opening.lock().await;
        let ids: Vec<_> = self.slots.lock().keys().cloned().collect();
        let before: Vec<_> = ids.iter().map(|id| self.tunnel_of(id)).collect();
        let mut old = std::mem::take(&mut self.network.lock().unwrap().own);
        let on = routes.global.is_some();
        // Jalur lama dimatikan di sini, jadi jendela yang memakainya tertahan sampai dapat jalur baru.
        let mut changed = Vec::new();
        if self.tunnel.set(routes.global).await {
            changed.push(self.tunnel.clone());
        }
        let mut own = HashMap::new();
        for (id, plan) in routes.own {
            let dir = || self.profiles.with_file_name("vpn");
            let tunnel =
                old.remove(&id).unwrap_or_else(|| Arc::new(Tunnel::new(dir(), format!("akun-{id}"))));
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
            let Some(win) = self.app.get_webview(&label(&id)) else { continue };
            if on_muse(&win)
                && eval(&win, include_str!("scripts/waitlist.js")).await.is_ok_and(|v| v["clicked"] == true)
            {
                asked.push(id);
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
            // Dikunci agar jendela tidak sedang dibuka ketika diputuskan untuk ditutup.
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
            let Some(win) = self.app.get_webview(&label(&id)) else { continue };
            let Ok(chat) = read_now(&win).await else { continue };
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
                // Jawaban grup diberitahukan sekali, saat seluruh putaran selesai.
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
        // Akun pertama segera; akun kedua dimuat di latar beberapa detik
        // kemudian agar switch pertama pun instan, tanpa merebut fokus.
        if let Some(first) = ids.first() {
            let _ = self.lease(first).await;
        }
        if ids.len() > 1 {
            let engine = self.clone();
            let pair: Vec<String> = ids.iter().take(KEEP_WARM).cloned().collect();
            tokio::spawn(async move {
                time::sleep(Duration::from_secs(3)).await;
                for id in &pair[1..] {
                    let _ = engine.lease(id).await;
                }
                engine.bench_switch(&pair).await;
            });
        }
    }

    fn notify(&self, title: &str, body: &str, hash: &str) {
        crate::toast(title, body, hash);
    }

    async fn new_chat(&self, id: &str) -> Result<(), EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        let lease = self.personal(id, false).await?;
        ready(&lease).await?;
        switch_chat(&lease.win, "new").await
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
        let ids: Vec<_> = self.slots.lock().keys().cloned().collect();
        for id in ids {
            let Some(win) = self.app.get_webview(&label(&id)).filter(on_muse) else { continue };
            if eval(&win, include_str!("scripts/approve.js"))
                .await
                .is_ok_and(|v| v["clicked"].as_u64() > Some(0))
            {
                eprintln!("persetujuan Muse ditekan otomatis untuk {id}");
            }
        }
    }

    async fn glance(&self) -> Vec<(String, Value)> {
        let ids: Vec<_> = self.slots.lock().keys().cloned().collect();
        let mut seen = Vec::new();
        for id in ids {
            let Some(win) = self.app.get_webview(&label(&id)).filter(on_muse) else { continue };
            if let Ok(value) = eval(&win, include_str!("scripts/glance.js")).await {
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
            let Some(win) = self.app.get_webview(&label(&id)) else { continue };
            if !on_muse(&win) {
                continue;
            }
            if let Ok(value) = eval(&win, &script).await {
                if value.is_object() {
                    states.push((id, value));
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
        background: bool,
    ) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        if !background {
            self.present(id)?;
        }
        // Percakapan yang tertinggal terbuka menyembunyikan halaman di belakangnya.
        if background && on_muse(&lease.win) {
            let close = "(document.querySelector('[data-slot=\"dialog-close\"]')?.click(), '{}')";
            let _ = eval(&lease.win, close).await;
        }
        let mut js = include_str!("scripts/network_activity.js").replace("__OPEN_PANEL__", "false");
        let mut navigate = contact.is_some() || share;
        // Muse yang baru dibuka bisa butuh belasan detik sampai menunya muncul.
        for _ in 0..60 {
            if on_muse(&lease.win) {
                if let Ok(value) = eval(&lease.win, &js).await {
                    if matches!(value["status"].as_str(), Some("open" | "selected")) {
                        if !navigate {
                            return Ok(());
                        }
                        navigate = false;
                        let action = serde_json::json!({"name": contact, "share": share});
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
            // Tandai jendela tidak lagi di obrolan utama, agar chat biasa kembali ke sana dulu.
            lease.window.with(|s| s.group = Some(String::new()));
        }
        // Mengambil isi lampiran butuh waktu lebih lama daripada membaca teks.
        for attempt in 0..if file.is_null() { 60 } else { 120 } {
            // Di luar obrolan grup, alamat langsung dipakai bila menu tidak kunjung membuka dialog.
            if !in_group
                && attempt == 12
                && on_muse(&lease.win)
                && lease.win.url().is_ok_and(|url| url.path() != "/connections")
            {
                let url = format!("{HOME}connections").parse().map_err(|_| EngineError::PageChanged)?;
                lease.win.navigate(url).map_err(|_| EngineError::PageChanged)?;
                time::sleep(Duration::from_secs(1)).await;
            }
            if on_muse(&lease.win) {
                if let Ok(value) = eval(&lease.win, &js).await {
                    match value["status"].as_str() {
                        Some("ok") => {
                            if in_group {
                                let close =
                                    "(document.querySelector('[data-slot=\"dialog-close\"]')?.click(), '{}')";
                                let _ = eval(&lease.win, close).await;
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
        let win = self.app.get_webview(&label(id)).filter(on_muse)?;
        let value = eval(&win, include_str!("scripts/avatar.js")).await.ok()?;
        value["avatar"].as_str().filter(|a| a.starts_with("data:image/")).map(str::to_string)
    }

    async fn actions(&self, id: &str, click: &Value, here: bool) -> Result<Value, EngineError> {
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        // Konteks grup membaca/menekan tombol di obrolan yang sedang terbuka, tanpa pulang
        // ke obrolan utama dan tanpa meninggalkan obrolan sampingan grup.
        let lease = if here { self.lease(id).await? } else { self.personal(id, false).await? };
        if !here {
            ready(&lease).await?;
        } else if !on_muse(&lease.win) {
            return Err(EngineError::NeedsLogin);
        }
        let js = include_str!("scripts/actions.js").replace("__CLICK__", &click.to_string());
        let value = eval(&lease.win, &js).await.map_err(|_| EngineError::Timeout)?;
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
        fill(&lease.win, text, false).await?;
        act(&lease.win, &include_str!("scripts/attach.js").replace("__FILES__", &files.to_string())).await?;
        // Muse mengunggah lampiran dulu; tombol kirim yang ditekan terlalu cepat diabaikan.
        time::sleep(Duration::from_secs(6)).await;
        act(&lease.win, include_str!("scripts/submit.js")).await
    }

    async fn open_invite(&self, id: &str, url: url::Url) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        lease.win.navigate(url).map_err(|_| EngineError::PageChanged)?;
        self.present(id)
    }

    async fn connect(&self, id: &str, step: &Value) -> Result<Value, EngineError> {
        let lease = self.lease(id).await?;
        let moving = lease.window.moving.clone();
        let _moving = moving.lock().await;
        if self.asking(id) {
            return Err(EngineError::InGroup);
        }
        // Tandai jendela tidak lagi di obrolan utama, agar chat biasa kembali ke sana dulu.
        lease.window.with(|s| s.group = Some(String::new())).ok_or(EngineError::Timeout)?;
        let url = match step["do"].as_str() {
            Some("link" | "pending" | "confirm") => Some(format!("{HOME}connections")),
            Some("read") => step["url"].as_str().map(str::to_string),
            // Menerima undangan hanya di halaman undangan yang sudah ditampilkan ke pemilik.
            _ => None,
        };
        if let Some(url) = url {
            let url = url.parse().map_err(|_| EngineError::PageChanged)?;
            lease.win.navigate(url).map_err(|_| EngineError::PageChanged)?;
            time::sleep(Duration::from_secs(1)).await;
        }
        let js = include_str!("scripts/connect.js").replace("__STEP__", &step.to_string());
        let mut seen = Value::Null;
        for _ in 0..60 {
            if on_muse(&lease.win) {
                if let Ok(value) = eval(&lease.win, &js).await {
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

    async fn show_pip(&self, id: &str) -> Result<(), EngineError> {
        // Jendela kecil terpisah ditolak: tombol Mini membuka akun menyatu di jendela utama.
        let _lease = self.lease(id).await?;
        self.present(id)
    }

    async fn show_login(&self, id: &str) -> Result<(), EngineError> {
        let _lease = self.lease(id).await?;
        self.present(id)
    }

    async fn show_window(&self, id: &str, group: Option<&str>) -> Result<(), EngineError> {
        let started = std::time::Instant::now();
        let warm = self.app.get_webview(&label(id)).is_some() && self.slots.lock().contains_key(id);
        if !warm {
            // Akun dingin: buka dulu (reload SPA tak terhindarkan), baru tampilkan.
            let _lease = self.lease(id).await?;
        } else if let Some(slot) = self.slots.lock().get_mut(id) {
            slot.last_used_ms = now_ms();
        }
        // Toggle visibilitas seketika; jangan tunggu ready()/go_home().
        self.present(id)?;
        self.log_switch("show", warm, started);
        // Sesi kedaluwarsa terlihat dari host login; laporkan tanpa menunggu DOM.
        if let Some(view) = self.app.get_webview(&label(id)) {
            if !on_muse(&view) && view.url().is_ok_and(|u| u.scheme() == "https" && allowed(&u)) {
                return Err(EngineError::NeedsLogin);
            }
        }
        // Bereskan obrolan (keluar side chat grup / verifikasi grup) di latar
        // setelah tampil. Jalur kirim grup tetap fail-closed lewat in_group/ask.
        let engine = self.clone();
        let (id, group) = (id.to_string(), group.map(str::to_string));
        tokio::spawn(async move {
            let settled = match &group {
                Some(group) => engine.in_group(&id, group).await.map(|_| ()),
                None => match engine.personal(&id, true).await {
                    Ok(lease) => ready(&lease).await.map(|_| ()),
                    Err(e) => Err(e),
                },
            };
            if let Err(e) = settled {
                eprintln!("penyelesaian latar setelah switch gagal: {e:?}");
            }
        });
        Ok(())
    }

    async fn reap_idle(&self) {
        // Dua akun terakhir dipakai hidup permanen selama aplikasi jalan;
        // reap hanya akun ketiga ke atas yang menganggur lama.
        let now = now_ms();
        let shown = self.shell.lock().unwrap().account.clone();
        let stale: Vec<String> = {
            let slots = self.slots.lock();
            let items: Vec<(String, i64, bool)> = slots
                .iter()
                .map(|(id, s)| {
                    (
                        id.clone(),
                        s.last_used_ms,
                        s.busy == 0
                            && s.viewers == 0
                            && !s.asking
                            && now - s.last_used_ms > 90_000
                            && now - s.opened_ms > 90_000,
                    )
                })
                .collect();
            reap_candidates(items, shown.as_deref())
        };
        for id in stale {
            let _ = self.close(&id).await;
        }
    }

    fn set_layout(&self, covered: bool, folded: bool) {
        {
            let mut shell = self.shell.lock().unwrap();
            shell.covered = covered;
            shell.folded = folded;
        }
        apply_layout(&self.app, &self.shell);
    }

    async fn remove(&self, id: &str) -> Result<(), EngineError> {
        let _opening = self.opening.lock().await;
        self.close(id).await?;
        let dir = self.profiles.join(id);
        // WebView2 melepas filenya beberapa detik setelah jendela ditutup.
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
        let found = lease.win.cookies_for_url(HOME.parse().expect("URL tetap"));
        let found = found.map_err(|_| EngineError::Timeout)?;
        Ok(found
            .iter()
            .map(|c| SavedCookie {
                name: c.name().into(),
                value: c.value().into(),
                domain: c.domain().unwrap_or("muse.ai").into(),
                path: c.path().unwrap_or("/").into(),
                secure: c.secure().unwrap_or(true),
                http_only: c.http_only().unwrap_or(true),
                expires: c.expires_datetime().map(OffsetDateTime::unix_timestamp),
            })
            .collect())
    }

    async fn set_cookies(&self, id: &str, cookies: Vec<SavedCookie>) -> Result<(), EngineError> {
        let lease = self.lease(id).await?;
        for c in cookies {
            let mut cookie = Cookie::build((c.name, c.value))
                .domain(c.domain)
                .path(c.path)
                .secure(c.secure)
                .http_only(c.http_only);
            if let Some(at) = c.expires.and_then(|s| OffsetDateTime::from_unix_timestamp(s).ok()) {
                cookie = cookie.expires(at);
            }
            lease.win.set_cookie(cookie.build()).map_err(|_| EngineError::Timeout)?;
        }
        lease.win.navigate(HOME.parse().expect("URL tetap")).map_err(|_| EngineError::Timeout)
    }
}

/// Akun yang boleh ditutup reap: di luar `KEEP_WARM` terakhir dipakai,
/// memenuhi syarat menganggur, dan tidak sedang ditampilkan.
fn reap_candidates(mut items: Vec<(String, i64, bool)>, shown: Option<&str>) -> Vec<String> {
    items.sort_by_key(|(_, last_used, _)| std::cmp::Reverse(*last_used));
    items
        .into_iter()
        .skip(KEEP_WARM)
        .filter(|(id, _, eligible)| *eligible && shown != Some(id.as_str()))
        .map(|(id, _, _)| id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_tasks_cannot_change_reopened_window() {
        let slots = Slots::default();
        let id = String::from("akun");
        let old = Slot { busy: 1, viewers: 1, ..Default::default() };
        let window = WindowSlot { slots: slots.clone(), id: id.clone(), moving: old.moving.clone() };
        slots.lock().insert(id.clone(), old);
        let mark = window.mark(|s| s.viewers -= 1);
        slots.lock().insert(id.clone(), Slot::default());
        drop(mark);
        assert!(window.with(release).is_none());
        assert_eq!(slots.lock()[&id].last_used_ms, 0);
    }

    #[test]
    fn reap_keeps_two_most_recent_accounts() {
        let item = |id: &str, used: i64| (id.to_string(), used, true);
        // Dua terakhir dipakai tidak pernah ditutup, walau menganggur lama.
        assert!(reap_candidates(vec![item("a", 300), item("b", 200)], None).is_empty());
        // Akun ketiga ke atas yang menganggur ditutup; yang tampil dilindungi.
        let three = vec![item("a", 300), item("b", 200), item("c", 100)];
        assert_eq!(reap_candidates(three.clone(), None), vec!["c".to_string()]);
        assert!(reap_candidates(three, Some("c")).is_empty());
        // Akun sibuk/dilihat (tidak memenuhi syarat) tidak ditutup.
        let busy = vec![item("a", 300), item("b", 200), ("c".to_string(), 100, false)];
        assert!(reap_candidates(busy, None).is_empty());
    }

    #[test]
    fn slots_recover_after_panic() {
        let slots = Slots::default();
        let _ = std::panic::catch_unwind(|| {
            let _guard = slots.lock();
            panic!("uji");
        });
        assert!(slots.0.is_poisoned());
        assert!(slots.lock().is_empty());
        assert!(!slots.0.is_poisoned());
    }

    #[test]
    fn group_chat_is_recognized_by_its_question() {
        let message = |id: &str, role: &str, text: &str| Message {
            id: id.into(),
            role: role.into(),
            text: text.into(),
        };
        let chat = |messages| Chat { messages, ..Default::default() };
        let asked = message("sementara", "user", "Setuju?");
        assert!(same_chat(&chat(vec![message("server", "user", "Setuju?")]), &asked));
        assert!(same_chat(&chat(vec![message("sementara", "user", "Setuju? (diubah)")]), &asked));
        assert!(!same_chat(&chat(vec![message("lain", "assistant", "Setuju?")]), &asked));
        let blank = message("", "user", "Setuju?");
        assert!(!same_chat(&chat(vec![message("", "user", "Pribadi")]), &blank));
    }

    #[test]
    fn only_muse_and_login_hosts_are_allowed() {
        for url in [
            "https://muse.ai/",
            "https://www.facebook.com/login",
            "https://auth.meta.com/hatch/session/bootstrap/",
            "https://agent.meta.ai/oidc/start",
            "about:blank",
        ] {
            assert!(allowed(&url.parse().unwrap()), "{url}");
        }
        for url in [
            "http://muse.ai/",
            "https://evilmuse.ai/",
            "https://muse.ai.evil.example/",
            "https://example.com/?muse.ai",
            "https://www.meta.ai/",
            "file:///C:/Windows",
        ] {
            assert!(!allowed(&url.parse().unwrap()), "{url}");
        }
    }

    #[test]
    fn quota_and_chat_are_mapped() {
        let value = serde_json::json!({
            "ok": true, "loggedIn": true, "planLabel": "Free plan", "planValue": "40% used",
            "planUsedPercent": 40, "resetText": null, "extraValue": "0% used", "extraUsedPercent": 0
        });
        let quota = to_quota(value, 7).unwrap();
        assert_eq!(
            (quota.plan_used_percent, quota.extra_used_percent, quota.updated_at_ms),
            (Some(40), Some(0), 7)
        );
        assert!(to_quota(serde_json::json!({ "ok": true }), 7).is_none());

        let chat =
            to_chat(&serde_json::json!({ "working": true, "messages": [{ "role": "user", "text": "hai" }] }));
        assert!(chat.working && !chat.pending_approval);
        assert_eq!((chat.messages[0].role.as_str(), chat.messages[0].text.as_str()), ("user", "hai"));
    }
}
