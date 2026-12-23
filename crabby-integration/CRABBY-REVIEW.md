# Crabby integration — security review + build proof (2026-12-21)

Source: existing clone `chess-os/upstream/crabby`,
origin https://github.com/crabbyfiles/crabbyfiles.git,
commit `55ec3a748d42e2f4292539f36ac9ec4f80790d15` (2026-12-20).
Heitik permission to use crabbyfiles code: given (parent task).

## Security review (before any build/run)

- **License: MIT**, verified locally: `LICENSE` =
  "Copyright (c) 2026 Roshan Kumar Singh" + standard MIT text.
  Credit shipped in every .deb (`/usr/share/doc/crabby-*/copyright`
  + `NOTICE-crabby.md`); see `NOTICE-crabby.md` here.
- **No build scripts in tree**: zero `build.rs` in the workspace.
  No `.cargo/config.toml`, no git hooks config. Build was plain
  `cargo build --release --locked -j2 -p <pkg>...` — no upstream
  shell/install scripts were run.
- **Install script read, not run**: `packaging/linux/install.sh`
  is user-local (`~/.local/bin`, no sudo, no curl/wget/apt),
  with heavy path/manifest validation. We package .debs ourselves
  instead (`scripts/package-crabby.sh`).
- **Dependencies**: 112 packages in `Cargo.lock`; only 12 direct
  external deps, all exact-pinned pure-Rust crypto
  (RustCrypto/dalek: sha2, sha1-legacy-HMAC, hmac, hkdf, aes-gcm,
  chacha20poly1305, x25519/ed25519/curve25519-dalek, aes, p256,
  argon2 in crabby-security only). Rest is path-only workspace
  crates. CI has a dependency allowlist + `cargo audit --deny
  warnings` (read in `.github/workflows/ci.yml`; not re-run here).
  Quarantined `crates/tls-rustls` + `research/kernel` excluded
  from workspace, not built.
- **Telemetry/network**: `docs/PRIVACY.md` + code grep agree —
  no telemetry/analytics/crash-upload endpoints; "telemetry"
  hits are all "no telemetry" strings/local storage analytics.
  Network code exists only where the feature is network:
  browser, mail (IMAP/SMTP), nearby sharing, SMB/WebDAV/FTP/SFTP
  in core, update check (manifest URL empty by default,
  `CRABBY_UPDATE_URL` inert in release builds). URL domains in
  source are overwhelmingly example/test domains.
- **unsafe/FFI**: 715 `unsafe {}` blocks / 80 files, concentrated
  in platform layer (X11 50, Wayland 50, macOS 46, single-instance
  31, terminal PTY 29) — expected for own platform layer, but it
  is real unsafe surface, AI-built, pre-release (v0.2.0,
  unsigned upstream). Hand-written parsers (archive/image/PDF/
  TLS/SSH) are the main risk class; upstream `SECURITY.md`
  acknowledges this. `Command::new` 194 sites, mostly tests and
  system-tool calls (git, xdg-open, kill…).
- **Linux backend**: X11 is the default (`CRABBY_BACKEND` unset
  or `x11`); native Wayland is opt-in (`CRABBY_BACKEND=wayland`,
  upstream: mock-compositor verified only). On Chess OS KDE
  Wayland these run via XWayland — must be QEMU/real-session
  verified after ISO integration.
- **Subset decision**: packaged only local-only apps — Files,
  Calculator, Clock, Notes, Paint, Image Viewer, Calendar,
  Text Editor, Terminal, Task Manager. Excluded: Browser, Mail,
  Store, Agent/Agent-Host, Shell/Launcher/Login/Lock, Security,
  Firewall, Installer, Compat, Backup, Clipboard, Office,
  Archive/PDF/Media (Chess apps already cover those; Crabby
  versions can be added later after parser-risk review).
  Chess apps are kept unchanged; crabby-* install alongside,
  zero Conflicts/Replaces.

## Build proof

`cargo build --release --locked -j2` — all 10 built, exit 0
(calculator 4m32s; other 9 in one batch 18m31s, shared VM with
QEMU running). Binaries 1.7–10 MB; `ldd` = libc + libX11 chain
only (libX11/libxcb/libXau/libXdmcp/libbsd/libmd/libm/libgcc_s),
so .deb Depends = `libc6, libx11-6`.

Xvfb 1280x800 real-GUI test (`scripts/xvfb-test.sh`, isolated
HOME, screenshot after 10 s, RSS/PSS from /proc): **10/10 alive
and rendered** — see `screenshots/contact-sheet.jpg` + per-app
PNGs. Crabby Files shows its first-run import dialog.

| App | Binary | RSS | PSS |
|---|---|---|---|
| Crabby Files | 10 MB | **174.0 MB** | 151.7 MB |
| Crabby Calculator | 1.8 MB | 9.9 MB | 7.7 MB |
| Crabby Clock | 1.7 MB | 14.0 MB | 11.7 MB |
| Crabby Notes | 2.2 MB | 11.3 MB | 8.4 MB |
| Crabby Paint | 2.3 MB | 15.6 MB | 12.9 MB |
| Crabby Image Viewer | 2.7 MB | 10.3 MB | 7.6 MB |
| Crabby Calendar | 4.5 MB | 12.2 MB | 9.5 MB |
| Crabby Text Editor | 2.2 MB | 15.1 MB | 13.1 MB |
| Crabby Terminal | 2.1 MB | 13.2 MB | 11.0 MB |
| Crabby Task Manager | 2.1 MB | 13.1 MB | 11.2 MB |
| Chess Files (same method) | — | 124.4 MB | 99.6 MB |
| Chess Task Manager (same method) | — | 123.0 MB | 98.4 MB |

Honest read: 9/10 Crabby apps are ~8–12× lighter than Chess
egui apps on this software-GL VM (Chess numbers include Mesa
llvmpipe/LLVM; on HD 400 hardware GL Chess will be lower —
v11 Welcome measured ~43–48 MB RSS after trim). **Crabby Files
is the exception: 174 MB RSS at first run** (indexer/first-run
state not yet investigated) — do not make it the default file
manager until that is understood; Chess Files stays default.

## Packaging + ISO integration (prepared, NOT applied)

- 10 .debs in `debs/` (`crabby-*_0.2.0+chess1_amd64.deb`,
  697 KB–3.6 MB, total 13 MB), perms 755/644, MIT copyright +
  NOTICE in each, upstream .desktop + SVG icons (Files also PNGs).
  Extract-verified (`dpkg-deb -x`, binary 755, copyright present).
- `scripts/package-crabby.sh` rebuilds them; `scripts/xvfb-test.sh`
  re-tests; `scripts/integrate-into-iso.sh` stages them into
  `chess-os-iso/debs/` + removes `.stage-debs` — **refuses to run
  while an ISO build/QEMU is running** (verified: it refused
  during the other agent's QEMU session). ISO was NOT rebuilt
  and `chess-os-iso/debs/` was NOT touched.
- ISO rebuild step (when tree idle, as root):
  `crabby-integration/scripts/integrate-into-iso.sh --apply`
  then `cd ~/workspace/chess-os-iso && ./build-iso.sh`, then
  QEMU-boot and verify `dpkg -l | grep crabby` + launch from KDE
  menu via XWayland. Note build-iso Stage 3 log grep only lists
  chess-/goose- packages; crabby-* still install.
- Not done: QEMU/real-Wayland test, Crabby Files RAM
  investigation, archive/pdf/media Crabby variants, updating
  `chess-os/NOTICE.md` Crabby section (still says reference-only)
  once debs actually ship in an ISO/bundle.
