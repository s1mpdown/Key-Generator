# Game ID research — Le Mans Ultimate (LMU) on TikTok via Streamlabs

Date: 2026-12-19 (Asia/Tokyo)
Context: Ari streams Le Mans Ultimate, TikTok `@412i_`. In the existing
Loukious/StreamLabsTikTokStreamKeyGenerator, searching `Le Ma` reportedly
surfaced `Apple Man` and no Le Mans Ultimate.
Scope: research only. No IDs were invented. Anything not read from a live
authenticated Streamlabs response is marked **UNVERIFIED**.

## TL;DR

1. **There is no bundled game list.** The generator asks Streamlabs' server
   live: `GET https://streamlabs.com/api/v5/slobs/tiktok/info?category=<query>`
   with the user's Streamlabs Bearer token. The response `categories[]`
   entries are `{ full_name, game_mask_id }`. That server-side catalogue
   (Streamlabs proxying TikTok) is the only source of game IDs in this flow.
2. **No Le Mans Ultimate `game_mask_id` was found in any public source.**
   GitHub code search for `"Le Mans Ultimate" game_mask_id` returned 0 hits;
   web search found no TikTok category/ID listing for LMU. Combined with
   Ari's own `Le Ma` → `Apple Man` result, the working conclusion is:
   **LMU is (currently) not in the Streamlabs/TikTok category catalogue
   returned to this account** — but this is only definitively provable by
   running the authenticated search with Ari's token (probe list below).
3. **What is sent at go-live is the ID, not the name:**
   `POST https://streamlabs.com/api/v5/slobs/tiktok/stream/start`
   (multipart form) with fields `title`, `device_platform=win32`,
   `category=<game_mask_id>`, `audience_type=0|1`.
   The display name (`full_name`) never leaves the client.
4. **Free-text / custom game is not possible in this flow.** Typing a name
   that doesn't exactly match a returned `full_name` leaves
   `game_mask_id = ""`, which is exactly the built-in **Other** category.
   So "type Le Mans Ultimate anyway" silently streams as Other.
5. **Fallback that works today:** preset = **Other** (`category=""`) +
   put the game in the **title** (`Le Mans Ultimate | … #LeMansUltimate
   #SimRacing`). Optionally, if a close racing category exists in the live
   catalogue, use it — but its existence/ID must be captured from a live
   search first; do not hardcode a guessed ID.

---

## 1. Where the game list / IDs come from (evidence)

### Loukious generator — `Stream.py` (main @ a29f555)

Source: https://github.com/Loukious/StreamLabsTikTokStreamKeyGenerator
(`Stream.py`, SHA 0791f5d; `StreamLabsTikTokStreamKeyGenerator.py`)

```python
def search(self, game):
    if not game:
        return []
    game = game[:25]  # >25 chars -> API error 500
    url = f"https://streamlabs.com/api/v5/slobs/tiktok/info?category={game}"
    info = self.s.get(url).json()          # Authorization: Bearer <token>
    info["categories"].append({"full_name": "Other", "game_mask_id": ""})
    return info["categories"]

def start(self, title, category, audience_type='0'):
    url = "https://streamlabs.com/api/v5/slobs/tiktok/stream/start"
    files = (('title', (None, title)),
             ('device_platform', (None, 'win32')),
             ('category', (None, category)),       # <-- game_mask_id
             ('audience_type', (None, audience_type)))
    ...
    return response["rtmp"], response["key"]      # + response["id"]
```

UI behaviour (`StreamLabsTikTokStreamKeyGenerator.py`):

- Every keystroke in the Game Category box fires `stream.search(text)`;
  suggestions show `category['full_name']` only (IDs hidden).
- Selecting a suggestion, or loading a saved config, calls
  `fetch_game_mask_id(name)`: it re-searches and sets
  `self.game_mask_id` **only on an exact, case-sensitive
  `full_name == game_name` match**; otherwise `game_mask_id = ""`.
- Config (`config.json`) saves only the game **name** (`"game"`), title,
  audience_type and token — **not** the mask ID. On startup it re-derives
  the ID by exact-match search. (The Loukious obs-multi-rtmp fork instead
  saves the selected `game_mask_id` directly; see §6.)
- Go Live passes `self.game_mask_id` as `category`.

### Streamlabs Desktop itself (same backend, corroboration)

Source: https://github.com/streamlabs/desktop —
`app/services/platforms/tiktok/api.ts`, `app/services/platforms/tiktok.ts`

```ts
interface ITikTokGame { full_name: string; game_mask_id: string; }
// searchGames():
const url = `https://${host}/api/v5/slobs/tiktok/info?category=${searchString}`;
games = res.categories.map(g => ({ id: g.game_mask_id, name: g.full_name }));
games.push(this.defaultGame);              // { id: 'tiktok-other', name: 'Other' }
// startStream():
const game = opts.game === this.defaultGame.id ? '' : opts.game;
body.append('category', game);              // '' == Other on the wire
```

So the catalogue is server-side (Streamlabs `api/v5/slobs/tiktok/info`,
presumably backed by TikTok's LIVE game taxonomy). Neither the generator
nor Streamlabs Desktop ships a local list to patch. **A missing game is a
Streamlabs/TikTok catalogue gap, not a client bug** — Loukious said exactly
this about a missing Mario Kart World in issue #97 (2025-06-09):
"Then that issue is on Streamlabs/TikTok's side not this app."
https://github.com/Loukious/StreamLabsTikTokStreamKeyGenerator/issues/97

### Why `Le Ma` → `Apple Man`

The search is a server-side fuzzy/substring match over `full_name`s; the
client renders whatever returns, in server order, plus a synthetic
`Other`. If LMU isn't in the catalogue, near-miss names containing
similar letter sequences are all that can come back. Nothing client-side
filters or ranks them — a Rust clone could re-rank (exact/prefix first),
but cannot conjure a missing entry.

Implementation notes for the Rust version:

- Truncate the query to **25 characters** before sending (longer → HTTP
  500 per the Python comment; obs-multi-rtmp README says first 25 Unicode
  characters, full names remain selectable).
- The Python code does **not** URL-encode the query (raw f-string) —
  spaces/`&` in a query would break it. Rust version should percent-encode
  properly; that is a safe improvement, not a behaviour change.
- Debounce keystroke searches; the Python version spawns a thread per
  keystroke with no ordering guard.

## 2. Does Le Mans Ultimate have a TikTok game ID?

**Not found — treat as: no known ID (UNVERIFIED absence).**

Checks performed 2026-12-19:

- Web search `TikTok LIVE game category ID Le Mans Ultimate` — no category
  listing, no ID; only LMU game/Steam pages and one TikTok LIVE titled
  "Le Mans Ultimate online racing" (title text, not a category).
- GitHub code search: `"Le Mans Ultimate" game_mask_id` → **0 results**.
  Same for `"Assetto Corsa" "game_mask_id"`, `"iRacing" "game_mask_id"`,
  `"Gran Turismo" "game_mask_id"` → 0 each. Nobody appears to publish
  hardcoded mask IDs for racing titles (consistent with IDs only being
  obtainable from the authenticated endpoint).
- Ari's own live search (`Le Ma` → `Apple Man`, no LMU) is the strongest
  evidence for his account/region. Category catalogues can vary by
  account approval/region, so this may not be universal.

Caveat: the endpoint needs Ari's Streamlabs token, so this research could
not query the live catalogue directly. Definitive check = run the probe
queries in §5 with his token and log `full_name` + `game_mask_id` pairs.

Note: LMU existing as a Twitch/YouTube category, or as TikTok hashtags
(`#lemansultimate`, `#simracing` are in real use on TikTok), does **not**
imply a TikTok LIVE `game_mask_id`. Hashtags and LIVE categories are
separate systems.

## 3. Closest racing alternatives

**All UNVERIFIED** — none of these IDs/names were confirmed against the
live catalogue; they are probe candidates, ranked by audience overlap
with LMU (endurance/GT3 sim racing):

| Candidate search term | Why | Risk |
|---|---|---|
| `Assetto Corsa Competizione` | Same GT3/endurance audience as LMU's LMGT3 class | May be listed as `Assetto Corsa` only |
| `Assetto Corsa` | Bigger, older title; more likely catalogued | Broader audience |
| `iRacing` | Closest ranked-online sim audience | May not be catalogued (niche, subscription) |
| `Gran Turismo 7` / `Gran Turismo` | Large console racing audience | Wrong platform vibe; GT7 is PS-only |
| `Forza Motorsport` / `Forza Horizon` | Large racing audience | Arcade-leaning mismatch |
| `F1` (e.g. `F1 25`) | Huge motorsport audience | Open-wheel, not endurance |
| `rFactor 2` | LMU's engine lineage (Studio 397) | Very niche; unlikely catalogued |
| `Racing` / `Sim Racing` / `Motorsport` | Generic genre buckets, if they exist | May return unrelated titles |
| `Other` | Always available; `game_mask_id = ""` | No game-page discovery |

Guidance found for TikTok gaming generally: if the specific game isn't
listed, pick the closest genre rather than a generic category
(gamesnfans.tv TikTok gaming guide, search result 2026-12-19). That
supports preferring a real racing title above over `Other` **if** one is
actually returned by the live search — but mislabelling an LMU stream as
another specific game is a judgement call for Ari (discovery vs honesty);
`Other` + strong title is the clean default.

## 4. Custom / free-text game, or a hardcoded tag?

- **Free-text category: NO.** The start endpoint takes `category` =
  `game_mask_id`. There is no name field. Unmatched typed text → `""`
  (Other). Sending an arbitrary string as `category` (e.g. literally
  `"Le Mans Ultimate"`) is **UNVERIFIED and not recommended**: the server
  would most likely reject it (`invalid_params` is among Streamlabs'
  TikTok error types) or ignore it; no public source shows it working.
  Do not ship this without a live test on Ari's account.
- **Hardcoded ID: only if captured live.** If a probe (§5) ever returns
  LMU (catalogue additions happen — cf. Mario Kart World issue) or a
  chosen alternative, its `game_mask_id` can be stored in config. Prefer
  storing **both** name + ID (obs-multi-rtmp approach) and re-validating
  by search on startup, falling back to `""` if the ID no longer resolves.
  Never hardcode an ID copied from a forum/guess.
- **Hardcoded preset (recommended):** a one-click "LMU" preset in the Rust
  app = `{ title template, category: Other (""), hashtags in title }`,
  plus an optional "preferred category search term" that auto-selects an
  exact match if the catalogue later gains LMU. This gives Ari the
  one-click experience without pretending an ID exists.
- **Title is the real free-text channel.** `title` is sent verbatim.
  Put `Le Mans Ultimate` + class/track + `#LeMansUltimate #LMU
  #SimRacing` there. (Title length limits were not verified — keep it
  reasonably short; test live.)

## 5. Probe plan (needs Ari's token, 2 minutes, read-only)

With the Rust app (or any client) using Ari's Streamlabs token, GET
`…/tiktok/info?category=<q>` for each `q` and log every
`{full_name, game_mask_id}`:

```
Le Mans Ultimate · Le Mans · LMU · Mans · Ultimate
Assetto Corsa Competizione · Assetto Corsa · iRacing
Gran Turismo · Forza · F1 · rFactor · Racing · Sim
```

- If `Le Mans Ultimate` appears → record its `game_mask_id` here, preset
  becomes real. 
- Else pick the best returned racing entry (or stay `Other`) and record
  that ID + exact `full_name` in config.
- Re-probe occasionally (e.g. on app update / monthly): catalogue gaps
  close over time.

Do not log/share the token itself; IDs and names are safe to record.

## 6. What exactly is sent at go-live (summary for implementation)

```
POST https://streamlabs.com/api/v5/slobs/tiktok/stream/start
Authorization: Bearer <Streamlabs token>
Content-Type: multipart/form-data

title            = <free text>
device_platform  = win32            (Streamlabs Desktop sends OS string)
category         = <game_mask_id>   ("" = Other)
audience_type    = 0 | 1            (1 = mature; Loukious always sends it,
                                     Streamlabs Desktop only if set)
→ { id, rtmp, key, chat_url?, … }
End: POST …/tiktok/stream/{id}/end → { success }
Info/search: GET …/tiktok/info[?category=<≤25 chars>]
→ { user, application_status, can_be_live, categories[]?, … }
```

Related: Loukious's obs-multi-rtmp fork documents the same model —
searchable dropdown with an **Other** option, 25-char search truncation,
selected `game_mask_id` saved and used directly at start:
https://github.com/Loukious/obs-multi-rtmp

Out of scope / different flow: Loukious's native
`TikTokStreamKeyGenerator` (LIVE Studio/Android, room creation with
game/topic tags) uses TikTok's own APIs, not Streamlabs `game_mask_id`s.
Whether that taxonomy includes LMU was not verified here; only relevant
if the Rust app later adds a native mode.

## 7. Fallback plan (ship this)

1. Default preset **"Le Mans Ultimate"**: category `Other` (`""`),
   title template `Le Mans Ultimate | <class/track> #LeMansUltimate
   #SimRacing`, audience_type as Ari sets.
2. Category picker = live search exactly like Loukious (25-char cap,
   percent-encoded, debounced), always offering `Other`; store selected
   `full_name` **and** `game_mask_id`; re-validate on startup.
3. On startup (or a "Check for LMU" button), silently probe
   `category=Le Mans Ultimate`; if an exact `full_name` match appears,
   offer to switch the preset to it. This auto-heals if TikTok adds LMU.
4. Never send free-text or guessed IDs as `category`.
5. After the §5 probe with Ari's token, update this file with the real
   returned names/IDs and mark them VERIFIED with date.

## Sources

- https://github.com/Loukious/StreamLabsTikTokStreamKeyGenerator
  (`Stream.py`, `StreamLabsTikTokStreamKeyGenerator.py`, main @ a29f555)
- https://github.com/Loukious/StreamLabsTikTokStreamKeyGenerator/issues/97
- https://github.com/streamlabs/desktop
  (`app/services/platforms/tiktok.ts`, `…/tiktok/api.ts`)
- https://github.com/Loukious/obs-multi-rtmp (README: Other option,
  25-char search, saved `game_mask_id`)
- GitHub code search 2026-12-19: `"game_mask_id"` (49 hits, incl. above);
  `"Le Mans Ultimate" game_mask_id` and racing-title variants (0 hits)
- Web search 2026-12-19: TikTok LIVE category/LMU (no ID found);
  TikTok gaming category guidance (closest-genre tip)
