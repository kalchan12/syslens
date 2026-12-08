#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if ! command -v cargo-deb >/dev/null 2>&1; then
  echo "cargo-deb is required: cargo install cargo-deb" >&2
  exit 1
fi

mkdir -p dist
cargo build --release
cargo deb --no-build --output dist/
echo "Debian package built in dist/:"
ls -lh dist/*.deb
