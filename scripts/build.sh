#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if ! rustup target list --installed | grep -q '^wasm32-wasip2$'; then
  echo "Installing wasm32-wasip2 target..."
  rustup target add wasm32-wasip2
fi

echo "Building openidea-plugin-sql for wasm32-wasip2..."
cargo build --release --target wasm32-wasip2 -p openidea-plugin-sql

mkdir -p plugins/sql/dist
cp target/wasm32-wasip2/release/openidea_plugin_sql.wasm plugins/sql/dist/plugin.wasm

echo "Built:"
ls -lh plugins/sql/dist/plugin.wasm

if command -v openidea-plugin >/dev/null 2>&1; then
  echo "Validating plugin package with openidea-plugin check..."
  openidea-plugin check plugins/sql
else
  echo "Note: 'openidea-plugin' CLI not found in PATH; skipping 'openidea-plugin check'."
fi
