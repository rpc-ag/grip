# Shutdown Runbook (Phase 01)

This runbook defines step-by-step operator actions for graceful and forced shutdown in the Phase 01 control-plane runtime.

## Graceful Stop Procedure

1. Confirm the process is healthy before stop:
   - verify control-plane health endpoint (`/healthz`) returns `ok`
   - ensure no active incident blocks shutdown
2. Trigger graceful stop:
   - send process termination signal (`SIGTERM`) through your service manager
   - runtime fans out cancellation to all workers before draining
3. Wait for drain completion:
   - default shutdown grace period is `5s`
   - expected result is `ShutdownMode::Graceful`
4. Verify shutdown summary:
   - `requested_workers = 4`
   - `stopped_workers = 4`
   - `timed_out_workers = []`

## Forced Stop Procedure (Timeout Escalation)

1. Detect graceful timeout:
   - runtime returns `RuntimeError::ShutdownTimeout`
   - diagnostic code is `grip::runtime::shutdown_timeout`
2. Read timeout payload:
   - confirm `deadline_ms` and `timed_out_workers`
   - expected summary mode is `ShutdownMode::ForcedTimeout`
3. Escalate:
   - terminate remaining stuck process(es) with force policy (`SIGKILL` or equivalent orchestrator force-stop)
   - capture timed out worker names for incident follow-up
4. Recover:
   - restart service and confirm health
   - open follow-up issue for workers that missed graceful drain budget

## Shutdown State Diagram

```mermaid
stateDiagram-v2
    [*] --> Running
    Running --> DrainRequested: SIGTERM / cancellation token
    DrainRequested --> Draining: fanout cancellation to workers
    Draining --> GracefulStopped: all workers stopped before deadline
    Draining --> ForcedTimeout: deadline exceeded
    ForcedTimeout --> ForceKill: SIGKILL / orchestrator force-stop
    GracefulStopped --> [*]
    ForceKill --> [*]
```

State interpretation:

- `Running`: runtime accepts new control-plane work.
- `DrainRequested`: shutdown signal accepted and cancellation fanout started.
- `Draining`: runtime rejects new work and waits for workers to stop.
- `GracefulStopped`: all workers stopped before timeout budget.
- `ForcedTimeout`: one or more workers missed drain deadline.
- `ForceKill`: operator/orchestrator enforces hard stop.

## Staging Dry-Run Record

- Dry-run date: `2026-02-13`
- Environment: staging shutdown drill harness
- Verification command:

```bash
cargo test --test shutdown_coordinator -- --test-threads=1
```

- Result: pass (`graceful` + `forced-timeout` scenarios succeeded without deadlock).
