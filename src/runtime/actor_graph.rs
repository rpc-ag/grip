use crate::error::RuntimeError;
use crate::runtime::actor::Actor;
pub use crate::runtime::actor::{ActorRuntimeEvent, WorkerKind};
use crate::runtime::task::spawn_task;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

pub struct ActorGraphSupervisor {
    workers: Vec<WorkerHandle>,
}

impl ActorGraphSupervisor {
    pub async fn start(
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<Self, RuntimeError> {
        let mut workers = Vec::with_capacity(WorkerKind::STARTUP_ORDER.len());
        for kind in WorkerKind::STARTUP_ORDER {
            workers.push(spawn_worker_for_kind(kind, event_tx.clone()).await?);
        }
        Ok(Self { workers })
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
    shutdown: Option<oneshot::Sender<()>>,
    join: JoinHandle<Result<(), RuntimeError>>,
}

async fn spawn_worker_for_kind(
    kind: WorkerKind,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    match kind {
        WorkerKind::ConnSupervisor => spawn_worker(ConnSupervisorActor, event_tx).await,
        WorkerKind::StreamRegistry => spawn_worker(StreamRegistryActor, event_tx).await,
        WorkerKind::PersistenceWorker => spawn_worker(PersistenceWorkerActor, event_tx).await,
        WorkerKind::IntrospectionWorker => spawn_worker(IntrospectionWorkerActor, event_tx).await,
    }
}

async fn spawn_worker<A: Actor>(
    actor: A,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    let kind = actor.kind();
    let task_name = actor.task_name();
    let (started_tx, started_rx) = oneshot::channel::<Result<(), RuntimeError>>();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let join = spawn_task(task_name, actor.run(shutdown_rx, event_tx, started_tx));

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
}
