use std::fs;

#[test]
fn phase02_expanded_transport_persistence_doc_covers_acceptance_bundle_and_runner() {
    let doc = fs::read_to_string("docs/phase02-expanded-transport-persistence.md")
        .expect("phase02 expanded transport/persistence doc should exist");

    assert!(doc.contains("# Phase 02 Expanded Transport + Persistence Acceptance"));
    assert!(doc.contains("Handshake/read-write/close semantics"));
    assert!(doc.contains("deterministic overflow behavior"));
    assert!(doc.contains("chunked/windowed"));
    assert!(doc.contains("cancellation + timeout behavior"));
    assert!(doc.contains("pooled buffer leases"));
    assert!(doc.contains("conformance_suite_produces_identical_canonical_traces_for_quic_and_ws"));
    assert!(doc.contains("persistence_write_actor_reports_deterministic_queue_overflow"));
    assert!(doc.contains("replay_stream_cancellation_stops_further_chunk_delivery"));
    assert!(doc
        .contains("quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline"));
    assert!(doc.contains("buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds"));
    assert!(doc.contains("scripts/phase02-expanded-transport-persistence-check.sh"));
    assert!(doc.contains("phase02-expanded-acceptance-report.md"));
}
