# ADR 0007: Supervision Policy and Escalation Semantics

- Status: accepted
- Date: 2026-02-17

## Context
Phase 01 introduces shared actor runtime scaffolding across control-plane workers. Without a single supervision contract, crash behavior can drift into ad-hoc restarts, hidden crash loops, and inconsistent escalation paths.

## Decision
Actor failures are handled through one typed supervision policy:

- `Fatal`: terminate runtime path immediately after emitting failure summary events.
- `RestartWithBackoff`: restart actor using bounded exponential backoff with attempt caps.
- `Escalate`: forward failure to parent/root supervisor for coordinated runtime-level action.

## Escalation Semantics
1. Every actor crash emits a structured failure event with actor identity and strategy.
2. `RestartWithBackoff` tracks attempts per actor generation.
3. When max restart attempts are exhausted, policy escalates to parent/root supervisor.
4. Root escalation triggers coordinated shutdown (`forced-timeout` path if drain does not complete before deadline).
5. Graceful shutdown mode disables restart loops; crashing workers during drain are recorded, not restarted.

## Default Policy Mapping (Phase 01 Control Plane)
| Actor | Strategy | Rationale |
|---|---|---|
| `conn_supervisor` | `Escalate` | Connection admission/ownership is control critical; repeated failures require coordinated action. |
| `stream_registry` | `RestartWithBackoff` | Registry state can restart from bounded ownership reconstruction paths. |
| `persistence_worker` | `RestartWithBackoff` | Durable path supports bounded restart retries before escalation. |
| `introspection_worker` | `RestartWithBackoff` | Introspection is non-critical and can recover independently. |

## Consequences
- Crash handling remains deterministic and reviewable.
- Restart storms are bounded by explicit backoff and attempt caps.
- Operators get one escalation contract for incident triage and shutdown decisions.
