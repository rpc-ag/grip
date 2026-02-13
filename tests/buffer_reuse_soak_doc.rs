use std::fs;

#[test]
fn buffer_reuse_soak_doc_covers_hit_ratio_and_rss_drift_contract() {
    let doc = fs::read_to_string("docs/buffer-reuse-soak-tests.md")
        .expect("buffer reuse soak doc should exist");

    assert!(doc.contains("# Buffer Reuse Soak Tests (Phase 02)"));
    assert!(doc.contains("30-minute"));
    assert!(doc.contains(">= 95%"));
    assert!(doc.contains("<= 5%"));
    assert!(doc.contains("buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds"));
}
