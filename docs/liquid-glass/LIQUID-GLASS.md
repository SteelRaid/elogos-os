# Chess OS liquid glass — liquid-rust review + what was integrated

Date: 2026-12-21. Upstream cloned to `upstream/liquid-rust/`
(https://github.com/al1h3n/liquid-rust). ISO not touched, no ISO
rebuild (other agents own that wave).

## BLOCKER: upstream was not built or run

The clone tripped the system execution-risk check. Per that check the
upstream content must not be built, run, imported or tested until
Heitik explicitly approves going ahead anyway (same as the earlier
`watch` skill decision). So: **no upstream demo build, no upstream
screenshot, no upstream RAM/CPU measurement.** The review below is
read-only text inspection only, and it does not override that check.

To unblock: Heitik says "yes, build liquid-rust anyway", then the
demo/snapshot example can be built and measured on Xvfb.

## Read-only review (text only)

- License: dual **MIT OR Apache-2.0** (`LICENSE-MIT` Copyright (c)
  2026 al1h3n; `LICENSE-APACHE` present). Either license may be
  chosen; keep the copyright/license notice if code is ever copied.
- Version 0.2.6, edition 2024, `rust-version = "1.99"` (local rustc
  is 1.100.1, so the toolchain is new enough).
- Runtime deps (Cargo.toml): `wgpu 30` (default-features off, `wgsl`
  only), `bytemuck`, `glam`, `slotmap`. Dev deps: `winit`, `image`,
  `pollster`. No `build.rs`.
- `[lints.rust] unsafe_code = "forbid"` in its Cargo.toml; a text
  search of `src/`, `examples/`, `tests/`, `web/` found no `unsafe`,
  no network APIs (`std::net`/sockets/HTTP clients), and no process
  spawning. Shaders are two WGSL files embedded with `include_str!`
  (`src/shaders/glass.wgsl`, `pyramid.wgsl`).
- What it is: a **wgpu** renderer. You hand it a texture of your
  content plus glass shapes; it draws refraction (Snell lensing),
  frost (blur pyramid), rim light and spring motion on top, and you
  draw labels after it. Idle cost is designed to be zero (scene
  update returns false at rest; static content blur is cached).

## Why it does not drop into Chess OS as-is

1. **egui/glow vs wgpu.** Chess apps are eframe with the `glow`
   (OpenGL) backend (`Cargo.toml` workspace deps: eframe 0.32,
   features glow/x11/wayland — no wgpu). liquid-rust needs a wgpu
   device/queue and the UI rendered into a texture it can refract,
   with labels drawn in a second pass. Real integration = switch
   all 9 apps to eframe's wgpu backend + render-to-texture
   compositing. That is a rewrite of the rendering path of every
   app, not a panel/feature flag.
2. **HD 400 / N3060.** HD 400-class Intel graphics has no usable
   Vulkan under Mesa, so wgpu would fall back to its GL backend
   (WGSL translated to GLSL) — the least-tested path for this
   library, on the weakest GPU. Upstream's own bench (RTX 3060 Ti,
   1206x2622, 8 glass groups) is 0.7 ms/frame; at 1280x800 on
   HD 400 the full-screen copy + blur pyramid + per-pixel SDF would
   plausibly cost several ms per animated frame (estimate only,
   unmeasured — see blocker). Static/idle should be ~0 by design.
   RAM: wgpu + its shader compiler stack in every app, on top of
   the current ~43-48 MB idle RSS, is the wrong direction for 4 GB.
3. **KDE desktop.** liquid-rust is not a KWin effect and cannot be
   plugged into the compositor. Desktop glass on Chess OS is
   already KWin's own blur + translucency (`config/kde/kwinrc`:
   blur on, BlurStrength 8, NoiseStrength 2, translucency for
   move/resize/inactive). That is the right layer for window glass
   on this hardware; it is already configured and light.

Verdict: **not usable as a drop-in dependency for the egui apps or
the KDE desktop.** It would only make sense for a future standalone
wgpu app (e.g. a dock/launcher written directly on wgpu), after
Heitik approves building it and it is measured on real HD 400
hardware. License is not a problem (MIT OR Apache-2.0).

## What was integrated instead (original code, no upstream code)

Opt-in liquid-glass preview in shared `crates/chess-ui` (1.5.0),
zero new dependencies, default OFF so the v5 flat look is unchanged:

- `load/save_liquid_glass`, `liquid_glass_enabled`,
  `set_liquid_glass`: persisted `~/.config/chess-os/liquid-glass`
  ("on"/"off"), shared by all Chess apps, cached in egui temp data
  (no per-frame file reads). `CHESS_LIQUID_GLASS=1/0` overrides.
- `liquid_glass_frame`: translucent tinted fill, bright rim stroke,
  radius 18, soft shadow. `card()` and `glass_frame()` use it when
  enabled and paint a specular top edge, faint bottom bevel light
  and a subtle diagonal sheen over the card.
- `paint_liquid_backdrop`: deep ground + 5 soft colour blobs
  (14-layer alpha circles, no ring banding) so translucency is
  visible. Static shapes only; no animation, no repaint loop.
- Welcome 1.2.0: "Liquid glass (preview)" checkbox in Appearance,
  backdrop behind the scroll area when on, glass hero tile.
  Applies to every app using shared cards (Welcome, Disk, Task,
  Updater; Task also via `glass_frame`). File/Settings/Archive/
  PDF/Media keep their flat panels for now.
- Honest limit: this is translucent rim-lit glass, **not** real
  backdrop blur/refraction — egui/glow cannot sample what is behind
  a card. Real blur on the desktop remains KWin's job.

## KDE config (prepared, not applied)

`liquid-glass/kwinrc.liquid-glass` is a stronger-glass variant of
the current kwinrc blur/translucency settings for the ISO wave to
consider. It was NOT merged into `config/kde/kwinrc` (another agent
is editing that file for traffic-light buttons). Blur cost on
HD 400 grows with BlurStrength; 8 (current) is the safe value,
12 is the proposed ceiling to test on real hardware.

## Proof

- Screenshots (1280x800 Xvfb, real running app):
  `screenshots/welcome-before-flat.png` (before),
  `screenshots/welcome-after-glass.png` (glass on),
  `screenshots/welcome-after-flat-default.png` (after, default off
  = flat unchanged).
- `--selftest` for all 9 apps and idle RAM/CPU glass-vs-flat:
  see the delivery report / `screenshots/measurements.txt`.
- Package: `dist/chess-welcome_1.2.0_amd64.deb` prepared only;
  other apps' .debs still need a rebuild in the ISO wave to pick
  up chess-ui 1.5.0. ISO not rebuilt here.
