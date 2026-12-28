#!/usr/bin/env bash
set -euo pipefail

# Installs or upgrades KonTHR inside a Debian/Ubuntu LXC container.
# Preserves existing /var/lib/konthr database, attachments, and /etc/konthr.env on upgrades.

if [[ $EUID -ne 0 ]]; then
  echo "Run as root: sudo ./install.sh"
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GITHUB_REPO="${KONTHR_REPO:-THR-David/KonTHR}"

echo "==> Installing system dependencies (ca-certificates, curl, sqlite3, tar)..."
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq ca-certificates curl sqlite3 tar

echo "==> Creating system user 'konthr' and directories..."
if ! id -u konthr >/dev/null 2>&1; then
  useradd --system --home-dir /var/lib/konthr --shell /usr/sbin/nologin konthr
fi
mkdir -p /opt/konthr /var/lib/konthr /var/backups/konthr

echo "==> Stopping existing service (if running)..."
systemctl stop konthr.service 2>/dev/null || true

echo "==> Installing binary and frontend to /opt/konthr..."
install -m 0755 "$SCRIPT_DIR/konthr-server" /opt/konthr/konthr-server
rm -rf /opt/konthr/dist
cp -r "$SCRIPT_DIR/dist" /opt/konthr/dist

# Migrate bundled initial data (only on fresh install!)
if [[ -d "$SCRIPT_DIR/data" && ! -f /var/lib/konthr/bokforing.db ]]; then
  echo "==> Copying bundled initial database & attachments to /var/lib/konthr..."
  cp -a "$SCRIPT_DIR/data/." /var/lib/konthr/
fi

if [[ ! -f /etc/konthr.env ]]; then
  echo "==> Creating /etc/konthr.env..."
  install -m 0640 -o root -g konthr "$SCRIPT_DIR/konthr.env.example" /etc/konthr.env
else
  echo "==> Keeping existing /etc/konthr.env"
fi

chown -R konthr:konthr /opt/konthr /var/lib/konthr /var/backups/konthr

echo "==> Installing systemd service (konthr.service)..."
install -m 0644 "$SCRIPT_DIR/konthr.service" /etc/systemd/system/konthr.service
systemctl daemon-reload
systemctl enable konthr.service
systemctl start konthr.service

echo "==> Installing daily backup script (/usr/local/bin/konthr-backup)..."
cat <<'EOF' > /usr/local/bin/konthr-backup
#!/usr/bin/env bash
set -euo pipefail
STAMP=$(date +%Y%m%d_%H%M)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
if [[ ! -f /var/lib/konthr/bokforing.db ]]; then
  exit 0
fi
sqlite3 /var/lib/konthr/bokforing.db "VACUUM INTO '$TMP/bokforing.db';"
if [[ -d /var/lib/konthr/attachments ]]; then
  tar -czf "/var/backups/konthr/konthr_${STAMP}.tar.gz" -C "$TMP" bokforing.db -C /var/lib/konthr attachments
else
  tar -czf "/var/backups/konthr/konthr_${STAMP}.tar.gz" -C "$TMP" bokforing.db
fi
find /var/backups/konthr -name 'konthr_*.tar.gz' -mtime +30 -delete
EOF
chmod 0755 /usr/local/bin/konthr-backup
ln -sf /usr/local/bin/konthr-backup /usr/bin/konthr-backup

cat <<'EOF' > /etc/cron.d/konthr-backup
0 3 * * * root /usr/local/bin/konthr-backup >/dev/null 2>&1
EOF
chmod 0644 /etc/cron.d/konthr-backup

echo "==> Installing self-updater (/usr/local/bin/konthr-update)..."
cat <<EOF > /usr/local/bin/konthr-update
#!/usr/bin/env bash
set -euo pipefail
bash -c "\$(curl -fsSL https://raw.githubusercontent.com/${GITHUB_REPO}/main/deploy/proxmox-lxc/lxc-install-from-github.sh)"
EOF
chmod 0755 /usr/local/bin/konthr-update
ln -sf /usr/local/bin/konthr-update /usr/bin/konthr-update

sleep 1
IP=$(hostname -I | awk '{print $1}')
echo ""
echo "=========================================================="
echo " KonTHR is up and running!"
echo " Web UI:        http://${IP:-localhost}:3001"
echo " Config:        /etc/konthr.env"
echo " Data & Files:  /var/lib/konthr"
echo " Daily Backup:  /var/backups/konthr (03:00, 30-day retention)"
echo " Update App:    konthr-update"
echo " Service Logs:  journalctl -u konthr -f"
echo "=========================================================="
