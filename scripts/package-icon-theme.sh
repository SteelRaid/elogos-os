#!/bin/bash
# Package Heitik's 150-icon hicolor theme as chess-icons .deb.
# Build the theme first: python3 scripts/build-icon-theme.py
set -eu
cd "$(dirname "$0")/.."
VERSION="1.0.0"
ROOT="packaging/chess-icons_${VERSION}_all"
rm -rf "$ROOT"
mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/share/icons" "$ROOT/usr/share/doc/chess-icons"
cp -r icons-theme/hicolor "$ROOT/usr/share/icons/"
# App .debs own their own chess-<app>.png / chess-suite-<app>.png;
# shipping the same paths here would be a dpkg file conflict.
for s in 48 64 128 256; do
  for n in chess-settings chess-file-manager chess-task-manager chess-updater \
           chess-archive-manager chess-pdf-viewer chess-media-player \
           chess-disk-manager chess-welcome chess-files chess-calculator \
           chess-clock chess-notes chess-paint chess-image-viewer \
           chess-calendar chess-text-editor chess-terminal; do
    rm -f "$ROOT/usr/share/icons/hicolor/${s}x${s}/apps/$n.png"
  done
done
install -m644 icons/ICON-MAPPING.md "$ROOT/usr/share/doc/chess-icons/ICON-MAPPING.md"
{
  echo "Package: chess-icons"
  echo "Version: $VERSION"
  echo "Section: x11"
  echo "Priority: optional"
  echo "Architecture: all"
  echo "Maintainer: Chess OS <chessos@localhost>"
  echo "Description: Chess OS icon theme (Heitik's 150 liquid-glass icons)"
  echo " All 150 icons at 48/64/128/256 with aliases for Chess apps,"
  echo " KDE apps, folders, mimetypes, actions, status and devices."
} > "$ROOT/DEBIAN/control"
find "$ROOT" -type d -exec chmod 755 {} +
find "$ROOT" -type f -exec chmod 644 {} +
mkdir -p dist
dpkg-deb --build --root-owner-group "$ROOT" "dist/chess-icons_${VERSION}_all.deb" >/dev/null
echo "OK dist/chess-icons_${VERSION}_all.deb"
ls -lh "dist/chess-icons_${VERSION}_all.deb"
find icons-theme -name '*.png' | wc -l
