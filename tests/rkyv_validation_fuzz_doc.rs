use std::fs;

#[test]
fn rkyv_validation_fuzz_doc_covers_rejection_and_non_panic_contract() {
    let doc = fs::read_to_string("docs/rkyv-validation-fuzz-tests.md")
        .expect("rkyv validation fuzz doc should exist");

    assert!(doc.contains("# rkyv Validation Fuzz Tests (Phase 02)"));
    assert!(doc.contains("rejected"));
    assert!(doc.contains("non-panicking"));
    assert!(doc.contains("deterministic"));
    assert!(doc.contains("InvalidArchive"));
    assert!(doc.contains("UnsupportedSchemaVersion"));
    assert!(
        doc.contains("metadata_header_malformed_corpus_rejects_deterministically_without_panic")
    );
}
