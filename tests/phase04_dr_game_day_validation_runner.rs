use std::fs;

#[test]
fn phase04_dr_game_day_validation_script_runs_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-dr-game-day-validation.sh")
        .expect("phase04 dr game day validation script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("phase04_dr_game_day_validation"));
    assert!(script.contains("phase04_dr_game_day_validation_runner"));
    assert!(script.contains("phase04_dr_game_day_validation_doc"));
    assert!(script.contains("OSS objectives validated: RTO <= 30m, RPO <= 15m"));
    assert!(script.contains(
        "Enterprise objectives validated: RTO <= 10m, RPO <= 5m"
    ));
    assert!(script.contains("Scheduled cadence validation: PASS"));
    assert!(script.contains("phase04-dr-game-day-report.md"));
}
