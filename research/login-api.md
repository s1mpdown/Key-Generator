# Streamlabs Login / TikTok RTMP Key API — Research

Date: 2026-12-19 (JST). Scope: login + go-live/end API only, for Ari's Rust
token/RTMP key generator (OBS does the streaming; this app is not an OBS clone).
User context: TikTok `@412i_`, main game Le Mans Ultimate (missing from the
existing generator's game list), SE.Live needs 1,000 followers for TikTok live,
Streamlabs route is the bypass.

Primary source read in full (2026-12-19, `main` @ `a29f55561f7712d1dbb241554f36b14f17d72d74`):
Loukious/StreamLabsTikTokStreamKeyGenerator — `TokenRetriever.py`, `Stream.py`,
`StreamLabsTikTokStreamKeyGenerator.py`. Cross-checked against
miukyo/obs-tiktok `src/tiktok-api.cpp` (same endpoints/payloads) and Loukious's
obs-multi-rtmp README (same `info` fields). **License: GPL-3.0** — reimplement
from the facts below, do not copy code verbatim into our repo.

## TL;DR

- This is Streamlabs Desktop's **private/undocumented `slobs` API**, not the
  public Streamlabs developer OAuth API. No `client_id`/`client_secret`, no
  refresh token. One opaque Bearer token (`oauth_token`) does everything.
- Login = PKCE-style flow in the **system browser** (password/2FA never touch
  our app), loopback callback, code+verifier exchanged for the token.
- Go live = one multipart POST that **creates the TikTok LIVE room** and
  returns `{id, rtmp, key}`. Paste `rtmp` + `key` into OBS (Custom service).
- End = one POST with the stream `id`. **No pause/resume/heartbeat endpoint
  exists** in either reference implementation.
- Prerequisites: TikTok account with **Streamlabs TikTok LIVE access**
  (apply via Streamlabs; <1,000 followers can still apply). Since 2025-07-07,
  Streamlabs TikTok access can be revoked if <50% of streamed content is
  gaming/gaming-adjacent — fine for LMU, worth knowing.

## 1. Login / OAuth flow (preferred: web PKCE)

Reference: `TokenRetriever.py`. Three token sources exist in the reference app,
in order of preference for us: **(a) web login, (b) manual paste, (c) scrape
Streamlabs Desktop's local storage** (avoid — see §6).

### 1a. Web login (PKCE + loopback callback)

1. Generate PKCE pair:
   - `code_verifier` = 64 random bytes, hex-encoded (128 hex chars).
   - `code_challenge` = base64url(SHA-256(verifier)), padding stripped
     (standard S256).
2. Bind a one-shot HTTP server on `127.0.0.1:<ephemeral free port>`
   (reference binds port 0, reads back the assigned port). Timeout 300 s.
3. Open the system default browser at:

   ```
   https://streamlabs.com/slobs/login?skip_splash=true&external=electron&tiktok&force_verify&origin=slobs&port=<port>&code_challenge=<challenge>&code_flow=true
   ```

   Notes: `tiktok` and `force_verify` are valueless flags; `external=electron`
   + `origin=slobs` make Streamlabs treat us as Streamlabs Desktop. There is
   **no `state` parameter** in the reference (see risks). User logs into
   TikTok/Streamlabs in the browser — QR, phone/email, Google, etc. all happen
   there, never in our app.
4. On success Streamlabs redirects the browser to the loopback server with
   query `?success=true&code=<auth_code>` (reference ignores the path).
   Anything else = failure. Reference replies with a static
   "Authentication successful! You can close this tab." page, then shuts the
   server down.
5. Exchange code for token:

   ```
   GET https://streamlabs.com/api/v5/slobs/auth/data?code_verifier=<verifier>&code=<auth_code>
   ```

   (Reference docstring says POST; the code actually does GET with query
   params. Secrets in a query string = must never log this URL.)
   Headers sent: `User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64)
   AppleWebKit/537.36 (KHTML, like Gecko) StreamlabsDesktop/1.20.4
   Chrome/122.0.6261.156 Electron/29.3.1 Safari/537.36`, `Accept: */*`,
   `Accept-Language: en-US`, `Sec-Fetch-Site: cross-site`,
   `Sec-Fetch-Mode: cors`, `Sec-Fetch-Dest: empty`. Unknown which are required.
6. Response (only fields the reference reads):

   ```json
   { "success": true, "data": { "oauth_token": "<opaque token>" } }
   ```

   Non-200, non-JSON, or `success != true` = login failed. Any other fields
   in `data` are unknown/unused — deserialize leniently, ignore extras.

### 1b. Token handling

- The token is used as `Authorization: Bearer <oauth_token>` on every API call.
- **No expiry, refresh, scope, or revocation handling exists in the
  reference.** Lifetime is unknown. Design for: any 401/403 or
  `success:false` on `info` → drop token, prompt re-login. Do not build a
  refresh flow; there isn't one to call.
- Do not confuse with the public Streamlabs API OAuth2
  (`streamlabs.com/api/v1.0/token`, `access_token` 60-min expiry +
  `refresh_token`, needs a registered app) — that API cannot create TikTok
  LIVE rooms. This private `slobs` token is a different credential with
  unknown (assume broad) scope: treat it as password-equivalent.
- Reference anti-patterns we must NOT copy: token printed to stdout
  (`print(f"Got Streamlabs OAuth token: {token}")`), token saved in plaintext
  `config.json` next to title/game, token shown in a reveal-able text field.

### 1c. "Load from PC" (reference only — recommend skipping in v1)

Reference scans Streamlabs Desktop's Chromium LevelDB:
`%appdata%\slobs-client\Local Storage\leveldb\*.log` (Windows) /
`~/Library/Application Support/slobs-client/Local Storage/leveldb/*.log`
(macOS), regex `"apiToken":"([a-f0-9]+)"`, takes the last match in the newest
file. Fragile (format changes, wrong account if multiple logins, file locked
while Streamlabs runs), looks like credential extraction to AV/ToS, and the
web flow makes it unnecessary. If ever added: explicit user click, read-only,
verify username via `info` before use.

## 2. Account info + eligibility

```
GET https://streamlabs.com/api/v5/slobs/tiktok/info
Authorization: Bearer <token>
User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36
  (KHTML, like Gecko) StreamlabsDesktop/1.17.0 Chrome/122.0.6261.156
  Electron/29.3.1 Safari/537.36
```

Response fields the reference reads (full payload unknown — expect more):

```json
{
  "user": { "username": "412i_" },
  "application_status": { "status": "<string, values unknown>" },
  "can_be_live": true
}
```

- `can_be_live == false` → reference disables title/category/mature/Go Live.
  Do the same, and surface `application_status.status` verbatim so Ari can
  see e.g. pending/rejected access instead of a dead button.
- Always display `user.username` after login and before Go Live. This is the
  guard against logging in with the wrong account (and against callback
  code-injection, §6): Ari should see `412i_` before anything goes live.
- The `StreamlabsDesktop/... Electron/...` UA is presumably fingerprinting the
  client as Streamlabs Desktop. Whether an honest UA works is **unknown** —
  test once with Ari's account; if it fails, keep the spoofed UA (documented
  here so it's a deliberate choice, version string may need bumping over time;
  reference itself is inconsistent: 1.17.0 for API, 1.20.4 for token exchange).

## 3. Game / category search (the Le Mans Ultimate problem)

```
GET https://streamlabs.com/api/v5/slobs/tiktok/info?category=<search text>
Authorization: Bearer <token>
```

Response adds:

```json
{ "categories": [ { "full_name": "<game name>", "game_mask_id": "<id>" } ] }
```

- Same endpoint as account info, with `?category=` it also returns matching
  categories. `game_mask_id` (not the name) is what Go Live sends.
- **Truncate search text to first 25 characters** — longer queries return
  HTTP 500 (reference comment; obs-multi-rtmp confirms "first 25 Unicode
  characters"). "Le Mans Ultimate" is 16 chars, so truncation is not why it's
  missing.
- Reference bug to fix in ours: it only accepts a category when
  `full_name` **exactly equals** the typed text; otherwise `game_mask_id`
  silently stays `""` (= "Other"). If TikTok's catalogue name differs at all
  (e.g. suffix/punctuation), the game silently becomes Other. Our UI must:
  search as-you-type (debounced), let Ari **click a suggestion**, store that
  `game_mask_id` directly, and show the selected category name + a clear
  "Other" state when none is selected. Never silently downgrade.
- Reference appends a synthetic `{full_name:"Other", game_mask_id:""}` —
  empty category is valid and means Other/no game.
- Reference does **not URL-encode** the query (raw f-string) — spaces/`&` in
  a game name can break it. We percent-encode properly.
- **Unknown: whether "Le Mans Ultimate" exists in TikTok's catalogue at all**
  under this API. Must verify live with Ari's token (search `Le Mans`,
  `Le Mans Ultimate`, `LMU`, `Le Mans Ultimate` variants) and record the
  `game_mask_id` if found. Do not hardcode an invented ID. Fallback if absent:
  category `""` (Other) + put "Le Mans Ultimate" in the title — and re-check
  periodically, catalogues grow. Persist Ari's last selected
  `{full_name, game_mask_id}` locally (non-secret) so it's one click next time.

## 4. Go live (create room, get RTMP URL + key)

```
POST https://streamlabs.com/api/v5/slobs/tiktok/stream/start
Authorization: Bearer <token>
Content-Type: multipart/form-data

title=<free text>
device_platform=win32
category=<game_mask_id, or "" for Other>
audience_type=0        (0 = normal, 1 = mature content)
```

- Multipart form fields (reference uses `requests` `files=` with
  `(None, value)` tuples = plain form fields, no filenames). miukyo's C++
  sends the same four fields via `curl -F`, defaulting empty title to
  "Live Stream", platform `mac` on macOS, `audience_type` `0`. We send
  `win32` (Ari is on Windows); keep platform a constant, not user input.
- Success response (only fields read by either implementation):

  ```json
  { "id": "<stream id>", "rtmp": "<rtmp(s) server URL>", "key": "<stream key>" }
  ```

  - `id`: needed for End. Type is not guaranteed string — deserialize
    flexibly (string-or-number) and keep the raw value for the end URL.
  - `rtmp`: server URL for OBS Settings → Stream → Service: Custom → Server.
  - `key`: stream key for OBS. Single-session: a new key per LIVE; old key
    dies when the stream ends. Treat like a password while live — anyone
    with URL+key can stream as Ari.
- Failure: reference only checks for missing `id`/`rtmp`/`key` and prints the
  body; it never checks HTTP status. Error body shape is **unknown**. Ours:
  check status, parse JSON if present, surface a sanitized message (never the
  token/key), distinguish "not eligible / can_be_live false" from network
  errors. Likely failure causes: no Streamlabs TikTok access, already live,
  bad/expired token, empty title.
- **This POST creates the LIVE room** — it is not a passive key lookup.
  Unknown: how long the room waits for RTMP ingest before expiring/auto-
  ending if OBS never connects. UX consequence: only call start when OBS is
  ready to stream, show URL/key masked with copy buttons, and warn Ari to
  start OBS promptly. Don't call start speculatively on app launch/login.
- Title: no length/validation in reference. TikTok's own LIVE Center is
  reported to cap titles at 32 chars — unverified for this API. Enforce a
  soft counter in UI, verify live, don't hard-block on an unconfirmed limit.
- Topic: **no separate topic parameter** in this API — category (game) is the
  only classification. Region/language: **no parameter** — presumably derived
  from account/IP server-side. Do not invent fields; extra fields are
  untested and could 500 like the >25-char search does.

## 5. End / pause

```
POST https://streamlabs.com/api/v5/slobs/tiktok/stream/<id>/end
Authorization: Bearer <token>
(no body)
→ { "success": true }
```

- Keep `id` in memory from start until end succeeds. If the app crashes
  mid-LIVE, reference loses the id and cannot end via API (miukyo advertises
  "Continue Stream" crash recovery, mechanism not in the API file read —
  likely persisted id/key, which we avoid for the key). Mitigation for us:
  persist only the non-secret stream `id` + start timestamp locally so a
  restarted app can still call End; never persist `key` or token alongside it.
  Also tell Ari the manual fallback: end the LIVE from TikTok app/LIVE Center.
- Order vs OBS: stop OBS streaming and call End; which-first is untested.
  Stopping RTMP ingest alone may leave the room hanging until TikTok times
  it out — always call End explicitly and confirm `success:true` before
  clearing UI state. Idempotency of double-End is unknown; treat
  "already ended" errors as ended after one retry max.
- **Pause: no endpoint.** Neither implementation has pause/resume/heartbeat/
  ping calls. Pause UX = OBS-side (BRB scene / pause) while ingest continues,
  or End + fresh Go Live (new key). Do not invent `/pause`. (TikTok's chat
  protocol has pause events, but that's the viewer side, not this API.)

## 6. Security design for our Rust app

- **No password in app, ever.** Login only in system browser via §1a; app
  never sees TikTok/Streamlabs credentials, cookies, or 2FA codes. No
  embedded webview login (phishing-shaped, breaks passkeys/QR).
- **Token local only, memory-only by default.** Keep token in RAM for the
  session; re-login each launch. No plaintext config, no registry, no cloud,
  no telemetry. If persistence is later explicitly approved, only via OS
  credential vault (Windows Credential Manager / `keyring` crate) — never a
  JSON file. Title/game/audience/stream-id prefs may persist; secrets may not.
- **No token/key logging.** Redact in `Debug`/error types (wrapper type with
  redacted `Debug`, e.g. `secrecy`/`zeroize`); never log request URLs (token
  exchange + code live in query strings), headers, or response bodies of
  start/auth calls. Reference printing the token is the anti-pattern.
- **Loopback callback hardening:** bind `127.0.0.1` only (never `0.0.0.0`),
  ephemeral port, one-shot (shut down after first callback or 300 s timeout),
  require `success=true` + non-empty `code`. Reference has no `state`;
  unknown if Streamlabs echoes one — test adding `state` and validating it,
  but don't depend on it. Residual risk: a local process racing the port /
  injecting its own code → app logs in as attacker's account. PKCE verifier
  (kept only in our memory) prevents code theft reuse, and mandatory
  username display (§2) catches wrong-account login before Go Live.
- **Stream key hygiene:** masked by default, reveal/copy on explicit click,
  auto-clear from UI on End, warn that clipboard/screenshots/stream overlays
  leak it, never show URL/key on a captured scene. Copy buttons put it in
  clipboard — note Ari streams his desktop; key must never be on screen
  while OBS captures that monitor.
- TLS only, system roots, sane timeouts (reference: 30 s token exchange;
  API calls have none — we set ~15 s), no redirect-following to non-
  streamlabs hosts with Authorization attached.
- Manual token paste fallback (reference has it): acceptable as advanced/
  debug path, masked field, same memory-only handling, warn Ari never to
  paste a token anyone sent him or into any website.

## 7. Risks / unknowns

1. **Unofficial API.** `slobs` endpoints are Streamlabs Desktop internals.
   They can change/break without notice (UA version, param names, PKCE
   requirement all changed historically — older forks used Selenium/cookies).
   No SLA; app must fail gracefully with "Streamlabs changed something,
   check for update" rather than crash or retry-loop.
2. **ToS / account risk.** Using Streamlabs' TikTok access from a third-party
   client + OBS is exactly what the reference does publicly, but it is not an
   officially supported integration. TikTok/Streamlabs could revoke LIVE
   access (incl. the <50% gaming rule). Ari's account, Ari's call — surface
   this once in-app/README, don't nag.
3. Token scope/lifetime/revocation unknown; assume broad + long-lived until
   proven otherwise (hence memory-only).
4. Full `info` payload, `application_status.status` values, error body
   shapes, `id` type, RTMP host/scheme format, title length limit, room
   no-ingest timeout, double-End and already-live behaviour: all unverified
   until tested with Ari's account (checklist §8).
5. Le Mans Ultimate catalogue presence/`game_mask_id`: unverified (§3).
6. Whether honest UA / added `state` param works: unverified.
7. GPL-3.0 reference: clean-room reimplement; keep this doc as the spec so
   code isn't copied.

## 8. Live verification checklist (with Ari, his account, token never shared)

Run once, record redacted results back into this file:

- [ ] Web login completes; callback path/query shape; `state` echoed if sent?
- [ ] `info` full key list (values redacted), `application_status.status`
      for Ari, `can_be_live` true?
- [ ] Category search: `Le Mans`, `Le Mans Ultimate`, `LMU` → names + ids.
- [ ] Start with title/category/audience set → `id` type, `rtmp` scheme/host
      pattern (redact key), OBS connects, LIVE appears as @412i_.
- [ ] Title >32 chars accepted? Empty title? Already-live second start error?
- [ ] End → `success:true`; second End behaviour; OBS-stop-only behaviour
      (does room end by itself, how fast?).
- [ ] Honest User-Agent instead of StreamlabsDesktop spoof: works or 403?
- [ ] Token still valid after app restart / next day (lifetime probe — but
      we still ship memory-only).

## Sources

- https://github.com/Loukious/StreamLabsTikTokStreamKeyGenerator (README +
  `TokenRetriever.py`, `Stream.py`, `StreamLabsTikTokStreamKeyGenerator.py`
  read via GitHub connector, 2026-12-19)
- https://github.com/miukyo/obs-tiktok (`src/tiktok-api.cpp` read via GitHub
  connector, 2026-12-19)
- https://github.com/Loukious/obs-multi-rtmp (README via search, 2026-12-19)
- https://streamlabs.com/platforms/tiktok (access + 50% gaming rule)
- https://support.streamlabs.com/hc/en-us/articles/24730717904795-Streamlabs-Announces-Integration-With-TikTok
- https://dev.streamlabs.com/docs/connecting-to-an-account (public OAuth2 —
  explicitly a different API from the `slobs` flow above)
