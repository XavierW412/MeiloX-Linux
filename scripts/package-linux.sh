#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
if command -v fnm >/dev/null 2>&1; then
  eval "$(fnm env)"
fi

if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  echo "Error: libwebkit2gtk-4.1-dev is required to bundle Tauri v2 on Linux."
  ./scripts/bootstrap-ubuntu.sh
  exit 1
fi

pnpm --filter @meilox/desktop tauri build --bundles deb,appimage
