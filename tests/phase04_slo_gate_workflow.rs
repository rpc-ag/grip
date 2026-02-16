use std::fs;

#[test]
fn phase04_slo_gate_workflow_runs_release_gate_and_blocks_release_candidate_on_failure() {
    let workflow = fs::read_to_string(".github/workflows/phase04-slo-gate.yml")
        .expect("phase04 slo gate workflow should exist");

    assert!(workflow.contains("name: phase04-slo-gate"));
    assert!(workflow.contains("push:"));
    assert!(workflow.contains("workflow_dispatch:"));

    assert!(workflow.contains("release-gate:"));
    assert!(workflow.contains("PHASE04_SLO_SCALE=1"));
    assert!(workflow.contains("PHASE04_LATENCY_P99_MAX_MS=200"));
    assert!(workflow.contains("PHASE04_ERROR_RATE_MAX_BPS=100"));
    assert!(workflow.contains("PHASE04_SATURATION_MAX_BPS=9000"));
    assert!(workflow.contains("PHASE04_COST_MAX_CENTS_PER_MILLION=250"));
    assert!(workflow.contains("bash scripts/phase04-slo-gate-check.sh"));
    assert!(workflow.contains("phase04-slo-gate-failure-traces"));
    assert!(workflow.contains("retention-days: 14"));

    assert!(workflow.contains("release-candidate:"));
    assert!(workflow.contains("needs: release-gate"));
    assert!(workflow.contains("needs.release-gate.result == 'success'"));
}
