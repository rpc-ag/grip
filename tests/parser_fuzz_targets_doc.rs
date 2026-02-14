use std::fs;

#[test]
fn parser_fuzz_targets_doc_covers_targets_and_crash_artifact_paths() {
    let doc = fs::read_to_string("docs/parser-fuzz-targets.md")
        .expect("parser fuzz targets doc should exist");

    assert!(doc.contains("# Parser Fuzz Targets (Phase 03)"));
    assert!(doc.contains("packet_parser"));
    assert!(doc.contains("archived_payload_access"));
    assert!(doc.contains("fuzz/corpus/packet_parser/seed-basic"));
    assert!(doc.contains("fuzz/corpus/archived_payload_access/seed-basic"));
    assert!(doc.contains("scripts/phase03-nightly-parser-fuzz.sh"));
    assert!(doc.contains("-artifact_prefix=ci-artifacts/phase03-fuzz/packet_parser/"));
    assert!(doc.contains("-artifact_prefix=ci-artifacts/phase03-fuzz/archived_payload_access/"));
}
