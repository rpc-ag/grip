#!/usr/bin/env bash
set -euo pipefail

DEPLOY_SERVER="${DEPLOY_SERVER:-}"
DEPLOY_USER="${DEPLOY_USER:-root}"
DEPLOY_SEED_OWNER_ID="${DEPLOY_SEED_OWNER_ID:-grip-owner}"
DEPLOY_TUNNEL_BASE_DOMAIN="${DEPLOY_TUNNEL_BASE_DOMAIN:-}"
DEPLOY_CONTROL_DOMAIN="${DEPLOY_CONTROL_DOMAIN:-}"
DEPLOY_FORWARD_HOST="${DEPLOY_FORWARD_HOST:-127.0.0.1}"
GRIP_SEED_TOKEN="${GRIP_SEED_TOKEN:-}"
CLOUDFLARE_API_TOKEN="${CLOUDFLARE_API_TOKEN:-}"
DEPLOY_TARGET="${DEPLOY_USER}@${DEPLOY_SERVER}"

if [[ -z "$DEPLOY_SERVER" || -z "$DEPLOY_TUNNEL_BASE_DOMAIN" || -z "$DEPLOY_CONTROL_DOMAIN" ]]; then
  echo "Set DEPLOY_SERVER, DEPLOY_CONTROL_DOMAIN, and DEPLOY_TUNNEL_BASE_DOMAIN in the ignored .env file." >&2
  exit 2
fi
if [[ -z "$CLOUDFLARE_API_TOKEN" || ! "$CLOUDFLARE_API_TOKEN" =~ ^[A-Za-z0-9._-]+$ ]]; then
  echo "Set CLOUDFLARE_API_TOKEN in the ignored .env file (Zone DNS edit permission is required)." >&2
  exit 2
fi

if [[ -z "$GRIP_SEED_TOKEN" || "$GRIP_SEED_TOKEN" == "dev-token" ]]; then
  token_file=".deploy/grip-seed-token"
  mkdir -p .deploy
  chmod 0700 .deploy
  if [[ -s "$token_file" ]]; then
    GRIP_SEED_TOKEN="$(<"$token_file")"
  else
    if ! command -v openssl >/dev/null 2>&1; then
      echo "Install openssl or provide a production GRIP_SEED_TOKEN." >&2
      exit 2
    fi
    openssl rand -hex 32 >"$token_file"
    chmod 0600 "$token_file"
    GRIP_SEED_TOKEN="$(<"$token_file")"
    echo "Generated a production seed token and saved it to $token_file."
  fi
fi
if [[ ${#GRIP_SEED_TOKEN} -lt 32 || ! "$GRIP_SEED_TOKEN" =~ ^[A-Za-z0-9._-]+$ ]]; then
  echo "GRIP_SEED_TOKEN must be at least 32 characters using letters, digits, dots, underscores, or hyphens." >&2
  exit 2
fi
if [[ ! "$DEPLOY_SEED_OWNER_ID" =~ ^[A-Za-z0-9._-]+$ || ! "$DEPLOY_TUNNEL_BASE_DOMAIN" =~ ^[A-Za-z0-9.-]+$ || ! "$DEPLOY_CONTROL_DOMAIN" =~ ^[A-Za-z0-9.-]+$ || ! "$DEPLOY_FORWARD_HOST" =~ ^[A-Za-z0-9.:-]+$ ]]; then
  echo "Deployment owner, domains, or forward host contains unsupported characters." >&2
  exit 2
fi

for command in docker scp ssh; do
  if ! command -v "$command" >/dev/null 2>&1; then
    echo "Required command not found: $command" >&2
    exit 2
  fi
done

if [[ ! -f deploy/systemd/grip-edge.service ]]; then
  echo "Run this script from the Grip repository root." >&2
  exit 2
fi

stage_dir="$(mktemp -d)"
remote_stage="/tmp/grip-deploy-$(date +%s)-$$"
image_tag="grip-edge-deploy:$$"
container_id=""
cleanup() {
  if [[ -n "$container_id" ]]; then
    docker rm -f "$container_id" >/dev/null 2>&1 || true
  fi
  docker image rm "$image_tag" >/dev/null 2>&1 || true
  rm -rf "$stage_dir"
}
trap cleanup EXIT

echo "Building Linux x86_64 grip-edge image..."
docker build --platform linux/amd64 --tag "$image_tag" .
container_id="$(docker create --platform linux/amd64 "$image_tag")"
docker cp "$container_id:/usr/local/bin/grip-edge" "$stage_dir/grip-edge"
docker rm "$container_id" >/dev/null
container_id=""

umask 077
cat >"$stage_dir/grip-edge.env" <<EOF
GRIP_EDGE_LISTEN_ADDR=127.0.0.1:8787
GRIP_SEED_OWNER_ID=$DEPLOY_SEED_OWNER_ID
GRIP_SEED_TOKEN=$GRIP_SEED_TOKEN
GRIP_TUNNEL_FORWARD_HOST=$DEPLOY_FORWARD_HOST
GRIP_TUNNEL_BASE_DOMAIN=$DEPLOY_TUNNEL_BASE_DOMAIN
EOF

cat >"$stage_dir/caddy.env" <<EOF
CLOUDFLARE_API_TOKEN=$CLOUDFLARE_API_TOKEN
EOF

cat >"$stage_dir/Caddyfile" <<EOF
$DEPLOY_CONTROL_DOMAIN, *.$DEPLOY_TUNNEL_BASE_DOMAIN {
    encode zstd gzip

    tls {
        dns cloudflare {env.CLOUDFLARE_API_TOKEN}
    }

    @ssh_websocket path_regexp ssh_websocket ^/v1/ssh-shares/[^/]+/(agent|connect)$

    # WebSocket handshakes require HTTP/1.1 Upgrade. Keep them separate from
    # the h2c upstream used by ordinary API and gRPC requests.
    reverse_proxy @ssh_websocket 127.0.0.1:8787 {
        header_up X-Grip-Original-Host {http.request.host}
    }

    reverse_proxy 127.0.0.1:8787 {
        header_up Host {http.request.host}
        header_up X-Forwarded-Host {http.request.host}
        header_up X-Grip-Original-Host {http.request.host}
        header_up X-Forwarded-Proto {scheme}
        header_up X-Forwarded-For {remote_host}

        transport http {
            versions h2c
        }
    }
}
EOF

echo "Uploading Grip to $DEPLOY_TARGET..."
ssh "$DEPLOY_TARGET" "install -d -m 0700 '$remote_stage'"
scp "$stage_dir/grip-edge" deploy/systemd/grip-edge.service "$DEPLOY_TARGET:$remote_stage/"
scp "$stage_dir/grip-edge.env" "$stage_dir/caddy.env" "$stage_dir/Caddyfile" "$DEPLOY_TARGET:$remote_stage/"

ssh "$DEPLOY_TARGET" "bash -s -- '$remote_stage' '$DEPLOY_CONTROL_DOMAIN'" <<'REMOTE'
set -euo pipefail
remote_stage="$1"
control_domain="$2"

if [ "$(id -u)" -ne 0 ]; then
  echo "Connect as root; this script installs system packages and a systemd service." >&2
  exit 2
fi

if ! command -v apt-get >/dev/null 2>&1; then
  echo "This deployment target requires an Ubuntu/Debian server." >&2
  exit 2
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y ca-certificates curl debian-keyring debian-archive-keyring apt-transport-https gpg

if ! id grip >/dev/null 2>&1; then
  useradd --system --home-dir /var/lib/grip --shell /usr/sbin/nologin grip
fi

install -d -o grip -g grip -m 0750 /var/lib/grip
install -d -o root -g grip -m 0750 /etc/grip
install -m 0755 "$remote_stage/grip-edge" /usr/local/bin/grip-edge
install -o root -g root -m 0644 "$remote_stage/grip-edge.service" /etc/systemd/system/grip-edge.service
install -o grip -g grip -m 0640 "$remote_stage/grip-edge.env" /etc/grip/grip-edge.env

if ! command -v caddy >/dev/null 2>&1; then
  curl -1sLf https://dl.cloudsmith.io/public/caddy/stable/gpg.key \
    | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -1sLf https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt \
    -o /etc/apt/sources.list.d/caddy-stable.list
  chmod o+r /usr/share/keyrings/caddy-stable-archive-keyring.gpg /etc/apt/sources.list.d/caddy-stable.list
  apt-get update
  apt-get install -y caddy
fi

if ! caddy list-modules | grep -qx dns.providers.cloudflare; then
  systemctl stop caddy || true
  caddy add-package github.com/caddy-dns/cloudflare
fi

install -o root -g caddy -m 0640 "$remote_stage/caddy.env" /etc/caddy/caddy.env
install -o root -g root -m 0644 "$remote_stage/Caddyfile" /etc/caddy/Caddyfile
install -d -m 0755 /etc/systemd/system/caddy.service.d
cat >/etc/systemd/system/caddy.service.d/grip.conf <<'EOF'
[Service]
EnvironmentFile=/etc/caddy/caddy.env
EOF
rm -rf "$remote_stage"

systemctl daemon-reload
systemctl enable grip-edge
systemctl restart grip-edge
for attempt in $(seq 1 20); do
  if curl --fail --silent http://127.0.0.1:8787/healthz >/dev/null; then
    break
  fi
  if [ "$attempt" -eq 20 ]; then
    systemctl status grip-edge --no-pager || true
    journalctl -u grip-edge -n 80 --no-pager || true
    exit 1
  fi
  sleep 1
done
systemctl --no-pager --full status grip-edge
echo "grip-edge health check: ok"

set -a
. /etc/caddy/caddy.env
set +a
caddy validate --config /etc/caddy/Caddyfile
systemctl enable caddy
systemctl restart caddy
for attempt in $(seq 1 30); do
  if curl --fail --silent --resolve "$control_domain:443:127.0.0.1" "https://$control_domain/healthz" >/dev/null; then
    break
  fi
  if [ "$attempt" -eq 30 ]; then
    systemctl status caddy --no-pager || true
    journalctl -u caddy -n 80 --no-pager || true
    exit 1
  fi
  sleep 2
done
systemctl --no-pager --full status caddy
echo "Caddy HTTPS health check: ok"
REMOTE

echo "Grip edge and Caddy deployed on $DEPLOY_SERVER."
echo "Control API: https://$DEPLOY_CONTROL_DOMAIN"
echo "Tunnel host pattern: https://<tunnel-id>.$DEPLOY_TUNNEL_BASE_DOMAIN"
