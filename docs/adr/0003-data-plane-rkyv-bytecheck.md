# ADR 0003: Data-Plane Serialization via rkyv + bytecheck

- Status: accepted
- Date: 2026-02-13

## Context
Hot-path metadata parsing with copy-heavy serializers introduces avoidable latency and allocation churn.

## Decision
Use `rkyv` for data-plane metadata/header serialization with mandatory `bytecheck` validation before access.

Requirements:
- Version field embedded in data-plane header.
- Compatibility matrix documented and tested.
- Unsupported versions fail deterministically with typed errors.

Control-plane payloads remain on `serde_json` for compatibility and operability.

## Consequences
- Improves throughput and reduces parse overhead.
- Requires disciplined versioning and migration tests.
- Validation path is mandatory; unchecked archive access is forbidden.
