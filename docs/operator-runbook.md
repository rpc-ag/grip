# Operator Runbook (Phase 01 Control-Plane Mailboxes)

This runbook defines the Phase 01 mailbox capacity contract and overload behavior for control-plane workers.

## Queue Capacity Table

Mailbox capacity presets are profile-based (`dev`, `default`, `high-throughput`).

| Actor | dev | default | high-throughput |
|---|---:|---:|---:|
| `conn_supervisor` | 128 | 512 | 2048 |
| `stream_registry` | 256 | 1024 | 4096 |
| `persistence_worker` | 256 | 1024 | 4096 |
| `introspection_worker` | 64 | 256 | 1024 |

## Overflow Behavior Matrix

Phase 01 overflow policy is non-lossy: mailbox saturation returns explicit typed errors (reject-on-overflow), and never silently drops control-plane commands.

| Actor | Runtime error code | Overflow behavior | Operator action |
|---|---|---|---|
| `conn_supervisor` | `grip::runtime::conn_supervisor_overflow` | Reject-on-overflow via `RuntimeError::MailboxOverflow` | Reduce command rate or switch to a larger mailbox profile. |
| `stream_registry` | `grip::runtime::stream_registry_overflow` | Reject-on-overflow via `RuntimeError::MailboxOverflow` | Reduce command rate or switch to a larger mailbox profile. |
| `persistence_worker` | `grip::runtime::persistence_worker_overflow` | Reject-on-overflow via `RuntimeError::MailboxOverflow` | Reduce command rate or switch to a larger mailbox profile. |
| `introspection_worker` | `grip::runtime::introspection_worker_overflow` | Reject-on-overflow via `RuntimeError::MailboxOverflow` | Reduce command rate or switch to a larger mailbox profile. |

## Profile Selection

Mailbox profile precedence:

1. CLI: `--mailbox-capacity-profile <PROFILE>`
2. Environment: `GRIP_MAILBOX_CAPACITY_PROFILE`
3. Config file (`grip.toml`): `mailbox_capacity_profile = "<PROFILE>"`
4. Fallback: `default`

## Quick Verification

1. Choose profile (`dev`, `default`, or `high-throughput`) and start the runtime.
2. Confirm worker mailboxes use expected capacities from the table above.
3. If a mailbox saturates, ensure operator diagnostics include the actor-specific overflow code.

## Phase 02 Persistence Runbook Link

For transport/persistence queue and backpressure operations, use:

- `docs/persistence-queue-backpressure-table.md`
- `docs/operator-degraded-mode-runbook.md`
- `docs/phase02-commit-policy-benchmark.md`
- `docs/replay-cap-operations.md`
- `docs/transport-parity-contract.md`
- `docs/transport-golden-trace-conformance.md`

## Phase 03 Introspection Runbook Link

For degraded introspection incident response and on-call dry-run procedures, use:

- `docs/phase03-degraded-introspection-runbook.md`

## Phase 04 Multi-Region DR Runbook Link

For region evacuation, traffic cutover, and rejoin dry-run automation, use:

- `docs/phase04-dr-runbook-automation.md`
- `docs/phase04-dr-game-day-validation.md`
- `docs/phase04-consistency-contract-validation.md`
