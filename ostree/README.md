# Elogos OS update hosting (OSTree)

Elogos updates are hosted as a real **OSTree archive repository** served
statically from GitHub Pages:

- Remote URL: `https://steelraid.github.io/elogos-os/ostree/`
- Branch: `elogos/x86_64/stable`
- First published commit: Elogos OS 1.0 v31 system layer
  (`version=1.0-v31` metadata; see `ostree log` after pulling)

## What is in the OSTree repo

The commit contains the **Elogos system layer** — the same `iso/overlay/`
tree shipped in the ISO (liquid-glass dock/notch/control centre, themes,
icons, wallpapers, splash, system scripts and config, ~977 files).
OSTree gives this layer content-addressed, delta-friendly, verifiable
updates with rollback to the previous commit.

## What it is NOT (yet)

- It is **not** a full rpm-ostree-style atomic OS deployment: the v31
  installer (Calamares) installs a normal Debian system, not an
  OSTree-deployed rootfs, so there is no boot-time deployment rollback.
  Base-system packages still update through apt
  (`scripts/chess-update.sh`, security updates automatic via
  unattended-upgrades).
- Commits are **not GPG-signed yet**; the client therefore uses
  `--no-gpg-verify`. Signing is on the roadmap. Transport is HTTPS via
  GitHub Pages and OSTree verifies object checksums on pull.

## Client usage

```sh
# one-time: add the remote and pull
./scripts/elogos-ostree-update.sh setup
# check / pull a newer layer
./scripts/elogos-ostree-update.sh pull
# apply the pulled layer onto the system (keeps previous commit for rollback)
sudo ./scripts/elogos-ostree-update.sh apply
# roll the layer back
sudo ./scripts/elogos-ostree-update.sh rollback
```

Or manually:

```sh
ostree --repo=/var/lib/elogos-ostree/repo remote add --if-not-exists \
  --no-gpg-verify elogos https://steelraid.github.io/elogos-os/ostree/
ostree --repo=/var/lib/elogos-ostree/repo pull elogos elogos/x86_64/stable
ostree --repo=/var/lib/elogos-ostree/repo log elogos/x86_64/stable
```

## Publishing a new layer (maintainers)

```sh
./scripts/ostree-publish.sh   # rebuilds the archive repo from iso/overlay
                              # and pushes it to the gh-pages branch
```

GitHub Pages serves the `gh-pages` branch, so the OSTree repo at
`ostree/` in that branch is the live remote. Objects are immutable and
content-addressed; only new/changed objects upload on each publish.
