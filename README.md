<div align="center">

![Elogos logo](docs/elogos-logo.png)

# Elogos OS

### A liquid-glass Linux desktop for low-end PCs

Built on **Debian 13 (trixie)** with **KDE Plasma Wayland**, designed and
tuned for machines like the **Intel Celeron N3060 / 4 GB RAM / Intel HD 400**.

**No ads. No telemetry. Free and open source.**

[![Release](https://img.shields.io/github/v/release/SteelRaid/elogos-os)](https://github.com/SteelRaid/elogos-os/releases)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)
[![Base: Debian 13](https://img.shields.io/badge/base-Debian%2013-red.svg)](https://www.debian.org)

[**⬇ Download the ISO (Releases)**](https://github.com/SteelRaid/elogos-os/releases) ·
[Screenshots](#screenshots) · [Install](#install) · [Features](#features) ·
[Honest status](#honest-status--known-gaps) · [Credits](#credits--licences)

![Opening animation](docs/opening-animation.gif)

*Opening animation: chess pieces fly in, a board appears in the centre,
the pieces settle into place — then Elogos OS opens.*

</div>

---

## What is Elogos OS?

Elogos OS is a custom Linux distribution that tries to give an old,
low-powered laptop a modern, beautiful, macOS-inspired desktop without
making it slower. It is not a theme pack: it ships its own Rust apps,
its own liquid-glass dock / notch / control centre, its own Settings and
Welcome apps, a curated icon set, live wallpaper, and a full graphical
installer — on top of a debloated Debian 13 base.

The design target from day one: **best appearance + best performance on
weak hardware**. Every default was chosen against a Celeron N3060 with
4 GB of RAM. If it runs well there, it runs well anywhere.

> Elogos OS was developed under the working name "Chess OS", which is why
> some internal identifiers in the source still say `chess-*`. Everything
> a user sees — desktop, apps, installer, boot — says **Elogos**.

## Screenshots

![Desktop — liquid-glass dock, notch, Welcome](docs/screenshots/desktop.png)

| Settings (22 pages) | Terminal + live RAM |
|---|---|
| ![Settings](docs/screenshots/settings.png) | ![Terminal](docs/screenshots/terminal-ram.png) |

| Browser homepage | Install complete |
|---|---|
| ![Browser](docs/screenshots/browser-home.png) | ![Install](docs/screenshots/install-done.png) |

| Secure Boot desktop (installed) | Opening animation frames |
|---|---|
| ![Secure Boot](docs/screenshots/secure-boot-desktop.png) | ![Opening animation](docs/screenshots/opening-animation.jpg) |

## Features

### Desktop shell
- **Liquid-glass dock** — translucent blurred pill, magnification,
  bounce, running indicators, intellihide. No taskbar, no top bar:
  just the dock and the notch.
- **Notch** — a FluidWin-style black notch attached to the top edge of
  the screen showing clock/date; hover or click to expand it.
- **Control centre** — quick toggles in the same liquid-glass style.
- **Mac-style window buttons** — red / yellow / green, left side only.
- **Dark theme by default, light theme toggle** — every app follows.
- **Live wallpaper** on Wayland (Nebula loop via a Plasma plugin);
  M7Wall is also shipped for X11 sessions.
- **Opening animation** — chess pieces settle on a board, then the
  system opens (GIF above; also the boot splash).
- **150 custom icons**, correctly mapped across dock, apps and Settings.
- Hyprland-style window animations, kept light enough for an HD 400.

### Apps (Rust, one app per job)
Welcome · Settings (22 pages: Wi-Fi, Bluetooth, Display, Sound, Power,
Privacy, Users, Update and more) · Files · Terminal · Text Editor ·
Task Manager · Archive Manager · PDF Viewer · Media Player ·
Disk/USB Manager · Software Updater · Calculator · Notes · Clock ·
Calendar · Paint · Image Viewer · Screenshot.

Each app is a separate program with its own icon and `.desktop` entry,
packaged as `.deb` files with zero conflicts. Only changed apps are
rebuilt between releases.

### System
- **Debian 13 (trixie)** base, debloated: LibreOffice, mail clients,
  GNOME leftovers, CUPS, Avahi, ModemManager, trackers and snap removed.
  NetworkManager, PipeWire and the display manager stay.
- **KDE Plasma Wayland** — kept deliberately, even on 4 GB, because the
  liquid-glass shell needs it.
- **ClamAV antivirus** included.
- **Wine + Bottles** for Windows apps, **Waydroid** for Android apps.
  (Compatibility layers, not magic: not every `.exe` or heavy Android
  app will run well on a Celeron.)
- **Firefox ESR** with an Elogos glass homepage.
- **Calamares installer** with Elogos branding; full erase-disk install
  and installed boot with **Secure Boot enabled** are test-proven.
- **No ads, no telemetry**, and a pre-pack security gate in the ISO
  build that fails closed if secrets or wrong file modes sneak in
  (shadow `0640`, sudoers `0440`, no proxy credentials in the image).

### Performance (measured, QEMU TCG 4 GB, v31)
| State | RAM used |
|---|---|
| Live desktop, Welcome + Terminal open | **1214 MB / 3915 MB** |
| Installed system, desktop | **1068 MB / 3884 MB** |

Targets are <100 MB RAM per app and <1 s app startup; those are design
targets, **not yet proven on real N3060 hardware** (see gaps below).

## Install

1. Download `elogos-os-1.0-v31-amd64.iso` from
   [Releases](https://github.com/SteelRaid/elogos-os/releases)
   (1.3 GB). Verify it:
   ```
   SHA-256: 56083222a37e3a56d4b9ba4904513596f4fefb9d82a9fb323fec02ca14e69132
   ```
2. Write it to a USB stick (8 GB or larger) with
   [balenaEtcher](https://etcher.balena.io), Rufus, or `dd`.
3. Boot the USB (UEFI; Secure Boot can stay on for the installed
   system — for the live session, turn it off if your firmware refuses
   the unsigned live image).
4. Try the live desktop first. When ready, click **Install Elogos OS**
   on the dock and follow the Calamares installer.
5. Reboot, remove the USB, and log in. The Welcome app walks you
   through first setup.

⚠️ **Back up anything you need first.** Erase-disk install wipes the
whole disk. Elogos OS v1.0/v31 is a young release — if this is your only
machine, keep the USB handy as a rescue/boot fallback.

### Minimum / target hardware
- x86-64 CPU (developed against Intel Celeron N3060)
- 4 GB RAM (more is happier)
- ~16 GB disk (32 GB+ recommended)
- Intel HD 400-class graphics or better

## Honest status & known gaps

Elogos OS is developed in the open with a "real over claimed" rule, so
here is exactly what is and is not proven for v31:

**Proven in QEMU (4 GB, TCG):** live boot to desktop, dock/notch/
Welcome/Settings/Terminal/Browser rendering, full erase-disk install
("All done"), installed boot with Secure Boot enabled, RAM figures
above, Elogos branding on every user-visible surface.

**Not proven yet:**
- Real Celeron N3060 / HD 400 hardware test — the big one, pending.
- Per-app <100 MB RAM and <1 s startup on real hardware.
- Public-internet browsing inside the test VM (host network limits);
  Firefox starts on a blank New Tab, homepage is on the Home button.
- The chess-board phase of the boot splash has not been captured on
  camera yet (the animation itself is the GIF above and ships in the ISO).
- Windows sometimes open behind other windows.
- Wine / Waydroid / ClamAV smoke tests and LUKS install were proven on
  earlier builds, not re-run on v31.
- OSTree hosting is live for the Elogos system layer (below), but it is
  not yet a full atomic OS deployment with boot-time rollback, and
  commits are not GPG-signed yet.
- Internal `chess-*` identifiers remain in source paths and IDs.

This is a **v1.0 first public release**, not a claim of perfection.
Issues and test reports from real hardware are very welcome.

## What's in this repo

| Path | What |
|---|---|
| `apps/` + `crates/` | Elogos' own Rust apps (Welcome, Settings, Files, Task Manager, Archive, PDF, Media, Disk, Updater) + shared UI crate |
| `iso/overlay/` | Filesystem overlay shipped in the ISO: dock/notch/control-centre plasmoids, themes, installer branding, Firefox homepage, splash, icons, wallpapers, system scripts |
| `iso/scripts-v31/` | ISO remaster scripts incl. the secret/mode security gate |
| `iso/V31-NOTES.md`, `iso/PRODUCTION-CHECKLIST.md` | Release notes and the honest production checklist |
| `scripts/`, `config/`, `branding/`, `packaging/` | Setup scripts (Wine/Bottles + Waydroid, ClamAV, updates), KDE/SDDM config, wallpaper, `.deb` packaging |
| `crabby-integration/` | Integration + notices for the suite apps built from MIT Crabby code |
| `fluidwin/` | Linux port work + notices for MIT FluidWin liquid-glass code |
| `docs/` | Logo, screenshots, opening-animation GIF + render script |
| `UPSTREAM-AUDIT.md` | Full audit of every upstream project considered, used or rejected, with licences |

The ISO image itself, build chroots and upstream source clones are not
in this repo — the ISO is on the
[Releases page](https://github.com/SteelRaid/elogos-os/releases).

## Building from source

Apps (Rust):

```sh
cargo build --release
./packaging/package-all.sh
```

ISO remaster expects a prepared Debian live chroot and ISO tree; see
`iso/build-iso.sh` and `iso/scripts-v31/remaster-v31.sh`. The remaster
fails closed if the secret/mode gates trip — that is intentional.

## Updates (OSTree hosting)

Base-system packages update through apt, with security updates automatic
via unattended-upgrades. The **Elogos system layer** (dock, notch,
themes, icons, scripts, config — the `iso/overlay/` tree) updates
through a real **OSTree archive repository hosted on GitHub Pages**:

- Remote: `https://steelraid.github.io/elogos-os/ostree/`
- Branch: `elogos/x86_64/stable` (first commit: v31 layer, `version=1.0-v31`)

```sh
./scripts/elogos-ostree-update.sh setup    # add remote + pull
sudo ./scripts/elogos-ostree-update.sh apply     # apply layer
sudo ./scripts/elogos-ostree-update.sh rollback  # back to previous layer
```

Honest limits: this is layer updates with rollback, **not** yet
rpm-ostree-style atomic deployment of the whole OS (the installer still
installs a normal Debian system), and commits are unsigned for now
(HTTPS transport + OSTree checksum verification on pull). Full detail:
[`ostree/README.md`](ostree/README.md).

## Roadmap

- Real-hardware (N3060) test pass and fixes from it
- Per-app RAM/startup measurements on hardware
- GPG-signed OSTree commits; full atomic image deployment
- Splash capture + polish, window-focus fixes
- More Settings depth, more liquid glass, more animation

## Credits & licences

Elogos OS's own code is **MIT** — see [`LICENSE`](LICENSE).
Third-party components keep their own licences; full credits, what was
reused directly vs. ported vs. reference-only, are in
[`NOTICE.md`](NOTICE.md). In short:

- **Debian, KDE Plasma/KWin, Calamares, Firefox ESR, ClamAV, Wine/
  Bottles, Waydroid** — distribution packages in the ISO.
- **Crabby** (MIT) — suite apps built directly from this code, rebranded.
- **FluidWin** (MIT) — liquid-glass optics reused; dock/notch are a
  KDE/QML port of its logic (FluidWin itself is Windows-only).
- **Smart Video Wallpaper Reborn** (GPLv2+) — Wayland live wallpaper.
- **M7Wall** (MIT) — live wallpaper for X11 sessions.
- WinRust, AetherRS, RENotepad, liquid-rust — design reference only,
  no code copied.

Elogos OS is not affiliated with Debian, KDE, Mozilla, or any upstream
project credited here.

## Contributing

Bug reports with a photo/screenshot of what you see, and real-hardware
test results, help the most. Keep the rule: real over claimed — if you
say it works, show it working.

<div align="center">

**Elogos OS** — liquid glass for the machines everyone else gave up on. ♞

</div>
