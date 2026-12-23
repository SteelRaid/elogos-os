#!/bin/bash
# usage: crabby-test.sh <binary> <name> [args...]
BIN="$1"; NAME="$2"; shift 2
OUT="$HOME/workspace/chess-os/crabby-integration/screenshots"
mkdir -p "$OUT" "$HOME/workspace/chess-os/crabby-integration/.tmp/home-$NAME"
DISP=$(( (RANDOM % 200) + 100 ))
Xvfb :$DISP -screen 0 1280x800x24 >$HOME/workspace/chess-os/crabby-integration/.tmp/xvfb-$NAME.log 2>&1 &
XV=$!
sleep 1
HOME="$HOME/workspace/chess-os/crabby-integration/.tmp/home-$NAME" XDG_CONFIG_HOME="$HOME/workspace/chess-os/crabby-integration/.tmp/home-$NAME/.config" XDG_DATA_HOME="$HOME/workspace/chess-os/crabby-integration/.tmp/home-$NAME/.local/share" DISPLAY=:$DISP "$BIN" "$@" >$HOME/workspace/chess-os/crabby-integration/.tmp/crabby-$NAME.log 2>&1 &
PID=$!
sleep 10
if kill -0 $PID 2>/dev/null; then
  RSS=$(awk '/VmRSS/{print $2}' /proc/$PID/status)
  PSS=$(awk '/^Pss:/{print $2}' /proc/$PID/smaps_rollup 2>/dev/null)
  echo "$NAME alive pid=$PID RSS_kB=$RSS PSS_kB=${PSS:-na}"
  ffmpeg -y -loglevel error -f x11grab -video_size 1280x800 -i :$DISP -frames:v 1 "$OUT/$NAME.png" && echo "shot $OUT/$NAME.png"
  sleep 2
  RSS2=$(awk '/VmRSS/{print $2}' /proc/$PID/status 2>/dev/null)
  echo "$NAME RSS2_kB=$RSS2"
  kill $PID 2>/dev/null; sleep 1; kill -9 $PID 2>/dev/null
else
  wait $PID; echo "$NAME EXITED rc=$?"; cat $HOME/workspace/chess-os/crabby-integration/.tmp/crabby-$NAME.log
fi
kill $XV 2>/dev/null
