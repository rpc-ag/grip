use std::fs;

#[test]
fn endpoint_strategy_doc_covers_mvp_wildcard_and_custom_domain_path() {
    let doc = fs::read_to_string("docs/endpoint-strategy.md")
        .expect("endpoint strategy doc should exist");

    assert!(doc.contains("# Endpoint Strategy (MVP + Post-MVP Path)"));

    assert!(doc.contains("shared wildcard domain flow only"));
    assert!(doc.contains("Custom domains are out of scope for MVP"));
    assert!(doc.contains("<shared-wildcard-domain>"));

    assert!(doc.contains("Phase 02 beta"));
    assert!(doc.contains("domain binding APIs"));
    assert!(doc.contains("DNS verification workflow"));
    assert!(doc.contains("TLS/SNI validation"));

    assert!(doc.contains("MVP: wildcard/shared domain only"));
    assert!(doc.contains("Post-MVP (Phase 02 beta): custom domain onboarding begins"));
}
