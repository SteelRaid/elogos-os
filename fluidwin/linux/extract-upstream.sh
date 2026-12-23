#!/bin/sh
# Regenerate the verbatim FluidWin extracts from the upstream clone.
# MIT (c) 2026 Clooudy - see ../NOTICE-fluidwin.md
set -eu
up="$(dirname "$0")/../../upstream/fluidwin"
out="$(dirname "$0")"
{ echo '// VERBATIM from FluidWin vetro_liquido.h lines 21-623 (MIT, (c) 2026 Clooudy).'
  echo '// Extracted by linux/extract-upstream.sh; do not hand-edit. Win32/D2D types come from winshim.h.'
  sed -n '21,623p' "$up/vetro_liquido.h"; echo '} // namespace vetroliquido'
} > "$out/vetro_liquido_portable.h"
{ echo '// VERBATIM from FluidWin liquido.h lines 20-113 (MIT, (c) 2026 Clooudy).'
  echo '// cattura() runs unmodified: winshim.h BitBlt copies from the Linux framebuffer.'
  sed -n '20,113p' "$up/liquido.h"; echo '} // namespace liquido'
} > "$out/liquido_portable.h"
echo "extracted: $(wc -l < "$out/vetro_liquido_portable.h") + $(wc -l < "$out/liquido_portable.h") lines"
