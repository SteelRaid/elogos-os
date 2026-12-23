#!/bin/bash
# Package the renamed suite apps as Chess OS .debs (v21).
# Upstream: chess-os/upstream/crabby (MIT, credit in NOTICE/copyright
# only), patched by scripts/rename-to-chess.py: every window title,
# desktop name and About/help text says Chess; dark default following
# ~/.config/chess-os/theme. Built with cargo build --release --locked;
# no upstream install/packaging scripts are run.
#
# Package/binary names are chess-suite-* so nothing collides with the
# existing Chess egui apps (chess-task-manager, chess-file-manager).
# Each package Conflicts+Replaces its old crabby-* package so an
# upgrade removes the Crabby-named one. Icons are Heitik's own
# (icons-theme, built by scripts/build-icon-theme.py).
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"          # crabby-integration/
ROOT="$(cd "$HERE/.." && pwd)"                    # chess-os/
UP="$ROOT/upstream/crabby"
BIN_DIR="$UP/target/release"
VERSION="0.2.0+chess2"
mkdir -p "$HERE/debs-v21" "$HERE/packaging-v21" "$HERE/.tmp"
export TMPDIR="${TMPDIR:-$HERE/.tmp}"

# id | upstream binary | display name | icon name | categories | mime | exec args | generic
APPS=(
 "files|crabbyfiles|Chess Files|chess-files|System;FileTools;FileManager;Utility;|inode/directory;|%F|File Manager"
 "calculator|crabby-calculator|Chess Calculator|chess-calculator|Utility;Calculator;|||Calculator"
 "clock|crabby-clock|Chess Clock|chess-clock|Utility;Clock;|||Clock"
 "notes|crabby-notes|Chess Notes|chess-notes|Utility;TextEditor;|||Notes"
 "paint|crabby-paint|Chess Paint|chess-paint|Graphics;Painting;|||Paint"
 "image-viewer|crabby-image-viewer|Chess Image Viewer|chess-image-viewer|Graphics;Viewer;Photography;|image/png;image/jpeg;image/gif;image/webp;image/bmp;image/svg+xml;|%F|Image Viewer"
 "calendar|crabby-calendar|Chess Calendar|chess-calendar|Office;Calendar;|text/calendar;|%F|Calendar"
 "text-editor|crabby-text-editor|Chess Text Editor|chess-text-editor|Utility;TextEditor;|text/plain;|%F|Text Editor"
 "terminal|crabby-terminal|Chess Terminal|chess-terminal|System;TerminalEmulator;|||Terminal"
 "task-manager|crabby-task-manager|Chess Task Manager|chess-task-manager|System;Monitor;|||Task Manager"
)
WANT=("$@")
for row in "${APPS[@]}"; do
  IFS='|' read -r ID BIN NAME ICON CATS MIME EXECARGS GENERIC <<< "$row"
  if [ ${#WANT[@]} -gt 0 ]; then
    skip=1; for w in "${WANT[@]}"; do [ "$w" = "$ID" ] && skip=0; done
    [ $skip = 1 ] && continue
  fi
  [ -x "$BIN_DIR/$BIN" ] || { echo "SKIP $ID (no binary $BIN_DIR/$BIN)"; continue; }
  PKG="chess-suite-$ID"
  NEWBIN="chess-suite-$ID"
  OLD="crabby-$ID"; [ "$ID" = files ] && OLD="crabby-files"
  ROOTDIR="$HERE/packaging-v21/${PKG}_${VERSION}_amd64"
  rm -rf "$ROOTDIR"
  mkdir -p "$ROOTDIR/DEBIAN" "$ROOTDIR/usr/bin" "$ROOTDIR/usr/share/applications" \
           "$ROOTDIR/usr/share/doc/$PKG"
  install -m755 "$BIN_DIR/$BIN" "$ROOTDIR/usr/bin/$NEWBIN"
  # Heitik's icon for this app, all sizes.
  for s in 48 64 128 256; do
    mkdir -p "$ROOTDIR/usr/share/icons/hicolor/${s}x${s}/apps"
    # Dest name = binary name: never collides with the egui Chess
    # apps' icon files (chess-task-manager.png) in dpkg.
    install -m644 "$ROOT/icons-theme/hicolor/${s}x${s}/apps/$ICON.png" \
      "$ROOTDIR/usr/share/icons/hicolor/${s}x${s}/apps/$NEWBIN.png"
  done
  {
    echo "[Desktop Entry]"
    echo "Type=Application"
    echo "Version=1.0"
    echo "Name=$NAME"
    echo "GenericName=$GENERIC"
    echo "Comment=$NAME for Chess OS"
    echo "Exec=$NEWBIN $EXECARGS"
    echo "Icon=$NEWBIN"
    echo "Terminal=false"
    echo "Categories=$CATS"
    [ -n "$MIME" ] && echo "MimeType=$MIME"
    echo "Keywords=chess;${ID//-/ };"
    echo "StartupNotify=true"
    echo "StartupWMClass=$BIN"
    echo "X-ChessOS=true"
  } > "$ROOTDIR/usr/share/applications/$NEWBIN.desktop"
  DEPS="libc6, libx11-6"
  if ldd "$BIN_DIR/$BIN" | grep -q libasound; then DEPS="$DEPS, libasound2t64 | libasound2"; fi
  {
    echo "Package: $PKG"
    echo "Version: $VERSION"
    echo "Section: utils"
    echo "Priority: optional"
    echo "Architecture: amd64"
    echo "Depends: $DEPS"
    echo "Conflicts: $OLD"
    echo "Replaces: $OLD"
    echo "Maintainer: Chess OS <chessos@localhost>"
    echo "Description: $NAME for Chess OS"
    echo " Lightweight native Rust app for Chess OS. Dark theme by"
    echo " default, light theme in the app. No ads, no telemetry."
    echo " Third-party credit: see /usr/share/doc/$PKG/NOTICE.md"
  } > "$ROOTDIR/DEBIAN/control"
  install -m644 "$UP/LICENSE" "$ROOTDIR/usr/share/doc/$PKG/copyright"
  install -m644 "$HERE/NOTICE-crabby.md" "$ROOTDIR/usr/share/doc/$PKG/NOTICE.md"
  find "$ROOTDIR" -type d -exec chmod 755 {} +
  find "$ROOTDIR" -type f -exec chmod 644 {} +
  chmod 755 "$ROOTDIR/usr/bin/$NEWBIN"
  dpkg-deb --build --root-owner-group "$ROOTDIR" "$HERE/debs-v21/${PKG}_${VERSION}_amd64.deb" >/dev/null
  echo "OK debs-v21/${PKG}_${VERSION}_amd64.deb"
done
ls -lh "$HERE/debs-v21/"
