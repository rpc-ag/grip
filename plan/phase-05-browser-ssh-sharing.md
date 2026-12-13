# Phase 05 — Browser SSH Sharing (Draft)

**Status:** Draft from the initial product brief; implementation has not started.

## Goal

A developer runs `grip ssh` on their machine and gets a shareable endpoint. A
participant opens that endpoint in a browser and gets an interactive terminal
connected to the developer's local environment. The person who shared the
session can join a read-only view and watch the participant's terminal
activity.

The local machine must connect outward to Grip so the feature works behind
ordinary home and office NAT without opening an inbound SSH port.

## Product flow

1. The owner runs `grip ssh` and selects the local SSH target or shell.
2. Grip starts an authenticated local agent connection to the edge and prints
   a temporary browser URL.
3. A participant opens the URL, sees that the owner can watch the session, and
   joins with the granted access.
4. A browser terminal sends input and receives terminal output through the edge
   and the owner's outbound agent connection.
5. The owner can open a read-only watcher view, see connected participants,
   and revoke the share or disconnect a session.

## Proposed architecture

- **CLI agent:** owns the local connection, opens a PTY or an SSH client to a
  local `sshd`, and maintains an outbound authenticated connection to Grip.
- **Edge session broker:** authorizes the share capability and multiplexes
  terminal frames between the browser, the local agent, and the owner's
  observer view. It uses bounded queues and closes idle or revoked sessions.
- **Browser terminal:** serves a terminal emulator over HTTPS/WSS. Participant
  and owner observer connections have distinct read/write permissions.
- **Session events:** record lifecycle metadata (share created, participant
  joined/left, owner watched/revoked). Terminal recording is a separate
  opt-in decision.

The browser should use WSS to a terminal gateway; a browser cannot open a raw
TCP SSH socket. The local agent bridges that gateway to the local target.

## Command visibility and consent

The owner-visible watcher must be disclosed before a participant connects.
The initial implementation should mirror live terminal output and echoed
input to the owner. Password prompts and other no-echo input must not appear in
the watcher stream or stored logs.

A terminal transcript shows what was rendered and typed, but it is not always
an exact record of commands executed: shells support editing, history,
multiline input, and non-echo prompts. Exact command auditing would require
shell-specific execution hooks or a restricted command wrapper and should be
specified as a separate feature.

## Security and reliability requirements

- Keep local SSH private keys on the owner's machine; do not upload them to
  Grip.
- Use short-lived, revocable share capabilities with least privilege and
  explicit participant consent.
- Keep the public edge from listening directly on a raw SSH port.
- Authenticate and encrypt the agent connection; bind each session to its
  owner, participant, and expiry.
- Bound terminal frame sizes, session counts, watcher counts, buffers, and idle
  time. Apply backpressure rather than dropping or reordering terminal data.
- Make the owner's observer read-only and provide an immediate revoke/terminate
  control.
- Default to no persistent terminal recording. If recording is added, define
  retention, deletion, and secret-redaction behavior first.

## Milestones

1. Resolve the target/authentication/visibility decisions below and write a
   threat model.
2. Define SSH share and agent-session control API contracts, capability
   expiry/revocation, and bounded frame protocol.
3. Implement the local `grip ssh` agent and reconnect/supervision lifecycle.
4. Implement browser terminal and owner read-only watcher, including
   participant identity and explicit observability notice.
5. Add end-to-end tests for join, simultaneous watch, resize, disconnect,
   revocation, slow watcher backpressure, and hidden-input suppression.
6. Add install/deploy docs and operator observability for active shares.

## Decisions to confirm

- Should `grip ssh` target an existing local OpenSSH server, or launch a
  Grip-managed PTY as the current user?
- How should participants authenticate: an expiring share link, owner-approved
  join, local SSH credentials, or a combination?
- Is live terminal mirroring sufficient for the first version, or is an exact
  executed-command audit required?
- Can the owner send input while watching, or should the observer remain
  strictly read-only?
- Should any terminal data persist after the session ends?

## Relationship to other transports

This workstream is separate from HTTP/2 and gRPC proxying. SSH sharing is an
interactive, bidirectional session with participant authorization and owner
observation; it needs its own session and audit contracts.
