# rkyv Validation Fuzz Tests (Phase 02)

This test target hardens data-plane archived metadata decoding against malformed payloads.

## Corpus model

- Canonical archive truncation corpus (`len = 0..N-1`).
- Deterministic short random-like byte payloads generated from a fixed seed.
- Well-formed archives with unsupported schema versions.

## Verification guarantees

- Every corpus payload is rejected.
- Decode path remains non-panicking for every payload.
- Error classification is deterministic across repeated decodes of the same payload.
- Corpus includes both:
  - `DataPlaneHeaderError::InvalidArchive`
  - `DataPlaneHeaderError::UnsupportedSchemaVersion`

## Test

- `metadata_header_malformed_corpus_rejects_deterministically_without_panic`

Suggested command:

```bash
cargo test --test rkyv_validation_fuzz -- --test-threads=1
```
