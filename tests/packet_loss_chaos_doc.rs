use std::fs;

#[test]
fn packet_loss_chaos_doc_covers_required_profiles_and_reconnect_expectations() {
    let doc = fs::read_to_string("docs/packet-loss-chaos-tests.md")
        .expect("packet loss chaos doc should exist");

    assert!(doc.contains("# Packet-Loss Chaos Test Profiles (Phase 02)"));
    assert!(doc.contains("`1%` loss"));
    assert!(doc.contains("`5%` loss"));
    assert!(doc.contains("`burst` loss"));
    assert!(doc.contains("No panic"));
    assert!(doc.contains("reconnect successfully"));
    assert!(doc.contains("packet_loss_chaos_profiles_keep_adapters_stable_and_reconnectable"));
}
