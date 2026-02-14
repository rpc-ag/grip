use std::fs;

#[test]
fn typed_decode_pipeline_doc_covers_error_classes_and_verification_suite() {
    let doc = fs::read_to_string("docs/typed-decode-pipeline.md")
        .expect("typed decode pipeline doc should exist");

    assert!(doc.contains("# Typed Decode Pipeline (Phase 03)"));
    assert!(doc.contains("src/introspection/decode.rs"));
    assert!(doc.contains("DecodedFrame"));
    assert!(doc.contains("DecodeErrorClass"));
    assert!(doc.contains("DecodeErrorClass::Malformed"));
    assert!(doc.contains("DecodeErrorClass::LimitExceeded"));
    assert!(doc.contains("DecodeErrorClass::UnsupportedVersion"));
    assert!(doc.contains("typed_decode_pipeline_decodes_valid_frame"));
    assert!(doc.contains("typed_decode_pipeline_classifies_malformed_frames"));
    assert!(doc.contains("typed_decode_pipeline_classifies_oversized_frames"));
    assert!(doc.contains("cargo test --test typed_decode_pipeline --test typed_decode_pipeline_doc -- --test-threads=1"));
}
