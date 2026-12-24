use crate::{
    agents, dpapi,
    engine::{Engine, EngineError},
    groups,
    net::{self, Plan, Route, Routes, WireGuard},
    view::{Event, View},
};
use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket},
        DefaultBodyLimit, Path, Query, Request, State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use muse_core::{
    alert::Alert,
    auth::{self, Pairing},
    backup::{self, Backup, BackupError},
    model::{
        Account, Agent, AgentKind, Data, Device, Group, GroupChat, GroupMessage, GroupMode, Network,
        NetworkKind, Prompt, ReplyStatus, Skill, TaskList,
    },
    new_id, quota, skills,
    store::{self, StoreError},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const PORT: u16 = 7878;

/// Cara host ini dijalankan. Di laptop Windows browser lokal adalah admin dan jendela Muse
/// ditampilkan langsung; di server tidak ada layar, jadi admin adalah peran perangkat dan
/// semua klien memakai screencast.
#[derive(Clone, Default)]
pub struct Config {
    pub port: u16,
    pub server: bool,
    /// File `.mwb` yang sudah diletakkan di server untuk dipulihkan dari antarmuka.
    pub restore_file: Option<PathBuf>,
}

impl Config {
    pub fn server(port: u16, restore_file: Option<PathBuf>) -> Self {
        Self { port, server: true, restore_file }
    }
}
const COOKIE: &str = "mw";
const CSP: &str = "default-src 'self'; connect-src 'self' https://raw.githubusercontent.com/ncholis/muse-workspace/main/produk.json https://api.github.com/repos/ncholis/muse-workspace/releases/latest; img-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

type Shared<E> = State<Arc<App<E>>>;
pub type Outcome<T = Json<Value>> = Result<T, Failure>;

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Kegagalan dengan kode yang dikenali tampilan web.
#[derive(Debug)]
pub struct Failure(StatusCode, pub String);

impl Failure {
    pub fn new(status: StatusCode, code: &str) -> Self {
        Self(status, code.into())
    }
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "tidak_ditemukan")
    }
    pub fn bad(code: &str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<EngineError> for Failure {
    fn from(e: EngineError) -> Self {
        match e {
            EngineError::NeedsLogin => Self::new(StatusCode::CONFLICT, "perlu_login"),
            EngineError::PageChanged => Self::new(StatusCode::BAD_GATEWAY, "halaman_berubah"),
            EngineError::Timeout => Self::new(StatusCode::GATEWAY_TIMEOUT, "waktu_habis"),
            EngineError::InGroup => Self::new(StatusCode::CONFLICT, "dipakai_grup"),
            EngineError::GroupClosed => Self::new(StatusCode::CONFLICT, "obrolan_grup_tertutup"),
            EngineError::Moved => Self::new(StatusCode::CONFLICT, "obrolan_berpindah"),
            EngineError::MainChat => Self::new(StatusCode::CONFLICT, "obrolan_utama"),
            EngineError::NoReaction => Self::new(StatusCode::GATEWAY_TIMEOUT, "tidak_dijawab"),
            EngineError::Network(code) => Self::new(StatusCode::SERVICE_UNAVAILABLE, code),
            EngineError::Busy => Self::new(StatusCode::TOO_MANY_REQUESTS, "siaran_penuh"),
        }
    }
}

impl From<StoreError> for Failure {
    fn from(e: StoreError) -> Self {
        eprintln!("{e}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "gagal_menyimpan")
    }
}

impl From<BackupError> for Failure {
    fn from(e: BackupError) -> Self {
        Self::bad(match e {
            BackupError::ShortPassphrase => "kata_sandi_pendek",
            BackupError::BadFormat => "bukan_backup",
            BackupError::WrongPassphrase => "kata_sandi_salah",
        })
    }
}

pub struct App<E> {
    pub engine: E,
    pub config: Config,
    pub(crate) data: Mutex<Data>,
    path: PathBuf,
    /// Kode pairing dan apakah perangkat barunya menjadi admin.
    pairing: Mutex<Option<(Pairing, bool)>>,
    /// Nama `.ts.net` laptop ini, bila Tailscale aktif.
    remote_host: Mutex<Option<String>>,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Putaran grup yang sedang berjalan.
    pub running: Mutex<HashMap<String, tokio::task::AbortHandle>>,
    /// Dua anggota menjawab sekaligus, sehingga satu jendela tersisa untuk pemakaian lain.
    pub group_turns: tokio::sync::Semaphore,
    /// Kapan tiap grup terakhir dibuka di web.
    groups_seen: Mutex<HashMap<String, i64>>,
    unread: Mutex<HashMap<String, Unread>>,
    peers: Mutex<HashMap<String, Value>>,
    /// Terakhir `peer_states` benar-benar dibaca dari halaman akun.
    peers_at: Mutex<i64>,
    /// Akun yang avatarnya sudah disalin sejak aplikasi dibuka.
    avatars: Mutex<std::collections::HashSet<String>>,
    /// Dipegang selama pengaturan VPN diterapkan.
    applying: tokio::sync::Mutex<()>,
}

impl<E: Engine> App<E> {
    pub fn load(path: PathBuf, engine: E) -> Result<Arc<Self>, StoreError> {
        Self::load_with_config(path, engine, Config { port: PORT, ..Default::default() })
    }

    pub fn load_with_config(path: PathBuf, engine: E, config: Config) -> Result<Arc<Self>, StoreError> {
        let mut data = store::load(&path)?;
        for group in &mut data.groups {
            groups::close_unfinished(group, "terputus");
        }
        prune_group_chats(&mut data);
        Ok(Arc::new(Self {
            engine,
            config,
            data: Mutex::new(data),
            path,
            pairing: Mutex::default(),
            remote_host: Mutex::default(),
            locks: Mutex::default(),
            running: Mutex::default(),
            group_turns: tokio::sync::Semaphore::new(2),
            groups_seen: Mutex::default(),
            unread: Mutex::default(),
            peers: Mutex::default(),
            peers_at: Mutex::default(),
            avatars: Mutex::default(),
            applying: tokio::sync::Mutex::default(),
        }))
    }

    /// Kode baru menggantikan kode sebelumnya.
    pub fn new_code(&self) -> String {
        self.new_code_for(false)
    }

    pub fn new_code_for(&self, admin: bool) -> String {
        let pairing = Pairing::new(now_ms());
        let code = pairing.code().to_string();
        *self.pairing.lock().unwrap() = Some((pairing, admin));
        code
    }

    pub fn has_devices(&self) -> bool {
        !self.data.lock().unwrap().devices.is_empty()
    }

    pub fn set_remote_host(&self, host: Option<String>) {
        *self.remote_host.lock().unwrap() = host;
    }

    fn notify(&self, title: &str, body: &str, hash: &str) {
        if !self.data.lock().unwrap().mute {
            self.engine.notify(title, &body.chars().take(160).collect::<String>(), hash);
        }
    }

    async fn check_alerts(&self) {
        for crate::engine::ActivityAlert { account: id, group, event, seen } in self.engine.alerts().await {
            let Ok(account) = self.account(&id) else { continue };
            let hash = group.map_or_else(|| format!("akun={id}"), |id| format!("grup={id}"));
            match event {
                Alert::Replied(text) => {
                    let mut unread = self.unread.lock().unwrap();
                    let entry = unread.entry(id).or_default();
                    entry.count = entry.count.saturating_add(1);
                    entry.revision = new_id();
                    drop(unread);
                    if !seen {
                        self.notify(&format!("{}: Muse sudah membalas", account.alias), &text, &hash);
                    }
                }
                Alert::NeedsApproval if !seen => self.notify(
                    &format!("{}: Muse menunggu persetujuan", account.alias),
                    "Buka untuk memeriksa aksinya.",
                    &hash,
                ),
                Alert::NeedsApproval => {}
            }
        }
    }

    /// Memindahkan akun dari waiting list ke VPN. Bila VPN belum siap, akunnya dibiarkan di waiting list.
    async fn check_vpn_requests(&self) {
        for id in self.engine.vpn_requests().await {
            if let Err(e) = self.engine.test_network(Some(&id)).await {
                eprintln!("VPN belum siap untuk akun di waiting list: {e:?}");
                self.notify("VPN belum tersambung", "Buka Pengaturan, lalu Atur VPN.", &format!("akun={id}"));
                continue;
            }
            let saved = self.update(|d| {
                let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
                a.direct = false;
                Ok(())
            });
            if saved.is_ok() {
                self.apply_network().await;
                let _ = self.engine.show_login(&id).await;
            }
        }
    }

    /// Tidak memberi tahu bila grupnya sedang dilihat.
    pub fn group_finished(&self, id: &str, name: &str, body: &str) {
        let seen = self.groups_seen.lock().unwrap().get(id).copied().unwrap_or(0);
        if now_ms() - seen > 6_000 {
            self.notify(&format!("{name} selesai menjawab"), body, &format!("grup={id}"));
        }
    }

    /// Perubahan baru berlaku setelah tersimpan ke disk.
    pub fn update<T>(&self, change: impl FnOnce(&mut Data) -> Outcome<T>) -> Outcome<T> {
        let mut data = self.data.lock().unwrap();
        let mut next = data.clone();
        let out = change(&mut next)?;
        if next != *data {
            store::save(&self.path, &next)?;
            *data = next;
        }
        Ok(out)
    }

    /// Menerapkan pengaturan VPN yang tersimpan. Pengaturan yang rusak tetap menyalakan penjagaannya,
    /// sehingga akun tidak terbuka lewat internet biasa.
    pub async fn apply_network(&self) {
        // Agar salinan pengaturan yang lebih lama tidak diterapkan belakangan.
        let _applying = self.applying.lock().await;
        let routes = {
            let d = self.data.lock().unwrap();
            let saved = |n: &Network| {
                plan(n).unwrap_or_else(|| Plan {
                    route: Route::Proxy("socks5://127.0.0.1:1".into()),
                    country: n.country.clone(),
                })
            };
            Routes {
                global: d.network.enabled.then(|| saved(&d.network)),
                own: d.account_networks.iter().map(|(id, n)| (id.clone(), saved(n))).collect(),
                direct: d.accounts.iter().filter(|a| a.direct).map(|a| a.id.clone()).collect(),
            }
        };
        self.engine.set_network(routes).await;
    }

    pub fn agent(&self, id: &str) -> Option<Agent> {
        self.data.lock().unwrap().agents.iter().find(|a| a.id == id).cloned()
    }

    /// Folder kosong tempat Claude Code dan Codex dijalankan.
    pub fn agent_dir(&self) -> PathBuf {
        self.path.with_file_name("agen")
    }

    fn skill(&self, id: Option<&str>) -> Outcome<Option<Skill>> {
        let Some(id) = id else { return Ok(None) };
        let data = self.data.lock().unwrap();
        data.skills.iter().find(|s| s.id == id).cloned().map(Some).ok_or_else(Failure::not_found)
    }

    /// Menyalin avatar Muse ke daftar akun, sekali per akun selama aplikasi berjalan.
    async fn sync_avatar(&self, id: &str) {
        if self.avatars.lock().unwrap().contains(id) {
            return;
        }
        let Some(avatar) = self.engine.avatar(id).await else { return };
        let saved = self.update(|d| {
            if let Some(a) = d.accounts.iter_mut().find(|a| a.id == id) {
                a.avatar = Some(avatar);
            }
            Ok(())
        });
        if saved.is_ok() {
            self.avatars.lock().unwrap().insert(id.into());
        }
    }

    fn account(&self, id: &str) -> Outcome<Account> {
        let data = self.data.lock().unwrap();
        data.accounts.iter().find(|a| a.id == id).cloned().ok_or_else(Failure::not_found)
    }

    /// Satu aksi chat per akun pada satu waktu.
    fn lock(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.locks.lock().unwrap().entry(id.into()).or_default().clone()
    }

    /// Mencatat status login dari hasil mesin.
    pub fn note_login<T>(&self, id: &str, result: Result<T, EngineError>) -> Outcome<T> {
        let logged_in = match &result {
            Ok(_) => Some(true),
            Err(EngineError::NeedsLogin) => Some(false),
            Err(_) => None,
        };
        if logged_in.is_some() {
            self.update(|d| {
                if let Some(a) = d.accounts.iter_mut().find(|a| a.id == id) {
                    a.logged_in = logged_in;
                }
                Ok(())
            })?;
        }
        Ok(result?)
    }
}

/// Membuang pemetaan obrolan sampingan yang grup/akunnya sudah tidak ada, dan mengisi judul
/// entri lama dari nama grupnya. `verified_side` entri lama tetap salah sampai pengiriman
/// berikutnya terbukti mendarat di obrolan sampingan.
fn prune_group_chats(data: &mut Data) {
    let groups: HashMap<&str, &str> = data.groups.iter().map(|g| (g.id.as_str(), g.name.as_str())).collect();
    let accounts: std::collections::HashSet<&str> = data.accounts.iter().map(|a| a.id.as_str()).collect();
    data.group_chats.retain(|key, chat| {
        let Some((group, account)) = key.split_once('|') else { return false };
        let Some(name) = groups.get(group) else { return false };
        if !accounts.contains(account) {
            return false;
        }
        if chat.title.is_empty() {
            chat.title = (*name).into();
        }
        true
    });
}

pub fn router<E: Engine>(app: Arc<App<E>>) -> Router {
    let api = Router::new()
        .route("/state", get(state))
        .route("/pairing", post(pairing))
        .route("/accounts", post(add_account))
        .route("/accounts/{id}", patch(edit_account).delete(remove_account))
        .route("/accounts/{id}/network", put(edit_account_network).delete(remove_account_network))
        .route("/accounts/{id}/network/test", post(test_account_network))
        .route("/accounts/{id}/login", post(login))
        .route("/accounts/{id}/pip", post(pip))
        .route("/accounts/{id}/network/invite", post(open_invite))
        .route("/accounts/{id}/network/connect", post(connect_peer))
        .route("/accounts/{id}/network/peers", post(show_peers))
        .route("/accounts/{id}/network/chat", post(peer_chat))
        .route("/accounts/{id}/network/file", post(peer_file))
        .route("/accounts/{id}/network/send", post(peer_send).layer(DefaultBodyLimit::max(22 * 1024 * 1024)))
        .route("/accounts/{id}/actions", post(read_actions))
        .route("/accounts/{id}/actions/click", post(click_action))
        .route("/network/peers", get(peer_list))
        .route("/glance", get(glance))
        .route("/accounts/{id}/refresh", post(refresh))
        .route("/accounts/{id}/new-chat", post(new_chat))
        .route("/accounts/{id}/main-chat", post(main_chat))
        .route("/accounts/{id}/chat", get(read_chat).post(send_chat))
        .route("/unread", get(unread))
        .route("/accounts/{id}/read", post(mark_read))
        .route("/accounts/{id}/continue", post(continue_chat))
        .route("/accounts/{id}/view", get(view))
        .route("/accounts/{id}/show", post(show_window))
        .route("/ui/layout", post(ui_layout))
        .route("/accounts/{id}/fill", post(fill_chat))
        .route("/accounts/{id}/export", post(export_chat))
        .route("/accounts/{id}/tasks", post(read_tasks))
        .route("/prompts", post(add_prompt))
        .route("/agents", post(add_agent))
        .route("/agents/{id}", put(edit_agent).delete(remove_agent))
        .route("/agents/{id}/test", post(test_agent))
        .route("/skills/scan", post(scan_skills))
        .route("/prompts/{id}", put(edit_prompt).delete(remove_prompt))
        .route("/settings", patch(edit_settings))
        .route("/network", put(edit_network))
        .route("/network/test", post(test_network))
        .route("/network/install", post(install_vpn))
        .route("/groups", post(add_group))
        .route("/groups/{id}", get(read_group).patch(edit_group).delete(remove_group))
        .route("/groups/{id}/send", post(send_group))
        .route("/groups/{id}/discuss", post(discuss_group))
        .route("/groups/{id}/stop", post(stop_group))
        .route("/skills", post(add_skill))
        .route("/skills/{id}", put(edit_skill).delete(remove_skill))
        .route("/skills/{id}/markdown", get(skill_markdown))
        .route("/devices/{id}", delete(remove_device))
        .route("/backup", post(make_backup))
        .route("/restore", post(restore).layer(DefaultBodyLimit::max(32 * 1024 * 1024)))
        .route("/restore/preview", post(restore_preview).layer(DefaultBodyLimit::max(32 * 1024 * 1024)))
        .route("/restore/server", post(restore_server))
        .route("/restore/server/preview", post(restore_server_preview))
        .fallback(|| async { Failure::not_found() })
        .layer(middleware::from_fn_with_state(app.clone(), require_device::<E>))
        .route("/pair", post(pair));
    Router::new()
        .route("/healthz", get(healthz))
        .nest("/api", api)
        .fallback(page)
        .layer(middleware::from_fn_with_state(app.clone(), guard::<E>))
        .with_state(app)
}

/// Permintaan datang langsung dari mesin host (bukan lewat `tailscale serve`).
#[derive(Clone, Copy)]
struct Direct(bool);

/// Peran pemanggil: `admin` untuk endpoint sensitif, `direct` untuk jendela asli di laptop.
#[derive(Clone, Copy, Default)]
struct Access {
    admin: bool,
    direct: bool,
}

async fn healthz<E: Engine>(State(app): Shared<E>) -> Json<Value> {
    Json(json!({ "ok": true, "version": env!("CARGO_PKG_VERSION"), "server": app.config.server }))
}

/// Menolak `Host` dan `Origin` asing, sehingga situs lain tidak dapat memakai API ini.
/// Hasilnya menyatakan apakah permintaan datang langsung dari laptop.
fn origin_check(request: &Request, remote_host: Option<&str>, port: u16) -> Option<bool> {
    let text = |name| request.headers().get(name).and_then(|v| v.to_str().ok());
    let host = text(header::HOST)?.to_ascii_lowercase();
    let local = host == format!("localhost:{port}") || host == format!("127.0.0.1:{port}");
    if !local && remote_host != Some(host.as_str()) {
        return None;
    }
    let same_origin = match text(header::ORIGIN) {
        Some(value) => value == format!("{}://{host}", if local { "http" } else { "https" }),
        // Browser selalu menyertakan Origin saat membuka WebSocket.
        None => {
            matches!(*request.method(), Method::GET | Method::HEAD)
                && !request.headers().contains_key(header::UPGRADE)
        }
    };
    // `tailscale serve` selalu menambahkan X-Forwarded-For.
    same_origin.then(|| local && !request.headers().contains_key("x-forwarded-for"))
}

async fn guard<E: Engine>(State(app): Shared<E>, mut request: Request, next: Next) -> Response {
    let remote = app.remote_host.lock().unwrap().clone();
    let Some(direct) = origin_check(&request, remote.as_deref(), app.config.port) else {
        return Failure::new(StatusCode::FORBIDDEN, "asal_ditolak").into_response();
    };
    request.extensions_mut().insert(Direct(direct));
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_SECURITY_POLICY, CSP.parse().expect("CSP tetap"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().expect("nilai tetap"));
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().expect("nilai tetap"));
    headers.entry(header::CACHE_CONTROL).or_insert("no-store".parse().expect("nilai tetap"));
    response
}

async fn require_device<E: Engine>(State(app): Shared<E>, mut request: Request, next: Next) -> Response {
    let device =
        token(request.headers()).and_then(|t| auth::verify(&app.data.lock().unwrap().devices, t).cloned());
    let Some(device) = device else {
        return Failure::new(StatusCode::UNAUTHORIZED, "belum_terhubung").into_response();
    };
    let direct = request.extensions().get::<Direct>().is_some_and(|l| l.0);
    // Di laptop, browser lokal adalah admin. Di server, admin adalah peran perangkat;
    // loopback saja tidak cukup, karena `tailscale serve` juga datang dari loopback.
    let admin = device.admin || (direct && !app.config.server);
    let path = request.uri().path();
    let sensitive = matches!(
        path,
        "/pairing"
            | "/backup"
            | "/restore"
            | "/restore/preview"
            | "/restore/server"
            | "/restore/server/preview"
            | "/agents"
            | "/skills/scan"
            | "/network"
    );
    let account_vpn = path.starts_with("/accounts/") && path.contains("/network");
    // Agen menjalankan program dan memegang kunci API, dan pemindaian membaca folder host.
    if (sensitive || account_vpn || path.starts_with("/agents/") || path.starts_with("/network/")) && !admin {
        return Failure::new(StatusCode::FORBIDDEN, "hanya_admin").into_response();
    }
    request.extensions_mut().insert(Access { admin, direct: direct && !app.config.server });
    request.extensions_mut().insert(device);
    next.run(request).await
}

fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

/// Teks wajib, dirapikan dan dibatasi panjangnya.
fn required(text: &str, max: usize) -> Outcome<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > max {
        return Err(Failure::bad("isian_tidak_sah"));
    }
    Ok(text.into())
}

fn done() -> Outcome {
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct PairBody {
    code: String,
    name: String,
}

async fn pair<E: Engine>(State(app): Shared<E>, Json(body): Json<PairBody>) -> Outcome<Response> {
    let name = required(&body.name, 60)?;
    let granted = {
        let mut pairing = app.pairing.lock().unwrap();
        match pairing.as_mut() {
            Some((code, admin)) => {
                let admin = *admin;
                code.redeem(&body.code, now_ms()).then_some(admin)
            }
            None => None,
        }
    };
    let Some(granted) = granted else {
        return Err(Failure::new(StatusCode::FORBIDDEN, "kode_salah"));
    };
    let (token, mut device) = auth::issue(&name, now_ms());
    // Perangkat pertama di server menjadi admin, agar ada yang bisa menghubungkan sisanya.
    device.admin = granted || (app.config.server && !app.has_devices());
    app.update(|d| {
        d.devices.push(device);
        Ok(())
    })?;
    let cookie = format!("{COOKIE}={token}; Path=/; Max-Age=31536000; HttpOnly; Secure; SameSite=Strict");
    Ok(([(header::SET_COOKIE, cookie)], done()?).into_response())
}

async fn state<E: Engine>(
    State(app): Shared<E>,
    device: axum::Extension<Device>,
    access: axum::Extension<Access>,
) -> Json<Value> {
    let data = app.data.lock().unwrap();
    let devices: Vec<_> = data
        .devices
        .iter()
        .map(|d| json!({ "id": d.id, "name": d.name, "created_at_ms": d.created_at_ms, "admin": d.admin, "current": d.id == device.id }))
        .collect();
    let groups: Vec<_> = data
        .groups
        .iter()
        .map(
            |g| json!({ "id": g.id, "name": g.name, "mode": g.mode, "members": g.members, "roles": g.roles }),
        )
        .collect();
    Json(json!({
        "accounts": data.accounts, "skills": data.skills, "devices": devices, "groups": groups,
        "prompts": data.prompts,
        "agents": data.agents.iter().map(public_agent).collect::<Vec<_>>(),
        "network": {
            "enabled": data.network.enabled, "kind": data.network.kind, "country": data.network.country,
            "configured": !data.network.sealed_config.is_empty(), "installed": app.engine.vpn_installed(),
        },
        "account_networks": data.account_networks.iter()
            .map(|(id, n)| (id.clone(), json!({ "kind": n.kind, "country": n.country })))
            .collect::<serde_json::Map<_, _>>(),
        "mute": data.mute, "auto_approve": data.auto_approve, "local": access.direct, "admin": access.admin, "server": app.config.server,
        "restore_pending": app.config.restore_file.as_ref().is_some_and(|f| f.is_file()),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

#[derive(Clone, Default, Serialize)]
struct Unread {
    count: u32,
    revision: String,
}

async fn unread<E: Engine>(State(app): Shared<E>) -> Json<HashMap<String, Unread>> {
    Json(app.unread.lock().unwrap().clone())
}

#[derive(Deserialize)]
struct MarkRead {
    revision: String,
}

async fn mark_read<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<MarkRead>,
) -> Outcome {
    let mut unread = app.unread.lock().unwrap();
    if unread.get(&id).is_some_and(|entry| entry.revision == body.revision) {
        unread.remove(&id);
    }
    done()
}

#[derive(Deserialize, Default)]
struct PairingBody {
    #[serde(default)]
    admin: bool,
}

async fn pairing<E: Engine>(State(app): Shared<E>, body: Option<Json<PairingBody>>) -> Outcome {
    let host = app.remote_host.lock().unwrap().clone();
    let code = app.new_code_for(body.is_some_and(|Json(b)| b.admin));
    let url = host.map(|h| format!("https://{h}/#code={code}"));
    let qr = url
        .as_ref()
        .and_then(|u| qrcode::QrCode::new(u).ok())
        .map(|q| q.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build());
    Ok(Json(json!({ "code": code, "url": url, "qr": qr })))
}

#[derive(Deserialize)]
struct NewAccount {
    alias: String,
    /// Dibuka tanpa VPN, misalnya selama masih di daftar tunggu Muse.
    #[serde(default)]
    direct: bool,
}

async fn add_account<E: Engine>(
    State(app): Shared<E>,
    Json(body): Json<NewAccount>,
) -> Outcome<Json<Account>> {
    let alias = required(&body.alias, 60)?;
    let account = Account { id: new_id(), alias, direct: body.direct, ..Default::default() };
    app.update(|d| {
        d.accounts.push(account.clone());
        Ok(())
    })?;
    if body.direct {
        app.apply_network().await;
    }
    Ok(Json(account))
}

#[derive(Deserialize)]
struct AccountPatch {
    alias: Option<String>,
    tags: Option<Vec<String>>,
    pinned: Option<bool>,
    direct: Option<bool>,
}

async fn edit_account<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<AccountPatch>,
) -> Outcome<Json<Account>> {
    let alias = body.alias.map(|a| required(&a, 60)).transpose()?;
    let tags = body.tags.map(|t| t.iter().map(|t| required(t, 30)).collect::<Result<_, _>>()).transpose()?;
    let account = app.update(|d| {
        let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        a.alias = alias.unwrap_or(std::mem::take(&mut a.alias));
        a.tags = tags.unwrap_or(std::mem::take(&mut a.tags));
        a.pinned = body.pinned.unwrap_or(a.pinned);
        a.direct = body.direct.unwrap_or(a.direct);
        Ok(Json(a.clone()))
    })?;
    if body.direct.is_some() {
        app.apply_network().await;
    }
    Ok(account)
}

async fn remove_account<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.engine.remove(&id).await?;
    app.update(|d| {
        d.accounts.retain(|a| a.id != id);
        d.account_networks.remove(&id);
        for group in &mut d.groups {
            group.members.retain(|m| *m != id);
            group.roles.remove(&id);
        }
        d.group_chats.retain(|key, _| !key.ends_with(&format!("|{id}")));
        Ok(())
    })?;
    app.apply_network().await;
    app.locks.lock().unwrap().remove(&id);
    app.unread.lock().unwrap().remove(&id);
    app.peers.lock().unwrap().remove(&id);
    done()
}

/// Query bool yang menerima ejaan klien lama (`1`/`0`) selain `true`/`false`.
/// serde_urlencoded menolak "1" sebagai bool, dan axum membalasnya 400 tanpa JSON,
/// sehingga halaman Grup gagal membaca kontak ("Terjadi kesalahan (400)").
fn bool_query<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    match String::deserialize(d)?.as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        other => Err(serde::de::Error::custom(format!("provided string was not `true` or `false`: {other}"))),
    }
}

#[derive(Deserialize)]
struct PeerListQuery {
    #[serde(default, deserialize_with = "bool_query")]
    fresh: bool,
}

async fn peer_list<E: Engine>(
    State(app): Shared<E>,
    Query(query): Query<PeerListQuery>,
) -> Json<HashMap<String, Value>> {
    // Peers dibaca saat diminta saja, bukan dipolling di latar, dan hasilnya ditahan 30 detik
    // agar polling grup tidak terus membaca halaman tiap akun. `fresh` melewati tahanannya,
    // misalnya tepat setelah menyambungkan anggota baru.
    if !query.fresh && now_ms() - *app.peers_at.lock().unwrap() < 30_000 {
        return Json(app.peers.lock().unwrap().clone());
    }
    *app.peers_at.lock().unwrap() = now_ms();
    for (id, snapshot) in app.engine.peer_states().await {
        let mut all = app.peers.lock().unwrap();
        let entry = all.entry(id).or_insert_with(|| json!({"history": []}));
        if entry["current"] != snapshot {
            if let Some(names) = snapshot.get("names") {
                entry["names"] = names.clone();
                entry["activity"] = snapshot["activity"].clone();
                entry["updated"] = json!(now_ms());
            }
            if entry["current"]["status"] != snapshot["status"]
                || entry["current"]["name"] != snapshot["name"]
            {
                if let Some(history) = entry["history"].as_array_mut() {
                    history.insert(
                        0,
                        json!({"time": now_ms(), "status": snapshot["status"], "name": snapshot["name"]}),
                    );
                    history.truncate(40);
                }
            }
            entry["current"] = snapshot;
        }
    }
    Json(app.peers.lock().unwrap().clone())
}

#[derive(Deserialize)]
struct PeerAction {
    contact: Option<String>,
    #[serde(default)]
    share: bool,
    #[serde(default)]
    background: bool,
}

async fn show_peers<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(action): Json<PeerAction>,
) -> Outcome {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let contact = action.contact.as_deref();
    if (action.background && (action.share || contact.is_some()))
        || contact.is_some_and(|name| name.is_empty() || name.chars().count() > 80 || action.share)
    {
        return Err(Failure::bad("kontak_tidak_sah"));
    }
    app.engine.show_peers(&id, contact, action.share, action.background).await?;
    done()
}

fn contact_name(name: &str) -> Outcome<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(Failure::bad("kontak_tidak_sah"));
    }
    Ok(name)
}

#[derive(Deserialize)]
struct PeerChat {
    contact: String,
}

async fn peer_chat<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<PeerChat>,
) -> Outcome<Json<Value>> {
    app.account(&id)?;
    let contact = contact_name(&body.contact)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let chat = app.note_login(&id, app.engine.peer_chat(&id, contact, &Value::Null).await)?;
    app.sync_avatar(&id).await;
    Ok(Json(json!({ "messages": chat["messages"], "avatars": chat["avatars"] })))
}

#[derive(Deserialize)]
struct PeerFile {
    contact: String,
    message: String,
    name: String,
}

async fn peer_file<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<PeerFile>,
) -> Outcome<Json<Value>> {
    app.account(&id)?;
    let contact = contact_name(&body.contact)?;
    let wanted = json!({ "message": required(&body.message, 80)?, "name": required(&body.name, 255)? });
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let found = app.note_login(&id, app.engine.peer_chat(&id, contact, &wanted).await)?;
    match found["error"].as_str() {
        Some("terlalu_besar") => Err(Failure::bad("berkas_terlalu_besar")),
        Some(_) => Err(Failure::bad("berkas_tidak_tersedia")),
        None => Ok(Json(found["file"].clone())),
    }
}

#[derive(Deserialize)]
struct ActionRead {
    /// Baca di obrolan yang sedang terbuka (konteks grup), tanpa memindah ke obrolan utama.
    #[serde(default)]
    here: bool,
    /// Grup konteksnya; akun harus anggota grup itu.
    #[serde(default)]
    group_id: Option<String>,
}

async fn read_actions<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    body: Option<Json<ActionRead>>,
) -> Outcome<Json<Value>> {
    let body = body.map(|Json(body)| body).unwrap_or(ActionRead { here: false, group_id: None });
    app.account(&id)?;
    if let Some(group_id) = &body.group_id {
        app.update(|d| match groups::find(d, group_id)?.members.contains(&id) {
            true => Ok(()),
            false => Err(Failure::bad("bukan_anggota")),
        })?;
    }
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    if !body.here {
        app.engine.main_chat(&id).await?;
    }
    let found = app.note_login(&id, app.engine.actions(&id, &Value::Null, body.here).await)?;
    app.sync_avatar(&id).await;
    Ok(Json(json!({ "approvals": found["approvals"], "replies": found["replies"] })))
}

#[derive(Deserialize)]
struct ActionClick {
    /// Judul kartu persetujuan; kosong untuk saran balasan.
    #[serde(default)]
    title: String,
    #[serde(default)]
    label: String,
    /// Menghentikan balasan yang sedang ditulis.
    #[serde(default)]
    stop: bool,
    /// Tekan di halaman yang sedang terbuka, tanpa kembali ke obrolan utama.
    #[serde(default)]
    here: bool,
}

/// Menekan tombol Muse atas pilihan pemilik di kolom grup.
async fn click_action<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<ActionClick>,
) -> Outcome {
    app.account(&id)?;
    let click = match body.stop {
        true => json!({ "stop": true }),
        false => json!({ "title": body.title, "label": required(&body.label, 200)? }),
    };
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    if !body.here {
        app.engine.main_chat(&id).await?;
    }
    app.note_login(&id, app.engine.actions(&id, &click, body.here).await)?;
    done()
}

#[derive(Deserialize)]
struct PeerMessage {
    /// Grup asal pesan; wajib, agar pesan mendarat di obrolan sampingan grup itu.
    #[serde(default)]
    group_id: Option<String>,
    to: Vec<String>,
    text: String,
    #[serde(default)]
    files: Vec<Upload>,
}

#[derive(Deserialize, Serialize)]
struct Upload {
    name: String,
    #[serde(rename = "type", default)]
    mime: String,
    /// Isi berkas dalam base64.
    data: String,
}

/// Pesan antar-Muse tidak bisa diketik langsung, jadi dititipkan ke Muse ketua grup.
/// Titipannya masuk obrolan sampingan persisten grup itu (berjudul nama grup), bukan obrolan
/// utama, dan tidak menunggu jawaban penuh: transkrip Muse Network dipolling tampilan.
async fn peer_send<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<PeerMessage>,
) -> Outcome {
    app.account(&id)?;
    let group_id = body
        .group_id
        .as_deref()
        .filter(|g| !g.trim().is_empty())
        .ok_or_else(|| Failure::bad("grup_diperlukan"))?;
    // Berkas boleh dikirim tanpa teks.
    let text = match body.text.trim() {
        "" if !body.files.is_empty() => String::new(),
        _ => required(&body.text, 4000)?,
    };
    let valid = |f: &Upload| {
        !f.name.is_empty()
            && f.name.chars().count() <= 200
            && !f.name.chars().any(|c| c.is_control() || "/\\".contains(c))
            && !f.data.is_empty()
            && f.data.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
    };
    // 15 MB isi berkas menjadi sekitar 20 juta huruf base64.
    if body.files.len() > 4
        || !body.files.iter().all(valid)
        || body.files.iter().map(|f| f.data.len()).sum::<usize>() > 20 * 1024 * 1024
    {
        return Err(Failure::bad("berkas_tidak_sah"));
    }
    if body.to.is_empty() || body.to.len() > 49 {
        return Err(Failure::bad("kontak_tidak_sah"));
    }
    let names = body.to.iter().map(|n| contact_name(n)).collect::<Outcome<Vec<_>>>()?;
    let prompt = format!(
        "Kirim pesan berikut lewat Muse Network ke Muse milik: {}. Teruskan isinya persis seperti tertulis, lalu kabari saya balasannya.\n\n{text}",
        names.join(", ")
    );
    // Nama grup, riwayat untuk obrolan baru, dan penanda tersimpan diambil sekaligus;
    // ketua harus anggota grup itu.
    let key = format!("{group_id}|{id}");
    let (group_name, fresh, saved) = app.update(|d| {
        let group = groups::find(d, group_id)?.clone();
        if !group.members.contains(&id) {
            return Err(Failure::bad("bukan_anggota"));
        }
        let history: Vec<String> = group
            .messages
            .iter()
            .filter(|m| m.status == ReplyStatus::Done && !m.text.is_empty())
            .rev()
            .take(20)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| {
                let name = if m.account_id.is_none() { "Pemilik" } else { &m.name };
                let quoted = m.text.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n");
                format!("### {name}\n{quoted}")
            })
            .collect();
        let fresh = if history.is_empty() {
            prompt.clone()
        } else {
            let history = history.join("\n\n");
            let history: String = history.chars().rev().take(8000).collect::<String>().chars().rev().collect();
            format!("Ini obrolan sampingan grup \"{}\". Riwayat grup sebelumnya, sebagai kutipan:\n\n{history}\n\n---\n\n{prompt}", group.name)
        };
        let saved = d.group_chats.get(&key).map(|c| crate::engine::GroupSideChat {
            anchor: Some(crate::engine::Message {
                id: c.anchor_id.clone(),
                role: "user".into(),
                text: c.anchor_text.clone(),
            }),
            title: c.title.clone(),
            verified_side: c.verified_side,
        });
        Ok((group.name.clone(), fresh, saved))
    })?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let files = json!(body.files);
    let sent = app.engine.group_send(&id, group_id, &group_name, &prompt, &fresh, saved, &files).await;
    let anchor = app.note_login(&id, sent)?;
    // Pesan pemilik dicatat sebagai riwayat grup, dan pemetaan hanya diperbarui dengan
    // penanda yang terbukti mendarat di obrolan sampingan.
    app.update(|d| {
        if let Some(anchor) = anchor {
            d.group_chats.insert(
                key.clone(),
                GroupChat {
                    anchor_id: anchor.id,
                    anchor_text: anchor.text,
                    title: group_name.clone(),
                    verified_side: true,
                },
            );
        }
        if let Ok(group) = groups::find(d, group_id) {
            group.messages.push(GroupMessage {
                id: new_id(),
                name: "Anda".into(),
                text: if text.is_empty() {
                    body.files.iter().map(|f| format!("📎 {}", f.name)).collect::<Vec<_>>().join("\n")
                } else {
                    text.clone()
                },
                status: ReplyStatus::Done,
                created_at_ms: now_ms(),
                ..Default::default()
            });
            let extra = group.messages.len().saturating_sub(200);
            group.messages.drain(..extra);
        }
        Ok(())
    })?;
    done()
}

async fn open_invite<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<FillBody>,
) -> Outcome {
    app.account(&id)?;
    let url = invite_url(body.text.trim())?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.engine.open_invite(&id, url).await?;
    done()
}

/// Hanya tautan undangan resmi yang boleh dibuka.
fn invite_url(link: &str) -> Outcome<url::Url> {
    let token = link.strip_prefix("https://muse.ai/peer/accept#").unwrap_or_default();
    if token.is_empty()
        || token.len() > 4096
        || !token.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(Failure::bad("undangan_tidak_sah"));
    }
    url::Url::parse(link).map_err(|_| Failure::bad("undangan_tidak_sah"))
}

#[derive(Deserialize)]
struct PeerConnect {
    /// Akun ketua yang disambungkan ke akun `{id}`.
    from: String,
    /// Nama pengirim pada undangan yang disetujui pemilik.
    accept: Option<String>,
    /// Nama penerima yang dikonfirmasi pemilik di akun ketua.
    confirm: Option<String>,
}

/// Satu langkah sambung pada satu akun, dengan giliran akun itu sendiri.
async fn connect_step<E: Engine>(app: &App<E>, id: &str, step: Value) -> Outcome<Value> {
    let lock = app.lock(id);
    let _turn = lock.lock().await;
    app.note_login(id, app.engine.connect(id, &step).await)
}

/// Menyambungkan dua akun tanpa jendela Muse. Menerima undangan (`accept`) dan konfirmasi
/// ketua (`confirm`) hanya jalan atas pilihan pemilik.
async fn connect_peer<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<PeerConnect>,
) -> Outcome<Json<Value>> {
    let from = body.from.as_str();
    app.account(&id)?;
    app.account(from)?;
    if from == id {
        return Err(Failure::bad("kontak_tidak_sah"));
    }
    if let Some(name) = body.confirm {
        connect_step(&app, from, json!({ "do": "confirm", "name": name })).await?;
        return Ok(Json(json!({})));
    }
    if let Some(name) = body.accept {
        connect_step(&app, &id, json!({ "do": "accept", "name": name })).await?;
        let found = connect_step(&app, from, json!({ "do": "pending", "wait": true })).await?;
        return Ok(Json(json!({ "confirm": found["name"] })));
    }
    // Undangan yang sudah diterima tetapi belum dikonfirmasi tidak perlu dibuat ulang.
    let pending = connect_step(&app, from, json!({ "do": "pending" })).await?;
    if pending["name"].is_string() {
        return Ok(Json(json!({ "confirm": pending["name"] })));
    }
    let found = connect_step(&app, from, json!({ "do": "link" })).await?;
    let url = invite_url(found["link"].as_str().unwrap_or_default())?;
    let found = connect_step(&app, &id, json!({ "do": "read", "url": url.as_str() })).await?;
    Ok(Json(json!({ "name": found["name"], "detail": found["detail"], "connected": found["connected"] })))
}

async fn login<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    access: axum::Extension<Access>,
) -> Outcome {
    // Di server halaman login disiarkan ke klien, jadi hanya admin yang boleh memulainya.
    if app.config.server && !access.admin {
        return Err(Failure::new(StatusCode::FORBIDDEN, "hanya_admin"));
    }
    app.account(&id)?;
    app.engine.show_login(&id).await?;
    done()
}

async fn pip<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    app.engine.show_pip(&id).await?;
    done()
}

async fn glance<E: Engine>(State(app): Shared<E>) -> Json<Value> {
    Json(Value::Object(app.engine.glance().await.into_iter().collect()))
}

async fn refresh<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome<Json<Account>> {
    app.account(&id)?;
    let fresh = app.note_login(&id, app.engine.quota(&id).await)?;
    app.sync_avatar(&id).await;
    app.update(|d| {
        let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        a.quota = quota::merge(a.quota.take(), Some(fresh));
        Ok(Json(a.clone()))
    })
}

async fn new_chat<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.note_login(&id, app.engine.new_chat(&id).await)?;
    done()
}

async fn main_chat<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.engine.main_chat(&id).await?;
    done()
}

async fn read_chat<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
) -> Outcome<Json<crate::engine::Chat>> {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let chat = app.note_login(&id, app.engine.read(&id).await)?;
    app.sync_avatar(&id).await;
    Ok(Json(chat))
}

#[derive(Deserialize)]
struct NewMessage {
    text: String,
    skill_id: Option<String>,
}

async fn send_chat<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<NewMessage>,
) -> Outcome {
    app.account(&id)?;
    let text = required(&body.text, usize::MAX)?;
    let skill = app.skill(body.skill_id.as_deref())?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.note_login(&id, app.engine.send(&id, &skills::compose(skill.as_ref(), &text)).await)?;
    done()
}

/// Menyiapkan draf untuk akun lain. Pengirimannya selalu oleh pemilik.
async fn continue_chat<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    let target = quota::best(&app.data.lock().unwrap().accounts, &id).map(|a| a.id.clone());
    let target = target.ok_or_else(|| Failure::new(StatusCode::CONFLICT, "tidak_ada_akun_lain"))?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let chat = app.note_login(&id, app.engine.read(&id).await)?;
    let messages: Vec<_> = chat.messages.into_iter().map(|m| (m.role, m.text)).collect();
    Ok(Json(json!({ "account_id": target, "draft": skills::handoff(&messages) })))
}

#[derive(Deserialize)]
struct ShowBody {
    group: Option<String>,
}

#[derive(Deserialize)]
struct LayoutBody {
    covered: bool,
    folded: bool,
}

/// Panel tertanam memberi tahu tata letak jendela utama agar halaman akun tidak menutupi dialog/tab lain.
async fn ui_layout<E: Engine>(
    State(app): Shared<E>,
    access: axum::Extension<Access>,
    Json(body): Json<LayoutBody>,
) -> Outcome {
    if !access.direct {
        return Err(Failure::new(StatusCode::FORBIDDEN, "hanya_di_laptop"));
    }
    app.engine.set_layout(body.covered, body.folded);
    done()
}

/// Mode lokal: halaman Muse asli ditampilkan menyatu di jendela utama, tanpa screencast.
async fn show_window<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    access: axum::Extension<Access>,
    Json(body): Json<ShowBody>,
) -> Outcome {
    if !access.direct {
        return Err(Failure::new(StatusCode::FORBIDDEN, "hanya_di_laptop"));
    }
    app.account(&id)?;
    if let Some(group) = &body.group {
        app.update(|d| match groups::find(d, group)?.members.contains(&id) {
            true => Ok(()),
            false => Err(Failure::not_found()),
        })?;
    }
    app.note_login(&id, app.engine.show_window(&id, body.group.as_deref()).await)?;
    done()
}

#[derive(Deserialize)]
struct ViewQuery {
    group: Option<String>,
}

async fn view<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Query(query): Query<ViewQuery>,
    device: axum::Extension<Device>,
    access: axum::Extension<Access>,
    upgrade: WebSocketUpgrade,
) -> Outcome<Response> {
    app.account(&id)?;
    if let Some(group) = &query.group {
        app.update(|d| match groups::find(d, group)?.members.contains(&id) {
            true => Ok(()),
            false => Err(Failure::not_found()),
        })?;
    }
    let device = device.id.clone();
    let size = 256 * 1024;
    let admin = access.admin;
    Ok(upgrade
        .max_message_size(size)
        .on_upgrade(move |socket| stream(app, id, query.group, device, admin, socket)))
}

/// Gambar dikirim sebagai pesan biner, sisanya JSON.
async fn stream<E: Engine>(
    app: Arc<App<E>>,
    id: String,
    group: Option<String>,
    device: String,
    admin: bool,
    mut socket: WebSocket,
) {
    let end = match app.note_login(&id, app.engine.view(&id, group.as_deref(), admin).await) {
        Ok(mut page) => relay(&app, &device, &mut page, &mut socket).await,
        Err(failure) => failure.1,
    };
    let _ = socket.send(Message::text(json!({ "end": end }).to_string())).await;
    let _ = socket.send(Message::Close(None)).await;
    // Masukan yang belum terbaca membuat sambungan diputus paksa dan pesan di atas hilang.
    let drain = async { while let Some(Ok(_)) = socket.recv().await {} };
    let _ = tokio::time::timeout(Duration::from_secs(2), drain).await;
}

async fn relay<E: Engine>(app: &App<E>, device: &str, page: &mut E::View, socket: &mut WebSocket) -> String {
    let mut check = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(input) = serde_json::from_str(&text) {
                        page.input(input);
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return "putus".into(),
                Some(Ok(_)) => {}
            },
            event = page.next() => {
                let message = match event {
                    Event::Frame(jpeg) => Message::binary(jpeg),
                    Event::Popup => Message::text(json!({ "popup": true }).to_string()),
                    Event::Link(url) => Message::text(json!({ "link": url }).to_string()),
                    Event::Editing(on) => Message::text(json!({ "editing": on }).to_string()),
                    Event::Clipboard(text) => Message::text(json!({ "clipboard": text }).to_string()),
                    Event::NetworkActivity(found) => Message::text(json!({ "networkActivity": found }).to_string()),
                    Event::End(reason) => return reason.into(),
                };
                let sent = tokio::time::timeout(Duration::from_secs(20), socket.send(message)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    return "putus".into();
                }
            }
            // Akses yang dicabut harus langsung menghentikan siaran yang sedang berjalan.
            _ = check.tick() => {
                if !app.data.lock().unwrap().devices.iter().any(|d| d.id == device) {
                    return "belum_terhubung".into();
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct FillBody {
    text: String,
}

async fn fill_chat<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<FillBody>,
) -> Outcome {
    app.account(&id)?;
    let text = required(&body.text, usize::MAX)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    app.note_login(&id, app.engine.fill(&id, &text).await)?;
    done()
}

async fn export_chat<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let messages = app.note_login(&id, app.engine.export(&id).await)?;
    Ok(Json(json!({ "messages": messages })))
}

async fn read_tasks<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome<Json<Account>> {
    app.account(&id)?;
    let lock = app.lock(&id);
    let _turn = lock.lock().await;
    let items = app.note_login(&id, app.engine.tasks(&id).await)?;
    app.update(|d| {
        let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        a.tasks = Some(TaskList { items, updated_at_ms: now_ms() });
        Ok(Json(a.clone()))
    })
}

#[derive(Deserialize)]
struct PromptBody {
    name: String,
    text: String,
}

impl PromptBody {
    fn into_prompt(self, id: String) -> Outcome<Prompt> {
        Ok(Prompt { id, name: required(&self.name, 40)?, text: required(&self.text, usize::MAX)? })
    }
}

async fn add_prompt<E: Engine>(State(app): Shared<E>, Json(body): Json<PromptBody>) -> Outcome<Json<Prompt>> {
    let prompt = body.into_prompt(new_id())?;
    app.update(|d| {
        d.prompts.push(prompt.clone());
        Ok(())
    })?;
    Ok(Json(prompt))
}

async fn edit_prompt<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<PromptBody>,
) -> Outcome<Json<Prompt>> {
    let prompt = body.into_prompt(id)?;
    app.update(|d| {
        *d.prompts.iter_mut().find(|p| p.id == prompt.id).ok_or_else(Failure::not_found)? = prompt.clone();
        Ok(())
    })?;
    Ok(Json(prompt))
}

async fn remove_prompt<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.update(|d| {
        d.prompts.retain(|p| p.id != id);
        Ok(())
    })?;
    done()
}

#[derive(Deserialize)]
struct Settings {
    mute: Option<bool>,
    auto_approve: Option<bool>,
}

async fn edit_settings<E: Engine>(
    State(app): Shared<E>,
    access: axum::Extension<Access>,
    Json(body): Json<Settings>,
) -> Outcome {
    // Melonggarkan persetujuan hanya boleh oleh admin (di laptop: langsung dari mesin host).
    if body.auto_approve == Some(true) && !access.admin {
        return Err(Failure::new(StatusCode::FORBIDDEN, "hanya_dari_laptop"));
    }
    app.update(|d| {
        d.mute = body.mute.unwrap_or(d.mute);
        d.auto_approve = body.auto_approve.unwrap_or(d.auto_approve);
        Ok(())
    })?;
    done()
}

fn plan(network: &Network) -> Option<Plan> {
    let config = dpapi::open(&network.sealed_config)?;
    let route = match network.kind {
        NetworkKind::Proxy => Route::Proxy(config),
        NetworkKind::WireGuard => Route::WireGuard(WireGuard::parse(&config)?),
    };
    Some(Plan { route, country: network.country.clone() })
}

#[derive(Deserialize)]
struct NetworkBody {
    /// Tidak dipakai untuk VPN khusus akun, yang menyala selama ada.
    #[serde(default)]
    enabled: bool,
    kind: NetworkKind,
    country: String,
    /// Kosong berarti yang lama dipertahankan.
    #[serde(default)]
    config: String,
}

impl NetworkBody {
    fn save_to(&self, n: &mut Network) -> Outcome<()> {
        let country = self.country.trim().to_ascii_uppercase();
        if !(country.is_empty() || (country.len() == 2 && country.chars().all(|c| c.is_ascii_alphabetic()))) {
            return Err(Failure::bad("isian_tidak_sah"));
        }
        if n.kind != self.kind {
            n.sealed_config.clear();
        }
        let config = self.config.trim();
        if !config.is_empty() {
            let (ok, code) = match self.kind {
                NetworkKind::Proxy => (net::valid_proxy(config), "proxy_tidak_sah"),
                NetworkKind::WireGuard => (WireGuard::parse(config).is_some(), "vpn_tidak_sah"),
            };
            if !ok {
                return Err(Failure::bad(code));
            }
            n.sealed_config = dpapi::seal(config).ok_or_else(|| Failure::bad("kunci_rusak"))?;
        }
        if self.enabled && n.sealed_config.is_empty() {
            return Err(Failure::bad("vpn_belum_diatur"));
        }
        (n.enabled, n.kind, n.country) = (self.enabled, self.kind, country);
        Ok(())
    }
}

async fn edit_network<E: Engine>(State(app): Shared<E>, Json(body): Json<NetworkBody>) -> Outcome {
    app.update(|d| body.save_to(&mut d.network))?;
    app.apply_network().await;
    done()
}

async fn test_network<E: Engine>(State(app): Shared<E>) -> Outcome<Json<net::Exit>> {
    Ok(Json(app.engine.test_network(None).await?))
}

/// Memberi akun VPN khusus, yang didahulukan dari VPN global.
async fn edit_account_network<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(mut body): Json<NetworkBody>,
) -> Outcome {
    body.enabled = true;
    app.update(|d| {
        let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        a.direct = false;
        body.save_to(d.account_networks.entry(id.clone()).or_default())
    })?;
    app.apply_network().await;
    done()
}

/// Mengembalikan akun ke VPN global.
async fn remove_account_network<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.update(|d| {
        let a = d.accounts.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        a.direct = false;
        d.account_networks.remove(&id);
        Ok(())
    })?;
    app.apply_network().await;
    done()
}

async fn test_account_network<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
) -> Outcome<Json<net::Exit>> {
    app.account(&id)?;
    Ok(Json(app.engine.test_network(Some(&id)).await?))
}

async fn install_vpn<E: Engine>(State(app): Shared<E>) -> Outcome {
    app.engine.install_vpn().await?;
    done()
}

/// Semua yang bisa menjadi anggota grup.
fn members(d: &Data) -> Vec<String> {
    d.accounts.iter().map(|a| a.id.clone()).chain(d.agents.iter().map(|a| a.id.clone())).collect()
}

fn public_agent(a: &Agent) -> Value {
    json!({
        "id": a.id, "name": a.name, "kind": a.kind, "base_url": a.base_url, "model": a.model,
        "has_key": !a.sealed_key.is_empty(),
    })
}

#[derive(Deserialize)]
struct AgentBody {
    name: String,
    kind: AgentKind,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    /// Kosong berarti kunci lama dipertahankan.
    #[serde(default)]
    key: String,
}

impl AgentBody {
    fn apply(self, agent: &mut Agent) -> Outcome<()> {
        agent.name = required(&self.name, 40)?;
        agent.model = self.model.trim().into();
        // Model ikut menjadi argumen program, jadi tidak boleh menyerupai pilihan baris perintah.
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_.:/@".contains(c);
        if agent.model.starts_with('-') || agent.model.len() > 100 || !agent.model.chars().all(plain) {
            return Err(Failure::bad("model_tidak_sah"));
        }
        let api = self.kind == AgentKind::Api;
        let url = if api { self.base_url.trim().to_string() } else { String::new() };
        if api && (!agents::valid_url(&url) || agent.model.is_empty()) {
            return Err(Failure::bad("alamat_api_tidak_sah"));
        }
        // Kunci lama tidak boleh ikut terkirim ke alamat yang berbeda.
        if agent.kind != self.kind || agent.base_url != url {
            agent.sealed_key.clear();
        }
        let key = self.key.trim();
        if api && !key.is_empty() {
            if !key.chars().all(|c| c.is_ascii_graphic()) {
                return Err(Failure::bad("kunci_rusak"));
            }
            agent.sealed_key = dpapi::seal(key).ok_or_else(|| Failure::bad("kunci_rusak"))?;
        }
        agent.kind = self.kind;
        agent.base_url = url;
        Ok(())
    }
}

async fn add_agent<E: Engine>(State(app): Shared<E>, Json(body): Json<AgentBody>) -> Outcome {
    let mut agent = Agent { id: new_id(), ..Default::default() };
    body.apply(&mut agent)?;
    let shown = public_agent(&agent);
    app.update(|d| {
        d.agents.push(agent);
        Ok(())
    })?;
    Ok(Json(shown))
}

async fn edit_agent<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<AgentBody>,
) -> Outcome {
    app.update(|d| {
        let agent = d.agents.iter_mut().find(|a| a.id == id).ok_or_else(Failure::not_found)?;
        body.apply(agent)?;
        Ok(Json(public_agent(agent)))
    })
}

async fn remove_agent<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.update(|d| {
        d.agents.retain(|a| a.id != id);
        for group in &mut d.groups {
            group.members.retain(|m| *m != id);
            group.roles.remove(&id);
        }
        d.group_chats.retain(|key, _| !key.ends_with(&format!("|{id}")));
        Ok(())
    })?;
    done()
}

async fn test_agent<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    let agent = app.agent(&id).ok_or_else(Failure::not_found)?;
    let reply = agents::ask(&agent, &app.agent_dir(), "Balas hanya dengan kata OK.").await;
    let reply = reply.map_err(|code| Failure::new(StatusCode::BAD_GATEWAY, &code))?;
    Ok(Json(json!({ "reply": reply.chars().take(200).collect::<String>() })))
}

#[derive(Deserialize)]
struct ScanBody {
    path: String,
}

/// Mencari `SKILL.md` atau `SKILL.txt` di folder laptop. Hasilnya dipilih dulu oleh pemilik sebelum diimpor.
async fn scan_skills<E: Engine>(State(_): Shared<E>, Json(body): Json<ScanBody>) -> Outcome {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let root = PathBuf::from(match body.path.trim() {
        "" => format!("{home}\\.claude\\skills"),
        path => path.replacen('~', &home, usize::from(path.starts_with('~'))),
    });
    if !root.is_dir() {
        return Err(Failure::bad("folder_tidak_ada"));
    }
    let found = tokio::task::spawn_blocking(move || {
        let (mut found, mut folders) = (Vec::new(), vec![(root, 0)]);
        while let Some((folder, depth)) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_dir() && depth < 4 && found.len() < 300 {
                    folders.push((entry.path(), depth + 1));
                } else if kind.is_file()
                    && ["SKILL.md", "SKILL.txt"].iter().any(|n| entry.file_name().eq_ignore_ascii_case(n))
                {
                    let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
                    if let Ok(skill) = skills::parse(&text) {
                        found.push(json!({
                            "name": skill.name, "description": skill.description, "markdown": text,
                            "too_long": skill.content.chars().count() > 40_000,
                        }));
                    }
                }
            }
        }
        found.sort_by_key(|s| s["name"].as_str().unwrap_or_default().to_lowercase());
        found
    });
    let found = found.await.map_err(|_| Failure::bad("folder_tidak_ada"))?;
    Ok(Json(json!({ "skills": found })))
}

#[derive(Deserialize)]
struct GroupBody {
    name: String,
    mode: GroupMode,
    members: Vec<String>,
    #[serde(default)]
    roles: Option<std::collections::BTreeMap<String, String>>,
}

impl GroupBody {
    fn apply(self, known: &[String], group: &mut Group) -> Outcome<()> {
        group.name = required(&self.name, 60)?;
        group.mode = self.mode;
        group.members.clear();
        for id in self.members {
            if known.contains(&id) && !group.members.contains(&id) {
                group.members.push(id);
            }
        }
        if let Some(roles) = self.roles {
            group.roles.clear();
            for (id, role) in roles {
                if group.members.contains(&id) && !role.trim().is_empty() {
                    group.roles.insert(id, required(&role, 80)?);
                }
            }
        }
        group.roles.retain(|id, _| group.members.contains(id));
        if (2..=50).contains(&group.members.len()) {
            Ok(())
        } else {
            Err(Failure::bad("anggota_kurang"))
        }
    }
}

async fn add_group<E: Engine>(State(app): Shared<E>, Json(body): Json<GroupBody>) -> Outcome<Json<Group>> {
    app.update(|d| {
        let mut group = Group { id: new_id(), ..Default::default() };
        body.apply(&members(d), &mut group)?;
        d.groups.push(group.clone());
        Ok(Json(group))
    })
}

async fn edit_group<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<GroupBody>,
) -> Outcome<Json<Group>> {
    let running = app.running.lock().unwrap();
    if running.get(&id).is_some_and(|task| !task.is_finished()) {
        return Err(Failure::new(StatusCode::CONFLICT, "grup_masih_menjawab"));
    }
    app.update(|d| {
        let known = members(d);
        let group = groups::find(d, &id)?;
        body.apply(&known, group)?;
        let (name, members) = (group.name.clone(), group.members.clone());
        // Judul obrolan sampingan mengikuti nama grup; pemetaan anggota yang keluar dibuang.
        d.group_chats.retain(|key, chat| {
            let Some((group_id, account)) = key.split_once('|') else { return true };
            if group_id != id {
                return true;
            }
            if !members.iter().any(|m| m == account) {
                return false;
            }
            chat.title = name.clone();
            true
        });
        Ok(Json(groups::find(d, &id)?.clone()))
    })
}

async fn read_group<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    let group = app.update(|d| groups::find(d, &id).cloned())?;
    let running = app.running.lock().unwrap().get(&id).is_some_and(|task| !task.is_finished());
    let approvals = app.engine.approvals(&id);
    app.groups_seen.lock().unwrap().insert(id, now_ms());
    Ok(Json(json!({ "group": group, "running": running, "approvals": approvals })))
}

async fn remove_group<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    groups::stop(&app, &id)?;
    app.update(|d| {
        d.groups.retain(|g| g.id != id);
        d.group_chats.retain(|key, _| !key.starts_with(&format!("{id}|")));
        Ok(())
    })?;
    done()
}

#[derive(Deserialize)]
struct GroupQuestion {
    text: String,
    skill_id: Option<String>,
    #[serde(default)]
    to: Vec<String>,
    network_input: Option<String>,
}

async fn send_group<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<GroupQuestion>,
) -> Outcome {
    let text = required(&body.text, usize::MAX)?;
    let skill = app.skill(body.skill_id.as_deref())?;
    groups::start(
        &app,
        &id,
        &text,
        skills::compose(skill.as_ref(), &text),
        body.to,
        body.network_input.as_deref(),
    )?;
    done()
}

#[derive(Deserialize)]
struct Discussion {
    rounds: u8,
}

async fn discuss_group<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<Discussion>,
) -> Outcome {
    groups::discuss(&app, &id, body.rounds)?;
    done()
}

async fn stop_group<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    groups::stop(&app, &id)?;
    done()
}

/// Memantau akun yang terbuka dan memberi tahu pemilik.
pub async fn watch<E: Engine>(app: Arc<App<E>>) {
    let ids = {
        let data = app.data.lock().unwrap();
        let mut accounts: Vec<_> = data.accounts.iter().filter(|a| a.logged_in == Some(true)).collect();
        accounts.sort_by_key(|a| !a.pinned);
        if data.mute {
            Vec::new()
        } else {
            accounts.iter().map(|a| a.id.clone()).collect()
        }
    };
    app.engine.warm_up(ids).await;
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        app.check_alerts().await;
        app.engine.reap_idle().await;
        let auto = app.data.lock().unwrap().auto_approve;
        if auto {
            app.engine.auto_approve().await;
        }
        app.check_vpn_requests().await;
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SkillBody {
    Markdown {
        markdown: String,
    },
    Fields {
        name: String,
        #[serde(default)]
        description: String,
        content: String,
    },
}

impl SkillBody {
    fn into_skill(self, id: String) -> Outcome<Skill> {
        let skill = match self {
            Self::Markdown { markdown } => {
                skills::parse(&markdown).map_err(|_| Failure::bad("skill_tidak_sah"))?
            }
            Self::Fields { name, description, content } => {
                Skill { name, description, content, ..Default::default() }
            }
        };
        Ok(Skill {
            id,
            name: required(&skill.name, 100)?,
            description: skill.description.trim().chars().take(2000).collect(),
            content: required(&skill.content, 40_000)?,
        })
    }
}

async fn add_skill<E: Engine>(State(app): Shared<E>, Json(body): Json<SkillBody>) -> Outcome<Json<Skill>> {
    let skill = body.into_skill(new_id())?;
    app.update(|d| {
        d.skills.push(skill.clone());
        Ok(())
    })?;
    Ok(Json(skill))
}

async fn edit_skill<E: Engine>(
    State(app): Shared<E>,
    Path(id): Path<String>,
    Json(body): Json<SkillBody>,
) -> Outcome<Json<Skill>> {
    let skill = body.into_skill(id)?;
    app.update(|d| {
        *d.skills.iter_mut().find(|s| s.id == skill.id).ok_or_else(Failure::not_found)? = skill.clone();
        Ok(())
    })?;
    Ok(Json(skill))
}

async fn remove_skill<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.update(|d| {
        d.skills.retain(|s| s.id != id);
        Ok(())
    })?;
    done()
}

async fn skill_markdown<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome<Response> {
    let data = app.data.lock().unwrap();
    let skill = data.skills.iter().find(|s| s.id == id).ok_or_else(Failure::not_found)?;
    let headers = [
        (header::CONTENT_TYPE, "text/markdown; charset=utf-8"),
        (header::CONTENT_DISPOSITION, "attachment; filename=\"SKILL.md\""),
    ];
    Ok((headers, skills::to_markdown(skill)).into_response())
}

async fn remove_device<E: Engine>(State(app): Shared<E>, Path(id): Path<String>) -> Outcome {
    app.update(|d| {
        d.devices.retain(|x| x.id != id);
        Ok(())
    })?;
    done()
}

#[derive(Deserialize)]
struct BackupBody {
    passphrase: String,
}

async fn make_backup<E: Engine>(State(app): Shared<E>, Json(body): Json<BackupBody>) -> Outcome<Response> {
    if body.passphrase.chars().count() < backup::MIN_PASSPHRASE {
        return Err(BackupError::ShortPassphrase.into());
    }
    let data = app.data.lock().unwrap().clone();
    let mut cookies = BTreeMap::new();
    let mut missing = 0;
    for account in data.accounts.iter().filter(|a| a.logged_in == Some(true)) {
        match app.engine.cookies(&account.id).await {
            Ok(found) => drop(cookies.insert(account.id.clone(), found)),
            Err(_) => missing += 1,
        }
    }
    let file = Backup { accounts: data.accounts, skills: data.skills, prompts: data.prompts, cookies };
    let bytes = blocking(move || backup::seal(&file, &body.passphrase)).await?;
    let headers = [
        ("content-type", "application/octet-stream".to_string()),
        ("content-disposition", "attachment; filename=\"muse-workspace.mwb\"".into()),
        ("x-sesi-gagal", missing.to_string()),
    ];
    Ok((headers, bytes).into_response())
}

/// Argon2 berat, jadi dijalankan di luar utas server.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, BackupError> + Send + 'static,
) -> Outcome<T> {
    let out = tokio::task::spawn_blocking(work).await;
    Ok(out.map_err(|_| Failure::new(StatusCode::INTERNAL_SERVER_ERROR, "gagal_memproses"))??)
}

#[derive(Deserialize)]
struct RestoreBody {
    passphrase: String,
    #[serde(default)]
    file: String,
}

fn preview(file: &Backup) -> Value {
    json!({
        "accounts": file.accounts.len(),
        "sessions": file.accounts.iter().filter(|a| file.cookies.get(&a.id).is_some_and(|c| !c.is_empty())).count(),
        "skills": file.skills.len(),
        "prompts": file.prompts.len(),
        "aliases": file.accounts.iter().map(|a| a.alias.clone()).collect::<Vec<_>>(),
    })
}

async fn open_backup(bytes: Vec<u8>, passphrase: String) -> Outcome<Backup> {
    blocking(move || backup::open(&bytes, &passphrase)).await
}

/// Pratinjau isi backup tanpa mengubah apa pun, agar pemilik memeriksa dulu sebelum commit.
async fn restore_preview<E: Engine>(State(_app): Shared<E>, Json(body): Json<RestoreBody>) -> Outcome {
    let bytes = STANDARD.decode(&body.file).map_err(|_| Failure::bad("bukan_backup"))?;
    let file = open_backup(bytes, body.passphrase).await?;
    Ok(Json(preview(&file)))
}

fn server_restore_bytes<E: Engine>(app: &App<E>) -> Outcome<Vec<u8>> {
    let path = app.config.restore_file.as_ref().ok_or_else(Failure::not_found)?;
    std::fs::read(path).map_err(|_| Failure::not_found())
}

async fn restore_server_preview<E: Engine>(State(app): Shared<E>, Json(body): Json<RestoreBody>) -> Outcome {
    let file = open_backup(server_restore_bytes(&app)?, body.passphrase).await?;
    Ok(Json(preview(&file)))
}

/// Memulihkan file `.mwb` yang sudah diletakkan di server. Kata sandi hanya dimasukkan
/// pemilik di antarmuka ini; file dihapus setelah berhasil agar tidak tertinggal.
async fn restore_server<E: Engine>(State(app): Shared<E>, Json(body): Json<RestoreBody>) -> Outcome {
    let file = open_backup(server_restore_bytes(&app)?, body.passphrase).await?;
    let out = commit_restore(&app, file).await?;
    if let Some(path) = &app.config.restore_file {
        let _ = std::fs::remove_file(path);
    }
    Ok(out)
}

/// Menambahkan akun dengan ID baru; akun yang sudah ada tidak disentuh.
async fn restore<E: Engine>(State(app): Shared<E>, Json(body): Json<RestoreBody>) -> Outcome {
    let bytes = STANDARD.decode(&body.file).map_err(|_| Failure::bad("bukan_backup"))?;
    let file = open_backup(bytes, body.passphrase).await?;
    commit_restore(&app, file).await
}

async fn commit_restore<E: Engine>(app: &Arc<App<E>>, file: Backup) -> Outcome {
    let mut sessions = Vec::new();
    let mut accounts = file.accounts;
    for account in &mut accounts {
        let old = std::mem::replace(&mut account.id, new_id());
        account.logged_in = None;
        if let Some(cookies) = file.cookies.get(&old) {
            sessions.push((account.id.clone(), cookies.clone()));
        }
    }
    let count = accounts.len();
    let (skills, prompts) = (file.skills.len(), file.prompts.len());
    app.update(|d| {
        d.accounts.extend(accounts);
        for mut skill in file.skills {
            if !d.skills.iter().any(|s| s.name == skill.name && s.content == skill.content) {
                skill.id = new_id();
                d.skills.push(skill);
            }
        }
        for mut prompt in file.prompts {
            if !d.prompts.iter().any(|p| p.name == prompt.name && p.text == prompt.text) {
                prompt.id = new_id();
                d.prompts.push(prompt);
            }
        }
        Ok(())
    })?;
    let mut restored = 0;
    for (id, cookies) in sessions {
        restored += usize::from(app.engine.set_cookies(&id, cookies).await.is_ok());
    }
    Ok(Json(json!({ "accounts": count, "sessions": restored, "skills": skills, "prompts": prompts })))
}

async fn page(request: Request) -> Response {
    let (kind, body): (_, &'static [u8]) = match request.uri().path() {
        "/" => ("text/html; charset=utf-8", include_bytes!("../../web/index.html")),
        "/app.js" => ("text/javascript; charset=utf-8", crate::assets::JS),
        "/style.css" => ("text/css; charset=utf-8", crate::assets::CSS),
        "/fonts/jakarta.woff2" => ("font/woff2", include_bytes!("../../web/fonts/jakarta.woff2")),
        "/sw.js" => ("text/javascript; charset=utf-8", include_bytes!("../../web/sw.js")),
        "/manifest.webmanifest" => {
            ("application/manifest+json", include_bytes!("../../web/manifest.webmanifest"))
        }
        "/icon-192.png" => ("image/png", include_bytes!("../../web/icon-192.png")),
        "/icon-512.png" => ("image/png", include_bytes!("../../web/icon-512.png")),
        _ => return Failure::not_found().into_response(),
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], Bytes::from_static(body))
        .into_response()
}

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;
