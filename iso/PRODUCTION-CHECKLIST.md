# Chess OS production checklist (after v29, 2026-12-23)

ISO v29: output/chess-os-1.0-v29-amd64.iso, 1,312,196,608 bytes,
sha256 f64fc8f8aa59cd5c17725f7b6e02c61fe1196aa5472ce00b9dc52db1e93e7a7e
Detail: V29-NOTES.md, screenshots-v29/ (109 PNGs)

## Proven in QEMU (TCG, 4GB, 1280x800) - v29 final ISO unless noted
- [x] Live ISO boots to desktop, notch+dock only, no taskbar
- [x] Install (Calamares fullscreen, erase disk, UEFI) "All done"
- [x] Installer defaults American English, America/New_York,
      English (US) keyboard (GeoIP guess disabled)
- [x] Summary Back/Install/Cancel visible above dock, no manual
      maximise (branding windowExpanding: fullscreen)
- [x] Installed system boots to desktop, no installer icon
- [x] Installed Secure Boot: mokutil "SecureBoot enabled"
- [x] /etc/shadow + /etc/gshadow 0640 root:shadow, /etc/sudoers
      0440, / 0755 - live AND after install (build gates enforce;
      755 regular files 63,428 in v28 -> 1,957 in v29, 0 nogroup)
- [x] Ctrl+Alt+T opens Chess Terminal (installed; live in v28)
- [x] Firefox Mac red/yellow/green buttons + local start page
      (browser.tabs.inTitlebar=0; screenshot pre-fullscreen build,
      pref unchanged in final ISO)
- [x] Paint default filename chess-paint.png (same note as above)
- [x] Archive Manager glass readable over Paint (chess-ui alphas
      242-248, 9 apps rebuilt; same note as above)
- [x] RAM installed: Welcome+Terminal 1144MB used/3915 avail 2770;
      idle+Terminal 1163-1190MB avail ~2725-2752 (higher/creeping
      vs v28 1092 - plasmashell RSS 587MB is top consumer)
- [x] All suite + egui apps screenshot-verified rendering (v28;
      9 chess-ui apps rebuilt in v29, archive re-verified)
- [x] Live wallpaper animates (v27, Wayland plugin; M7Wall itself
      cannot render on KDE Wayland - no layer-shell in KWin)
- [x] Settings 22 pages, readable glass (v27)
- [x] LUKS install (v10), SDDM greeter login (v11) - carried proof

## MUST fix before public release
- [ ] Real Celeron N3060/4GB/HD400 hardware test: boot time,
      RAM, dock/notch animation smoothness, Wi-Fi, suspend,
      brightness/volume keys, install on real disk.
- [ ] Public internet in guest/browser on real network.
- [ ] Non-autologin greeter login retest on current build.
- [ ] LUKS install retest on current build.

## Should fix / verify
- [ ] RAM creep after boot + plasmashell 587MB RSS trim (v30 lever);
      pure idle RAM (no terminal) + per-app RAM/startup vs
      <100MB/<1s target, on N3060 not TCG.
- [ ] Title ghosting; windows opening behind terminal.
- [ ] Boot splash/GRUB visible instead of long black (TCG time
      is not real-hardware time; measure on N3060).
- [ ] OSTree/image update hosting + rollback test end-to-end.
- [ ] Wine/Bottles + Waydroid smoke test on installed system.
- [ ] ClamAV scan smoke test; earlyoom behaviour under load.
- [ ] Installer desktop icon double-click reliability on real
      hardware (needed 2nd double-click under TCG lag).

## Release mechanics
- [x] Version bump + changelog: V29-NOTES.md
- [x] sha256 recorded with ISO (above + .sha256 file)
- [ ] USB write instructions (dd/Ventoy/Rufus DD mode)
- [x] Keep remaster gates: squashfs root 755, shadow/gshadow 0640,
      sudoers 0440, <10k mode-755 files, 0 nogroup - never ship
      recursive subpathname() chmod actions again
