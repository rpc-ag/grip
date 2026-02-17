use crate::transport::adapter::TransportFrame;
use sharded_slab::Slab;
use std::sync::Mutex;

const MAX_FRESH_ALLOCATION_SAMPLES: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportBufferPoolConfig {
    pub enabled: bool,
    pub page_size: usize,
    pub page_count: usize,
}

impl Default for TransportBufferPoolConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            page_size: 4 * 1024,
            page_count: 1_024,
        }
    }
}

impl TransportBufferPoolConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }

    fn normalized(self) -> Self {
        Self {
            enabled: self.enabled,
            page_size: self.page_size.max(1),
            page_count: self.page_count.max(1),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransportBufferPoolMetrics {
    pub fresh_allocations_total: u64,
    pub frame_fresh_allocation_samples: Vec<u32>,
    frame_count_total: u64,
    next_sample_overwrite_index: usize,
}

impl TransportBufferPoolMetrics {
    pub fn p99_fresh_allocations_per_frame(&self) -> f64 {
        percentile(&self.frame_fresh_allocation_samples, 99)
    }

    pub fn frame_count(&self) -> usize {
        self.frame_count_total.min(usize::MAX as u64) as usize
    }

    pub fn pool_hit_ratio(&self) -> f64 {
        let frames = self.frame_count();
        if frames == 0 {
            return 1.0;
        }
        let fresh_allocations = self.fresh_allocations_total.min(usize::MAX as u64) as usize;
        let hits = frames.saturating_sub(fresh_allocations);
        hits as f64 / frames as f64
    }

    fn record_frame_fresh_allocations(&mut self, fresh_allocations: u32) {
        self.frame_count_total = self.frame_count_total.saturating_add(1);
        self.fresh_allocations_total += fresh_allocations as u64;

        if self.frame_fresh_allocation_samples.len() < MAX_FRESH_ALLOCATION_SAMPLES {
            self.frame_fresh_allocation_samples.push(fresh_allocations);
            return;
        }

        if self.frame_fresh_allocation_samples.is_empty() {
            return;
        }

        self.frame_fresh_allocation_samples[self.next_sample_overwrite_index] = fresh_allocations;
        self.next_sample_overwrite_index =
            (self.next_sample_overwrite_index + 1) % self.frame_fresh_allocation_samples.len();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueuedTransportFrame {
    Owned(TransportFrame),
    Leased { stream_id: u64, lease_key: usize },
}

#[derive(Debug)]
pub struct TransportBufferPool {
    config: TransportBufferPoolConfig,
    slabs: Slab<Mutex<Vec<u8>>>,
    free_lease_keys: Vec<usize>,
    initialized_pages: usize,
    metrics: TransportBufferPoolMetrics,
}

impl TransportBufferPool {
    pub fn new(config: TransportBufferPoolConfig) -> Self {
        Self {
            config: config.normalized(),
            slabs: Slab::new(),
            free_lease_keys: Vec::new(),
            initialized_pages: 0,
            metrics: TransportBufferPoolMetrics::default(),
        }
    }

    pub fn metrics(&self) -> TransportBufferPoolMetrics {
        self.metrics.clone()
    }

    pub fn queue_frame(&mut self, frame: TransportFrame) -> QueuedTransportFrame {
        if !self.config.enabled || frame.payload.len() > self.config.page_size {
            self.metrics.record_frame_fresh_allocations(1);
            return QueuedTransportFrame::Owned(frame);
        }

        let (lease_key, fresh_allocations) = match self.acquire_lease_key() {
            Some(lease_info) => lease_info,
            None => {
                self.metrics.record_frame_fresh_allocations(1);
                return QueuedTransportFrame::Owned(frame);
            }
        };

        let write_ok = match self.slabs.get(lease_key) {
            Some(slot) => match slot.lock() {
                Ok(mut leased_page) => {
                    leased_page.clear();
                    if leased_page.capacity() < self.config.page_size {
                        let reserve_by = self.config.page_size - leased_page.capacity();
                        leased_page.reserve(reserve_by);
                    }
                    leased_page.extend_from_slice(&frame.payload);
                    true
                }
                Err(_) => false,
            },
            None => false,
        };

        if !write_ok {
            self.metrics.record_frame_fresh_allocations(1);
            return QueuedTransportFrame::Owned(frame);
        }

        self.metrics
            .record_frame_fresh_allocations(fresh_allocations);
        QueuedTransportFrame::Leased {
            stream_id: frame.stream_id,
            lease_key,
        }
    }

    pub fn materialize_frame(&mut self, queued: QueuedTransportFrame) -> TransportFrame {
        match queued {
            QueuedTransportFrame::Owned(frame) => frame,
            QueuedTransportFrame::Leased {
                stream_id,
                lease_key,
            } => {
                let payload = self.read_lease_payload(lease_key);
                self.free_lease_keys.push(lease_key);
                TransportFrame::new(stream_id, payload)
            }
        }
    }

    fn acquire_lease_key(&mut self) -> Option<(usize, u32)> {
        if let Some(lease_key) = self.free_lease_keys.pop() {
            return Some((lease_key, 0));
        }

        if self.initialized_pages >= self.config.page_count {
            return None;
        }

        let new_key = self
            .slabs
            .insert(Mutex::new(Vec::with_capacity(self.config.page_size)))?;
        self.initialized_pages += 1;
        Some((new_key, 1))
    }

    fn read_lease_payload(&self, lease_key: usize) -> Vec<u8> {
        match self.slabs.get(lease_key) {
            Some(slot) => match slot.lock() {
                Ok(leased_page) => leased_page.as_slice().to_vec(),
                Err(_) => Vec::new(),
            },
            None => Vec::new(),
        }
    }
}

impl Default for TransportBufferPool {
    fn default() -> Self {
        Self::new(TransportBufferPoolConfig::default())
    }
}

fn percentile(samples: &[u32], percentile: usize) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }

    let mut sorted = samples.to_vec();
    sorted.sort_unstable();

    let clamped_percentile = percentile.min(100);
    let rank = ((clamped_percentile as f64 / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank] as f64
}

#[cfg(test)]
mod tests {
    use super::{QueuedTransportFrame, TransportBufferPool, TransportBufferPoolConfig};
    use crate::transport::adapter::TransportFrame;

    #[test]
    fn transport_buffer_pool_normalizes_zero_sized_config_values() {
        let mut pool = TransportBufferPool::new(TransportBufferPoolConfig {
            enabled: true,
            page_size: 0,
            page_count: 0,
        });

        let queued = pool.queue_frame(TransportFrame::new(7, vec![0xAB]));
        match queued {
            QueuedTransportFrame::Leased { stream_id, .. } => assert_eq!(stream_id, 7),
            QueuedTransportFrame::Owned(_) => {
                panic!("normalized pool should lease frame when payload fits one-byte page");
            }
        }
    }

    #[test]
    fn transport_buffer_pool_reuses_single_page_after_first_allocation() {
        let mut pool = TransportBufferPool::new(TransportBufferPoolConfig {
            enabled: true,
            page_size: 32,
            page_count: 1,
        });

        let first = pool.queue_frame(TransportFrame::new(1, b"first".to_vec()));
        let first_materialized = pool.materialize_frame(first);
        assert_eq!(first_materialized.payload, b"first".to_vec());

        let second = pool.queue_frame(TransportFrame::new(1, b"second".to_vec()));
        let second_materialized = pool.materialize_frame(second);
        assert_eq!(second_materialized.payload, b"second".to_vec());

        let metrics = pool.metrics();
        assert_eq!(metrics.frame_count(), 2);
        assert_eq!(metrics.fresh_allocations_total, 1);
        assert_eq!(metrics.frame_fresh_allocation_samples, vec![1, 0]);
        assert_eq!(metrics.pool_hit_ratio(), 0.5);
    }

    #[test]
    fn transport_buffer_pool_bypasses_lease_for_oversized_payloads() {
        let mut pool = TransportBufferPool::new(TransportBufferPoolConfig {
            enabled: true,
            page_size: 4,
            page_count: 8,
        });

        let queued = pool.queue_frame(TransportFrame::new(9, vec![0xCD; 8]));
        match queued {
            QueuedTransportFrame::Owned(frame) => {
                assert_eq!(frame.stream_id, 9);
                assert_eq!(frame.payload.len(), 8);
            }
            QueuedTransportFrame::Leased { .. } => {
                panic!("oversized payload must bypass page leasing");
            }
        }
    }
}
