#!/usr/bin/env bash
set -euo pipefail

# Generate a self-signed TLS cert for local development.
# Idempotent: skips if files exist.

DIR="$(cd "$(dirname "$0")/.." && pwd)"
CERT_DIR="$DIR/dev-certs"
CRT="$CERT_DIR/localhost.crt"
KEY="$CERT_DIR/localhost.key"

mkdir -p "$CERT_DIR"

if [[ -f "$CRT" && -f "$KEY" ]]; then
  echo "dev certs already exist at $CERT_DIR, skipping"
  exit 0
fi

echo "generating self-signed dev cert at $CERT_DIR"

openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout "$KEY" \
  -out "$CRT" \
  -days 365 \
  -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"

chmod 600 "$KEY"
echo "done"
