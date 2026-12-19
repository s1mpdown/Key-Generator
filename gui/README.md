# TikTok Stream Key Generator — GUI

Lightweight Rust GUI (egui/eframe) that gets a TikTok LIVE RTMP stream
URL + key so **OBS** can push the video.

**This is not an OBS clone.** No scenes, no sources, no capture, no encoder.
It only: sets up the LIVE room (title/topic/game), generates the stream
key, and shows chat/stats/audience/safety panels. Look follows TikTok
Live Studio (light, clean, tabbed), not OBS.

## Run

```sh
cargo run --release
```

Requires a Rust toolchain (1.76+). On Windows this builds a single
`tiktok-key-generator.exe`; no webview/Electron runtime needed.

## Layout

Tabs: **LIVE / Chat / Stats / Audience / Safety**, account menu top-right.

- **LIVE** — stream setup form (Title, Topic, Game incl. *Le Mans Ultimate*,
  Client mode, Region, Replay), stream connection panel (Stream URL /
  Stream key / Share URL with copy buttons, key masked with show toggle,
  Proxy status), broadcast card (Offline/Ready/LIVE/Paused status + timer,
  Go Live / Pause-Resume / End).
- **Chat** — message list, pinned message slot, send box.
- **Stats** — viewers / peak / likes / comments / new followers / diamonds.
- **Audience** — region / age / gender share bars.
- **Safety** — comment filter, followers-only chat, spam mute,
  blocked keywords, save.

## Backend integration (for the backend agent)

The GUI has **zero network/login code**. Everything external goes through
the `StreamBackend` trait in `src/backend.rs`:

```rust
pub trait StreamBackend {
    fn account(&mut self) -> AccountInfo;
    fn proxy_status(&mut self) -> ProxyStatus;
    fn generate_stream_key(&mut self, form: &StreamSetupForm)
        -> BackendResult<StreamCredentials>;
    fn go_live(&mut self, form: &StreamSetupForm, credentials: &StreamCredentials)
        -> BackendResult<()>;
    fn pause(&mut self) -> BackendResult<()>;
    fn resume(&mut self) -> BackendResult<()>;
    fn end_stream(&mut self) -> BackendResult<()>;
    fn chat_messages(&mut self) -> Vec<ChatMessage>;
    fn send_chat_message(&mut self, text: &str) -> BackendResult<ChatMessage>;
    fn stats(&mut self) -> StatsSnapshot;
    fn audience(&mut self) -> AudienceSnapshot;
    fn safety_settings(&mut self) -> SafetySettings;
    fn save_safety_settings(&mut self, settings: &SafetySettings) -> BackendResult<()>;
}
```

Data structs live in `src/model.rs`. To go real:

1. Implement `StreamBackend` with the actual TikTok login/token/RTMP flow.
2. Swap `StubBackend::new()` for it at the single construction site in
   `src/main.rs`.
3. Remove the stub banner on the LIVE tab (`panels/live.rs`) and enable the
   account-menu actions (`app.rs`).

`StubBackend` returns clearly-marked placeholder credentials
(`rtmp://push-rtmp.stub.invalid/live`, `STUB-KEY-…`) and sample panel data
so the whole flow can be exercised offline. Nothing it returns can stream.

## Files

```
Cargo.toml            eframe 0.29, release profile trimmed for size
src/main.rs           window setup + backend construction site
src/lib.rs            crate docs / module map
src/app.rs            shell: header, account menu, tabs, notice bar
src/theme.rs          Live Studio light theme + card/banner helpers
src/model.rs          data structs, enums, AppState + actions
src/backend.rs        StreamBackend trait + StubBackend
src/panels/live.rs    setup form + connection panel + Go Live/Pause
src/panels/chat.rs    chat placeholder
src/panels/stats.rs   stats placeholder
src/panels/audience.rs audience placeholder
src/panels/safety.rs  safety placeholder
```
