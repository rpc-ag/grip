use std::fs;

#[test]
fn phase01_devops_delivery_core_doc_covers_tasks_114_through_117_and_runner() {
    let doc = fs::read_to_string("docs/phase01-devops-delivery-core.md")
        .expect("phase01 devops delivery core doc should exist");

    assert!(doc.contains("# Phase 01 DevOps Delivery Core Closure"));
    assert!(doc.contains("`114`"));
    assert!(doc.contains("`115`"));
    assert!(doc.contains("`116`"));
    assert!(doc.contains("`117`"));
    assert!(doc.contains("rust_house_gates_ci"));
    assert!(doc.contains("async_debug_profile_tooling"));
    assert!(doc.contains("feature_profiles_doc"));
    assert!(doc.contains("scripts/phase01-devops-delivery-core-check.sh"));
}
