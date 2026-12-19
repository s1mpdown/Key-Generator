# TikTok LIVE chat / gift viewer — research + Rust skeleton

Scope: read-only chat + gift (+ like / follow / viewer count) for Ari's own
stream, to sit beside the OBS stream-key generator. **No GUI, no login code,
no sending chat, no moderation actions in this module.** Sending/moderation
needs an authenticated session and is a separate, higher-risk decision.

Researched 2026-12-19. Nothing here was live-tested against TikTok from this
machine (no Rust toolchain installed, no live room used) — treat every
endpoint/field below as "documented by the unofficial libraries", not verified.

## TL;DR recommendation

Build the viewer behind a **transport trait** (see `src/transport.rs`) with
three interchangeable backends, in this order of preference for a personal,
single-user desktop app:

1. **Direct webcast WebSocket with anonymous `ttwid` cookie** — newest reports
   (Sep 2026) say `wss://webcast-ws.tiktok.com/webcast/im/ws_proxy/ws_reuse_supplement/`
   accepts a connection with only a `ttwid` cookie, no `X-Bogus`/`X-Gnarly`
   signature and no third-party sign server. If that still holds when tested,
   this is the only route with no external dependency and no API key.
   Source: https://github.com/hua0512/rust-srec/pull/953
2. **EulerStream sign server (free tier / own API key)** — the route the
   established Node/Python/Java libraries use by default. You GET
   `https://tiktok.eulerstream.com/webcast/fetch?room_id=…`, it calls TikTok's
   signed `/webcast/im/fetch/` for you and returns the first protobuf batch
   (incl. `push_server`, `route_params`, `cursor`) plus cookies in
   `x-set-tt-cookie`; you then open the TikTok WebSocket yourself.
   Free tier is heavily rate-limited; an API key raises limits.
   Sources: https://ttlj.docs.isaackogan.com/configuration/signing/ ,
   https://www.eulerstream.com/docs/sign-server/custom-sign-servers ,
   https://packagist.org/packages/nargor/tiktok-live-connector-php
3. **Managed WebSocket (EulerStream `wss://ws.eulerstream.com`, TikTool,
   TikRelay…)** — they hold the TikTok connection and re-emit JSON/protobuf.
   Least maintenance, but a paid/rate-limited third party sits between Ari
   and his own chat, and his username/IP usage is visible to them. Only as
   fallback. Sources: https://docs.tikrelay.com ,
   https://github.com/tiktool/tiktok-live-api

Do **not** implement TikTok's signing (`webmssdk.js`: `msToken`, `X-Bogus`,
`X-Gnarly`, `_signature`) ourselves. It is obfuscated, browser-fingerprint
bound (UA / browser_name / browser_version must match the signature), and
changes regularly — every mature library delegates it. A Rust project
(`nglmercer/tiktok-signer`) runs the real `webmssdk` bundle headless in
QuickJS and claims a working signed `ws_direct` URI, but that is a large,
fragile dependency to vendor for a chat viewer.
Source: https://github.com/nglmercer/tiktok-signer

## There is no official API for this

TikTok does not publish a public API for reading LIVE chat/gifts/likes in
real time. Everything below is TikTok's **internal Webcast push service**,
reverse-engineered. The Node library says it plainly: "This is not a
production-ready API. It is a reverse engineering project."
Source: https://github.com/zerodytrash/TikTok-Live-Connector

### ToS / account risk (be honest with Ari)

- Reading your **own** public room's chat anonymously (no login) is the
  lowest-risk shape: no credentials to ban, traffic looks like a web viewer.
  It is still unofficial access to an internal service, so it can break or
  be blocked (403/429, captcha, IP throttling) at any time, with no notice.
- Anything that uses Ari's **session cookie** (sending chat, moderation,
  audience roster, subscriber-only rooms) puts the streaming account itself
  in scope for enforcement. Keep that out of v1.
- Using a third-party sign/managed service means trusting it with room ids
  (and, for managed WS, the full event stream). Never send it a session
  cookie unless a feature truly needs it.
- Rate-limit politely: poll live-status via HTTP, never by repeatedly
  connecting (each connect spends a signing request on route 2).

## How a connection actually works

### 1. Room-id discovery (unsigned, no login)

Given `@uniqueId`, resolve `room_id` + is-live. Two documented routes, used
as a fallback chain by the Node library (`fetchRoomId`: HTML → API → Euler):

- **JSON API:** `GET https://www.tiktok.com/api-live/user/room` with params
  `aid=1988&app_name=tiktok_web&device_platform=web_pc&app_language=en&browser_language=en-US&user_is_login=false&uniqueId=<name>&sourceType=54&staleTime=600000`.
  Live iff `data.user.roomId` is non-empty/non-`"0"` **and** a status field
  (`data.liveRoom.status`, else `data.user.status`) equals `2`. A room id
  alone does not mean live. `statusCode=19881007` = user not found,
  `19881005` = parameter error (e.g. missing `sourceType=54`).
  Source: https://piratetok.rosint.org/wiki/endpoints/api-live-user-room.html
- **HTML scrape:** `GET https://www.tiktok.com/@<name>/live`, extract
  `SIGI_STATE` / `__UNIVERSAL_DATA_FOR_REHYDRATION__` JSON
  (`liveRoom.liveRoomUserInfo.user.roomId`, `liveRoom.status`; status `2`/`4`
  = live in that shape). Source:
  https://piratetok.rosint.org/wiki/endpoints/live-page-html.html ,
  https://ttlc.docs.isaackogan.com/api/variables/fetchroominfofromhtmlroute/

Poll this (e.g. every 30–60 s, jittered) while waiting for Ari to go live in
OBS; only then spend a signing request / open the socket.
Source: https://ttl.docs.isaackogan.com/guides/check-live/

### 2. Signed fetch → WebSocket URL (route 2) or direct socket (route 1)

Route 2: the sign server calls
`https://webcast.tiktok.com/webcast/im/fetch/?aid=1988&app_name=tiktok_web&live_id=12&resp_content_type=protobuf&room_id=…&X-Bogus=…&msToken=…`
and returns the raw protobuf `ProtoMessageFetchResult`:
`push_server` (the `wss://…` base), `route_params`, `cursor`,
`internal_ext`, `need_ack`, and often the first `messages` batch (recent
chat history — dispatch these before the socket opens, or drop them if the
UI only wants live-from-now). Build the socket URL as
`push_server + route_params + client params + room_id + compress=gzip`.
Handshake sends the cookie jar + matching `User-Agent`, subprotocol
`echo-protocol`. **The signed URL expires in ~30 s** — connect immediately,
and every reconnect needs a fresh signing request.
Source: https://ttl.docs.isaackogan.com/advanced/websocket/

Route 1 skips the fetch: construct the `ws_reuse_supplement` URL with
`room_id` etc. and present a `ttwid` cookie (registered/cached
automatically by that implementation). Newer and less battle-tested —
verify against a real live room before committing the UI to it, keep route 2
as the fallback behind the same trait.

### 3. Frames on the socket

Every WebSocket binary message is a protobuf `WebcastPushFrame`
(`seq_id`, `log_id`, `service`, `method`, `headers[]`, `payload_encoding`,
`payload_type`, `payload`). Only `payload_type == "msg"` carries events;
its payload is a `ProtoMessageFetchResult` batch, gzip-compressed when the
frame header `compress_type=gzip`. Each item in the batch has a `method`
string (e.g. `WebcastChatMessage`) and a protobuf `payload` to decode with
that message type. Unknown methods must be preserved/skipped, never fatal —
TikTok adds types constantly (40+ known, 74 events in the Python catalog).

Client must send, all as `WebcastPushFrame` with `payload_encoding="pb"`:

| `payload_type` | Payload | When |
|---|---|---|
| `im_enter_room` | `WebcastImEnterRoomMessage{room_id, live_id=12, identity="audience"}` | once, after first batch |
| `hb` | `HeartBeatMessage{room_id, send_packet_seq_id++}` | every ~5 s, or `ping-interval` from `Handshake-Options` response header |
| `ack` | batch `internal_ext` (or `"-"`), with frame `log_id` | each batch with `need_ack` set |

Do **not** use WebSocket protocol ping/pong — TikTok doesn't answer them and
a pong timeout kills a healthy connection.
Source: https://ttl.docs.isaackogan.com/advanced/websocket/

### 4. Event types we care about

| Protobuf method | Our event | Key fields / gotchas |
|---|---|---|
| `WebcastChatMessage` | `Chat` | `user`, `comment`/`content`, `emotes[]`, `msg_filter`, `user_identity`. Most common message. |
| `WebcastGiftMessage` | `Gift` | `giftId`, `user`, `toUser`, `repeatCount`, `repeatEnd`, `comboCount`, `groupId`, `giftDetails`, `fanTicketCount`. **Streaks:** type-1 gifts repeat with `repeatEnd=0` while held; count once, at `repeatEnd=1`, using final `repeatCount` — see `GiftStreakTracker` in `events.rs`. Gift name/diamonds may need enrichment from the room gift list (`fetchRoomGifts`) if `giftDetails` is thin. |
| `WebcastLikeMessage` | `Like` | `count` (this batch), `total` (running), `user` (may be empty). Batched/throttled — reconcile with `total`, never assume 1 event = 1 tap. |
| `WebcastSocialMessage` | `Follow` / `Share` / `Social` | Split by `common.display_text.key` containing `follow`/`share` (older schema: `displayType`). Emit the derived event **or** the raw social, not both, or stats double-count. |
| `WebcastRoomUserSeqMessage` | `ViewerCount` | `total` (current viewers shown in room), `totalUser`, `popularity`, `ranks[]` (top contributors: user/score/rank), `seats[]`. Periodic snapshot — this, not join counting, is the viewer count. |
| `WebcastMemberMessage` | `Join` | `user`, `memberCount`, `action` (1=joined, 3=subscribed). Not sent for every viewer. |
| `WebcastControlMessage` | `StreamEnd` / `Control` | Stream pause/end — stop reconnecting on end. |
| `WebcastEmoteChatMessage`, `WebcastEnvelopeMessage`, `WebcastBarrageMessage`, `WebcastImDeleteMessage`, `WebcastRoomPinMessage`, battle/link-mic types… | `Unknown`/later | Preserve method + raw bytes in v1; promote to typed events only when a tab needs them. |

Sources: https://deepwiki.com/zerodytrash/TikTok-Live-Connector/5.2-event-types ,
https://ttl.docs.isaackogan.com/events/chat-and-audience/ ,
https://ttlc.docs.isaackogan.com/events/gifts-and-goals/ ,
https://ttl.docs.isaackogan.com/events/

User objects carry (among much else) `id`, `uniqueId`/`displayId`,
`nickname`, avatar image URLs, `followInfo`, badges. Keep our `User` struct
minimal (id, unique_id, nickname, avatar_url) and tolerate missing fields —
schema field presence does not guarantee a room populates it.

### 5. Protobuf schema in Rust

We need generated bindings for `WebcastPushFrame`, `ProtoMessageFetchResult`
and the message types above. Options:

- Vendor a `.proto` (the community schema: `isaackogan/TikTok-Webcast-Protobuf`,
  consumed by Node as `tiktok-live-proto/v3`) and generate with `prost` +
  `prost-build` in `build.rs`. **Licence warning:** that schema is modified
  AGPL-3.0 — integration into a client app is excepted, but offering a
  closed-source hosted relay/API to third parties is not. Fine for Ari's
  personal app; re-read before any public/commercial release.
  Source: https://raw.githubusercontent.com/nglmercer/tiktok-signer/main/crates/ttl-live-proto/README.md
- Or depend on an existing Rust crate (`piratetok-live-rs`, 0BSD, typed
  events over Tokio) and adapt its events into ours.
  Source: https://piratetok.rosint.org/wiki/libraries/rust.html

Either way, isolate generated types behind `parser::EventParser` so a schema
bump touches one file. This skeleton deliberately has **zero dependencies**
(std only) so it can drop into the workspace before those choices are made;
`Cargo.toml` lists the intended deps as comments.

### 6. Reconnect logic (outline, implemented as pure logic in `reconnect.rs`)

- Signed URLs expire (~30 s) and sockets drop; reconnect = full cycle:
  re-check live → re-resolve room_id (it changes per stream!) → re-sign →
  reconnect. Never reuse a stale signed URL.
- Exponential backoff with jitter, capped (e.g. 1 s → 60 s), reset after a
  connection survives ≥60 s. Separate budgets: signing rate-limit (429 from
  sign server → long pause, surface in UI), TikTok block (403/captcha →
  stop and tell Ari, don't hammer), stream ended (`ControlMessage` /
  live-check says offline → stop, back to polling).
- Dedupe on reconnect: batches can re-deliver; keep last `cursor`/message
  ids seen and drop repeats (the rust-srec provider dedupes re-deliveries).
- Heartbeat watchdog: no frame (incl. server `hb`) for ~3× ping interval →
  treat as dead, reconnect.

## Files in this skeleton

- `src/events.rs` — normalised event structs/enum the UI consumes
  (`ChatEvent`, `GiftEvent`, `LikeEvent`, `FollowEvent`, `ShareEvent`,
  `ViewerCountEvent`, `JoinEvent`, `StreamEndEvent`, `UnknownEvent`),
  `User`, and `GiftStreakTracker` (collapse combo repeats to one final gift).
- `src/parser.rs` — `EventParser` trait: `(method, payload_bytes) ->
  Option<LiveEvent>`, plus `PushFrame`/`FetchBatch` shapes and a
  `StubParser` that preserves unknowns. Real impl = prost decode per method.
- `src/transport.rs` — `ChatTransport` trait + `TransportKind`
  (DirectTtwid / EulerSign / ManagedWs), `RoomRef`, `ConnectionState`,
  `TransportError` taxonomy (Offline / Blocked / SignRateLimited / …).
- `src/reconnect.rs` — `ReconnectPolicy` (backoff+jitter, pure/testable)
  and `ReconnectDecision` mapping errors → retry/stop/poll.
- `src/lib.rs` — re-exports + crate docs. Inline `#[cfg(test)]` tests cover
  streak collapsing, backoff caps and error decisions (not run here — no
  toolchain on this box; run `cargo test` on Ari's PC / CI).

## Next steps (for whoever wires this up)

1. Spike route 1 (`ttwid` direct socket) against Ari's next live room;
   log raw method names. If blocked, spike route 2 with a free EulerStream
   key. Pick based on evidence, keep the other behind the trait.
2. Vendor the `.proto`, add `prost`/`tokio`/`tokio-tungstenite`/`reqwest`
   (rustls), implement `EventParser` for the 7 typed events above.
3. Feed events to the stats/audience tabs from the same `LiveEvent` stream;
   safety tab (block/mute words, slow-mode display) is local filtering of
   `ChatEvent` first — server-side moderation needs login, separate decision.
