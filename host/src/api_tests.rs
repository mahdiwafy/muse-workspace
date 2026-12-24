use super::*;
use crate::{
    engine::{ActivityAlert, Chat, EngineError, Message},
    view::Input,
};
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use muse_core::{
    alert::Alert,
    backup::SavedCookie,
    model::{Quota, Task},
};
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tower::ServiceExt;

const LOCAL: &str = "localhost:7878";
const REMOTE: &str = "laptop.contoh.ts.net";

/// (proxy atau endpoint, negara)
type AppliedPlan = (String, String);
/// VPN global, akun yang dikecualikan, dan VPN khusus akun.
type AppliedNetwork = (Option<AppliedPlan>, Vec<String>, Vec<(String, AppliedPlan)>);

#[derive(Default)]
struct Fake {
    expired: AtomicBool,
    broken: AtomicBool,
    sending: AtomicBool,
    overlapped: AtomicBool,
    sent: Mutex<Vec<String>>,
    inputs: Arc<Mutex<Vec<Input>>>,
    /// (akun, pesan lanjutan, pesan bila obrolan baru)
    asked: Mutex<Vec<(String, String, String)>>,
    /// Akun yang tidak menjawab.
    silent: Mutex<Option<String>>,
    slow: AtomicBool,
    group_open: AtomicBool,
    pending: Mutex<Vec<ActivityAlert>>,
    vpn_asked: Mutex<Vec<String>>,
    vpn_ready: AtomicBool,
    shown: Mutex<Vec<String>>,
    filled: Mutex<Vec<String>>,
    network: Mutex<AppliedNetwork>,
    toasts: Mutex<Vec<(String, String, String)>>,
    cookies_set: Mutex<Vec<(String, Vec<SavedCookie>)>>,
    /// Akun yang dipindah ke obrolan utama.
    main_chats: Mutex<Vec<String>>,
    /// (akun, grup, judul, pesan lanjutan, pesan bila obrolan baru)
    group_sent: Mutex<Vec<(String, String, String, String, String)>>,
}

impl Fake {
    fn check(&self) -> Result<(), EngineError> {
        if self.expired.load(Ordering::SeqCst) {
            return Err(EngineError::NeedsLogin);
        }
        if self.broken.load(Ordering::SeqCst) {
            return Err(EngineError::PageChanged);
        }
        Ok(())
    }
}

struct FakeView(Arc<Mutex<Vec<Input>>>, bool);

impl View for FakeView {
    async fn next(&mut self) -> Event {
        if !std::mem::replace(&mut self.1, true) {
            return Event::Frame(vec![0xff, 0xd8]);
        }
        std::future::pending().await
    }
    fn input(&mut self, input: Input) {
        self.0.lock().unwrap().push(input);
    }
}

impl Engine for Fake {
    type View = FakeView;

    async fn auto_approve(&self) {}

    async fn view(&self, _: &str, group: Option<&str>, _: bool) -> Result<FakeView, EngineError> {
        self.check()?;
        if group.is_some() && !self.group_open.load(Ordering::SeqCst) {
            return Err(EngineError::GroupClosed);
        }
        Ok(FakeView(self.inputs.clone(), false))
    }
    fn approvals(&self, _: &str) -> Vec<String> {
        vec!["menunggu".into()]
    }
    async fn quota(&self, _: &str) -> Result<Quota, EngineError> {
        self.check()?;
        Ok(Quota { plan_used_percent: Some(40), updated_at_ms: 5, ..Default::default() })
    }
    async fn read(&self, _: &str) -> Result<Chat, EngineError> {
        self.check()?;
        let message = Message { id: "1".into(), role: "user".into(), text: "resep soto".into() };
        Ok(Chat { messages: vec![message], ..Default::default() })
    }
    async fn send(&self, _: &str, text: &str) -> Result<(), EngineError> {
        self.check()?;
        if self.sending.swap(true, Ordering::SeqCst) {
            self.overlapped.store(true, Ordering::SeqCst);
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
        self.sending.store(false, Ordering::SeqCst);
        self.sent.lock().unwrap().push(text.into());
        Ok(())
    }
    async fn ask(
        &self,
        id: &str,
        _: &str,
        _: &str,
        text: &str,
        fresh: &str,
        _: Option<crate::engine::GroupSideChat>,
    ) -> Result<(String, Option<crate::engine::Message>), EngineError> {
        self.asked.lock().unwrap().push((id.into(), text.into(), fresh.into()));
        if self.slow.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.silent.lock().unwrap().as_deref() == Some(id) {
            return Err(EngineError::NeedsLogin);
        }
        let anchor = Message { id: "penanda".into(), role: "user".into(), text: text.into() };
        Ok((format!("jawaban ke-{}", self.asked.lock().unwrap().len()), Some(anchor)))
    }
    async fn group_send(
        &self,
        id: &str,
        group: &str,
        title: &str,
        text: &str,
        fresh: &str,
        _: Option<crate::engine::GroupSideChat>,
        files: &Value,
    ) -> Result<Option<Message>, EngineError> {
        self.check()?;
        if let Some(name) = files[0]["name"].as_str() {
            self.shown.lock().unwrap().push(format!("berkas:{name}"));
        }
        self.group_sent.lock().unwrap().push((
            id.into(),
            group.into(),
            title.into(),
            text.into(),
            fresh.into(),
        ));
        Ok(Some(Message { id: "penanda-grup".into(), role: "user".into(), text: text.into() }))
    }
    async fn set_network(&self, routes: net::Routes) {
        let show = |p: Plan| match p.route {
            Route::Proxy(url) => (url, p.country),
            Route::WireGuard(w) => (w.endpoint, p.country),
        };
        let own = routes.own.into_iter().map(|(id, p)| (id, show(p))).collect();
        *self.network.lock().unwrap() = (routes.global.map(show), routes.direct, own);
    }
    async fn vpn_requests(&self) -> Vec<String> {
        std::mem::take(&mut self.vpn_asked.lock().unwrap())
    }
    async fn test_network(&self, _: Option<&str>) -> Result<net::Exit, EngineError> {
        if self.vpn_ready.load(Ordering::SeqCst) {
            return Ok(net::Exit { ip: "203.0.113.5".into(), country: "US".into() });
        }
        Err(EngineError::Network("negara_lain"))
    }
    async fn install_vpn(&self) -> Result<(), EngineError> {
        Ok(())
    }
    fn vpn_installed(&self) -> bool {
        true
    }
    async fn fill(&self, _: &str, text: &str) -> Result<(), EngineError> {
        self.check()?;
        self.filled.lock().unwrap().push(text.into());
        Ok(())
    }
    async fn export(&self, id: &str) -> Result<Vec<Message>, EngineError> {
        Ok(self.read(id).await?.messages)
    }
    async fn tasks(&self, _: &str) -> Result<Vec<Task>, EngineError> {
        self.check()?;
        Ok(vec![Task { title: "Cek laporan".into(), repeat: "Daily".into(), ..Default::default() }])
    }
    async fn alerts(&self) -> Vec<ActivityAlert> {
        std::mem::take(&mut self.pending.lock().unwrap())
    }
    async fn warm_up(&self, _: Vec<String>) {}
    async fn show_window(&self, id: &str, _: Option<&str>) -> Result<(), EngineError> {
        self.show_login(id).await
    }
    async fn reap_idle(&self) {}
    fn set_layout(&self, _: bool, _: bool) {}
    fn notify(&self, title: &str, body: &str, hash: &str) {
        self.toasts.lock().unwrap().push((title.into(), body.into(), hash.into()));
    }
    async fn new_chat(&self, _: &str) -> Result<(), EngineError> {
        self.check()
    }
    async fn main_chat(&self, id: &str) -> Result<(), EngineError> {
        self.main_chats.lock().unwrap().push(id.into());
        Ok(())
    }
    async fn glance(&self) -> Vec<(String, Value)> {
        self.shown.lock().unwrap().iter().map(|id| (id.clone(), json!({ "working": true }))).collect()
    }
    async fn peer_states(&self) -> Vec<(String, Value)> {
        Vec::new()
    }
    async fn show_peers(&self, id: &str, _: Option<&str>, _: bool, _: bool) -> Result<(), EngineError> {
        self.show_login(id).await
    }
    async fn peer_chat(&self, id: &str, contact: &str, file: &Value) -> Result<Value, EngineError> {
        self.check()?;
        if !file.is_null() {
            return Ok(
                serde_json::json!({ "file": { "name": file["name"], "data": "data:text/plain;base64,aGk=" } }),
            );
        }
        let message =
            serde_json::json!({"id": id, "from": contact, "mine": false, "time": "", "text": "SIAP"});
        Ok(serde_json::json!({ "messages": [message], "avatars": {} }))
    }
    async fn avatar(&self, _: &str) -> Option<String> {
        Some("data:image/webp;base64,AAAA".into())
    }
    async fn actions(&self, _: &str, click: &Value, _: bool) -> Result<Value, EngineError> {
        self.check()?;
        if !click.is_null() {
            self.shown.lock().unwrap().push(format!("klik:{}", click["label"].as_str().unwrap_or_default()));
        }
        Ok(serde_json::json!({ "approvals": [], "replies": ["Iya"] }))
    }
    async fn send_files(&self, id: &str, text: &str, files: &Value) -> Result<(), EngineError> {
        self.shown.lock().unwrap().push(format!("berkas:{}", files[0]["name"].as_str().unwrap_or_default()));
        self.send(id, text).await
    }
    async fn connect(&self, id: &str, step: &Value) -> Result<Value, EngineError> {
        self.check()?;
        let act = step["do"].as_str().unwrap_or_default();
        self.filled.lock().unwrap().push(format!("{act}:{id}"));
        // Sebelum diterima belum ada yang menunggu konfirmasi ketua.
        let name = match act {
            "pending" if step["wait"] != true => Value::Null,
            "pending" => "Anggota".into(),
            _ => "Ketua".into(),
        };
        Ok(serde_json::json!({ "link": "https://muse.ai/peer/accept#abc", "name": name, "detail": "izin" }))
    }
    async fn open_invite(&self, id: &str, _: url::Url) -> Result<(), EngineError> {
        self.show_login(id).await
    }
    async fn show_pip(&self, id: &str) -> Result<(), EngineError> {
        self.show_login(id).await
    }
    async fn show_login(&self, id: &str) -> Result<(), EngineError> {
        self.shown.lock().unwrap().push(id.into());
        Ok(())
    }
    async fn remove(&self, _: &str) -> Result<(), EngineError> {
        self.check()
    }
    async fn cookies(&self, _: &str) -> Result<Vec<SavedCookie>, EngineError> {
        Ok(vec![SavedCookie { name: "sid".into(), value: "rahasia-muse".into(), ..Default::default() }])
    }
    async fn set_cookies(&self, id: &str, cookies: Vec<SavedCookie>) -> Result<(), EngineError> {
        self.cookies_set.lock().unwrap().push((id.into(), cookies));
        Ok(())
    }
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into()
    }
}

struct Client {
    app: Arc<App<Fake>>,
    cookie: String,
    _dir: tempfile::TempDir,
}

impl Client {
    async fn unpaired() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let app = App::load(dir.path().join("data.json"), Fake::default()).unwrap();
        app.set_remote_host(Some(REMOTE.into()));
        Self { app, cookie: String::new(), _dir: dir }
    }

    async fn new() -> Self {
        let mut client = Self::unpaired().await;
        let code = client.app.new_code();
        let reply = client.post("/api/pair", json!({ "code": code, "name": "Uji" })).await;
        assert_eq!(reply.status, StatusCode::OK);
        let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
        client.cookie = cookie.split(';').next().unwrap().into();
        client
    }

    async fn raw(&self, request: Request<Body>) -> Reply {
        let response = router(self.app.clone()).oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        Reply { status, headers, bytes: response.into_body().collect().await.unwrap().to_bytes().into() }
    }

    fn request(&self, method: &str, path: &str, host: &str, body: Option<Value>) -> Request<Body> {
        let scheme = if host == REMOTE { "https" } else { "http" };
        Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, host)
            .header(header::ORIGIN, format!("{scheme}://{host}"))
            .header(header::COOKIE, &self.cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap()
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Reply {
        self.raw(self.request(method, path, LOCAL, body)).await
    }
    async fn get(&self, path: &str) -> Reply {
        self.call("GET", path, None).await
    }
    async fn post(&self, path: &str, body: Value) -> Reply {
        self.call("POST", path, Some(body)).await
    }
    async fn add(&self, alias: &str) -> String {
        let reply = self.post("/api/accounts", json!({ "alias": alias })).await;
        reply.json()["id"].as_str().expect("akun dibuat").into()
    }
}

#[tokio::test]
async fn api_needs_device() {
    let c = Client::unpaired().await;
    for (method, path) in [
        ("GET", "/api/state"),
        ("POST", "/api/accounts"),
        ("GET", "/api/accounts/x/chat"),
        ("POST", "/api/pairing"),
        ("POST", "/api/backup"),
    ] {
        assert_eq!(c.call(method, path, None).await.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[tokio::test]
async fn auto_approve_is_off_and_only_the_laptop_turns_it_on() {
    let c = Client::new().await;
    assert_eq!(c.get("/api/state").await.json()["auto_approve"], false);
    let body = Some(json!({ "auto_approve": true }));
    let remote = c.raw(c.request("PATCH", "/api/settings", REMOTE, body.clone())).await;
    assert_eq!(remote.status, StatusCode::FORBIDDEN);
    assert!(c.call("PATCH", "/api/settings", body).await.status.is_success());
    assert_eq!(c.get("/api/state").await.json()["auto_approve"], true);
}

#[tokio::test]
async fn wrong_code_is_rejected() {
    let c = Client::unpaired().await;
    assert_eq!(c.post("/api/pair", json!({ "code": "AAAAAAAA", "name": "x" })).await.status, 403);
    c.app.new_code();
    assert_eq!(c.post("/api/pair", json!({ "code": "SALAH", "name": "x" })).await.status, 403);
}

#[tokio::test]
async fn foreign_host_is_rejected() {
    let c = Client::new().await;
    let reply = c.raw(c.request("GET", "/api/state", "evil.example", None)).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(c.raw(c.request("GET", "/api/state", REMOTE, None)).await.status, StatusCode::OK);
}

#[tokio::test]
async fn foreign_origin_is_rejected() {
    let c = Client::new().await;
    for origin in [Some("https://evil.example"), Some("http://localhost:3000"), None] {
        let mut request = c.request("POST", "/api/accounts", LOCAL, Some(json!({ "alias": "x" })));
        request.headers_mut().remove(header::ORIGIN);
        if let Some(origin) = origin {
            request.headers_mut().insert(header::ORIGIN, origin.parse().unwrap());
        }
        assert_eq!(c.raw(request).await.status, StatusCode::FORBIDDEN, "{origin:?}");
    }
}

#[tokio::test]
async fn pair_cookie_is_safe() {
    let c = Client::unpaired().await;
    let code = c.app.new_code();
    let reply = c.post("/api/pair", json!({ "code": code, "name": "HP" })).await;
    let cookie = reply.headers[header::SET_COOKIE].to_str().unwrap();
    for part in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"] {
        assert!(cookie.contains(part), "{cookie}");
    }
}

#[tokio::test]
async fn expired_session_is_409_and_marks_account() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    c.post(&format!("/api/accounts/{id}/refresh"), json!({})).await;
    c.app.engine.expired.store(true, Ordering::SeqCst);
    let reply = c.post(&format!("/api/accounts/{id}/chat"), json!({ "text": "halo" })).await;
    assert_eq!((reply.status, &reply.json()["error"]), (StatusCode::CONFLICT, &json!("perlu_login")));
    let account = &c.get("/api/state").await.json()["accounts"][0];
    assert_eq!(account["logged_in"], false);
    assert_eq!(account["quota"]["plan_used_percent"], 40);
}

#[tokio::test]
async fn failed_refresh_keeps_quota() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    assert_eq!(c.post(&format!("/api/accounts/{id}/refresh"), json!({})).await.status, 200);
    c.app.engine.broken.store(true, Ordering::SeqCst);
    let reply = c.post(&format!("/api/accounts/{id}/refresh"), json!({})).await;
    assert_eq!((reply.status, &reply.json()["error"]), (StatusCode::BAD_GATEWAY, &json!("halaman_berubah")));
    let account = &c.get("/api/state").await.json()["accounts"][0];
    assert_eq!((&account["logged_in"], &account["quota"]["plan_used_percent"]), (&json!(true), &json!(40)));
}

#[tokio::test]
async fn sends_are_serialized() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let path = format!("/api/accounts/{id}/chat");
    let (a, b) =
        tokio::join!(c.post(&path, json!({ "text": "satu" })), c.post(&path, json!({ "text": "dua" })));
    assert_eq!((a.status, b.status), (StatusCode::OK, StatusCode::OK));
    assert_eq!(c.app.engine.sent.lock().unwrap().len(), 2);
    assert!(!c.app.engine.overlapped.load(Ordering::SeqCst));
}

#[tokio::test]
async fn skill_is_put_before_message() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let markdown = "---\nname: ringkas\ndescription: pendek\n---\nJawab singkat.";
    let skill = c.post("/api/skills", json!({ "markdown": markdown })).await.json();
    let body = json!({ "text": "Halo", "skill_id": skill["id"] });
    assert_eq!(c.post(&format!("/api/accounts/{id}/chat"), body).await.status, 200);
    assert_eq!(c.app.engine.sent.lock().unwrap()[0], "Jawab singkat.\n\n---\n\nHalo");
    let gone = json!({ "text": "Halo", "skill_id": "tidak-ada" });
    assert_eq!(c.post(&format!("/api/accounts/{id}/chat"), gone).await.status, 404);
}

#[tokio::test]
async fn peer_invites_only_open_official_links_for_the_chosen_account() {
    let c = Client::new().await;
    let id = c.add("Tujuan").await;
    let path = format!("/api/accounts/{id}/network/invite");
    for link in [
        "https://example.org/peer/accept#demo",
        "https://muse.ai/peer/accept#",
        "https://muse.ai/peer/accept#abc/def",
    ] {
        assert_eq!(c.post(&path, json!({"text":link})).await.status, 400);
    }
    assert!(c.app.engine.shown.lock().unwrap().is_empty());
    let link = "https://muse.ai/peer/accept#abc.de_f-0";
    assert_eq!(c.post(&path, json!({"text":link})).await.status, 200);
    assert_eq!(*c.app.engine.shown.lock().unwrap(), vec![id]);
    assert!(c.app.engine.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn peer_list_fresh_accepts_1_and_true() {
    // Klien lama (web 0.7.4, mungkin Android) mengirim fresh=1; serde_urlencoded
    // menolak "1" sebagai bool sehingga axum membalas 400 dan halaman Grup gagal
    // membaca kontak. Semua ejaan umum harus diterima.
    let c = Client::new().await;
    for q in ["?fresh=1", "?fresh=true", "?fresh=0", "?fresh=false", ""] {
        let reply = c.get(&format!("/api/network/peers{q}")).await;
        assert_eq!(reply.status, StatusCode::OK, "peers{q}");
    }
}

#[tokio::test]
async fn connecting_peers_never_accepts_on_its_own() {
    let c = Client::new().await;
    let (lead, member) = (c.add("Ketua").await, c.add("Anggota").await);
    let path = format!("/api/accounts/{member}/network/connect");
    assert_eq!(c.post(&path, json!({ "from": member })).await.status, 400);
    let found = c.post(&path, json!({ "from": lead })).await.json();
    assert_eq!(found, json!({ "name": "Ketua", "detail": "izin", "connected": null }));
    let steps = || c.app.engine.filled.lock().unwrap().clone();
    let asked = [format!("pending:{lead}"), format!("link:{lead}"), format!("read:{member}")];
    assert_eq!(steps(), asked);
    let found = c.post(&path, json!({ "from": lead, "accept": "Ketua" })).await.json();
    assert_eq!(found, json!({ "confirm": "Anggota" }));
    assert_eq!(steps()[3..], [format!("accept:{member}"), format!("pending:{lead}")]);
    assert_eq!(c.post(&path, json!({ "from": lead, "confirm": "Anggota" })).await.status, 200);
    assert_eq!(steps()[5], format!("confirm:{lead}"));
    assert!(c.app.engine.shown.lock().unwrap().is_empty(), "tidak ada jendela yang dibuka");
}

#[tokio::test]
async fn continue_never_submits() {
    let c = Client::new().await;
    let (from, to) = (c.add("Kerja").await, c.add("Riset").await);
    let path = format!("/api/accounts/{from}/continue");
    assert_eq!(c.post(&path, json!({})).await.status, 409, "belum ada akun lain yang login");
    c.post(&format!("/api/accounts/{to}/refresh"), json!({})).await;
    let reply = c.post(&path, json!({})).await.json();
    assert_eq!(reply["account_id"], json!(to));
    assert!(reply["draft"].as_str().unwrap().contains("resep soto"));
    assert!(c.app.engine.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn state_has_no_secrets() {
    let c = Client::new().await;
    let text = c.get("/api/state").await.text();
    assert!(text.contains("\"Uji\"") && !text.contains("token"), "{text}");
}

#[tokio::test]
async fn accounts_persist_and_validate() {
    let c = Client::new().await;
    assert_eq!(c.post("/api/accounts", json!({ "alias": "  " })).await.status, 400);
    let id = c.add(" Kerja ").await;
    let body = json!({ "pinned": true, "tags": ["a"] });
    assert_eq!(c.call("PATCH", &format!("/api/accounts/{id}"), Some(body)).await.status, 200);
    let saved = store::load(&c.app.path).unwrap();
    assert_eq!((saved.accounts[0].alias.as_str(), saved.accounts[0].pinned), ("Kerja", true));
    assert_eq!(c.call("DELETE", &format!("/api/accounts/{id}"), None).await.status, 200);
    assert!(store::load(&c.app.path).unwrap().accounts.is_empty());
    assert_eq!(c.get(&format!("/api/accounts/{id}/chat")).await.status, 404);
}

#[tokio::test]
async fn failed_session_removal_keeps_account() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    c.app.engine.broken.store(true, Ordering::SeqCst);
    assert_eq!(c.call("DELETE", &format!("/api/accounts/{id}"), None).await.status, 502);
    assert_eq!(c.get("/api/state").await.json()["accounts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn revoked_device_is_locked_out() {
    let c = Client::new().await;
    let id = c.get("/api/state").await.json()["devices"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(c.call("DELETE", &format!("/api/devices/{id}"), None).await.status, 200);
    assert_eq!(c.get("/api/state").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pairing_and_backup_are_local_only() {
    let c = Client::new().await;
    for path in [
        "/api/pairing",
        "/api/backup",
        "/api/restore",
        "/api/agents",
        "/api/agents/x/test",
        "/api/network/test",
        "/api/network/install",
        "/api/skills/scan",
        "/api/accounts/x/network",
        "/api/accounts/x/network/test",
    ] {
        let body = json!({ "passphrase": "kata sandi panjang", "file": "" });
        let remote = c.request("POST", path, REMOTE, Some(body.clone()));
        assert_eq!(c.raw(remote).await.status, StatusCode::FORBIDDEN, "{path}");
        // Permintaan dari Tailscale yang mengaku sebagai localhost.
        let mut spoofed = c.request("POST", path, LOCAL, Some(body));
        spoofed.headers_mut().insert("x-forwarded-for", "100.64.0.2".parse().unwrap());
        assert_eq!(c.raw(spoofed).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    let reply = c.post("/api/pairing", json!({})).await.json();
    assert_eq!(reply["code"].as_str().unwrap().len(), 8);
    assert_eq!(reply["url"], format!("https://{REMOTE}/#code={}", reply["code"].as_str().unwrap()));
    assert!(reply["qr"].as_str().unwrap().contains("<svg"));
}

#[tokio::test]
async fn backup_round_trip_adds_accounts() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    c.post(&format!("/api/accounts/{id}/refresh"), json!({})).await;
    assert_eq!(c.post("/api/backup", json!({ "passphrase": "pendek" })).await.status, 400);
    let file = c.post("/api/backup", json!({ "passphrase": "kata sandi panjang" })).await;
    assert_eq!(file.status, 200);
    assert!(!file.text().contains("rahasia-muse"));
    let file = STANDARD.encode(&file.bytes);

    let before = c.get("/api/state").await.text();
    let wrong = json!({ "passphrase": "kata sandi keliru", "file": file });
    assert_eq!(c.post("/api/restore", wrong).await.status, 400);
    assert_eq!(c.get("/api/state").await.text(), before);

    let right = json!({ "passphrase": "kata sandi panjang", "file": file });
    let reply = c.post("/api/restore", right).await;
    assert_eq!(
        (reply.status, reply.json()),
        (StatusCode::OK, json!({ "accounts": 1, "sessions": 1, "skills": 0, "prompts": 0 }))
    );
    let accounts = c.get("/api/state").await.json()["accounts"].clone();
    assert_eq!(accounts.as_array().unwrap().len(), 2);
    let set = c.app.engine.cookies_set.lock().unwrap();
    assert_eq!((json!(set[0].0), set[0].1[0].value.as_str()), (accounts[1]["id"].clone(), "rahasia-muse"));
    assert_ne!(accounts[1]["id"], json!(id));
}

#[tokio::test]
async fn static_files_have_csp() {
    let c = Client::unpaired().await;
    let page = c.get("/").await;
    assert_eq!(page.status, StatusCode::OK);
    let csp = page.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(csp.contains("default-src 'self'") && csp.contains("frame-ancestors 'none'"), "{csp}");
    let manifest = c.get("/manifest.webmanifest").await;
    assert_eq!(manifest.headers[header::CONTENT_TYPE], "application/manifest+json");
    for (path, kind) in [
        ("/app.js", "text/javascript; charset=utf-8"),
        ("/style.css", "text/css; charset=utf-8"),
        ("/fonts/jakarta.woff2", "font/woff2"),
    ] {
        let asset = c.get(path).await;
        assert_eq!(asset.status, StatusCode::OK, "{path}");
        assert_eq!(asset.headers[header::CONTENT_TYPE], kind);
    }
    assert_eq!(c.get("/api/tidak-ada").await.status, StatusCode::UNAUTHORIZED);
}

/// Server sungguhan, karena `oneshot` tidak mendukung WebSocket.
async fn open_view(
    c: &Client,
    path: &str,
    origin: Option<&str>,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    tokio_tungstenite::tungstenite::Error,
> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = router(c.app.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    let mut request = format!("ws://{address}/api/accounts/{path}").into_client_request().unwrap();
    request.headers_mut().insert(header::HOST, LOCAL.parse().unwrap());
    request.headers_mut().insert(header::COOKIE, c.cookie.parse().unwrap());
    if let Some(origin) = origin {
        request.headers_mut().insert(header::ORIGIN, origin.parse().unwrap());
    }
    Ok(tokio_tungstenite::connect_async(request).await?.0)
}

#[tokio::test]
async fn view_needs_same_origin() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    assert!(open_view(&c, &format!("{id}/view"), None).await.is_err());
    assert!(open_view(&c, &format!("{id}/view"), Some("https://evil.example")).await.is_err());
    assert!(open_view(&c, "tidak-ada/view", Some("http://localhost:7878")).await.is_err());
    let mut stranger = Client::unpaired().await;
    stranger.app = c.app.clone();
    assert!(open_view(&stranger, &format!("{id}/view"), Some("http://localhost:7878")).await.is_err());
}

#[tokio::test]
async fn view_streams_and_stops_when_device_is_revoked() {
    use futures_util::{SinkExt, StreamExt};
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let mut ws = open_view(&c, &format!("{id}/view"), Some("http://localhost:7878")).await.unwrap();
    assert_eq!(ws.next().await.unwrap().unwrap().into_data().as_ref(), [0xff, 0xd8]);
    ws.send(r#"{"t":"text","text":"hai"}"#.into()).await.unwrap();
    ws.send(r#"{"method":"Runtime.evaluate"}"#.into()).await.unwrap();

    while c.app.engine.inputs.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let device = c.get("/api/state").await.json()["devices"][0]["id"].as_str().unwrap().to_string();
    c.call("DELETE", &format!("/api/devices/{device}"), None).await;
    let end = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(end.into_text().unwrap().as_str(), r#"{"end":"belum_terhubung"}"#);
    assert_eq!(*c.app.engine.inputs.lock().unwrap(), [Input::Text { text: "hai".into() }]);
}

#[tokio::test]
async fn view_reports_expired_session() {
    use futures_util::StreamExt;
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    c.app.engine.expired.store(true, Ordering::SeqCst);
    let mut ws = open_view(&c, &format!("{id}/view"), Some("http://localhost:7878")).await.unwrap();
    let end = ws.next().await.unwrap().unwrap();
    assert_eq!(end.into_text().unwrap().as_str(), r#"{"end":"perlu_login"}"#);
}

#[tokio::test]
async fn view_can_show_the_group_chat() {
    use futures_util::StreamExt;
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    let outsider = c.add("Lain").await;
    let origin = Some("http://localhost:7878");
    assert!(open_view(&c, &format!("{outsider}/view?group={id}"), origin).await.is_err());
    assert!(open_view(&c, &format!("{}/view?group=tidak-ada", ids[0]), origin).await.is_err());

    let path = format!("{}/view?group={id}", ids[0]);
    let mut ws = open_view(&c, &path, origin).await.unwrap();
    let end = ws.next().await.unwrap().unwrap();
    assert_eq!(end.into_text().unwrap().as_str(), r#"{"end":"obrolan_grup_tertutup"}"#);
    c.app.engine.group_open.store(true, Ordering::SeqCst);
    let mut ws = open_view(&c, &path, origin).await.unwrap();
    assert_eq!(ws.next().await.unwrap().unwrap().into_data().as_ref(), [0xff, 0xd8]);
    assert_eq!(c.get(&format!("/api/groups/{id}")).await.json()["approvals"], json!(["menunggu"]));
}

async fn group(c: &Client, mode: &str) -> (String, [String; 2]) {
    let ids = [c.add("Kerja").await, c.add("Riset").await];
    let reply = c.post("/api/groups", json!({ "name": "Tim", "mode": mode, "members": ids })).await;
    (reply.json()["id"].as_str().expect("grup dibuat").into(), ids)
}

/// Menunggu putaran selesai, lalu mengembalikan pesannya.
async fn settled(c: &Client, id: &str) -> Vec<Value> {
    for _ in 0..2000 {
        if c.app.running.lock().unwrap().get(id).is_none_or(|t| t.is_finished()) {
            let data = c.app.data.lock().unwrap();
            let group = data.groups.iter().find(|g| g.id == id).unwrap();
            return group.messages.iter().map(|m| json!(m)).collect();
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("putaran tidak selesai");
}

#[tokio::test]
async fn group_parallel_asks_everyone_the_same() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    assert_eq!(c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await.status, 200);
    let messages = settled(&c, &id).await;
    assert_eq!(messages.len(), 3);
    assert!(messages.iter().all(|m| m["status"] == "done"));
    let asked = c.app.engine.asked.lock().unwrap().clone();
    assert!(ids.iter().all(|i| asked.iter().any(|a| a.0 == *i && a.1 == "Halo?" && a.2.ends_with("Halo?"))));
    let toast = c.app.engine.toasts.lock().unwrap()[0].clone();
    assert_eq!((toast.0.as_str(), toast.2), ("Tim selesai menjawab", format!("grup={id}")));
}

#[tokio::test]
async fn group_second_round_carries_what_others_said() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    for text in ["Satu?", "Dua?", "Tiga?"] {
        c.post(&format!("/api/groups/{id}/send"), json!({ "text": text })).await;
        settled(&c, &id).await;
    }
    let asked = c.app.engine.asked.lock().unwrap().clone();
    let mine: Vec<_> = asked.iter().filter(|a| a.0 == ids[0]).collect();
    let (second, third) = (mine[1], mine[2]);
    assert!(second.1.contains("### Riset\n> jawaban ke-") && second.1.ends_with("Dua?"));
    assert!(!second.1.contains("### Kerja") && !second.1.contains("Satu?"));
    assert!(second.2.contains("### Pemilik\n> Satu?") && second.2.contains("### Kerja"));
    // Yang sudah diterima tidak dikirim lagi.
    assert_eq!(third.1.matches("### Riset").count(), 1);
}

#[tokio::test]
async fn group_resends_what_a_failed_member_missed() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    let send = format!("/api/groups/{id}/send");
    *c.app.engine.silent.lock().unwrap() = Some(ids[1].clone());
    c.post(&send, json!({ "text": "Satu?" })).await;
    settled(&c, &id).await;
    *c.app.engine.silent.lock().unwrap() = None;
    c.post(&send, json!({ "text": "Dua?" })).await;
    settled(&c, &id).await;
    let asked = c.app.engine.asked.lock().unwrap().clone();
    let last = asked.iter().rfind(|a| a.0 == ids[1]).unwrap();
    assert!(last.1.contains("### Pemilik\n> Satu?") && last.1.contains("### Kerja\n> jawaban ke-"));
}

#[tokio::test]
async fn group_asks_only_the_chosen_member() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "review").await;
    let send = format!("/api/groups/{id}/send");
    let wrong = c.post(&send, json!({ "text": "Halo?", "to": [ids[0], "tidak-ada"] })).await;
    assert_eq!((wrong.status, &wrong.json()["error"]), (StatusCode::BAD_REQUEST, &json!("bukan_anggota")));
    assert!(settled(&c, &id).await.is_empty());

    c.post(&send, json!({ "text": "Satu?", "to": [ids[1]] })).await;
    let messages = settled(&c, &id).await;
    // Satu jawaban tidak perlu disimpulkan.
    assert_eq!((messages.len(), &messages[0]["to"]), (2, &json!([ids[1]])));
    assert!(c.app.engine.asked.lock().unwrap().iter().all(|a| a.0 == ids[1]));

    c.post(&send, json!({ "text": "Dua?" })).await;
    settled(&c, &id).await;
    let asked = c.app.engine.asked.lock().unwrap().clone();
    let other = asked.iter().find(|a| a.0 == ids[0]).unwrap();
    assert!(other.1.contains("### Pemilik (untuk Riset)\n> Satu?") && other.1.contains("> jawaban ke-1"));
}

#[tokio::test]
async fn group_relay_is_in_order_and_passes_answers() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "relay").await;
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    settled(&c, &id).await;
    let asked = c.app.engine.asked.lock().unwrap().clone();
    assert_eq!((asked[0].0.as_str(), asked[1].0.as_str()), (ids[0].as_str(), ids[1].as_str()));
    assert!(!asked[0].1.contains("jawaban ke-") && asked[1].1.contains("### Kerja\n> jawaban ke-1"));
}

#[tokio::test]
async fn leader_plans_delegates_and_finishes() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "leader").await;
    c.call(
        "PATCH",
        &format!("/api/groups/{id}"),
        Some(json!({
            "name":"Tim", "mode":"leader", "members":ids, "roles":{(ids[1].clone()):"Peneliti"}
        })),
    )
    .await;
    c.post(&format!("/api/groups/{id}/send"), json!({"text":"Tanya"})).await;
    let messages = settled(&c, &id).await;
    let asked = c.app.engine.asked.lock().unwrap().clone();
    assert_eq!(asked.iter().map(|a| &a.0).collect::<Vec<_>>(), [&ids[0], &ids[1], &ids[0]]);
    assert!(asked[0].1.contains("Peneliti") && asked[1].2.contains("Peneliti"));
    assert!(asked[1].1.contains("> jawaban ke-1") && asked[2].1.contains("> jawaban ke-2"));
    assert_eq!(messages[3]["summary"], true);
}

#[tokio::test]
async fn no_delegation_without_plan() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "leader").await;
    *c.app.engine.silent.lock().unwrap() = Some(ids[0].clone());
    c.post(&format!("/api/groups/{id}/send"), json!({"text":"Tanya"})).await;
    let messages = settled(&c, &id).await;
    assert_eq!(c.app.engine.asked.lock().unwrap().len(), 1);
    assert_eq!(messages[3]["status"], "failed");
}

#[tokio::test]
async fn network_needs_manual_action_and_hybrid_needs_shared_input() {
    for mode in ["network", "hybrid"] {
        let c = Client::new().await;
        let (id, ids) = group(&c, mode).await;
        let path = format!("/api/groups/{id}/send");
        assert_eq!(c.post(&path, json!({"text":"Tanya"})).await.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            c.post(&path, json!({"text":"Tanya","to":[ids[0]],"network_input":"satu"})).await.status,
            StatusCode::BAD_REQUEST
        );
        assert!(settled(&c, &id).await.is_empty());
        if mode == "hybrid" {
            c.post(&path, json!({"text":"Tanya","network_input":"satu\ndua"})).await;
            assert_eq!(settled(&c, &id).await.len(), 4);
            assert!(c.app.engine.asked.lock().unwrap()[0].1.contains("> satu\n> dua"));
        }
    }
}

#[tokio::test]
async fn group_review_ends_with_first_member() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "review").await;
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    let messages = settled(&c, &id).await;
    assert_eq!(
        (messages.len(), &messages[3]["summary"], &messages[3]["status"]),
        (4, &json!(true), &json!("done"))
    );
    let last = c.app.engine.asked.lock().unwrap()[2].clone();
    assert!(last.0 == ids[0] && !last.1.contains("### Kerja") && last.1.contains("### Riset"));
}

#[tokio::test]
async fn group_discussion_takes_turns_and_ends() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "review").await;
    let discuss = format!("/api/groups/{id}/discuss");
    assert_eq!(c.post(&discuss, json!({ "rounds": 1 })).await.json()["error"], "belum_ada_jawaban");
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?", "to": [ids[0]] })).await;
    settled(&c, &id).await;
    for rounds in [0, 4] {
        assert_eq!(c.post(&discuss, json!({ "rounds": rounds })).await.status, StatusCode::BAD_REQUEST);
    }
    assert_eq!(c.post(&discuss, json!({ "rounds": 2 })).await.status, 200);
    let messages = settled(&c, &id).await;
    assert_eq!((messages.len(), &messages[5]["status"]), (6, &json!("done")));
    let asked = c.app.engine.asked.lock().unwrap().clone();
    let order: Vec<_> = asked[1..].iter().map(|a| a.0.as_str()).collect();
    assert_eq!(order, [&ids[0], &ids[1], &ids[0], &ids[1]]);
    // Yang tidak ditanya tadi menerima pertanyaannya, lalu tanggapan terbaru dari putaran yang sama.
    assert!(asked[2].1.starts_with("Halo?") && asked[2].1.contains("> jawaban ke-2"));
    assert!(asked[3].1.contains("> jawaban ke-3") && !asked[3].1.contains("Halo?"));
}

#[tokio::test]
async fn group_discussion_stops_when_only_one_member_answers() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    *c.app.engine.silent.lock().unwrap() = Some(ids[1].clone());
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    settled(&c, &id).await;
    c.post(&format!("/api/groups/{id}/discuss"), json!({ "rounds": 3 })).await;
    assert_eq!(settled(&c, &id).await.len(), 5);
}

#[tokio::test]
async fn group_survives_a_failing_member() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "review").await;
    *c.app.engine.silent.lock().unwrap() = Some(ids[1].clone());
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    let messages = settled(&c, &id).await;
    assert_eq!((&messages[1]["status"], &messages[2]["error"]), (&json!("done"), &json!("perlu_login")));
    assert_eq!(messages[3]["error"], "kurang_jawaban");
    assert_eq!(c.get("/api/state").await.json()["accounts"][1]["logged_in"], false);
}

#[tokio::test]
async fn group_runs_once_and_can_be_stopped() {
    let c = Client::new().await;
    let (id, _) = group(&c, "parallel").await;
    c.app.engine.slow.store(true, Ordering::SeqCst);
    let send = format!("/api/groups/{id}/send");
    assert_eq!(c.post(&send, json!({ "text": "Halo?" })).await.status, 200);
    let again = c.post(&send, json!({ "text": "Lagi?" })).await;
    assert_eq!((again.status, &again.json()["error"]), (StatusCode::CONFLICT, &json!("grup_masih_menjawab")));
    assert_eq!(c.post(&format!("/api/groups/{id}/stop"), json!({})).await.status, 200);
    let reply = c.get(&format!("/api/groups/{id}")).await.json();
    assert_eq!(
        (&reply["running"], &reply["group"]["messages"][1]["error"]),
        (&json!(false), &json!("dihentikan"))
    );
    // Setelah dihentikan, grup bisa dipakai lagi.
    c.app.engine.slow.store(false, Ordering::SeqCst);
    assert_eq!(c.post(&send, json!({ "text": "Lagi?" })).await.status, 200);
    assert_eq!(settled(&c, &id).await.last().unwrap()["status"], "done");
}

#[tokio::test]
async fn interrupted_group_is_closed_on_restart() {
    let c = Client::new().await;
    let (id, _) = group(&c, "parallel").await;
    c.app.engine.slow.store(true, Ordering::SeqCst);
    c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    let again = App::load(c.app.path.clone(), Fake::default()).unwrap();
    assert_eq!(again.data.lock().unwrap().groups[0].messages[1].error.as_deref(), Some("terputus"));
}

#[tokio::test]
async fn group_members_are_checked() {
    let c = Client::new().await;
    let (id, ids) = group(&c, "parallel").await;
    for members in [json!([ids[0]]), json!([ids[0], ids[0]]), json!([ids[0], "tidak-ada"])] {
        let body = json!({ "name": "x", "mode": "parallel", "members": members });
        assert_eq!(c.post("/api/groups", body).await.json()["error"], "anggota_kurang");
    }
    c.call("DELETE", &format!("/api/accounts/{}", ids[1]), None).await;
    let reply = c.post(&format!("/api/groups/{id}/send"), json!({ "text": "Halo?" })).await;
    assert_eq!(reply.json()["error"], "anggota_kurang");
    assert!(c.app.data.lock().unwrap().groups[0].messages.is_empty());
}

#[tokio::test]
async fn group_holds_up_to_fifty_members() {
    let c = Client::new().await;
    let mut ids = Vec::new();
    for n in 0..51 {
        ids.push(c.add(&format!("Akun {n}")).await);
    }
    let body = json!({ "name": "x", "mode": "parallel", "members": ids });
    assert_eq!(c.post("/api/groups", body).await.json()["error"], "anggota_kurang");
    let body = json!({ "name": "x", "mode": "parallel", "members": ids[..50] });
    assert_eq!(c.post("/api/groups", body).await.status, 200);
}

#[tokio::test]
async fn alerts_name_the_account_and_respect_mute() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let reply = || ActivityAlert {
        account: id.clone(),
        group: None,
        event: Alert::Replied("x".repeat(500)),
        seen: false,
    };
    c.app.engine.pending.lock().unwrap().push(reply());
    c.app.check_alerts().await;
    let toast = c.app.engine.toasts.lock().unwrap().pop().unwrap();
    assert_eq!(
        (toast.0.as_str(), toast.1.len(), toast.2),
        ("Kerja: Muse sudah membalas", 160, format!("akun={id}"))
    );

    let other = c.add("Riset").await;
    let group =
        c.post("/api/groups", json!({ "name": "Tim", "mode": "parallel", "members": [id, other] })).await;
    let group_id = group.json()["id"].as_str().unwrap().to_owned();
    c.app.engine.pending.lock().unwrap().push(ActivityAlert {
        account: id.clone(),
        group: Some(group_id.clone()),
        event: Alert::NeedsApproval,
        seen: false,
    });
    c.app.check_alerts().await;
    assert_eq!(c.app.engine.toasts.lock().unwrap().pop().unwrap().2, format!("grup={group_id}"));

    assert_eq!(c.call("PATCH", "/api/settings", Some(json!({ "mute": true }))).await.status, 200);
    let unread = c.call("GET", "/api/unread", None).await.json();
    assert_eq!(unread[&id]["count"], 1);
    c.app.engine.pending.lock().unwrap().push(reply());
    c.app.check_alerts().await;
    assert!(c.app.engine.toasts.lock().unwrap().is_empty());
    let path = format!("/api/accounts/{id}/read");
    c.post(&path, json!({ "revision": unread[&id]["revision"] })).await;
    let unread = c.call("GET", "/api/unread", None).await.json();
    assert_eq!(unread[&id]["count"], 2);
    c.post(&path, json!({ "revision": unread[&id]["revision"] })).await;
    assert_eq!(c.call("GET", "/api/unread", None).await.json(), json!({}));
}

#[tokio::test]
async fn prompts_are_managed_and_only_fill() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    assert_eq!(c.post("/api/prompts", json!({ "name": " ", "text": "x" })).await.status, 400);
    let prompt = c.post("/api/prompts", json!({ "name": "Ringkas", "text": "Ringkas ini:" })).await.json();
    let path = format!("/api/prompts/{}", prompt["id"].as_str().unwrap());
    let edit = json!({ "name": "Ringkas", "text": "Ringkas tiga poin:" });
    assert_eq!(c.call("PUT", &path, Some(edit)).await.status, 200);
    assert_eq!(c.get("/api/state").await.json()["prompts"][0]["text"], "Ringkas tiga poin:");

    let long = "a".repeat(60_000);
    let edit = json!({ "name": "Ringkas", "text": long });
    assert_eq!(c.call("PUT", &path, Some(edit)).await.json()["text"], long);
    let other = c.add("Panjang").await;
    for action in ["fill", "chat"] {
        let path = format!("/api/accounts/{other}/{action}");
        assert_eq!(c.post(&path, json!({ "text": long })).await.status, 200);
    }
    c.app.engine.filled.lock().unwrap().clear();
    c.app.engine.sent.lock().unwrap().clear();

    let fill = format!("/api/accounts/{id}/fill");
    assert_eq!(c.post(&fill, json!({ "text": "Ringkas" })).await.status, 200);
    assert_eq!(*c.app.engine.filled.lock().unwrap(), ["Ringkas"]);
    assert!(c.app.engine.sent.lock().unwrap().is_empty());

    assert_eq!(c.call("DELETE", &path, None).await.status, 200);
    assert_eq!(c.get("/api/state").await.json()["prompts"], json!([]));
}

#[tokio::test]
async fn failed_task_refresh_keeps_the_old_list() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    assert_eq!(c.get("/api/state").await.json()["accounts"][0]["tasks"], Value::Null);
    let path = format!("/api/accounts/{id}/tasks");
    assert_eq!(c.post(&path, json!({})).await.json()["tasks"]["items"][0]["title"], "Cek laporan");
    c.app.engine.broken.store(true, Ordering::SeqCst);
    assert_eq!(c.post(&path, json!({})).await.status, StatusCode::BAD_GATEWAY);
    let tasks = &c.get("/api/state").await.json()["accounts"][0]["tasks"];
    assert_eq!(tasks["items"][0]["repeat"], "Daily");
}

#[tokio::test]
async fn export_returns_messages() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let reply = c.post(&format!("/api/accounts/{id}/export"), json!({})).await;
    assert_eq!(reply.json()["messages"][0]["text"], "resep soto");
}

/// API tiruan yang menjawab dengan kunci dan pesan yang diterimanya.
async fn fake_api() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let reply = |headers: axum::http::HeaderMap, Json(body): Json<Value>| async move {
        let key = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("tanpa kunci");
        let text = format!("{key}|{}|{}", body["model"], body["messages"][1]["content"]);
        Json(json!({ "choices": [{ "message": { "content": text } }] }))
    };
    let router = Router::new().route("/v1/chat/completions", post(reply));
    tokio::spawn(async move { axum::serve(listener, router).await });
    url
}

#[tokio::test]
async fn agent_joins_a_group_and_keeps_its_key_secret() {
    let c = Client::new().await;
    let url = fake_api().await;
    let body =
        json!({ "name": "Lokal", "kind": "api", "base_url": url, "model": "m:1", "key": "sk-rahasia" });
    let agent = c.post("/api/agents", body.clone()).await.json();
    assert_eq!(agent["has_key"], true);
    let account = c.add("Kerja").await;
    let members = json!([agent["id"], account]);
    let group =
        c.post("/api/groups", json!({ "name": "Campur", "mode": "parallel", "members": members })).await;
    let id = group.json()["id"].as_str().unwrap().to_string();
    let tricky = "Halo \"dunia\" \\ baris\nbaru 😀";
    assert_eq!(c.post(&format!("/api/groups/{id}/send"), json!({ "text": tricky })).await.status, 200);
    let messages = settled(&c, &id).await;
    let text = messages[1]["text"].as_str().unwrap();
    assert!(text.starts_with("Bearer sk-rahasia|\"m:1\"|"), "{text} {:?}", messages[1]["error"]);
    assert!(text.ends_with(&json!(tricky).to_string()[1..]), "{text}");
    assert_eq!(messages[2]["status"], "done");

    let saved = std::fs::read_to_string(&c.app.path).unwrap().replace(text, "");
    assert!(!saved.contains("\"sealed_key\": \"sk-"));
    assert!(!c.get("/api/state").await.text().contains("sealed"));

    // Mengganti alamat tanpa mengisi kunci lagi membuang kunci lama.
    let path = format!("/api/agents/{}", agent["id"].as_str().unwrap());
    let mut edit = body;
    edit["key"] = json!("");
    assert_eq!(c.call("PUT", &path, Some(edit.clone())).await.json()["has_key"], true);
    edit["base_url"] = json!(fake_api().await);
    assert_eq!(c.call("PUT", &path, Some(edit)).await.json()["has_key"], false);
    assert!(c.post(&format!("{path}/test"), json!({})).await.json()["reply"]
        .as_str()
        .unwrap()
        .starts_with("tanpa kunci"));

    assert_eq!(c.call("DELETE", &path, None).await.status, 200);
    assert_eq!(c.app.data.lock().unwrap().groups[0].members, [account]);
}

#[tokio::test]
async fn agent_fields_are_checked() {
    let c = Client::new().await;
    let agent = |kind: &str, url: &str, model: &str| json!({ "name": "x", "kind": kind, "base_url": url, "model": model });
    for (body, error) in [
        (agent("api", "http://contoh.com/v1", "m"), "alamat_api_tidak_sah"),
        (agent("api", "https://contoh.com/v1", ""), "alamat_api_tidak_sah"),
        (agent("claude", "", "--dangerously-skip-permissions"), "model_tidak_sah"),
        (agent("codex", "", "a b"), "model_tidak_sah"),
    ] {
        assert_eq!(c.post("/api/agents", body).await.json()["error"], error);
    }
}

#[tokio::test]
async fn unreachable_agent_fails_clearly() {
    let c = Client::new().await;
    let body = json!({ "name": "Mati", "kind": "api", "base_url": "http://127.0.0.1:9/v1", "model": "m" });
    let id = c.post("/api/agents", body).await.json()["id"].as_str().unwrap().to_string();
    let reply = c.post(&format!("/api/agents/{id}/test"), json!({})).await;
    assert_eq!(reply.status, StatusCode::BAD_GATEWAY);
    assert!(reply.json()["error"].as_str().unwrap().starts_with("agen: "));
}

#[tokio::test]
async fn skill_folders_are_scanned() {
    let c = Client::new().await;
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("b/SKILL.md", "---\nname: beta\n---\nIsi B"),
        ("a/dalam/skill.txt", "---\nname: alfa\n---\nIsi A"),
        ("rusak/SKILL.md", "tanpa frontmatter"),
        ("README.md", "---\nname: bukan\n---\nx"),
    ] {
        let file = dir.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let reply = c.post("/api/skills/scan", json!({ "path": dir.path() })).await.json();
    let names: Vec<_> =
        reply["skills"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["alfa", "beta"]);
    let missing = c.post("/api/skills/scan", json!({ "path": dir.path().join("tidak-ada") })).await;
    assert_eq!(missing.json()["error"], "folder_tidak_ada");
}

#[tokio::test]
async fn vpn_settings_are_sealed_and_applied() {
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    let put = |body: Value| c.call("PUT", "/api/network", Some(body));
    let on = |kind: &str, config: &str| json!({ "enabled": true, "kind": kind, "country": "us", "config": config });
    assert_eq!(put(on("wireguard", "")).await.json()["error"], "vpn_belum_diatur");
    assert_eq!(put(on("wireguard", "halo")).await.json()["error"], "vpn_tidak_sah");
    assert_eq!(put(on("proxy", "socks5://u:p@h:1")).await.json()["error"], "proxy_tidak_sah");
    assert!(c.app.engine.network.lock().unwrap().0.is_none());

    let key = "BAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    let file = format!("[Interface]\nPrivateKey = {key}\nAddress = 10.2.0.2/32\n[Peer]\nPublicKey = {}\nEndpoint = 203.0.113.5:51820", key.replace('B', "C"));
    assert_eq!(put(on("wireguard", &file)).await.status, 200);
    assert_eq!(c.app.engine.network.lock().unwrap().0, Some(("203.0.113.5:51820".into(), "US".into())));
    assert!(!std::fs::read_to_string(&c.app.path).unwrap().contains(key));
    let state = c.get("/api/state").await;
    assert_eq!(state.json()["network"]["configured"], true);
    assert!(!state.text().contains("sealed") && !state.text().contains("203.0.113.5"));

    let path = format!("/api/accounts/{id}");
    c.call("PATCH", &path, Some(json!({ "direct": true }))).await;
    assert_eq!(c.app.engine.network.lock().unwrap().1, std::slice::from_ref(&id));

    // Akun baru bisa langsung dibuka tanpa VPN, lalu pindah ke VPN tanpa dihapus.
    let new = c.post("/api/accounts", json!({ "alias": "Baru", "direct": true })).await.json();
    let new = new["id"].as_str().unwrap().to_string();
    assert_eq!(c.app.engine.network.lock().unwrap().1, [id.clone(), new.clone()]);
    c.call("PATCH", &format!("/api/accounts/{new}"), Some(json!({ "direct": false }))).await;
    let (plan, direct, _) = c.app.engine.network.lock().unwrap().clone();
    assert!(plan.is_some() && direct == [id]);

    // Berganti jenis tidak memakai isian lama.
    assert_eq!(put(on("proxy", "")).await.json()["error"], "vpn_belum_diatur");
    let off = json!({ "enabled": false, "kind": "wireguard", "country": "US" });
    assert_eq!(put(off).await.status, 200);
    assert!(c.app.engine.network.lock().unwrap().0.is_none());
    assert_eq!(c.post("/api/network/test", json!({})).await.json()["error"], "negara_lain");
}

#[tokio::test]
async fn account_vpn_is_sealed_local_only_and_overrides_global() {
    let c = Client::new().await;
    let (id, other) = (c.add("Kerja").await, c.add("Lain").await);
    let path = format!("/api/accounts/{id}/network");
    let put = |body: Value| c.call("PUT", &path, Some(body));
    let proxy = |config: &str| json!({ "kind": "proxy", "country": "sg", "config": config });
    assert_eq!(put(proxy("")).await.json()["error"], "vpn_belum_diatur");
    assert_eq!(put(proxy("https://h:1")).await.json()["error"], "proxy_tidak_sah");
    assert!(c.app.data.lock().unwrap().account_networks.is_empty());

    c.call("PATCH", &format!("/api/accounts/{id}"), Some(json!({ "direct": true }))).await;
    assert_eq!(put(proxy("socks5://203.0.113.7:1080")).await.status, 200);
    let own = || c.app.engine.network.lock().unwrap().clone();
    let expected = (id.clone(), ("socks5://203.0.113.7:1080".to_string(), "SG".to_string()));
    assert_eq!(own(), (None, vec![], vec![expected]), "berlaku walaupun VPN global mati");
    let state = c.get("/api/state").await;
    assert_eq!(state.json()["account_networks"][&id], json!({ "kind": "proxy", "country": "SG" }));
    assert!(!state.text().contains("sealed") && !state.text().contains("203.0.113.7"));
    assert!(!std::fs::read_to_string(&c.app.path).unwrap().contains("203.0.113.7"));

    // Pengaturan yang rusak menutup jalur, bukan membukanya.
    c.app.data.lock().unwrap().account_networks.get_mut(&id).unwrap().sealed_config = "rusak".into();
    c.app.apply_network().await;
    assert_eq!(own().2[0].1 .0, "socks5://127.0.0.1:1");

    assert_eq!(c.call("DELETE", &path, None).await.status, 200);
    assert!(own().2.is_empty());
    assert_eq!(
        c.call("PUT", "/api/accounts/tidak-ada/network", Some(proxy("socks5://h:1"))).await.status,
        404
    );

    put(proxy("socks5://203.0.113.7:1080")).await;
    assert_eq!(c.call("DELETE", &format!("/api/accounts/{id}"), None).await.status, 200);
    assert!(own().2.is_empty() && c.app.account(&other).is_ok());
}

#[tokio::test]
async fn waitlisted_account_moves_to_vpn_only_when_it_is_ready() {
    let c = Client::new().await;
    let new = c.post("/api/accounts", json!({ "alias": "Baru", "direct": true })).await.json();
    let id = new["id"].as_str().unwrap().to_string();
    let press = || c.app.engine.vpn_asked.lock().unwrap().push(id.clone());

    press();
    c.app.check_vpn_requests().await;
    assert!(c.app.account(&id).unwrap().direct && c.app.engine.shown.lock().unwrap().is_empty());

    c.app.engine.vpn_ready.store(true, Ordering::SeqCst);
    press();
    c.app.check_vpn_requests().await;
    assert!(!c.app.account(&id).unwrap().direct);
    assert!(c.app.engine.network.lock().unwrap().1.is_empty());
    assert_eq!(*c.app.engine.shown.lock().unwrap(), std::slice::from_ref(&id));
}

#[tokio::test]
async fn damaged_vpn_settings_still_block_direct_access() {
    let c = Client::new().await;
    c.app
        .update(|d| {
            d.network = Network { enabled: true, sealed_config: "rusak".into(), ..Default::default() };
            Ok(())
        })
        .unwrap();
    c.app.apply_network().await;
    assert!(c.app.engine.network.lock().unwrap().0.is_some());
}

#[tokio::test]
async fn peer_chat_and_send_go_through_the_leader_account() {
    let c = Client::new().await;
    let (group_id, ids) = group(&c, "network").await;
    let id = &ids[0];
    let chat = c.post(&format!("/api/accounts/{id}/network/chat"), json!({ "contact": "Riset" })).await;
    assert_eq!(chat.json()["messages"][0]["text"], "SIAP");
    let path = format!("/api/accounts/{id}/network/send");
    for bad in [
        json!({ "group_id": group_id, "to": [], "text": "Halo" }),
        json!({ "group_id": group_id, "to": ["a\nb"], "text": "Halo" }),
        // Tanpa grup asal, pesan ditolak: tidak ada jalur cadangan ke obrolan utama.
        json!({ "to": ["Riset"], "text": "Halo" }),
    ] {
        let reply = c.post(&path, bad.clone()).await;
        assert_eq!(reply.status, 400, "{bad} -> {}", reply.json());
    }
    let bad = json!({ "group_id": "tidak-ada", "to": ["Riset"], "text": "Halo" });
    assert_eq!(c.post(&path, bad).await.status, 404);
    // Bukan anggota grup tidak boleh menjadi ketua pengirim.
    let outsider = c.add("Luar").await;
    let bad = json!({ "group_id": group_id, "to": ["Riset"], "text": "Halo" });
    assert_eq!(c.post(&format!("/api/accounts/{outsider}/network/send"), bad).await.status, 400);
    assert!(c.app.engine.group_sent.lock().unwrap().is_empty());
    let good = json!({ "group_id": group_id, "to": ["Riset", "Tulis"], "text": "Halo tim" });
    assert_eq!(c.post(&path, good).await.status, 200);
    let sent = c.app.engine.group_sent.lock().unwrap()[0].clone();
    assert_eq!((sent.0.as_str(), sent.1.as_str(), sent.2.as_str()), (id.as_str(), group_id.as_str(), "Tim"));
    assert!(sent.3.contains("Muse milik: Riset, Tulis.") && sent.3.ends_with("\n\nHalo tim"));
    // Routing grup tidak pernah memindah ketua ke obrolan utama, dan pemetaannya terverifikasi.
    assert!(c.app.engine.main_chats.lock().unwrap().is_empty());
    assert!(c.app.engine.sent.lock().unwrap().is_empty());
    let data = c.app.data.lock().unwrap();
    let chat = &data.group_chats[&format!("{group_id}|{id}")];
    assert!(chat.verified_side && chat.title == "Tim" && chat.anchor_id == "penanda-grup");
}

#[tokio::test]
async fn group_chat_handles_files_buttons_and_avatars() {
    let c = Client::new().await;
    let (group_id, ids) = group(&c, "network").await;
    let id = &ids[0];
    let base = format!("/api/accounts/{id}");
    let file = c
        .post(
            &format!("{base}/network/file"),
            json!({ "contact": "Riset", "message": "m1", "name": "a.txt" }),
        )
        .await;
    assert_eq!(file.json()["name"], "a.txt");
    let send = format!("{base}/network/send");
    let bad = json!({ "group_id": group_id, "to": ["Riset"], "text": "", "files": [{ "name": "../a", "data": "aGk=" }] });
    assert_eq!(c.post(&send, bad).await.status, 400);
    let good = json!({ "group_id": group_id, "to": ["Riset"], "text": "", "files": [{ "name": "a.txt", "data": "aGk=" }] });
    assert_eq!(c.post(&send, good).await.status, 200);
    assert!(c.app.engine.shown.lock().unwrap().contains(&"berkas:a.txt".to_string()));
    // Polling aksi konteks grup tidak memindah halaman ke obrolan utama.
    let read = json!({ "here": true, "group_id": group_id });
    let actions = c.post(&format!("{base}/actions"), read).await;
    assert_eq!(actions.json()["replies"][0], "Iya");
    let click = c.post(&format!("{base}/actions/click"), json!({ "label": "Iya", "here": true })).await;
    assert!(c.app.engine.main_chats.lock().unwrap().is_empty());
    assert_eq!(click.status, 200);
    assert!(c.app.engine.shown.lock().unwrap().contains(&"klik:Iya".to_string()));
    assert_eq!(c.app.account(&id).unwrap().avatar.as_deref(), Some("data:image/webp;base64,AAAA"));
}

#[tokio::test]
async fn legacy_group_chats_are_untrusted_and_pruned() {
    // Entri lama tanpa title/verified_side terbaca sebagai belum terverifikasi.
    let legacy: GroupChat =
        serde_json::from_value(json!({ "anchor_id": "a", "anchor_text": "halo" })).unwrap();
    assert!(!legacy.verified_side && legacy.title.is_empty());

    let c = Client::new().await;
    let (group_id, ids) = group(&c, "parallel").await;
    let key = format!("{group_id}|{}", ids[0]);
    c.app
        .update(|d| {
            d.group_chats.insert(key.clone(), legacy.clone());
            d.group_chats.insert("grup-hilang|akun".into(), legacy.clone());
            d.group_chats.insert(format!("{group_id}|akun-hilang"), legacy);
            Ok(())
        })
        .unwrap();
    {
        let mut data = c.app.data.lock().unwrap();
        prune_group_chats(&mut data);
        assert_eq!(data.group_chats.len(), 1);
        let chat = &data.group_chats[&key];
        // Judul diisi dari nama grup, tetapi kepercayaan tidak ikut naik.
        assert_eq!(chat.title, "Tim");
        assert!(!chat.verified_side);
    }
    // Ganti nama grup memperbarui judul pemetaan; hapus grup membuang pemetaannya.
    let body = json!({ "name": "working", "mode": "parallel", "members": ids });
    assert_eq!(c.call("PATCH", &format!("/api/groups/{group_id}"), Some(body)).await.status, 200);
    assert_eq!(c.app.data.lock().unwrap().group_chats[&key].title, "working");
    assert_eq!(c.call("DELETE", &format!("/api/groups/{group_id}"), None).await.status, 200);
    assert!(c.app.data.lock().unwrap().group_chats.is_empty());
}

#[tokio::test]
async fn server_first_device_is_admin_and_others_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let app =
        App::load_with_config(dir.path().join("data.json"), Fake::default(), Config::server(8092, None))
            .unwrap();
    app.set_remote_host(Some(REMOTE.into()));
    let mut admin = Client { app: app.clone(), cookie: String::new(), _dir: tempfile::tempdir().unwrap() };
    // Jaga folder data tetap hidup selama tes.
    std::mem::forget(dir);
    let code = app.new_code_for(true);
    let reply = admin
        .raw(admin.request("POST", "/api/pair", REMOTE, Some(json!({ "code": code, "name": "Laptop" }))))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    admin.cookie = reply.headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().into();
    let state = admin.raw(admin.request("GET", "/api/state", REMOTE, None)).await.json();
    assert_eq!(
        (&state["admin"], &state["server"], &state["local"]),
        (&json!(true), &json!(true), &json!(false))
    );
    // Admin di server boleh pairing/backup dari jarak jauh (Tailscale).
    let pairing = admin.raw(admin.request("POST", "/api/pairing", REMOTE, Some(json!({})))).await;
    assert_eq!(pairing.status, StatusCode::OK);
    let code = pairing.json()["code"].as_str().unwrap().to_string();
    let mut phone = Client { app: app.clone(), cookie: String::new(), _dir: tempfile::tempdir().unwrap() };
    let reply = phone
        .raw(phone.request("POST", "/api/pair", REMOTE, Some(json!({ "code": code, "name": "HP" }))))
        .await;
    phone.cookie = reply.headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().into();
    let state = phone.raw(phone.request("GET", "/api/state", REMOTE, None)).await.json();
    assert_eq!(state["admin"], json!(false));
    for path in ["/api/pairing", "/api/backup", "/api/restore", "/api/network/test"] {
        let reply = phone.raw(phone.request("POST", path, REMOTE, Some(json!({})))).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn restore_preview_counts_without_committing() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let c = Client::new().await;
    let id = c.add("Kerja").await;
    c.post(&format!("/api/accounts/{id}/refresh"), json!({})).await;
    let file = c.post("/api/backup", json!({ "passphrase": "kata sandi panjang" })).await;
    let body = json!({ "passphrase": "kata sandi panjang", "file": STANDARD.encode(&file.bytes) });
    let preview = c.post("/api/restore/preview", body).await;
    assert_eq!(preview.status, StatusCode::OK);
    assert_eq!(
        preview.json(),
        json!({ "accounts": 1, "sessions": 1, "skills": 0, "prompts": 0, "aliases": ["Kerja"] })
    );
    assert_eq!(c.get("/api/state").await.json()["accounts"].as_array().unwrap().len(), 1);
}
