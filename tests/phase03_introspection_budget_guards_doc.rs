use std::fs;

#[test]
fn phase03_introspection_budget_guards_doc_covers_admission_contract_and_runner() {
    let doc = fs::read_to_string("docs/phase03-introspection-budget-guards.md")
        .expect("phase03 introspection budget guards doc should exist");

    assert!(doc.contains("# Phase 03 Introspection Budget Guards"));
    assert!(doc.contains("src/introspection/execution.rs"));
    assert!(doc.contains("IntrospectionExecutionConfig"));
    assert!(doc.contains("IntrospectionWorkEstimate"));
    assert!(doc.contains("BoundedIntrospectionExecutor"));
    assert!(doc.contains("IntrospectionBudgetDimension"));
    assert!(doc.contains("IntrospectionExecutionError"));
    assert!(doc.contains("max_concurrency"));
    assert!(doc.contains("task_timeout"));
    assert!(doc.contains("max_memory_mib"));
    assert!(doc.contains("max_cpu_tokens"));
    assert!(doc.contains("BudgetExceeded"));
    assert!(doc.contains("Failure-isolation"));
    assert!(doc.contains("scripts/phase03-introspection-budget-guards-check.sh"));
    assert!(doc.contains("phase03-introspection-budget-report.md"));
    assert!(doc.contains(
        "cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase03-introspection-budget-guards-check.sh"));
}
