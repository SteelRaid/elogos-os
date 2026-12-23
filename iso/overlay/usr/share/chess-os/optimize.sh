#!/usr/bin/env bash
# Chess OS optimize — Celeron N3060 / 4GB / HD400, Debian 13. Dry-run default.
set -u
APPLY=0; [ "${1:-}" = "--apply" ] && APPLY=1
run(){ if [ "$APPLY" = 0 ]; then echo "[dry] $*"; return 0; fi; echo "+ $*"; eval "$*" || { echo "FAILED: $*"; exit 1; }; }
write(){ echo "write $1:"; sed 's/^/    /' <<<"$2"; if [ "$APPLY" = 1 ]; then mkdir -p "$(dirname "$1")" && printf '%s\n' "$2" > "$1" || echo "  FAILED to write $1"; fi; }
[ "$APPLY" = 0 ] && echo "DRY-RUN. Use: sudo ./optimize.sh --apply"
[ "$APPLY" = 1 ] && [ "$(id -u)" != 0 ] && { echo "Run with sudo"; exit 1; }

# Fresh ISO may have no/stale apt lists — update before any install
run apt-get update
# zram: compressed RAM swap, best for 4GB (needs zram-tools package)
run apt-get install -y --no-install-recommends zram-tools earlyoom
write /etc/default/zramswap "ALGO=zstd
PERCENT=50
PRIORITY=100"
run systemctl enable --now zramswap earlyoom
# Kernel tuning: use zram first, less cache dropping
write /etc/sysctl.d/99-chess-os.conf "vm.swappiness=100
vm.vfs_cache_pressure=50
vm.dirty_ratio=10
vm.dirty_background_ratio=5
vm.page-cluster=0"
run sysctl --system
# CPU governor: schedutil is already the default governor on Debian 13
# kernels, and cpufrequtils no longer exists in trixie (verified against
# trixie package lists) — nothing to install here.
# Intel GPU: modesetting driver, tear-free; Mesa is default on trixie
write /etc/X11/xorg.conf.d/20-intel.conf 'Section "Device"
  Identifier "Intel HD400"
  Driver "modesetting"
  Option "TearFree" "true"
EndSection'
# Audio: PipeWire (lighter than PulseAudio stack, needed by Waydroid/Wine)
run apt-get install -y --no-install-recommends pipewire pipewire-pulse wireplumber
# Boot speed + journal cap (small disk/RAM friendly)
run systemctl mask NetworkManager-wait-online.service systemd-networkd-wait-online.service
write /etc/systemd/journald.conf.d/chess-os.conf "[Journal]
SystemMaxUse=100M
RuntimeMaxUse=50M
MaxRetentionSec=7day
Compress=yes"
run systemctl restart systemd-journald
echo "Done. Reboot to apply all."
