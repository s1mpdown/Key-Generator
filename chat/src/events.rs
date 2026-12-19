//! Normalised live events the UI / stats / safety tabs consume.
//!
//! These are deliberately *not* the protobuf types. The wire schema
//! (`WebcastChatMessage`, `WebcastGiftMessage`, ...) changes without notice;
//! `parser::EventParser` is the only place that knows about it, and it maps
//! wire messages into the stable shapes below. Unknown wire methods are
//! preserved as [`LiveEvent::Unknown`] with their raw payload so nothing is
//! silently lost when TikTok adds a message type.

use std::collections::HashMap;

/// Minimal viewer identity. Every field except the ids may be missing on the
/// wire depending on room/region, so all of them are optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct User {
    /// Numeric TikTok user id, as string (ids exceed f64 precision; keep text).
    pub id: String,
    /// `@handle` without the `@` (wire: `uniqueId` / `displayId`).
    pub unique_id: String,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    /// e.g. moderator / subscriber / top-gifter flags, if the parser filled them.
    pub badges: Vec<String>,
}

impl User {
    /// Best display label for the chat list.
    pub fn label(&self) -> &str {
        if !self.unique_id.is_empty() {
            &self.unique_id
        } else if let Some(n) = &self.nickname {
            n
        } else {
            &self.id
        }
    }
}

/// One event from the live room. Timestamps are Unix milliseconds as reported
/// by the server when available (`common.create_time`), else receive time —
/// the parser decides; the UI should not assume monotonicity across reconnects.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    Chat(ChatEvent),
    Gift(GiftEvent),
    Like(LikeEvent),
    Follow(FollowEvent),
    Share(ShareEvent),
    Join(JoinEvent),
    ViewerCount(ViewerCountEvent),
    StreamEnd(StreamEndEvent),
    /// Any wire method we don't model yet. Keep method + raw protobuf bytes.
    Unknown(UnknownEvent),
}

/// `WebcastChatMessage` — a viewer comment.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatEvent {
    pub msg_id: Option<String>,
    pub user: User,
    pub comment: String,
    /// Custom emote ids embedded in the comment, if any.
    pub emote_ids: Vec<String>,
    pub timestamp_ms: Option<i64>,
}

/// `WebcastGiftMessage` — a virtual gift. See [`GiftStreakTracker`] before
/// counting these: streakable gifts arrive repeatedly while held.
#[derive(Debug, Clone, PartialEq)]
pub struct GiftEvent {
    pub msg_id: Option<String>,
    pub user: User,
    /// Recipient for targeted gifts (usually the host / battle partner).
    pub to_user: Option<User>,
    pub gift_id: i64,
    /// Filled from `giftDetails` or the room gift list; may be `None` early.
    pub gift_name: Option<String>,
    /// Diamond (coin) cost of one gift, if known.
    pub diamond_count: Option<i64>,
    /// Wire `giftDetails.type`: 1 = streakable/combo gift.
    pub gift_type: Option<i32>,
    /// Cumulative count within this send/streak (`repeatCount`).
    pub repeat_count: i64,
    /// `repeatEnd`: true when the streak is finished and `repeat_count` final.
    pub repeat_end: bool,
    /// Combo group id (`groupId`); same streak shares it. May be empty.
    pub group_id: String,
    pub timestamp_ms: Option<i64>,
}

impl GiftEvent {
    /// Total diamonds for the final count, if the unit cost is known.
    pub fn total_diamonds(&self) -> Option<i64> {
        self.diamond_count.map(|d| d * self.repeat_count.max(0))
    }
}

/// `WebcastLikeMessage` — batched likes. Reconcile with `total`; one event
/// is *not* one tap, and busy rooms drop individual updates.
#[derive(Debug, Clone, PartialEq)]
pub struct LikeEvent {
    /// Likes in this batch (`count`).
    pub count: i64,
    /// Running room total (`total`).
    pub total: i64,
    /// Viewer the batch is attributed to; often absent.
    pub user: Option<User>,
    pub timestamp_ms: Option<i64>,
}

/// Derived from `WebcastSocialMessage` whose display-text key contains
/// "follow". Emit this *or* a raw social event, never both (double-count).
#[derive(Debug, Clone, PartialEq)]
pub struct FollowEvent {
    pub user: User,
    pub timestamp_ms: Option<i64>,
}

/// Derived from `WebcastSocialMessage` whose display-text key contains "share".
#[derive(Debug, Clone, PartialEq)]
pub struct ShareEvent {
    pub user: User,
    /// e.g. which app/target the stream was shared to, if reported.
    pub share_target: Option<String>,
    pub timestamp_ms: Option<i64>,
}

/// `WebcastMemberMessage` — a join (or subscribe, `action == 3`). Not sent
/// for every viewer; never derive viewer count from these.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinEvent {
    pub user: User,
    pub member_count: Option<i64>,
    pub subscribed: bool,
    pub timestamp_ms: Option<i64>,
}

/// One top contributor row from `WebcastRoomUserSeqMessage.ranks`.
#[derive(Debug, Clone, PartialEq)]
pub struct Contributor {
    pub user: User,
    /// Coins/score for this room, as reported.
    pub score: i64,
    pub rank: Option<i64>,
}

/// `WebcastRoomUserSeqMessage` — periodic audience snapshot. `viewer_count`
/// is the number TikTok shows in the room; this is the stats tab's source.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerCountEvent {
    pub viewer_count: i64,
    /// Total unique viewers so far, if reported (`totalUser`).
    pub total_user: Option<i64>,
    pub popularity: Option<i64>,
    pub top_contributors: Vec<Contributor>,
    pub timestamp_ms: Option<i64>,
}

/// `WebcastControlMessage` indicating the stream ended (or was paused).
/// On `ended == true` the client must stop reconnecting and return to
/// live-status polling — the next stream gets a new room id.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamEndEvent {
    pub ended: bool,
    pub timestamp_ms: Option<i64>,
}

/// Unmodelled wire message, preserved verbatim for logging / future typing.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownEvent {
    /// Protobuf method name, e.g. `"WebcastBarrageMessage"`.
    pub method: String,
    pub payload: Vec<u8>,
}

/// Collapses streakable-gift repeats into a single final gift.
///
/// TikTok sends a type-1 gift repeatedly while the sender holds it:
/// `repeat_count` grows, `repeat_end == false`, same `group_id`. Counting
/// every message massively overcounts. Feed every [`GiftEvent`] through
/// [`GiftStreakTracker::observe`]; it returns `Some(final_gift)` exactly
/// once per streak (and immediately for non-streakable gifts).
#[derive(Debug, Default)]
pub struct GiftStreakTracker {
    /// group_id -> highest repeat_count seen so far in that streak.
    in_flight: HashMap<String, i64>,
}

impl GiftStreakTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the gift to display/count now, or `None` while a streak is
    /// still in progress (UI may show a provisional "xN…" from the raw event).
    pub fn observe(&mut self, gift: GiftEvent) -> Option<GiftEvent> {
        let streakable = gift.gift_type == Some(1) && !gift.group_id.is_empty();
        if !streakable {
            return Some(gift);
        }
        if gift.repeat_end {
            self.in_flight.remove(&gift.group_id);
            return Some(gift);
        }
        let seen = self.in_flight.entry(gift.group_id.clone()).or_insert(0);
        *seen = (*seen).max(gift.repeat_count);
        None
    }

    /// Streaks currently held open (for a "combo in progress" indicator).
    pub fn open_streaks(&self) -> usize {
        self.in_flight.len()
    }

    /// Drop all state — call on disconnect/stream end so a dead streak from
    /// the previous room can't suppress a gift in the next one.
    pub fn reset(&mut self) {
        self.in_flight.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gift(repeat_count: i64, repeat_end: bool) -> GiftEvent {
        GiftEvent {
            msg_id: None,
            user: User {
                id: "1".into(),
                unique_id: "fan".into(),
                ..Default::default()
            },
            to_user: None,
            gift_id: 5655,
            gift_name: Some("Rose".into()),
            diamond_count: Some(1),
            gift_type: Some(1),
            repeat_count,
            repeat_end,
            group_id: "g1".into(),
            timestamp_ms: None,
        }
    }

    #[test]
    fn streak_collapses_to_final_count() {
        let mut t = GiftStreakTracker::new();
        assert!(t.observe(gift(1, false)).is_none());
        assert!(t.observe(gift(5, false)).is_none());
        assert_eq!(t.open_streaks(), 1);
        let final_gift = t.observe(gift(9, true)).expect("final gift");
        assert_eq!(final_gift.repeat_count, 9);
        assert_eq!(final_gift.total_diamonds(), Some(9));
        assert_eq!(t.open_streaks(), 0);
    }

    #[test]
    fn non_streakable_gift_passes_through() {
        let mut t = GiftStreakTracker::new();
        let mut g = gift(1, false);
        g.gift_type = Some(2);
        assert!(t.observe(g).is_some());
    }
}
