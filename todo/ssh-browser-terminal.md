# Grip SSH: Browser Terminal Sharing Plan

**Status:** Product architecture updated. The current v0.2.x implementation has
one PTY shared by a browser participant. The target architecture below uses one
long-lived local agent with a separate PTY and reconnectable session per
participant. That multi-session model is not implemented yet.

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
- Make `--readonly` available for sessions that should be watched without
  participant input.
- Make owner observation explicit before a participant joins. The owner can
  watch each participant session from the local dashboard. Owner takeover is
  scoped to one selected session and visibly announced to that participant.
- Show echoed commands and terminal output. Do not capture raw keystrokes or
  no-echo input by default. Exact shell command auditing is a separate,
  shell-specific feature.
- Keep terminal content only in a volatile local ring buffer. Do not persist
  transcripts at the edge in v1.
- Support macOS and Linux first; add Windows/ConPTY in v1.1.

## End-user flow

### Owner

1. Run `grip ssh [--cwd ./project] [--docker <container>] [--ssh user@host]`
   once. It registers one persistent local agent and opens the owner dashboard.
2. The agent connects and keeps one stable owner endpoint, such as
   `https://<agent-id>.rpc.ag/`. This is the owner dashboard, not a new agent
   process per participant.
3. Choose **New participant session**. The agent starts an independent PTY (or
   SSH client) and prints/copies a session invite URL and QR. All invites use
   the same base endpoint; each has a distinct session path and capability.
4. Repeat **New participant session** for additional people. Each participant
   gets their own shell, process group, PTY size, ring buffer, expiry, and
   reconnect state.
5. The dashboard lists every session and its participant label, target,
   connected/detached/approval state, current driver, last activity, and expiry.
   The owner can select a session to watch, take control of that session, revoke
   one session, or stop the agent and all sessions.
6. Optionally use `--approve` so the owner admits each new session before its
   PTY is started.

### Participant

1. Open the HTTPS share URL in a browser.
2. See the owner's live-watch disclosure and the session's access mode.
3. Authenticate through the short-lived join capability or wait for owner
   approval.
4. Use a browser terminal that controls only this participant's PTY. The owner
   can watch its output from the dashboard.
5. If the browser refreshes or closes, the participant can reconnect to the
   same PTY during the detach grace period. They do not receive a new shell or
   inherit another participant's session.

### Owner watcher

- The owner watches sessions in the local CLI without opening a browser.
- The owner selects which participant session to render; switching sessions
  does not resize or send input to the other sessions.
- A read-only browser watcher is optional and must be granted access to exactly
  one session.
- The owner can take control of a selected session, visibly hand control back,
  or terminate that session.

## Agent, share, participant, and session model

`grip ssh` is the long-lived local agent process. It connects outbound to Grip
and owns a stable agent identity for its lifetime. It does not require one new
agent process for every participant. The owner dashboard creates and manages
session resources beneath that agent.

- A **share** is the invitation/authorization scope and stable public agent
  endpoint. Participants do not receive the owner's API Bearer token.
- A **participant session** is one isolated local PTY, Docker exec, or SSH
  client process with its own session ID, process group, resize state, output
  buffer, flow-control window, cipher sequence, and expiry.
- Every participant gets a distinct one-time invite capability and session
  link. The public base endpoint stays the same; the link's session path and
  fragment capability select and authorize that participant's session.
- One participant drives their PTY. The owner can watch it. Other participants
  cannot see or control that PTY unless the owner explicitly grants a
  session-scoped observer capability.
- Creating another participant session never attaches that participant to an
  existing shell. The owner can optionally make a session read-only.
- The owner CLI shows a participant/session list, but does not expose full
  browser IP or User-Agent by default. Let the owner set a display label or
  accept a participant-supplied label as untrusted text.

Suggested owner controls:

```text
grip ssh                    # start the agent/dashboard once
New session                 # create a participant PTY and invite link
Sessions                    # list/select/watch active and detached sessions
Revoke session <session-id> # terminate one participant's PTY and invite
Ctrl+K                      # stop all sessions and the agent
```

If a participant needs a wholly separate Codex shell, they need a separate
participant session. Running `codex` in the owner's local watcher terminal is
input to whichever session the owner has explicitly taken control of.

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
  O[Owner CLI and persistent local agent] -->|outbound authenticated channel| E[Edge session broker]
  P1[Participant 1 browser terminal] <-->|WSS for session 1| E
  P2[Participant 2 browser terminal] <-->|WSS for session 2| E
  E <-->|encrypted frames, routed by session| O
  O --> T1[Session 1 PTY, Docker, or SSH client]
  O --> T2[Session 2 PTY, Docker, or SSH client]
```

The owner CLI locally renders the same PTY stream, so the sharer can watch
without depending on the browser watcher. The edge tracks session metadata and
routes data; it should not receive plaintext terminal content in the E2EE
mode.

## Session persistence across refreshes

Closing or refreshing a browser tab closes that participant's WSS connection
only. It must not terminate that participant's local PTY immediately. The
other participant sessions continue independently.

- Keep each disconnected participant session detached on the owner agent for a
  configurable grace period; start with 10–15 minutes, capped by the session
  expiry.
- Keep a 64–256 KB volatile ring buffer per session on the owner's machine. On
  reconnect to that session, replay its ring before live output. Never replay
  one participant's output to another participant.
- Keep no terminal transcript in edge storage. Per-session ring buffers and
  PTYs are erased on session expiry/revoke, agent exit, or cleanup.
- Exchange the one-time join capability for a share-scoped
  `HttpOnly; Secure; SameSite=Strict` resume cookie on first visit. Bind it to
  both the agent/share and participant session. A refresh or tab close in the
  same browser reattaches to the existing PTY during the grace period.
- Persist the per-session E2EE key and sequence counters in origin-scoped
  IndexedDB so closing and reopening a tab in the same browser can resume.
  Clear them at session expiry/revoke. Remove the URL fragment after storing
  it; never send it in HTTP requests.
- A different browser/device cannot silently claim the existing participant
  session. The owner can issue a fresh, short-lived resume capability for that
  same session after verifying the participant.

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

- Each participant session has one active driver: its participant. Other
  participants cannot type into or resize it.
- Only that session's driver controls its PTY size. The local agent applies
  `TIOCSWINSZ` and sends `SIGWINCH` on Unix.
- The owner dashboard watches the selected session at its exact columns/rows.
  The owner terminal's dimensions never resize a participant PTY unless the
  owner takes control of that selected session.
- Owner takeover and handback apply to one session and are visibly announced in
  that participant's browser.
- The owner CLI list shows session state, RTT, driver, detached deadline,
  expiry, and per-session `Watch`/`Take control`/`Revoke` actions.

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
256 KB of outstanding data per participant session and an acknowledgement each
64 KB.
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

Add SSH agents, shares, and participant sessions as distinct resources instead
of adding `SSH` to the existing HTTP/TCP destination-port proxy enum.

Candidate operations (names are not final):

- `POST /v1/ssh-shares` — create an agent/share with access policy and expiry.
- `POST /v1/ssh-shares/:id/sessions` — create one participant PTY and issue a
  one-time session invite capability.
- `GET /v1/ssh-shares/:id/sessions` — list participant/session metadata for
  the owner dashboard.
- Agent upgrade/session endpoint — authenticate and attach the local agent.
- Join endpoint — atomically exchange a one-time session capability for a
  session-scoped resume cookie.
- Watch endpoint — allow the owner and permitted observers to attach read-only
  to one selected session.
- `DELETE /v1/ssh-shares/:id/sessions/:session_id` — revoke one session and
  terminate only its PTY/process group.
- `DELETE /v1/ssh-shares/:id` — stop the agent and revoke all sessions.

Model owner, agent, share, participant, session, watcher, driver, TTL, detach
deadline, resume grants, and lifecycle explicitly. Keep transient PTY bytes
local; persist only bounded session metadata if persistence is needed.

## Milestones

1. **Freeze product decisions and threat model:** choose local PTY/SSH target
   semantics, auth flow, owner controls, command visibility, and E2EE trust
   boundary.
2. **Session/control contracts:** define capability hashing, single-use
   exchange, cookies, agent identity, lifecycle, revocation, binary frames,
   limits, and error codes.
3. **Unix local agent:** implement persistent agent lifecycle, session
   creation/list/revoke, per-session PTYs for `--cwd`, `--docker`, and `--ssh`,
   detached TTL, per-session ring replay, resize, and process-group cleanup.
4. **Edge broker:** route participant frames by session ID, issue session-scoped
   cookies/resume grants, enforce session auth/expiry, per-session backpressure,
   observer fan-out, and data-plane encryption relay.
5. **Browser/owner UX:** participant/session list, independent terminal tabs,
   reconnect to the same PTY, lobby/approval, clipboard, QR, expiry, takeover,
   and per-session kill controls.
6. **Windows v1.1:** implement ConPTY and PowerShell support after Unix v1
   stabilizes.
7. **Hardening/release:** threat-model review, chaos/soak coverage, bounded
   memory tests, audit docs, self-host installation, and platform release assets.

## Acceptance criteria

- `grip ssh` starts with an actionable warning and produces a URL only after
  agent registration succeeds.
- Each participant has an independent PTY/SSH client session on the selected
  owner target, with no inbound port open; the local agent is the only bridge.
- The owner can list and select participant sessions, watch each one, and
  cannot inject input without an explicit, visible session-scoped takeover.
- Browser refresh or close/reopen in the same browser restores the same PTY
  within the detach grace period, including that session's local ring buffer.
  A different browser needs an owner-issued resume capability.
- Shared pages disclose observation, access mode, expiry, and the current
  active driver.
- No raw keystrokes, no-echo secrets, or transcript are sent to persistent edge
  storage by default.
- A viewer cannot access another participant session, replay an invite token,
  exceed per-agent session limits, or force unbounded memory growth with a slow
  connection.
- Kill/revoke closes the process group and invalidates all edge capabilities.
- Tests cover join, reconnect/replay, concurrent watcher, resize arbitration,
  takeover, read-only mode, approval, expiry, revoke, backpressure, hidden
  input, E2EE tampering/replay rejection, and process cleanup.

## Open questions

Product choices are set for v1: one persistent PTY-first agent on Unix,
optional OpenSSH bridge, one independent PTY per participant session, a
one-time session capability exchanged for a scoped cookie, opt-in owner
approval, one driver per participant session, 60-minute default agent TTL, and
15-minute session disconnect grace. Exact command auditing remains out of
scope; the live terminal mirror is the visibility mechanism.

## Implementation status

Implemented in the current working tree:

- `grip ssh` supports local PTY, `--cwd`, `--docker`, `--ssh`, `--readonly`,
  `--approve`, and bounded TTL options. `grip ssh list`, `sessions <SHARE_ID>`,
  and `stop <SHARE_ID>` list and revoke current share/participant state.
- Agent and participant APIs use outbound WSS, one-use join tokens, scoped
  HttpOnly cookies, approval, revocation, and in-memory routing.
- Browser and agent terminal frames use AES-GCM with directional sequence
  numbers. The browser strips the fragment, stores the key and counters in
  `sessionStorage`, and share pages set `Referrer-Policy: no-referrer`.
- Local output uses a 256 KB ring and bounded flow-control queue. Browser
  disconnect starts a 15-minute grace period; agent WSS reconnect preserves
  the PTY. Read-only viewers can receive output but cannot send terminal input
  or resize frames.
- The owner CLI defaults to a session dashboard. `Ctrl+W` toggles local PTY
  output watching; `Ctrl+G` takes control of the owner PTY. The CLI also
  supports kill, approval prompts, clipboard URL copy, QR output, expiry
  countdown, and participant count. Browser pages disclose observation, share
  mode, approval, and expiry. Browser ping frames display RTT.
- The current implementation still creates one PTY shared by the entire share.
  Participant entries in `grip ssh sessions` are browser connections to that
  shared PTY, not independent shells. Persistent agents, independent
  participant PTYs, and same-session reconnect after a closed tab are target
  architecture work, not behavior provided by v0.2.x.

Still needed before calling this production ready:

- Per-agent session create/list/revoke APIs and an owner dashboard for watching
  and stopping participant sessions independently.
- End-to-end scenarios and soak tests for browser close/reopen resume,
  simultaneous participant sessions, approval/revocation races, flow control,
  cleanup, and platform PTYs.
- Optional owner browser watcher, participant-to-participant driver handoff,
  OSC 52 clipboard permission flow, and confirmation UX polish.
- Verify all supported Unix targets in CI; Windows/ConPTY remains v1.1.
- Publish a verifiable client bundle before claiming protection against a
  malicious edge operator. The edge can currently serve modified JavaScript.
