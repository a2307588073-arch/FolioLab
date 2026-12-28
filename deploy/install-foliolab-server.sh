#!/usr/bin/env bash
# One-command installer for FolioLab Cloud Group Server on Linux (Ubuntu/Debian/Alibaba Cloud Linux)
# Usage:
#   bash install-foliolab-server.sh [PORT] [OPTIONAL_SERVER_KEY]
# Example:
#   bash install-foliolab-server.sh 19876
#   bash install-foliolab-server.sh 19876 my-lab-secret

set -euo pipefail

PORT="${1:-19876}"
SERVER_KEY="${2:-}"
INSTALL_DIR="/opt/foliolab-server"
DATA_DIR="/var/lib/foliolab-server"
REPO_URL="https://github.com/shiscool/FolioLab.git"

echo "==> [1/5] Checking build dependencies..."
if command -v apt-get >/dev/null 2>&1; then
  sudo apt-get update -qq
  sudo apt-get install -y -qq git curl build-essential pkg-config
elif command -v dnf >/dev/null 2>&1; then
  sudo dnf install -y -q git curl gcc make
elif command -v yum >/dev/null 2>&1; then
  sudo yum install -y -q git curl gcc make
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "==> [2/5] Installing Rust toolchain..."
  export RUSTUP_DIST_SERVER="https://rsproxy.cn"
  export RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
  curl --proto '=https' --tlsv1.2 -sSf https://rsproxy.cn/rustup-init.sh | sh -s -- -y
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

# Auto-enable 2G swap on <=2.5GB RAM machines so Rust release build never OOMs
MEM_MB="$(free -m | awk '/^Mem:/{print $2}')"
SWAP_MB="$(free -m | awk '/^Swap:/{print $2}')"
if [ "${MEM_MB:-4096}" -lt 2600 ] && [ "${SWAP_MB:-0}" -lt 512 ] && [ ! -f /swapfile ]; then
  echo "==> Low RAM (${MEM_MB}MB) with no swap; creating 2G /swapfile..."
  sudo fallocate -l 2G /swapfile || sudo dd if=/dev/zero of=/swapfile bs=1M count=2048 status=none
  sudo chmod 600 /swapfile
  sudo mkswap /swapfile >/dev/null
  sudo swapon /swapfile
fi

mkdir -p "$HOME/.cargo"
if [ ! -f "$HOME/.cargo/config.toml" ]; then
  cat > "$HOME/.cargo/config.toml" <<'CARGOCFG'
[source.crates-io]
replace-with = 'rsproxy-sparse'

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"

[net]
git-fetch-with-cli = true
CARGOCFG
fi

echo "==> [3/5] Fetching & building foliolab-server (headless, zero GUI deps)..."
sudo mkdir -p "$INSTALL_DIR" "$DATA_DIR"
sudo chown -R "$USER:$USER" "$INSTALL_DIR" "$DATA_DIR"

if [ -d "$INSTALL_DIR/repo/.git" ]; then
  git -C "$INSTALL_DIR/repo" pull --ff-only
else
  git clone --depth 1 "$REPO_URL" "$INSTALL_DIR/repo"
fi

(
  cd "$INSTALL_DIR/repo/server"
  cargo build --release
  cp target/release/foliolab-server "$INSTALL_DIR/foliolab-server.new"
  chmod +x "$INSTALL_DIR/foliolab-server.new"
  mv -f "$INSTALL_DIR/foliolab-server.new" "$INSTALL_DIR/foliolab-server"
  rm -rf target
)

echo "==> [4/5] Configuring systemd service (foliolab-server)..."
ENV_KEY_LINE=""
if [ -n "$SERVER_KEY" ]; then
  ENV_KEY_LINE="Environment=FOLIOLAB_SERVER_KEY=${SERVER_KEY}"
fi

sudo tee /etc/systemd/system/foliolab-server.service >/dev/null <<EOF
[Unit]
Description=FolioLab Cloud Group Collaboration Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=${USER}
WorkingDirectory=${DATA_DIR}
Environment=FOLIOLAB_BIND=0.0.0.0:${PORT}
Environment=FOLIOLAB_DATA_DIR=${DATA_DIR}
${ENV_KEY_LINE}
ExecStart=${INSTALL_DIR}/foliolab-server
Restart=always
RestartSec=3
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl daemon-reload
sudo systemctl enable --now foliolab-server
sudo systemctl restart foliolab-server

echo "==> [5/5] Done!"
PUBLIC_IP="$(curl -s --max-time 4 https://api.ipify.org || hostname -I | awk '{print $1}')"
echo ""
echo "================================================================"
echo "  FolioLab Cloud Server is running!"
echo "  Address for FolioLab clients:  ${PUBLIC_IP}:${PORT}"
echo "  Health check:                  curl http://127.0.0.1:${PORT}/api/health"
echo "  Data directory:                ${DATA_DIR}"
echo "  Logs:                          journalctl -u foliolab-server -f"
echo ""
echo "  IMPORTANT: Open TCP port ${PORT} in your cloud console Security Group!"
echo "================================================================"
