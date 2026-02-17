use std::fs;

#[test]
fn phase03_chaos_profile_jobs_workflow_wires_seeded_nightly_pipeline_and_artifacts() {
    let workflow = fs::read_to_string(".github/workflows/phase03-chaos-profile-jobs.yml")
        .expect("phase03 chaos profile jobs workflow should exist");

    assert!(workflow.contains("name: phase03-chaos-profile-jobs"));
    assert!(workflow.contains("schedule:"));
    assert!(workflow.contains("workflow_dispatch:"));
    assert!(workflow.contains("chaos_seed"));
    assert!(workflow.contains("chaos-nightly:"));
    assert!(workflow.contains("scripts/phase03-introspection-resilience-check.sh"));
    assert!(workflow.contains("PHASE03_RESILIENCE_CHAOS_SEED"));
    assert!(workflow.contains("github.event.inputs.chaos_seed"));
    assert!(workflow.contains("ci-artifacts/phase03-chaos-profile/chaos-seed.txt"));
    assert!(workflow.contains("phase03-chaos-profile.log"));
    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("phase03-chaos-profile-artifacts"));
    assert!(workflow.contains("retention-days: 14"));
}
