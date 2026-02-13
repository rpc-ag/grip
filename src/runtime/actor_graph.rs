use crate::error::RuntimeError;
use crate::runtime::actor::Actor;
pub use crate::runtime::actor::{ActorRuntimeEvent, ShutdownMode, ShutdownSummary, WorkerKind};
use crate::runtime::task::spawn_task;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{timeout, Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxCapacityProfile {
    Dev,
    Default,
    HighThroughput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorMailboxCapacities {
    pub conn_supervisor: usize,
    pub stream_registry: usize,
    pub persistence_worker: usize,
    pub introspection_worker: usize,
}

impl ActorMailboxCapacities {
    pub fn for_profile(profile: MailboxCapacityProfile) -> Self {
        match profile {
            MailboxCapacityProfile::Dev => Self {
                conn_supervisor: 128,
                stream_registry: 256,
                persistence_worker: 256,
                introspection_worker: 64,
            },
            MailboxCapacityProfile::Default => Self {
                conn_supervisor: 512,
                stream_registry: 1024,
                persistence_worker: 1024,
                introspection_worker: 256,
            },
            MailboxCapacityProfile::HighThroughput => Self {
                conn_supervisor: 2048,
                stream_registry: 4096,
                persistence_worker: 4096,
                introspection_worker: 1024,
            },
        }
    }

    pub fn for_worker(self, worker: WorkerKind) -> usize {
        match worker {
            WorkerKind::ConnSupervisor => self.conn_supervisor,
            WorkerKind::StreamRegistry => self.stream_registry,
            WorkerKind::PersistenceWorker => self.persistence_worker,
            WorkerKind::IntrospectionWorker => self.introspection_worker,
        }
    }
}

impl Default for ActorMailboxCapacities {
    fn default() -> Self {
        Self::for_profile(MailboxCapacityProfile::Default)
    }
}

#[derive(Debug, Clone)]
pub struct ActorGraphOptions {
    pub shutdown_grace_period: Duration,
    pub ignore_shutdown_workers: Vec<WorkerKind>,
}

impl ActorGraphOptions {
    fn ignores_shutdown(&self, worker: WorkerKind) -> bool {
        self.ignore_shutdown_workers.contains(&worker)
    }
}

impl Default for ActorGraphOptions {
    fn default() -> Self {
        Self {
            shutdown_grace_period: Duration::from_secs(5),
            ignore_shutdown_workers: Vec::new(),
        }
    }
}

pub struct ActorGraphSupervisor {
    workers: Vec<WorkerHandle>,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
    shutdown_coordinator: ShutdownCoordinator,
}

impl ActorGraphSupervisor {
    pub async fn start(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<Self, RuntimeError> {
        Self::start_with_options(
            event_tx,
            ActorMailboxCapacities::default(),
            ActorGraphOptions::default(),
        )
        .await
    }

    pub async fn start_with_capacities(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
        capacities: ActorMailboxCapacities,
    ) -> Result<Self, RuntimeError> {
        Self::start_with_options(event_tx, capacities, ActorGraphOptions::default()).await
    }

    pub async fn start_with_options(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
        capacities: ActorMailboxCapacities,
        options: ActorGraphOptions,
    ) -> Result<Self, RuntimeError> {
        let mut workers = Vec::with_capacity(WorkerKind::STARTUP_ORDER.len());
        for kind in WorkerKind::STARTUP_ORDER {
            workers.push(
                spawn_worker_for_kind(
                    kind,
                    capacities.for_worker(kind),
                    options.ignores_shutdown(kind),
                    event_tx.clone(),
                )
                .await?,
            );
        }
        Ok(Self {
            workers,
            event_tx,
            shutdown_coordinator: ShutdownCoordinator {
                grace_period: options.shutdown_grace_period,
            },
        })
    }

    pub fn try_send_control(&self, worker_kind: WorkerKind) -> Result<(), RuntimeError> {
        let worker = self
            .workers
            .iter()
            .find(|worker| worker.kind == worker_kind)
            .ok_or_else(|| RuntimeError::OperatorFailure {
                message: format!(
                    "cannot send control message because actor `{}` is not registered",
                    worker_kind.task_name()
                ),
            })?;

        worker
            .control_tx
            .try_send(WorkerControlMessage::Probe)
            .map_err(|source| match source {
                mpsc::error::TrySendError::Full(_) => RuntimeError::MailboxOverflow {
                    actor: worker_kind,
                    capacity: worker.capacity,
                },
                mpsc::error::TrySendError::Closed(_) => RuntimeError::OperatorFailure {
                    message: format!(
                        "cannot send control message because actor `{}` mailbox is closed",
                        worker_kind.task_name()
                    ),
                },
            })
    }

    pub async fn shutdown(self) -> Result<(), RuntimeError> {
        self.shutdown_coordinator
            .shutdown(self.workers, &self.event_tx)
            .await
    }
}

#[derive(Debug, Clone, Copy)]
struct ShutdownCoordinator {
    grace_period: Duration,
}

impl ShutdownCoordinator {
    async fn wait_for_workers_to_finish(workers: &[WorkerHandle]) {
        loop {
            if workers.iter().all(|worker| worker.join.is_finished()) {
                break;
            }
            tokio::task::yield_now().await;
        }
    }

    async fn shutdown(
        self,
        mut workers: Vec<WorkerHandle>,
        event_tx: &mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<(), RuntimeError> {
        let requested_workers = workers.len();

        // Cancellation fanout: all workers receive shutdown concurrently before draining.
        for worker in &mut workers {
            if let Some(shutdown) = worker.shutdown.take() {
                // Sending may fail if worker already exited, which is benign for shutdown.
                let _ = shutdown.send(());
            }
        }

        // Deadline-bounded drain across all workers with a shared grace-period budget.
        let _ = timeout(
            self.grace_period,
            Self::wait_for_workers_to_finish(&workers),
        )
        .await;
        let mut stopped_workers = 0usize;
        let mut timed_out_workers = Vec::new();

        for worker in workers {
            if !worker.join.is_finished() {
                worker.join.abort();
                let _ = worker.join.await;
                timed_out_workers.push(worker.kind);
                continue;
            }

            worker
                .join
                .await
                .map_err(|source| RuntimeError::OperatorFailure {
                    message: format!(
                        "worker `{}` failed to join cleanly: {source}",
                        worker.kind.task_name()
                    ),
                })?
                .map_err(|source| RuntimeError::OperatorFailure {
                    message: format!(
                        "worker `{}` exited with runtime error: {source}",
                        worker.kind.task_name()
                    ),
                })?;
            stopped_workers += 1;
        }

        let mode = if timed_out_workers.is_empty() {
            ShutdownMode::Graceful
        } else {
            ShutdownMode::ForcedTimeout
        };
        let summary = ShutdownSummary {
            mode,
            requested_workers,
            stopped_workers,
            timed_out_workers: timed_out_workers.clone(),
        };
        let _ = event_tx.send(ActorRuntimeEvent::ShutdownSummary(summary));

        if timed_out_workers.is_empty() {
            Ok(())
        } else {
            let deadline_ms = u64::try_from(self.grace_period.as_millis()).unwrap_or(u64::MAX);
            Err(RuntimeError::ShutdownTimeout {
                deadline_ms,
                timed_out_workers,
            })
        }
    }
}

struct WorkerHandle {
    kind: WorkerKind,
    capacity: usize,
    control_tx: mpsc::Sender<WorkerControlMessage>,
    shutdown: Option<oneshot::Sender<()>>,
    join: JoinHandle<Result<(), RuntimeError>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerControlMessage {
    Probe,
}

async fn spawn_worker_for_kind(
    kind: WorkerKind,
    capacity: usize,
    ignore_shutdown: bool,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    match kind {
        WorkerKind::ConnSupervisor => {
            spawn_worker(ConnSupervisorActor, capacity, ignore_shutdown, event_tx).await
        }
        WorkerKind::StreamRegistry => {
            spawn_worker(StreamRegistryActor, capacity, ignore_shutdown, event_tx).await
        }
        WorkerKind::PersistenceWorker => {
            spawn_worker(PersistenceWorkerActor, capacity, ignore_shutdown, event_tx).await
        }
        WorkerKind::IntrospectionWorker => {
            spawn_worker(
                IntrospectionWorkerActor,
                capacity,
                ignore_shutdown,
                event_tx,
            )
            .await
        }
    }
}

async fn spawn_worker<A: Actor>(
    actor: A,
    capacity: usize,
    ignore_shutdown: bool,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    let kind = actor.kind();
    let task_name = actor.task_name();
    let (started_tx, started_rx) = oneshot::channel::<Result<(), RuntimeError>>();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let (control_tx, control_rx) = mpsc::channel::<WorkerControlMessage>(capacity);

    let join = spawn_task(task_name, async move {
        // Keep the receiver alive so backpressure can be enforced deterministically.
        let _control_rx = control_rx;
        if ignore_shutdown {
            let mut actor = actor;
            match actor.on_start(&event_tx) {
                Ok(()) => {
                    let _ = started_tx.send(Ok(()));
                }
                Err(source) => {
                    let _ = started_tx.send(Err(RuntimeError::OperatorFailure {
                        message: format!("actor `{task_name}` failed during startup: {source}"),
                    }));
                    return Err(source);
                }
            }
            std::future::pending::<Result<(), RuntimeError>>().await
        } else {
            actor.run(shutdown_rx, event_tx, started_tx).await
        }
    });

    let startup_result = started_rx
        .await
        .map_err(|source| RuntimeError::OperatorFailure {
            message: format!(
                "worker `{}` did not report startup completion: {source}",
                task_name
            ),
        })?;
    startup_result?;

    Ok(WorkerHandle {
        kind,
        capacity,
        control_tx,
        shutdown: Some(shutdown_tx),
        join,
    })
}

#[derive(Debug, Default)]
struct ConnSupervisorActor;

#[derive(Debug, Default)]
struct StreamRegistryActor;

#[derive(Debug, Default)]
struct PersistenceWorkerActor;

#[derive(Debug, Default)]
struct IntrospectionWorkerActor;

impl Actor for ConnSupervisorActor {
    fn kind(&self) -> WorkerKind {
        WorkerKind::ConnSupervisor
    }
}

impl Actor for StreamRegistryActor {
    fn kind(&self) -> WorkerKind {
        WorkerKind::StreamRegistry
    }
}

impl Actor for PersistenceWorkerActor {
    fn kind(&self) -> WorkerKind {
        WorkerKind::PersistenceWorker
    }
}

impl Actor for IntrospectionWorkerActor {
    fn kind(&self) -> WorkerKind {
        WorkerKind::IntrospectionWorker
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_actor_impl<T: Actor>() {}

    #[test]
    fn core_workers_compile_against_actor_trait() {
        assert_actor_impl::<ConnSupervisorActor>();
        assert_actor_impl::<StreamRegistryActor>();
        assert_actor_impl::<PersistenceWorkerActor>();
        assert_actor_impl::<IntrospectionWorkerActor>();
    }

    #[test]
    fn capacity_presets_match_cto_defaults() {
        let dev = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::Dev);
        assert_eq!(dev.conn_supervisor, 128);
        assert_eq!(dev.stream_registry, 256);
        assert_eq!(dev.persistence_worker, 256);
        assert_eq!(dev.introspection_worker, 64);

        let default = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::Default);
        assert_eq!(default.conn_supervisor, 512);
        assert_eq!(default.stream_registry, 1024);
        assert_eq!(default.persistence_worker, 1024);
        assert_eq!(default.introspection_worker, 256);

        let high = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::HighThroughput);
        assert_eq!(high.conn_supervisor, 2048);
        assert_eq!(high.stream_registry, 4096);
        assert_eq!(high.persistence_worker, 4096);
        assert_eq!(high.introspection_worker, 1024);
    }
}
