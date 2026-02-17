use std::fs;

#[test]
fn phase02_handshake_auth_timeout_doc_covers_quic_ws_timeout_contract_and_runner() {
    let doc = fs::read_to_string("docs/phase02-handshake-auth-timeout-tests.md")
        .expect("phase02 handshake/auth timeout doc should exist");

    assert!(doc.contains("# Phase 02 Handshake/Auth Timeout Integration Tests"));
    assert!(doc.contains("`__grip_test_handshake_timeout__`"));
    assert!(doc.contains("`__grip_test_auth_timeout__`"));
    assert!(doc.contains("TransportAdapterError::HandshakeTimeout"));
    assert!(doc.contains("TransportAdapterError::AuthTimeout"));
    assert!(doc.contains("quic_and_ws_handshake_timeout_is_reported_and_recoverable"));
    assert!(doc.contains("quic_and_ws_auth_timeout_is_reported_and_recoverable"));
    assert!(doc.contains("scripts/phase02-handshake-auth-timeout-check.sh"));
}
