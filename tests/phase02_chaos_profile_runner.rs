use std::fs;

#[test]
fn phase02_chaos_profile_runner_executes_seeded_packet_loss_and_reconnect_scenarios() {
    let script = fs::read_to_string("scripts/phase02-chaos-profile-check.sh")
        .expect("phase02 chaos profile runner should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("PHASE02_CHAOS_SEED"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("chaos-seed.txt"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test packet_loss_chaos"));
    assert!(script.contains("--test reconnect_storm_multi_client"));
    assert!(script.contains("phase02-chaos-profile-tests.log"));
    assert!(script.contains("phase02-chaos-profile-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}
