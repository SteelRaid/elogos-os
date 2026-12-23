# M7Wall for Chess OS — Build Report

Date: 2026-12-22. Upstream: https://github.com/aamir-dev7/M7Wall (MIT, © 2026 Minato Dev7).
User approval on record: "Allow hai m 7" after execution-risk warning. Direct app used, no recreation.
ISO/overlay/debs dirs were NOT modified — parent does integration.

## TL;DR verdict

- **Built from source successfully** (not the release asset): Linux workspace v0.1.2,
  HEAD `44f9b65d6279064a52ff3eab4ef1cd9f7ff634dd`.
- **KDE Plasma 6 Wayland: will NOT show a wallpaper.** Upstream claims "KDE Plasma 6"
  supports wlr-layer-shell (README + `platforms/linux/packaging/gnome-wayland-note.md`);
  that claim is wrong for KWin. The code has **no KDE/Plasma-shell protocol and no
  XWayland/X11 fallback**: on any non-GNOME Wayland session it tries
  `zwlr_layer_shell_v1`, fails, logs `Wayland layer-shell unavailable: …`, and drops to
  a **Headless** backend — daemon stays alive (IPC works, Studio connects) but renders
  nothing, while still initialising wgpu. Measured headless RSS here: **~128 MB**
  (127,504–128,224 KB), i.e. over the <100 MB/app target and pure waste on Plasma Wayland.
- It **will** render on: a Plasma **X11** session (EWMH `_NET_WM_WINDOW_TYPE_DESKTOP`
  windows) and on wlr-layer-shell compositors (Hyprland, Sway, River, Niri, …).
- So for Chess OS as-is (KDE Wayland): shipping + autostarting M7Wall gives the user a
  Studio app and a 128 MB headless daemon, **not** a live wallpaper. Parent options:
  (a) ship it anyway for X11/other sessions and say so honestly, (b) don't autostart on
  KDE Wayland, (c) a real Plasma wallpaper plugin would be separate work (not done here,
  user asked for the direct app).

## What was built / exact commands

```sh
git clone --depth 50 https://github.com/aamir-dev7/M7Wall /tmp/m7wall
# /tmp is a 512M tmpfs and filled during the first build (os error 28), so the
# checkout was moved to ~/workspace/chess-os-iso/m7wall-src (12M, target/ removed after build)
export PATH="$HOME/.cargo/bin:$PATH"        # cargo 1.100.1 / rustc 1.100.1 (not on default PATH)
cd ~/workspace/chess-os-iso/m7wall-src/platforms/linux
cargo build --release --workspace -j 2      # 8m20s, exit 0, 8 float-literal warnings in studio
```

Notes:
- `cargo build --locked` fails upstream: `Cargo.lock` is out of sync with the v0.1.2
  version bump, so the lockfile was regenerated in the local checkout only.
- Host is Ubuntu 24.04; binaries need at most `GLIBC_2.39` → fine on Debian 13 (2.41).
- `ldd` for both binaries: only `libc.so.6`, `libm.so.6`, `libgcc_s.so.1`.
  Wayland/xkbcommon/xcb/Vulkan/EGL are dlopened at runtime, hence the deb Depends below.

| Binary | Size | SHA-256 |
|---|---|---|
| `m7wall-linux-daemon` | 8,298,960 B | `b472db30c2504691e9b22b1cdc5d1137f02899689b57a8de278e7edc781802c9` |
| `m7wall-linux-studio` | 14,336,840 B | `973b2bd5c28286b3b69ad2f64a7d88956b2c6f3b2f65f77127656838c5a39756` |
| `m7wall_0.1.2_amd64.deb` (ours) | 7,912,650 B | `8867e8a2d068138ee485b3b42c08c461e4adeb46f765e12f8400f6d0a3b5b5a4` |

Official release for comparison (not used): `linux-v0.1.2` (2026-12-21, prerelease)
`m7wall_0.1.2_amd64.deb` 7,894,932 B, upstream SHA256
`270c2c103c3a3538837a07d8d2cbfa78d25d25735b784c733059e3a67701d81e`;
AppImage 10,119,672 B, `61d3910bf07bd9aed768e8366a32e93f94cae50ae74ccfa929a321740693e84b`.
Our deb is slightly larger because it also seeds skel config/autostart (below).

## Package produced: `~/workspace/chess-os-iso/m7wall-package/`

```
m7wall_0.1.2_amd64.deb          ready to install / drop into the ISO package set
rootfs/                         same tree unpacked (DEBIAN/control + payload)
config/config.json              Chess OS default config (telemetry/update OFF)
autostart/m7wall.desktop        autostart suggestion (also inside the deb via skel)
SHA256SUMS
```

Deb payload: `/usr/bin/m7wall-linux-{daemon,studio}`,
`/usr/share/applications/m7wall.desktop` (Studio, upstream file, `Icon=m7wall`),
`/usr/share/icons/hicolor/512x512/apps/m7wall.png` (upstream brand icon),
`/usr/share/m7wall/shaders/*.wgsl` (3, see below — note: also compiled into the daemon
via `include_str!`, the copies are for reference/user editing),
`/usr/share/m7wall/config.default.json`, `/usr/share/m7wall/m7wall-autostart.desktop`,
`/usr/share/doc/m7wall/{copyright,gnome-wayland-note.md}`,
`/etc/skel/.config/m7wall/config.json`, `/etc/skel/.config/autostart/m7wall.desktop`.

Deb control: `Depends: libc6 (>= 2.39), libgcc-s1, libwayland-client0, libxkbcommon0,
libxcb1, libxcb-randr0`; `Recommends: ffmpeg, libvulkan1, mesa-vulkan-drivers, libegl1,
pulseaudio-utils | pipewire-bin` (ffmpeg is required at runtime for video wallpapers —
daemon shells out to `ffmpeg`/`ffprobe`; audio-reactive shells out to `parec`/`pw-record`).

Integration cautions for parent:
- `/etc/skel` only seeds **new** users. If the live/installed Chess user is created
  before this deb is installed, copy `config/config.json` → `~/.config/m7wall/config.json`
  and `autostart/m7wall.desktop` → `~/.config/autostart/m7wall.desktop` into that home
  (or the image's user template) explicitly. Without the seeded config, first run uses
  upstream defaults: **auto_update = true** and a diagnostics opt-in prompt in Studio.
- The deb is unsigned/local-built, same as other Chess OS debs presumably; version
  `0.1.2` matches upstream Linux workspace version.

## Config format + telemetry/update OFF

Config is JSON at `$M7WALL_CONFIG_DIR/config.json`, else `$XDG_CONFIG_HOME/m7wall/config.json`,
else `~/.config/m7wall/config.json` (`crates/shared/src/lib.rs: config_dir()`).
Logs in `<config>/logs/daemon.log`; IPC socket `$XDG_RUNTIME_DIR/m7wall.sock` (0600).

Upstream defaults (`Config::default`): `diagnostics_enabled: false`,
`diagnostics_prompt_shown: false`, **`auto_update: true`**, `current: "anime_multiverse"`,
`fps: Auto` (= 60 cap for shaders), `audio_reactive: false`, `paused: false`.

Seeded Chess config (`m7wall-package/config/config.json`, daemon-verified, see Tests):
- `"diagnostics_enabled": false` — telemetry OFF. When ON, daemon sends anonymous
  heartbeat/crash counts to Firestore (`firestore.googleapis.com`, project hardcoded in
  `crates/shared/src/diagnostics.rs`). Crash records are always written locally to
  `pending-crash.json`, but only sent if diagnostics is enabled.
- `"diagnostics_prompt_shown": true` — suppresses Studio's "Help improve M7Wallpaper?"
  opt-in banner so users are never nudged.
- `"auto_update": false` — update check OFF. The check lives in **Studio only**
  (daemon never checks): on first snapshot, if `auto_update`, Studio queries
  `api.github.com/repos/aamir-dev7/M7Wall/releases`. Manual "Check for updates" button
  in Studio Settings still works if the user clicks it.
- `"current": "nebula_drift"` — default live wallpaper (dark nebula shader; fits the
  black/dark Chess theme and is lighter than `anime_multiverse`). One-line change to
  `"anime_multiverse"` / `"synthwave_grid"` if Heitik prefers.
- `"fps": "Thirty"` — 30 FPS cap for the Celeron N3060/HD 400 (upstream Auto = 60).
- `"audio_reactive": false`, `"paused": false`, `"pause_fullscreen": true`,
  `"pause_battery": true`, `"muted": true`, `"scaling": "Fill"`, full 3-item builtin
  `library` (daemon re-adds builtins on load if missing, and resets an invalid
  `current` to `anime_multiverse`).

Other network behaviour, for honesty: Studio's **Discover** tab fetches the wallpaper
catalog (Firestore + `github.com/aamir-dev7/M7Wall-Wallpapers`) only when the user opens
that tab. Nothing else phones home with the seeded config.

## How daemon/studio run, CLI args

- **No CLI args at all** in either binary (no `env::args` parsing; `--help`/`--version`
  would just start the app). The AppImage wrapper's `--daemon` flag is packaging-level only.
- `m7wall-linux-daemon`: single-instance (exits 0 if IPC `Status` already answers),
  lowers its own priority, loads config, opens display backend, inits wgpu
  (Vulkan/GLES), renders per-display, serves IPC commands (apply/pause/next/settings…).
- `m7wall-linux-studio`: egui/eframe GUI (Library/Discover/Shaders/Audio/Displays/Settings);
  auto-spawns the daemon from its own directory (fallback: `PATH`) if not running.
- Autostart: upstream Studio toggle writes `~/.config/autostart/m7wall.desktop` with
  `Exec="<daemon path>"`. Our seeded autostart file is the same idea with
  `Exec=/usr/bin/m7wall-linux-daemon`, `Icon=m7wall`, `X-KDE-autostart-after=panel`.
  **Recommendation: on KDE Wayland consider not autostarting** (128 MB headless, no
  wallpaper) until/unless the session is X11 or a layer-shell compositor; the file is
  provided as requested and parent decides.

## Default shaders/wallpapers shipped

3 builtin WGSL shaders, compiled into the daemon (`renderer.rs` `include_str!`) and also
in `platforms/linux/shaders/`: `anime_multiverse` (6,172 B, upstream default),
`nebula_drift` (4,251 B, our Chess default), `synthwave_grid` (3,663 B).
No video wallpapers ship; users import MP4/WebM/MKV or WGSL/GLSL via Studio
(video needs system `ffmpeg`/`ffprobe`).

## Layer-shell / KDE fallback — code evidence

- `DisplayServer::detect_from_env` (`shared/src/lib.rs`): any Wayland session that isn't
  GNOME → `WaylandLayerShell`. A unit test even asserts KDE → `WaylandLayerShell`.
  There is no probing of actual compositor globals at detect time.
- `WaylandBackend::init` (`daemon/src/display.rs`): binds `zwlr_layer_shell_v1` from the
  registry; if absent → error `"Compositor does not support zwlr_layer_shell_v1"`.
  Surfaces are `Layer::Background`, anchored all edges, `exclusive_zone(-1)`,
  keyboard-interactivity None — correct layer-shell usage where supported.
- `DisplayBackend::open`: on that error → log WARN → `Ok(Self::Headless)`.
  `Headless`/`GnomeWayland` return no displays, no render targets, no pointer,
  no fullscreen detection. **No X11/XWayland attempt, no `org_kde_plasma_shell`,
  no retry.** Daemon + IPC + Studio keep running; status string still says
  "Wallpaper playing" on the Wayland path (initial status only special-cases
  GNOME/Headless-detect/no-GPU/paused), so Studio can misleadingly look healthy.
- X11 path is real: per-output windows with EWMH desktop type + XRandR (`x11rb`,
  `dl-libxcb`). Fullscreen-pause on Wayland only knows Hyprland (`hyprctl`) and
  Sway (`swaymsg`).

## Tests actually run

1. Release build exit 0; `file` = x86-64 PIE, stripped; max `GLIBC_2.39`.
2. `dpkg-deb --build/--contents` OK; payload listed above; `config.json` valid JSON.
3. Headless smoke test with seeded config (`M7WALL_CONFIG_DIR` + `XDG_RUNTIME_DIR`
   in /tmp, no display env): daemon stayed up, created `m7wall.sock` (0600),
   config untouched (sanitize found nothing to fix → format/keys/enums correct),
   RSS 128,224 KB.
4. Simulated KDE Wayland (`XDG_SESSION_TYPE=wayland`, `XDG_CURRENT_DESKTOP=KDE`,
   bogus `WAYLAND_DISPLAY`): log `Wayland layer-shell unavailable: Connect to Wayland
   compositor`, daemon stayed alive headless, RSS 127,504 KB. (Same fallback branch as
   a real KWin session missing the global; the exact KWin error text would be
   "Compositor does not support zwlr_layer_shell_v1".)
5. Not tested: actual rendering (no layer-shell compositor / X11 / KDE session here),
   Studio GUI, video playback, real N3060 performance. Parent QEMU test should check
   daemon log + RSS in the real Plasma session and confirm the headless verdict on-device.

## Files

- Source checkout: `~/workspace/chess-os-iso/m7wall-src/` (HEAD 44f9b65, `target/` removed)
- Package: `~/workspace/chess-os-iso/m7wall-package/` (deb + rootfs + config + autostart + SHA256SUMS)
- This report: `~/workspace/chess-os-iso/M7WALL-BUILD-REPORT.md`
