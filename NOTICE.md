# Notices — Elogos OS third-party credits

Elogos OS (formerly Chess OS during development; internal `chess-*`
identifiers remain) is built from original code plus the third-party
projects below. Each keeps its own licence; nothing here relicenses them.

## Base system (shipped in the ISO as distribution packages, not in this repo)

- **Debian 13 (trixie)** — the base distribution. Packages keep their
  individual licences (mostly GPL/LGPL/MIT/BSD); sources are available
  from Debian. https://www.debian.org
- **KDE Plasma / KWin** — desktop shell, Wayland compositor.
  GPL/LGPL. https://kde.org
- **Calamares** — installer framework. GPL-3.0.
  https://calamares.io
- **Firefox ESR** — browser. MPL-2.0. https://www.mozilla.org/firefox
- **ClamAV** — antivirus engine. GPL-2.0. https://www.clamav.net
- **Wine / Bottles** — Windows app compatibility. LGPL / GPL-3.0.
  https://www.winehq.org · https://usebottles.com
- **Waydroid** — Android app compatibility. GPL-3.0.
  https://waydro.id

## Code reused in this repo / ISO

- **Crabby (crabbyfiles)** — MIT, Copyright (c) 2026 Roshan Kumar Singh.
  The suite apps (Files, Calculator, Clock, Notes, Paint, Image Viewer,
  Calendar, Text Editor, Terminal, Task Manager) are built directly from
  this code, rebranded Elogos in user-visible text. Full MIT text and
  change list: `crabby-integration/NOTICE-crabby.md`.
  https://github.com/crabbyfiles/crabbyfiles
- **FluidWin** — MIT, Copyright (c) 2026 Clooudy. Liquid-glass shader/
  optics code reused verbatim in `fluidwin/linux/` (header credit on each
  file) and adapted to GLSL/CPU; the dock/notch/control-centre plasmoids
  are a KDE/QML port of FluidWin's logic and constants (FluidWin itself
  is a Windows desktop layer and does not run on Linux). Full text:
  `fluidwin/NOTICE-fluidwin-LICENSE.txt`, detail `fluidwin/NOTICE-fluidwin.md`.
  https://github.com/clooudfn/FluidWin
- **Smart Video Wallpaper Reborn** — GPLv2+, by Luis Bocanegra. The live
  wallpaper plugin in `iso/overlay/usr/share/plasma/wallpapers/` is this
  project, shipped as source under its GPL licence.
  https://github.com/luisbocanegra/plasma-smart-video-wallpaper-reborn
- **M7Wall** — MIT, Copyright (c) 2026 Minato Dev7. Live wallpaper app
  built from upstream source and shipped in the ISO for X11 sessions
  (it does not render on KDE Wayland, which has no wlr-layer-shell;
  Wayland live wallpaper uses the plugin above). Build report:
  `iso/M7WALL-BUILD-REPORT.md`. https://github.com/aamir-dev7/M7Wall

## Design / behaviour reference only (no code copied)

- **WinRust** (Lemxy) — MIT OR Apache-2.0, Windows-only; flat layout
  reference for the original apps.
- **AetherRS** (AndroLay) — Apache-2.0, Windows-only; audited, not used.
- **RENotepad** (nikkoxgonzales) — MIT, Windows-only; audited, not used.
- **liquid-rust** (al1h3n) — liquid-glass optics reference; its wgpu
  backdrop approach does not run directly on KDE/HD 400, so the optics
  were reimplemented in QML. https://github.com/al1h3n/liquid-rust

Full audit: `UPSTREAM-AUDIT.md`.

## Credit rules kept

- MIT projects: copyright + licence notice kept in copies/substantial
  portions. GPL components shipped as source under GPL. Apache-2.0
  projects: attribution kept, no trademark use.
- Upstream names/logos are not Elogos branding. Elogos OS is not
  affiliated with any project above.
