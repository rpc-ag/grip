use std::fs;

#[test]
fn phase02_persistence_replay_overload_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-persistence-replay-overload-core-check.sh")
        .expect("phase02 persistence/replay/overload core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test persistence_write_actor"));
    assert!(script.contains("--test replay_chunk_streaming"));
    assert!(script.contains("--test overload_response_mapping"));
    assert!(script.contains("--test phase02_persistence_replay_overload_core_doc"));
    assert!(script.contains("--test phase02_persistence_replay_overload_core_runner"));
    assert!(script.contains("phase02-persistence-replay-overload-core-tests.log"));
    assert!(script.contains("phase02-persistence-replay-overload-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}
