//! Siaran halaman Muse lewat DevTools Protocol, dan masukan pengguna ke halaman itu.

#[cfg(windows)]
use crate::{engine::EngineError, muse::eval};
#[cfg(windows)]
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Deserialize;
use serde_json::{json, Value};
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use tauri::Webview;
#[cfg(windows)]
use tokio::{
    sync::{broadcast, mpsc, watch},
    task::JoinHandle,
    time::Instant,
};
#[cfg(windows)]
use webview2_com::{
    take_pwstr, CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR,
    DevToolsProtocolEventReceivedEventHandler,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Gambar JPEG halaman.
    Frame(Vec<u8>),
    /// Muse membuka jendela baru di laptop, misalnya untuk login Google.
    Popup,
    /// Tautan ke luar Muse, dibuka di perangkat pengguna.
    Link(String),
    /// Kursor sedang berada di kotak isian.
    Editing(bool),
    /// Teks yang disalin di halaman, untuk clipboard perangkat penonton.
    Clipboard(String),
    NetworkActivity(bool),
    End(&'static str),
}

pub trait View: Send + 'static {
    /// Aman dibatalkan di tengah jalan.
    fn next(&mut self) -> impl std::future::Future<Output = Event> + Send;
    fn input(&mut self, input: Input);
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Press {
    Down,
    Up,
    Move,
}

/// Satu-satunya perintah yang bisa dikirim perangkat. Perintah DevTools mentah tidak pernah diteruskan.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Input {
    NetworkActivity,
    Size { w: u32, h: u32, dpr: f64 },
    Mouse { kind: Press, x: f64, y: f64, held: bool, clicks: u8 },
    Wheel { x: f64, y: f64, dx: f64, dy: f64 },
    Key { down: bool, key: String, code: String, vk: u16, mods: u8 },
    Text { text: String },
}

impl Input {
    pub(crate) fn commands(self) -> Vec<(&'static str, Value)> {
        match self {
            Self::NetworkActivity => vec![],
            Self::Size { w, h, dpr } => {
                let (w, h) = (w.clamp(280, 2560), h.clamp(200, 2560));
                let scale = if dpr.is_finite() { dpr.clamp(1.0, 2.0) } else { 1.0 };
                vec![(
                    "Emulation.setDeviceMetricsOverride",
                    json!({ "width": w, "height": h, "deviceScaleFactor": scale, "mobile": false }),
                )]
            }
            Self::Mouse { kind, x, y, held, clicks } => {
                let name = match kind {
                    Press::Down => "mousePressed",
                    Press::Up => "mouseReleased",
                    Press::Move => "mouseMoved",
                };
                let button = if held || kind != Press::Move { "left" } else { "none" };
                vec![(
                    "Input.dispatchMouseEvent",
                    json!({
                        "type": name, "x": x, "y": y, "button": button,
                        "buttons": u8::from(held), "clickCount": clicks.min(3),
                    }),
                )]
            }
            Self::Wheel { x, y, dx, dy } => vec![(
                "Input.dispatchMouseEvent",
                json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy }),
            )],
            Self::Key { down, key, code, vk, mods } => {
                let mut event = json!({
                    "type": if down { "rawKeyDown" } else { "keyUp" },
                    "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": mods & 0b1111,
                });
                if down && key == "Enter" {
                    event["type"] = json!("keyDown");
                    event["text"] = json!("\r");
                }
                vec![("Input.dispatchKeyEvent", event)]
            }
            Self::Text { text } => {
                vec![("Input.insertText", json!({ "text": text.chars().take(50_000).collect::<String>() }))]
            }
        }
    }
}

#[cfg(windows)]
#[derive(Debug, Clone)]
pub struct Frame {
    session: i64,
    jpeg: Vec<u8>,
}

#[cfg(windows)]
fn parse_frame(json: &str) -> Option<Frame> {
    let event: Value = serde_json::from_str(json).ok()?;
    Some(Frame {
        session: event["sessionId"].as_i64()?,
        jpeg: STANDARD.decode(event["data"].as_str()?).ok()?,
    })
}

#[cfg(windows)]
/// Saluran milik satu jendela akun, hidup selama jendelanya hidup.
pub struct Screen {
    frames: watch::Receiver<Option<Frame>>,
    pub notes: broadcast::Sender<Event>,
}

#[cfg(windows)]
impl Screen {
    pub fn new(win: &Webview, notes: broadcast::Sender<Event>) -> tauri::Result<Self> {
        let (tx, frames) = watch::channel(None);
        win.with_webview(move |webview| {
            let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut text = Default::default();
                // SAFETY: `text` adalah tempat tulis yang sah; `take_pwstr` mengambil alih dan membebaskannya.
                let text = unsafe {
                    args.ParameterObjectAsJson(&mut text)?;
                    take_pwstr(text)
                };
                if let Some(frame) = parse_frame(&text) {
                    let _ = tx.send(Some(frame));
                }
                Ok(())
            }));
            // SAFETY: dipanggil di utas antarmuka, seperti yang diwajibkan WebView2.
            let result = unsafe {
                webview.controller().CoreWebView2().and_then(|core| {
                    let name = CoTaskMemPWSTR::from("Page.screencastFrame");
                    let receiver = core.GetDevToolsProtocolEventReceiver(*name.as_ref().as_pcwstr())?;
                    let mut token = 0;
                    receiver.add_DevToolsProtocolEventReceived(&handler, &mut token)?;
                    // Penerima harus hidup selama jendela; dilepas bersama prosesnya.
                    std::mem::forget(receiver);
                    Ok(())
                })
            };
            if let Err(e) = result {
                eprintln!("siaran halaman tidak tersedia: {e}");
            }
        })?;
        Ok(Self { frames, notes })
    }
}

#[cfg(windows)]
fn call(win: &Webview, method: &'static str, params: &Value) {
    let params = params.to_string();
    let _ = win.with_webview(move |webview| {
        let (name, params) = (CoTaskMemPWSTR::from(method), CoTaskMemPWSTR::from(params.as_str()));
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, _| {
            if let Err(e) = status {
                eprintln!("{method}: {e}");
            }
            Ok(())
        }));
        // SAFETY: dipanggil di utas antarmuka; kedua teks hidup sampai panggilan selesai.
        let _ = unsafe {
            webview.controller().CoreWebView2().and_then(|core| {
                core.CallDevToolsProtocolMethod(
                    *name.as_ref().as_pcwstr(),
                    *params.as_ref().as_pcwstr(),
                    &handler,
                )
            })
        };
    });
}

#[cfg(windows)]
/// Keadaan halaman: apakah layar login tampil, dan apakah kursor ada di kotak isian.
const PROBE: &str = r#"(window.__mwFastUntil = Date.now() + 4000, JSON.stringify({
  login: Boolean(document.querySelector('[data-testid="native-auth-access-pane"], input[type="password"]')),
  editing: Boolean(document.activeElement?.matches('input, textarea, [contenteditable="true"], [role="textbox"]')),
}))"#;

#[cfg(windows)]
/// Jendela Muse aslinya lebar, dengan panel status di samping obrolan. Setelah halaman dipersempit untuk siaran,
/// panel itu menutupi obrolan, dan Muse tidak selalu menutupnya sendiri.
async fn uncover(win: Webview, on_muse: fn(&Webview) -> bool) {
    let mut found = false;
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if !on_muse(&win) {
            continue;
        }
        // Escape pertama bisa hanya menutup keterangan tombol, jadi diulang sampai panelnya hilang.
        match eval(&win, include_str!("scripts/status_panel.js")).await {
            Ok(state) if state["open"] == true => found = true,
            // Setelah itu berhenti, agar panel yang dibuka pengguna tidak ikut ditutup.
            Ok(_) if found => return,
            _ => {}
        }
    }
}

#[cfg(windows)]
/// Jeda antargambar, agar animasi halaman tidak menghabiskan kuota data.
const FRAME_GAP: Duration = Duration::from_millis(60);
#[cfg(windows)]
/// Penonton di laptop yang sama tidak membayar kuota data, jadi gambarnya penuh dan cepat.
const FRAME_GAP_LOCAL: Duration = Duration::from_millis(100);

#[cfg(windows)]
/// Satu penonton. `lease` menjaga jendela tetap terbuka selama disiarkan.
pub struct LiveView<L> {
    win: Webview,
    frames: watch::Receiver<Option<Frame>>,
    events: mpsc::Receiver<Event>,
    /// Gambar terakhir yang belum dikonfirmasi, dan kapan boleh dikonfirmasi.
    shown: Option<(i64, Instant)>,
    /// Bernilai salah setelah penonton lain mengambil alih.
    active: Box<dyn Fn() -> bool + Send + Sync>,
    tasks: [JoinHandle<()>; 2],
    on_muse: fn(&Webview) -> bool,
    frame_gap: Duration,
    width: u32,
    uncover: Option<JoinHandle<()>>,
    activity: Option<JoinHandle<()>>,
    feedback: mpsc::Sender<Event>,
    _lease: L,
}

#[cfg(windows)]
impl<L: Send + 'static> LiveView<L> {
    pub fn start(
        win: Webview,
        screen: &Screen,
        on_muse: fn(&Webview) -> bool,
        active: Box<dyn Fn() -> bool + Send + Sync>,
        local: bool,
        lease: L,
    ) -> Result<Self, EngineError> {
        let mut frames = screen.frames.clone();
        frames.mark_unchanged();
        let (tx, events) = mpsc::channel(16);
        let feedback = tx.clone();
        let mut notes = screen.notes.subscribe();
        let relay = tx.clone();
        let forward = tokio::spawn(async move {
            while let Ok(note) = notes.recv().await {
                if relay.send(note).await.is_err() {
                    break;
                }
            }
        });
        let page = win.clone();
        // Layar login tidak pernah disiarkan, agar kata sandi hanya diketik di laptop.
        let watch = tokio::spawn(async move {
            let mut editing = false;
            loop {
                if !on_muse(&page) {
                    let _ = tx.send(Event::End("perlu_login")).await;
                    break;
                }
                if let Ok(state) = eval(&page, PROBE).await {
                    if state["login"] == true {
                        let _ = tx.send(Event::End("perlu_login")).await;
                        break;
                    }
                    if editing != (state["editing"] == true) {
                        editing = !editing;
                        let _ = tx.send(Event::Editing(editing)).await;
                    }
                }
                tokio::time::sleep(Duration::from_millis(3000)).await;
            }
        });
        call(&win, "Page.enable", &json!({}));
        call(&win, "Emulation.setFocusEmulationEnabled", &json!({ "enabled": true }));
        // Penonton sebelumnya bisa masih terhubung. Mulai sekali, ukuran mengikuti halaman.
        call(&win, "Page.stopScreencast", &json!({}));
        // Tile lokal cukup 10 fps kualitas 70 dengan ukuran dibatasi; penonton jauh seperti semula.
        let cast = if local {
            json!({ "format": "jpeg", "quality": 70, "maxWidth": 1280, "maxHeight": 900 })
        } else {
            json!({ "format": "jpeg", "quality": 70 })
        };
        call(&win, "Page.startScreencast", &cast);
        Ok(Self {
            win,
            frames,
            events,
            shown: None,
            active,
            tasks: [forward, watch],
            on_muse,
            frame_gap: if local { FRAME_GAP_LOCAL } else { FRAME_GAP },
            width: 0,
            uncover: None,
            activity: None,
            feedback,
            _lease: lease,
        })
    }
}

#[cfg(windows)]
impl<L: Send + 'static> View for LiveView<L> {
    async fn next(&mut self) -> Event {
        loop {
            if !(self.active)() {
                return Event::End("dipindah");
            }
            tokio::select! {
                biased;
                event = self.events.recv() => return event.unwrap_or(Event::End("putus")),
                changed = self.frames.changed() => {
                    if changed.is_err() {
                        return Event::End("putus");
                    }
                    if let Some(frame) = self.frames.borrow_and_update().clone() {
                        self.shown = Some((frame.session, Instant::now() + self.frame_gap));
                        return Event::Frame(frame.jpeg);
                    }
                }
                // Halaman baru mengirim gambar berikutnya setelah yang ini dikonfirmasi.
                () = tokio::time::sleep_until(self.shown.map_or_else(Instant::now, |s| s.1)), if self.shown.is_some() => {
                    if let Some((session, _)) = self.shown.take() {
                        call(&self.win, "Page.screencastFrameAck", &json!({ "sessionId": session }));
                    }
                }
                () = tokio::time::sleep(Duration::from_secs(1)) => {}
            }
        }
    }

    fn input(&mut self, input: Input) {
        if !(self.active)() || self.tasks[1].is_finished() {
            return;
        }
        if let Input::NetworkActivity = input {
            if self.activity.as_ref().is_some_and(|task| !task.is_finished()) {
                return;
            }
            if let Some(task) = self.uncover.take() {
                task.abort();
            }
            let win = self.win.clone();
            let on_muse = self.on_muse;
            let feedback = self.feedback.clone();
            self.activity = Some(tokio::spawn(async move {
                let mut found = false;
                for attempt in 0..12 {
                    if !on_muse(&win) {
                        break;
                    }
                    let js = include_str!("scripts/network_activity.js")
                        .replace("__OPEN_PANEL__", if attempt == 0 { "true" } else { "false" });
                    let Ok(state) = eval(&win, &js).await else { break };
                    match state["status"].as_str() {
                        Some("selected" | "open") => {
                            found = true;
                            break;
                        }
                        Some("waiting") => tokio::time::sleep(Duration::from_millis(300)).await,
                        _ => break,
                    }
                }
                let _ = feedback.send(Event::NetworkActivity(found)).await;
            }));
            return;
        }
        // Papan ketik ponsel hanya mengubah tinggi, jadi panel yang sengaja dibuka tidak ikut tertutup.
        if let Input::Size { w, .. } = input {
            if self.width != w && self.activity.is_none() {
                self.width = w;
                if let Some(task) = self.uncover.take() {
                    task.abort();
                }
                self.uncover = Some(tokio::spawn(uncover(self.win.clone(), self.on_muse)));
            }
        }
        for (method, params) in input.commands() {
            call(&self.win, method, &params);
        }
    }
}

#[cfg(windows)]
impl<L> Drop for LiveView<L> {
    fn drop(&mut self) {
        for task in [self.uncover.take(), self.activity.take()].into_iter().flatten() {
            task.abort();
        }
        for task in &self.tasks {
            task.abort();
        }
        if (self.active)() {
            call(&self.win, "Page.stopScreencast", &json!({}));
            call(&self.win, "Emulation.clearDeviceMetricsOverride", &json!({}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Input, serde_json::Error> {
        serde_json::from_str(text)
    }

    #[test]
    fn resize_is_clamped_without_restarting_stream() {
        let commands = parse(r#"{"t":"size","w":99999,"h":1,"dpr":9}"#).unwrap().commands();
        assert_eq!(commands[0].1["width"], 2560);
        assert_eq!(commands[0].1["height"], 200);
        assert_eq!(commands[0].1["deviceScaleFactor"], 2.0);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].0, "Emulation.setDeviceMetricsOverride");
    }

    #[test]
    fn click_and_text_become_commands() {
        let click = parse(r#"{"t":"mouse","kind":"down","x":5,"y":6,"held":true,"clicks":1}"#).unwrap();
        let (method, params) = click.commands().remove(0);
        assert_eq!(
            (method, &params["type"], &params["button"]),
            ("Input.dispatchMouseEvent", &json!("mousePressed"), &json!("left"))
        );
        let (method, params) = parse(r#"{"t":"text","text":"héllo 😀"}"#).unwrap().commands().remove(0);
        assert_eq!((method, &params["text"]), ("Input.insertText", &json!("héllo 😀")));
    }

    #[test]
    fn enter_carries_text() {
        let key = parse(r#"{"t":"key","down":true,"key":"Enter","code":"Enter","vk":13,"mods":0}"#).unwrap();
        let params = &key.commands()[0].1;
        assert_eq!((&params["type"], &params["text"]), (&json!("keyDown"), &json!("\r")));
    }

    #[test]
    fn raw_devtools_commands_are_refused() {
        assert!(parse(r#"{"t":"Runtime.evaluate","expression":"document.cookie"}"#).is_err());
        assert!(parse(r#"{"method":"Network.getAllCookies"}"#).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn frame_is_decoded() {
        let frame = parse_frame(r#"{"data":"/9j/","sessionId":3,"metadata":{}}"#).unwrap();
        assert_eq!((frame.session, frame.jpeg), (3, vec![0xff, 0xd8, 0xff]));
        assert!(parse_frame("{}").is_none());
    }
}
