#!/usr/bin/env bash
set -euo pipefail

REPO="${HOGNET_REPO:-vivatfreedom/hognet}"
VERSION="${HOGNET_VERSION:-latest}"
DOWNLOAD_URL="${HOGNET_DOWNLOAD_URL:-}"
PUBLIC_ENDPOINT="${HOGNET_PUBLIC_ENDPOINT:-}"
LISTEN="${HOGNET_LISTEN:-127.0.0.1:8984}"
SERVICE_NAME="${HOGNET_SERVICE_NAME:-hognet-node}"
RUN_USER="${HOGNET_USER:-hognet-node}"
RUN_GROUP="${HOGNET_GROUP:-hognet-node}"
INSTALL_PREFIX="${HOGNET_INSTALL_PREFIX:-/opt/hognet}"
CONFIG_DIR="${HOGNET_CONFIG_DIR:-/etc/hognet-node}"
DATA_DIR="${HOGNET_DATA_DIR:-/var/lib/hognet-node}"
LOCAL_BINARY=""
FORCE_CONFIG=0
START_SERVICE=1
ALLOW_HTTP_ENDPOINT=0

usage() {
  cat <<USAGE
Usage:
  sudo $0 --endpoint https://node.example.com [options]

Install or update the HOGNET network node Linux systemd service.

Options:
  --endpoint URL       Public endpoint advertised to clients. Required unless
                       HOGNET_PUBLIC_ENDPOINT is set. Use the HTTPS URL served
                       by your reverse proxy.
  --listen ADDR        Local node bind address. Default: 127.0.0.1:8984
  --version VERSION    GitHub release tag to install. Default: latest
  --repo OWNER/REPO    GitHub repository for release assets. Default: vivatfreedom/hognet
  --download-url URL   Explicit relay tarball URL.
  --binary PATH        Install an already-built hognet-relay binary instead of
                       downloading a release asset.
  --force-config       Rewrite config.json, backing up the old file first.
  --no-start           Install files and systemd unit but do not start service.
  --allow-http         Allow a public http:// endpoint. Intended only for labs.
  -h, --help           Show this help.

Environment variables mirror the long options:
  HOGNET_PUBLIC_ENDPOINT, HOGNET_LISTEN, HOGNET_VERSION, HOGNET_REPO,
  HOGNET_DOWNLOAD_URL, HOGNET_SERVICE_NAME, HOGNET_USER, HOGNET_GROUP,
  HOGNET_INSTALL_PREFIX, HOGNET_CONFIG_DIR, HOGNET_DATA_DIR.
USAGE
}

log() {
  printf '==> %s\n' "$*"
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

absolute_path() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s\n' "$PWD/$1" ;;
  esac
}

require_command() {
  command -v "$1" >/dev/null 2>&1 || die "required command not found: $1"
}

reject_json_unsafe() {
  local name="$1"
  local value="$2"

  if printf '%s' "$value" | LC_ALL=C grep -q '[\\"]'; then
    die "$name must not contain backslashes or double quotes"
  fi
  if printf '%s' "$value" | LC_ALL=C grep -q '[[:cntrl:]]'; then
    die "$name must not contain control characters"
  fi
}

reject_systemd_unsafe() {
  local name="$1"
  local value="$2"

  case "$value" in
    *[[:space:]]*) die "$name must not contain whitespace" ;;
  esac
}

asset_name_for_platform() {
  local system="$1"
  local machine="$2"

  case "$system:$machine" in
    Linux:x86_64 | Linux:amd64)
      printf '%s\n' "hognet-relay-x86_64-unknown-linux-musl.tar.gz"
      ;;
    Linux:aarch64 | Linux:arm64)
      printf '%s\n' "hognet-relay-aarch64-unknown-linux-musl.tar.gz"
      ;;
    *)
      printf 'unsupported platform: %s:%s. Supported platforms: Linux x86_64, Linux arm64/aarch64\n' \
        "$system" "$machine" >&2
      return 1
      ;;
  esac
}

parse_args() {
  while (($#)); do
    case "$1" in
      --endpoint)
        [[ $# -ge 2 ]] || die "--endpoint requires a URL"
        PUBLIC_ENDPOINT="$2"
        shift 2
        ;;
      --listen)
        [[ $# -ge 2 ]] || die "--listen requires an address"
        LISTEN="$2"
        shift 2
        ;;
      --version)
        [[ $# -ge 2 ]] || die "--version requires a release tag"
        VERSION="$2"
        shift 2
        ;;
      --repo)
        [[ $# -ge 2 ]] || die "--repo requires OWNER/REPO"
        REPO="$2"
        shift 2
        ;;
      --download-url)
        [[ $# -ge 2 ]] || die "--download-url requires a URL"
        DOWNLOAD_URL="$2"
        shift 2
        ;;
      --binary)
        [[ $# -ge 2 ]] || die "--binary requires a path"
        LOCAL_BINARY="$(absolute_path "$2")"
        shift 2
        ;;
      --force-config)
        FORCE_CONFIG=1
        shift
        ;;
      --no-start)
        START_SERVICE=0
        shift
        ;;
      --allow-http)
        ALLOW_HTTP_ENDPOINT=1
        shift
        ;;
      -h | --help)
        usage
        exit 0
        ;;
      *)
        die "unknown option: $1"
        ;;
    esac
  done
}

initialize_paths() {
  PUBLIC_ENDPOINT="${PUBLIC_ENDPOINT%/}"
  BIN_DIR="$INSTALL_PREFIX/bin"
  BINARY_PATH="$BIN_DIR/hognet-relay"
  CONFIG_FILE="$CONFIG_DIR/config.json"
  ENV_FILE="$CONFIG_DIR/env"
  UNIT_FILE="/etc/systemd/system/$SERVICE_NAME.service"
  DATABASE_PATH="$DATA_DIR/hognet-relay.sqlite3"
  ASSET_NAME="$(asset_name_for_platform "$(uname -s)" "$(uname -m)")"
}

validate_inputs() {
  if [[ "$(id -u)" -ne 0 ]]; then
    die "run this installer as root, for example: sudo $0 --endpoint https://node.example.com"
  fi

  [[ -n "$PUBLIC_ENDPOINT" ]] || die "--endpoint is required"
  case "$PUBLIC_ENDPOINT" in
    https://*) ;;
    http://*)
      [[ "$ALLOW_HTTP_ENDPOINT" -eq 1 ]] ||
        die "public endpoints must use HTTPS; pass --allow-http only for lab deployments"
      ;;
    *) die "--endpoint must start with https://" ;;
  esac

  case "$LISTEN" in
    *:*) ;;
    *) die "--listen must be an address with a port, for example 127.0.0.1:8984" ;;
  esac

  reject_json_unsafe "public endpoint" "$PUBLIC_ENDPOINT"
  reject_json_unsafe "listen address" "$LISTEN"
  reject_json_unsafe "database path" "$DATABASE_PATH"
  reject_systemd_unsafe "service name" "$SERVICE_NAME"
  reject_systemd_unsafe "run user" "$RUN_USER"
  reject_systemd_unsafe "run group" "$RUN_GROUP"
  reject_systemd_unsafe "binary path" "$BINARY_PATH"
  reject_systemd_unsafe "config path" "$CONFIG_FILE"
  reject_systemd_unsafe "data directory" "$DATA_DIR"

  require_command install
  require_command systemctl

  if [[ -n "$LOCAL_BINARY" ]]; then
    [[ -x "$LOCAL_BINARY" ]] || die "--binary must point to an executable hognet-relay binary"
  else
    require_command curl
    require_command tar
  fi
}

ensure_user() {
  if ! getent group "$RUN_GROUP" >/dev/null; then
    log "Creating group $RUN_GROUP"
    groupadd --system "$RUN_GROUP"
  fi

  if ! id -u "$RUN_USER" >/dev/null 2>&1; then
    log "Creating user $RUN_USER"
    useradd \
      --system \
      --gid "$RUN_GROUP" \
      --home "$DATA_DIR" \
      --create-home \
      --shell /usr/sbin/nologin \
      "$RUN_USER"
  fi
}

install_directories() {
  log "Creating install directories"
  install -d -o root -g root -m 0755 "$INSTALL_PREFIX"
  install -d -o root -g root -m 0755 "$BIN_DIR"
  install -d -o root -g "$RUN_GROUP" -m 0750 "$CONFIG_DIR"
  install -d -o "$RUN_USER" -g "$RUN_GROUP" -m 0750 "$DATA_DIR"
}

release_url() {
  if [[ -n "$DOWNLOAD_URL" ]]; then
    printf '%s\n' "$DOWNLOAD_URL"
  elif [[ "$VERSION" == "latest" ]]; then
    printf 'https://github.com/%s/releases/latest/download/%s\n' "$REPO" "$ASSET_NAME"
  else
    printf 'https://github.com/%s/releases/download/%s/%s\n' "$REPO" "$VERSION" "$ASSET_NAME"
  fi
}

install_binary() {
  if [[ -n "$LOCAL_BINARY" ]]; then
    log "Installing local binary $LOCAL_BINARY"
    install -o root -g root -m 0755 "$LOCAL_BINARY" "$BINARY_PATH"
    return
  fi

  local url
  url="$(release_url)"
  local tmpdir
  tmpdir="$(mktemp -d)"
  trap 'rm -rf "$tmpdir"' EXIT

  log "Downloading $url"
  curl -fL "$url" -o "$tmpdir/$ASSET_NAME"

  log "Extracting relay binary"
  tar -xzf "$tmpdir/$ASSET_NAME" -C "$tmpdir"
  local extracted_binary
  extracted_binary="$(find "$tmpdir" -type f -name hognet-relay | head -n 1)"
  [[ -n "$extracted_binary" ]] || die "hognet-relay binary was not found in $ASSET_NAME"

  install -o root -g root -m 0755 "$extracted_binary" "$BINARY_PATH"
}

write_config() {
  if [[ -f "$CONFIG_FILE" && "$FORCE_CONFIG" -eq 0 ]]; then
    log "Keeping existing config $CONFIG_FILE"
    chown root:"$RUN_GROUP" "$CONFIG_FILE"
    chmod 0640 "$CONFIG_FILE"
    return
  fi

  if [[ -f "$CONFIG_FILE" ]]; then
    local backup="$CONFIG_FILE.$(date -u +%Y%m%d%H%M%S).bak"
    log "Backing up existing config to $backup"
    cp -a "$CONFIG_FILE" "$backup"
  fi

  log "Writing config $CONFIG_FILE"
  local tmp_config
  tmp_config="$(mktemp)"
  cat >"$tmp_config" <<EOF
{
  "listen": "$LISTEN",
  "public_endpoints": [
    "$PUBLIC_ENDPOINT"
  ],
  "storage": {
    "database_path": "$DATABASE_PATH"
  },
  "limits": {
    "descriptor_ttl_days": 30,
    "message_ttl_hours": 168,
    "auth_max_ttl_seconds": 120,
    "max_body_bytes": 262144,
    "max_blob_bytes": 104857600,
    "blob_chunk_bytes": 1048576,
    "blob_upload_ttl_seconds": 86400,
    "blob_ttl_seconds": 2592000,
    "max_fetch_messages": 500,
    "max_mailbox_messages": 10000,
    "cleanup_interval_seconds": 300,
    "rate_limit_per_minute": 0
  },
  "logs": {
    "level": "info",
    "format": "text"
  },
  "call_relay": {
    "enabled": false
  }
}
EOF
  install -o root -g "$RUN_GROUP" -m 0640 "$tmp_config" "$CONFIG_FILE"
  rm -f "$tmp_config"

  if [[ ! -f "$ENV_FILE" ]]; then
    log "Writing environment file $ENV_FILE"
    install -o root -g "$RUN_GROUP" -m 0640 /dev/null "$ENV_FILE"
  fi
}

write_systemd_unit() {
  log "Writing systemd unit $UNIT_FILE"
  cat >"$UNIT_FILE" <<EOF
[Unit]
Description=HOGNET Network Node
Documentation=https://github.com/$REPO
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$RUN_USER
Group=$RUN_GROUP
WorkingDirectory=$DATA_DIR
EnvironmentFile=-$ENV_FILE
ExecStart=$BINARY_PATH --config $CONFIG_FILE
Restart=always
RestartSec=3

NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=$DATA_DIR

[Install]
WantedBy=multi-user.target
EOF
  chmod 0644 "$UNIT_FILE"
}

start_service() {
  log "Reloading systemd"
  systemctl daemon-reload

  if [[ "$START_SERVICE" -eq 1 ]]; then
    log "Enabling and starting $SERVICE_NAME"
    systemctl enable --now "$SERVICE_NAME"
    if ! systemctl is-active --quiet "$SERVICE_NAME"; then
      systemctl status --no-pager "$SERVICE_NAME" || true
      die "$SERVICE_NAME did not become active"
    fi
  else
    log "Skipping service start because --no-start was passed"
  fi
}

print_summary() {
  cat <<INFO

HOGNET network node installed.

Service:         $SERVICE_NAME
Binary:          $BINARY_PATH
Release asset:   $ASSET_NAME
Config:          $CONFIG_FILE
Data directory:  $DATA_DIR
Local listen:    http://$LISTEN
Public endpoint: $PUBLIC_ENDPOINT

Useful commands:
  sudo systemctl status $SERVICE_NAME
  sudo journalctl -u $SERVICE_NAME -f
  curl -fsS http://$LISTEN/health
  curl -fsS $PUBLIC_ENDPOINT/health
  curl -fsS $PUBLIC_ENDPOINT/node-descriptor

Reverse proxy target:
  http://$LISTEN

Call relay / TURN is not enabled by this installer. Open UDP/TCP 3478 and edit
$CONFIG_FILE only if this node should provide WebRTC media fallback.
INFO
}

main() {
  parse_args "$@"
  initialize_paths
  validate_inputs
  ensure_user
  install_directories
  install_binary
  write_config
  write_systemd_unit
  start_service
  print_summary
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
