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

## Share a terminal in a browser

`grip ssh` runs a PTY on your Mac or Linux machine and shares it through your
Grip edge. The agent connects outbound, so the machine running the terminal
does not need an inbound SSH port. A participant uses a browser; they do not
need Cargo or a local Grip installation.

First, log in with a token for the edge you want to use:

```sh
grip login --token <GRIP_TOKEN>
```

Then start a share:

```sh
grip ssh --cwd ./my-project --approve
```

The command prints and copies a one-time invite URL, displays a QR code, and
keeps the local session open. Send that URL to one participant. To invite
another person while the share is running, mint a fresh one-time link:

```sh
grip ssh invite <SHARE_ID>
```

`grip ssh invite` copies and displays a new URL/QR for the same share. Grip
keeps the end-to-end key in a mode-`0600` file under `~/.grip/ssh-shares` only
while the owner process is running, then removes it. Each invite can be
redeemed once; a browser refresh uses that participant's session cookie.
Reopen the same invite in the same browser to rejoin that participant session
until the share expires. For a different browser or person, mint another
invite.
All invitees join the same PTY: one participant can drive it at a time and
other participants watch. With
`--approve`, press `y` in the owner terminal to admit a participant or `n` to
decline. Without `--approve`, anyone with the URL can join until it expires.
The browser page explains that the owner can watch terminal output and visible
command echo. Password prompts that do not echo are not mirrored.

The local terminal is a control dashboard by default. Press `Ctrl+W` to watch
the PTY output locally, or `Ctrl+G` to take control; the browser shows a
takeover notice. You can type directly in the browser terminal while the owner
is watching.
Press `Ctrl+K` or `q` to end the share and terminate the local PTY process
group. `Ctrl+C` also ends the share while the owner is in watch mode.
Typing `exit` ends the current terminal target but keeps the share open. The
browser shows **Rejoin terminal** to start a fresh target; the owner can also
press `Ctrl+R`. This applies to the local shell, `--ssh`, and `--docker`.
If all browser participants disconnect, the local terminal stays available for
15 minutes for reconnection. Shares expire after one hour by default.

Useful variants:

```sh
grip ssh                                  # Share your default shell
grip ssh list                            # List your active SSH shares/agents
grip ssh sessions <SHARE_ID>             # List participant connection states
grip ssh invite <SHARE_ID>                # Mint a one-time link for another participant
grip ssh stop <SHARE_ID>                 # Revoke a share and its browser links
grip ssh --cwd ./my-project               # Start in a local directory
grip ssh --docker dev-container           # Share a shell inside a container
grip ssh --ssh user@staging-box           # Bridge your OpenSSH client
grip ssh --readonly                       # Browser viewers cannot type
grip ssh --approve --ttl-secs 1800        # Approve viewers; expire in 30 min
```

`--docker` requires Docker and a running container. `--ssh` uses the local
OpenSSH client, config, and keys; Grip does not collect or store SSH
credentials. OpenSSH may prompt for a password or key passphrase in the
terminal. The default PTY and browser terminal are currently supported on
macOS and Linux; Windows PTY support is planned for a later release. The
participant gets a shell with the permissions of the selected target, so only
share with people you trust. Use `--docker` to keep the shared shell inside a
container. For all options, run `grip ssh --help`.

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
- Browser terminal sharing (`grip ssh`) is implemented for macOS and Linux but
  still needs end-to-end and soak testing before production use. See
  [`todo/ssh-browser-terminal.md`](todo/ssh-browser-terminal.md) for known
  follow-up work and security boundaries.

For architecture, API contracts, and operations notes, see [`docs/`](docs/).
