# Phase 04 Hook Lifecycle Summary

- format kind: `grip.extensibility.hook_lifecycle`
- schema version: `v1.0`

| hook | timeout_budget_ms | failure_mode | side_effect_free_on_timeout |
| --- | ---: | --- | --- |
| `endpoint_lifecycle` | 1000 | `DegradedContinue` | true |
| `policy_eval` | 250 | `DenyOnError` | true |
| `post_auth` | 1000 | `DegradedContinue` | true |
| `pre_auth` | 1000 | `DenyOnError` | true |
