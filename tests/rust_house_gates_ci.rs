use std::fs;

#[test]
fn rust_house_gates_workflow_enforces_fmt_clippy_and_test_jobs() {
    let workflow = fs::read_to_string(".github/workflows/rust-house-gates.yml")
        .expect("rust-house-gates workflow should exist");

    assert!(workflow.contains("name: rust-house-gates"));
    assert!(workflow.contains("fmt:"));
    assert!(workflow.contains("clippy:"));
    assert!(workflow.contains("test:"));

    assert!(workflow.contains("cargo fmt --all -- --check"));
    assert!(workflow.contains("cargo clippy --all-targets --all-features -- -D warnings"));
    assert!(workflow.contains("cargo test --profile ci-overflow --all-targets -- --test-threads=1"));
    assert!(workflow.contains("cargo test --profile ci-overflow --test shutdown_coordinator"));
    assert!(workflow.contains("cargo test --profile ci-overflow --test actor_overflow"));
    assert!(workflow.contains("ci-artifacts/shutdown_coordinator.log"));
    assert!(workflow.contains("ci-artifacts/actor_overflow.log"));
    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("if: failure()"));
    assert!(workflow.contains("phase01-shutdown-overflow-traces"));

    let cargo_toml =
        fs::read_to_string("Cargo.toml").expect("Cargo.toml should exist for profile checks");
    assert!(cargo_toml.contains("[profile.ci-overflow]"));
    assert!(cargo_toml.contains("inherits = \"test\""));
    assert!(cargo_toml.contains("overflow-checks = true"));
}
