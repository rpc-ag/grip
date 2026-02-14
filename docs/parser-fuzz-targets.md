# Parser Fuzz Targets (Phase 03)

Phase 03 adds `cargo fuzz` targets for parser hardening and archived payload access.

## Targets

- `packet_parser`: fuzzes frame metadata/payload splitting and decode parser boundaries.
- `archived_payload_access`: fuzzes archived metadata decode and bounded payload decode access.

## Corpus seeds

- `fuzz/corpus/packet_parser/seed-basic`
- `fuzz/corpus/archived_payload_access/seed-basic`

## Nightly run with crash artifact retention

Use the nightly runner script:

```bash
TOOLCHAIN=nightly FUZZ_TIME_SECONDS=30 ARTIFACT_ROOT=ci-artifacts/phase03-fuzz \
  scripts/phase03-nightly-parser-fuzz.sh
```

The runner executes both targets with libFuzzer `-artifact_prefix` paths:

- `ci-artifacts/phase03-fuzz/packet_parser/`
- `ci-artifacts/phase03-fuzz/archived_payload_access/`

Any discovered crash input is written under these paths.

## Local smoke commands

```bash
cargo +nightly fuzz run packet_parser -- -max_total_time=1 -artifact_prefix=ci-artifacts/phase03-fuzz/packet_parser/
cargo +nightly fuzz run archived_payload_access -- -max_total_time=1 -artifact_prefix=ci-artifacts/phase03-fuzz/archived_payload_access/
```
