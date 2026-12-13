# Grip

Grip is an open-source, self-hosted tunneling system. It includes a Rust CLI
(`grip`) and an edge/control-plane service (`grip-edge`).

## Install the CLI

Prebuilt CLI installers are available for macOS and Linux. They download the
latest GitHub release, verify its SHA-256 checksum, and install into your user
bin directory:

```sh
curl -fsSL https://raw.githubusercontent.com/rpc-ag/grip/main/scripts/install.sh | sh
```

On Windows, open PowerShell and run:

```powershell
irm https://raw.githubusercontent.com/rpc-ag/grip/main/scripts/install.ps1 | iex
```

If you already have Rust and Cargo, you can install from source instead:

```sh
cargo install --git https://github.com/rpc-ag/grip grip --bin grip --locked
grip --help
```

## Run a local edge

Docker Compose starts a development edge on `http://localhost:8787`:

```sh
git clone https://github.com/rpc-ag/grip.git
cd grip
cp .env.sample .env
docker compose up --build -d
```

The sample token in `.env.sample` is for local development only. Authenticate
the CLI with the same value, then start a tunnel:

```sh
grip login --token dev-token
grip http 3000
```

The local tunnel hostname uses the `grip.local` base domain. For a full
copy-and-paste local setup and routing check, see
[`docs/quickstart-one-minute.md`](docs/quickstart-one-minute.md).

Stop the local edge with `docker compose down`.

## Self-host a production edge

The deployment target builds a Linux x86_64 binary, installs `grip-edge` as a
systemd service, and configures Caddy for wildcard TLS. It requires Docker,
SSH access to an Ubuntu server, a domain with wildcard DNS, and a Cloudflare
API token with DNS edit permission. Keep deployment values and credentials in
the ignored local `.env` file; never commit them.

See [`docs/production-deployment-guide.md`](docs/production-deployment-guide.md)
for configuration and `make deploy` details.

## Current limitations

- The edge keeps active tunnel state in memory; restarting it clears tunnels.
- Remote client relay forwarding is still under development. The current edge
  forwards to a configured host and port, so a self-hosted edge must be able
  to reach the relay directly. Arbitrary clients behind NAT are not supported
  by the current transport path.
- gRPC calls are proxied over HTTP/2 cleartext (`h2c`) to the configured local
  upstream, including response trailers. The local gRPC server must accept
  `h2c`; gRPC-Web and TLS from edge to upstream are not supported yet. See
  [`docs/grpc-support.md`](docs/grpc-support.md) for proxy and Cloudflare
  settings.
- TCP tunnel lifecycle commands exist, but edge forwarding currently supports
  HTTP and gRPC only.

For architecture, API contracts, and operations notes, see [`docs/`](docs/).
