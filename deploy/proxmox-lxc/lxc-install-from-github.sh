#!/usr/bin/env bash
set -euo pipefail

# Installs or updates KonTHR inside a Debian/Ubuntu LXC directly from GitHub Releases.
# Falls back to building from source if no prebuilt GitHub Release tarball exists yet.
#
# Usage inside an LXC:
#   bash -c "$(curl -fsSL https://raw.githubusercontent.com/THR-David/KonTHR/main/deploy/proxmox-lxc/lxc-install-from-github.sh)"

GITHUB_REPO="${KONTHR_REPO:-THR-David/KonTHR}"
RELEASE_URL="https://github.com/${GITHUB_REPO}/releases/latest/download/konthr-linux-x86_64.tar.gz"
TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq ca-certificates curl tar

echo "==> Downloading latest KonTHR release from github.com/${GITHUB_REPO}..."
if curl -fsSL "$RELEASE_URL" -o "$TMP_DIR/konthr.tar.gz"; then
  tar -xzf "$TMP_DIR/konthr.tar.gz" -C "$TMP_DIR"
  cd "$TMP_DIR/konthr"
  chmod +x ./install.sh
  KONTHR_REPO="$GITHUB_REPO" ./install.sh
else
  echo "==> Prebuilt release not found yet; building KonTHR from source..."
  apt-get install -y -qq git build-essential pkg-config libssl-dev nodejs npm
  if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
  git clone --depth 1 "https://github.com/${GITHUB_REPO}.git" "$TMP_DIR/src"
  cd "$TMP_DIR/src"
  (cd frontend && npm install && npm run build)
  cargo build --release --bin web-server

  mkdir -p "$TMP_DIR/pkg"
  cp target/release/web-server "$TMP_DIR/pkg/konthr-server"
  cp -r frontend/dist "$TMP_DIR/pkg/dist"
  cp deploy/proxmox-lxc/install.sh "$TMP_DIR/pkg/install.sh"
  cp deploy/proxmox-lxc/konthr.service "$TMP_DIR/pkg/konthr.service"
  cp deploy/proxmox-lxc/konthr.env.example "$TMP_DIR/pkg/konthr.env.example"
  chmod +x "$TMP_DIR/pkg/install.sh"
  cd "$TMP_DIR/pkg"
  KONTHR_REPO="$GITHUB_REPO" ./install.sh
fi
