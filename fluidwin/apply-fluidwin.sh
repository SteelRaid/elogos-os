#!/bin/sh
# Apply FluidWin profile to a running Chess KDE session. --full = genie
# (magiclamp) + jelly (wobbly); default light = squash, no wobbly.
# Does NOT touch decoration/traffic-light settings.
set -eu
full=0; [ "${1:-}" = "--full" ] && full=1
kc() { kwriteconfig6 --file kwinrc --group Plugins --key "$1" "$2"; }
if [ "$full" = 1 ]; then
  kc magiclampEnabled true; kc squashEnabled false; kc wobblywindowsEnabled true
else
  kc magiclampEnabled false; kc squashEnabled true; kc wobblywindowsEnabled false
fi
kc blurEnabled true; kc translucencyEnabled true; kc scaleEnabled true; kc fadeEnabled true
kwriteconfig6 --file kwinrc --group Effect-Blur --key BlurStrength 6
kwriteconfig6 --file kwinrc --group Effect-Scale --key Duration 180
kwriteconfig6 --file kwinrc --group Effect-Scale --key InScale 0.88
qdbus6 org.kde.KWin /KWin reconfigure || qdbus org.kde.KWin /KWin reconfigure || true
echo "FluidWin profile applied (full=$full). Panel/dock layout: see FLUIDWIN.md."
