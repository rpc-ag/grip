use std::fmt;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

pub const DEFAULT_INTROSPECTION_MAX_CONCURRENCY: usize = 4;
pub const DEFAULT_INTROSPECTION_TASK_TIMEOUT: Duration = Duration::from_millis(50);
pub const DEFAULT_INTROSPECTION_MAX_MEMORY_MIB: u64 = 256;
pub const DEFAULT_INTROSPECTION_MAX_CPU_TOKENS: u16 = 100;
pub const DEFAULT_INTROSPECTION_WORK_MEMORY_MIB: u64 = 8;
pub const DEFAULT_INTROSPECTION_WORK_CPU_TOKENS: u16 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrospectionExecutionConfig {
    pub max_concurrency: usize,
    pub task_timeout: Duration,
    pub max_memory_mib: u64,
    pub max_cpu_tokens: u16,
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

        validate_budget_limits(
            DEFAULT_INTROSPECTION_MAX_MEMORY_MIB,
            DEFAULT_INTROSPECTION_MAX_CPU_TOKENS,
        )?;

        Ok(Self {
            max_concurrency,
            task_timeout,
            max_memory_mib: DEFAULT_INTROSPECTION_MAX_MEMORY_MIB,
            max_cpu_tokens: DEFAULT_INTROSPECTION_MAX_CPU_TOKENS,
        })
    }

    pub fn with_budget_limits(
        mut self,
        max_memory_mib: u64,
        max_cpu_tokens: u16,
    ) -> Result<Self, IntrospectionExecutionError> {
        validate_budget_limits(max_memory_mib, max_cpu_tokens)?;
        self.max_memory_mib = max_memory_mib;
        self.max_cpu_tokens = max_cpu_tokens;
        Ok(self)
    }
}

impl Default for IntrospectionExecutionConfig {
    fn default() -> Self {
        Self {
            max_concurrency: DEFAULT_INTROSPECTION_MAX_CONCURRENCY,
            task_timeout: DEFAULT_INTROSPECTION_TASK_TIMEOUT,
            max_memory_mib: DEFAULT_INTROSPECTION_MAX_MEMORY_MIB,
            max_cpu_tokens: DEFAULT_INTROSPECTION_MAX_CPU_TOKENS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrospectionWorkEstimate {
    memory_mib: u64,
    cpu_tokens: u16,
}

impl IntrospectionWorkEstimate {
    pub fn new(memory_mib: u64, cpu_tokens: u16) -> Result<Self, IntrospectionExecutionError> {
        if memory_mib == 0 {
            return Err(IntrospectionExecutionError::InvalidWorkEstimate {
                reason: "memory_mib must be >= 1",
            });
        }
        if cpu_tokens == 0 {
            return Err(IntrospectionExecutionError::InvalidWorkEstimate {
                reason: "cpu_tokens must be >= 1",
            });
        }

        Ok(Self {
            memory_mib,
            cpu_tokens,
        })
    }

    pub const fn memory_mib(self) -> u64 {
        self.memory_mib
    }

    pub const fn cpu_tokens(self) -> u16 {
        self.cpu_tokens
    }
}

impl Default for IntrospectionWorkEstimate {
    fn default() -> Self {
        Self {
            memory_mib: DEFAULT_INTROSPECTION_WORK_MEMORY_MIB,
            cpu_tokens: DEFAULT_INTROSPECTION_WORK_CPU_TOKENS,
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
    in_use_memory_mib: Arc<AtomicU64>,
    in_use_cpu_tokens: Arc<AtomicU64>,
}

impl BoundedIntrospectionExecutor {
    pub fn new(config: IntrospectionExecutionConfig) -> Result<Self, IntrospectionExecutionError> {
        let config =
            IntrospectionExecutionConfig::new(config.max_concurrency, config.task_timeout)?
                .with_budget_limits(config.max_memory_mib, config.max_cpu_tokens)?;
        Ok(Self {
            config,
            semaphore: Arc::new(Semaphore::new(config.max_concurrency)),
            in_use_memory_mib: Arc::new(AtomicU64::new(0)),
            in_use_cpu_tokens: Arc::new(AtomicU64::new(0)),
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
        self.run_with_estimate(cancellation, IntrospectionWorkEstimate::default(), task)
            .await
    }

    pub async fn run_with_estimate<F, T>(
        &self,
        cancellation: &IntrospectionCancellationToken,
        estimate: IntrospectionWorkEstimate,
        task: F,
    ) -> Result<T, IntrospectionExecutionError>
    where
        F: Future<Output = T>,
    {
        let _permit = self.acquire_slot(cancellation).await?;
        let _budget_reservation = self.reserve_budget(estimate)?;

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

    fn reserve_budget(
        &self,
        estimate: IntrospectionWorkEstimate,
    ) -> Result<IntrospectionBudgetReservation, IntrospectionExecutionError> {
        let requested_memory_mib = estimate.memory_mib();
        let requested_cpu_tokens = u64::from(estimate.cpu_tokens());

        Self::reserve_dimension(
            &self.in_use_memory_mib,
            requested_memory_mib,
            self.config.max_memory_mib,
            IntrospectionBudgetDimension::MemoryMiB,
        )?;
        if let Err(error) = Self::reserve_dimension(
            &self.in_use_cpu_tokens,
            requested_cpu_tokens,
            u64::from(self.config.max_cpu_tokens),
            IntrospectionBudgetDimension::CpuTokens,
        ) {
            Self::release_dimension(&self.in_use_memory_mib, requested_memory_mib);
            return Err(error);
        }

        Ok(IntrospectionBudgetReservation {
            reserved_memory_mib: requested_memory_mib,
            reserved_cpu_tokens: requested_cpu_tokens,
            in_use_memory_mib: Arc::clone(&self.in_use_memory_mib),
            in_use_cpu_tokens: Arc::clone(&self.in_use_cpu_tokens),
        })
    }

    fn reserve_dimension(
        in_use: &AtomicU64,
        requested: u64,
        limit: u64,
        dimension: IntrospectionBudgetDimension,
    ) -> Result<(), IntrospectionExecutionError> {
        let mut current = in_use.load(Ordering::Acquire);
        loop {
            let available = limit.saturating_sub(current);
            if requested > available {
                return Err(IntrospectionExecutionError::BudgetExceeded {
                    dimension,
                    requested,
                    available,
                    limit,
                });
            }
            let next = current + requested;
            match in_use.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return Ok(()),
                Err(observed) => current = observed,
            }
        }
    }

    fn release_dimension(in_use: &AtomicU64, released: u64) {
        if released == 0 {
            return;
        }

        let mut current = in_use.load(Ordering::Acquire);
        loop {
            let next = current.saturating_sub(released);
            match in_use.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return,
                Err(observed) => current = observed,
            }
        }
    }
}

#[derive(Debug)]
struct IntrospectionBudgetReservation {
    reserved_memory_mib: u64,
    reserved_cpu_tokens: u64,
    in_use_memory_mib: Arc<AtomicU64>,
    in_use_cpu_tokens: Arc<AtomicU64>,
}

impl Drop for IntrospectionBudgetReservation {
    fn drop(&mut self) {
        BoundedIntrospectionExecutor::release_dimension(
            &self.in_use_memory_mib,
            self.reserved_memory_mib,
        );
        BoundedIntrospectionExecutor::release_dimension(
            &self.in_use_cpu_tokens,
            self.reserved_cpu_tokens,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrospectionBudgetDimension {
    MemoryMiB,
    CpuTokens,
}

impl IntrospectionBudgetDimension {
    fn as_str(self) -> &'static str {
        match self {
            Self::MemoryMiB => "memory_mib",
            Self::CpuTokens => "cpu_tokens",
        }
    }
}

impl fmt::Display for IntrospectionBudgetDimension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IntrospectionExecutionError {
    #[error("invalid introspection execution config: {reason}")]
    InvalidConfig { reason: &'static str },
    #[error("invalid introspection work estimate: {reason}")]
    InvalidWorkEstimate { reason: &'static str },
    #[error("introspection execution cancelled")]
    Cancelled,
    #[error("introspection execution timed out after {timeout_ms}ms")]
    Timeout { timeout_ms: u64 },
    #[error(
        "introspection budget exceeded for {dimension}: requested={requested}, available={available}, limit={limit}"
    )]
    BudgetExceeded {
        dimension: IntrospectionBudgetDimension,
        requested: u64,
        available: u64,
        limit: u64,
    },
    #[error("introspection execution engine unavailable")]
    ExecutorUnavailable,
}

fn duration_to_timeout_ms(duration: Duration) -> u64 {
    let millis = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
    millis.max(1)
}

fn validate_budget_limits(
    max_memory_mib: u64,
    max_cpu_tokens: u16,
) -> Result<(), IntrospectionExecutionError> {
    if max_memory_mib == 0 {
        return Err(IntrospectionExecutionError::InvalidConfig {
            reason: "max_memory_mib must be >= 1",
        });
    }
    if max_cpu_tokens == 0 {
        return Err(IntrospectionExecutionError::InvalidConfig {
            reason: "max_cpu_tokens must be >= 1",
        });
    }
    Ok(())
}
