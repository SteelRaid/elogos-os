#!/bin/bash
# Elogos OS layer updates via OSTree (hosted on GitHub Pages).
# Base packages still update via apt (chess-update.sh). This tool updates
# only the Elogos system layer (dock/notch/themes/icons/scripts/config)
# with rollback to the previous layer commit. NOT atomic OS deployment.
set -eu
REPO="${ELOGOS_OSTREE_REPO:-/var/lib/elogos-ostree/repo}"
STATE=/var/lib/elogos-ostree
REMOTE_URL="https://steelraid.github.io/elogos-os/ostree/"
BRANCH="elogos/x86_64/stable"
cmd="${1:-check}"
need_ostree() { command -v ostree >/dev/null || { echo "ostree not installed: sudo apt install ostree"; exit 1; }; }
setup() {
  need_ostree; mkdir -p "$STATE"
  [ -d "$REPO/objects" ] || ostree --repo="$REPO" init --mode=bare-user
  ostree --repo="$REPO" remote add --if-not-exists --no-gpg-verify elogos "$REMOTE_URL"
  ostree --repo="$REPO" pull elogos "$BRANCH"
  ostree --repo="$REPO" log "$BRANCH" | head -8
}
case "$cmd" in
  setup|pull) setup ;;
  check)
    need_ostree
    echo "Remote: $REMOTE_URL  Branch: $BRANCH"
    [ -d "$REPO/objects" ] && ostree --repo="$REPO" log "$BRANCH" | head -8 || echo "Not set up yet: $0 setup"
    [ -f "$STATE/applied-commit" ] && echo "Applied layer: $(cat "$STATE/applied-commit")" || echo "No layer applied via this tool yet."
    ;;
  apply)
    [ "$(id -u)" = 0 ] || { echo "apply needs sudo"; exit 1; }
    setup
    commit="$(ostree --repo="$REPO" rev-parse "$BRANCH")"
    rm -rf "$STATE/checkout"; ostree --repo="$REPO" checkout "$commit" "$STATE/checkout"
    [ -f "$STATE/applied-commit" ] && cp "$STATE/applied-commit" "$STATE/previous-commit"
    # Layer paths are etc/ and usr/ relative to / ; never touch user homes.
    rsync -a "$STATE/checkout/etc/" /etc/ 2>/dev/null || cp -a "$STATE/checkout/etc/." /etc/
    rsync -a "$STATE/checkout/usr/" /usr/ 2>/dev/null || cp -a "$STATE/checkout/usr/." /usr/
    echo "$commit" > "$STATE/applied-commit"
    echo "Applied Elogos layer $commit - log out/in or reboot to see shell changes."
    ;;
  rollback)
    [ "$(id -u)" = 0 ] || { echo "rollback needs sudo"; exit 1; }
    [ -f "$STATE/previous-commit" ] || { echo "No previous layer recorded."; exit 1; }
    prev="$(cat "$STATE/previous-commit")"
    rm -rf "$STATE/checkout"; ostree --repo="$REPO" checkout "$prev" "$STATE/checkout"
    rsync -a "$STATE/checkout/etc/" /etc/ 2>/dev/null || cp -a "$STATE/checkout/etc/." /etc/
    rsync -a "$STATE/checkout/usr/" /usr/ 2>/dev/null || cp -a "$STATE/checkout/usr/." /usr/
    echo "$prev" > "$STATE/applied-commit"
    echo "Rolled layer back to $prev - log out/in or reboot."
    ;;
  *) echo "usage: $0 setup|check|pull|apply|rollback"; exit 2 ;;
esac
