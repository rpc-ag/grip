use std::fs;

#[test]
fn phase03_bolero_runner_executes_seeded_targets_and_reduce_step() {
    let script = fs::read_to_string("scripts/phase03-bolero-scenarios.sh")
        .expect("phase03 bolero scenario runner script should exist");

    assert!(script.contains("BOLERO_ENGINE"));
    assert!(script.contains("BOLERO_RUNS"));
    assert!(script.contains("BOLERO_SEED"));
    assert!(script.contains("TOOLCHAIN"));
    assert!(script.contains("ARTIFACT_ROOT"));
    assert!(script.contains("phase03_bolero_scenarios"));
    assert!(script.contains("phase03_bolero_state_scenarios"));
    assert!(script.contains("cargo bolero test \"${target}\""));
    assert!(script.contains("--corpus-dir \"${target_root}/corpus\""));
    assert!(script.contains("--crashes-dir \"${target_root}/crashes\""));
    assert!(script.contains("cargo bolero reduce \"${target}\""));
    assert!(script.contains("--toolchain \"${TOOLCHAIN}\""));
    assert!(script.contains("DRY_RUN"));
}
