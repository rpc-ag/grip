use crate::metrics::latency_attribution::LatencyAttributionSample;
use crate::metrics::{
    record_latency_attribution_sample, record_persistence_commit_latency,
    record_persistence_replay_start_to_first_byte_latency, runtime_metrics,
};
use crate::overload::{mapping_for_boundary, OverloadBoundary, OverloadResponseMapping};
use crate::runtime::task::spawn_task;
use std::collections::VecDeque;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{timeout, Instant};
use tracing::{info_span, Instrument, Span};

pub const DEFAULT_WRITE_QUEUE_CAPACITY: usize = 1024;
pub const DEFAULT_REPLAY_MAX_ITEMS: usize = 256;
pub const MAX_REPLAY_MAX_ITEMS: usize = 1024;
pub const DEFAULT_REPLAY_WINDOW_CAPACITY: usize = 32;
pub const MAX_REPLAY_WINDOW_CAPACITY: usize = 128;
pub const DEFAULT_REPLAY_CHUNK_TIMEOUT: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsyncMode {
    EveryBatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitPolicy {
    pub max_batch_items: usize,
    pub max_batch_delay: Duration,
    pub fsync_mode: FsyncMode,
}

impl Default for CommitPolicy {
    fn default() -> Self {
        Self {
            max_batch_items: 128,
            max_batch_delay: Duration::from_millis(8),
            fsync_mode: FsyncMode::EveryBatch,
        }
    }
}

impl CommitPolicy {
    fn normalized(self) -> Self {
        let max_batch_items = self.max_batch_items.max(1);
        let max_batch_delay = self.max_batch_delay.max(Duration::from_millis(1));

        Self {
            max_batch_items,
            max_batch_delay,
            fsync_mode: self.fsync_mode,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRequest {
    pub stream_id: u64,
    pub payload: Vec<u8>,
}

impl CommitRequest {
    pub fn new(stream_id: u64, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            stream_id,
            payload: payload.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitReceipt {
    pub commit_index: u64,
    pub stream_id: u64,
    pub payload_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedRecord {
    pub commit_index: u64,
    pub stream_id: u64,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PersistenceRecoverySnapshot {
    pub records: Vec<PersistedRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayRequest {
    pub start_commit_index: u64,
    pub max_items: usize,
    pub window_capacity: usize,
    pub chunk_send_timeout: Duration,
}

impl Default for ReplayRequest {
    fn default() -> Self {
        Self {
            start_commit_index: 1,
            max_items: DEFAULT_REPLAY_MAX_ITEMS,
            window_capacity: DEFAULT_REPLAY_WINDOW_CAPACITY,
            chunk_send_timeout: DEFAULT_REPLAY_CHUNK_TIMEOUT,
        }
    }
}

impl ReplayRequest {
    fn normalized(self) -> Self {
        let start_commit_index = self.start_commit_index.max(1);
        let max_items = self.max_items.clamp(1, MAX_REPLAY_MAX_ITEMS);
        let window_capacity = self.window_capacity.clamp(1, MAX_REPLAY_WINDOW_CAPACITY);
        let chunk_send_timeout = self.chunk_send_timeout.max(Duration::from_millis(1));

        Self {
            start_commit_index,
            max_items,
            window_capacity,
            chunk_send_timeout,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayChunk {
    pub commit_index: u64,
    pub stream_id: u64,
    pub payload: Vec<u8>,
}

impl From<&PersistedRecord> for ReplayChunk {
    fn from(record: &PersistedRecord) -> Self {
        Self {
            commit_index: record.commit_index,
            stream_id: record.stream_id,
            payload: record.payload.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayMetrics {
    pub start_to_first_byte: Option<Duration>,
    pub emitted_chunks: usize,
    pub cancelled: bool,
    pub timed_out: bool,
}

impl ReplayMetrics {
    pub fn overload_mapping(&self) -> Option<OverloadResponseMapping> {
        if self.timed_out {
            Some(mapping_for_boundary(OverloadBoundary::Replay))
        } else {
            None
        }
    }
}

#[derive(Debug)]
pub struct ReplayStream {
    chunk_rx: mpsc::Receiver<ReplayChunk>,
    metrics_rx: Option<oneshot::Receiver<ReplayMetrics>>,
    request: ReplayRequest,
}

impl ReplayStream {
    fn new(
        chunk_rx: mpsc::Receiver<ReplayChunk>,
        metrics_rx: oneshot::Receiver<ReplayMetrics>,
        request: ReplayRequest,
    ) -> Self {
        Self {
            chunk_rx,
            metrics_rx: Some(metrics_rx),
            request,
        }
    }

    pub fn max_items(&self) -> usize {
        self.request.max_items
    }

    pub fn window_capacity(&self) -> usize {
        self.request.window_capacity
    }

    pub fn cancel(&mut self) {
        self.chunk_rx.close();
    }

    pub async fn recv(&mut self) -> Option<ReplayChunk> {
        self.chunk_rx.recv().await
    }

    pub async fn await_metrics(&mut self) -> Result<ReplayMetrics, PersistenceError> {
        let receiver = self
            .metrics_rx
            .take()
            .ok_or(PersistenceError::ReplayMetricsConsumed)?;
        receiver.await.map_err(|_| PersistenceError::ActorStopped)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PersistenceError {
    #[error("persistence write queue overflow at capacity {capacity}")]
    QueueOverflow { capacity: usize },
    #[error("persistence write actor has stopped")]
    ActorStopped,
    #[error("replay metrics already consumed")]
    ReplayMetricsConsumed,
    #[error("invalid persistence write actor config: {reason}")]
    InvalidConfig { reason: &'static str },
}

impl PersistenceError {
    pub fn overload_mapping(&self) -> Option<OverloadResponseMapping> {
        match self {
            Self::QueueOverflow { .. } => Some(mapping_for_boundary(OverloadBoundary::Persistence)),
            _ => None,
        }
    }
}

pub type PendingCommit = oneshot::Receiver<Result<CommitReceipt, PersistenceError>>;

#[derive(Debug)]
enum WriteCommand {
    Commit {
        request: CommitRequest,
        response: oneshot::Sender<Result<CommitReceipt, PersistenceError>>,
    },
    Snapshot {
        response: oneshot::Sender<Vec<PersistedRecord>>,
    },
    StartReplay {
        request: ReplayRequest,
        chunk_tx: mpsc::Sender<ReplayChunk>,
        metrics_tx: oneshot::Sender<ReplayMetrics>,
    },
    Shutdown {
        response: oneshot::Sender<()>,
    },
}

#[derive(Debug)]
struct PersistenceWriteActor {
    policy: CommitPolicy,
    command_rx: mpsc::Receiver<WriteCommand>,
    records: Vec<PersistedRecord>,
    next_commit_index: u64,
}

impl PersistenceWriteActor {
    fn new(
        policy: CommitPolicy,
        command_rx: mpsc::Receiver<WriteCommand>,
        records: Vec<PersistedRecord>,
    ) -> Self {
        let next_commit_index = records
            .iter()
            .map(|record| record.commit_index)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .max(1);
        Self {
            policy,
            command_rx,
            records,
            next_commit_index,
        }
    }

    async fn run(mut self) {
        let mut pending_commands = VecDeque::new();
        let mut should_stop = false;
        runtime_metrics().set_persistence_queue_depth(self.command_rx.len() as u64);

        while !should_stop {
            let command = if let Some(command) = pending_commands.pop_front() {
                Some(command)
            } else {
                self.command_rx.recv().await
            };

            let Some(command) = command else {
                break;
            };
            runtime_metrics().set_persistence_queue_depth(self.command_rx.len() as u64);

            match command {
                WriteCommand::Commit { request, response } => {
                    let mut batch = vec![(request, response)];
                    let collect_until = Instant::now() + self.policy.max_batch_delay;

                    while batch.len() < self.policy.max_batch_items {
                        let now = Instant::now();
                        if now >= collect_until {
                            break;
                        }
                        let remaining = collect_until - now;

                        let next_command = if let Some(command) = pending_commands.pop_front() {
                            Some(command)
                        } else {
                            timeout(remaining, self.command_rx.recv())
                                .await
                                .unwrap_or_default()
                        };

                        let Some(next_command) = next_command else {
                            break;
                        };

                        match next_command {
                            WriteCommand::Commit { request, response } => {
                                batch.push((request, response));
                            }
                            other => {
                                pending_commands.push_front(other);
                                break;
                            }
                        }
                    }

                    self.apply_commit_batch(batch);
                }
                WriteCommand::Snapshot { response } => {
                    let _ = response.send(self.records.clone());
                }
                WriteCommand::StartReplay {
                    request,
                    chunk_tx,
                    metrics_tx,
                } => {
                    self.spawn_replay_stream(request, chunk_tx, metrics_tx);
                }
                WriteCommand::Shutdown { response } => {
                    let _ = response.send(());
                    should_stop = true;
                }
            }
        }

        runtime_metrics().set_persistence_queue_depth(0);
    }

    fn apply_commit_batch(
        &mut self,
        batch: Vec<(
            CommitRequest,
            oneshot::Sender<Result<CommitReceipt, PersistenceError>>,
        )>,
    ) {
        let parent_id = current_parent_id();
        let _span = info_span!(
            "persistence_boundary",
            boundary = "persistence",
            component = "write_actor",
            operation = "apply_commit_batch",
            batch_items = batch.len(),
            parent_id = %parent_id
        )
        .entered();

        runtime_metrics().add_persistence_commit_total(batch.len() as u64);
        for (request, response) in batch {
            let commit_index = self.next_commit_index;
            self.next_commit_index += 1;

            let record = PersistedRecord {
                commit_index,
                stream_id: request.stream_id,
                payload: request.payload,
            };

            let receipt = CommitReceipt {
                commit_index: record.commit_index,
                stream_id: record.stream_id,
                payload_len: record.payload.len(),
            };

            self.records.push(record);
            let _ = response.send(Ok(receipt));
        }
    }

    fn spawn_replay_stream(
        &self,
        request: ReplayRequest,
        chunk_tx: mpsc::Sender<ReplayChunk>,
        metrics_tx: oneshot::Sender<ReplayMetrics>,
    ) {
        runtime_metrics().inc_persistence_replay_started_total();
        let request = request.normalized();
        let replay_chunks = self
            .records
            .iter()
            .filter(|record| record.commit_index >= request.start_commit_index)
            .take(request.max_items)
            .map(ReplayChunk::from)
            .collect::<Vec<_>>();

        let parent_id = current_parent_id();
        let replay_span = info_span!(
            "replay_boundary",
            boundary = "replay",
            component = "replay_worker",
            operation = "deliver_chunks",
            start_commit_index = request.start_commit_index,
            max_items = request.max_items,
            window_capacity = request.window_capacity,
            parent_id = %parent_id
        );

        spawn_task(
            "persistence_replay_stream",
            async move {
                let stream_start = Instant::now();
                let mut start_to_first_byte = None;
                let mut emitted_chunks = 0usize;
                let mut cancelled = false;
                let mut timed_out = false;
                let chunk_tx = chunk_tx;

                for chunk in replay_chunks {
                    match timeout(request.chunk_send_timeout, chunk_tx.send(chunk)).await {
                        Ok(Ok(())) => {
                            emitted_chunks += 1;
                            if start_to_first_byte.is_none() {
                                start_to_first_byte = Some(stream_start.elapsed());
                            }
                        }
                        Ok(Err(_)) => {
                            cancelled = true;
                            break;
                        }
                        Err(_) => {
                            timed_out = true;
                            runtime_metrics().inc_persistence_replay_timeout_total();
                            break;
                        }
                    }
                }

                let _ = metrics_tx.send(ReplayMetrics {
                    start_to_first_byte,
                    emitted_chunks,
                    cancelled,
                    timed_out,
                });
                if let Some(first_byte_latency) = start_to_first_byte {
                    let _ =
                        record_persistence_replay_start_to_first_byte_latency(first_byte_latency);
                }

                let total_ms = duration_to_millis_u64(stream_start.elapsed());
                let queue_ms = start_to_first_byte
                    .map(duration_to_millis_u64)
                    .unwrap_or(0)
                    .min(total_ms);
                let process_ms = total_ms.saturating_sub(queue_ms);
                if let Ok(sample) =
                    LatencyAttributionSample::new(queue_ms, process_ms, 0, 0, 0, total_ms)
                {
                    let _ = record_latency_attribution_sample(sample);
                }
            }
            .instrument(replay_span),
        );
    }
}

#[derive(Debug)]
pub struct PersistenceWriteHandle {
    queue_capacity: usize,
    policy: CommitPolicy,
    command_tx: mpsc::Sender<WriteCommand>,
    worker: JoinHandle<()>,
}

impl PersistenceWriteHandle {
    pub fn start(queue_capacity: usize, policy: CommitPolicy) -> Result<Self, PersistenceError> {
        Self::start_with_recovery_snapshot(
            queue_capacity,
            policy,
            PersistenceRecoverySnapshot::default(),
        )
    }

    pub fn start_with_recovery_snapshot(
        queue_capacity: usize,
        policy: CommitPolicy,
        snapshot: PersistenceRecoverySnapshot,
    ) -> Result<Self, PersistenceError> {
        if queue_capacity == 0 {
            return Err(PersistenceError::InvalidConfig {
                reason: "queue_capacity must be >= 1",
            });
        }

        let policy = policy.normalized();
        let (command_tx, command_rx) = mpsc::channel(queue_capacity);
        let actor = PersistenceWriteActor::new(policy, command_rx, snapshot.records);
        let worker = spawn_task("persistence_write_actor", actor.run());

        let handle = Self {
            queue_capacity,
            policy,
            command_tx,
            worker,
        };
        handle.update_queue_depth_gauge();
        Ok(handle)
    }

    pub fn queue_capacity(&self) -> usize {
        self.queue_capacity
    }

    pub fn commit_policy(&self) -> CommitPolicy {
        self.policy
    }

    pub fn try_enqueue_commit(
        &self,
        request: CommitRequest,
    ) -> Result<PendingCommit, PersistenceError> {
        let (response_tx, response_rx) = oneshot::channel();

        self.command_tx
            .try_send(WriteCommand::Commit {
                request,
                response: response_tx,
            })
            .map_err(|source| match source {
                mpsc::error::TrySendError::Full(_) => {
                    runtime_metrics().inc_persistence_queue_overflow_total();
                    runtime_metrics().set_persistence_queue_depth(self.queue_capacity as u64);
                    PersistenceError::QueueOverflow {
                        capacity: self.queue_capacity,
                    }
                }
                mpsc::error::TrySendError::Closed(_) => PersistenceError::ActorStopped,
            })?;

        self.update_queue_depth_gauge();
        Ok(response_rx)
    }

    pub async fn commit(&self, request: CommitRequest) -> Result<CommitReceipt, PersistenceError> {
        let start = Instant::now();
        let pending = self.try_enqueue_commit(request)?;
        let receipt = pending
            .await
            .map_err(|_| PersistenceError::ActorStopped)??;
        let _ = record_persistence_commit_latency(start.elapsed());
        Ok(receipt)
    }

    pub async fn committed_records(&self) -> Result<Vec<PersistedRecord>, PersistenceError> {
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .send(WriteCommand::Snapshot {
                response: response_tx,
            })
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;
        self.update_queue_depth_gauge();
        response_rx
            .await
            .map_err(|_| PersistenceError::ActorStopped)
    }

    pub async fn recovery_snapshot(&self) -> Result<PersistenceRecoverySnapshot, PersistenceError> {
        self.committed_records()
            .await
            .map(|records| PersistenceRecoverySnapshot { records })
    }

    pub async fn start_replay_stream(
        &self,
        request: ReplayRequest,
    ) -> Result<ReplayStream, PersistenceError> {
        let parent_id = current_parent_id();
        let request = request.normalized();
        let _span = info_span!(
            "replay_boundary",
            boundary = "replay",
            component = "write_handle",
            operation = "start_replay_stream",
            start_commit_index = request.start_commit_index,
            max_items = request.max_items,
            window_capacity = request.window_capacity,
            parent_id = %parent_id
        )
        .entered();

        let (chunk_tx, chunk_rx) = mpsc::channel(request.window_capacity);
        let (metrics_tx, metrics_rx) = oneshot::channel();

        self.command_tx
            .send(WriteCommand::StartReplay {
                request,
                chunk_tx,
                metrics_tx,
            })
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;
        self.update_queue_depth_gauge();

        Ok(ReplayStream::new(chunk_rx, metrics_rx, request))
    }

    pub async fn shutdown(self) -> Result<(), PersistenceError> {
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .send(WriteCommand::Shutdown {
                response: response_tx,
            })
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;
        self.update_queue_depth_gauge();
        response_rx
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;

        self.worker
            .await
            .map_err(|_| PersistenceError::ActorStopped)
    }

    pub async fn interrupt(self) {
        drop(self.command_tx);
        self.worker.abort();
        let _ = self.worker.await;
    }

    fn update_queue_depth_gauge(&self) {
        let depth = self
            .queue_capacity
            .saturating_sub(self.command_tx.capacity()) as u64;
        runtime_metrics().set_persistence_queue_depth(depth);
    }
}

fn current_parent_id() -> String {
    Span::current()
        .id()
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| "root".to_string())
}

fn duration_to_millis_u64(value: Duration) -> u64 {
    value.as_millis().min(u128::from(u64::MAX)) as u64
}
