use crate::metrics::label_policy::{
    LatencyStageLabel, MetricLabel, MetricLabelPolicyError, MetricLabelSet, MetricLabelValue,
};
use std::fmt::Write as _;
use thiserror::Error;

pub const DEFAULT_LATENCY_BUCKET_BOUNDS_MS: [u64; 14] = [
    1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1_024, 2_048, 4_096, 8_192,
];
pub const LATENCY_ATTRIBUTION_HISTOGRAM_METRIC: &str = "grip_introspection_latency_attribution_ms";
pub const LATENCY_ATTRIBUTION_P99_METRIC: &str = "grip_introspection_latency_attribution_p99_ms";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyAttributionSample {
    pub queue_ms: u64,
    pub process_ms: u64,
    pub io_ms: u64,
    pub persistence_ms: u64,
    pub backoff_ms: u64,
    pub reported_total_ms: u64,
}

impl LatencyAttributionSample {
    pub fn new(
        queue_ms: u64,
        process_ms: u64,
        io_ms: u64,
        persistence_ms: u64,
        backoff_ms: u64,
        reported_total_ms: u64,
    ) -> Result<Self, LatencyAttributionError> {
        let computed_total_ms =
            checked_latency_sum_ms([queue_ms, process_ms, io_ms, persistence_ms, backoff_ms])?;
        if reported_total_ms != computed_total_ms {
            return Err(LatencyAttributionError::ReportedTotalMismatch {
                reported_ms: reported_total_ms,
                computed_ms: computed_total_ms,
            });
        }

        Ok(Self {
            queue_ms,
            process_ms,
            io_ms,
            persistence_ms,
            backoff_ms,
            reported_total_ms,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyStageSnapshot {
    pub stage: LatencyStageLabel,
    pub sample_count: u64,
    pub p99_ms: u64,
    pub max_ms: u64,
    pub sum_ms: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyAttributionPipeline {
    queue: LatencyHistogram,
    process: LatencyHistogram,
    io: LatencyHistogram,
    persistence: LatencyHistogram,
    backoff: LatencyHistogram,
    total: LatencyHistogram,
}

impl LatencyAttributionPipeline {
    pub fn new(bucket_bounds_ms: &[u64]) -> Result<Self, LatencyAttributionError> {
        Ok(Self {
            queue: LatencyHistogram::new(bucket_bounds_ms)?,
            process: LatencyHistogram::new(bucket_bounds_ms)?,
            io: LatencyHistogram::new(bucket_bounds_ms)?,
            persistence: LatencyHistogram::new(bucket_bounds_ms)?,
            backoff: LatencyHistogram::new(bucket_bounds_ms)?,
            total: LatencyHistogram::new(bucket_bounds_ms)?,
        })
    }

    pub fn record(&mut self, sample: LatencyAttributionSample) {
        self.queue.record(sample.queue_ms);
        self.process.record(sample.process_ms);
        self.io.record(sample.io_ms);
        self.persistence.record(sample.persistence_ms);
        self.backoff.record(sample.backoff_ms);
        self.total.record(sample.reported_total_ms);
    }

    pub fn snapshots(&self) -> Vec<LatencyStageSnapshot> {
        LatencyStageLabel::ALL
            .iter()
            .map(|stage| self.stage_snapshot(*stage))
            .collect()
    }

    pub fn stage_snapshot(&self, stage: LatencyStageLabel) -> LatencyStageSnapshot {
        let histogram = self.histogram_for(stage);
        LatencyStageSnapshot {
            stage,
            sample_count: histogram.sample_count(),
            p99_ms: histogram.percentile_ms(99),
            max_ms: histogram.max_ms(),
            sum_ms: histogram.sum_ms(),
        }
    }

    pub fn render_prometheus(&self) -> Result<String, LatencyAttributionError> {
        let mut rendered = String::with_capacity(16_384);
        let _ = writeln!(
            rendered,
            "# HELP {LATENCY_ATTRIBUTION_HISTOGRAM_METRIC} Latency attribution decomposition histogram in milliseconds."
        );
        let _ = writeln!(
            rendered,
            "# TYPE {LATENCY_ATTRIBUTION_HISTOGRAM_METRIC} histogram"
        );

        for stage in LatencyStageLabel::ALL {
            let histogram = self.histogram_for(stage);
            let stage_label_set = stage_label_set(stage)?;
            let stage_label_inner = stage_label_set
                .render_prometheus_fragment()
                .trim_start_matches('{')
                .trim_end_matches('}')
                .to_string();

            let mut cumulative = 0u64;
            for (index, bound_ms) in histogram.bounds_ms().iter().enumerate() {
                cumulative = cumulative.saturating_add(histogram.bucket_counts()[index]);
                let _ = writeln!(
                    rendered,
                    "{LATENCY_ATTRIBUTION_HISTOGRAM_METRIC}_bucket{{{stage_label_inner},le=\"{bound_ms}\"}} {cumulative}"
                );
            }

            cumulative = cumulative.saturating_add(
                histogram
                    .bucket_counts()
                    .get(histogram.bounds_ms().len())
                    .copied()
                    .unwrap_or(0),
            );
            let _ = writeln!(
                rendered,
                "{LATENCY_ATTRIBUTION_HISTOGRAM_METRIC}_bucket{{{stage_label_inner},le=\"+Inf\"}} {cumulative}"
            );
            let _ = writeln!(
                rendered,
                "{LATENCY_ATTRIBUTION_HISTOGRAM_METRIC}_sum{} {}",
                stage_label_set.render_prometheus_fragment(),
                histogram.sum_ms()
            );
            let _ = writeln!(
                rendered,
                "{LATENCY_ATTRIBUTION_HISTOGRAM_METRIC}_count{} {}",
                stage_label_set.render_prometheus_fragment(),
                histogram.sample_count()
            );
        }

        let _ = writeln!(
            rendered,
            "# HELP {LATENCY_ATTRIBUTION_P99_METRIC} P99 latency attribution by stage in milliseconds."
        );
        let _ = writeln!(rendered, "# TYPE {LATENCY_ATTRIBUTION_P99_METRIC} gauge");
        for stage in LatencyStageLabel::ALL {
            let stage_label_set = stage_label_set(stage)?;
            let _ = writeln!(
                rendered,
                "{LATENCY_ATTRIBUTION_P99_METRIC}{} {}",
                stage_label_set.render_prometheus_fragment(),
                self.histogram_for(stage).percentile_ms(99)
            );
        }

        Ok(rendered)
    }

    pub fn render_markdown_summary(&self) -> String {
        let mut summary = String::with_capacity(1_024);
        let _ = writeln!(summary, "# Phase 03 Latency Attribution Summary");
        let _ = writeln!(summary);
        let _ = writeln!(summary, "| stage | samples | p99_ms | max_ms | sum_ms |");
        let _ = writeln!(summary, "| --- | ---: | ---: | ---: | ---: |");

        for snapshot in self.snapshots() {
            let _ = writeln!(
                summary,
                "| {} | {} | {} | {} | {} |",
                snapshot.stage.as_str(),
                snapshot.sample_count,
                snapshot.p99_ms,
                snapshot.max_ms,
                snapshot.sum_ms
            );
        }

        summary
    }

    fn histogram_for(&self, stage: LatencyStageLabel) -> &LatencyHistogram {
        match stage {
            LatencyStageLabel::Queue => &self.queue,
            LatencyStageLabel::Process => &self.process,
            LatencyStageLabel::Io => &self.io,
            LatencyStageLabel::Persistence => &self.persistence,
            LatencyStageLabel::Backoff => &self.backoff,
            LatencyStageLabel::Total => &self.total,
        }
    }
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
    fn new(bounds_ms: &[u64]) -> Result<Self, LatencyAttributionError> {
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

fn stage_label_set(stage: LatencyStageLabel) -> Result<MetricLabelSet, MetricLabelPolicyError> {
    let mut labels = MetricLabelSet::new();
    labels.insert(MetricLabel::new(MetricLabelValue::LatencyStage(stage)))?;
    Ok(labels)
}

fn validate_bucket_bounds(bounds_ms: &[u64]) -> Result<(), LatencyAttributionError> {
    if bounds_ms.is_empty() {
        return Err(LatencyAttributionError::EmptyBucketBounds);
    }

    for (index, bound_ms) in bounds_ms.iter().enumerate() {
        if *bound_ms == 0 {
            return Err(LatencyAttributionError::InvalidBucketBounds {
                index,
                previous_ms: 0,
                current_ms: *bound_ms,
            });
        }

        if index > 0 {
            let previous_ms = bounds_ms[index - 1];
            if *bound_ms <= previous_ms {
                return Err(LatencyAttributionError::InvalidBucketBounds {
                    index,
                    previous_ms,
                    current_ms: *bound_ms,
                });
            }
        }
    }

    Ok(())
}

fn checked_latency_sum_ms(parts: [u64; 5]) -> Result<u64, LatencyAttributionError> {
    let mut sum = 0u64;
    for part in parts {
        sum = sum
            .checked_add(part)
            .ok_or(LatencyAttributionError::LatencyComponentOverflow)?;
    }
    Ok(sum)
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LatencyAttributionError {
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
    #[error("latency component sum overflowed u64")]
    LatencyComponentOverflow,
    #[error("reported total latency mismatch: reported={reported_ms}ms computed={computed_ms}ms")]
    ReportedTotalMismatch { reported_ms: u64, computed_ms: u64 },
    #[error(transparent)]
    MetricLabelPolicy(#[from] MetricLabelPolicyError),
}

#[cfg(test)]
mod tests {
    use super::{
        LatencyAttributionError, LatencyAttributionPipeline, LatencyAttributionSample,
        DEFAULT_LATENCY_BUCKET_BOUNDS_MS, LATENCY_ATTRIBUTION_HISTOGRAM_METRIC,
        LATENCY_ATTRIBUTION_P99_METRIC,
    };

    #[test]
    fn sample_rejects_reported_total_mismatch() {
        let err = LatencyAttributionSample::new(2, 3, 5, 7, 11, 100).expect_err("must reject");
        assert!(matches!(
            err,
            LatencyAttributionError::ReportedTotalMismatch { .. }
        ));
    }

    #[test]
    fn histogram_bounds_must_be_strictly_increasing() {
        let err = LatencyAttributionPipeline::new(&[1, 2, 2]).expect_err("must reject bounds");
        assert!(matches!(
            err,
            LatencyAttributionError::InvalidBucketBounds { .. }
        ));
    }

    #[test]
    fn pipeline_renders_histogram_and_p99_metrics() {
        let mut pipeline =
            LatencyAttributionPipeline::new(&DEFAULT_LATENCY_BUCKET_BOUNDS_MS).expect("pipeline");
        let sample = LatencyAttributionSample::new(1, 2, 3, 4, 5, 15).expect("sample");
        pipeline.record(sample);

        let rendered = pipeline.render_prometheus().expect("render");
        assert!(rendered.contains(LATENCY_ATTRIBUTION_HISTOGRAM_METRIC));
        assert!(rendered.contains(LATENCY_ATTRIBUTION_P99_METRIC));
        assert!(rendered.contains("latency_stage=\"queue\""));
        assert!(rendered.contains("latency_stage=\"total\""));
    }
}
