#!/bin/bash
# Chess OS v31 production fixes over v28:
# 1. shadow/gshadow 0640 + sudoers 0440. ROOT CAUSE: mksquashfs
#    subpathname() is a prefix match, so chmod(0755) @ subpathname(etc)
#    and ...(usr) made every file under etc/+usr/ mode 755 in squashfs
#    (63,428 files, incl. world-readable /etc/shadow). Action file v31
#    uses pathname() (exact) for every chmod; on-disk modes were correct.
#    Build FAILS if squashfs shadow/gshadow/sudoers/passwd/start.html
#    modes are wrong, or 755-file count is back in the tens of thousands.
# 2. Paint default filename crabby-paint.png -> chess-paint.png (rebuilt).
# 3. Archive/glass opacity: chess-ui alpha 208-222 -> 242-248 (9 apps rebuilt).
# 4. Installer: GeoIP off (welcome+locale) = English default, not català;
#    Calamares branding fullscreen so Summary buttons are never below dock
#    (KWin force-maximise tried first: made summary worse, removed).
# 5. Firefox: browser.tabs.drawInTitlebar=false -> KWin Aurorae Mac buttons.
# 6. Elogos rename leftovers: secboot fallback must look in
#    EFI/Elogos_OS first (bootloaderEntryName "Elogos OS" sanitises to
#    that dir; overlay still only had Chess_OS), installer welcome
#    banner/branding must say Elogos OS in overlay AND chroot (overlay
#    is cp -a'd into the chroot on a full build, so a chroot-only fix
#    regresses), and efiBootloaderId is pinned to Elogos_OS.
# 7. security-gate.sh is wired in below (was standalone, never called):
#    build fails before mksquashfs if a proxy credential can ship.
set -eu
HT="$HOME/workspace/tools/host-tools"
export PATH="$HT/usr/bin:$PATH"
export LD_LIBRARY_PATH="$HT/usr/lib/x86_64-linux-gnu:$HT/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
ISO_DIR="$HOME/workspace/chess-os-iso"
CHROOT="$ISO_DIR/chroot-v31"
TREE="$ISO_DIR/iso-tree-v31"
OUT="$ISO_DIR/output/elogos-os-1.0-v31-amd64.iso"
cd "$ISO_DIR"
[ -d "$CHROOT/usr" ] || { echo "chroot-v31 missing"; exit 1; }
# Secret gate first, before any packing: fails the build (set -e) if
# freshclam/apt proxy credentials or wrong freshclam mode can ship.
"$ISO_DIR/scripts-v31/security-gate.sh" "$ISO_DIR"
# Secboot fallback + installer branding gates (overlay and chroot must
# agree; Elogos_OS first, welcome banner is the Elogos welcome.png).
for root in "$ISO_DIR/overlay" "$CHROOT"; do
  grep -q '^for d in /boot/efi/EFI/Elogos_OS ' "$root/usr/local/bin/chess-secboot-fallback"
  grep -q '^efiBootloaderId: "Elogos_OS"$' "$root/etc/calamares/modules/bootloader.conf"
  grep -q 'productName: *Elogos OS$' "$root/etc/calamares/branding/chessos/branding.desc"
  grep -q 'bootloaderEntryName: Elogos OS$' "$root/etc/calamares/branding/chessos/branding.desc"
  grep -q 'productWelcome: *"welcome.png"' "$root/etc/calamares/branding/chessos/branding.desc"
  grep -q '^windowExpanding: fullscreen' "$root/etc/calamares/branding/chessos/branding.desc"
  ! grep -q 'Chess OS' "$root/etc/calamares/branding/chessos/branding.desc" "$root/etc/calamares/branding/chessos/show.qml"
  [ -s "$root/etc/calamares/branding/chessos/welcome.png" ]
done
cmp "$ISO_DIR/overlay/etc/calamares/branding/chessos/welcome.png" "$CHROOT/etc/calamares/branding/chessos/welcome.png"
cmp "$ISO_DIR/overlay/usr/local/bin/chess-secboot-fallback" "$CHROOT/usr/local/bin/chess-secboot-fallback"
echo "SECBOOT_BRANDING_GATES_OK"
chmod 755 "$CHROOT"
grep -q '^X-KDE-Shortcuts=Ctrl+Alt+T$' "$CHROOT/usr/share/kglobalaccel/chess-terminal-shortcut.desktop"
grep -q 'pref("browser.startup.homepage", "file:///usr/share/chess-os/browser/start.html")' "$CHROOT/etc/firefox-esr/firefox-esr.js"
! grep -q 'browser.startup.homepage.*locked' "$CHROOT/etc/firefox-esr/firefox-esr.js"
# security gates: no proxy credential, freshclam 0640, icons readable
! grep -qi proxy "$CHROOT/etc/clamav/freshclam.conf"
[ "$(stat -c %a "$CHROOT/etc/clamav/freshclam.conf")" = 640 ]
[ -r "$CHROOT/usr/share/icons/hicolor/256x256/apps/elogos-os.png" ]
python3 -c "import os,sys; sys.exit(0 if os.stat('$CHROOT/usr/share/icons/hicolor/256x256/apps/elogos-os.png').st_mode & 0o004 else 1)"
grep -q 'browser.tabs.inTitlebar", 0' "$CHROOT/etc/firefox-esr/firefox-esr.js"
grep -q 'style: none' "$CHROOT/etc/calamares/modules/welcome.conf"
grep -q 'style: none' "$CHROOT/etc/calamares/modules/locale.conf"
grep -q '^windowExpanding: fullscreen' "$CHROOT/etc/calamares/branding/chessos/branding.desc"
# paint default filename: 'chess-paint.png' is embedded as code immediates
# (not a rodata string), so gate on the old name being absent from bytes;
# QEMU screenshot of the Paint path field is the positive proof.
python3 -c "import pathlib,sys; b=pathlib.Path('$CHROOT/usr/bin/chess-suite-paint').read_bytes(); sys.exit(1 if b'crabby-paint.png' in b or b'chess-paint.png' in b else 0)"
# v31 branding gates: no Chess Terminal / Chess app names user-visible
grep -q '^Name=Elogos Terminal$' "$CHROOT/usr/share/applications/chess-suite-terminal.desktop"
grep -q '^Name=Elogos Welcome$' "$CHROOT/usr/share/applications/chess-welcome.desktop"
! grep -h '^Name=Chess ' "$CHROOT"/usr/share/applications/chess*.desktop
grep -q '"chess-welcome": "elogos-os"' "$CHROOT/usr/share/plasma/plasmoids/org.chessos.fluidwin.dock/contents/ui/main.qml"
grep -q '127.0.1.1 elogos' "$CHROOT/etc/hosts"
python3 -c "import pathlib,sys; b=pathlib.Path('$CHROOT/usr/bin/chess-suite-terminal').read_bytes(); sys.exit(0 if b'Elogos Terminal' in b and b'Chess Terminal' not in b else 1)"
python3 -c "import pathlib,sys; b=pathlib.Path('$CHROOT/usr/bin/chess-welcome').read_bytes(); sys.exit(0 if b'Liquid glass' in b else 1)"
[ ! -e "$CHROOT/etc/systemd/user/default.target.wants/drkonqi-sentry-postman.path" ]
[ ! -e "$CHROOT/etc/systemd/user/default.target.wants/filter-chain.service" ]
# canonical apps (agent 9 duplicates): suite Files/Task/Terminal visible+default,
# legacy chess-file-manager/chess-task-manager + goose/konsole hidden
grep -q '^inode/directory=chess-suite-files.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q '^image/png=chess-suite-image-viewer.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q '^TerminalApplication=chess-suite-terminal.desktop$' "$CHROOT/etc/skel/.config/kdeglobals"
[ "$(readlink "$CHROOT/etc/alternatives/x-terminal-emulator")" = /usr/bin/chess-suite-terminal ]
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/chess-file-manager.desktop"
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/chess-task-manager.desktop"
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/goose-terminal.desktop"
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/org.kde.konsole.desktop"
! grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/chess-suite-task-manager.desktop"
grep -q 'chess-suite-paint %F$' "$CHROOT/usr/share/applications/chess-suite-paint.desktop"
grep -q '^MimeType=image/png' "$CHROOT/usr/share/applications/chess-suite-paint.desktop"
# mime defaults: stock kde-mimeapps.list (Ark/Falkon/Dolphin/Elisa/
# Okular/Kate/Haruna/Discover, none installed) must not survive in any
# of the three mimeapps locations; all three are the Elogos list.
cmp "$CHROOT/etc/xdg/mimeapps.list" "$CHROOT/etc/xdg/kde-mimeapps.list"
cmp "$CHROOT/etc/xdg/mimeapps.list" "$CHROOT/usr/share/applications/kde-mimeapps.list"
! grep -E 'org\.kde\.(ark|falkon|dolphin|elisa|kate|kwrite|haruna|discover)|okularApplication' "$CHROOT/usr/share/applications/kde-mimeapps.list"
# archive bzip/xz: defaults + declared MimeType (.tar.bz2/.tar.xz)
grep -q '^application/x-bzip2=chess-archive-manager.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q '^application/x-bzip-compressed-tar=chess-archive-manager.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q '^application/x-xz=chess-archive-manager.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q '^application/x-xz-compressed-tar=chess-archive-manager.desktop$' "$CHROOT/etc/xdg/mimeapps.list"
grep -q 'application/x-bzip2;' "$CHROOT/usr/share/applications/chess-archive-manager.desktop"
grep -q 'application/x-bzip-compressed-tar;' "$CHROOT/usr/share/applications/chess-archive-manager.desktop"
grep -q 'application/x-xz;' "$CHROOT/usr/share/applications/chess-archive-manager.desktop"
grep -q 'application/x-xz-compressed-tar;' "$CHROOT/usr/share/applications/chess-archive-manager.desktop"
# vim + duplicate KDE System Settings hidden; Elogos Settings visible
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/vim.desktop"
grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/systemsettings.desktop"
! grep -q '^NoDisplay=true$' "$CHROOT/usr/share/applications/chess-settings.desktop"
echo "DELTA_OK"
echo "== mksquashfs =="
rm -rf "$TREE"; cp -r iso-tree-v29 "$TREE"; rm -f "$TREE/live/filesystem.squashfs"
sed -i -e 's/Chess OS 1.0 v29 Live/Elogos OS 1.0 v31 Live/' -e 's/Chess OS 1.0 Live (failsafe graphics)/Elogos OS 1.0 v31 Live (failsafe graphics)/' -e 's/hostname=chess-os/hostname=elogos/g' -e 's/username=chess/username=elogos/g' "$TREE/boot/grub/grub.cfg"
grep -q 'hostname=elogos' "$TREE/boot/grub/grub.cfg"
grep -q 'username=elogos' "$TREE/boot/grub/grub.cfg"
! grep -q 'username=chess' "$TREE/boot/grub/grub.cfg"
grep -q '^elogos:x:1000:1000:' "$CHROOT/etc/passwd"
! grep -q '^chess:' "$CHROOT/etc/passwd"
grep -q '^User=elogos$' "$CHROOT/etc/sddm.conf.d/elogos-live-autologin.conf"
grep -q '^username: elogos$' "$CHROOT/etc/calamares/modules/removeuser.conf"
! grep -q 'Chess OS' "$TREE/boot/grub/grub.cfg"
grep -i menuentry "$TREE/boot/grub/grub.cfg" | head -3
mksquashfs "$CHROOT" "$TREE/live/filesystem.squashfs" -comp zstd -Xcompression-level 15 -b 1M -processors 4 -noappend -root-mode 755 -root-uid 0 -root-gid 0 -action-file $ISO_DIR/scripts-v31/chess-actions.txt >"$ISO_DIR/logs/mksquash-v31.log" 2>&1
tail -3 "$ISO_DIR/logs/mksquash-v31.log"; ls -lh "$TREE/live/filesystem.squashfs"
echo "== squashfs mode gates (v27 root + v28 shadow) =="
unsquashfs -ll "$TREE/live/filesystem.squashfs" > /tmp/v31-list.txt 2>/dev/null
head -1 /tmp/v31-list.txt
grep -q '^drwxr-xr-x root/root' /tmp/v31-list.txt || { echo "FATAL: squashfs root not 755 root/root"; exit 1; }
check() { # mode-regex path
  line=$(grep -E " squashfs-root/$2\$" /tmp/v31-list.txt | head -1)
  echo "$line"
  echo "$line" | grep -q "^$1 " || { echo "FATAL: $2 mode wrong (want $1)"; exit 1; }
}
check '-rw-r----- root/shadow' 'etc/shadow'
check '-rw-r----- root/shadow' 'etc/gshadow'
check '-rw-r----- root/shadow' 'etc/shadow-'
check '-rw-r----- root/shadow' 'etc/gshadow-'
check '-r--r----- root/root' 'etc/sudoers'
check '-r--r----- root/root' 'etc/sudoers.d/elogos-live'
check '-rw-r--r-- root/root' 'etc/passwd'
check '-rw-r--r-- root/root' 'etc/hostname'
check '-rw-r--r-- root/root' 'usr/share/chess-os/browser/start.html'
check '-rw-r--r-- root/root' 'usr/share/icons/hicolor/256x256/apps/elogos-os.png'
check '-rw-r--r-- root/root' 'usr/share/plasma/plasmoids/org.chessos.fluidwin.notch/contents/ui/main.qml'
check 'drwxr-xr-x root/root' 'usr/share/plasma/plasmoids/org.chessos.fluidwin.notch'
grep -q 'EFI/Elogos_OS' "$CHROOT/usr/local/bin/chess-secboot-fallback"
grep -E '^-rw-r----- .* squashfs-root/etc/clamav/freshclam.conf$' /tmp/v31-list.txt || { echo "FATAL: freshclam.conf not 0640 in squashfs"; exit 1; }
check '-rw-r--r-- root/root' 'etc/firefox-esr/policies/policies.json'
check 'drwxr-xr-x root/root' 'etc'
check 'drwxr-xr-x root/root' 'usr'
check 'drwxr-xr-x 1000/1000' 'home/elogos'
N755=$(grep -c '^-rwxr-xr-x' /tmp/v31-list.txt || true)
echo "755 regular files in squashfs: $N755 (v28 was 63428)"
[ "$N755" -lt 10000 ] || { echo "FATAL: recursive-755 regression"; exit 1; }
NNOGROUP=$(grep -c nogroup /tmp/v31-list.txt || true)
echo "nogroup entries in squashfs: $NNOGROUP"
[ "$NNOGROUP" -eq 0 ] || { echo "FATAL: nogroup entries remain"; grep nogroup /tmp/v31-list.txt; exit 1; }
echo "MODE_GATES_OK"
echo "== grub-mkrescue =="
ln -sfn "$HT/usr/lib/grub" /usr/lib/grub 2>/dev/null || true
ln -sfn "$HT/usr/share/grub" /usr/share/grub 2>/dev/null || true
rm -f "$OUT"
grub-mkrescue -o "$OUT" "$TREE" -- -volid ELOGOS_OS_V31 >"$ISO_DIR/logs/grub-v31.log" 2>&1
tail -3 "$ISO_DIR/logs/grub-v31.log"
xorriso -indev "$OUT" -report_el_torito plain 2>/dev/null | grep -q "El Torito boot img :   2  UEFI" || { echo "FATAL: ISO has no UEFI El Torito image"; exit 1; }
echo "EL_TORITO_OK"
ls -lh "$OUT"; sha256sum "$OUT" | tee "$OUT.sha256"
