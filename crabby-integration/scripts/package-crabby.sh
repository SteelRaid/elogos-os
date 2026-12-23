#!/bin/bash
# Package built Crabby binaries as Chess OS .debs.
# Source: chess-os/upstream/crabby (MIT, see ../NOTICE-crabby.md),
# built with: cargo build --release --locked -j2 -p <pkg>...
# No upstream install/packaging scripts are run; .desktop files and
# icons are copied from upstream packaging/linux + assets/icons.
# Rules mirror chess-os/packaging/package-all.sh: no Conflicts, no
# Replaces, perms normalised 755/644, MIT copyright in every package.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"          # crabby-integration/
UP="$HERE/../upstream/crabby"
BIN_DIR="$UP/target/release"
VERSION="0.2.0+chess1"
mkdir -p "$HERE/debs" "$HERE/packaging" "$HERE/.tmp"
# dpkg-deb compresses via TMPDIR; /tmp may be full on the build VM.
export TMPDIR="${TMPDIR:-$HERE/.tmp}"

# id | binary | package | desktop-file (rel. upstream) | icon-svg-name | description
# Only the security-reviewed local-only subset is listed here.
# Excluded on purpose: browser, mail, store, agent/agent-host,
# shell/launcher/login/lock, security, firewall, installer, compat,
# backup, clipboard, office (network / privileged / sensitive /
# immature surface — see ../CRABBY-REVIEW.md).
APPS=(
 "files|crabbyfiles|crabby-files|packaging/linux/crabbyfiles.desktop|crabby-files|Crabby Files file manager (upstream Crabby suite, MIT)"
 "calculator|crabby-calculator|crabby-calculator|packaging/linux/suite/crabby-calculator.desktop|crabby-calculator|Crabby Calculator (upstream Crabby suite, MIT)"
 "clock|crabby-clock|crabby-clock|packaging/linux/suite/crabby-clock.desktop|crabby-clock|Crabby Clock (upstream Crabby suite, MIT)"
 "notes|crabby-notes|crabby-notes|packaging/linux/suite/crabby-notes.desktop|crabby-notes|Crabby Notes (upstream Crabby suite, MIT)"
 "paint|crabby-paint|crabby-paint|packaging/linux/suite/crabby-paint.desktop|crabby-paint|Crabby Paint (upstream Crabby suite, MIT)"
 "image-viewer|crabby-image-viewer|crabby-image-viewer|packaging/linux/suite/crabby-image-viewer.desktop|crabby-image-viewer|Crabby Image Viewer (upstream Crabby suite, MIT)"
 "calendar|crabby-calendar|crabby-calendar|packaging/linux/suite/crabby-calendar.desktop|crabby-calendar|Crabby Calendar (upstream Crabby suite, MIT)"
 "text-editor|crabby-text-editor|crabby-text-editor|packaging/linux/suite/crabby-text-editor.desktop|crabby-text-editor|Crabby Text Editor (upstream Crabby suite, MIT)"
 "terminal|crabby-terminal|crabby-terminal|packaging/linux/suite/crabby-terminal.desktop|crabby-terminal|Crabby Terminal (upstream Crabby suite, MIT)"
 "task-manager|crabby-task-manager|crabby-task-manager|packaging/linux/suite/crabby-task-manager.desktop|crabby-task-manager|Crabby Task Manager (upstream Crabby suite, MIT)"
)
# Optional args: only package those ids.
WANT=("$@")

for row in "${APPS[@]}"; do
  IFS='|' read -r ID BIN PKG DESKTOP ICON DESC <<< "$row"
  if [ ${#WANT[@]} -gt 0 ]; then
    skip=1; for w in "${WANT[@]}"; do [ "$w" = "$ID" ] && skip=0; done
    [ $skip = 1 ] && continue
  fi
  [ -x "$BIN_DIR/$BIN" ] || { echo "SKIP $ID (no binary $BIN_DIR/$BIN)"; continue; }
  ROOT="$HERE/packaging/${PKG}_${VERSION}_amd64"
  rm -rf "$ROOT"
  mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/bin" "$ROOT/usr/share/applications" \
           "$ROOT/usr/share/doc/$PKG" "$ROOT/usr/share/icons/hicolor/scalable/apps"
  install -m755 "$BIN_DIR/$BIN" "$ROOT/usr/bin/$BIN"
  install -m644 "$UP/$DESKTOP" "$ROOT/usr/share/applications/$BIN.desktop"
  # Icon: upstream suite SVG; Crabby Files also ships PNG sizes.
  if [ -f "$UP/assets/icons/suite/$ICON.svg" ]; then
    install -m644 "$UP/assets/icons/suite/$ICON.svg" \
      "$ROOT/usr/share/icons/hicolor/scalable/apps/$BIN.svg"
  fi
  if [ "$ID" = files ]; then
    for s in 48 64 128 256; do
      mkdir -p "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps"
      install -m644 "$UP/assets/icons/crabbyfiles-$s.png" \
        "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps/$BIN.png"
    done
  fi
  # Depends from actual ldd of the built binary (libX11 + libc only
  # for this subset; verified per-binary, see CRABBY-REVIEW.md).
  DEPS="libc6, libx11-6"
  if ldd "$BIN_DIR/$BIN" | grep -q libasound; then DEPS="$DEPS, libasound2t64 | libasound2"; fi
  {
    echo "Package: $PKG"
    echo "Version: $VERSION"
    echo "Section: utils"
    echo "Priority: optional"
    echo "Architecture: amd64"
    echo "Depends: $DEPS"
    echo "Maintainer: Chess OS <chessos@localhost>"
    echo "Homepage: https://github.com/crabbyfiles/crabbyfiles"
    echo "Description: $DESC"
    echo " Built for Chess OS from the upstream Crabby suite"
    echo " (crabbyfiles/crabbyfiles, MIT, commit 55ec3a7) with"
    echo " cargo build --release --locked; no source changes."
    echo " Pure Rust, own UI engine, X11/XWayland on Linux"
    echo " (CRABBY_BACKEND=wayland opts into native Wayland)."
    echo " No telemetry. Installs alongside Chess OS and KDE"
    echo " apps; conflicts with and replaces nothing."
  } > "$ROOT/DEBIAN/control"
  # MIT credit: full upstream LICENSE + Chess OS notice.
  install -m644 "$UP/LICENSE" "$ROOT/usr/share/doc/$PKG/copyright"
  install -m644 "$HERE/NOTICE-crabby.md" "$ROOT/usr/share/doc/$PKG/NOTICE-crabby.md"
  find "$ROOT" -type d -exec chmod 755 {} +
  find "$ROOT" -type f -exec chmod 644 {} +
  chmod 755 "$ROOT/usr/bin/$BIN"
  dpkg-deb --build --root-owner-group "$ROOT" "$HERE/debs/${PKG}_${VERSION}_amd64.deb" >/dev/null
  echo "OK debs/${PKG}_${VERSION}_amd64.deb"
done
ls -lh "$HERE/debs/"
