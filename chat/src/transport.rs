//! Transport abstraction: how we get connected to a room's event stream.
//!
//! Three backends are documented in README.md. The UI/stats code must not
//! care which one is active — signing fragility lives entirely behind this
//! trait, so swapping backends (or adding a self-hosted sign server) is a
//! config change, not a rewrite. No login/session handling here by design:
//! v1 is anonymous read-only viewing of a public room.

use std::fmt;
use std::time::Duration;

/// Which connection route a backend uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    /// Direct `wss://webcast-ws.tiktok.com/webcast/im/ws_proxy/ws_reuse_supplement/`
    /// with an anonymous `ttwid` cookie; no signing, no third party.
    /// Newest/least battle-tested — verify live before relying on it.
    DirectTtwid,
    /// Third-party sign server (EulerStream by default) performs the signed
    /// `/webcast/im/fetch/`; we open TikTok's WebSocket ourselves.
    /// Signed URL expires in ~30 s; each (re)connect spends one signing request.
    SignServer,
    /// Managed WebSocket relay (EulerStream/TikTool/…): they hold the TikTok
    /// connection and re-emit events. Least maintenance, external dependency.
    ManagedWebSocket,
}

/// A resolved live room. `room_id` changes every stream — never cache it
/// across streams; re-resolve from `unique_id` on every connect cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomRef {
    /// `@handle` without `@`.
    pub unique_id: String,
    pub room_id: String,
}

/// Connection lifecycle surfaced to the UI (status pill in the chat tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    /// Polling live-status, host not live yet.
    WaitingForLive,
    ResolvingRoom,
    /// Signing/fetching credentials (sign-server route only).
    Signing,
    Connecting,
    Connected,
    /// Socket dropped; backing off before the next full connect cycle.
    Reconnecting,
    /// Stream ended cleanly; back to polling for the next one.
    StreamEnded,
    /// Blocked / rate-limited / fatal — needs Ari's attention, not retries.
    Failed,
}

/// Error taxonomy. The distinction matters: each variant maps to a different
/// reconnect decision (see `reconnect::decide`), and conflating "offline"
/// with "blocked" either hammers TikTok or gives up on a live stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    /// Host is not live (room status != live). Poll, don't connect.
    Offline,
    /// Username does not exist.
    UserNotFound,
    /// TikTok refused us: HTTP 403/429, captcha, handshake rejection
    /// (`Handshake-Msg`). Stop and surface; retrying makes it worse.
    Blocked(String),
    /// Sign server rate limit (free tier). Long pause, suggest API key.
    SignRateLimited,
    /// Sign server / managed relay unavailable or returned garbage.
    SignServerError(String),
    /// Signed URL expired before use (~30 s) — re-sign, don't reuse.
    CredentialsExpired,
    /// Plain network failure (DNS, TLS, socket reset). Backoff + retry.
    Network(String),
    /// Stream ended mid-connection (control message / clean close).
    StreamEnded,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Offline => write!(f, "host is not live"),
            TransportError::UserNotFound => write!(f, "user not found"),
            TransportError::Blocked(m) => write!(f, "blocked by TikTok: {m}"),
            TransportError::SignRateLimited => write!(f, "sign server rate limit"),
            TransportError::SignServerError(m) => write!(f, "sign server error: {m}"),
            TransportError::CredentialsExpired => write!(f, "signed URL expired"),
            TransportError::Network(m) => write!(f, "network error: {m}"),
            TransportError::StreamEnded => write!(f, "stream ended"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Tunables shared by all backends.
#[derive(Debug, Clone)]
pub struct TransportConfig {
    /// Browser-like UA. On the sign-server route it must match the
    /// browser_name/browser_version the signature was computed for.
    pub user_agent: String,
    /// Optional sign-server / managed-relay API key (raises rate limits).
    /// Never a TikTok session cookie — that is out of scope for v1.
    pub api_key: Option<String>,
    /// Live-status poll interval while waiting for the host to go live.
    pub live_poll_interval: Duration,
    /// Heartbeat (`hb` frame) interval; overridden by the server's
    /// `Handshake-Options: ping-interval` when present. Default 5 s.
    pub heartbeat_interval: Duration,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
                         AppleWebKit/537.36 (KHTML, like Gecko) \
                         Chrome/131.0.0.0 Safari/537.36"
                .to_owned(),
            api_key: None,
            live_poll_interval: Duration::from_secs(45),
            heartbeat_interval: Duration::from_secs(5),
        }
    }
}

/// A chat/gift event source. The real implementations are async (tokio +
/// tokio-tungstenite); this skeleton fixes the *shape* — resolve, connect,
/// stream batches, heartbeat/ack internally — without pulling dependencies.
///
/// Implementation notes for whoever fills this in:
/// - `resolve_room`: unsigned `GET /api-live/user/room`, HTML `SIGI_STATE`
///   fallback. Live iff roomId non-empty/non-"0" AND status == 2.
/// - `connect`: full cycle every time (resolve → sign → socket); dispatch
///   any initial batch from the signed fetch before live frames; send
///   `im_enter_room` once, `hb` on interval, `ack` when `need_ack`.
/// - Never enable WebSocket ping/pong timeouts — TikTok doesn't answer
///   protocol pings and the timeout kills healthy connections.
/// - Dedupe re-delivered batches after reconnect via cursor/message ids.
pub trait ChatTransport {
    fn kind(&self) -> TransportKind;
    fn config(&self) -> &TransportConfig;
}
