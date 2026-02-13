use crate::error::RuntimeError;
use crate::runtime::task::spawn_task;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WorkerKind {
    ConnSupervisor,
    StreamRegistry,
    PersistenceWorker,
    IntrospectionWorker,
}

impl WorkerKind {
    pub const STARTUP_ORDER: [Self; 4] = [
        Self::ConnSupervisor,
        Self::StreamRegistry,
        Self::PersistenceWorker,
        Self::IntrospectionWorker,
    ];

    fn task_name(self) -> &'static str {
        match self {
            Self::ConnSupervisor => "conn_supervisor",
            Self::StreamRegistry => "stream_registry",
            Self::PersistenceWorker => "persistence_worker",
            Self::IntrospectionWorker => "introspection_worker",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorRuntimeEvent {
    WorkerStarted(WorkerKind),
    WorkerStopped(WorkerKind),
}

pub struct ActorGraphSupervisor {
    workers: Vec<WorkerHandle>,
}

impl ActorGraphSupervisor {
    pub async fn start(event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>) -> Result<Self, RuntimeError> {
        let mut workers = Vec::with_capacity(WorkerKind::STARTUP_ORDER.len());
        for kind in WorkerKind::STARTUP_ORDER {
            workers.push(spawn_worker(kind, event_tx.clone()).await?);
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
                })?;
        }

        Ok(())
    }
}

struct WorkerHandle {
    kind: WorkerKind,
    shutdown: Option<oneshot::Sender<()>>,
    join: JoinHandle<()>,
}

async fn spawn_worker(
    kind: WorkerKind,
    event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
) -> Result<WorkerHandle, RuntimeError> {
    let (started_tx, started_rx) = oneshot::channel::<()>();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let join = spawn_task(kind.task_name(), async move {
        let _ = event_tx.send(ActorRuntimeEvent::WorkerStarted(kind));
        let _ = started_tx.send(());
        let _ = shutdown_rx.await;
        let _ = event_tx.send(ActorRuntimeEvent::WorkerStopped(kind));
    });

    started_rx.await.map_err(|source| RuntimeError::OperatorFailure {
        message: format!(
            "worker `{}` did not report startup completion: {source}",
            kind.task_name()
        ),
    })?;

    Ok(WorkerHandle {
        kind,
        shutdown: Some(shutdown_tx),
        join,
    })
}
