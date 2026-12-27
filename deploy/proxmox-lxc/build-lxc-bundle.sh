#!/usr/bin/env bash
set -euo pipefail

# Build a self-contained Proxmox LXC deployment archive locally (konthr-lxc-bundle.tar.gz)
# Usage:
#   ./deploy/proxmox-lxc/build-lxc-bundle.sh              # app only
#   ./deploy/proxmox-lxc/build-lxc-bundle.sh --with-data  # includes current data/ (DB + attachments)

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

INCLUDE_DATA=false
if [[ "${1:-}" == "--with-data" ]]; then
  INCLUDE_DATA=true
fi

echo "==> 1/3 Building frontend (production)..."
(cd frontend && npm run build)

echo "==> 2/3 Building Rust release binary..."
cargo build --release --bin web-server --offline || cargo build --release --bin web-server

echo "==> 3/3 Packaging konthr-lxc-bundle.tar.gz..."
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

mkdir -p "$STAGE/konthr"
cp target/release/web-server "$STAGE/konthr/konthr-server"
cp -r frontend/dist "$STAGE/konthr/dist"
cp deploy/proxmox-lxc/install.sh "$STAGE/konthr/install.sh"
cp deploy/proxmox-lxc/konthr.service "$STAGE/konthr/konthr.service"
cp deploy/proxmox-lxc/konthr.env.example "$STAGE/konthr/konthr.env.example"
chmod +x "$STAGE/konthr/konthr-server" "$STAGE/konthr/install.sh"

if [[ "$INCLUDE_DATA" == "true" && -f data/bokforing.db ]]; then
  echo "==> Including consistent database snapshot + attachments..."
  mkdir -p "$STAGE/konthr/data"
  sqlite3 data/bokforing.db "VACUUM INTO '$STAGE/konthr/data/bokforing.db';"
  if [[ -d data/attachments ]]; then
    cp -r data/attachments "$STAGE/konthr/data/attachments"
  fi
fi

OUT_FILE="$ROOT_DIR/konthr-lxc-bundle.tar.gz"
tar -czf "$OUT_FILE" -C "$STAGE" konthr

echo ""
echo "Done! Created: $OUT_FILE ($(du -h "$OUT_FILE" | cut -f1))"
echo ""
echo "Deploy to an existing Debian/Ubuntu LXC:"
echo "  scp konthr-lxc-bundle.tar.gz root@<LXC-IP>:/tmp/"
echo "  ssh root@<LXC-IP> 'cd /tmp && tar -xzf konthr-lxc-bundle.tar.gz && cd konthr && ./install.sh'"
