use std::fs;

#[test]
fn phase01_runtime_diagnostics_instrumentation_core_doc_covers_tasks_97_and_98_and_runner() {
    let doc = fs::read_to_string("docs/phase01-runtime-diagnostics-instrumentation-core.md")
        .expect("phase01 runtime diagnostics+instrumentation doc should exist");

    assert!(doc.contains("# Phase 01 Runtime Diagnostics + Instrumentation Core Closure"));
    assert!(doc.contains("`97`"));
    assert!(doc.contains("`98`"));
    assert!(doc.contains("error_taxonomy"));
    assert!(doc.contains("error_taxonomy_doc"));
    assert!(doc.contains("operator_error_snapshot"));
    assert!(doc.contains("runtime_diagnostics_metadata"));
    assert!(doc.contains("spawn_instrumentation"));
    assert!(doc.contains("spawn_instrumentation_doc"));
    assert!(doc.contains("scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh"));
}
