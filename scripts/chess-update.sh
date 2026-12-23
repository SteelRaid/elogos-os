#!/bin/bash
# Chess OS update: apt (full-upgrade) + Flatpak apps. Dry-run default.
# Security updates already install themselves daily via
# unattended-upgrades (20auto-upgrades); this script / the Updater app is
# for everything else. The Elogos system layer additionally updates via
# OSTree hosted on GitHub Pages - see scripts/elogos-ostree-update.sh and
# ostree/README.md. Full atomic OS deployment is not live yet.
set -u
APPLY=0; [ "${1:-}" = "--apply" ] && APPLY=1
echo "== Chess OS Update =="
if [ "$APPLY" = 1 ]; then
  # full-upgrade, not upgrade: plain upgrade silently holds back packages
  # that need new dependencies (kernel, KDE point releases).
  sudo apt-get update && sudo apt-get full-upgrade -y || { echo "FAILED: apt update"; exit 1; }
  if command -v flatpak >/dev/null; then
    flatpak update --user -y || echo "WARN: flatpak update failed (offline?)"
  fi
  [ -f /var/run/reboot-required ] && echo "Reboot recommended to finish updating."
else
  echo "[dry-run] apt-get update && apt-get full-upgrade"
  command -v flatpak >/dev/null && echo "[dry-run] flatpak update --user"
  echo "[dry-run] (security updates: already automatic via unattended-upgrades)"
fi
