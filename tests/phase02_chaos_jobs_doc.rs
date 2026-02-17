use std::fs;

#[test]
fn phase02_chaos_jobs_doc_covers_schedule_commands_and_artifact_retention() {
    let doc = fs::read_to_string("docs/phase02-chaos-jobs.md")
        .expect("phase02 chaos jobs doc should exist");

    assert!(doc.contains("# Phase 02 Chaos Jobs (CI + Nightly)"));
    assert!(doc.contains(".github/workflows/phase02-chaos-jobs.yml"));
    assert!(doc.contains("17 3 * * *"));
    assert!(doc.contains("chaos_seed"));
    assert!(doc.contains("PHASE02_CHAOS_SEED"));
    assert!(doc.contains("scripts/phase02-chaos-profile-check.sh"));
    assert!(doc.contains("packet_loss_chaos"));
    assert!(doc.contains("reconnect_storm_multi_client"));
    assert!(doc.contains("ci-chaos-seed.txt"));
    assert!(doc.contains("nightly-chaos-seed.txt"));
    assert!(doc.contains("chaos-seed.txt"));
    assert!(doc.contains("phase02-chaos-failure-traces-ci"));
    assert!(doc.contains("phase02-chaos-failure-traces-nightly"));
    assert!(doc.contains("ci-phase02-chaos-profile.log"));
    assert!(doc.contains("nightly-phase02-chaos-profile.log"));
    assert!(doc.contains("phase02-chaos-profile-tests.log"));
    assert!(doc.contains("phase02-chaos-profile-report.md"));
    assert!(doc.contains("retention-days: 14"));
}
