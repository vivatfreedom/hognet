#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"

APP_NAME="hognet"
APP_ID="net.hognet.app"
BINARY_NAME="hognet_mobile"
ICON_NAME="hognet"

BUILD_BUNDLE="$REPO_ROOT/apps/mobile/build/linux/x64/release/bundle"
BUILD_SCRIPT="$REPO_ROOT/scripts/build_mobile_desktop_linux.sh"
SOURCE_ICON="$REPO_ROOT/apps/mobile/assets/brand/logo.png"

INSTALL_PREFIX="$HOME/.local/opt/hognet"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
DO_BUILD=1
DO_UNINSTALL=0

usage() {
  cat <<USAGE
Usage: $0 [options]

Build and install/update the hognet Linux desktop bundle for the current user.

Options:
  --no-build        Install the existing release bundle without rebuilding it.
  --prefix PATH    Install bundle to PATH. Default: $HOME/.local/opt/hognet
  --uninstall      Remove the installed bundle, desktop entry, and app icon.
  -h, --help       Show this help.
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

desktop_quote() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  printf '"%s"' "$value"
}

while (($#)); do
  case "$1" in
    --no-build)
      DO_BUILD=0
      shift
      ;;
    --prefix)
      [[ $# -ge 2 ]] || die "--prefix requires a path"
      INSTALL_PREFIX="$(absolute_path "$2")"
      shift 2
      ;;
    --uninstall)
      DO_UNINSTALL=1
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

DESKTOP_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/256x256/apps"
DESKTOP_FILE="$DESKTOP_DIR/hognet.desktop"
ICON_FILE="$ICON_DIR/$ICON_NAME.png"

uninstall_app() {
  log "Removing installed bundle from $INSTALL_PREFIX"
  rm -rf -- "$INSTALL_PREFIX"

  log "Removing desktop entry"
  rm -f -- "$DESKTOP_FILE"

  log "Removing app icon"
  rm -f -- "$ICON_FILE"

  update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
  gtk-update-icon-cache "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true

  log "Uninstalled $APP_NAME"
}

install_app() {
  if [[ "$DO_BUILD" -eq 1 ]]; then
    log "Building Linux release bundle"
    "$BUILD_SCRIPT"
  else
    log "Using existing release bundle"
  fi

  [[ -x "$BUILD_BUNDLE/$BINARY_NAME" ]] ||
    die "release bundle not found; run without --no-build first"

  log "Installing bundle to $INSTALL_PREFIX"
  rm -rf -- "$INSTALL_PREFIX"
  mkdir -p -- "$INSTALL_PREFIX"
  cp -a "$BUILD_BUNDLE/." "$INSTALL_PREFIX/"

  log "Installing app icon"
  install -Dm644 "$SOURCE_ICON" "$ICON_FILE"

  log "Installing desktop entry"
  mkdir -p -- "$DESKTOP_DIR"
  cat >"$DESKTOP_FILE" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=$APP_NAME
Comment=hognet messenger
Exec=$(desktop_quote "$INSTALL_PREFIX/$BINARY_NAME")
Icon=$ICON_NAME
Terminal=false
Categories=Network;InstantMessaging;Chat;
StartupWMClass=$APP_ID
EOF

  chmod 0644 "$DESKTOP_FILE"
  update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1 || true
  gtk-update-icon-cache "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true

  log "Installed $APP_NAME"
  log "Run it from your app menu or: $INSTALL_PREFIX/$BINARY_NAME"
}

if [[ "$DO_UNINSTALL" -eq 1 ]]; then
  uninstall_app
else
  install_app
fi
