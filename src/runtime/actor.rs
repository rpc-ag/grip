use crate::error::RuntimeError;
use std::fmt::{self, Display};
use std::future::Future;
use std::pin::Pin;
use tokio::sync::{mpsc, oneshot};

/// Shared identifier set for control-plane workers managed by the runtime.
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

    pub fn task_name(self) -> &'static str {
        match self {
            Self::ConnSupervisor => "conn_supervisor",
            Self::StreamRegistry => "stream_registry",
            Self::PersistenceWorker => "persistence_worker",
            Self::IntrospectionWorker => "introspection_worker",
        }
    }

    pub fn overload_error_code(self) -> &'static str {
        match self {
            Self::ConnSupervisor => "grip::runtime::conn_supervisor_overflow",
            Self::StreamRegistry => "grip::runtime::stream_registry_overflow",
            Self::PersistenceWorker => "grip::runtime::persistence_worker_overflow",
            Self::IntrospectionWorker => "grip::runtime::introspection_worker_overflow",
        }
    }
}

impl Display for WorkerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.task_name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorRuntimeEvent {
    WorkerStarted(WorkerKind),
    WorkerStopped(WorkerKind),
    ShutdownSummary(ShutdownSummary),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownMode {
    Graceful,
    ForcedTimeout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownSummary {
    pub mode: ShutdownMode,
    pub requested_workers: usize,
    pub stopped_workers: usize,
    pub timed_out_workers: Vec<WorkerKind>,
}

/// Runtime lifecycle contract for control-plane actors.
///
/// The default `run` implementation owns the receive loop boundary:
/// it emits startup, waits for shutdown, then emits stop.
pub trait Actor: Send + 'static {
    fn kind(&self) -> WorkerKind;

    fn task_name(&self) -> &'static str {
        self.kind().task_name()
    }

    fn on_start(
        &mut self,
        event_tx: &mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<(), RuntimeError> {
        let _ = event_tx.send(ActorRuntimeEvent::WorkerStarted(self.kind()));
        Ok(())
    }

    fn on_shutdown(&mut self) -> Result<(), RuntimeError> {
        Ok(())
    }

    fn on_stop(
        &mut self,
        event_tx: &mpsc::UnboundedSender<ActorRuntimeEvent>,
    ) -> Result<(), RuntimeError> {
        let _ = event_tx.send(ActorRuntimeEvent::WorkerStopped(self.kind()));
        Ok(())
    }

    fn run(
        mut self,
        shutdown_rx: oneshot::Receiver<()>,
        event_tx: mpsc::UnboundedSender<ActorRuntimeEvent>,
        startup_tx: oneshot::Sender<Result<(), RuntimeError>>,
    ) -> Pin<Box<dyn Future<Output = Result<(), RuntimeError>> + Send>>
    where
        Self: Sized,
    {
        let task_name = self.task_name();
        Box::pin(async move {
            match self.on_start(&event_tx) {
                Ok(()) => {
                    let _ = startup_tx.send(Ok(()));
                }
                Err(source) => {
                    let _ = startup_tx.send(Err(RuntimeError::OperatorFailure {
                        message: format!("actor `{task_name}` failed during startup: {source}"),
                    }));
                    return Err(source);
                }
            }

            let _ = shutdown_rx.await;
            self.on_shutdown()?;
            self.on_stop(&event_tx)?;
            Ok(())
        })
    }
}
