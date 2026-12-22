#!/usr/bin/env bash
set -euo pipefail

echo "==> Checking Ubuntu / Linux build prerequisites for MeiloX-Linux..."

REQUIRED_PKGS=(
  build-essential
  pkg-config
  libssl-dev
  libwebkit2gtk-4.1-dev
  libayatana-appindicator3-dev
  librsvg2-dev
  libasound2-dev
  libdbus-1-dev
)

MISSING_PKGS=()
for pkg in "${REQUIRED_PKGS[@]}"; do
  if ! dpkg -s "$pkg" >/dev/null 2>&1; then
    MISSING_PKGS+=("$pkg")
  fi
done

if [ "${#MISSING_PKGS[@]}" -gt 0 ]; then
  echo "Missing system development packages: ${MISSING_PKGS[*]}"
  echo "Run the following command to install them:"
  echo "  sudo apt update && sudo apt install -y ${MISSING_PKGS[*]}"
else
  echo "All required Ubuntu development packages are installed."
fi

if ! command -v rustc >/dev/null 2>&1; then
  echo "Installing Rust stable toolchain via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

echo "rustc: $(rustc --version)"
echo "cargo: $(cargo --version)"
if command -v pnpm >/dev/null 2>&1; then
  echo "pnpm:  $(pnpm --version)"
else
  echo "pnpm not found. Install via: npm install -g pnpm"
fi
