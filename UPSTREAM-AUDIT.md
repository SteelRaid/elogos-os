# Chess OS — Upstream Audit (2026-12-20)

Repos: Lemxy/WinRust, AndroLay/AetherRS, crabbyfiles/crabbyfiles, nikkoxgonzales/RENotepad.

**Method / limits (read first):** Read-only text audit only. A system security
execution-risk check failed on cloned upstream content, so **no upstream code was
built or run** — no `cargo build` (including the planned Crabby Linux build attempt),
no git commands inside clones after the stop order. Linux build verdicts below are
from source/README evidence, **not** from a local build. Clone state at audit time:
`upstream/winrust` and `upstream/aetherrs` complete; `upstream/crabby` empty
(clone incomplete) and `upstream/renotepad` absent — those two were audited from
their public GitHub README/license metadata via web text fetch, so their exact
LICENSE copyright lines were **not** read locally and must be verified from the
repo before any code is copied.

## Summary

| Repo | License | Language / GUI | Linux build? | Usable for Chess OS Linux Rust apps |
|---|---|---|---|---|
| WinRust | MIT **OR** Apache-2.0 (dual) | Rust, raw Win32 (`windows` 0.62 + `windows-sys` 0.61) | **No** — Windows-only by design | Design/UX reference; small pure-logic snippets only after per-file check. GUI code not portable. |
| AetherRS | Apache-2.0 (+ NOTICE) | Rust, native Win32 + Direct2D/DirectWrite/WinRT (`windows` 0.61) | **No** — Windows 10/11 x64 only | `aether-theme`, `aether-tz`, `aether-ical` crates have zero Win32 refs (portable logic/design tokens); rest not portable. |
| Crabby (crabbyfiles) | MIT (per GitHub/README badge) | Rust, **own cross-platform UI engine**, no frameworks/webview | **Yes, upstream-shipped** — v0.2.0 pre-release (2026-12-19) ships Linux x86_64 builds of 19 apps incl. Crabby Files; not locally build-verified (security block) | **Best candidate**: legally MIT, feasibly Linux-native. File manager + suite apps/engine could be adopted/ported wholesale, with attribution. Pre-release/unsigned, AI-built — audit before shipping. |
| RENotepad | MIT (per GitHub) | Rust, native Win32, Mica/Acrylic, MSVC + Windows SDK (`rc.exe`) | **No** — Windows 10/11 x64/ARM64 only | Design/behaviour reference for Chess OS text editor (tabs, dark default, encoding handling); GUI code not portable. Pure text-handling logic may port per-file. |

## 1. WinRust — Lemxy/WinRust

- **License (exact, read locally):** dual `MIT OR Apache-2.0`
  (`Cargo.toml: license = "MIT OR Apache-2.0"`). Files `LICENSE-MIT`
  ("MIT License / Copyright (c) 2026 Lemxy") and `LICENSE-APACHE` (Apache 2.0).
  Either license may be chosen by the user of the code.
- **What it is:** taskbar/topbar, File Explorer replacement, file search, Task
  Manager, settings, photo viewer etc. rebuilt in Rust for Windows 10/11 x64
  (README badge + warning text). Workspace members include `common`, `ReShell`,
  `plugins/{topbar,rtaskmgr-win32,rust-explorer,rs-shell,rs-wallpaper,photoview,rust-settings,…}`.
- **Windows-only evidence:** root `Cargo.toml` depends on `windows = 0.62`
  (Win32_Foundation/Com/Ole/TaskScheduler/Variant) and `windows-sys = 0.61.2`
  (Win32_Graphics_Dwm/Gdi/GdiPlus, Security, Registry, Services, UI_WindowsAndMessaging, …).
  168 of 345 `.rs` files reference `windows_sys`/`windows::Win32`; even the shared
  `common` crate is 29/37 Win32 files. No cross-platform GUI framework (no winit/egui/iced/gtk).
- **Linux build:** No. Not attempted (security block) and not feasible without a
  rewrite of the GUI/shell layer.
- **Design assets:** `docs/screenshots/*.webp` (taskbar, explorer, notepad,
  settings, benchmark), `assets/logo.svg`. Useful as visual reference only.
- **Reuse verdict:** Legally easy (pick MIT: keep copyright + license notice).
  Feasibly: layout/UX patterns, feature checklists, and any isolated pure-Rust
  logic (search/sort/format helpers) after per-file Win32 check. Do not expect
  to port windows, taskbar, explorer or task-manager code to Linux.

## 2. AetherRS — AndroLay/AetherRS

- **License (exact, read locally):** Apache-2.0. `LICENSE` is the Apache 2.0 text;
  `Cargo.toml: license = "Apache-2.0"`; `NOTICE` file: "AetherRS / Copyright 2026
  AndroLay and AetherRS Contributors … Licensed under the Apache License, Version 2.0".
  Also `THIRD_PARTY_NOTICES.txt` — check it before reusing bundled assets/code.
- **What it is:** "ultra-lightweight, modular Windows desktop ecosystem", 100%
  native Rust, 16–24 standalone apps (file manager, task manager, photos, search,
  notepad, paint, clock, media, settings…), floating "Aether Island" hub,
  wallpaper-adaptive accent. Platform badge: Windows 10/11 x64.
- **Windows-only evidence:** README: "Native Win32 & Direct2D desktop shell",
  "compiled natively in Rust with Direct2D/DirectWrite/WinRT". `Cargo.toml`:
  `windows = 0.61` with `Win32_Graphics_Direct2D`, `Win32_UI_WindowsAndMessaging`
  etc., plus `windows-core`, `windows-numerics`. 140 of 218 `.rs` files reference
  Win32; 34 reference Direct2D (`ID2D1`). Per-app `.manifest`/`.rc` files in `assets/`.
- **Portable parts (grep evidence):** `crates/aether-theme` (1 rs file, 0 Win32),
  `crates/aether-tz` (1, 0), `crates/aether-ical` (1, 0) — theme tokens / timezone /
  iCalendar logic with no windows dependency. `aether-core` is 8/8 Win32; island/widget
  SDKs touch Win32. These three small crates are the only plausible direct ports.
- **Linux build:** No for the suite/apps. Not attempted (security block).
- **Design assets:** `docs/screenshots/*.png` (calc, clock, paint, photos, search,
  settings…), `assets/logo/`, `assets/icons/`, `assets/social-preview.png`.
- **Reuse verdict:** Legally Apache-2.0: keep LICENSE + NOTICE attribution, mark
  modified files, no trademark use ("AetherRS" name/logo not granted). Feasibly:
  theme/design-token approach + tz/ical logic; everything visual is Direct2D/Win32
  and would be a rewrite on Linux, so treat screenshots as design reference.

## 3. Crabby — crabbyfiles/crabbyfiles

- **Clone state:** `upstream/crabby` was empty/incomplete at audit time; audited
  from public GitHub README/metadata (web text). **Verify the exact `LICENSE`
  file (copyright holder line) from the repo before copying code.**
- **License:** MIT — GitHub repo metadata "License: MIT", README badge
  "License: MIT", site states "MIT licensed, developed in the open on GitHub".
- **What it is:** "One file explorer, identical on Windows, Linux, and Mac. Pure
  Rust, own UI engine…" — now a suite: **19 core apps**, a shell, Settings and an
  agent-native API, identical on Windows/Linux/Mac. Own platform layer, renderer,
  text engine, TLS 1.3, SSH, codecs; crypto from audited RustCrypto/dalek crates
  (exact-pinned, allowlisted in CI). Light/Dark/Glass themes. No Electron/webview/frameworks.
- **Linux evidence:** README status: **v0.2.0 pre-release (2026-12-19)** — all 19
  apps as standalone portable zips plus full suite for **Windows x64 and Linux
  x86_64**, unsigned; macOS not yet in v0.2.0. Topics include `linux`,
  `cross-platform`, `pure-rust`. 632 screenshots in repo `screenshots/` (Light/Dark/Glass).
  Caveats from upstream itself: pre-release, unsigned, "built by AI agents under
  human direction", checklist ~9.9% (per project posts) — quality/security audit
  needed before shipping in Chess OS.
- **Linux build:** Yes per upstream release/CI — **not locally verified**: the
  planned local `cargo build` was cancelled under the security block. Do not
  claim a local build pass.
- **Reuse verdict:** Legally MIT (keep copyright + license notice in copies/
  substantial portions). Feasibly the **only one of the four that can actually
  supply Linux Rust app code** — file manager (Crabby Files: tabs, previews,
  nearby sharing) and potentially its UI engine/other suite apps, subject to:
  (1) completing the clone and reading LICENSE + dependency audit docs,
  (2) a security/quality review before building/running (execution-risk check
  failed on cloned content), (3) rebranding (MIT does not grant Crabby name/logo).

## 4. RENotepad — nikkoxgonzales/RENotepad

- **Clone state:** `upstream/renotepad` absent at audit time; audited from public
  GitHub README/metadata. **Verify exact `LICENSE` copyright line before copying.**
- **License:** MIT — GitHub metadata "License: MIT License (MIT)", README
  "Released under the MIT license".
- **What it is:** Windows 10 Notepad reverse-engineered and rebuilt in Rust with
  Windows 11 look: tabs, dark by default, Mica/Acrylic backdrops, ANSI/UTF-8/UTF-16
  + mixed line endings, .LOG files, JSON formatting, Markdown preview, folder pane,
  find/replace, ~0.7–2.5 MB single exe, no telemetry.
- **Windows-only evidence:** README: "native Win32 Notepad for Windows 10 and 11",
  "Currently available for Windows 10 / 11 (x64 & ARM64)", build "Requires the Rust
  MSVC toolchain and Windows SDK (`rc.exe` for icon and version resources)".
  Topics include `win32`, `windows`.
- **Linux build:** No. Not attempted (security block); Win32 GUI = rewrite.
- **Reuse verdict:** Legally MIT with attribution. Feasibly: behaviour/design spec
  for the Chess OS text editor (encoding/line-ending fidelity, tab model, dark
  Win11-style chrome as visual reference) and possibly isolated pure text logic
  after per-file check once cloned. No direct GUI port.

## Credit requirements (all four)

- **MIT (WinRust if MIT chosen, Crabby, RENotepad):** include the copyright notice
  and MIT license text in all copies/substantial portions; no warranty. Keep a
  `THIRD-PARTY-LICENSES` / About-screen credit naming project + author + repo URL.
- **Apache-2.0 (AetherRS; WinRust if Apache chosen):** include LICENSE, preserve
  NOTICE attribution (AetherRS NOTICE must travel with redistributions), state
  changes in modified files, no use of project names/trademarks/logos.
- Rebrand everything shipped as Chess OS: none of these licenses grant the
  upstream names, logos or icons as Chess OS branding.
- Before copying any Crabby/RENotepad code: finish the clones, read the exact
  LICENSE files, and (Crabby) its `docs/DEPENDENCY_AUDIT`/ADR docs. Before
  building/running any upstream code: resolve the security execution-risk block.

## Bottom line for Chess OS

1. **Crabby** is the only legally + feasibly portable code source for Linux Rust
   apps (MIT, own cross-platform engine, Linux builds shipped upstream) — pending
   clone completion, license-file verification, and security review.
2. **WinRust, AetherRS, RENotepad** are Windows-only Win32/Direct2D codebases:
   use as design/UX reference (screenshots listed above) and, at most, small
   pure-logic crates/snippets (AetherRS theme/tz/ical; per-file checks elsewhere),
   with MIT/Apache attribution as above.
3. No upstream build was run in this audit (security block) — "Linux: yes" for
   Crabby rests on upstream's own v0.2.0 Linux release, not local verification.
