#!/bin/bash
# Elogos OS v31 secret gate (snippet — source or run before mksquashfs).
# Fails the build if a proxy credential can ship in the ISO:
#   * any HTTPProxy*/Proxy* directive in freshclam.conf (chroot + overlay)
#   * any credential-in-URL (scheme://user:pass@host) in clamav/apt-proxy confs
#   * freshclam.conf mode != 0640 in chroot or overlay
#   * chess-actions.txt missing chmod(0640) for freshclam.conf in squashfs
# Matching line VALUES are never printed (file + directive name only).
# Usage: security-gate.sh [ISO_DIR]   (default: dir containing scripts-v31/)
set -u

ISO_DIR="${1:-$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." && pwd)}"
CHROOT_FRESHCLAM="$ISO_DIR/chroot-v31/etc/clamav/freshclam.conf"
OVERLAY_FRESHCLAM="$ISO_DIR/overlay/etc/clamav/freshclam.conf"
ACTIONS="$ISO_DIR/scripts-v31/chess-actions.txt"
FAIL=0

fail() { echo "SECRET_GATE_FAIL: $*" >&2; FAIL=1; }

check_freshclam() {
  local f="$1" mode
  [ -f "$f" ] || { fail "missing $f"; return; }
  mode="$(stat -c '%a' "$f")"
  [ "$mode" = "640" ] || fail "$f mode=$mode (want 640)"
  # Directive names only in output; values never echoed.
  local bad
  bad="$(grep -oiE '^[[:space:]]*(HTTPProxyServer|HTTPProxyPort|HTTPProxyUsername|HTTPProxyPassword|ProxyServer|ProxyPort|ProxyUsername|ProxyPassword)\b' "$f" | tr -d ' \t' | sort -u | tr '\n' ' ')"
  [ -z "$bad" ] || fail "$f contains proxy directive(s): $bad"
  if grep -qE '://[^/[:space:]:@]+:[^/[:space:]@]+@' "$f"; then
    fail "$f contains credential-in-URL"
  fi
}

check_freshclam "$CHROOT_FRESHCLAM"
check_freshclam "$OVERLAY_FRESHCLAM"

# Apt proxy confs are the other classic place a build proxy leaks into an ISO.
for f in "$ISO_DIR"/chroot-v31/etc/apt/apt.conf.d/*proxy* \
         "$ISO_DIR"/overlay/etc/apt/apt.conf.d/*proxy*; do
  [ -e "$f" ] || continue
  if grep -qiE 'proxy' "$f" && grep -qE '://[^/[:space:]:@]+:[^/[:space:]@]+@' "$f"; then
    fail "$f contains proxy credential-in-URL"
  fi
done

# On-disk 0640 must also survive into the squashfs.
if [ -f "$ACTIONS" ]; then
  grep -qF 'chmod(0640) @ pathname(etc/clamav/freshclam.conf)' "$ACTIONS" \
    || fail "$ACTIONS missing chmod(0640) @ pathname(etc/clamav/freshclam.conf)"
else
  fail "missing $ACTIONS"
fi

if [ "$FAIL" -ne 0 ]; then
  echo "SECRET_GATE: FAILED — do not build ISO" >&2
  exit 1
fi
echo "SECRET_GATE_OK freshclam(chroot+overlay)=no-proxy,mode640 actions=chmod0640"
