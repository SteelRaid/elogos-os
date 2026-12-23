#!/bin/bash
# Stage the Crabby .debs into the Chess OS ISO build.
#
# DO NOT RUN while another agent is rebuilding/testing the ISO
# (e.g. the Mac traffic-light buttons rebuild) — it would change
# debs/ under that build. Run only when the ISO tree is idle.
#
# What it does (with --apply; default is dry-run):
#   1. Copies crabby-integration/debs/*.deb -> chess-os-iso/debs/
#      (build-iso.sh Stage 3 installs debs/*.deb into the chroot).
#   2. Removes chess-os-iso/.stage-debs so Stage 3 re-runs and
#      actually installs the new packages on the next ISO build.
#      (Stage 4 customize/squashfs always re-runs; no other marker
#      needs deleting for new .debs.)
#   3. Prints the rebuild command. It does NOT build the ISO.
#
# Note: build-iso.sh Stage 3 logs `dpkg -l | grep -E 'chess-|goose-'`
# — crabby-* packages install fine but won't show in that log line;
# verify with `dpkg -l | grep crabby` in the chroot/live system.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ISO="$HERE/../../chess-os-iso"
APPLY=0; [ "${1:-}" = "--apply" ] && APPLY=1

ls "$HERE"/debs/*.deb >/dev/null
if pgrep -f 'build-iso\.sh|qemu-system' >/dev/null; then
  echo "REFUSING: an ISO build or QEMU test appears to be running."
  echo "Wait for it to finish, then re-run. (Coordination rule.)"
  exit 1
fi
for deb in "$HERE"/debs/*.deb; do
  echo "would copy: $(basename "$deb") -> chess-os-iso/debs/"
done
echo "would remove: chess-os-iso/.stage-debs (forces Stage 3 re-install)"
if [ $APPLY = 0 ]; then
  echo "Dry-run only. Re-run with --apply when the ISO tree is idle."
  exit 0
fi
cp "$HERE"/debs/*.deb "$ISO/debs/"
rm -f "$ISO/.stage-debs"
echo "Staged. Next ISO rebuild (run as root, when ready):"
echo "  cd $ISO && ./build-iso.sh"
echo "Then QEMU-boot the new ISO and check: dpkg -l | grep crabby,"
echo "and launch Crabby Calculator/Files from the KDE menu (XWayland)."
