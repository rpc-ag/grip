use crate::metrics::latency_attribution::DEFAULT_LATENCY_BUCKET_BOUNDS_MS;
use std::fmt::Write as _;
use thiserror::Error;

pub const PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC: &str = "grip_persistence_commit_latency_ms";
pub const PERSISTENCE_COMMIT_LATENCY_P95_METRIC: &str = "grip_persistence_commit_latency_p95_ms";
pub const PERSISTENCE_COMMIT_LATENCY_P99_METRIC: &str = "grip_persistence_commit_latency_p99_ms";
pub const PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC: &str =
    "grip_persistence_replay_start_to_first_byte_latency_ms";
pub const PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC: &str =
    "grip_persistence_replay_start_to_first_byte_latency_p95_ms";
pub const PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC: &str =
    "grip_persistence_replay_start_to_first_byte_latency_p99_ms";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistenceLatencySnapshot {
    pub sample_count: u64,
    pub p95_ms: u64,
    pub p99_ms: u64,
    pub max_ms: u64,
    pub sum_ms: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistenceLatencyPipeline {
    commit: LatencyHistogram,
    replay_start_to_first_byte: LatencyHistogram,
}

impl PersistenceLatencyPipeline {
    pub fn with_default_bounds() -> Result<Self, PersistenceLatencyError> {
        Self::new(&DEFAULT_LATENCY_BUCKET_BOUNDS_MS)
    }

    pub fn new(bucket_bounds_ms: &[u64]) -> Result<Self, PersistenceLatencyError> {
        Ok(Self {
            commit: LatencyHistogram::new(bucket_bounds_ms)?,
            replay_start_to_first_byte: LatencyHistogram::new(bucket_bounds_ms)?,
        })
    }

    pub fn record_commit_ms(&mut self, latency_ms: u64) {
        self.commit.record(latency_ms);
    }

    pub fn record_replay_start_to_first_byte_ms(&mut self, latency_ms: u64) {
        self.replay_start_to_first_byte.record(latency_ms);
    }

    pub fn commit_snapshot(&self) -> PersistenceLatencySnapshot {
        snapshot_for(&self.commit)
    }

    pub fn replay_start_to_first_byte_snapshot(&self) -> PersistenceLatencySnapshot {
        snapshot_for(&self.replay_start_to_first_byte)
    }

    pub fn render_prometheus(&self) -> String {
        let mut rendered = String::with_capacity(8192);

        render_histogram_metric(
            &mut rendered,
            PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC,
            "Persistence commit end-to-end latency histogram in milliseconds.",
            &self.commit,
        );
        render_histogram_metric(
            &mut rendered,
            PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC,
            "Persistence replay start-to-first-byte latency histogram in milliseconds.",
            &self.replay_start_to_first_byte,
        );

        render_percentile_gauge(
            &mut rendered,
            PERSISTENCE_COMMIT_LATENCY_P95_METRIC,
            "Persistence commit end-to-end latency p95 in milliseconds.",
            self.commit.percentile_ms(95),
        );
        render_percentile_gauge(
            &mut rendered,
            PERSISTENCE_COMMIT_LATENCY_P99_METRIC,
            "Persistence commit end-to-end latency p99 in milliseconds.",
            self.commit.percentile_ms(99),
        );
        render_percentile_gauge(
            &mut rendered,
            PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC,
            "Persistence replay start-to-first-byte latency p95 in milliseconds.",
            self.replay_start_to_first_byte.percentile_ms(95),
        );
        render_percentile_gauge(
            &mut rendered,
            PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC,
            "Persistence replay start-to-first-byte latency p99 in milliseconds.",
            self.replay_start_to_first_byte.percentile_ms(99),
        );

        rendered
    }
}

fn snapshot_for(histogram: &LatencyHistogram) -> PersistenceLatencySnapshot {
    PersistenceLatencySnapshot {
        sample_count: histogram.sample_count(),
        p95_ms: histogram.percentile_ms(95),
        p99_ms: histogram.percentile_ms(99),
        max_ms: histogram.max_ms(),
        sum_ms: histogram.sum_ms(),
    }
}

fn render_histogram_metric(
    output: &mut String,
    metric_name: &str,
    help: &str,
    histogram: &LatencyHistogram,
) {
    let _ = writeln!(output, "# HELP {metric_name} {help}");
    let _ = writeln!(output, "# TYPE {metric_name} histogram");

    let mut cumulative = 0u64;
    for (index, bound_ms) in histogram.bounds_ms().iter().enumerate() {
        cumulative = cumulative.saturating_add(histogram.bucket_counts()[index]);
        let _ = writeln!(
            output,
            "{metric_name}_bucket{{le=\"{bound_ms}\"}} {cumulative}"
        );
    }

    cumulative = cumulative.saturating_add(
        histogram
            .bucket_counts()
            .get(histogram.bounds_ms().len())
            .copied()
            .unwrap_or(0),
    );
    let _ = writeln!(output, "{metric_name}_bucket{{le=\"+Inf\"}} {cumulative}");
    let _ = writeln!(output, "{metric_name}_sum {}", histogram.sum_ms());
    let _ = writeln!(output, "{metric_name}_count {}", histogram.sample_count());
}

fn render_percentile_gauge(output: &mut String, metric_name: &str, help: &str, value: u64) {
    let _ = writeln!(output, "# HELP {metric_name} {help}");
    let _ = writeln!(output, "# TYPE {metric_name} gauge");
    let _ = writeln!(output, "{metric_name} {value}");
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LatencyHistogram {
    bounds_ms: Box<[u64]>,
    bucket_counts: Box<[u64]>,
    sample_count: u64,
    sum_ms: u128,
    max_ms: u64,
}

impl LatencyHistogram {
    fn new(bounds_ms: &[u64]) -> Result<Self, PersistenceLatencyError> {
        validate_bucket_bounds(bounds_ms)?;
        Ok(Self {
            bounds_ms: bounds_ms.to_vec().into_boxed_slice(),
            bucket_counts: vec![0; bounds_ms.len() + 1].into_boxed_slice(),
            sample_count: 0,
            sum_ms: 0,
            max_ms: 0,
        })
    }

    fn record(&mut self, value_ms: u64) {
        let bucket_index = match self.bounds_ms.binary_search(&value_ms) {
            Ok(index) => index,
            Err(index) => index,
        };

        if let Some(count) = self.bucket_counts.get_mut(bucket_index) {
            *count = count.saturating_add(1);
        }
        self.sample_count = self.sample_count.saturating_add(1);
        self.sum_ms = self.sum_ms.saturating_add(u128::from(value_ms));
        self.max_ms = self.max_ms.max(value_ms);
    }

    fn percentile_ms(&self, percentile: u8) -> u64 {
        if self.sample_count == 0 {
            return 0;
        }

        let percentile = percentile.clamp(1, 100);
        let numerator = self
            .sample_count
            .saturating_mul(u64::from(percentile))
            .saturating_add(99);
        let target_rank = numerator / 100;

        let mut cumulative = 0u64;
        for (index, bound_ms) in self.bounds_ms.iter().enumerate() {
            cumulative = cumulative.saturating_add(self.bucket_counts[index]);
            if cumulative >= target_rank {
                return *bound_ms;
            }
        }

        self.max_ms
    }

    fn bounds_ms(&self) -> &[u64] {
        &self.bounds_ms
    }

    fn bucket_counts(&self) -> &[u64] {
        &self.bucket_counts
    }

    fn sample_count(&self) -> u64 {
        self.sample_count
    }

    fn sum_ms(&self) -> u128 {
        self.sum_ms
    }

    fn max_ms(&self) -> u64 {
        self.max_ms
    }
}

fn validate_bucket_bounds(bounds_ms: &[u64]) -> Result<(), PersistenceLatencyError> {
    if bounds_ms.is_empty() {
        return Err(PersistenceLatencyError::EmptyBucketBounds);
    }

    for (index, bound_ms) in bounds_ms.iter().enumerate() {
        if *bound_ms == 0 {
            return Err(PersistenceLatencyError::InvalidBucketBounds {
                index,
                previous_ms: 0,
                current_ms: *bound_ms,
            });
        }

        if index > 0 {
            let previous_ms = bounds_ms[index - 1];
            if *bound_ms <= previous_ms {
                return Err(PersistenceLatencyError::InvalidBucketBounds {
                    index,
                    previous_ms,
                    current_ms: *bound_ms,
                });
            }
        }
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PersistenceLatencyError {
    #[error("latency histogram bucket bounds must not be empty")]
    EmptyBucketBounds,
    #[error(
        "latency histogram bucket bounds must be strictly increasing positive values at index {index} (previous={previous_ms}, current={current_ms})"
    )]
    InvalidBucketBounds {
        index: usize,
        previous_ms: u64,
        current_ms: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::{
        PersistenceLatencyError, PersistenceLatencyPipeline,
        PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC, PERSISTENCE_COMMIT_LATENCY_P95_METRIC,
        PERSISTENCE_COMMIT_LATENCY_P99_METRIC,
        PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC,
        PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC,
        PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC,
    };

    #[test]
    fn latency_bounds_must_be_strictly_increasing() {
        let err = PersistenceLatencyPipeline::new(&[1, 2, 2]).expect_err("bounds must reject");
        assert!(matches!(
            err,
            PersistenceLatencyError::InvalidBucketBounds { .. }
        ));
    }

    #[test]
    fn pipeline_renders_histograms_and_percentile_gauges() {
        let mut pipeline = PersistenceLatencyPipeline::new(&[1, 2, 4, 8, 16]).expect("pipeline");
        pipeline.record_commit_ms(2);
        pipeline.record_commit_ms(7);
        pipeline.record_replay_start_to_first_byte_ms(3);

        let rendered = pipeline.render_prometheus();
        assert!(rendered.contains(PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC));
        assert!(rendered.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC));
        assert!(rendered.contains(PERSISTENCE_COMMIT_LATENCY_P95_METRIC));
        assert!(rendered.contains(PERSISTENCE_COMMIT_LATENCY_P99_METRIC));
        assert!(rendered.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC));
        assert!(rendered.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC));
        assert!(rendered.contains(r#"le="+Inf""#));
    }
}
