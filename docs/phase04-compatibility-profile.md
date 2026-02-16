# Phase 04 Compatibility Profile (Tier-1)

This profile publishes the Tier-1 compatibility target for core ngrok CLI/API workflows and
explicitly tracks known deltas.

## Tier-1 workflow matrix

| Surface | Workflow | Priority | Status | Notes |
| --- | --- | --- | --- | --- |
| CLI | `login` | `P0` | Parity | Token-based login flow is command-compatible. |
| CLI | `http` | `P0` | Parity | HTTP tunnel command flow and primary flags are compatible. |
| CLI | `tcp` | `P0` | Parity | TCP tunnel command flow and primary flags are compatible. |
| CLI | `status` | `P0` | Parity with delta | `status-default-output-mode` |
| CLI | `logout` | `P0` | Parity | Credential removal/logout flow is command-compatible. |
| Control API | `POST /v1/tunnels` | `P1` | Parity | Tunnel create lifecycle parity entry. |
| Control API | `GET /v1/tunnels` | `P1` | Parity | Tunnel list lifecycle parity entry. |
| Control API | `DELETE /v1/tunnels/:tunnel_id` | `P1` | Parity | Tunnel delete lifecycle parity entry. |
| Control API | token lifecycle | `P1` | Parity with delta | `token-lifecycle-api-surface` |
| Domain binding | shared wildcard domain flow | Tier-1 | Parity | Shared wildcard domain binding path. |
| Domain binding | custom domain flow | Tier-1 | Parity with delta | `custom-domain-binding-flow` |

## Known deltas

| Delta ID | Summary | Operator impact | Mitigation |
| --- | --- | --- | --- |
| `status-default-output-mode` | `grip status` defaults to machine-readable plain output. | Interactive dashboard requires explicit `--live`. | Keep scripts on plain mode and use `--live` only for incident triage. |
| `token-lifecycle-api-surface` | Full token lifecycle API shape is not yet fully aligned. | ngrok-native token lifecycle automations require mapping. | Use `GET /v1/tokens/validate` for auth checks and migration mapping for lifecycle operations. |
| `custom-domain-binding-flow` | Custom domain binding remains a migration-track workflow. | Operators continue on shared wildcard endpoints until migration enablement. | Follow endpoint migration guidance and keep compatibility shims enabled. |

## Tier-1 parity gate policy

- Tier-1 declaration requires:
  - 100% pass on P0 compatibility scenarios.
  - >=98% pass across the full Tier-1 matrix.
- Compatibility shims are retained for one full minor-version window after each breaking delta
  announcement.

## Implementation reference

- `src/domain/compatibility_profile.rs`
  - `CompatibilityProfile::tier1_v1`
  - `CompatibilityWorkflow`
  - `KnownDeltaId`
  - `CompatibilityProfile::evaluate_tier1_gate`

## Verification

```bash
cargo test --test phase04_compatibility_profile --test phase04_compatibility_profile_doc -- --test-threads=1
```
