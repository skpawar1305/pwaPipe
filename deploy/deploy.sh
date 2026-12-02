#!/usr/bin/env bash
# Build pwaPipe and deploy it to the VPS behind the Cloudflare tunnel.
#
#   ./deploy/deploy.sh
#
# Layout on the host:
#   /opt/pwapipe/server/server.ts   the Bun server (source, not a bundle)
#   /opt/pwapipe/public/            the built SPA
#
# The tunnel ingress entry and the DNS record are separate, deliberate steps —
# see README "Hosting".
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SSH_KEY="${SSH_KEY:-$HOME/.ssh/id_ed25519}"
SSH_HOST="${SSH_HOST:-135.125.9.81}"
SSH_PORT="${SSH_PORT:-20020}"
SSH_USER="${SSH_USER:-root}"
REMOTE="/opt/pwapipe"

SSH="ssh -p $SSH_PORT -i $SSH_KEY -o BatchMode=yes"
retry() {
	local attempt=1
	until "$@"; do
		if [ "$attempt" -ge 4 ]; then
			echo "✗ gave up after $attempt attempts: $*" >&2
			return 1
		fi
		echo "… retrying ($attempt/4): $*" >&2
		attempt=$((attempt + 1))
		sleep 5
	done
}

echo "=== Building (wasm core + SPA) ==="
(cd "$ROOT" && bun run build)

echo "=== Deploying server source ==="
retry $SSH "$SSH_USER"@"$SSH_HOST" "mkdir -p $REMOTE/server $REMOTE/public"
retry rsync -az --delete -e "ssh -p $SSH_PORT -i $SSH_KEY" \
	"$ROOT/server/" "$SSH_USER"@"$SSH_HOST":"$REMOTE/server/"

echo "=== Deploying SPA ==="
retry rsync -az --delete -e "ssh -p $SSH_PORT -i $SSH_KEY" \
	"$ROOT/web/build/" "$SSH_USER"@"$SSH_HOST":"$REMOTE/public/"

echo "=== Installing unit (only if changed) ==="
if ! $SSH "$SSH_USER"@"$SSH_HOST" "test -f /etc/systemd/system/pwapipe.service" 2>/dev/null; then
	retry scp -P "$SSH_PORT" -i "$SSH_KEY" \
		"$ROOT/deploy/pwapipe.service" "$SSH_USER"@"$SSH_HOST":/etc/systemd/system/pwapipe.service
	retry $SSH "$SSH_USER"@"$SSH_HOST" "systemctl daemon-reload && systemctl enable pwapipe"
fi

echo "=== Restarting ==="
retry $SSH "$SSH_USER"@"$SSH_HOST" "systemctl restart pwapipe && sleep 2 && systemctl is-active pwapipe"

echo "=== Health (on the host) ==="
retry $SSH "$SSH_USER"@"$SSH_HOST" "curl -fsS http://127.0.0.1:3012/api/healthz"

echo "✓ Deployed. Public URL: https://pwapipe.danomesh.com"
