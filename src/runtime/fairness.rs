use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionKey(NonZeroU64);

impl SessionKey {
    pub fn new(raw: u64) -> Result<Self, FairQueueError> {
        let key = NonZeroU64::new(raw).ok_or(FairQueueError::InvalidSessionId { observed: 0 })?;
        Ok(Self(key))
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FairQueueError {
    #[error("max_per_session must be greater than zero")]
    ZeroMaxPerSession,
    #[error("session id must be non-zero (observed {observed})")]
    InvalidSessionId { observed: u64 },
    #[error("session `{session_id}` queue is full at capacity {capacity}")]
    SessionQueueFull { session_id: u64, capacity: usize },
}

#[derive(Debug, Clone)]
pub struct FairQueue<T> {
    max_per_session: usize,
    total_len: usize,
    queues: HashMap<SessionKey, VecDeque<T>>,
    round_robin: VecDeque<SessionKey>,
}

impl<T> FairQueue<T> {
    pub fn new(max_per_session: usize) -> Result<Self, FairQueueError> {
        if max_per_session == 0 {
            return Err(FairQueueError::ZeroMaxPerSession);
        }

        Ok(Self {
            max_per_session,
            total_len: 0,
            queues: HashMap::new(),
            round_robin: VecDeque::new(),
        })
    }

    pub fn enqueue(&mut self, session: SessionKey, item: T) -> Result<(), FairQueueError> {
        match self.queues.entry(session) {
            Entry::Occupied(mut occupied) => {
                if occupied.get().len() >= self.max_per_session {
                    return Err(FairQueueError::SessionQueueFull {
                        session_id: session.get(),
                        capacity: self.max_per_session,
                    });
                }
                occupied.get_mut().push_back(item);
            }
            Entry::Vacant(vacant) => {
                let mut queue = VecDeque::with_capacity(self.max_per_session.min(8));
                queue.push_back(item);
                vacant.insert(queue);
                self.round_robin.push_back(session);
            }
        }
        self.total_len = self.total_len.saturating_add(1);
        Ok(())
    }

    pub fn dequeue(&mut self) -> Option<(SessionKey, T)> {
        while let Some(session) = self.round_robin.pop_front() {
            let mut remove_session = false;
            let mut item = None;

            if let Some(queue) = self.queues.get_mut(&session) {
                item = queue.pop_front();
                if queue.is_empty() {
                    remove_session = true;
                } else {
                    self.round_robin.push_back(session);
                }
            }

            if remove_session {
                self.queues.remove(&session);
            }

            if let Some(item) = item {
                self.total_len = self.total_len.saturating_sub(1);
                return Some((session, item));
            }
        }
        None
    }

    pub fn max_per_session(&self) -> usize {
        self.max_per_session
    }

    pub fn len(&self) -> usize {
        self.total_len
    }

    pub fn is_empty(&self) -> bool {
        self.total_len == 0
    }

    pub fn active_sessions(&self) -> usize {
        self.queues.len()
    }

    pub fn session_depth(&self, session: SessionKey) -> usize {
        self.queues.get(&session).map_or(0, VecDeque::len)
    }
}

#[cfg(test)]
mod tests {
    use super::{FairQueue, FairQueueError, SessionKey};

    #[test]
    fn round_robin_dequeue_prevents_starvation() {
        let noisy = SessionKey::new(1).expect("session");
        let quiet = SessionKey::new(2).expect("session");

        let mut queue = FairQueue::new(16).expect("queue");
        for value in 0..8 {
            queue
                .enqueue(noisy, value)
                .expect("noisy enqueue should fit in quota");
        }
        queue
            .enqueue(quiet, 99)
            .expect("quiet enqueue should fit in quota");

        let first = queue.dequeue().expect("first dequeue");
        let second = queue.dequeue().expect("second dequeue");
        assert_eq!(first.0, noisy);
        assert_eq!(second.0, quiet);
    }

    #[test]
    fn per_session_quota_rejects_overflow() {
        let session = SessionKey::new(7).expect("session");
        let mut queue = FairQueue::new(2).expect("queue");

        queue.enqueue(session, 1).expect("first enqueue");
        queue.enqueue(session, 2).expect("second enqueue");
        let err = queue
            .enqueue(session, 3)
            .expect_err("third enqueue must overflow quota");

        assert_eq!(
            err,
            FairQueueError::SessionQueueFull {
                session_id: 7,
                capacity: 2,
            }
        );
    }
}
