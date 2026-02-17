use std::fs;

#[test]
fn phase02_chaos_jobs_workflow_wires_ci_nightly_and_failure_artifacts() {
    let workflow = fs::read_to_string(".github/workflows/phase02-chaos-jobs.yml")
        .expect("phase02 chaos jobs workflow should exist");

    assert!(workflow.contains("name: phase02-chaos-jobs"));
    assert!(workflow.contains("pull_request:"));
    assert!(workflow.contains("push:"));
    assert!(workflow.contains("schedule:"));
    assert!(workflow.contains("workflow_dispatch:"));
    assert!(workflow.contains("chaos_seed"));

    assert!(workflow.contains("chaos-ci:"));
    assert!(workflow.contains("chaos-nightly:"));
    assert!(workflow.contains("scripts/phase02-chaos-profile-check.sh"));
    assert!(workflow.contains("PHASE02_CHAOS_SEED"));
    assert!(workflow.contains("github.event.inputs.chaos_seed"));

    assert!(workflow.contains("ci-artifacts/phase02-chaos/ci-phase02-chaos-profile.log"));
    assert!(workflow.contains("ci-artifacts/phase02-chaos/nightly-phase02-chaos-profile.log"));
    assert!(workflow.contains("ci-artifacts/phase02-chaos/ci-chaos-seed.txt"));
    assert!(workflow.contains("ci-artifacts/phase02-chaos/nightly-chaos-seed.txt"));

    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("if: failure()"));
    assert!(workflow.contains("phase02-chaos-failure-traces-ci"));
    assert!(workflow.contains("phase02-chaos-failure-traces-nightly"));
    assert!(workflow.contains("retention-days: 14"));
}
