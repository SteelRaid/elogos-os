#!/bin/bash
# Chess OS ISO build: Debian 13 trixie + KDE Plasma Wayland minimal, live ISO.
# Pipeline: debootstrap -> apt packages -> Chess .debs -> overlay/customize
#           -> squashfs -> grub-mkrescue hybrid BIOS+UEFI ISO.
# (live-build was evaluated first; see README.md for why this pipeline is used.)
# Resumable: completed stages are skipped via .stage-* markers. Delete a
# marker (or the chroot) to redo that stage. Run as root.
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$PWD"
# NOTE: chroot must NOT be in ~/workspace on this host: that btrfs mount
# rejects chown (dpkg postinst fails, e.g. base-files /var/mail). Root
# overlay /srv allows chown; apt .deb cache is bind-mounted from workspace
# to save overlay space. On a normal Debian/Ubuntu host either works.
CHROOT="${CHESS_CHROOT:-/srv/chess-os-chroot}"
ISOTREE="$ROOT/iso-tree"
OUT="${CHESS_ISO_OUT:-$ROOT/output/chess-os-1.0-v21-amd64.iso}"
MIRROR="http://deb.debian.org/debian"
export DEBIAN_FRONTEND=noninteractive

[ "$(id -u)" = 0 ] || { echo "Run as root"; exit 1; }
command -v debootstrap >/dev/null || { echo "Missing host tool: debootstrap"; exit 1; }
mkdir -p logs output

mount_chroot() {
  mkdir -p "$ROOT/apt-cache/partial" "$CHROOT/var/cache/apt/archives"
  mount --bind "$ROOT/apt-cache" "$CHROOT/var/cache/apt/archives" 2>/dev/null || true
  mount -t proc proc "$CHROOT/proc" 2>/dev/null || true
  mount -t sysfs sys "$CHROOT/sys" 2>/dev/null || true
  mount --bind /dev "$CHROOT/dev" 2>/dev/null || true
  mount -t devpts devpts "$CHROOT/dev/pts" 2>/dev/null || true
}
umount_chroot() {
  for m in dev/pts dev sys proc var/cache/apt/archives; do umount "$CHROOT/$m" 2>/dev/null || true; done
}
trap umount_chroot EXIT

# --- Stage 1: debootstrap -------------------------------------------------
if [ ! -f .stage-debootstrap ]; then
  echo "== debootstrap trixie =="
  debootstrap --arch=amd64 \
    --components=main,contrib,non-free,non-free-firmware \
    trixie "$CHROOT" "$MIRROR" 2>&1 | tee logs/debootstrap.log
  touch .stage-debootstrap
fi

# apt sources inside chroot (trixie + updates + security)
cat > "$CHROOT/etc/apt/sources.list.d/debian.sources" <<'EOF'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://deb.debian.org/debian-security
Suites: trixie-security
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
EOF
rm -f "$CHROOT/etc/apt/sources.list"
cp /etc/resolv.conf "$CHROOT/etc/resolv.conf"
# apt sandbox user (_apt) cannot chown on the bind-mounted cache; run as root
echo 'APT::Sandbox::User "root";' > "$CHROOT/etc/apt/apt.conf.d/99chess-sandbox"
# If your build host needs an egress proxy for chroot apt, configure it
# locally here and remove it in the cleanup stage - never ship it in the ISO.
# never start services during package install in chroot
printf '#!/bin/sh\nexit 101\n' > "$CHROOT/usr/sbin/policy-rc.d"
chmod +x "$CHROOT/usr/sbin/policy-rc.d"

# --- Stage 2: packages ------------------------------------------------------
if [ ! -f .stage-packages ]; then
  echo "== apt install KDE minimal + core/optional =="
  mount_chroot
  chroot "$CHROOT" apt-get update 2>&1 | tee logs/apt-update.log
  # verify every package name against real trixie lists before installing
  CORE=$(grep -vE '^\s*(#|$)' config/packages-core.txt)
  OPT=$(grep -vE '^\s*(#|$)' config/packages-optional.txt)
  MISSING_CORE=""; AVAIL_OPT=""; MISSING_OPT=""
  for p in $CORE; do
    cand=$(chroot "$CHROOT" apt-cache policy "$p" | awk '/Candidate:/{print $2}')
    [ -z "$cand" ] || [ "$cand" = "(none)" ] && MISSING_CORE="$MISSING_CORE $p"
  done
  for p in $OPT; do
    cand=$(chroot "$CHROOT" apt-cache policy "$p" | awk '/Candidate:/{print $2}')
    if [ -z "$cand" ] || [ "$cand" = "(none)" ]; then MISSING_OPT="$MISSING_OPT $p";
    else AVAIL_OPT="$AVAIL_OPT $p"; fi
  done
  echo "Missing CORE:$MISSING_CORE" | tee logs/packages-missing.txt
  echo "Missing optional (skipped):$MISSING_OPT" | tee -a logs/packages-missing.txt
  echo "Optional installing:$AVAIL_OPT" | tee -a logs/packages-missing.txt
  [ -z "$MISSING_CORE" ] || { echo "CORE packages missing in trixie, fix list first"; exit 1; }
  # shellcheck disable=SC2086
  chroot "$CHROOT" apt-get install -y --no-install-recommends $CORE $AVAIL_OPT \
    2>&1 | tee logs/apt-install.log
  umount_chroot
  touch .stage-packages
fi

# --- Stage 3: Chess .debs (swap debs/ contents for v4, delete this marker) --
if [ ! -f .stage-debs ]; then
  echo "== install Chess .debs =="
  ls debs/*.deb
  mount_chroot
  mkdir -p "$CHROOT/tmp/debs"
  cp debs/*.deb "$CHROOT/tmp/debs/"
  chroot "$CHROOT" /bin/bash -c 'apt-get install -y --no-install-recommends zstd /tmp/debs/*.deb' \
    2>&1 | tee logs/apt-debs.log
  chroot "$CHROOT" dpkg -l | grep -E 'chess-|goose-|chess-suite-' | tee logs/chess-debs-installed.txt
  rm -rf "$CHROOT/tmp/debs"
  umount_chroot
  touch .stage-debs
fi

# --- Stage 4: overlay + customize -------------------------------------------
if [ ! -f .stage-customize ]; then
  echo "== overlay + customize =="
  cp -a overlay/. "$CHROOT/"
  # PERMISSION NORMALISATION (critical): workspace umask 0007 makes overlay
  # dirs 2770 root:nogroup; cp -a would stamp that onto chroot /, /etc, /usr
  # and no non-root user (chess, messagebus/dbus, sddm) could traverse them.
  # Same bug class as the v2 .deb 770 binaries. Normalise overlay paths.
  chmod 755 "$CHROOT" "$CHROOT/etc" "$CHROOT/usr" "$CHROOT/usr/share" "$CHROOT/home"
  # v11: overlay/usr/lib/systemd/system (AV timer) cp -a stamped 770 onto
  # chroot /usr/lib, breaking non-root exec (bash libs). Dirs only, no -R.
  chmod 755 "$CHROOT/usr/lib" "$CHROOT/usr/lib/systemd" "$CHROOT/usr/lib/systemd/system" 2>/dev/null || true
  # v23: overlay/etc/systemd/{system,user} mask symlinks (-> /dev/null);
  # dirs only, never chmod -R through those symlinks.
  chmod 755 "$CHROOT/etc/systemd" "$CHROOT/etc/systemd/system" "$CHROOT/etc/systemd/user" 2>/dev/null || true
  for d in etc/skel etc/sddm.conf.d etc/xdg etc/calamares etc/cron.weekly etc/chess-os \
           usr/share/wallpapers usr/share/chess-os \
           usr/share/sddm usr/share/plasma usr/share/aurorae usr/share/icons usr/share/applications usr/local/bin; do
    [ -d "$CHROOT/$d" ] && chmod -R a+rX "$CHROOT/$d" && \
      find "$CHROOT/$d" -type d -exec chmod 755 {} +
  done
  # Chess OS icons into hicolor theme
  for s in 48 64 128 256; do
    d="$CHROOT/usr/share/icons/hicolor/${s}x${s}/apps"
    mkdir -p "$d"
    [ -f "../chess-os/icons/chess-os-$s.png" ] && [ ! -f "$d/chess-os.png" ] && cp "../chess-os/icons/chess-os-$s.png" "$d/chess-os.png" && chmod 644 "$d/chess-os.png"
  done
  cp scripts/customize-chroot.sh "$CHROOT/tmp/customize.sh"
  mount_chroot
  chroot "$CHROOT" /bin/bash /tmp/customize.sh 2>&1 | tee logs/customize.log
  umount_chroot
  # Verify a non-root user can actually use the system before squashing it
  chroot --userspec=65534:65534 "$CHROOT" /bin/bash -c \
    'test -x /usr/bin/dbus-daemon && test -r /etc/os-release && test -r /usr/share/wallpapers/ChessOS/wallpaper.png && test -r /etc/xdg/mimeapps.list && test -r /etc/calamares/settings.conf && test -r /etc/calamares/modules/users.conf && grep -q dictcheck=0 /etc/calamares/modules/users.conf && test -r /etc/calamares/branding/chessos/branding.desc && test -r /etc/calamares/branding/chessos/welcome.png && test -r /etc/sddm.conf.d/chess-live-autologin.conf && test -r /usr/share/sddm/themes/breeze/theme.conf.user && test -r /usr/share/plasma/look-and-feel/org.chessos.desktop/contents/splash/Splash.qml && test -r /etc/skel/.config/ksplashrc && test -r /etc/skel/.config/plasmashellrc && test -r /usr/lib/systemd/system/chess-av-scan.timer && grep -q chess-secboot-fallback /etc/calamares/modules/shellprocess-chesscleanup.conf && test -r /usr/share/aurorae/themes/ChessOS/decoration.svg && test -r /usr/share/aurorae/themes/ChessOS/close.svg && test -r /usr/share/aurorae/themes/ChessOS/ChessOSrc && grep -q __aurorae__svg__ChessOS /etc/skel/.config/kwinrc && grep -q ButtonsOnLeft=XIA /etc/skel/.config/kwinrc && grep -q __aurorae__svg__ChessOS /home/chess/.config/kwinrc && grep -q '^BorderlessMaximizedWindows=false' /home/chess/.config/kwinrc && test -r /home/chess/.config/plasmashellrc && grep -q org.chessos.fluidwin.notch /home/chess/.config/plasma-org.kde.plasma.desktop-appletsrc && grep -q org.chessos.fluidwin.dock /home/chess/.config/plasma-org.kde.plasma.desktop-appletsrc && ! grep -q org.kde.plasma.appmenu /home/chess/.config/plasma-org.kde.plasma.desktop-appletsrc && test -x /usr/bin/chess-suite-calculator && test -x /usr/bin/fluidwin-linux && test -r /etc/chess-os/update.conf && test -x /usr/local/bin/chess-windows-android && test -r /home/chess/.config/kglobalshortcutsrc && test -r /home/chess/.config/kcminputrc && test -r /usr/share/applications/chess-welcome.desktop && test -r /usr/share/applications/chess-windows-android.desktop' \
    && echo "NOBODY_ACCESS_OK" || { echo "NOBODY_ACCESS_FAILED - permission bug"; exit 1; }
  touch .stage-customize
fi

# --- Stage 5: cleanup + squashfs ---------------------------------------------
for t in mksquashfs grub-mkrescue xorriso; do
  command -v "$t" >/dev/null || { echo "Missing host tool: $t (see README host setup)"; exit 1; }
done
echo "== cleanup + squashfs =="
rm -f "$CHROOT/usr/sbin/policy-rc.d" \
      "$CHROOT/etc/apt/apt.conf.d/99build-proxy" \
      "$CHROOT/etc/apt/apt.conf.d/99chess-sandbox"
chroot "$CHROOT" apt-get clean || true
rm -rf "$CHROOT/var/lib/apt/lists/"* "$CHROOT/var/cache/apt/archives/"*.deb \
       "$CHROOT/tmp/"* "$CHROOT/var/log/"*.log "$CHROOT/root/.cache"
# v9 disk trim (measured in v8 chroot: /usr/share/doc 81MB + man 18MB
# uncompressed): drop man pages + changelogs/readmes, KEEP copyright
# files (licence compliance). No RAM effect; smaller squashfs/ISO and
# faster Calamares unpack. Locale data (343MB) deliberately kept -
# Calamares language choice would break without it.
rm -rf "$CHROOT/usr/share/man" "$CHROOT/usr/share/info"
find "$CHROOT/usr/share/doc" -mindepth 2 -type f ! -name copyright -delete 2>/dev/null || true
: > "$CHROOT/etc/machine-id"
rm -f "$CHROOT/var/lib/dbus/machine-id"
du -sh "$CHROOT" | tee logs/chroot-size.txt
chroot "$CHROOT" dpkg -l | grep -c '^ii' | tee logs/package-count.txt

rm -rf "$ISOTREE"
mkdir -p "$ISOTREE/live" "$ISOTREE/boot/grub"
VMLINUZ=$(ls "$CHROOT"/boot/vmlinuz-* | sort -V | tail -1)
INITRD=$(ls "$CHROOT"/boot/initrd.img-* | sort -V | tail -1)
echo "Kernel: $VMLINUZ  Initrd: $INITRD"
cp "$VMLINUZ" "$ISOTREE/live/vmlinuz"
cp "$INITRD" "$ISOTREE/live/initrd.img"
# Kernel stays inside squashfs too: Calamares unpacks it to the installed disk.
mksquashfs "$CHROOT" "$ISOTREE/live/filesystem.squashfs" \
  -comp zstd -Xcompression-level 15 -b 1M -processors 2 -noappend \
  2>&1 | tee logs/mksquashfs.log
ls -lh "$ISOTREE/live/"

# Mini apt repo on the medium: Calamares sources-media points target apt
# at file:/run/live/medium trixie main, and bootloader-config then runs
# apt-get install grub-pc (BIOS) / grub-efi (UEFI) in the target. Without
# a pool on the medium that fails offline (v7 QEMU install, exit 2);
# grub-pc Conflicts grub-efi-amd64 so both cannot be preinstalled.
# repo-debs/ holds the 3 .debs (all their deps are already in the image).
mkdir -p "$ISOTREE/pool/main" "$ISOTREE/dists/trixie/main/binary-amd64"
cp repo-debs/*.deb "$ISOTREE/pool/main/"
(cd "$ISOTREE" && dpkg-scanpackages pool/main /dev/null \
  > dists/trixie/main/binary-amd64/Packages)
gzip -9cn "$ISOTREE/dists/trixie/main/binary-amd64/Packages" \
  > "$ISOTREE/dists/trixie/main/binary-amd64/Packages.gz"
apt-ftparchive -o APT::FTPArchive::Release::Origin="Chess OS" \
  -o APT::FTPArchive::Release::Label="Chess OS" \
  -o APT::FTPArchive::Release::Suite=trixie \
  -o APT::FTPArchive::Release::Codename=trixie \
  -o APT::FTPArchive::Release::Architectures=amd64 \
  -o APT::FTPArchive::Release::Components=main \
  release "$ISOTREE/dists/trixie" > "$ISOTREE/dists/trixie/Release"
ls -R "$ISOTREE/pool" "$ISOTREE/dists"

# v10 branding: Chess wallpaper behind the live GRUB menu (+110KB on the
# ISO, zero RAM once the kernel starts). Guarded: if the font/gfxterm
# setup fails on old firmware the menu still appears as plain text.
cp overlay/usr/share/wallpapers/ChessOS/wallpaper.png "$ISOTREE/boot/grub/chess-bg.png"
cat > "$ISOTREE/boot/grub/grub.cfg" <<'EOF'
set timeout=3
set default=0
insmod part_gpt
insmod part_msdos
insmod fat
insmod iso9660
insmod png
insmod gfxterm
search --set=root --file /live/filesystem.squashfs
set gfxmode=auto
if loadfont /boot/grub/fonts/unicode.pf2; then
    terminal_output gfxterm
fi
background_image /boot/grub/chess-bg.png
set menu_color_normal=white/black
set menu_color_highlight=black/white

menuentry "Chess OS 1.0 v21 Live (KDE Plasma Wayland)" {
    linux /live/vmlinuz boot=live components hostname=chess-os locales=en_US.UTF-8 keyboard-layouts=us username=chess noautologin quiet loglevel=3 systemd.show_status=false
    initrd /live/initrd.img
}
menuentry "Chess OS 1.0 Live (failsafe graphics)" {
    linux /live/vmlinuz boot=live components hostname=chess-os locales=en_US.UTF-8 keyboard-layouts=us username=chess noautologin nomodeset
    initrd /live/initrd.img
}
EOF

# --- Stage 6: hybrid BIOS+UEFI ISO -------------------------------------------
echo "== grub-mkrescue =="
grub-mkrescue -o "$OUT" "$ISOTREE" -- -volid CHESS_OS_V21 2>&1 | tee logs/grub-mkrescue.log
cd output && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256"
ls -lh "$OUT"
echo "ISO_DONE $OUT"
