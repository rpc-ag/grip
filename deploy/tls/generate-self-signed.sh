#!/usr/bin/env sh
set -eu

OUT_DIR="${1:-deploy/tls/certs}"
mkdir -p "$OUT_DIR"

openssl req \
  -x509 \
  -newkey rsa:2048 \
  -sha256 \
  -nodes \
  -days 365 \
  -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" \
  -keyout "$OUT_DIR/dev-key.pem" \
  -out "$OUT_DIR/dev-cert.pem"

echo "Generated $OUT_DIR/dev-cert.pem and $OUT_DIR/dev-key.pem"
