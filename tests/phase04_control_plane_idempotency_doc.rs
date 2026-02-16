use std::fs;

#[test]
fn phase04_control_plane_idempotency_doc_covers_request_id_window_and_conflict_contract() {
    let doc = fs::read_to_string("docs/phase04-control-plane-idempotency.md")
        .expect("phase04 control-plane idempotency doc should exist");

    assert!(doc.contains("# Phase 04 Control-Plane Idempotency Model"));
    assert!(doc.contains("`RequestId`"));
    assert!(doc.contains("idempotency key"));
    assert!(doc.contains("Dedup retention window is `24h`"));
    assert!(doc.contains("Same idempotency key + same normalized payload"));
    assert!(doc.contains("replay the prior response"));
    assert!(doc.contains("reject as conflict (`409`)"));
    assert!(doc.contains("src/domain/control_plane_idempotency.rs"));
    assert!(doc.contains("ControlPlaneIdempotencyStore"));
    assert!(doc.contains("IdempotencyResolution"));
    assert!(doc.contains("PayloadMismatchConflict"));
    assert!(doc.contains("http_status_code"));
    assert!(doc.contains(
        "cargo test --test phase04_control_plane_idempotency --test phase04_control_plane_idempotency_doc -- --test-threads=1"
    ));
}
