use crate::error::RuntimeError;
use crate::runtime::actor::Actor;
pub use crate::runtime::actor::{ActorRuntimeEvent, WorkerKind};
use crate::runtime::task::spawn_task;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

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

pub struct ActorGraphSupervisor {
    workers: Vec<WorkerHandle>,
}

impl ActorGraphSupervisor {
    pub async fn start(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<Self, RuntimeError> {
        Self::start_with_capacities(event_tx, ActorMailboxCapacities::default()).await
    }

    pub async fn start_with_capacities(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
        capacities: ActorMailboxCapacities,
    ) -> Result<Self, RuntimeError> {
        let mut workers = Vec::with_capacity(WorkerKind::STARTUP_ORDER.len());
        for kind in WorkerKind::STARTUP_ORDER {
            workers.push(
                spawn_worker_for_kind(kind, capacities.for_worker(kind), event_tx.clone()).await?,
            );
        }
        Ok(Self { workers })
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
        for mut worker in self.workers {
            if let Some(shutdown) = worker.shutdown.take() {
                // Sending may fail if worker already exited, which is benign for shutdown.
                let _ = shutdown.send(());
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
        }

        Ok(())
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
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    match kind {
        WorkerKind::ConnSupervisor => spawn_worker(ConnSupervisorActor, capacity, event_tx).await,
        WorkerKind::StreamRegistry => spawn_worker(StreamRegistryActor, capacity, event_tx).await,
        WorkerKind::PersistenceWorker => {
            spawn_worker(PersistenceWorkerActor, capacity, event_tx).await
        }
        WorkerKind::IntrospectionWorker => {
            spawn_worker(IntrospectionWorkerActor, capacity, event_tx).await
        }
    }
}

async fn spawn_worker<A: Actor>(
    actor: A,
    capacity: usize,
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
        actor.run(shutdown_rx, event_tx, started_tx).await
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
