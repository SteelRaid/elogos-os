#!/usr/bin/env bash
# Windows apps (Wine+Bottles) + Android apps (Waydroid) on Debian 13 trixie.
# Dry-run by default; --apply to install. Run as normal user (uses sudo inside).
set -u
APPLY=0; [ "${1:-}" = "--apply" ] && APPLY=1
run(){ if [ "$APPLY" = 0 ]; then echo "[dry] $*"; return 0; fi; echo "+ $*"; eval "$*"; }
[ "$APPLY" = 0 ] && echo "DRY-RUN. Use: ./windows-android-setup.sh --apply"

# --- Windows: Wine engine + winetricks ---
run sudo dpkg --add-architecture i386
run sudo apt-get update
run sudo apt-get install -y --no-install-recommends wine wine64 wine32:i386
# winetricks is in trixie *contrib*, not main: installing it in the same
# transaction as wine would fail the WHOLE install on a main-only system.
# Best-effort separate install; enable contrib to get it.
run sudo apt-get install -y --no-install-recommends winetricks || echo "winetricks skipped (needs contrib component enabled) — wine itself is installed" 
# Bottles GUI via Flatpak (only Flatpak app in the OS)
run sudo apt-get install -y --no-install-recommends flatpak
run flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
run flatpak install -y flathub com.usebottles.bottles
# .exe double-click -> Bottles
run xdg-mime default com.usebottles.bottles.desktop application/x-ms-dos-executable
run xdg-mime default com.usebottles.bottles.desktop application/vnd.microsoft.portable-executable

# --- Android: Waydroid from trixie-backports (needs Wayland session) ---
# Waydroid is NOT in trixie main — only trixie-backports. Stock Debian does
# not enable backports, so add the source first or the install below fails
# with "Package 'waydroid' has no installation candidate".
if [ "$APPLY" = 1 ] && ! grep -rqs "trixie-backports" /etc/apt/sources.list /etc/apt/sources.list.d/ 2>/dev/null; then
  echo "+ enabling trixie-backports (for waydroid)"
  sudo tee /etc/apt/sources.list.d/debian-backports.sources >/dev/null <<'SRC'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie-backports
Components: main
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
SRC
  sudo apt-get update
elif [ "$APPLY" = 0 ]; then
  echo "[dry] enable trixie-backports source if missing, then apt-get update"
fi
run sudo apt-get install -y -t trixie-backports waydroid
run sudo waydroid init -s GAPPS   # Play Store image; use plain init for no-Google
run sudo systemctl enable --now waydroid-container
echo "Start Android: waydroid session start && waydroid show-full-ui"
echo "Install APK:   waydroid app install file.apk"
# .apk double-click -> Waydroid installer
DESK="$HOME/.local/share/applications/heitik-apk.desktop"
echo "write $DESK (MimeType=application/vnd.android.package-archive, Exec=waydroid app install %f)"
if [ "$APPLY" = 1 ]; then
  mkdir -p "$(dirname "$DESK")"
  cat > "$DESK" <<'EOF'
[Desktop Entry]
Type=Application
Name=Install Android App
Exec=waydroid app install %f
MimeType=application/vnd.android.package-archive;
Icon=waydroid
Categories=System;
EOF
  xdg-mime default heitik-apk.desktop application/vnd.android.package-archive
fi
echo "Note: ARM-only Android apps need libhoudini translation (community waydroid_script) - optional."
echo "Note: Play Store sign-in needs one-time device certification in Waydroid."
