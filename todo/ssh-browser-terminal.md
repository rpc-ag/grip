# Grip SSH: Browser Terminal Sharing Plan

**Status:** Draft. Based on the initial product brief; open decisions are listed at the end.

## Product outcome

An owner runs `grip ssh` on their local machine and receives a shareable HTTPS
endpoint. A participant opens the endpoint in a browser and gets an interactive
terminal connected to the owner's local environment. The owner can open a
read-only watcher view at any time while the share is active and see the
participant's terminal activity.

The owner's machine must connect outward to Grip. Sharing should work behind
ordinary NAT and firewalls without asking the owner to expose a public SSH
port.

## User flows

### Owner starts a share

1. Run `grip ssh` and choose the local target/mode.
2. Authenticate the local agent to the selected Grip edge.
3. Grip creates a short-lived SSH share and prints its browser URL and expiry.
4. The local agent opens an authenticated, encrypted, outbound session channel
   to the edge and connects it to the selected PTY/SSH target.
5. The owner can open a watcher view, see who joined, stop watching, or revoke
   the entire share.

### Participant joins

1. Open the share URL in a supported browser.
2. See a clear notice that the session owner can watch the terminal.
3. Present the share capability or complete the configured access check.
4. Use the browser terminal; disconnecting closes only that participant unless
   the owner ends the share.

### Owner watches

1. Open the owner's session view while the share is active.
2. Join the session as a read-only observer.
3. See participant identity, connection state, terminal output, and visible
   command activity in real time.
4. Revoke a participant or terminate the session.

## Recommended transport shape

The browser cannot open a raw TCP SSH socket. Use a browser terminal over
WebSocket Secure (WSS), and let the local agent bridge that stream to the local
terminal target. Use binary terminal frames for input/output and explicit
control frames for session open/close, terminal resize, keepalive, and observer
join/leave.

```mermaid
flowchart LR
  O[Owner CLI: grip ssh] -->|outbound authenticated channel| E[Grip edge session broker]
  P[Participant browser terminal] <-->|WSS input/output| E
  W[Owner read-only watcher] <-->|WSS mirrored output/events| E
  E <-->|multiplexed bounded stream| O
  O --> T[Local PTY or local SSH target]
```

The browser endpoint is a terminal web application backed by an authorized
session. It is not an unrestricted public TCP/SSH listener.

## Local target options

The command name is `grip ssh`, but the local target model must be decided
before implementation:

1. **Existing local OpenSSH server.** The agent connects to a local `sshd`
   using the owner's local SSH configuration. This preserves OpenSSH account
   and shell behavior, but requires `sshd` to be installed/running and a safe
   way for a remote participant to authenticate without uploading the owner's
   private keys.
2. **Grip-managed local PTY.** The agent starts the owner's shell under their
   local account and bridges its PTY. This is easier to install and observe,
   but it is a terminal-sharing protocol rather than exposing the local SSH
   daemon.

Do not expose `sshd` directly to the public internet in either mode. If the
browser participant must use standard SSH semantics, specify which side
terminates SSH and where the credentials live before writing the protocol.

## Command visibility and recording policy

The owner must know that the session is observable before sharing, and the
participant must see the same notice before joining.

There are two different promises:

- **Live terminal mirror:** the owner sees terminal output and anything the
  terminal visibly echoes. This is practical for the first version. Passwords
  and other no-echo input do not appear in the rendered stream.
- **Exact command audit:** the owner sees commands at execution time, even if
  they were edited, pasted, run by a script, or not echoed. A PTY transcript
  alone cannot guarantee this. Exact auditing needs shell-specific execution
  hooks or a restricted command wrapper, which changes shell behavior and
  needs a separate design.

Do not mirror raw keystrokes by default: raw input can contain passwords,
private data, and control sequences that are never displayed in the terminal.
If exact command auditing is required, make it an explicit, disclosed mode
with shell coverage, secret handling, retention, and deletion rules defined up
front.

Initial default: live read-only terminal mirroring, no persistent recording,
no owner keystroke injection. The owner may revoke the share or disconnect a
participant at any time.

## Control-plane model

Add a distinct SSH share/session resource rather than treating a browser
terminal as an HTTP or TCP port tunnel.

Candidate API operations:

- `POST /v1/ssh-shares` — create a share with target mode, expiry, and
  observation policy.
- `GET /v1/ssh-shares` — list the owner's active shares and participants.
- `POST /v1/ssh-shares/:id/agent` — agent registration/upgrade to a persistent
  authenticated transport.
- `POST /v1/ssh-shares/:id/join` — validate a one-time or scoped participant
  capability.
- `DELETE /v1/ssh-shares/:id` — revoke and close the agent, participants, and
  observer streams.

These are candidate routes, not a committed API contract. Define request IDs,
idempotency, ownership, expiry, single-use grants, and stable error codes before
implementation. Session payloads should not be stored in the existing
long-lived tunnel record.

## Security, privacy, and reliability requirements

- Keep owner SSH private keys and passwords on the owner machine; never upload
  or persist them at the edge.
- Use TLS/WSS for browser traffic and an authenticated, encrypted outbound
  agent connection.
- Grant each participant only one share/session, with short expiry, revocation,
  rate limits, and a bounded number of concurrent participants.
- Bind every agent, participant, and watcher stream to the owning share.
- Show the watch/recording policy before the participant joins; audit watcher
  joins and revocations.
- Keep the owner watcher read-only by default. A future “owner can interact”
  control must be explicit and visible to participants.
- Do not persist terminal data by default. If opt-in recording is added, define
  encryption, retention duration, deletion, and access logging.
- Enforce maximum frame size, session count, watchers, idle time, reconnect
  attempts, and per-session bandwidth. Apply bounded backpressure without
  silently dropping terminal bytes.
- Ensure session teardown closes all streams and local child processes even on
  browser disconnect, owner revoke, agent loss, or edge restart.

## Implementation milestones

1. **Product/security decisions:** choose PTY vs existing `sshd`, participant
   authentication, observer permissions, command-visibility promise, and
   retention. Write a threat model and consent copy.
2. **Session contracts:** define SSH share resource, agent identity, share
   grants, lifecycle transitions, idempotency, error taxonomy, and bounded
   stream-frame protocol.
3. **Local agent:** implement `grip ssh`, target validation, PTY/SSH adapter,
   outbound reconnecting session channel, heartbeat, cancellation, and clean
   teardown.
4. **Edge broker:** authenticate the agent and browser participants; multiplex
   terminal data, resize/control frames, and read-only observer events with
   backpressure and session budgets.
5. **Browser terminal:** render terminal data, resize, reconnect, show share
   identity/expiry, display observation consent, and provide an owner watcher
   with participant list and revoke controls.
6. **Hardening and operations:** add privacy-safe logs/metrics, abuse limits,
   soak/fuzz tests, operator runbooks, self-host deployment notes, and release
   artifacts.

## Acceptance tests

- `grip ssh` reports a usable URL only after agent registration succeeds.
- A browser participant can join and use a real shell/SSH target through the
  outbound agent path with no inbound port open on the owner machine.
- The owner can join after a participant starts, observe the same live
  terminal output, and remain read-only.
- Participant consent is recorded before terminal access; share expiry and
  owner revoke terminate all attached streams.
- No-echo password prompts are absent from the watcher stream and default
  persistent storage.
- Slow watchers cannot stall the participant or exhaust unbounded memory.
- Network loss, browser refresh, agent restart, and owner revoke produce
  deterministic session states and close local PTY/SSH processes.
- Tests prove private keys never leave the owner machine and one share token
  cannot access another owner's session.

## Decisions still needed

1. Should the first version bridge to an existing local OpenSSH server or
   create a Grip-managed PTY under the current local user?
2. How will participants authenticate: one-time share link, owner approval,
   SSH credentials entered in the browser, or a combination?
3. Does “see what commands they run” mean a live terminal mirror, or an exact
   command execution audit? Should it include commands typed before they are
   submitted?
4. Can the owner only watch, or may they also send input/interrupt the
   participant?
5. Should terminal transcripts ever be saved? If so, for how long and who can
   export/delete them?
6. Which first-release owner platforms and shells must be supported?
