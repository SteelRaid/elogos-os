#!/usr/bin/env bash
# Chess OS debloat — Debian 13 trixie. Dry-run by default; --apply to do it.
set -u
APPLY=0; KEEP_BT=0
for a in "$@"; do case "$a" in
  --apply) APPLY=1;; --keep-bluetooth) KEEP_BT=1;;
  *) echo "unknown arg: $a"; exit 2;; esac; done
LOG="${HOME}/chess-debloat.log"
run(){ [ "$APPLY" = 0 ] && echo "[dry] $*" || echo "+ $*"; [ "$APPLY" = 1 ] && { echo "+ $*" >>"$LOG"; "$@" >>"$LOG" 2>&1 || echo "  (failed, logged)"; }; return 0; }
[ "$APPLY" = 0 ] && echo "DRY-RUN (nothing removed). Use --apply to do it."
[ "$APPLY" = 1 ] && [ "$(id -u)" != 0 ] && { echo "Run with sudo for --apply"; exit 1; }

PKGS="libreoffice* thunderbird evolution gnome-games cheese gnome-maps gnome-weather
gnome-contacts gnome-calendar gnome-music totem rhythmbox cups cups-daemon avahi-daemon
modemmanager tracker tracker-extract tracker-miner-fs tinysparql snapd gnome-software
plasma-discover packagekit kdeconnect akonadi-server
yelp gnome-help simple-scan shotwell"
[ "$KEEP_BT" = 0 ] && PKGS="$PKGS bluez blueman"
# SAFETY GUARD (v3): never let a purge cascade into the desktop itself.
# Some debloat targets are hard dependencies of KDE pieces on some installs
# (e.g. modemmanager -> plasma-nm, bluez -> bluedevil, cups -> print-manager
# is fine, but plasma/kwin/sddm/network/audio must never go). Simulate first;
# if apt would also remove a protected package, skip that purge entirely.
PROTECTED='^(plasma-|kwin|sddm|network-manager|pipewire|wireplumber|bluez-qt|bluedevil|libkf6|task-kde|kde-|dolphin|konsole|systemsettings|powerdevil|xdg-desktop-portal)'
guarded_purge(){
  local target="$1" would
  would=$(apt-get -s purge -y "$target" 2>/dev/null | awk '/^Remv /{print $2}')
  if echo "$would" | grep -Eq "$PROTECTED"; then
    echo "SKIP $target — purging it would also remove: $(echo "$would" | grep -E "$PROTECTED" | tr '\n' ' ')"
    return 0
  fi
  run apt-get purge -y "$target"
}
# Only purge packages that are actually installed
for p in $PKGS; do
  if dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q "install ok installed"; then
    guarded_purge "$p"
  else
    echo "skip (not installed): $p"
  fi
done
# autoremove gets the same guard
WOULD=$(apt-get -s autoremove --purge -y 2>/dev/null | awk '/^Remv /{print $2}')
if echo "$WOULD" | grep -Eq "$PROTECTED"; then
  echo "SKIP autoremove — it would remove protected: $(echo "$WOULD" | grep -E "$PROTECTED" | tr '\n' ' ')"
else
  run apt-get autoremove --purge -y
fi
for s in cups avahi-daemon ModemManager bluetooth tracker-extract-3 tracker-miner-fs-3 \
         packagekit; do  # NOTE: unattended-upgrades intentionally NOT disabled (security updates)
  run systemctl disable --now "$s" 2>/dev/null || true
done
echo "Done. Log: $LOG (apply mode only). Reboot recommended after --apply."
