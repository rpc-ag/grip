use std::fs;

#[test]
fn phase03_property_fuzz_workflow_wires_ci_smoke_nightly_extended_and_failure_artifacts() {
    let workflow = fs::read_to_string(".github/workflows/phase03-property-fuzz-jobs.yml")
        .expect("phase03 property/fuzz jobs workflow should exist");

    assert!(workflow.contains("name: phase03-property-fuzz-jobs"));
    assert!(workflow.contains("pull_request:"));
    assert!(workflow.contains("push:"));
    assert!(workflow.contains("schedule:"));
    assert!(workflow.contains("workflow_dispatch:"));

    assert!(workflow.contains("property-fuzz-ci:"));
    assert!(workflow.contains("property-fuzz-nightly:"));
    assert!(workflow.contains("cargo install cargo-fuzz --locked"));
    assert!(workflow.contains("cargo install cargo-bolero --locked"));

    assert!(workflow.contains("PROPTEST_RNG_SEED=20260214"));
    assert!(workflow.contains("PROPTEST_CASES=256"));
    assert!(workflow.contains("PROPTEST_CASES=2048"));
    assert!(workflow.contains("cargo test --test protocol_state_invariants_proptest"));
    assert!(workflow.contains("scripts/phase03-nightly-parser-fuzz.sh"));
    assert!(workflow.contains("FUZZ_TIME_SECONDS=1"));
    assert!(workflow.contains("FUZZ_TIME_SECONDS=30"));
    assert!(workflow.contains("scripts/phase03-bolero-scenarios.sh"));
    assert!(workflow.contains("BOLERO_RUNS=64"));
    assert!(workflow.contains("BOLERO_RUNS=512"));

    assert!(workflow.contains("ci-artifacts/phase03-property-fuzz/ci-proptest-smoke.log"));
    assert!(workflow.contains("ci-artifacts/phase03-property-fuzz/ci-parser-fuzz-smoke.log"));
    assert!(workflow.contains("ci-artifacts/phase03-property-fuzz/ci-bolero-smoke.log"));
    assert!(workflow.contains("ci-artifacts/phase03-property-fuzz/nightly-proptest-extended.log"));
    assert!(
        workflow.contains("ci-artifacts/phase03-property-fuzz/nightly-parser-fuzz-extended.log")
    );
    assert!(workflow.contains("ci-artifacts/phase03-property-fuzz/nightly-bolero-extended.log"));

    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("if: failure()"));
    assert!(workflow.contains("phase03-property-fuzz-failure-traces-ci"));
    assert!(workflow.contains("phase03-property-fuzz-failure-traces-nightly"));
    assert!(workflow.contains("retention-days: 14"));
}
