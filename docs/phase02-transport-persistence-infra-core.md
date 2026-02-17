# Phase 02 Transport/Persistence Infra Core Closure

This closure completes the remaining Phase 02 engineering batch:

- `99` transport buffer pool integration in QUIC/WS read/write loops
- `100` `rkyv` data-plane metadata schema with `bytecheck` validation and version gate
- `101` persistence `CommitPolicy` (batch sizing, latency budget, fsync mode) with benchmark gate
- `102` replay cap enforcement (hard max length + client window behavior)
- `103` spawn instrumentation guard enforcing `task_name` and `parent_id`

## Implementation contract

- Buffer pool:
  - fixed-page lease/reuse via `TransportBufferPool`
  - profile-aware sizing and deterministic fallback to owned frames
- Data-plane metadata:
  - `DataPlaneHeader` archive encode/decode
  - deterministic rejection for unsupported schema versions and invalid archives
- Commit policy:
  - `CommitPolicy { max_batch_items, max_batch_delay, fsync_mode }`
  - normalization guards prevent zero/invalid runtime values
  - benchmark validates p95/p99 commit latency against targets
- Replay cap:
  - `max_items` clamped to hard cap
  - `start_commit_index` normalization and bounded windowed delivery
  - timeout path maps to replay overload contract
- Spawn instrumentation:
  - all runtime tasks use `spawn_task(...)`
  - runtime span always emits non-empty `task_name` and `parent_id`
  - direct `tokio::spawn` is disallowed in phase-owned transport/persistence/runtime modules

## Verification suite

- `quic_adapter_integration`
- `ws_adapter_integration`
- `transport_buffer_pool_doc`
- `rkyv_metadata_schema`
- `rkyv_validation_fuzz`
- `data_plane_metadata_schema_doc`
- `commit_policy_benchmark`
- `phase02_commit_policy_benchmark_doc`
- `phase02_commit_policy_benchmark_runner`
- `phase02_replay_cap_enforcement`
- `phase02_replay_cap_operations_doc`
- `spawn_instrumentation`
- `spawn_instrumentation_doc`
- `phase02_transport_persistence_infra_core_doc`
- `phase02_transport_persistence_infra_core_runner`

## Runner

- `scripts/phase02-transport-persistence-infra-core-check.sh`

```bash
bash scripts/phase02-transport-persistence-infra-core-check.sh
```
