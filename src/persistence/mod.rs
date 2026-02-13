use crate::runtime::task::spawn_task;
use std::collections::VecDeque;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{timeout, Instant};

pub const DEFAULT_WRITE_QUEUE_CAPACITY: usize = 1024;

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

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PersistenceError {
    #[error("persistence write queue overflow at capacity {capacity}")]
    QueueOverflow { capacity: usize },
    #[error("persistence write actor has stopped")]
    ActorStopped,
    #[error("invalid persistence write actor config: {reason}")]
    InvalidConfig { reason: &'static str },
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
    fn new(policy: CommitPolicy, command_rx: mpsc::Receiver<WriteCommand>) -> Self {
        Self {
            policy,
            command_rx,
            records: Vec::new(),
            next_commit_index: 1,
        }
    }

    async fn run(mut self) {
        let mut pending_commands = VecDeque::new();
        let mut should_stop = false;

        while !should_stop {
            let command = if let Some(command) = pending_commands.pop_front() {
                Some(command)
            } else {
                self.command_rx.recv().await
            };

            let Some(command) = command else {
                break;
            };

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
                            match timeout(remaining, self.command_rx.recv()).await {
                                Ok(command) => command,
                                Err(_) => None,
                            }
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
                WriteCommand::Shutdown { response } => {
                    let _ = response.send(());
                    should_stop = true;
                }
            }
        }
    }

    fn apply_commit_batch(
        &mut self,
        batch: Vec<(
            CommitRequest,
            oneshot::Sender<Result<CommitReceipt, PersistenceError>>,
        )>,
    ) {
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
        if queue_capacity == 0 {
            return Err(PersistenceError::InvalidConfig {
                reason: "queue_capacity must be >= 1",
            });
        }

        let policy = policy.normalized();
        let (command_tx, command_rx) = mpsc::channel(queue_capacity);
        let actor = PersistenceWriteActor::new(policy, command_rx);
        let worker = spawn_task("persistence_write_actor", actor.run());

        Ok(Self {
            queue_capacity,
            policy,
            command_tx,
            worker,
        })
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
                mpsc::error::TrySendError::Full(_) => PersistenceError::QueueOverflow {
                    capacity: self.queue_capacity,
                },
                mpsc::error::TrySendError::Closed(_) => PersistenceError::ActorStopped,
            })?;

        Ok(response_rx)
    }

    pub async fn commit(&self, request: CommitRequest) -> Result<CommitReceipt, PersistenceError> {
        let pending = self.try_enqueue_commit(request)?;
        pending.await.map_err(|_| PersistenceError::ActorStopped)?
    }

    pub async fn committed_records(&self) -> Result<Vec<PersistedRecord>, PersistenceError> {
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .send(WriteCommand::Snapshot {
                response: response_tx,
            })
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;
        response_rx
            .await
            .map_err(|_| PersistenceError::ActorStopped)
    }

    pub async fn shutdown(self) -> Result<(), PersistenceError> {
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .send(WriteCommand::Shutdown {
                response: response_tx,
            })
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;
        response_rx
            .await
            .map_err(|_| PersistenceError::ActorStopped)?;

        self.worker
            .await
            .map_err(|_| PersistenceError::ActorStopped)
    }
}
