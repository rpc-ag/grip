use std::fs;

#[test]
fn phase04_extension_process_boundary_doc_covers_ipc_sandbox_and_quota_contract() {
    let doc = fs::read_to_string("docs/phase04-extension-process-boundary.md")
        .expect("phase04 extension process boundary doc should exist");

    assert!(doc.contains("# Phase 04 Extension Process-Boundary Contract"));
    assert!(doc.contains("grip.extensibility.process_boundary_contract"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("unix_domain_socket"));
    assert!(doc.contains("invoke_hook"));
    assert!(doc.contains("hook_result"));
    assert!(doc.contains("heartbeat"));
    assert!(doc.contains("shutdown"));
    assert!(doc.contains("audit_event"));
    assert!(doc.contains("20%"));
    assert!(doc.contains("128 MiB"));
    assert!(doc.contains("policy_eval <= 250ms"));
    assert!(doc.contains("other hooks <= 1s"));
    assert!(doc.contains("src/domain/extension_process_boundary.rs"));
    assert!(doc.contains("scripts/phase04-extension-process-boundary-check.sh"));
    assert!(doc.contains("phase04-extension-process-contract.json"));
    assert!(doc.contains("phase04-extension-process-summary.md"));
    assert!(doc.contains(
        "cargo test --test phase04_extension_process_boundary --test phase04_extension_process_boundary_runner --test phase04_extension_process_boundary_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-extension-process-boundary-check.sh"));
}
