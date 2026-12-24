//! Host server Linux headless: satu host di server rumah, semua perangkat jadi klien.
//! Mendengarkan hanya di loopback; akses dari perangkat lain lewat `tailscale serve` (HTTPS tailnet).

use muse_workspace::{
    api::{self, App, Config},
    cdp::CdpEngine,
    engine::Engine,
    net::Routes,
};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("MW_DATA_DIR") {
        return dir.into();
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/muse-workspace-server")
}

/// Nama server ini di Tailscale, misalnya `ubuntu-server.contoh.ts.net`.
fn tailscale_host() -> Option<String> {
    if let Some(host) = std::env::var_os("MW_REMOTE_HOST") {
        let host = host.to_string_lossy().trim().trim_end_matches('.').to_ascii_lowercase();
        return host.ends_with(".ts.net").then_some(host);
    }
    let out = std::process::Command::new("tailscale").args(["status", "--json"]).output().ok()?;
    let status: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    if status["BackendState"] != "Running" {
        return None;
    }
    let name = status["Self"]["DNSName"].as_str()?.trim_end_matches('.').to_ascii_lowercase();
    name.ends_with(".ts.net").then_some(name)
}

#[tokio::main]
async fn main() {
    let dir = data_dir();
    let profiles = dir.join("profiles");
    for path in [&dir, &profiles] {
        if let Err(e) = fs::create_dir_all(path) {
            eprintln!("folder data tidak bisa dibuat: {e}");
            std::process::exit(1);
        }
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    if std::env::var_os("MW_SEAL_KEY_FILE").is_none() {
        std::env::set_var("MW_SEAL_KEY_FILE", dir.join("seal.key"));
    }
    let port: u16 = std::env::var("MW_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8092);
    let chrome = std::env::var_os("MW_CHROME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/bin/google-chrome"));
    let restore_file = dir.join("restore.mwb");
    let engine = CdpEngine::new(profiles, chrome);
    let app = match App::load_with_config(
        dir.join("data.json"),
        engine,
        Config::server(port, Some(restore_file)),
    ) {
        Ok(app) => app,
        Err(e) => {
            eprintln!("data tidak bisa dimuat: {e}");
            std::process::exit(1);
        }
    };
    // Sebelum akun mana pun dibuka.
    app.apply_network().await;
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("port {port} tidak bisa dipakai: {e}");
            std::process::exit(1);
        }
    };
    println!("muse-workspace-server mendengarkan di 127.0.0.1:{port} (loopback saja)");
    if !app.has_devices() {
        // Kode pertama ditulis ke file 0600, bukan log, agar pemilik bisa memasangkan
        // perangkat pertamanya (yang menjadi admin) tanpa membuka log ke mana-mana.
        let code = app.new_code_for(true);
        let file = dir.join("pairing-code.txt");
        let written = fs::write(&file, format!("{code}\n")).is_ok()
            && fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).is_ok();
        if written {
            println!("belum ada perangkat: kode pairing pertama ada di {}", file.display());
        }
    }
    tokio::spawn(api::watch(app.clone()));
    let remote = app.clone();
    tokio::spawn(async move {
        loop {
            if let Ok(host) = tokio::task::spawn_blocking(tailscale_host).await {
                remote.set_remote_host(host);
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
    let router = api::router(app.clone());
    let serve = axum::serve(listener, router);
    tokio::select! {
        result = serve => {
            if let Err(e) = result {
                eprintln!("server berhenti: {e}");
                std::process::exit(1);
            }
        }
        _ = shutdown() => {
            app.engine.set_network(Routes::default()).await;
        }
    }
}

/// SIGINT dan SIGTERM (systemd) sama-sama berhenti dengan bersih.
async fn shutdown() {
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("sinyal SIGTERM bisa dipasang");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}
