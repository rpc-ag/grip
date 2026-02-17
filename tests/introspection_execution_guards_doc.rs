use std::fs;

#[test]
fn introspection_execution_guards_doc_covers_timeout_and_cancellation_contract() {
    let doc = fs::read_to_string("docs/introspection-execution-guards.md")
        .expect("introspection execution guards doc should exist");

    assert!(doc.contains("# Introspection Execution Guards (Phase 03)"));
    assert!(doc.contains("src/introspection/execution.rs"));
    assert!(doc.contains("BoundedIntrospectionExecutor"));
    assert!(doc.contains("IntrospectionExecutionConfig"));
    assert!(doc.contains("IntrospectionWorkEstimate"));
    assert!(doc.contains("IntrospectionCancellationToken"));
    assert!(doc.contains("IntrospectionExecutionError"));
    assert!(doc.contains("max_concurrency"));
    assert!(doc.contains("task_timeout"));
    assert!(doc.contains("max_memory_mib"));
    assert!(doc.contains("max_cpu_tokens"));
    assert!(doc.contains("introspection_execution_times_out_long_running_tasks"));
    assert!(doc.contains("introspection_execution_propagates_parent_cancellation_to_child_token"));
    assert!(
        doc.contains("phase03_introspection_budget_guards_enforce_memory_cpu_and_release_behavior")
    );
    assert!(doc.contains("cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards -- --test-threads=1"));
}
