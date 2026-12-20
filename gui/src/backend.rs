//! Real Streamlabs `slobs` backend. Token memory-only, never logged/persisted.
//! Login in system browser (PKCE loopback); OBS pushes video. Not an OBS clone.
use crate::model::{
    AccountInfo, AudienceSnapshot, Category, ChatMessage, ProxyStatus, SafetySettings,
    StatsSnapshot, StreamCredentials, StreamSetupForm,
};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError(pub String);
impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for BackendError {}
pub type BackendResult<T> = Result<T, BackendError>;
fn err<T>(m: impl Into<String>) -> BackendResult<T> {
    Err(BackendError(m.into()))
}

pub trait StreamBackend: Send {
    fn account(&mut self) -> AccountInfo;
    fn login(&mut self) -> BackendResult<AccountInfo>;
    fn search_categories(&mut self, query: &str) -> BackendResult<Vec<Category>>;
    fn proxy_status(&mut self) -> ProxyStatus;
    fn generate_stream_key(&mut self, form: &StreamSetupForm) -> BackendResult<StreamCredentials>;
    fn end_stream(&mut self) -> BackendResult<()>;
    fn chat_messages(&mut self) -> Vec<ChatMessage>;
    fn send_chat_message(&mut self, text: &str) -> BackendResult<ChatMessage>;
    fn stats(&mut self) -> StatsSnapshot;
    fn audience(&mut self) -> AudienceSnapshot;
    fn safety_settings(&mut self) -> SafetySettings;
    fn save_safety_settings(&mut self, settings: &SafetySettings) -> BackendResult<()>;
}

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) StreamlabsDesktop/1.20.4 Chrome/122.0.6261.156 Electron/29.3.1 Safari/537.36";
const BASE: &str = "https://streamlabs.com/api/v5/slobs";

pub struct StreamlabsBackend {
    token: Option<String>,
    account: AccountInfo,
    stream_id: Option<String>,
    safety: SafetySettings,
}
impl Default for StreamlabsBackend {
    fn default() -> Self {
        Self::new()
    }
}
impl StreamlabsBackend {
    pub fn new() -> Self {
        Self {
            token: None,
            account: AccountInfo::default(),
            stream_id: None,
            safety: SafetySettings::default(),
        }
    }
    fn agent() -> ureq::Agent {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(20))
            .build()
    }
    fn token(&self) -> BackendResult<&str> {
        self.token.as_deref().ok_or_else(|| {
            BackendError("Not logged in — click Login with Streamlabs first.".into())
        })
    }
    fn get_json(&self, url: &str) -> BackendResult<serde_json::Value> {
        let resp = Self::agent()
            .get(url)
            .set("Authorization", &format!("Bearer {}", self.token()?))
            .set("User-Agent", UA)
            .set("Accept", "*/*")
            .call()
            .map_err(|e| http_error("Streamlabs request", e))?;
        resp.into_json().map_err(|_| {
            BackendError("Streamlabs returned non-JSON (API may have changed).".into())
        })
    }
    fn fetch_info(&mut self) -> BackendResult<AccountInfo> {
        let v = self.get_json(&format!("{BASE}/tiktok/info"))?;
        let username = v["user"]["username"].as_str().unwrap_or("").to_string();
        if username.is_empty() {
            return err("Logged in but Streamlabs returned no TikTok username.");
        }
        self.account = AccountInfo {
            handle: format!("@{username}"),
            display_name: username,
            logged_in: true,
            can_be_live: v["can_be_live"].as_bool().unwrap_or(false),
            application_status: v["application_status"]["status"]
                .as_str()
                .unwrap_or("unknown")
                .to_string(),
        };
        Ok(self.account.clone())
    }
}
/// Surface the server's own error body (ureq hides it in Display), redacted.
/// Streamlabs Desktop maps start-stream 422 to live-access denied/banned.
fn http_error(context: &str, e: ureq::Error) -> BackendError {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let detail = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    ["message", "error", "detail"]
                        .iter()
                        .find_map(|k| v[*k].as_str().map(str::to_owned))
                        .or_else(|| {
                            v["errors"].as_object().and_then(|o| {
                                o.values().find_map(|x| {
                                    x.as_str().map(str::to_owned).or_else(|| {
                                        x.as_array()
                                            .and_then(|a| a.first())
                                            .and_then(|y| y.as_str())
                                            .map(str::to_owned)
                                    })
                                })
                            })
                        })
                })
                .unwrap_or_default();
            let detail: String = sanitize(&detail).chars().take(200).collect();
            if code == 422 {
                BackendError(format!(
                    "{context} failed (422): TikTok live access denied for this account \
                     (can_be_live=false matches). Check TikTok LIVE Manager / Streamlabs \
                     TikTok access approval, then re-login. Server said: {detail}"
                ))
            } else if detail.is_empty() {
                BackendError(format!("{context} failed: status code {code}"))
            } else {
                BackendError(format!("{context} failed ({code}): {detail}"))
            }
        }
        other => BackendError(format!(
            "{context} failed: {}",
            sanitize(&other.to_string())
        )),
    }
}
fn sanitize(s: &str) -> String {
    let mut out = String::new();
    for w in s.split_whitespace() {
        if w.contains("://") || w.len() > 60 {
            out.push_str("[redacted] ");
        } else {
            out.push_str(w);
            out.push(' ');
        }
    }
    out.trim().to_string()
}
fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
fn b64url(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((*c.get(1).unwrap_or(&0) as u32) << 8)
            | (*c.get(2).unwrap_or(&0) as u32);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        if c.len() > 1 {
            out.push(T[(n >> 6) as usize & 63] as char);
        }
        if c.len() > 2 {
            out.push(T[n as usize & 63] as char);
        }
    }
    out
}
impl StreamBackend for StreamlabsBackend {
    fn account(&mut self) -> AccountInfo {
        self.account.clone()
    }
    fn login(&mut self) -> BackendResult<AccountInfo> {
        use rand::RngCore;
        let mut raw = [0u8; 64];
        rand::thread_rng().fill_bytes(&mut raw);
        let verifier: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| BackendError(format!("Loopback bind failed: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| BackendError(e.to_string()))?
            .port();
        listener.set_nonblocking(true).ok();
        let url = format!("https://streamlabs.com/slobs/login?skip_splash=true&external=electron&tiktok&force_verify&origin=slobs&port={port}&code_challenge={challenge}&code_flow=true");
        open::that(&url).map_err(|e| BackendError(format!("Could not open browser: {e}")))?;
        let deadline = std::time::Instant::now() + Duration::from_secs(300);
        let code = loop {
            if std::time::Instant::now() > deadline {
                return err("Login timed out (5 min). Try again.");
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut buf = [0u8; 8192];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html><body><h2>Authentication successful! You can close this tab.</h2></body></html>");
                    let query = req.split_whitespace().nth(1).unwrap_or("");
                    let mut success = false;
                    let mut code = String::new();
                    for pair in query.split(['?', '&']) {
                        if let Some((k, v)) = pair.split_once('=') {
                            if k == "success" && v == "true" {
                                success = true;
                            }
                            if k == "code" {
                                code = v.to_string();
                            }
                        }
                    }
                    if success && !code.is_empty() {
                        break code;
                    }
                    return err("Login callback failed or was cancelled.");
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(200))
                }
                Err(e) => return err(format!("Login callback error: {e}")),
            }
        };
        let resp = Self::agent()
            .get(&format!(
                "{BASE}/auth/data?code_verifier={verifier}&code={}",
                pct(&code)
            ))
            .set("User-Agent", UA)
            .set("Accept", "*/*")
            .call()
            .map_err(|_| BackendError("Token exchange failed. Try login again.".into()))?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|_| BackendError("Token exchange returned non-JSON.".into()))?;
        if v["success"].as_bool() != Some(true) {
            return err("Token exchange rejected by Streamlabs.");
        }
        let token = v["data"]["oauth_token"].as_str().unwrap_or("");
        if token.is_empty() {
            return err("No oauth_token in Streamlabs response.");
        }
        self.token = Some(token.to_string());
        match self.fetch_info() {
            Ok(a) => Ok(a),
            Err(e) => {
                self.token = None;
                Err(e)
            }
        }
    }
    fn search_categories(&mut self, query: &str) -> BackendResult<Vec<Category>> {
        let q: String = query.chars().take(25).collect();
        let v = self.get_json(&format!("{BASE}/tiktok/info?category={}", pct(&q)))?;
        let mut out = vec![Category {
            name: "Other".into(),
            game_mask_id: String::new(),
        }];
        if let Some(arr) = v["categories"].as_array() {
            for c in arr {
                if let (Some(n), Some(id)) = (c["full_name"].as_str(), c["game_mask_id"].as_str()) {
                    out.push(Category {
                        name: n.to_string(),
                        game_mask_id: id.to_string(),
                    });
                }
            }
        }
        Ok(out)
    }
    fn proxy_status(&mut self) -> ProxyStatus {
        ProxyStatus {
            connected: self.token.is_some(),
            label: if self.token.is_some() {
                "Streamlabs session (memory only)".into()
            } else {
                "Not logged in".into()
            },
        }
    }
    fn generate_stream_key(&mut self, form: &StreamSetupForm) -> BackendResult<StreamCredentials> {
        // Payload verified field-for-field vs Loukious Stream.py and Streamlabs
        // Desktop tiktok.ts: title, device_platform=win32, category=game_mask_id
        // ("" = Other), audience_type 0|1, multipart. 422 = access denied.
        let boundary = "----KeyGeneratorBoundary7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        for (k, val) in [
            ("title", form.title.trim()),
            ("device_platform", "win32"),
            ("category", form.category_id.as_str()),
            ("audience_type", if form.mature { "1" } else { "0" }),
        ] {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{val}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        let resp = Self::agent()
            .post(&format!("{BASE}/tiktok/stream/start"))
            .set("Authorization", &format!("Bearer {}", self.token()?))
            .set("User-Agent", UA)
            .set(
                "Content-Type",
                &format!("multipart/form-data; boundary={boundary}"),
            )
            .send_bytes(&body)
            .map_err(|e| http_error("Go Live", e))?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|_| BackendError("Go Live returned non-JSON.".into()))?;
        let id = match &v["id"] {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let rtmp = v["rtmp"].as_str().unwrap_or("").to_string();
        let key = v["key"].as_str().unwrap_or("").to_string();
        if id.is_empty() || rtmp.is_empty() || key.is_empty() {
            let msg = v["message"]
                .as_str()
                .or_else(|| v["error"].as_str())
                .unwrap_or("missing id/rtmp/key in response");
            return err(format!("Go Live rejected: {}", sanitize(msg)));
        }
        self.stream_id = Some(id);
        Ok(StreamCredentials {
            stream_url: rtmp,
            stream_key: key,
            share_url: format!("https://www.tiktok.com/{}/live", self.account.handle),
        })
    }
    fn end_stream(&mut self) -> BackendResult<()> {
        let Some(id) = self.stream_id.clone() else {
            return err("No active stream id to end.");
        };
        let resp = Self::agent()
            .post(&format!("{BASE}/tiktok/stream/{}/end", pct(&id)))
            .set("Authorization", &format!("Bearer {}", self.token()?))
            .set("User-Agent", UA)
            .send_bytes(&[])
            .map_err(|e| http_error("End", e))?;
        let v: serde_json::Value = resp.into_json().unwrap_or(serde_json::Value::Null);
        if v["success"].as_bool() == Some(true) {
            self.stream_id = None;
            Ok(())
        } else {
            err("End not confirmed by Streamlabs — end it from TikTok app if it stays live.")
        }
    }
    fn chat_messages(&mut self) -> Vec<ChatMessage> {
        Vec::new()
    }
    fn send_chat_message(&mut self, _text: &str) -> BackendResult<ChatMessage> {
        err("Chat send not connected yet (read-only chat/gift viewer is next).")
    }
    fn stats(&mut self) -> StatsSnapshot {
        StatsSnapshot::default()
    }
    fn audience(&mut self) -> AudienceSnapshot {
        AudienceSnapshot::default()
    }
    fn safety_settings(&mut self) -> SafetySettings {
        self.safety.clone()
    }
    fn save_safety_settings(&mut self, s: &SafetySettings) -> BackendResult<()> {
        self.safety = s.clone();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pct_encodes() {
        assert_eq!(pct("Le Mans&x"), "Le%20Mans%26x");
    }
    #[test]
    fn b64url_no_pad() {
        assert_eq!(b64url(b"hello?"), "aGVsbG8_");
    }
}
