# Data-Plane Metadata Schema (rkyv + bytecheck)

This document defines the archived metadata/header contract for data-plane transport frames.

## Encoding Contract

- Serialization format: `rkyv` archived struct.
- Validation: `bytecheck` via `rkyv::check_archived_root` before field access.
- Header type: `DataPlaneHeader`.
- Current schema version constant: `DATA_PLANE_HEADER_SCHEMA_VERSION = 1`.

## Header Fields

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | `u16` | On-wire schema version gate for compatibility checks. |
| `stream_id` | `u64` | Logical stream identifier for transport frame routing. |
| `payload_len` | `u32` | Payload byte length used for deterministic frame boundary checks. |

## Compatibility Matrix

| Archived schema version | Decode result |
| --- | --- |
| `1` | Accepted and decoded into `DataPlaneHeader`. |
| `0` | Rejected with `UnsupportedSchemaVersion`. |
| `>1` | Rejected with `UnsupportedSchemaVersion`. |
| Corrupted/truncated bytes | Rejected with `InvalidArchive`. |

## Deterministic Failure Behavior

- Unsupported version always returns `DataPlaneHeaderError::UnsupportedSchemaVersion { expected, actual }`.
- Invalid archived bytes always return `DataPlaneHeaderError::InvalidArchive`.
- Oversized `payload_len` input (greater than `u32::MAX`) is rejected by constructor with `PayloadLengthOverflow`.

## Verification Tests

- `metadata_header_round_trip_encodes_and_decodes_current_schema`
- `metadata_header_compatibility_rejects_unsupported_versions`
- `metadata_header_rejects_invalid_payload`
- `metadata_header_malformed_corpus_rejects_deterministically_without_panic`
- `data_plane_version_migration_matrix_accepts_only_current_schema`
- `unsupported_schema_rejection_is_deterministic_across_retries`

Suggested command:

```bash
cargo test --test rkyv_metadata_schema --test rkyv_validation_fuzz --test phase02_data_plane_version_migration -- --test-threads=1
```
