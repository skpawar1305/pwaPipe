#!/usr/bin/env bash
# Start everything needed for development:
#   pwapipe-proxy  :8081  (InnerTube + media passthrough)
#   vite           :5173  (proxies /api -> :8081, so the app is same-origin)
set -euo pipefail
cd "$(dirname "$0")"

if [ ! -x target/debug/pwapipe-proxy ]; then
  echo "building proxy…"
  cargo build -p pwapipe-proxy
fi

if [ ! -f web/src/lib/wasm/pwaPipe_bg.wasm ]; then
  echo "building wasm core…"
  wasm-pack build core --target web --out-dir ../web/src/lib/wasm --out-name pwaPipe
fi

if [ ! -d web/node_modules ]; then
  echo "installing web deps…"
  (cd web && bun install)
fi

PWAPIPE_PROXY_PORT=8081 ./target/debug/pwapipe-proxy &
PROXY_PID=$!
trap 'kill $PROXY_PID 2>/dev/null || true' EXIT INT TERM

echo "proxy on http://127.0.0.1:8081 — app on http://localhost:5173"
cd web && bun run dev -- --host 127.0.0.1
