use std::fs;

#[test]
fn phase02_main_transport_persistence_dod_doc_covers_definition_scope_and_verification_map() {
    let doc = fs::read_to_string("docs/phase02-main-transport-persistence-dod.md")
        .expect("phase02 main transport/persistence dod doc should exist");

    assert!(doc.contains("# Phase 02 Main Transport + Persistence DoD Coverage"));
    assert!(doc.contains("QUIC primary path is production-usable"));
    assert!(doc.contains("WS fallback path supports equivalent control semantics"));
    assert!(doc.contains("deterministic overflow handling"));
    assert!(doc.contains("start-to-first-byte and persistence commit latency metrics"));
    assert!(doc.contains("packet loss and reconnect storms"));
    assert!(doc.contains("Buffer pool is integrated"));
    assert!(doc.contains("`rkyv`-encoded and validated"));
    assert!(doc.contains("golden-trace parity across QUIC/WS"));
    assert!(doc.contains("`CommitPolicy` is implemented and benchmarked"));
    assert!(doc.contains("hard cap + client window"));
    assert!(doc.contains("conformance_suite_produces_identical_canonical_traces_for_quic_and_ws"));
    assert!(doc.contains("replay_stream_enforces_bounded_memory_limits_per_request"));
    assert!(doc.contains("replay_large_stream_rss_stays_within_budget"));
    assert!(doc.contains("metrics_endpoint_exposes_transport_and_persistence_counters"));
    assert!(doc.contains("commit_policy_benchmark_reports_p95_p99_against_targets"));
    assert!(doc.contains("scripts/phase02-main-transport-persistence-dod-check.sh"));
    assert!(doc.contains("phase02-main-dod-report.md"));
}
