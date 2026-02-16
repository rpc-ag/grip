use std::fs;

#[test]
fn phase03_property_fuzz_jobs_doc_covers_schedule_commands_and_artifact_retention() {
    let doc = fs::read_to_string("docs/phase03-property-fuzz-jobs.md")
        .expect("phase03 property/fuzz jobs doc should exist");

    assert!(doc.contains("# Phase 03 Property/Fuzz Jobs (CI + Nightly)"));
    assert!(doc.contains(".github/workflows/phase03-property-fuzz-jobs.yml"));
    assert!(doc.contains("29 3 * * *"));
    assert!(doc.contains("PROPTEST_RNG_SEED=20260214"));
    assert!(doc.contains("PROPTEST_CASES=256"));
    assert!(doc.contains("PROPTEST_CASES=2048"));
    assert!(doc.contains("scripts/phase03-nightly-parser-fuzz.sh"));
    assert!(doc.contains("FUZZ_TIME_SECONDS=1"));
    assert!(doc.contains("FUZZ_TIME_SECONDS=30"));
    assert!(doc.contains("scripts/phase03-bolero-scenarios.sh"));
    assert!(doc.contains("BOLERO_RUNS=64"));
    assert!(doc.contains("BOLERO_RUNS=512"));
    assert!(doc.contains("phase03-property-fuzz-failure-traces-ci"));
    assert!(doc.contains("phase03-property-fuzz-failure-traces-nightly"));
    assert!(doc.contains("retention-days: 14"));
}
