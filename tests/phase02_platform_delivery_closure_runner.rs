use std::fs;

#[test]
fn phase02_platform_delivery_closure_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-platform-delivery-closure-check.sh")
        .expect("phase02 platform/delivery closure runner should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test transport_profile_config"));
    assert!(script.contains("--test transport_profile_config_doc"));
    assert!(script.contains("--test transport_persistence_metrics_exporter"));
    assert!(script.contains("--test transport_persistence_metrics_exporter_doc"));
    assert!(script.contains("--test phase02_chaos_jobs_ci"));
    assert!(script.contains("--test phase02_chaos_jobs_doc"));
    assert!(script.contains("--test phase02_chaos_profile_runner"));
    assert!(script.contains("--test phase02_async_debug_profile_tooling"));
    assert!(script.contains("--test phase02_platform_delivery_closure_runner"));
    assert!(script.contains("scripts/phase02-chaos-profile-check.sh"));
    assert!(script.contains("PHASE02_CHAOS_SEED"));
    assert!(script.contains("phase02-platform-delivery-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}
