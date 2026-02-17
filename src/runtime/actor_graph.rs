use crate::error::RuntimeError;
use crate::profile::CONFIG_PATH_ENV_VAR;
use crate::runtime::actor::Actor;
pub use crate::runtime::actor::{ActorRuntimeEvent, ShutdownMode, ShutdownSummary, WorkerKind};
use crate::runtime::mailbox_mode::{MailboxMode, MailboxModeState};
use crate::runtime::overload::{action_for_boundary, OverloadAction, OverloadBoundary};
use crate::runtime::supervision::{decision_for_worker_failure, SupervisionDecision};
use crate::runtime::task::spawn_task;
use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{timeout, Duration};

pub const MAILBOX_CAPACITY_PROFILE_ENV_VAR: &str = "GRIP_MAILBOX_CAPACITY_PROFILE";
const DEFAULT_CONFIG_PATH: &str = "grip.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxCapacityProfile {
    Dev,
    Default,
    HighThroughput,
}

impl MailboxCapacityProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Default => "default",
            Self::HighThroughput => "high-throughput",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxCapacityProfileSource {
    Cli,
    Env,
    Config,
    Default,
}

impl MailboxCapacityProfileSource {
    fn label(self) -> &'static str {
        match self {
            Self::Cli => "--mailbox-capacity-profile",
            Self::Env => MAILBOX_CAPACITY_PROFILE_ENV_VAR,
            Self::Config => "config file",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedMailboxCapacityProfile {
    pub profile: MailboxCapacityProfile,
    pub source: MailboxCapacityProfileSource,
}

#[derive(Debug, Error)]
pub enum MailboxCapacityConfigError {
    #[error("unknown mailbox capacity profile `{value}` from {origin}")]
    UnknownProfile { value: String, origin: &'static str },
    #[error("mailbox capacity config file `{0}` was not found")]
    ConfigNotFound(String),
    #[error("failed to read mailbox capacity config file `{0}`")]
    ConfigRead(String, #[source] std::io::Error),
    #[error("failed to parse mailbox capacity config file `{0}`")]
    ConfigParse(String, #[source] toml::de::Error),
}

#[derive(Debug, Deserialize)]
struct MailboxCapacityConfigFile {
    mailbox_capacity_profile: Option<String>,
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

pub fn resolve_mailbox_capacity_profile(
    cli_profile: Option<&str>,
) -> Result<ResolvedMailboxCapacityProfile, MailboxCapacityConfigError> {
    if let Some(cli_value) = cli_profile {
        return parse_mailbox_capacity_profile(cli_value, MailboxCapacityProfileSource::Cli);
    }

    if let Ok(env_value) = env::var(MAILBOX_CAPACITY_PROFILE_ENV_VAR) {
        return parse_mailbox_capacity_profile(&env_value, MailboxCapacityProfileSource::Env);
    }

    if let Some(config_value) = load_config_mailbox_capacity_profile()? {
        return parse_mailbox_capacity_profile(&config_value, MailboxCapacityProfileSource::Config);
    }

    Ok(ResolvedMailboxCapacityProfile {
        profile: MailboxCapacityProfile::Default,
        source: MailboxCapacityProfileSource::Default,
    })
}

pub fn resolve_mailbox_capacities(
    cli_profile: Option<&str>,
) -> Result<ActorMailboxCapacities, MailboxCapacityConfigError> {
    let resolved = resolve_mailbox_capacity_profile(cli_profile)?;
    Ok(ActorMailboxCapacities::for_profile(resolved.profile))
}

pub fn load_mailbox_capacities_from_path(
    config_path: impl AsRef<Path>,
) -> Result<ActorMailboxCapacities, MailboxCapacityConfigError> {
    let config_path = config_path.as_ref();
    let path_string = config_path.display().to_string();
    let content = std::fs::read_to_string(config_path)
        .map_err(|source| MailboxCapacityConfigError::ConfigRead(path_string.clone(), source))?;
    let parsed: MailboxCapacityConfigFile = toml::from_str(&content)
        .map_err(|source| MailboxCapacityConfigError::ConfigParse(path_string, source))?;

    match parsed.mailbox_capacity_profile {
        Some(profile) => {
            let resolved =
                parse_mailbox_capacity_profile(&profile, MailboxCapacityProfileSource::Config)?;
            Ok(ActorMailboxCapacities::for_profile(resolved.profile))
        }
        None => Ok(ActorMailboxCapacities::default()),
    }
}

fn load_config_mailbox_capacity_profile() -> Result<Option<String>, MailboxCapacityConfigError> {
    let explicit_path = env::var(CONFIG_PATH_ENV_VAR)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    let path = explicit_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH));

    if !path.exists() {
        if explicit_path.is_some() {
            return Err(MailboxCapacityConfigError::ConfigNotFound(
                path.display().to_string(),
            ));
        }
        return Ok(None);
    }

    let capacities = load_mailbox_capacities_from_path(&path)?;
    Ok(Some(
        profile_name_from_capacities(capacities)
            .unwrap_or(MailboxCapacityProfile::Default)
            .as_str()
            .to_string(),
    ))
}

fn parse_mailbox_capacity_profile(
    raw_value: &str,
    source: MailboxCapacityProfileSource,
) -> Result<ResolvedMailboxCapacityProfile, MailboxCapacityConfigError> {
    let trimmed = raw_value.trim();
    let normalized = trimmed.to_ascii_lowercase();

    let profile = match normalized.as_str() {
        "dev" => MailboxCapacityProfile::Dev,
        "default" => MailboxCapacityProfile::Default,
        "high-throughput" | "high_throughput" => MailboxCapacityProfile::HighThroughput,
        _ => {
            return Err(MailboxCapacityConfigError::UnknownProfile {
                value: unknown_value_display(trimmed),
                origin: source.label(),
            })
        }
    };

    Ok(ResolvedMailboxCapacityProfile { profile, source })
}

fn profile_name_from_capacities(
    capacities: ActorMailboxCapacities,
) -> Option<MailboxCapacityProfile> {
    [
        MailboxCapacityProfile::Dev,
        MailboxCapacityProfile::Default,
        MailboxCapacityProfile::HighThroughput,
    ]
    .into_iter()
    .find(|&profile| capacities == ActorMailboxCapacities::for_profile(profile))
}

fn unknown_value_display(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        value.to_string()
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

        let mode = worker.mode.mode();
        if !mode.accepts_new() {
            return Err(RuntimeError::OperatorFailure {
                message: format!(
                    "actor `{}` mailbox rejects new control messages while mode={mode}",
                    worker_kind.task_name()
                ),
            });
        }

        worker
            .control_tx
            .try_send(WorkerControlMessage::Probe)
            .map_err(|source| match source {
                mpsc::error::TrySendError::Full(_) => {
                    match action_for_boundary(OverloadBoundary::ControlPlaneMailbox(worker_kind)) {
                        OverloadAction::Reject => RuntimeError::MailboxOverflow {
                            actor: worker_kind,
                            capacity: worker.capacity,
                        },
                        action => RuntimeError::OperatorFailure {
                            message: format!(
                                "control-plane overload policy mismatch for actor `{}`: expected reject, observed {action:?}",
                                worker_kind.task_name()
                            ),
                        },
                    }
                }
                mpsc::error::TrySendError::Closed(_) => RuntimeError::OperatorFailure {
                    message: format!(
                        "cannot send control message because actor `{}` mailbox is closed (mode={mode})",
                        worker_kind.task_name(),
                    ),
                },
            })
    }

    pub fn begin_draining(&mut self) -> Result<(), RuntimeError> {
        for worker in &mut self.workers {
            transition_mailbox_mode(worker.kind, &mut worker.mode, MailboxMode::Draining)?;
        }
        Ok(())
    }

    pub fn reject_new_mail(&mut self) -> Result<(), RuntimeError> {
        for worker in &mut self.workers {
            transition_mailbox_mode(worker.kind, &mut worker.mode, MailboxMode::RejectingNew)?;
        }
        Ok(())
    }

    pub fn worker_mailbox_mode(&self, worker_kind: WorkerKind) -> Option<MailboxMode> {
        self.workers
            .iter()
            .find(|worker| worker.kind == worker_kind)
            .map(|worker| worker.mode.mode())
    }

    pub async fn shutdown(mut self) -> Result<(), RuntimeError> {
        self.prepare_for_shutdown()?;
        self.shutdown_coordinator
            .shutdown(self.workers, &self.event_tx)
            .await
    }

    fn prepare_for_shutdown(&mut self) -> Result<(), RuntimeError> {
        for worker in &mut self.workers {
            match worker.mode.mode() {
                MailboxMode::Running => {
                    transition_mailbox_mode(worker.kind, &mut worker.mode, MailboxMode::Draining)?;
                    transition_mailbox_mode(
                        worker.kind,
                        &mut worker.mode,
                        MailboxMode::RejectingNew,
                    )?;
                }
                MailboxMode::Draining => {
                    transition_mailbox_mode(
                        worker.kind,
                        &mut worker.mode,
                        MailboxMode::RejectingNew,
                    )?;
                }
                MailboxMode::RejectingNew | MailboxMode::Stopped => {}
            }
        }
        Ok(())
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
                let WorkerHandle {
                    kind,
                    mut mode,
                    control_tx: _,
                    shutdown: _,
                    join,
                    capacity: _,
                } = worker;
                join.abort();
                let _ = join.await;
                transition_mailbox_mode(kind, &mut mode, MailboxMode::Stopped)?;
                timed_out_workers.push(kind);
                continue;
            }

            let WorkerHandle {
                kind,
                mut mode,
                control_tx: _,
                shutdown: _,
                join,
                capacity: _,
            } = worker;
            join.await
                .map_err(|source| RuntimeError::OperatorFailure {
                    message: format!(
                        "worker `{}` failed to join cleanly: {source}",
                        kind.task_name()
                    ),
                })?
                .map_err(|source| RuntimeError::OperatorFailure {
                    message: format!(
                        "{}; supervision_decision={}",
                        runtime_exit_message(kind, source),
                        format_supervision_decision(kind)
                    ),
                })?;

            transition_mailbox_mode(kind, &mut mode, MailboxMode::Stopped)?;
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

fn runtime_exit_message(worker: WorkerKind, source: RuntimeError) -> String {
    format!(
        "worker `{}` exited with runtime error: {source}",
        worker.task_name()
    )
}

fn format_supervision_decision(worker: WorkerKind) -> String {
    match decision_for_worker_failure(worker, 1) {
        Ok(SupervisionDecision::StopRuntimeFatal) => "stop_runtime_fatal".to_string(),
        Ok(SupervisionDecision::RestartAfter { attempt, delay }) => {
            format!(
                "restart_after(attempt={attempt}, delay_ms={})",
                delay.as_millis()
            )
        }
        Ok(SupervisionDecision::Escalate { attempt }) => {
            format!("escalate(attempt={attempt})")
        }
        Err(err) => format!("invalid_policy({err})"),
    }
}

fn transition_mailbox_mode(
    worker_kind: WorkerKind,
    mode: &mut MailboxModeState,
    next: MailboxMode,
) -> Result<(), RuntimeError> {
    mode.transition(next)
        .map_err(|source| RuntimeError::OperatorFailure {
            message: format!(
                "invalid mailbox mode transition for actor `{}`: {source}",
                worker_kind.task_name()
            ),
        })
}

struct WorkerHandle {
    kind: WorkerKind,
    capacity: usize,
    mode: MailboxModeState,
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
        mode: MailboxModeState::new(),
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
    use std::time::{SystemTime, UNIX_EPOCH};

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

    #[test]
    fn mailbox_capacity_profile_parser_accepts_supported_values() {
        let high =
            parse_mailbox_capacity_profile("high-throughput", MailboxCapacityProfileSource::Cli)
                .expect("high-throughput should parse");
        assert_eq!(high.profile, MailboxCapacityProfile::HighThroughput);
        assert_eq!(high.source, MailboxCapacityProfileSource::Cli);
    }

    #[test]
    fn mailbox_capacity_profile_parser_rejects_unknown_values() {
        let err = parse_mailbox_capacity_profile("oversized", MailboxCapacityProfileSource::Env)
            .expect_err("unknown profile must fail");
        assert_eq!(
            err.to_string(),
            "unknown mailbox capacity profile `oversized` from GRIP_MAILBOX_CAPACITY_PROFILE"
        );
    }

    #[test]
    fn load_mailbox_capacities_from_path_reads_profile_field() {
        let path = temp_config_path();
        std::fs::write(&path, "mailbox_capacity_profile = \"dev\"\n")
            .expect("config file should be writable");

        let capacities = load_mailbox_capacities_from_path(&path)
            .expect("config profile should map to capacities");
        assert_eq!(
            capacities,
            ActorMailboxCapacities::for_profile(MailboxCapacityProfile::Dev)
        );

        let _ = std::fs::remove_file(path);
    }

    fn temp_config_path() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be monotonic")
            .as_nanos();
        std::env::temp_dir().join(format!("grip-mailbox-capacity-{nanos}.toml"))
    }
}
