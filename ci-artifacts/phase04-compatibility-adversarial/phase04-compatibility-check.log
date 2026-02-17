# Phase 04 Platform Compatibility Report

## Summary

- Profile version: `tier1-v1`
- Tier-1 gate pass: `true`
- Report published: `true`

## Tier-1 Gate

- P0 pass rate (bps): `10000`
- Tier-1 pass rate (bps): `10000`

## Migration Scenarios and Known Gaps

| Scenario | Status | Known gaps | Notes |
| --- | --- | --- | --- |
| `single-tenant-core` | pass | status-default-output-mode | Single-tenant HTTP/TCP migration path validates core lifecycle parity. |
| `multi-tenant-custom-domain` | pass | custom-domain-binding-flow | Multi-tenant migration tracks custom-domain onboarding as a known gap. |
| `control-api-automation` | pass | token-lifecycle-api-surface | Control API migration uses stable validate+tunnel lifecycle mappings. |

## Known Delta Index

| Delta ID | Summary | Operator impact | Mitigation |
| --- | --- | --- | --- |
| `status-default-output-mode` | Status command defaults to plain output mode. | Interactive dashboard requires explicit --live. | Update CLI runbooks and automation to use plain mode by default and --live for interactive debugging. |
| `token-lifecycle-api-surface` | Token lifecycle API shape is not yet fully aligned. | Automations that depend on ngrok-native token lifecycle endpoints require mapping. | Use /v1/tokens/validate for auth checks and follow migration guidance for lifecycle operations. |
| `custom-domain-binding-flow` | Custom domain binding remains a migration-track workflow. | Operators should use shared wildcard endpoints until custom-domain onboarding is enabled. | Follow endpoint strategy guidance and keep compatibility shim mappings during migration. |

## Decision

- Compatibility report publication status: **pass**
