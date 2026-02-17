# Phase 03 Runtime Self-Protection Runbook

This runbook describes runtime self-protection guard behavior under sustained overload.

## Signals and thresholds

- queue saturation pressure:
  - degraded trigger: queue saturation >= `95%` sustained for `60s`
- memory pressure:
  - degraded trigger: memory utilization >= `85%` sustained for `60s`
- fd pressure:
  - degraded trigger: fd utilization >= `90%` sustained for `60s`
- process-safety failure:
  - fatal trigger: panic/abort/oom signal (immediate)

## State machine

- `healthy`: normal execution
- `degraded`: admission control/partial shedding active; export internal event ring buffer
- `fatal`: process-safety escalation; export ring buffer for immediate incident triage

Recovery path:

- transition `degraded -> healthy` only when queue, memory, and fd utilization are all <= `80%`

## Operator actions

1. On degraded entry:
   - inspect exported event bundle and recent queue/memory/fd trends
   - verify overload source and apply bounded mitigation (traffic shaping, temporary guard tightening)
2. On fatal escalation:
   - capture diagnostics immediately
   - restart using standard incident procedure
   - replay deterministic chaos seed if escalation happened during reliability validation

## Validation

- Run `scripts/phase03-introspection-resilience-check.sh` and inspect:
  - ring-buffer export section
  - self-protection transition section
  - deterministic chaos timeline section
