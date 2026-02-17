use std::fs;

#[test]
fn transport_profile_config_doc_covers_precedence_and_profile_matrix() {
    let doc = fs::read_to_string("docs/transport-profile-config.md")
        .expect("transport profile config doc should exist");

    assert!(doc.contains("# Transport Profile Config (Phase 02)"));
    assert!(doc.contains("--transport-profile"));
    assert!(doc.contains("GRIP_TRANSPORT_PROFILE"));
    assert!(doc.contains("transport_profile = \"<PROFILE>\""));
    assert!(doc.contains("`dev`"));
    assert!(doc.contains("`default`"));
    assert!(doc.contains("`high-throughput`"));
    assert!(doc.contains("1024"));
    assert!(doc.contains("8192"));
    assert!(doc.contains("32768"));
    assert!(doc.contains("Max streams"));
    assert!(doc.contains("16"));
    assert!(doc.contains("32"));
    assert!(doc.contains("128"));
    assert!(doc.contains("quic_transport_profile_applies_flow_control_settings"));
    assert!(doc.contains("ws_transport_profile_applies_flow_control_settings"));
    assert!(doc.contains("config_smoke_loads_high_throughput_transport_profile"));
}
