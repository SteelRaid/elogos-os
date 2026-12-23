# Elogos OS

![Elogos logo](docs/elogos-logo.png)

A lightweight, liquid-glass Linux desktop built on **Debian 13 (trixie)** with
**KDE Plasma Wayland**, tuned for low-end hardware — developed and tested
against the Intel Celeron N3060 / 4 GB RAM / Intel HD 400 class of machine.

No ads. No telemetry.

![Desktop](docs/screenshots/desktop.png)

## Screenshots

| Settings | Terminal + RAM |
|---|---|
| ![Settings](docs/screenshots/settings.png) | ![Terminal](docs/screenshots/terminal-ram.png) |

| Browser homepage | Install complete |
|---|---|
| ![Browser](docs/screenshots/browser-home.png) | ![Install](docs/screenshots/install-done.png) |

Opening animation (chess pieces settle on a board, then the system opens):

![Opening animation](docs/screenshots/opening-animation.jpg)

## What is in this repo

- `apps/` + `crates/` — Elogos' own Rust apps (Welcome, Settings, Files,
  Task Manager, Archive, PDF viewer, Media player, Disk manager, Updater)
  and the shared `chess-ui` crate. Internal `chess-*` identifiers remain from
  the project's earlier name (Chess OS); user-visible branding is Elogos.
- `iso/overlay/` — the filesystem overlay shipped in the ISO: liquid-glass
  dock, notch and control centre plasmoids, themes, Calamares installer
  branding, Firefox homepage, splash, icons, wallpapers, system scripts.
- `iso/scripts-v31/` — ISO remaster scripts for v31, including the
  pre-pack secret/mode security gate.
- `scripts/`, `config/`, `branding/`, `packaging/` — setup scripts
  (Wine/Bottles + Waydroid, ClamAV antivirus, updates), KDE/SDDM config,
  wallpaper, and the `.deb` packaging script.
- `crabby-integration/` — integration scripts and notices for the suite
  apps built from the MIT-licensed Crabby code (see `NOTICE.md`).
- `fluidwin/` — Linux port work and notices for the MIT-licensed FluidWin
  liquid-glass code (see `NOTICE.md`).
- `docs/` — screenshots, logo, and the opening-animation render script.

The ISO image itself, build chroots and upstream source clones are **not**
in this repo.

## Status (v31, QEMU-verified)

- Live desktop: liquid-glass dock, notch with clock, Welcome app.
- RAM (QEMU TCG, 4 GB): 1214 MB used live with Welcome + Terminal open;
  1068 MB used after install.
- Full erase-disk install completes; installed system boots with
  Secure Boot enabled.
- ClamAV antivirus, Wine + Bottles for Windows apps, Waydroid for
  Android apps, live wallpaper on Wayland.

Honest gaps: real Celeron N3060 hardware test is still pending, and
per-app <100 MB RAM / <1 s startup targets are not yet proven on hardware.
See `iso/V31-NOTES.md` and `iso/PRODUCTION-CHECKLIST.md`.

## Building

Apps (Rust):

```sh
cargo build --release
./packaging/package-all.sh
```

ISO remaster expects a prepared Debian live chroot and ISO tree; see
`iso/build-iso.sh` and `iso/scripts-v31/remaster-v31.sh`. The remaster
fails closed if secret/mode gates trip.

## Licence

Elogos OS's own code is MIT — see `LICENSE`. Third-party components keep
their own licences; see `NOTICE.md` for full credits. Elogos OS is not
affiliated with Debian, KDE, Mozilla, or any upstream project credited.
