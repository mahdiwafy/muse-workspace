//! Anggota grup selain Muse: API yang kompatibel dengan OpenAI, Claude Code, dan Codex.
//! Semuanya hanya diberi teks. Alat yang bisa membaca atau mengubah isi laptop dimatikan.

use muse_core::model::{Agent, AgentKind};
use serde_json::{json, Value};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

const API_LIMIT: Duration = Duration::from_secs(300);
/// Termasuk waktu Claude Code atau Codex memulai.
const CLI_LIMIT: Duration = Duration::from_secs(180);
const RULES: &str = "Anda anggota obrolan grup. Anda tidak punya alat apa pun. Jawab langsung dengan teks.";

/// Galat berupa kode yang dikenal web, atau `agen: penjelasan`.
pub async fn ask(agent: &Agent, dir: &Path, text: &str) -> Result<String, String> {
    let answer = match agent.kind {
        AgentKind::Api => api(agent, text).await?,
        AgentKind::Claude => {
            let args = [
                "-p",
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--disable-slash-commands",
                "--no-session-persistence",
                "--append-system-prompt",
                RULES,
            ];
            cli("claude", &args, &agent.model, dir, text).await?
        }
        AgentKind::Codex => {
            // Mode baca saja masih mengizinkan Codex membaca semua file, jadi alat shell ikut dimatikan.
            let args = [
                "exec",
                "--sandbox",
                "read-only",
                "--ignore-user-config",
                "-c",
                "features.shell_tool=false",
                "-c",
                "features.unified_exec=false",
                "--skip-git-repo-check",
                "--ephemeral",
                "--color",
                "never",
            ];
            cli("codex", &args, &agent.model, dir, &format!("{RULES}\n\n{text}")).await?
        }
    };
    let answer = answer.trim();
    if answer.is_empty() {
        return Err("agen: jawabannya kosong".into());
    }
    Ok(answer.into())
}

fn problem(detail: &str) -> String {
    let detail: String = detail.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    format!("agen: {detail}")
}

/// Alamat API harus HTTPS, kecuali yang berjalan di laptop ini, misalnya Ollama.
pub fn valid_url(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else { return false };
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    (url.scheme() == "https" || (url.scheme() == "http" && local)) && url.host_str().is_some()
}

/// Menulis nilai dalam tanda kutip untuk file konfigurasi curl.
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

async fn api(agent: &Agent, text: &str) -> Result<String, String> {
    let body = json!({
        "model": agent.model,
        "messages": [{ "role": "system", "content": RULES }, { "role": "user", "content": text }],
    });
    let url = format!("{}/chat/completions", agent.base_url.trim_end_matches('/'));
    // Kunci dikirim lewat stdin, agar tidak terlihat di daftar proses Windows.
    let mut config = format!("url = {}\nheader = \"Content-Type: application/json\"\n", quoted(&url));
    if !agent.sealed_key.is_empty() {
        let key = crate::dpapi::open(&agent.sealed_key).ok_or("kunci_rusak")?;
        config += &format!("header = {}\n", quoted(&format!("Authorization: Bearer {key}")));
    }
    config += &format!("data-raw = {}\n", quoted(&body.to_string()));

    #[cfg(windows)]
    let curl = format!("{}\\System32\\curl.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
    #[cfg(not(windows))]
    let curl = "curl".to_string();
    let args = ["--silent", "--show-error", "--proto", "=http,https", "--config", "-"];
    let out = run(&curl, &args, None, &config, API_LIMIT).await?;
    let reply: Value =
        serde_json::from_str(&out).map_err(|_| problem(&format!("bukan jawaban API: {out}")))?;
    if let Some(text) = reply["choices"][0]["message"]["content"].as_str() {
        return Ok(text.into());
    }
    let error = &reply["error"];
    Err(problem(error["message"].as_str().or(error.as_str()).unwrap_or("jawaban API tidak dikenal")))
}

async fn cli(name: &str, args: &[&str], model: &str, dir: &Path, text: &str) -> Result<String, String> {
    let mut args = args.to_vec();
    if !model.is_empty() {
        args.extend(["--model", model]);
    }
    // Dijalankan di folder kosong, jadi tidak ada proyek yang ikut terbaca.
    std::fs::create_dir_all(dir).map_err(|e| problem(&e.to_string()))?;
    #[cfg(windows)]
    {
        return match run(&format!("{name}.exe"), &args, Some(dir), text, CLI_LIMIT).await {
            Err(e) if e == "agen_tidak_ada" => {
                run(&format!("{name}.cmd"), &args, Some(dir), text, CLI_LIMIT).await
            }
            result => result,
        };
    }
    #[cfg(not(windows))]
    run(name, &args, Some(dir), text, CLI_LIMIT).await
}

async fn run(
    program: &str,
    args: &[&str],
    dir: Option<&Path>,
    input: &str,
    limit: Duration,
) -> Result<String, String> {
    let mut command = Command::new(program);
    command.args(args).kill_on_drop(true);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Claude Code menolak berjalan bila mengira dirinya berada di dalam Claude Code lain.
    for (name, _) in
        std::env::vars().filter(|(n, _)| n.starts_with("CLAUDECODE") || n.starts_with("CLAUDE_CODE_"))
    {
        command.env_remove(name);
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "agen_tidak_ada".to_string(),
        _ => problem(&e.to_string()),
    })?;
    let mut stdin = child.stdin.take().ok_or("agen: stdin tidak tersedia")?;
    let input = input.as_bytes().to_vec();
    let work = async move {
        let feed = async move {
            let _ = stdin.write_all(&input).await;
        };
        let ((), out) = tokio::join!(feed, child.wait_with_output());
        out
    };
    let out = tokio::time::timeout(limit, work).await.map_err(|_| "waktu_habis")?;
    let out = out.map_err(|e| problem(&e.to_string()))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(problem(if stderr.trim().is_empty() { &stdout } else { &stderr }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_laptop() {
        for url in ["https://api.openai.com/v1", "http://localhost:11434/v1", "http://127.0.0.1:1/v1"] {
            assert!(valid_url(url), "{url}");
        }
        for url in
            ["http://api.openai.com/v1", "http://localhost.evil.example", "file:///C:/x", "", "api.com"]
        {
            assert!(!valid_url(url), "{url}");
        }
    }

    #[test]
    fn curl_values_cannot_break_out() {
        assert_eq!(quoted("a\"\\b"), "\"a\\\"\\\\b\"");
    }
}
