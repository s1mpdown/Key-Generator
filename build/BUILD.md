# Build / toolchain — TikTok Stream Key Generator (Rust)

Scope of this doc: build & test infrastructure only. No app features.
Repo: https://github.com/s1mpdown/Key-Generator — **do not push** until Ari says go.
Checked 2026-12-19 (JST) from this VM.

## 1. Repo state (public, checked 2026-12-19 14:15 UTC)

- Fetching the repo page returns: **"This repository is empty."**
- No files, no README, no commits, so **no default branch exists yet** in
  practice (GitHub shows none for an empty repo; the first push creates it —
  use `main`).
- Consequence: whoever scaffolds first owns `Cargo.toml`, `.gitignore`
  (`/target`, `*.exe`, any local token/config files — never commit secrets),
  `rust-toolchain.toml`, and `.github/workflows/ci.yml` (draft in
  `build/ci.yml` next to this file; copy it there only when pushing is
  approved).

## 2. This VM — toolchain findings

VM: Ubuntu 24.04.5 LTS, x86_64, 4 CPU, ~7.8 GiB RAM, 124 GiB free disk.
git 2.43.0, Python 3.12.3, gcc 13.3.0, clang/LLD 23.1.8 (`lld-link-23`
present), curl/wget/zip present.

### As found (before this task)

| Thing | State |
|---|---|
| `rustc` / `cargo` / `rustup` | **not installed**, no `~/.cargo`, no `~/.rustup` |
| mingw (`x86_64-w64-mingw32-gcc`) | **not installed** |
| `cargo-xwin` / `cargo-zigbuild` / `zig` | not installed |
| apt candidate `rustc`/`cargo` | 1.75.0 (Ubuntu noble) — **too old, do not use** |
| apt candidate `gcc-mingw-w64-x86-64` | 13.2.0, available from universe |

### Installed during this task (user-local, persists in `~`)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
rustup target add x86_64-pc-windows-gnu
rustup component add rustfmt clippy
export PATH="$HOME/.cargo/bin:$PATH"   # needed in every new shell / agent exec
```

Resulting versions:

```
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)
rustfmt 1.11.0-stable, clippy 0.1.100
installed targets: x86_64-unknown-linux-gnu, x86_64-pc-windows-gnu
```

Note: `~/.cargo/bin` is **not** on PATH by default in agent exec shells —
prefix commands with `export PATH="$HOME/.cargo/bin:$PATH"`.

**Disk trap (measured 2026-12-19):** `/tmp` is a **512 MB tmpfs** — a cargo
`target/` dir there fills it and builds die with `No space left on device`
/ bus errors. Keep the repo and `CARGO_TARGET_DIR` under `~/workspace`
(123 GiB free), never build in `/tmp`. Also consider `CARGO_BUILD_JOBS=2`
for big dep trees: shared CPU/RAM in this VM is modest and parallel rustc
on egui-sized trees is slow/memory-hungry. Delete `target/` after test
builds (storage hygiene).

### Cross-compile smoke test (throwaway hello-world in `/tmp`, since deleted)

- Native release build with the size profile in §5: **276 KB** stripped ELF.
- `cargo build --release --target x86_64-pc-windows-gnu` **without mingw
  fails at link time**, exactly as expected:
  `error: linker 'x86_64-w64-mingw32-gcc' not found`.
  Compilation itself succeeds, so `cargo check --target x86_64-pc-windows-gnu`
  works with no mingw at all — use that for fast Windows-API type checking
  (provided no dependency build script needs a target C compiler; see the
  ureq/aws-lc gotcha in §3, which is exactly that failure).
- mingw install (`apt-get install -y --no-install-recommends
  gcc-mingw-w64-x86-64`) was started to verify a full `.exe` link; see the
  addendum at the end of this file for the outcome. **Caveat:** apt-installed
  packages live outside `~` and can vanish on VM reboot/replacement, while
  the rustup install in `~/.cargo`/`~/.rustup` persists. Re-run the apt
  install if `x86_64-w64-mingw32-gcc` goes missing; `cargo check` for the
  Windows target keeps working regardless.

### Windows target options, ranked for this project

1. **`x86_64-pc-windows-msvc` on GitHub Actions `windows-latest`** — the
   release build. Native MSVC linker, no mingw runtime DLL questions,
   `+crt-static` so Ari's PC needs no VC++ redistributable. This is what
   ships. (Cannot be built in this Linux VM without cargo-xwin + MSVC SDK
   download/licence acceptance — not worth it.)
2. **`x86_64-pc-windows-gnu` cross from this VM** (rustup target + apt
   mingw) — local smoke-test `.exe` for Ari to try before CI exists.
   Verify DLL deps with `x86_64-w64-mingw32-objdump -p app.exe | grep
   'DLL Name'`; expect only Windows system DLLs, but if `libgcc_s_seh-1.dll`
   / `libwinpthread-1.dll` appear, either ship them alongside or treat the
   gnu build as test-only (recommended: test-only, MSVC ships).
3. On Ari's own PC (later, if wanted): rustup + "Desktop development with
   C++" VS Build Tools → native MSVC builds. Heavier install; CI makes it
   unnecessary.

## 3. Recommended crate stack (lightweight Windows GUI)

Goal: single small `.exe`, TikTok Live Studio look (dark, sidebar/tabs
LIVE / Chat / Stats / Audience / Safety), token generation for OBS.
Pin exact versions at scaffold time with `cargo add` and commit `Cargo.lock`
(binary crate → lockfile in git). Latest versions verified on crates.io
2026-12-19 via `cargo search` (snapshot, not a pin): `eframe`/`egui`
0.38.1, `ureq` 3.6.0, `tungstenite` 0.30.0, `keyring` 4.2.0,
`embed-resource` 3.0.12, `directories` 6.0.0, `arboard` 3.7.0,
`serde_json` 1.0.157, `anyhow` 1.0.105, `time` 0.3.55. Note `ureq` 3.x and
`keyring` 4.x are newer majors than most tutorials — check their current
docs/features at scaffold time rather than copying old snippets.

### GUI: `eframe`/`egui` with the **glow** backend (recommended)

- Immediate-mode, full custom dark theme — closest cheap route to the
  Live Studio look; tabs/sidebar are trivial; no webview, no Electron.
- Use `default-features = false`, enable `glow` (OpenGL) and **not** `wgpu`
  (wgpu adds several MB and driver surface for zero benefit in a form/tab UI).
  Turn off `accesskit`/`persistence` unless a tab actually needs them.
  Verified against eframe 0.38.1 (`cargo info eframe`): its defaults are
  `[accesskit, clipboard, default_fonts, links, system_fonts, wayland,
  web_screen_reader, wgpu, x11]` and its MSRV is **rust 1.95** (another
  reason apt's 1.75 is unusable). Suggested feature set:
  `eframe = { version = "0.38", default-features = false, features =
  ["glow", "clipboard", "default_fonts", "links"] }` — add `x11`/`wayland`
  back only if someone wants to run the GUI on Linux for dev.
- Alternatives considered and rejected for v1:
  - `slint` — prettier declarative UI, but GPL/commercial dual licence and
    a bigger runtime/compiler step; revisit only if egui looks too plain.
  - `iced` — wgpu-based, heavier binary, slower iteration for custom theme.
  - Raw Win32 via `windows` crate / `native-windows-gui` — smallest binary
    (~1–3 MB) but dark-theme/custom-drawn tabs are painful and slow to build.
  - Tauri — WebView2 dependency + web stack; not "lightweight native".

### Supporting crates (keep the tree small)

| Need | Crate | Why / notes |
|---|---|---|
| HTTP to token endpoints | `ureq`, **`default-features = false`, `native-tls`** | Sync, tiny, no tokio. Run on a worker thread, results via `std::sync::mpsc` + `ctx.request_repaint()`. **Measured gotcha (2026-12-19):** ureq 3.6 default features pull rustls+**aws-lc-sys**, whose build script needs a C compiler for the target — `cargo check --target x86_64-pc-windows-gnu` fails without mingw and the binary carries a full crypto lib. `native-tls` on Windows = Schannel (OS TLS, no bundled crypto, smaller). Suggested: `ureq = { version = "3", default-features = false, features = ["native-tls", "json", "gzip"] }`, add `cookies` only if the endpoint flow needs them. If rustls is ever required, use `rustls-no-provider` + ring, not the aws-lc default. |
| — alternative | `minreq` + `https-native` | Even smaller; uses Windows Schannel TLS. Fewer features (cookies/redirect control) — only if ureq proves too big. |
| — avoid | `reqwest` + `tokio` | Great crates, but async runtime adds MBs and complexity a button-and-tabs tool doesn't need. |
| Chat websocket (if/when) | `tungstenite` (`native-tls` feature) | Sync, thread-friendly, matches ureq model. Verified 0.30.0: default is handshake-only, TLS is opt-in — pick `native-tls` (Schannel) over `rustls-tls-*` for the same size/C-compiler reasons as ureq. |
| JSON | `serde` + `serde_json` | Standard; derive only on the structs needed. |
| Config file | `serde` + `toml`, paths via `directories` | Or hand-rolled JSON in `%APPDATA%` to drop a dep. |
| Secret storage | `keyring` (Windows Credential Manager) | Stream key / session token must **never** sit in a plaintext config. Fallback: DPAPI via the `windows` crate. Verified 4.2.0: default feature `v1` pulls Apple+Linux stores too — declare it under `[target.'cfg(windows)'.dependencies]` with `default-features = false, features = ["windows-native-keyring-store"]`, and stub/mock it on Linux so `cargo test` still runs in this VM. |
| Clipboard | egui built-in copy; `arboard` only if reading clipboard is needed | One less dep by default. |
| Errors | `anyhow` (app) / `thiserror` (if a lib crate appears) | |
| Logging | `log` + `env_logger` (or `fern`) | Keep default level quiet; never log the stream key. |
| Time | `time` | Smaller than `chrono` for formatting timestamps/countdowns. |
| Tray / notifications (optional, later) | `tray-icon`, `notify-rust` | Only if a tab actually needs them; each adds size. |
| Exe icon / version info | `embed-resource` (or `winres`) in `build.rs` | Windows-only build dep; guard with `#[cfg(windows)]`-style target check in `build.rs` so Linux `cargo check` stays clean. |

App entry must include `#![windows_subsystem = "windows"]` so no console
window flashes behind the GUI (keep a `--debug`/env-var path or log file for
diagnostics, since stdout disappears).

## 4. Build commands

### One-time VM setup (already done; repeat after VM replacement)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add x86_64-pc-windows-gnu
rustup component add rustfmt clippy
sudo apt-get update && sudo apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64  # only for full .exe link
```

### Day-to-day (from repo root)

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test                       # native Linux tests; keep core logic GUI-free so this works
cargo check --target x86_64-pc-windows-gnu   # Windows API check, no mingw needed
cargo build --release --target x86_64-pc-windows-gnu   # smoke-test .exe (needs mingw)
ls -lh target/x86_64-pc-windows-gnu/release/*.exe
x86_64-w64-mingw32-objdump -p target/x86_64-pc-windows-gnu/release/*.exe | grep 'DLL Name'
```

Optional `.cargo/config.toml` (only if the linker isn't auto-found; it was
auto-detected by name in the smoke test, so normally unnecessary):

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

### `rust-toolchain.toml` (commit this)

```toml
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
targets = ["x86_64-pc-windows-gnu"]
```

Pin an exact version (e.g. `channel = "1.100.1"`) before the first release
so CI and VM can't drift apart silently.

## 5. Release profile & binary-size expectations

```toml
[profile.release]
opt-level = "z"      # size; use 3 if a tab ever gets CPU-hot (it shouldn't)
lto = true
codegen-units = 1
panic = "abort"      # smaller; note: no unwinding — worker threads must not rely on catch_unwind
strip = true
```

For the MSVC release build add static CRT (CI does this via `RUSTFLAGS`):
`-C target-feature=+crt-static` — no VC++ redistributable needed on Ari's PC,
at a cost of roughly +0.5–1 MB.

Expected sizes (stripped, profile above; estimates from typical egui-glow
apps, to be replaced with measured numbers once the scaffold builds):

| Build | Expected `.exe` |
|---|---|
| Hello-world baseline (measured, Linux) | 276 KB |
| egui + glow GUI shell, tabs only | ~5–9 MB |
| + ureq/native-tls, serde_json, keyring, config | ~7–12 MB |
| Same but wgpu instead of glow | +4–8 MB (avoid) |
| Same but reqwest + tokio instead of ureq | +2–4 MB (avoid) |
| Raw Win32 (`windows` crate) equivalent | ~1–3 MB (rejected: dev cost) |

Rules of thumb: fonts/images embedded via `include_bytes!` count 1:1 —
subset fonts, compress images, or load from disk. **Do not UPX-pack** the
release exe: it reliably triggers antivirus false positives, which is the
last thing a stream-key tool needs. Unsigned exe will still trip SmartScreen
("unknown publisher") on first run — expected; code-signing is a later,
separate decision.

## 6. CI

Draft workflow: `build/ci.yml` (next to this file). When pushing is
approved, copy to `.github/workflows/ci.yml` in the repo. It provides:

- `check` job (ubuntu-latest): fmt, clippy `-D warnings`, `cargo test`,
  plus `cargo check --target x86_64-pc-windows-gnu`.
- `build-windows` job (windows-latest): release build for
  `x86_64-pc-windows-msvc` with `+crt-static`, uploads the `.exe` as a
  workflow artifact on every push/PR.
- `release` job: on `v*` tags only, attaches the exe to a GitHub Release.
  This is the only job with `contents: write`; everything else is read-only.

Before first CI run, confirm the binary/package name — the workflow reads it
from the `BIN_NAME` env var at the top (placeholder
`tiktok-key-generator`), so it's a one-line fix.

## 7. Open decisions for the swarm lead / Ari

1. Package/binary name (placeholder `tiktok-key-generator` used in CI).
2. GUI confirm: egui+glow (recommended) vs slint prettiness/licence trade-off.
3. Whether chat needs a websocket in v1 (adds `tungstenite`) or is HTTP-poll.
4. Code-signing / SmartScreen: accept unsigned for now (recommended v1).

## Addendum — verification results (2026-12-19)

Verified in this VM with throwaway scaffolds (deleted afterwards):

- ✅ Native release hello-world: builds, 276 KB stripped (size profile §5).
- ✅ `cargo check --target x86_64-pc-windows-gnu` on hello-world: passes,
  no mingw needed.
- ✅ `cargo check --target x86_64-pc-windows-gnu` on a minimal
  **eframe 0.38 glow + serde/serde_json + ureq 3 native-tls + anyhow**
  scaffold (the §3 stack, `windows_subsystem` attribute included): passes.
  Note eframe 0.38 needs `use eframe::egui;` — bare `egui::` paths don't
  resolve without a direct egui dependency.
- ❌ Same scaffold with ureq **default** features: fails in `aws-lc-sys`
  build script (`x86_64-w64-mingw32-gcc` not found) — see §3 gotcha.
- ⚠️ Full `.exe` link (`cargo build --target x86_64-pc-windows-gnu`):
  **not verified**. Without mingw it fails at link with
  `linker 'x86_64-w64-mingw32-gcc' not found` (expected). The mingw apt
  install was killed by a VM service restart mid-run, and afterwards the
  apt lists lock was held by a system apt process, so the install could
  not be retried in this session. First agent to need a local `.exe`
  should run the §4 apt command and then the §4 build + `objdump` DLL
  check, and update this addendum. CI's MSVC build does not depend on
  any of this.
