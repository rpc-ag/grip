use grip::introspection::execution::{
    BoundedIntrospectionExecutor, IntrospectionBudgetDimension, IntrospectionCancellationToken,
    IntrospectionExecutionConfig, IntrospectionExecutionError, IntrospectionWorkEstimate,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::sleep;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phase03_introspection_budget_guards_enforce_memory_cpu_and_release_behavior() {
    let config = IntrospectionExecutionConfig::new(2, Duration::from_millis(150))
        .expect("config")
        .with_budget_limits(16, 20)
        .expect("budget config");
    let executor = BoundedIntrospectionExecutor::new(config).expect("executor");
    let parent = IntrospectionCancellationToken::new();
    let first_token = parent.child_token();
    let second_token = parent.child_token();

    let (started_tx, started_rx) = oneshot::channel::<()>();
    let first = tokio::spawn({
        let executor = executor.clone();
        async move {
            executor
                .run_with_estimate(
                    &first_token,
                    IntrospectionWorkEstimate::new(12, 15).expect("estimate"),
                    async move {
                        let _ = started_tx.send(());
                        sleep(Duration::from_millis(80)).await;
                        41_u8
                    },
                )
                .await
        }
    });

    started_rx.await.expect("first workload should start");

    let memory_err = executor
        .run_with_estimate(
            &second_token,
            IntrospectionWorkEstimate::new(8, 10).expect("estimate"),
            async { 7_u8 },
        )
        .await
        .expect_err("second workload should be rejected by memory budget");
    assert!(matches!(
        memory_err,
        IntrospectionExecutionError::BudgetExceeded {
            dimension: IntrospectionBudgetDimension::MemoryMiB,
            ..
        }
    ));

    assert_eq!(
        first
            .await
            .expect("join should succeed")
            .expect("first should pass"),
        41
    );

    let cpu_err = executor
        .run_with_estimate(
            &parent.child_token(),
            IntrospectionWorkEstimate::new(4, 25).expect("estimate"),
            async { 9_u8 },
        )
        .await
        .expect_err("cpu budget should reject oversize estimate");
    assert!(matches!(
        cpu_err,
        IntrospectionExecutionError::BudgetExceeded {
            dimension: IntrospectionBudgetDimension::CpuTokens,
            ..
        }
    ));

    let released = executor
        .run_with_estimate(
            &parent.child_token(),
            IntrospectionWorkEstimate::new(8, 10).expect("estimate"),
            async { 99_u8 },
        )
        .await
        .expect("budget reservations should release after completion");
    assert_eq!(released, 99);

    let report = format!(
        "# Phase 03 Introspection Budget Guard Report\n\n- max_concurrency: `{}`\n- task_timeout_ms: `{}`\n- max_memory_mib: `{}`\n- max_cpu_tokens: `{}`\n- rejected_memory_estimate: `8 MiB / 10 tokens`\n- rejected_cpu_estimate: `4 MiB / 25 tokens`\n- post-release-estimate: `8 MiB / 10 tokens`\n",
        config.max_concurrency,
        config.task_timeout.as_millis(),
        config.max_memory_mib,
        config.max_cpu_tokens
    );
    let report_path = env_path(
        "PHASE03_INTROSPECTION_BUDGET_REPORT_PATH",
        "ci-artifacts/phase03-introspection-budget/phase03-introspection-budget-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report dir");
    }
    fs::write(&report_path, report).expect("write report");
    let report_contents = fs::read_to_string(&report_path).expect("read report");
    assert!(report_contents.contains("# Phase 03 Introspection Budget Guard Report"));
    assert!(report_contents.contains("max_memory_mib"));
    assert!(report_contents.contains("max_cpu_tokens"));
}

#[test]
fn introspection_budget_guards_reject_invalid_config_and_estimates() {
    let invalid_memory = IntrospectionExecutionConfig::new(1, Duration::from_millis(1))
        .expect("base config")
        .with_budget_limits(0, 10)
        .expect_err("zero memory budget should be rejected");
    assert_eq!(
        invalid_memory,
        IntrospectionExecutionError::InvalidConfig {
            reason: "max_memory_mib must be >= 1"
        }
    );

    let invalid_cpu = IntrospectionExecutionConfig::new(1, Duration::from_millis(1))
        .expect("base config")
        .with_budget_limits(8, 0)
        .expect_err("zero cpu budget should be rejected");
    assert_eq!(
        invalid_cpu,
        IntrospectionExecutionError::InvalidConfig {
            reason: "max_cpu_tokens must be >= 1"
        }
    );

    let invalid_estimate =
        IntrospectionWorkEstimate::new(0, 1).expect_err("zero memory estimate should be rejected");
    assert_eq!(
        invalid_estimate,
        IntrospectionExecutionError::InvalidWorkEstimate {
            reason: "memory_mib must be >= 1"
        }
    );
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}
