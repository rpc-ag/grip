# Persistence Crash-Recovery Tests (Phase 02)

This test slice validates simulated process interruption handling for the persistence actor.

## Recovery model used in tests

- Capture `PersistenceRecoverySnapshot` from committed records.
- Simulate interruption via `PersistenceWriteHandle::interrupt()`.
- Restart actor with `PersistenceWriteHandle::start_with_recovery_snapshot(...)`.

## Verification

- Committed records remain durable across interruption/restart.
- Replay output remains consistent with pre-interruption committed payload order.
- Post-recovery commit index progression continues from the last committed index.

## Tests

- `persistence_crash_recovery_restores_committed_records_and_replay_consistency`
- `persistence_crash_recovery_preserves_commit_index_progression`

Suggested command:

```bash
cargo test --test persistence_crash_recovery -- --test-threads=1
```
