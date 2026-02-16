use std::fs;

#[test]
fn phase04_chaos_suite_doc_covers_dependency_partition_overload_and_runner_contract() {
    let doc = fs::read_to_string("docs/phase04-chaos-suite.md")
        .expect("phase04 chaos suite doc should exist");

    assert!(doc.contains("dependency outage"));
    assert!(doc.contains("region partition"));
    assert!(doc.contains("control-plane overload"));
    assert!(doc.contains("src/domain/chaos_suite.rs"));
    assert!(doc.contains("scripts/phase04-chaos-suite-check.sh"));
    assert!(doc.contains("phase04-chaos-suite-report.md"));
    assert!(doc.contains(
        "cargo test --test phase04_chaos_suite --test phase04_chaos_suite_runner --test phase04_chaos_suite_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-chaos-suite-check.sh"));
}
