# Phase 04 Compliance Export Surfaces

This document defines the Phase 04 Track A compliance export baseline.

## Surfaces

- Audit stream ingestion:
  - RBAC audit log events
  - scoped token governance audit events
  - endpoint policy ownership-audit events
- Signed audit snapshots:
  - deterministic keyed signature per snapshot payload
  - verification support for exported snapshots
- Retention controls:
  - maximum retained snapshot count
  - snapshot TTL enforcement

## Implementation

- `src/domain/compliance_export.rs`
- Primary types:
  - `ComplianceExportStore`
  - `AuditStreamRecord`
  - `SignedAuditSnapshot`
  - `RetentionControls`

## Behavior contract

- Audit stream records are sequenced and queryable via `audit_stream_since`.
- Snapshot signatures are generated at export time and validated by `verify_snapshot`.
- Retention policy prunes stale snapshots and caps retained snapshot count.

## Verification

```bash
cargo test --test phase04_compliance_export_surfaces --test phase04_compliance_export_surfaces_doc -- --test-threads=1
```
