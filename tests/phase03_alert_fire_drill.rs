use serde::Deserialize;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

const ALERT_RULES_PATH: &str = "ops/observability/phase03-alert-rules.json";
const FIRE_DRILL_INPUT_PATH: &str = "ops/observability/fixtures/phase03-alert-fire-drill.json";
const DEFAULT_REPORT_PATH: &str =
    "ci-artifacts/phase03-observability/phase03-alert-fire-drill-report.md";

#[derive(Debug, Deserialize)]
struct AlertRules {
    schema_version: u64,
    rules: Vec<AlertRule>,
}

#[derive(Debug, Deserialize)]
struct AlertRule {
    name: String,
    metric: String,
    comparator: String,
    threshold: f64,
    duration_seconds: u64,
    severity: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct FireDrillInput {
    scenario: String,
    metrics: HashMap<String, MetricSample>,
}

#[derive(Debug, Deserialize)]
struct MetricSample {
    value: f64,
    sustained_seconds: u64,
}

#[test]
fn synthetic_alert_fire_drill_triggers_expected_phase03_alerts() {
    let rules: AlertRules = serde_json::from_str(
        &fs::read_to_string(ALERT_RULES_PATH).expect("phase03 alert rules should exist"),
    )
    .expect("phase03 alert rules should be valid JSON");
    let drill: FireDrillInput = serde_json::from_str(
        &fs::read_to_string(FIRE_DRILL_INPUT_PATH).expect("phase03 fire drill input should exist"),
    )
    .expect("phase03 fire drill input should be valid JSON");

    assert_eq!(rules.schema_version, 1);

    let mut triggered = Vec::new();
    for rule in &rules.rules {
        let sample = drill
            .metrics
            .get(&rule.metric)
            .unwrap_or_else(|| panic!("fire-drill metric is missing for rule {}", rule.name));
        if is_rule_triggered(rule, sample) {
            triggered.push(rule.name.clone());
        }
    }

    let actual: BTreeSet<String> = triggered.into_iter().collect();
    let expected: BTreeSet<String> = [
        "phase03_stream_open_p99_latency_breach",
        "phase03_frame_decode_p99_latency_breach",
        "phase03_persistence_commit_p99_latency_breach",
        "phase03_replay_first_byte_p99_latency_breach",
        "phase03_queue_saturation_sustained",
        "phase03_memory_threshold_breach",
        "phase03_fd_threshold_breach",
        "phase03_degraded_mode_entry",
    ]
    .into_iter()
    .map(|value| value.to_string())
    .collect();

    assert_eq!(
        actual, expected,
        "synthetic fire drill should trigger all configured phase03 alert thresholds"
    );

    let report_path = report_path_from_env();
    write_report(&report_path, &drill.scenario, &rules.rules, &actual)
        .expect("fire drill report should be written");
    assert!(
        report_path.exists(),
        "fire drill report should exist at {}",
        report_path.display()
    );
}

fn is_rule_triggered(rule: &AlertRule, sample: &MetricSample) -> bool {
    let threshold_hit = match rule.comparator.as_str() {
        ">" => sample.value > rule.threshold,
        ">=" => sample.value >= rule.threshold,
        "<" => sample.value < rule.threshold,
        "<=" => sample.value <= rule.threshold,
        other => panic!("unsupported comparator in alert rules: {other}"),
    };

    threshold_hit && sample.sustained_seconds >= rule.duration_seconds
}

fn report_path_from_env() -> PathBuf {
    std::env::var("PHASE03_ALERT_FIRE_DRILL_REPORT_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_REPORT_PATH))
}

fn write_report(
    path: &Path,
    scenario: &str,
    rules: &[AlertRule],
    triggered: &BTreeSet<String>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut rows = String::new();
    for rule in rules {
        let status = if triggered.contains(&rule.name) {
            "TRIGGERED"
        } else {
            "NOT_TRIGGERED"
        };
        rows.push_str(&format!(
            "| {} | {} | {} {} ({}s) | {} | {} |\n",
            rule.name,
            rule.severity,
            rule.comparator,
            rule.threshold,
            rule.duration_seconds,
            status,
            rule.description
        ));
    }

    let report = format!(
        "# Phase 03 Synthetic Alert Fire Drill Report\n\n\
Scenario: {}\n\n\
| Alert | Severity | Threshold | Status | Description |\n\
| --- | --- | --- | --- | --- |\n\
{}",
        scenario, rows
    );

    fs::write(path, report)
}
