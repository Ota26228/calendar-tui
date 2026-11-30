// Google OAuth2 (desktop / loopback flow) for the Calendar API.
// client_id / client_secret are read from ~/.config/calendar-tui/client.json
// (the user creates it); the refresh token is cached in token.json next to it.
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const SCOPE: &str = "https://www.googleapis.com/auth/calendar";
const REDIRECT_PORT: u16 = 8585;

#[derive(Deserialize)]
struct Client {
    client_id: String,
    client_secret: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Token {
    refresh_token: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

fn config_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME が未設定です")?;
    let dir = PathBuf::from(home).join(".config/calendar-tui");
    std::fs::create_dir_all(&dir).ok();
    Ok(dir)
}

fn load_client() -> Result<Client> {
    let path = config_dir()?.join("client.json");
    let data = std::fs::read_to_string(&path).map_err(|_| {
        anyhow!(
            "OAuth クライアント設定がありません。次を作成してください:\n  {}\n  {{\"client_id\":\"...\",\"client_secret\":\"...\"}}",
            path.display()
        )
    })?;
    Ok(serde_json::from_str(&data)?)
}

fn token_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("token.json"))
}

fn load_refresh_token() -> Option<String> {
    let data = std::fs::read_to_string(token_path().ok()?).ok()?;
    let t: Token = serde_json::from_str(&data).ok()?;
    (!t.refresh_token.is_empty()).then_some(t.refresh_token)
}

fn save_refresh_token(rt: &str) -> Result<()> {
    let t = Token { refresh_token: rt.to_string() };
    std::fs::write(token_path()?, serde_json::to_string_pretty(&t)?)?;
    Ok(())
}

fn enc(s: &str) -> String {
    s.replace('%', "%25").replace(':', "%3A").replace('/', "%2F")
}

/// Returns a usable access token. Uses the cached refresh token when valid;
/// if the refresh fails (expired/revoked token → invalid_grant), the stale
/// token is discarded and the interactive flow is run again (self-healing).
pub fn access_token() -> Result<String> {
    let client = load_client()?;
    if let Some(rt) = load_refresh_token() {
        match refresh(&client, &rt) {
            Ok(token) => return Ok(token),
            Err(_) => {
                // refresh token no longer valid → drop it and re-authorize
                let _ = token_path().map(std::fs::remove_file);
            }
        }
    }
    authorize(&client)
}

fn refresh(client: &Client, rt: &str) -> Result<String> {
    let resp: TokenResponse = ureq::post(TOKEN_URL)
        .send_form([
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("refresh_token", rt),
            ("grant_type", "refresh_token"),
        ])?
        .body_mut()
        .read_json()?;
    Ok(resp.access_token)
}

fn authorize(client: &Client) -> Result<String> {
    let redirect = format!("http://127.0.0.1:{REDIRECT_PORT}");
    let auth = format!(
        "{AUTH_URL}?response_type=code&client_id={}&redirect_uri={}&scope={}&access_type=offline&prompt=consent",
        enc(&client.client_id),
        enc(&redirect),
        enc(SCOPE),
    );
    let _ = std::process::Command::new("xdg-open").arg(&auth).spawn();
    eprintln!("ブラウザで Google 認証してください。開かない場合はこのURLを開く:\n{auth}");

    let listener = TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .context("ローカル認証サーバ(127.0.0.1:8585)を起動できませんでした")?;
    let (mut stream, _) = listener.accept()?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let code = req
        .split_whitespace()
        .nth(1)
        .and_then(|path| path.split("code=").nth(1))
        .map(|s| s.split('&').next().unwrap_or("").to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("認証コードを取得できませんでした"))?;

    let page = "<html><body>認証が完了しました。このタブを閉じてください。</body></html>";
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
        page.len(),
        page
    );

    let resp: TokenResponse = ureq::post(TOKEN_URL)
        .send_form([
            ("code", code.as_str()),
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("grant_type", "authorization_code"),
        ])?
        .body_mut()
        .read_json()?;
    if let Some(rt) = &resp.refresh_token {
        save_refresh_token(rt)?;
    }
    Ok(resp.access_token)
}
