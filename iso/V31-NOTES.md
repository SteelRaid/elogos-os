# Elogos OS v31

ISO: `output/elogos-os-1.0-v31-amd64.iso`
Size: 1,312,491,520 bytes
SHA-256: `56083222a37e3a56d4b9ba4904513596f4fefb9d82a9fb323fec02ca14e69132`
Remaster: `scripts-v31/remaster-v31.sh` exit 0, MODE_GATES_OK, EL_TORITO_OK.

## Verified in QEMU (TCG, 4 GB, 2 vCPU)
- Live desktop: Welcome, Elogos logo hero/dock/Install icon, black notch pill with clock/date, liquid-glass dock. `screenshots-v31-final/g-desktop2.png`
- Terminal: "Elogos Terminal — elogos@elogos", prompt `elogos@elogos`, only `+ bash` (no dead PowerShell button). Live RAM Welcome+Terminal: 1214 MB used / 3915 total, 2700 available (v30: 1265 used). `g-ram.png`
- Settings General: Elogos profile/hero, opaque sidebar. `g-settings5.png`
- Browser homepage: Elogos logo, date/time, search, shortcut tiles. `g-browser-home.png`
- Splash test final phase captured: gradient + notch + dock. Title/board phase not captured in frame. `g-splash-final-phase.png`
- Installer: Elogos banner/logo, American English, erase-disk summary, full install completed "All done." `i-install-welcome4.png`, `i-summary.png`, `i-install-done.png`
- Installed boot with Secure Boot (OVMF secboot + SMM + fresh MS vars): desktop reached, no Install card, `mokutil --sb-state` = "SecureBoot enabled", ESP contains `boot` and `Elogos_OS`, installed RAM Welcome+Terminal 1068 MB used / 3884 total, 2815 available. `j-secboot-desktop.png`, `j-esp.png`

## Fixes integrated
- Chess Terminal -> Elogos Terminal everywhere user-visible; launchers/autostart/shortcuts renamed; live user/home/hostname now elogos; suite/updater titles Elogos.
- Old knight hero/dock/Welcome/installer icons replaced with Elogos logo; icon readability 0644 gates.
- Notch regression fixed: plasmoid files were 2770/0660 unreadable and Dialog `floating: false` (int expected) -> `floating: 0`; black pill/clock back.
- Security: freshclam proxy credential stripped, freshclam.conf 0640, proxy/mode grep gates in remaster. Earlier v31 hashes superseded, do not deliver.
- Secure Boot fallback script includes `EFI/Elogos_OS` first; installer banner Elogos.
- Splash title/tag opacity targets fixed (explicit ids); elogos-theme mirrors `~/.config/elogos/theme` and `~/.config/chess-os/theme`.
- RAM trims (drkonqi/filter-chain wants removed, blur 6, opaque egui panels), homepage unlocked pref, duplicate launchers hidden, Paint %F.

## Honest gaps
- Real Celeron N3060 hardware untested; QEMU TCG timing/RAM is not N3060 proof. <100 MB/app and <1 s startup NOT proven; pure-idle/PSS not measured.
- Public internet unproven: guest DHCP/gateway OK, QEMU slirp/host had no external route (example.com server-not-found, 1.1.1.1 unreachable). Firefox opens blank New Tab; homepage loads via Home button.
- Splash title/board animation phase not captured; only final gradient/notch/dock frame.
- Windows sometimes open behind existing windows; Welcome showed Not Responding briefly under TCG load.
- Internal chess-* ids/paths/config dirs remain for compatibility.
