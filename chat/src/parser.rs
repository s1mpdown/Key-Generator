//! Wire-format boundary: `WebcastPushFrame` batches in, [`LiveEvent`]s out.
//!
//! Real implementation (next step, see README): generate prost bindings from
//! the vendored webcast `.proto`, decode the frame, gunzip the payload when
//! the `compress_type=gzip` header is present, decode `ProtoMessageFetchResult`,
//! then dispatch each `(method, payload)` pair through [`EventParser`].
//! This skeleton defines the shapes and the trait so transport/UI code can be
//! written before the schema is vendored.

use crate::events::{LiveEvent, UnknownEvent};

/// One decoded `WebcastPushFrame` (transport-level envelope).
#[derive(Debug, Clone, Default)]
pub struct PushFrame {
    pub seq_id: i64,
    pub log_id: i64,
    /// `"msg"` carries events; `"hb"`, `"ack"`, `"im_enter_room_resp"` are
    /// control frames to log/drop.
    pub payload_type: String,
    /// Usually `"pb"` (protobuf).
    pub payload_encoding: String,
    /// Frame headers, e.g. `("compress_type", "gzip")`.
    pub headers: Vec<(String, String)>,
    pub payload: Vec<u8>,
}

impl PushFrame {
    pub fn is_event_batch(&self) -> bool {
        self.payload_type == "msg"
    }

    pub fn is_gzip(&self) -> bool {
        self.headers
            .iter()
            .any(|(k, v)| k == "compress_type" && v == "gzip")
    }
}

/// One decoded `ProtoMessageFetchResult` batch.
#[derive(Debug, Clone, Default)]
pub struct FetchBatch {
    /// `(method, protobuf payload)` pairs, e.g. `("WebcastChatMessage", …)`.
    pub messages: Vec<(String, Vec<u8>)>,
    /// Cursor for the next fetch / dedupe across reconnects.
    pub cursor: Option<String>,
    /// Echo back in an `ack` frame when `need_ack` is set.
    pub internal_ext: Option<String>,
    pub need_ack: bool,
    /// First batch only (signed-fetch route): WebSocket base URL + params.
    pub push_server: Option<String>,
    pub route_params: Option<String>,
}

/// Maps one wire message to a normalised event.
///
/// Contract:
/// - Return `Some(event)` for modelled methods, `Some(Unknown)` for
///   unmodelled ones — never drop silently, TikTok adds methods constantly.
/// - Return `None` only for messages that are pure noise for this app
///   (decided explicitly per method, e.g. caption/heartbeat-ish types).
/// - Malformed payloads must not panic: return `Unknown` with raw bytes
///   (or `None` + a logged counter in the real impl).
pub trait EventParser {
    fn parse(&self, method: &str, payload: &[u8]) -> Option<LiveEvent>;

    /// Parse a whole batch, preserving order.
    fn parse_batch(&self, batch: &FetchBatch) -> Vec<LiveEvent> {
        batch
            .messages
            .iter()
            .filter_map(|(method, payload)| self.parse(method, payload))
            .collect()
    }
}

/// Placeholder parser: preserves everything as [`LiveEvent::Unknown`].
/// Lets transport + UI be exercised (method-name logging, counts) before
/// the protobuf schema is vendored. Replace with the prost-backed parser;
/// dispatch table will be:
///
/// ```text
/// WebcastChatMessage        -> Chat
/// WebcastGiftMessage        -> Gift
/// WebcastLikeMessage        -> Like
/// WebcastSocialMessage      -> Follow | Share (by display_text key)
/// WebcastRoomUserSeqMessage -> ViewerCount
/// WebcastMemberMessage      -> Join
/// WebcastControlMessage     -> StreamEnd
/// _                         -> Unknown
/// ```
#[derive(Debug, Default)]
pub struct StubParser;

impl EventParser for StubParser {
    fn parse(&self, method: &str, payload: &[u8]) -> Option<LiveEvent> {
        Some(LiveEvent::Unknown(UnknownEvent {
            method: method.to_owned(),
            payload: payload.to_vec(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_preserves_unknown_methods() {
        let batch = FetchBatch {
            messages: vec![("WebcastChatMessage".into(), vec![1, 2, 3])],
            ..Default::default()
        };
        let events = StubParser.parse_batch(&batch);
        assert_eq!(events.len(), 1);
        match &events[0] {
            LiveEvent::Unknown(u) => assert_eq!(u.method, "WebcastChatMessage"),
            other => panic!("expected Unknown, got {other:?}"),
        }
    }

    #[test]
    fn gzip_header_detected() {
        let frame = PushFrame {
            payload_type: "msg".into(),
            headers: vec![("compress_type".into(), "gzip".into())],
            ..Default::default()
        };
        assert!(frame.is_event_batch());
        assert!(frame.is_gzip());
    }
}
