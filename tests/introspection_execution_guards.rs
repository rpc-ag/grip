use grip::introspection::execution::{
    BoundedIntrospectionExecutor, IntrospectionCancellationToken, IntrospectionExecutionConfig,
    IntrospectionExecutionError, DEFAULT_INTROSPECTION_MAX_CONCURRENCY,
};
use std::time::Duration;
use tokio::time::sleep;

#[test]
fn introspection_execution_config_rejects_invalid_values() {
    let err = IntrospectionExecutionConfig::new(0, Duration::from_millis(1))
        .expect_err("zero max_concurrency should be rejected");
    assert_eq!(
        err,
        IntrospectionExecutionError::InvalidConfig {
            reason: "max_concurrency must be >= 1"
        }
    );

    let err = IntrospectionExecutionConfig::new(1, Duration::ZERO)
        .expect_err("zero timeout should be rejected");
    assert_eq!(
        err,
        IntrospectionExecutionError::InvalidConfig {
            reason: "task_timeout must be >= 1ns"
        }
    );

    let default = IntrospectionExecutionConfig::default();
    assert_eq!(
        default.max_concurrency,
        DEFAULT_INTROSPECTION_MAX_CONCURRENCY
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn introspection_execution_times_out_long_running_tasks() {
    let executor = BoundedIntrospectionExecutor::new(
        IntrospectionExecutionConfig::new(2, Duration::from_millis(10))
            .expect("config should be valid"),
    )
    .expect("executor should be constructible");
    let cancellation = IntrospectionCancellationToken::new();

    let err = executor
        .run(&cancellation, async {
            sleep(Duration::from_millis(50)).await;
            7_u8
        })
        .await
        .expect_err("task should time out");

    assert_eq!(err, IntrospectionExecutionError::Timeout { timeout_ms: 10 });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn introspection_execution_propagates_parent_cancellation_to_child_token() {
    let executor = BoundedIntrospectionExecutor::new(
        IntrospectionExecutionConfig::new(2, Duration::from_secs(1))
            .expect("config should be valid"),
    )
    .expect("executor should be constructible");

    let parent = IntrospectionCancellationToken::new();
    let child = parent.child_token();

    let guarded_task = executor.run(&child, async {
        sleep(Duration::from_millis(200)).await;
        42_u8
    });
    tokio::pin!(guarded_task);

    sleep(Duration::from_millis(10)).await;
    parent.cancel();

    let err = guarded_task
        .await
        .expect_err("child token should receive parent cancellation");
    assert_eq!(err, IntrospectionExecutionError::Cancelled);
}
