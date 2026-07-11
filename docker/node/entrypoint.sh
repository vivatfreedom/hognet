#!/usr/bin/env bash
set -euo pipefail

CONFIG_FILE="${HOGNET_CONFIG_FILE:-/etc/hognet-node/config.json}"
PUBLIC_ENDPOINT="${HOGNET_PUBLIC_ENDPOINT:-}"
LISTEN="${HOGNET_LISTEN:-0.0.0.0:8984}"
DATABASE_PATH="${HOGNET_DATABASE_PATH:-/data/hognet-relay.sqlite3}"
LOG_LEVEL="${HOGNET_LOG_LEVEL:-info}"
LOG_FORMAT="${HOGNET_LOG_FORMAT:-text}"
RATE_LIMIT_PER_MINUTE="${HOGNET_RATE_LIMIT_PER_MINUTE:-0}"
ALLOW_HTTP_ENDPOINT="${HOGNET_ALLOW_HTTP_ENDPOINT:-0}"

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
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

write_config_if_missing() {
  if [[ -f "$CONFIG_FILE" ]]; then
    return
  fi

  [[ -n "$PUBLIC_ENDPOINT" ]] || die "HOGNET_PUBLIC_ENDPOINT is required when config is not mounted"
  PUBLIC_ENDPOINT="${PUBLIC_ENDPOINT%/}"
  case "$PUBLIC_ENDPOINT" in
    https://*) ;;
    http://*)
      [[ "$ALLOW_HTTP_ENDPOINT" == "1" ]] ||
        die "HOGNET_PUBLIC_ENDPOINT must use https:// unless HOGNET_ALLOW_HTTP_ENDPOINT=1"
      ;;
    *) die "HOGNET_PUBLIC_ENDPOINT must start with https://" ;;
  esac

  case "$LISTEN" in
    *:*) ;;
    *) die "HOGNET_LISTEN must include a port, for example 0.0.0.0:8984" ;;
  esac

  case "$LOG_FORMAT" in
    text | json) ;;
    *) die "HOGNET_LOG_FORMAT must be text or json" ;;
  esac

  reject_json_unsafe "public endpoint" "$PUBLIC_ENDPOINT"
  reject_json_unsafe "listen address" "$LISTEN"
  reject_json_unsafe "database path" "$DATABASE_PATH"
  reject_json_unsafe "log level" "$LOG_LEVEL"
  reject_json_unsafe "log format" "$LOG_FORMAT"
  reject_json_unsafe "rate limit" "$RATE_LIMIT_PER_MINUTE"

  mkdir -p "$(dirname "$CONFIG_FILE")" "$(dirname "$DATABASE_PATH")"

  cat >"$CONFIG_FILE" <<EOF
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
    "rate_limit_per_minute": $RATE_LIMIT_PER_MINUTE
  },
  "logs": {
    "level": "$LOG_LEVEL",
    "format": "$LOG_FORMAT"
  },
  "call_relay": {
    "enabled": false
  }
}
EOF
}

write_config_if_missing
exec "$@"
