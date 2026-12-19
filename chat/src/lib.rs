//! Read-only TikTok LIVE chat/gift viewer core for the Rust stream-key
//! generator app. Unofficial: TikTok publishes no API for LIVE chat/gifts;
//! this models its internal Webcast push service (see `../README.md` for the
//! full research, signing options and ToS risk notes).
//!
//! Layering — each layer only depends on the ones above it:
//!
//! ```text
//! events     normalised LiveEvent structs the UI/stats/safety tabs consume
//! parser     wire boundary: WebcastPushFrame batches -> LiveEvent (trait)
//! transport  connection routes (direct ttwid / sign server / managed WS)
//! reconnect  pure backoff + error->decision policy for the client loop
//! ```
//!
//! No GUI, no login/session code, no sending chat. Std-only skeleton; the
//! async client (tokio + tokio-tungstenite + prost) plugs in behind
//! [`parser::EventParser`] and [`transport::ChatTransport`].

pub mod events;
pub mod parser;
pub mod reconnect;
pub mod transport;

pub use events::{
    ChatEvent, Contributor, FollowEvent, GiftEvent, GiftStreakTracker, JoinEvent, LikeEvent,
    LiveEvent, ShareEvent, StreamEndEvent, UnknownEvent, User, ViewerCountEvent,
};
pub use parser::{EventParser, FetchBatch, PushFrame, StubParser};
pub use reconnect::{decide, ReconnectDecision, ReconnectPolicy};
pub use transport::{
    ChatTransport, ConnectionState, RoomRef, TransportConfig, TransportError, TransportKind,
};
