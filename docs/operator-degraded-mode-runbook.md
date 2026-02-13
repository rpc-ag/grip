# Operator Degraded-Mode Runbook (Phase 02)

This runbook defines operator actions for two degraded-mode scenarios in Phase 02:

- WebSocket fallback after QUIC instability.
- File-descriptor exhaustion (`EMFILE`).

## Degraded state: WS fallback active

### Trigger contract

- Automatic fallback is enabled by default.
- Fallback occurs after two consecutive QUIC connect failures within 60 seconds.
- QUIC probe retry occurs every 5 minutes while operating on WebSocket transport.

### Detection signals

- Elevated QUIC reconnect/connection failures.
- Active WebSocket traffic while QUIC connect attempts fail.
- `grip status --live` indicates fallback/degraded transport behavior during incident handling.

### Operator response

1. Confirm edge health and current transport behavior.
2. Keep service available on WS path (do not force-stop stable WS sessions).
3. Check network/TLS path for QUIC-specific reachability failures.
4. Monitor for successful QUIC probe recovery before returning to normal expectations.
5. If fallback persists beyond expected recovery window, escalate as transport incident.

## Degraded state: EMFILE (`Too many open files`)

### Trigger contract

- Process hits open-file descriptor limits and runtime surfaces `EMFILE` / errno `24`.

### Detection signals

- Connection/open operations fail with `EMFILE`.
- New transport accepts/connects degrade while existing sessions may continue.
- Error logs show file descriptor exhaustion symptoms.

### Operator response

1. Immediate containment:
  - Reduce connection churn/new session pressure.
  - Preserve currently active sessions where possible.
2. Inspect file descriptor pressure:

```bash
ulimit -n
lsof -p <grip-edge-pid> | wc -l
```

3. Raise descriptor limits and restart safely if required:
  - Increase process/service `nofile` limit (systemd/container/orchestrator config).
  - Re-check runtime after restart with `grip status` and `grip status --live`.
4. Validate recovery:
  - New session establishment succeeds.
  - No continuing `EMFILE` logs under nominal load.

## Staged Incident Drill Record

Drill date: `2026-02-13`

Scenarios executed:

- WS fallback resilience drill (loss + reconnect churn).
- EMFILE response drill (operator playbook walkthrough + limit inspection commands).

Command set used during staged drill:

```bash
cargo test --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1
cargo test --test overload_response_mapping -- --test-threads=1
```

Result: pass
