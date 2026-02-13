use std::fs;

#[test]
fn phase02_chaos_jobs_doc_covers_schedule_commands_and_artifact_retention() {
    let doc = fs::read_to_string("docs/phase02-chaos-jobs.md")
        .expect("phase02 chaos jobs doc should exist");

    assert!(doc.contains("# Phase 02 Chaos Jobs (CI + Nightly)"));
    assert!(doc.contains(".github/workflows/phase02-chaos-jobs.yml"));
    assert!(doc.contains("17 3 * * *"));
    assert!(doc.contains("cargo test --test packet_loss_chaos -- --nocapture"));
    assert!(doc.contains("cargo test --test reconnect_storm_multi_client -- --nocapture"));
    assert!(doc.contains("phase02-chaos-failure-traces-ci"));
    assert!(doc.contains("phase02-chaos-failure-traces-nightly"));
    assert!(doc.contains("retention-days: 14"));
}
