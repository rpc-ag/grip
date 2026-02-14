use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

pub const DEFAULT_INTROSPECTION_MAX_CONCURRENCY: usize = 4;
pub const DEFAULT_INTROSPECTION_TASK_TIMEOUT: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrospectionExecutionConfig {
    pub max_concurrency: usize,
    pub task_timeout: Duration,
}

impl IntrospectionExecutionConfig {
    pub fn new(
        max_concurrency: usize,
        task_timeout: Duration,
    ) -> Result<Self, IntrospectionExecutionError> {
        if max_concurrency == 0 {
            return Err(IntrospectionExecutionError::InvalidConfig {
                reason: "max_concurrency must be >= 1",
            });
        }
        if task_timeout.is_zero() {
            return Err(IntrospectionExecutionError::InvalidConfig {
                reason: "task_timeout must be >= 1ns",
            });
        }

        Ok(Self {
            max_concurrency,
            task_timeout,
        })
    }
}

impl Default for IntrospectionExecutionConfig {
    fn default() -> Self {
        Self {
            max_concurrency: DEFAULT_INTROSPECTION_MAX_CONCURRENCY,
            task_timeout: DEFAULT_INTROSPECTION_TASK_TIMEOUT,
        }
    }
}

#[derive(Debug)]
struct CancellationState {
    tx: watch::Sender<bool>,
    _keepalive_rx: watch::Receiver<bool>,
}

#[derive(Debug, Clone)]
pub struct IntrospectionCancellationToken {
    state: Arc<CancellationState>,
}

impl IntrospectionCancellationToken {
    pub fn new() -> Self {
        let (tx, keepalive_rx) = watch::channel(false);
        Self {
            state: Arc::new(CancellationState {
                tx,
                _keepalive_rx: keepalive_rx,
            }),
        }
    }

    pub fn child_token(&self) -> Self {
        self.clone()
    }

    pub fn cancel(&self) {
        let _ = self.state.tx.send(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.state.tx.borrow()
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }

        let mut rx = self.state.tx.subscribe();
        if *rx.borrow_and_update() {
            return;
        }

        while rx.changed().await.is_ok() {
            if *rx.borrow_and_update() {
                return;
            }
        }
    }
}

impl Default for IntrospectionCancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct BoundedIntrospectionExecutor {
    config: IntrospectionExecutionConfig,
    semaphore: Arc<Semaphore>,
}

impl BoundedIntrospectionExecutor {
    pub fn new(config: IntrospectionExecutionConfig) -> Result<Self, IntrospectionExecutionError> {
        let config =
            IntrospectionExecutionConfig::new(config.max_concurrency, config.task_timeout)?;
        Ok(Self {
            config,
            semaphore: Arc::new(Semaphore::new(config.max_concurrency)),
        })
    }

    pub fn config(&self) -> IntrospectionExecutionConfig {
        self.config
    }

    pub async fn run<F, T>(
        &self,
        cancellation: &IntrospectionCancellationToken,
        task: F,
    ) -> Result<T, IntrospectionExecutionError>
    where
        F: Future<Output = T>,
    {
        let _permit = self.acquire_slot(cancellation).await?;

        tokio::select! {
            _ = cancellation.cancelled() => Err(IntrospectionExecutionError::Cancelled),
            timed = timeout(self.config.task_timeout, task) => match timed {
                Ok(output) => Ok(output),
                Err(_) => Err(IntrospectionExecutionError::Timeout {
                    timeout_ms: duration_to_timeout_ms(self.config.task_timeout),
                }),
            },
        }
    }

    async fn acquire_slot(
        &self,
        cancellation: &IntrospectionCancellationToken,
    ) -> Result<OwnedSemaphorePermit, IntrospectionExecutionError> {
        tokio::select! {
            _ = cancellation.cancelled() => Err(IntrospectionExecutionError::Cancelled),
            permit = self.semaphore.clone().acquire_owned() => permit.map_err(|_| IntrospectionExecutionError::ExecutorUnavailable),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IntrospectionExecutionError {
    #[error("invalid introspection execution config: {reason}")]
    InvalidConfig { reason: &'static str },
    #[error("introspection execution cancelled")]
    Cancelled,
    #[error("introspection execution timed out after {timeout_ms}ms")]
    Timeout { timeout_ms: u64 },
    #[error("introspection execution engine unavailable")]
    ExecutorUnavailable,
}

fn duration_to_timeout_ms(duration: Duration) -> u64 {
    let millis = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
    millis.max(1)
}
