use std::fs;

#[test]
fn parser_fuzz_manifest_declares_required_targets() {
    let manifest = fs::read_to_string("fuzz/Cargo.toml").expect("fuzz manifest should exist");

    assert!(manifest.contains("cargo-fuzz = true"));
    assert!(manifest.contains("name = \"packet_parser\""));
    assert!(manifest.contains("fuzz_targets/packet_parser.rs"));
    assert!(manifest.contains("name = \"archived_payload_access\""));
    assert!(manifest.contains("fuzz_targets/archived_payload_access.rs"));
}
