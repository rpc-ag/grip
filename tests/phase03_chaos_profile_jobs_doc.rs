use std::fs;

#[test]
fn phase03_chaos_profile_jobs_doc_covers_seed_capture_replay_and_runner_contract() {
    let doc = fs::read_to_string("docs/phase03-chaos-profile-jobs.md")
        .expect("phase03 chaos profile jobs doc should exist");

    assert!(doc.contains("# Phase 03 Chaos Profile Jobs"));
    assert!(doc.contains(".github/workflows/phase03-chaos-profile-jobs.yml"));
    assert!(doc.contains("phase03-chaos-profile-jobs"));
    assert!(doc.contains("schedule"));
    assert!(doc.contains("workflow_dispatch"));
    assert!(doc.contains("chaos_seed"));
    assert!(doc.contains("PHASE03_RESILIENCE_CHAOS_SEED"));
    assert!(doc.contains("scripts/phase03-introspection-resilience-check.sh"));
    assert!(doc.contains("ci-artifacts/phase03-chaos-profile/chaos-seed.txt"));
}
