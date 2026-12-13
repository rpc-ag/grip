# Grip SSH: Browser Terminal Sharing Plan

**Status:** Implementation in progress. The Rust CLI, in-memory edge broker,
and browser terminal are implemented in the current working tree. The checklist
at the end distinguishes implemented behavior from release hardening that is
still outstanding.

## Product goal

An owner starts `grip ssh` on their local machine and gets a shareable browser
endpoint. A participant opens it and uses an interactive terminal against the
owner's local environment. The owner can watch the live session and see
commands as they appear in the terminal.

The local machine makes an authenticated outbound connection to Grip, so the
owner does not open an inbound SSH port or expose their machine directly to the
internet.

## Recommended v1 choices

- Start with a Grip-managed PTY under the current local user on macOS and
  Linux. Do not require the owner to install or enable an SSH server.
- Keep the product command named `grip ssh`; provide an optional
  `--ssh user@host` mode to bridge the owner's existing OpenSSH client/config
  to a local or internal SSH target.
- Add `--cwd <path>` and `--docker <container>` so an owner can start in a
  project directory or inside a container instead of sharing their full host
  shell.
- Make `--readonly` available for participants who should watch but not type.
- Make owner observation explicit before a participant joins. The owner gets a
  live read-only mirror by default and can take control only with a visible
  hand-off notice to the participant.
- Show echoed commands and terminal output. Do not capture raw keystrokes or
  no-echo input by default. Exact shell command auditing is a separate,
  shell-specific feature.
- Keep terminal content only in a volatile local ring buffer. Do not persist
  transcripts at the edge in v1.
- Support macOS and Linux first; add Windows/ConPTY in v1.1.

## End-user flow

### Owner

1. Run `grip ssh [--cwd ./project] [--docker <container>] [--ssh user@host]`.
2. Grip checks the target, starts the local agent/PTY, creates an expiring
   share at `https://<share-id>.rpc.ag/`, copies the URL to the clipboard,
   prints a QR code, and shows a countdown.
3. The local owner CLI becomes a session dashboard with participant count,
   latency, connection state, `[W]atch`, `[T]ake control`, and `[K]ill` actions.
4. Optionally use `--approve` so every participant waits in a lobby until the
   owner accepts the request.
5. Stop or revoke the share at any time. Revocation closes browser streams and
   kills the local child process group.

### Participant

1. Open the HTTPS share URL in a browser.
2. See the owner's live-watch disclosure and the session's access mode.
3. Authenticate through the short-lived join capability or wait for owner
   approval.
4. Use a browser terminal. The owner sees the same rendered terminal output.
5. If the browser refreshes or closes, the participant can reconnect during a
   short detach grace period without killing a build or shell process.

### Owner watcher

- The owner can watch in the local CLI without opening a browser.
- A read-only browser watcher can also join from another device.
- Watchers render the participant's current terminal grid; they never resize
  the shared PTY.
- The owner can take control, visibly hand control back, or terminate the
  session.

## Local target modes

### Default: managed PTY

The local agent starts the owner's default login shell (`$SHELL -l`) in a
fresh PTY under the owner's current OS account. This makes `sshd` unnecessary
and gives the agent a clean place to mirror terminal output locally.

Because this is the owner's account, the terminal has that account's
permissions. On startup, print a warning similar to:

> Participant has user-level shell access. Use `--docker` or `--readonly` to
> restrict access.

### `--cwd <path>`

Resolve the path on the owner machine, require it to exist and be a directory,
and set it as the PTY working directory. Never interpret the path on the edge.

### `--docker <container>`

Open a PTY in a selected container. Validate the container identifier and pass
arguments without shell interpolation. The owner must explicitly choose the
container; do not share the host by default when this flag is used.

### `--ssh user@host`

Use the owner's local OpenSSH client and configuration to connect to a local
or reachable internal host. The local agent owns the SSH client process and
bridges its PTY through the session. Private keys and SSH config stay on the
owner machine. This is a second target mode; the v1 managed PTY should not
depend on it.

## Browser and agent architecture

The browser cannot open a raw TCP SSH socket. Use WSS for the browser terminal
and an authenticated outbound session channel from the local agent. The edge
authorizes and routes frames; the local agent owns the PTY/SSH process.

```mermaid
flowchart LR
  O[Owner CLI and local agent] -->|outbound authenticated channel| E[Edge session broker]
  P[Participant browser terminal] <-->|WSS input/output| E
  W[Owner read-only browser watcher] <-->|WSS observer stream| E
  E <-->|encrypted terminal frames| O
  O --> T[Local PTY, Docker PTY, or SSH client]
```

The owner CLI locally renders the same PTY stream, so the sharer can watch
without depending on the browser watcher. The edge tracks session metadata and
routes data; it should not receive plaintext terminal content in the E2EE
mode.

## Session persistence across refreshes

Closing or refreshing a browser tab closes that WSS connection only. It must
not terminate the local PTY immediately.

- Keep a disconnected session detached on the owner agent for a configurable
  grace period; start with 10–15 minutes, capped by the overall share TTL.
- Keep a 64–256 KB volatile ring buffer of recent PTY output on the owner's
  machine. On reconnect, replay it before live output so the prompt and recent
  scrollback restore.
- Keep no terminal transcript in edge storage. The local ring buffer is erased
  on expiry, revoke, owner exit, or agent shutdown.
- Exchange the one-time join capability for a share-scoped
  `HttpOnly; Secure; SameSite=Strict` cookie on first visit. The cookie
  authenticates refreshes without reusing the one-time token.
- Store the E2EE key in the browser tab's `sessionStorage` after reading it
  from the URL fragment, then remove the fragment from the visible address.
  A refresh in that tab retains the key; the fragment is never sent in HTTP
  requests.

## End-to-end encryption and URL handling

For hosted Edge operation, use a random 256-bit session key generated locally
by `grip ssh` and placed in a URL fragment (for example `#k=<base64url-key>`).
The URL fragment is not sent to the server. The browser uses Web Crypto
AES-GCM to encrypt/decrypt binary terminal frames; the edge routes opaque
ciphertext.

Requirements:

- Derive independent directional keys/nonces or use unique monotonic sequence
  numbers to prevent AES-GCM nonce reuse.
- Authenticate frame type, session ID, direction, and sequence as additional
  authenticated data; reject replays and out-of-order frames.
- The edge stores only the one-time join capability hash, cookie/session
  metadata, owner/participant identities, expiry, and routing state.
- The browser client must not send the fragment to analytics, referrer
  headers, logs, or third-party assets. Apply `Referrer-Policy: no-referrer`,
  avoid third-party scripts, and strip the fragment after storing it for the
  tab session.
- A WebCrypto key in a fragment is not meaningful E2EE if the edge can serve
  modified JavaScript that steals it. To claim protection from a malicious
  edge operator, serve a verifiable client bundle (signed/pinned release or an
  independently hosted client) and document that trust boundary.
- Local PTY data remains plaintext to the owner agent so it can render the
  owner's CLI watcher and manage the child process. The edge never needs that
  plaintext.

## Owner-visible commands and privacy

The watcher mirrors terminal output and visible terminal echo. It does not
record raw keystrokes, hidden input, passwords, or shell secrets by default.
Terminal editing, paste, shell history, scripts, and no-echo prompts mean a
rendered PTY transcript is not a guaranteed exact command-execution audit.

If exact command auditing is later required, add shell-specific hooks or a
restricted command wrapper as an explicit opt-in. Define which shells are
supported, how secrets are redacted, where logs live, retention, and deletion
before enabling it. The edge cannot create an exact audit from encrypted
terminal frames alone.

## Multi-viewer terminal behavior

- Exactly one participant is the active driver by default; additional
  participants and the owner watcher are read-only.
- Only the active driver controls the PTY size. Their browser sends a resize
  frame; the local agent applies `TIOCSWINSZ` and sends `SIGWINCH` on Unix.
- Watchers render the driver's exact columns/rows in a centered, fixed grid.
  They do not send their local terminal dimensions to the PTY.
- The owner can take control with a deliberate hotkey/action. A visible banner
  announces takeover to the participant; handing control back is also visible.
- Resize control follows the active driver when ownership changes.
- The owner's CLI watcher shows participant count, session latency, current
  driver, expiry, and `Take control`/`Kill` actions.

## Binary stream protocol and flow control

Use WSS for browser links and a session channel from the local agent. Terminal
frames are binary and bounded; control events have a versioned schema.

Suggested one-byte frame types before the encrypted payload:

| Byte | Meaning |
|---|---|
| `0x01` | Terminal data; direction is determined by sender |
| `0x02` | Resize: uint16 columns, uint16 rows; active driver only |
| `0x03` | Control/state: join/leave, driver change, expiry, approval |
| `0x04` | Ping/pong for liveness and RTT |
| `0x05` | Flow-control credit/ack |

In E2EE mode, terminal and resize frames are encrypted; routing/control
metadata visible to the edge is minimized. Authenticate frame headers so a
relay cannot change a resize or reorder terminal bytes unnoticed.

Implement a credit-based window rather than unbounded buffering. Start with
256 KB of outstanding data per receiver and an acknowledgement each 64 KB.
When a browser falls behind, pause PTY reads so the OS PTY buffer applies
backpressure. If buffers reach a hard cap, detach/close the slow observer with
a recoverable state message instead of accumulating memory or truncating the
participant stream.

## UX details

- Copy the share URL to the clipboard (`pbcopy`, `xclip`/`wl-copy`, or
  `clip.exe`); print a terminal QR code and show the expiry countdown.
- Use xterm.js with resize and web-link support; load WebGL only when available
  and retain a canvas fallback.
- Support platform clipboard shortcuts and paste confirmation for large or
  multiline text. OSC 52 clipboard forwarding is opt-in and visibly permissioned.
- Keep the share URL token out of shell history; print it once and avoid
  logging it.
- `--approve` places new viewers in a lobby and prompts the owner with
  participant metadata. Keep full IP/User-Agent visibility optional because
  browser/proxy metadata can be privacy-sensitive.
- A `--readonly` share disables participant input and does not grant PTY
  control, while owner watch remains available.

## Panic control and cleanup

- The owner's local CLI has a dedicated kill chord that cannot be sent to the
  participant's shell accidentally. `Ctrl+G` may open controls; `K` confirms
  immediate kill, and the UI provides an equivalent button.
- Kill invalidates the share capability and all cookies, closes agent/browser
  channels, sends `SIGTERM` to the PTY process group, then escalates to
  `SIGKILL` after a short bounded grace period.
- `Ctrl+C` typed by the active participant remains a normal terminal signal;
  it must not be confused with the owner's local kill chord.
- Also kill on share expiry or explicit owner revoke. Browser disconnect alone
  starts the detach grace period instead.

## API and state model

Add SSH shares as a distinct resource instead of adding `SSH` to the existing
HTTP/TCP destination-port proxy enum.

Candidate operations (names are not final):

- `POST /v1/ssh-shares` — create share, access policy, expiry, and target mode.
- `GET /v1/ssh-shares` — list owner shares and participant metadata.
- Agent upgrade/session endpoint — authenticate and attach the local agent.
- Join endpoint — atomically exchange a one-time capability for a scoped
  participant cookie.
- Watch endpoint — allow the owner and permitted observers to attach read-only.
- `DELETE /v1/ssh-shares/:id` — revoke all grants and terminate active streams.

Model owner, agent, participants, watcher, active driver, TTL, detach deadline,
and lifecycle explicitly. Keep transient PTY bytes local; persist only bounded
share metadata if persistence is needed.

## Milestones

1. **Freeze product decisions and threat model:** choose local PTY/SSH target
   semantics, auth flow, owner controls, command visibility, and E2EE trust
   boundary.
2. **Session/control contracts:** define capability hashing, single-use
   exchange, cookies, agent identity, lifecycle, revocation, binary frames,
   limits, and error codes.
3. **Unix local agent:** implement PTY launch, `--cwd`, `--docker`, `--ssh`,
   outbound reconnect, detached TTL, local ring buffer/replay, resize, and
   process-group cleanup.
4. **Edge broker:** route browser and agent streams, enforce auth/expiry,
   backpressure, active-driver arbitration, observer fan-out, and data-plane
   encryption relay.
5. **Browser/owner UX:** terminal UI, owner CLI watcher, optional browser
   watcher, lobby/approval, clipboard, QR, expiry, takeover, and kill controls.
6. **Windows v1.1:** implement ConPTY and PowerShell support after Unix v1
   stabilizes.
7. **Hardening/release:** threat-model review, chaos/soak coverage, bounded
   memory tests, audit docs, self-host installation, and platform release assets.

## Acceptance criteria

- `grip ssh` starts with an actionable warning and produces a URL only after
  agent registration succeeds.
- A browser participant can use the local environment with no inbound port
  open; the local agent is the only bridge to the host target.
- Owner CLI and optional browser watcher show the same live session; the owner
  cannot inject input without an explicit, visible takeover.
- Browser refresh restores the PTY within the detach grace period, including
  recent scrollback from the local ring buffer, while expired/revoked sessions
  cannot reconnect.
- Shared pages disclose observation, access mode, expiry, and the current
  active driver.
- No raw keystrokes, no-echo secrets, or transcript are sent to persistent edge
  storage by default.
- A viewer cannot access another share, replay a consumed token, exceed the
  session limits, or force unbounded memory growth with a slow connection.
- Kill/revoke closes the process group and invalidates all edge capabilities.
- Tests cover join, reconnect/replay, concurrent watcher, resize arbitration,
  takeover, read-only mode, approval, expiry, revoke, backpressure, hidden
  input, E2EE tampering/replay rejection, and process cleanup.

## Open questions

Product choices are set for v1: PTY-first on Unix, optional OpenSSH bridge,
one-time join capability exchanged for a scoped cookie, opt-in owner approval,
one active participant driver, 60-minute default share TTL, and 15-minute
disconnect grace. Exact command auditing remains out of scope; the live
terminal mirror is the visibility mechanism.

## Implementation status

Implemented in the current working tree:

- `grip ssh` supports local PTY, `--cwd`, `--docker`, `--ssh`, `--readonly`,
  `--approve`, and bounded TTL options.
- Agent and participant APIs use outbound WSS, one-use join tokens, scoped
  HttpOnly cookies, approval, revocation, and in-memory routing.
- Browser and agent terminal frames use AES-GCM with directional sequence
  numbers. The browser strips the fragment, stores the key and counters in
  `sessionStorage`, and share pages set `Referrer-Policy: no-referrer`.
- Local output uses a 256 KB ring and bounded flow-control queue. Browser
  disconnect starts a 15-minute grace period; agent WSS reconnect preserves
  the PTY. Read-only viewers can receive output but cannot send terminal input
  or resize frames.
- PTY output is mirrored in the owner CLI. The CLI supports visible takeover,
  kill, approval prompts, clipboard URL copy, QR output, expiry countdown, and
  participant count. Browser pages disclose observation, share mode, approval,
  and expiry. Browser ping frames display RTT.

Still needed before calling this production ready:

- End-to-end scenarios and soak tests for browser refresh/replay, simultaneous
  viewers, approval/revocation races, flow control, cleanup, and platform PTYs.
- Optional owner browser watcher, participant-to-participant driver handoff,
  OSC 52 clipboard permission flow, and confirmation UX polish.
- Verify all supported Unix targets in CI; Windows/ConPTY remains v1.1.
- Publish a verifiable client bundle before claiming protection against a
  malicious edge operator. The edge can currently serve modified JavaScript.
