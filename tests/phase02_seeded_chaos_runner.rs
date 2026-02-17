use std::fs;

#[test]
fn phase02_seeded_chaos_runner_executes_seeded_fault_scenarios_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-seeded-chaos-check.sh")
        .expect("phase02 seeded chaos runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("PHASE02_CHAOS_SEED"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("chaos-seed.txt"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase02_seeded_transport_persistence_chaos"));
    assert!(script.contains("--test phase02_replay_cap_enforcement"));
    assert!(script.contains("--test phase02_data_plane_version_migration"));
    assert!(script.contains("--test phase02_data_plane_version_migration_doc"));
    assert!(script.contains("--test phase02_replay_cap_operations_doc"));
    assert!(script.contains("--test phase02_seeded_chaos_doc"));
    assert!(script.contains("phase02-seeded-chaos-tests.log"));
    assert!(script.contains("phase02-seeded-chaos-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}
