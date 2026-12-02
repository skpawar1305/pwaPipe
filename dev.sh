#!/usr/bin/env bash
# Build everything and serve pwaPipe from one process on http://127.0.0.1:3006
#   ./dev.sh            build wasm + web, then serve
#   ./dev.sh --serve    skip the build, just serve the existing web/build
#
# For hot-reloading UI work run `bun run dev:web` (Vite on :5173, which proxies
# /api to this server) alongside `PORT=3006 bun run serve`.
set -euo pipefail
cd "$(dirname "$0")"

if [ "${1:-}" != "--serve" ]; then
  command -v wasm-pack >/dev/null || { echo "✗ wasm-pack required: cargo install wasm-pack" >&2; exit 1; }
  echo "=== wasm core ==="
  bun run build:wasm
  echo "=== web ==="
  bun run build:web
fi

echo "=== serving ==="
exec bun run server/server.ts
