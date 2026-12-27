#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
#  KonTHR — Proxmox VE LXC Helper Script
#  Creates an unprivileged Debian 12 LXC container and installs KonTHR
#  (Swedish Bookkeeping for Enskild Firma with SIE4 & Paperless-ngx support)
#
#  Run directly on your Proxmox VE host shell:
#    bash -c "$(curl -fsSL https://raw.githubusercontent.com/THR-David/KonTHR/main/deploy/proxmox-lxc/proxmox-ct.sh)"
# ==============================================================================

GITHUB_REPO="${KONTHR_REPO:-THR-David/KonTHR}"
RAW_BASE="https://raw.githubusercontent.com/${GITHUB_REPO}/main/deploy/proxmox-lxc"

GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
BOLD='\033[1m'
NC='\033[0m'

info()  { echo -e "${BLUE}[INFO]${NC} $1"; }
ok()    { echo -e "${GREEN}[ OK ]${NC} $1"; }
warn()  { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERR ]${NC} $1"; exit 1; }

clear || true
cat <<'BANNER'
  _  __          _____ _   _ ____
 | |/ /___  _ __|_   _| | | |  _ \
 | ' // _ \| '_ \ | | | |_| | |_) |
 | . \ (_) | | | || | |  _  |  _ <
 |_|\_\___/|_| |_||_| |_| |_|_| \_\

  Proxmox VE LXC Helper Script — Swedish Bookkeeping (Enskild Firma)
======================================================================
BANNER

# Verify Proxmox VE host environment
if ! command -v pct >/dev/null 2>&1 || ! command -v pveam >/dev/null 2>&1; then
  error "This script must be run on a Proxmox VE host shell (pct/pveam not found)."
fi
if [[ $EUID -ne 0 ]]; then
  error "Please run as root on the Proxmox VE host."
fi

# Detect sensible defaults
NEXT_ID=$(pvesh get /cluster/nextid 2>/dev/null || echo "120")
DEFAULT_TEMPLATE_STORAGE=$(pvesm status -content vztmpl 2>/dev/null | awk 'NR==2 {print $1}')
DEFAULT_TEMPLATE_STORAGE="${DEFAULT_TEMPLATE_STORAGE:-local}"
DEFAULT_ROOTFS_STORAGE=$(pvesm status -content rootdir 2>/dev/null | awk 'NR==2 {print $1}')
DEFAULT_ROOTFS_STORAGE="${DEFAULT_ROOTFS_STORAGE:-local-lvm}"

echo ""
echo -e "${BOLD}Press Enter to accept default values in [brackets]:${NC}"
echo ""

read -rp "Container ID [${NEXT_ID}]: " CTID
CTID="${CTID:-$NEXT_ID}"
if pct status "$CTID" >/dev/null 2>&1; then
  error "Container ID $CTID already exists."
fi

read -rp "Hostname [konthr]: " HOSTNAME
HOSTNAME="${HOSTNAME:-konthr}"

read -rp "CPU Cores [1]: " CORES
CORES="${CORES:-1}"

read -rp "Memory in MB [512]: " MEMORY
MEMORY="${MEMORY:-512}"

read -rp "Disk Size in GB [8]: " DISK_SIZE
DISK_SIZE="${DISK_SIZE:-8}"

read -rp "Rootfs Storage [${DEFAULT_ROOTFS_STORAGE}]: " ROOTFS_STORAGE
ROOTFS_STORAGE="${ROOTFS_STORAGE:-$DEFAULT_ROOTFS_STORAGE}"

read -rp "Template Storage [${DEFAULT_TEMPLATE_STORAGE}]: " TEMPLATE_STORAGE
TEMPLATE_STORAGE="${TEMPLATE_STORAGE:-$DEFAULT_TEMPLATE_STORAGE}"

read -rp "Network Bridge [vmbr0]: " BRIDGE
BRIDGE="${BRIDGE:-vmbr0}"

read -rp "IPv4 (dhcp or CIDR e.g. 192.168.1.60/24) [dhcp]: " IP_CONFIG
IP_CONFIG="${IP_CONFIG:-dhcp}"
GW_PART=""
if [[ "$IP_CONFIG" != "dhcp" ]]; then
  read -rp "Gateway IP (e.g. 192.168.1.1): " GATEWAY
  [[ -n "$GATEWAY" ]] && GW_PART=",gw=${GATEWAY}"
fi

read -rp "Optional login password (leave empty for no login screen): " APP_PASS

echo ""
info "Checking for Debian 12 LXC template on storage '${TEMPLATE_STORAGE}'..."
pveam update >/dev/null 2>&1 || true
TEMPLATE_NAME=$(pveam list "$TEMPLATE_STORAGE" 2>/dev/null | awk '/debian-12-standard/ {print $1}' | head -n 1 || true)
if [[ -z "$TEMPLATE_NAME" ]]; then
  AVAIL_TMPL=$(pveam available --section system | awk '/debian-12-standard/ {print $2}' | sort -V | tail -n 1)
  [[ -z "$AVAIL_TMPL" ]] && error "Could not find debian-12-standard template via pveam."
  info "Downloading template ${AVAIL_TMPL}..."
  pveam download "$TEMPLATE_STORAGE" "$AVAIL_TMPL"
  TEMPLATE_NAME="${TEMPLATE_STORAGE}:vztmpl/${AVAIL_TMPL}"
fi
ok "Using template: ${TEMPLATE_NAME}"

info "Creating unprivileged LXC container ${CTID} (${HOSTNAME})..."
pct create "$CTID" "$TEMPLATE_NAME" \
  --hostname "$HOSTNAME" \
  --cores "$CORES" \
  --memory "$MEMORY" \
  --swap 256 \
  --rootfs "${ROOTFS_STORAGE}:${DISK_SIZE}" \
  --net0 "name=eth0,bridge=${BRIDGE},ip=${IP_CONFIG}${GW_PART}" \
  --unprivileged 1 \
  --features nesting=1 \
  --onboot 1 \
  --ostype debian

ok "Container ${CTID} created."

info "Starting container ${CTID}..."
pct start "$CTID"

info "Waiting for container network..."
for i in $(seq 1 30); do
  CT_IP=$(pct exec "$CTID" -- hostname -I 2>/dev/null | awk '{print $1}' || true)
  if [[ -n "$CT_IP" ]]; then
    break
  fi
  sleep 1
done
[[ -z "${CT_IP:-}" ]] && warn "Could not detect IP yet; continuing installation..."

info "Installing KonTHR inside container ${CTID}..."
pct exec "$CTID" -- bash -c "apt-get update -qq && apt-get install -y -qq curl ca-certificates"
pct exec "$CTID" -- bash -c "KONTHR_REPO='${GITHUB_REPO}' bash -c \"\$(curl -fsSL ${RAW_BASE}/lxc-install-from-github.sh)\""

if [[ -n "$APP_PASS" ]]; then
  info "Enabling built-in password protection in /etc/konthr.env..."
  pct exec "$CTID" -- bash -c "printf '\nAPP_PASSWORD=%s\n' '${APP_PASS}' >> /etc/konthr.env && systemctl restart konthr"
fi

CT_IP=$(pct exec "$CTID" -- hostname -I 2>/dev/null | awk '{print $1}' || echo "<LXC-IP>")

echo ""
echo -e "${GREEN}======================================================================${NC}"
echo -e " ${BOLD}KonTHR LXC Container Ready!${NC}"
echo -e "   Container ID:  ${BOLD}${CTID}${NC} (${HOSTNAME})"
echo -e "   Web UI:        ${BOLD}http://${CT_IP}:3001${NC}"
echo -e "   Config file:   /etc/konthr.env"
echo -e "   Data & Files:  /var/lib/konthr"
echo -e "   Daily Backups: /var/backups/konthr (03:00 daily)"
echo -e "   Update KonTHR: pct exec ${CTID} -- konthr-update"
echo -e "${GREEN}======================================================================${NC}"
echo ""
