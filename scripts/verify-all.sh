#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
if command -v fnm >/dev/null 2>&1; then
  eval "$(fnm env)"
fi

echo "==> [1/5] Rust formatting check"
cargo fmt --all -- --check

echo "==> [2/5] Rust clippy (headless core crates)"
cargo clippy --workspace --exclude meilox-desktop --all-targets -- -D warnings

echo "==> [3/5] Rust unit & plugin conformance tests"
cargo test --workspace --exclude meilox-desktop

echo "==> [4/5] Desktop frontend typecheck, unit tests & production build"
pnpm --filter @meilox/desktop typecheck
pnpm --filter @meilox/desktop test
pnpm --filter @meilox/desktop build

echo "==> [5/5] Tauri v2 desktop crate check (if Linux WebKitGTK headers installed)"
if pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
else
  echo "SKIP: libwebkit2gtk-4.1-dev not installed yet (run ./scripts/bootstrap-ubuntu.sh to install)."
fi

echo "ALL VERIFICATION CHECKS PASSED!"
