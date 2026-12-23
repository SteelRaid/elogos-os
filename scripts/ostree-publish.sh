#!/bin/bash
# Maintainer: publish the Elogos system layer (iso/overlay) as an OSTree
# archive repo on the gh-pages branch -> https://steelraid.github.io/elogos-os/ostree/
set -eu
VERSION="${1:-1.0-v31}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WORK="$(mktemp -d)"
ostree --repo="$WORK/repo" init --mode=archive
ostree --repo="$WORK/repo" commit --branch=elogos/x86_64/stable \
  --subject="Elogos OS $VERSION system layer" \
  --add-metadata-string="version=$VERSION" \
  --owner-uid=0 --owner-gid=0 "$ROOT/iso/overlay"
ostree --repo="$WORK/repo" summary --update
ostree --repo="$WORK/repo" log elogos/x86_64/stable
# Push $WORK/repo as ostree/ on gh-pages (objects are immutable; a normal
# git push of the branch is enough - GitHub Pages serves it statically).
git -C "$ROOT" worktree add "$WORK/pages" gh-pages 2>/dev/null || \
  git -C "$ROOT" worktree add --orphan -b gh-pages "$WORK/pages"
mkdir -p "$WORK/pages/ostree"
rsync -a --delete "$WORK/repo/" "$WORK/pages/ostree/"
git -C "$WORK/pages" add -A
git -C "$WORK/pages" commit -m "OSTree layer $VERSION" || echo "nothing new"
git -C "$WORK/pages" push origin gh-pages
echo "Live remote: https://steelraid.github.io/elogos-os/ostree/"
