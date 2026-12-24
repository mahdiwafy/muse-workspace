//! Host muse-workspace: Windows (Tauri/WebView2) dan server Linux headless (Chromium via CDP).
//! API, grup, VPN, dan web UI dipakai bersama; yang berbeda hanya mesin halamannya.

pub mod agents;
pub mod api;
pub mod assets;
#[cfg(not(windows))]
pub mod cdp;
pub mod dpapi;
pub mod engine;
pub mod groups;
#[cfg(windows)]
pub mod muse;
pub mod net;
pub mod relay;
pub mod view;

/// Notifikasi pemilik. Di Windows lewat toast; di server tidak ada layar, jadi cukup dicatat
/// tanpa isi pesannya (isi obrolan tidak boleh masuk log). Klien tetap melihat tanda belum dibaca.
#[cfg(windows)]
pub fn toast(title: &str, body: &str, hash: &str) {
    crate::win_toast::toast(title, body, hash);
}
#[cfg(not(windows))]
pub fn toast(_title: &str, _body: &str, _hash: &str) {}

#[cfg(windows)]
mod win_toast {
    use std::os::windows::process::CommandExt;
    pub fn toast(title: &str, body: &str, hash: &str) {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let result = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                include_str!("toast.ps1"),
            ])
            .env("MW_TITLE", title.replace('\0', ""))
            .env("MW_BODY", body.replace('\0', ""))
            .env("MW_URL", format!("http://localhost:{}/#{hash}", crate::api::PORT))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        if let Err(e) = result {
            eprintln!("notifikasi gagal: {e}");
        }
    }
}
