use grip::metrics::label_policy::LatencyStageLabel;
use grip::metrics::latency_attribution::{
    LatencyAttributionError, LatencyAttributionPipeline, LatencyAttributionSample,
    DEFAULT_LATENCY_BUCKET_BOUNDS_MS, LATENCY_ATTRIBUTION_HISTOGRAM_METRIC,
    LATENCY_ATTRIBUTION_P99_METRIC,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn latency_attribution_pipeline_emits_decomposition_histograms_and_report() {
    let mut pipeline =
        LatencyAttributionPipeline::new(&DEFAULT_LATENCY_BUCKET_BOUNDS_MS).expect("pipeline");
    for sample in [
        LatencyAttributionSample::new(3, 5, 7, 11, 13, 39).expect("sample"),
        LatencyAttributionSample::new(2, 8, 6, 9, 5, 30).expect("sample"),
        LatencyAttributionSample::new(4, 6, 8, 10, 12, 40).expect("sample"),
        LatencyAttributionSample::new(1, 3, 5, 7, 9, 25).expect("sample"),
    ] {
        pipeline.record(sample);
    }

    let total = pipeline.stage_snapshot(LatencyStageLabel::Total);
    let queue = pipeline.stage_snapshot(LatencyStageLabel::Queue);
    let process = pipeline.stage_snapshot(LatencyStageLabel::Process);
    let io = pipeline.stage_snapshot(LatencyStageLabel::Io);
    let persistence = pipeline.stage_snapshot(LatencyStageLabel::Persistence);
    let backoff = pipeline.stage_snapshot(LatencyStageLabel::Backoff);

    assert_eq!(total.sample_count, 4);
    assert_eq!(queue.sample_count, total.sample_count);
    assert_eq!(process.sample_count, total.sample_count);
    assert_eq!(io.sample_count, total.sample_count);
    assert_eq!(persistence.sample_count, total.sample_count);
    assert_eq!(backoff.sample_count, total.sample_count);
    assert_eq!(
        queue.sum_ms + process.sum_ms + io.sum_ms + persistence.sum_ms + backoff.sum_ms,
        total.sum_ms,
        "decomposition stage sums must equal reported total sum"
    );

    let prometheus = pipeline.render_prometheus().expect("render metrics");
    assert!(prometheus.contains(LATENCY_ATTRIBUTION_HISTOGRAM_METRIC));
    assert!(prometheus.contains(LATENCY_ATTRIBUTION_P99_METRIC));
    for stage in ["queue", "process", "io", "persistence", "backoff", "total"] {
        assert!(
            prometheus.contains(&format!("latency_stage=\"{stage}\"")),
            "expected stage label {stage} in latency attribution output"
        );
    }
    assert!(
        prometheus.contains(r#"le="+Inf""#),
        "latency attribution histogram must include +Inf bucket"
    );

    let report = format!(
        "{}\n\n```text\n{}\n```\n",
        pipeline.render_markdown_summary(),
        prometheus
    );
    let report_path = env_path(
        "PHASE03_LATENCY_ATTRIBUTION_REPORT_PATH",
        "ci-artifacts/phase03-latency-cardinality/phase03-latency-attribution-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report directory");
    }
    fs::write(&report_path, report).expect("write report");

    let report_contents = fs::read_to_string(&report_path).expect("read report");
    assert!(report_contents.contains("# Phase 03 Latency Attribution Summary"));
    assert!(report_contents.contains("| queue |"));
    assert!(report_contents.contains("| total |"));
    assert!(report_contents.contains(LATENCY_ATTRIBUTION_HISTOGRAM_METRIC));
}

#[test]
fn latency_attribution_pipeline_rejects_reported_total_mismatch() {
    let err = LatencyAttributionSample::new(1, 1, 1, 1, 1, 999).expect_err("must reject");
    assert!(matches!(
        err,
        LatencyAttributionError::ReportedTotalMismatch { .. }
    ));
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}
