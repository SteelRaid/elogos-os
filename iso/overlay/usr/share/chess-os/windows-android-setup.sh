#!/usr/bin/env bash
# Windows apps (Wine+Bottles) + Android apps (Waydroid) on Debian 13 trixie.
# Dry-run by default; --apply to install. Run as normal user (uses sudo inside).
# Package names verified against trixie indices 2026-12-20: wine/wine64/
# fonts-wine/flatpak in main, wine32 only as wine32:i386, winetricks in
# contrib, waydroid only in trixie-backports (1.6.3).
set -u
APPLY=0; VANILLA=0
WINE_ONLY=0; WAYDROID_ONLY=0
for a in "$@"; do case "$a" in --apply) APPLY=1;; --vanilla) VANILLA=1;; --wine-only) WINE_ONLY=1;; --waydroid-only) WAYDROID_ONLY=1;; esac; done
run(){ if [ "$APPLY" = 0 ]; then echo "[dry] $*"; return 0; fi; echo "+ $*"; eval "$*" || { echo "FAILED: $*"; exit 1; }; }
run_soft(){ if [ "$APPLY" = 0 ]; then echo "[dry] $*"; return 0; fi; echo "+ $*"; eval "$*"; }
[ "$APPLY" = 0 ] && echo "DRY-RUN. Use: ./windows-android-setup.sh --apply"

# --- Windows: Wine engine + winetricks ---
if [ "$WAYDROID_ONLY" = 0 ]; then
run sudo dpkg --add-architecture i386
run sudo apt-get update
run sudo apt-get install -y --no-install-recommends wine wine64 wine32:i386 fonts-wine
# winetricks is in trixie *contrib*, not main: installing it in the same
# transaction as wine would fail the WHOLE install on a main-only system.
# Best-effort separate install; enable contrib to get it.
run_soft sudo apt-get install -y --no-install-recommends winetricks || echo "winetricks skipped (needs contrib component enabled) — wine itself is installed"
# Bottles GUI via Flatpak (only Flatpak app in the OS). --user on purpose:
# a system install run as a normal user pops a polkit prompt / fails
# headless, and the .exe mime default below needs the per-user export
# (~/.local/share/flatpak/exports/share/applications).
run sudo apt-get install -y --no-install-recommends flatpak
run flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
run flatpak install --user -y flathub com.usebottles.bottles
# .exe double-click -> Bottles
run xdg-mime default com.usebottles.bottles.desktop application/x-ms-dos-executable
run xdg-mime default com.usebottles.bottles.desktop application/vnd.microsoft.portable-executable

fi
# --- Android: Waydroid from trixie-backports (needs Wayland session) ---
if [ "$WINE_ONLY" = 0 ]; then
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
# Waydroid needs the Android binder driver; without it "waydroid init"
# fails with a cryptic container error. Warn early, do not abort: some
# kernels load binder_linux on demand when the container starts.
# Debian trixie kernel ships binder_linux as a module but does not load
# it by default: load it now and persist across reboots, otherwise
# waydroid-container fails after the first reboot.
run sudo modprobe binder_linux
if [ "$APPLY" = 1 ]; then
  echo binder_linux | sudo tee /etc/modules-load.d/waydroid.conf >/dev/null
  if [ ! -e /dev/binder ]; then
    echo "WARN: still no /dev/binder after modprobe - this kernel cannot"
    echo "      run Waydroid; Wine/Bottles above still work."
  fi
  # Waydroid needs a Wayland session (Chess OS default: Plasma Wayland).
  [ "${XDG_SESSION_TYPE:-}" = "wayland" ] || echo "WARN: session is '${XDG_SESSION_TYPE:-unknown}', not Wayland - log into Plasma (Wayland) before starting Waydroid."
  echo "NOTE: Android+GAPPS idles around 1GB+ RAM; on 4GB (N3060) expect"
  echo "      heavy zram swapping with the desktop open. --vanilla is lighter."
fi
# GAPPS image is a ~1GB download and needs network; plain "waydroid init"
# (no Play Store) is the lighter option on slow connections.
if [ "$VANILLA" = 1 ]; then
  run sudo waydroid init -s VANILLA  # no Google apps: lighter, recommended on 4GB
else
  run sudo waydroid init -s GAPPS    # Play Store image (~1GB download)
fi
run sudo systemctl enable --now waydroid-container
echo "Start Android: waydroid session start && waydroid show-full-ui"
echo "Install APK:   waydroid app install file.apk"
# .apk double-click -> Waydroid installer
DESK="$HOME/.local/share/applications/chess-apk.desktop"
echo "write $DESK (MimeType=application/vnd.android.package-archive, Exec=waydroid app install %f)"
if [ "$APPLY" = 1 ]; then
  mkdir -p "$(dirname "$DESK")"
  cat > "$DESK" <<'DESKEOF'
[Desktop Entry]
Type=Application
Name=Install Android App
Exec=waydroid app install %f
MimeType=application/vnd.android.package-archive;
Icon=waydroid
Categories=System;
DESKEOF
  xdg-mime default chess-apk.desktop application/vnd.android.package-archive
fi
echo "Note: ARM-only Android apps need libhoudini translation (community waydroid_script) - optional."
echo "Note: Play Store sign-in needs one-time device certification in Waydroid."
fi
