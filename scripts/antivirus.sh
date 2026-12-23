#!/bin/bash
# Chess OS Antivirus - ClamAV, no ads, no telemetry. Dry-run default.
# Daemon intentionally NOT installed: clamd sits in RAM (~1GB with the full
# signature DB) which a 4GB laptop cannot spare. clamscan + freshclam +
# weekly scheduled scan gives the protection without the resident cost.
# (The old script installed clamav-daemon and then disabled it.)
set -u
APPLY=0; [ "${1:-}" = "--apply" ] && APPLY=1
run(){ echo "+ $*"; [ "$APPLY" = 1 ] && { "$@" || { echo "FAILED: $*"; exit 1; }; }; return 0; }
echo "== Chess OS Antivirus (ClamAV) =="
run sudo apt-get update
run sudo apt-get install -y clamav clamav-freshclam
# First run downloads the signature DB (measured 108MB total:
# main.cvd 85MB + daily.cvd 23MB, needs network). Until it
# lands, clamscan has nothing to scan with - the weekly job checks for the
# DB and skips quietly instead of erroring.
run sudo systemctl enable --now clamav-freshclam-once.timer
# First DB download now (blocks ~1min online); offline is not fatal -
# the daily timer retries and the weekly scan skips until a DB exists.
if [ "$APPLY" = 1 ]; then sudo systemctl start clamav-freshclam-once.service || echo "WARN: first freshclam download failed (offline?) - daily timer will retry"; else echo "+ sudo systemctl start clamav-freshclam-once.service"; fi
# v11: light systemd timer (Sun 03:30 + up to 2h random delay, persistent
# across sleep/off) scans ONLY ~/Downloads at idle CPU/IO priority,
# replacing the old cron.weekly full-/home scan. Units + scan script ship
# in the ISO overlay; enable them (and drop any old cron job).
run sudo systemctl enable --now chess-av-scan.timer
if [ "$APPLY" = 1 ]; then
  sudo rm -f /etc/cron.weekly/chess-av-scan
  echo "Weekly scan: systemctl list-timers chess-av-scan.timer"
  echo "Manual scan: clamscan -r ~/Downloads"
fi
echo "Done. Dry-run was: $([ $APPLY = 0 ] && echo yes || echo no)"
