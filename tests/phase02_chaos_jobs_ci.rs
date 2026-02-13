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

    assert!(workflow.contains("chaos-ci:"));
    assert!(workflow.contains("chaos-nightly:"));
    assert!(workflow.contains("cargo test --test packet_loss_chaos"));
    assert!(workflow.contains("cargo test --test reconnect_storm_multi_client"));

    assert!(workflow.contains("ci-artifacts/phase02-chaos/ci-packet_loss_chaos.log"));
    assert!(workflow.contains("ci-artifacts/phase02-chaos/ci-reconnect_storm_multi_client.log"));
    assert!(workflow.contains("ci-artifacts/phase02-chaos/nightly-packet_loss_chaos.log"));
    assert!(workflow.contains(
        "ci-artifacts/phase02-chaos/nightly-reconnect_storm_multi_client.log"
    ));

    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("if: failure()"));
    assert!(workflow.contains("phase02-chaos-failure-traces-ci"));
    assert!(workflow.contains("phase02-chaos-failure-traces-nightly"));
    assert!(workflow.contains("retention-days: 14"));
}
