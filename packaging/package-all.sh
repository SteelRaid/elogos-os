#!/bin/bash
# Build .deb for every Chess OS Rust app from target/release binaries.
#
# Packaging rules (v3 audit fix; v4: file-manager/settings 1.2.0, others 1.1.1):
#   * No Conflicts, no Replaces, Provides = chessos-* virtual names only.
#     Chess apps install ALONGSIDE KDE apps, never remove them.
#   * PERMISSIONS: v2 .debs shipped 770 binaries / 660 desktop files
#     (root:root) because the build workspace umask leaked into the .deb —
#     a normal user could not execute the apps or even read the .desktop
#     files. Every file is now normalised: dirs 755, files 644, bin 755.
#   * Depends lists every dlopen'ed library (libEGL, libwayland-egl,
#     libXcursor, libXi, libXrender, libX11-xcb were missing in v2) plus
#     libc6 >= 2.39 (binaries need GLIBC_2.39; trixie ships 2.41) and the
#     external tools each app shells out to.
set -eu
cd "$(dirname "$0")/.."
# v21: macOS-style grouped Settings 1.6.0, Heitik icons in every header
# (chess-ui 1.6.0) and in every .deb (icons-theme, his 150-icon set;
# the old drawn icons/ PNGs are no longer shipped).
declare -A VERSIONS=([welcome]="1.3.0" [file-manager]="1.4.4" [task-manager]="1.4.4" [settings]="1.6.0")
DEFAULT_VERSION="1.4.3"
# Optional args: only package those apps, e.g. ./package-all.sh file-manager settings
BASE="libc6 (>= 2.39), libegl1, libgl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrender1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-egl1"
# app | display name | virtual Provides | extra Depends | Recommends | Categories | MimeType | Exec args
declare -A META=(
 [file-manager]="Chess Files|chessos-file-manager|xdg-utils, libglib2.0-bin||Utility;FileManager;|inode/directory;|%F"
 [task-manager]="Chess Task Manager|chessos-task-manager|||System;Monitor;||"
 [settings]="Chess Settings|chessos-settings||network-manager, pipewire-pulse, pulseaudio-utils, brightnessctl, power-profiles-daemon|Settings;DesktopSettings;||"
 [updater]="Chess Software Updater|chessos-software-updater||pkexec|System;PackageManager;||"
 [archive-manager]="Chess Archive Manager|chessos-archive-manager|zip, unzip, tar||Utility;Archiving;|application/zip;application/x-tar;application/gzip;application/x-compressed-tar;|%F"
 [pdf-viewer]="Chess PDF Viewer|chessos-pdf-viewer|poppler-utils||Office;Viewer;|application/pdf;|%F"
 [media-player]="Chess Media Player|chessos-media-player|ffmpeg|mpv|AudioVideo;Player;|audio/mpeg;audio/ogg;audio/flac;audio/x-wav;video/mp4;video/x-matroska;video/webm;|%F"
 [disk-manager]="Chess Disk Manager|chessos-disk-manager|util-linux, udisks2, xdg-utils|smartmontools|System;Filesystem;||"
 [welcome]="Chess Welcome|chessos-welcome|xdg-utils|pkexec|System;||"
)
mkdir -p dist
APPS=("$@"); [ ${#APPS[@]} -eq 0 ] && APPS=("${!META[@]}")
for app in "${APPS[@]}"; do
  VERSION="${VERSIONS[$app]:-$DEFAULT_VERSION}"
  IFS='|' read -r NAME PROVIDES EXTRA RECOMMENDS CATS MIME EXECARGS <<< "${META[$app]}"
  BIN="target/release/chess-$app"
  [ -x "$BIN" ] || { echo "SKIP $app (no binary)"; continue; }
  ROOT="packaging/chess-${app}_${VERSION}_amd64"
  rm -rf "$ROOT"; mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/bin" "$ROOT/usr/share/applications" "$ROOT/usr/share/doc/chess-$app"
  install -m755 "$BIN" "$ROOT/usr/bin/chess-$app"
  for s in 48 64 128 256; do
    mkdir -p "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps"
    install -m644 "icons-theme/hicolor/${s}x${s}/apps/chess-$app.png" "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps/chess-$app.png"
  done
  {
    echo "[Desktop Entry]"
    echo "Type=Application"
    echo "Name=$NAME"
    echo "Comment=$NAME for Chess OS — light, fast, no ads, no telemetry"
    echo "Exec=chess-$app $EXECARGS"
    echo "Icon=chess-$app"
    echo "Categories=$CATS"
    [ -n "$MIME" ] && echo "MimeType=$MIME"
    echo "Terminal=false"
    echo "StartupNotify=true"
    echo "X-ChessOS=true"
  } > "$ROOT/usr/share/applications/chess-$app.desktop"
  DEPS="$BASE"; [ -n "$EXTRA" ] && DEPS="$BASE, $EXTRA"
  {
    echo "Package: chess-$app"
    echo "Version: $VERSION"
    echo "Section: utils"
    echo "Priority: optional"
    echo "Architecture: amd64"
    echo "Depends: $DEPS"
    [ -n "$RECOMMENDS" ] && echo "Recommends: $RECOMMENDS"
    echo "Provides: $PROVIDES"
    echo "Maintainer: Chess OS <chessos@localhost>"
    echo "Description: $NAME for Chess OS"
    echo " Lightweight native Rust app for Chess OS. No ads, no telemetry."
    echo " Installs alongside KDE Plasma apps; it does not conflict with or"
    echo " replace dolphin, systemsettings, plasma-discover, mpv or others."
  } > "$ROOT/DEBIAN/control"
  install -m644 README.md "$ROOT/usr/share/doc/chess-$app/README.md" 2>/dev/null || true
  install -m644 NOTICE.md "$ROOT/usr/share/doc/chess-$app/NOTICE.md" 2>/dev/null || true
  if [ "$app" = "welcome" ]; then
    # First-run: autostart entry (app exits silently once the user
    # unticks "Show on startup") + the setup scripts its buttons run.
    mkdir -p "$ROOT/etc/xdg/autostart" "$ROOT/usr/share/chess-os/scripts"
    {
      echo "[Desktop Entry]"
      echo "Type=Application"
      echo "Name=Chess Welcome"
      echo "Comment=First-run setup for Chess OS"
      echo "Exec=chess-welcome --autostart"
      echo "Icon=chess-welcome"
      echo "Terminal=false"
      echo "X-GNOME-Autostart-enabled=true"
      echo "X-ChessOS=true"
    } > "$ROOT/etc/xdg/autostart/chess-welcome.desktop"
    install -m755 scripts/windows-android-setup.sh "$ROOT/usr/share/chess-os/scripts/windows-android-setup.sh"
    install -m755 scripts/antivirus.sh "$ROOT/usr/share/chess-os/scripts/antivirus.sh"
  fi
  # Normalise permissions (the v2 breaker): dirs 755, files 644, bin 755.
  find "$ROOT" -type d -exec chmod 755 {} +
  find "$ROOT" -type f -exec chmod 644 {} +
  chmod 755 "$ROOT/usr/bin/chess-$app"
  [ "$app" = "welcome" ] && chmod 755 "$ROOT"/usr/share/chess-os/scripts/*.sh
  dpkg-deb --build --root-owner-group "$ROOT" "dist/chess-${app}_${VERSION}_amd64.deb" >/dev/null
  echo "OK dist/chess-${app}_${VERSION}_amd64.deb"
done
ls -lh dist/
