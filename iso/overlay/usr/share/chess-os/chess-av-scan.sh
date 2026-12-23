#!/bin/sh
# Chess OS light weekly ClamAV scan (v11): ONLY each user's ~/Downloads
# (where browser downloads land), idle CPU/IO priority, no daemon.
# Skips quietly until freshclam has downloaded a signature DB.
# Test hooks: CHESS_AV_DRY_RUN=1 prints the command instead of running;
# CHESS_AV_DB_DIR / CHESS_AV_HOME_ROOT override paths for tests.
DB_DIR="${CHESS_AV_DB_DIR:-/var/lib/clamav}"
HOME_ROOT="${CHESS_AV_HOME_ROOT:-/home}"
command -v clamscan >/dev/null 2>&1 || { echo "chess-av: clamscan not installed, skipping"; exit 0; }
# Test each DB file separately: `ls main.cvd main.cld` fails when only
# one exists (the normal freshclam state) and would skip forever.
[ -e "$DB_DIR/main.cvd" ] || [ -e "$DB_DIR/main.cld" ] || { echo "chess-av: no signature DB yet, skipping"; exit 0; }
TARGETS=""
for d in "$HOME_ROOT"/*/Downloads; do [ -d "$d" ] && TARGETS="$TARGETS $d"; done
[ -n "$TARGETS" ] || { echo "chess-av: no Downloads folders, nothing to scan"; exit 0; }
echo "chess-av: scanning:$TARGETS"
if [ "${CHESS_AV_DRY_RUN:-0}" = 1 ]; then
  echo "+ nice -n 19 ionice -c 3 clamscan -r --infected --max-filesize=100M --log=/var/log/chess-av.log$TARGETS"
  exit 0
fi
# shellcheck disable=SC2086
nice -n 19 ionice -c 3 clamscan -r --infected --max-filesize=100M \
  --log=/var/log/chess-av.log $TARGETS 2>/dev/null
# clamscan exit 1 = virus found (logged); do not fail the timer unit.
exit 0
