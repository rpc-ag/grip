# Typed Decode Pipeline (Phase 03)

Phase 03 introduces a typed decode pipeline that converts encoded frame inputs into a `DecodedFrame`
or a classified `DecodeErrorClass`.

## Module

- `src/introspection/decode.rs`
- Types: `DecodedFrame`, `DecodeErrorClass`, `DecodeLimits`, `EncodedFrame`

## Contract

- Valid frames decode into `DecodedFrame` with `schema_version`, `stream_id`, and payload bytes.
- Malformed frames are classed as `DecodeErrorClass::Malformed`.
- Oversized frames are classed as `DecodeErrorClass::LimitExceeded`.
- Unsupported schema versions are classed as `DecodeErrorClass::UnsupportedVersion`.

## Deterministic verification coverage

- `typed_decode_pipeline_decodes_valid_frame`
- `typed_decode_pipeline_classifies_malformed_frames`
- `typed_decode_pipeline_classifies_oversized_frames`

Suggested command:

```bash
cargo test --test typed_decode_pipeline --test typed_decode_pipeline_doc -- --test-threads=1
```

