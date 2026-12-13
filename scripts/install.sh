#!/bin/sh
set -eu

RELEASE_BASE="https://github.com/rpc-ag/grip/releases/latest/download"
OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS/$ARCH" in
  Linux/x86_64|Linux/amd64)
    TARGET="x86_64-unknown-linux-gnu"
    ;;
  Linux/aarch64|Linux/arm64)
    TARGET="aarch64-unknown-linux-gnu"
    ;;
  Darwin/x86_64)
    TARGET="x86_64-apple-darwin"
    ;;
  Darwin/arm64|Darwin/aarch64)
    TARGET="aarch64-apple-darwin"
    ;;
  *)
    echo "Unsupported platform: $OS/$ARCH" >&2
    echo "Windows users can run scripts/install.ps1 from the Grip repository." >&2
    exit 1
    ;;
esac

for command in curl tar awk; do
  if ! command -v "$command" >/dev/null 2>&1; then
    echo "Required command not found: $command" >&2
    exit 1
  fi
done

if command -v sha256sum >/dev/null 2>&1; then
  HASH_COMMAND="sha256sum"
elif command -v shasum >/dev/null 2>&1; then
  HASH_COMMAND="shasum"
else
  echo "Install sha256sum or shasum to verify the downloaded release." >&2
  exit 1
fi

ARCHIVE="grip-$TARGET.tar.gz"
TEMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TEMP_DIR"' EXIT HUP INT TERM

curl -fsSL "$RELEASE_BASE/$ARCHIVE" -o "$TEMP_DIR/$ARCHIVE"
curl -fsSL "$RELEASE_BASE/SHA256SUMS" -o "$TEMP_DIR/SHA256SUMS"

EXPECTED_HASH="$(awk -v archive="$ARCHIVE" '$2 == archive { print $1; exit }' "$TEMP_DIR/SHA256SUMS")"
if [ -z "$EXPECTED_HASH" ]; then
  echo "No checksum found for $ARCHIVE." >&2
  exit 1
fi

if [ "$HASH_COMMAND" = "sha256sum" ]; then
  ACTUAL_HASH="$(sha256sum "$TEMP_DIR/$ARCHIVE" | awk '{ print $1 }')"
else
  ACTUAL_HASH="$(shasum -a 256 "$TEMP_DIR/$ARCHIVE" | awk '{ print $1 }')"
fi

if [ "$EXPECTED_HASH" != "$ACTUAL_HASH" ]; then
  echo "Checksum verification failed for $ARCHIVE." >&2
  exit 1
fi

tar -xzf "$TEMP_DIR/$ARCHIVE" -C "$TEMP_DIR"
INSTALL_DIR="${GRIP_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$INSTALL_DIR"
install -m 0755 "$TEMP_DIR/grip" "$INSTALL_DIR/grip"

echo "Installed Grip to $INSTALL_DIR/grip"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Add $INSTALL_DIR to your PATH to run 'grip'." ;;
esac
