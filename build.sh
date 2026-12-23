#!/bin/bash
# Build all Chess OS Rust apps + .debs.
# Works in the repo layout (Cargo.toml here) and in the bundle layout
# (source/Cargo.toml, icons/ and README.md at bundle root).
set -eu
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")"
if [ -f Cargo.toml ]; then
  cargo build --release --workspace
  ./packaging/package-all.sh
elif [ -f source/Cargo.toml ]; then
  # package-all.sh expects icons/ + README.md beside Cargo.toml
  cp -rn icons source/ 2>/dev/null || true
  cp -n README.md source/ 2>/dev/null || true
  (cd source && cargo build --release --workspace && ./packaging/package-all.sh)
  mkdir -p debs && cp source/dist/*.deb debs/
  echo "Debs copied to ./debs/"
else
  echo "No Cargo.toml found here or in source/ — wrong directory?" >&2; exit 1
fi
