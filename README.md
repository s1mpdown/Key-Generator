# Key-Generator — TikTok Stream Key Generator (Rust)

Lightweight TikTok LIVE **RTMP URL + stream key** generator for OBS.
Not an OBS clone: no scenes, sources, capture or encoder. OBS pushes the video.

## Use
1. Download `tiktok-key-generator.exe` from Actions artifacts (or a Release).
   Unsigned exe — Windows SmartScreen may warn; choose More info → Run anyway.
2. **Login with Streamlabs** — system browser opens, log in there
   (password/2FA never touch this app). Check it shows your TikTok handle
   (e.g. `@412i_`). `can_be_live` is advisory only — Go Live stays enabled
   even when it reports false; TikTok/Streamlabs decide on start.
   Requires Streamlabs TikTok LIVE access; this bypasses SE.Live's
   1,000-follower gate, it does not bypass Streamlabs/TikTok approval.
3. Title it (put **Le Mans Ultimate** in the title — TikTok has no LMU game
   category yet, so category = Other; the app live-searches after login and
   will show LMU if TikTok adds it). Pick a searched category if you want one.
4. **Go Live — generate stream key** creates the TikTok LIVE room.
   Paste Stream URL + key into OBS → Settings → Stream → Custom, then
   Start Streaming in OBS promptly. Keep the key secret, never on screen.
5. **End** here and stop OBS. Pause = OBS BRB scene (no pause API exists).

Token is memory-only: never saved, never logged, re-login each launch.

## Status / honesty
- Real backend: browser PKCE login, account/`can_be_live`, live game-category
  search, go-live (RTMP+key), end. Unofficial Streamlabs `slobs` API — can
  break without notice; use at your account's risk.
- Chat/gift/stats/audience tabs are placeholders (no fake data) — read-only
  chat/gift viewer is next. Safety toggles are local-only for now.
- Clean-room reimplementation from documented API behaviour; no code copied
  from the GPL-3.0 reference generator.

## Build
`cd gui && cargo build --release` — CI builds the Windows exe on every push.
Design/research notes: `research/`, `chat/`, `build/`.
