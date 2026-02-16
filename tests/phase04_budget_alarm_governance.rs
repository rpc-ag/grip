use grip::domain::budget_alarm_governance::{
    evaluate_budget_alarms, render_budget_alarm_report_markdown, BudgetAlarmDecision,
    BudgetAlarmExceptionRegistry, BudgetAlarmExceptionRequest, BudgetAlarmGovernanceError,
    BudgetAlarmGovernanceThresholds, BudgetAlarmObservation, BudgetAlarmResult, BudgetGateClass,
    ExceptionApproverRole, DEFAULT_MAX_EXCEPTION_TTL,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

#[test]
fn phase04_budget_alarm_governance_generates_report_with_calibration_and_exception_paths() {
    let now = fixed_now();
    let thresholds = BudgetAlarmGovernanceThresholds::default();
    let mut registry = BudgetAlarmExceptionRegistry::new(thresholds).expect("registry");

    let error_rate = BudgetGateClass::new("error_rate").expect("gate class");
    let exception = BudgetAlarmExceptionRequest::new(
        "phase04-budget-exc-001",
        error_rate.clone(),
        now - Duration::from_secs(60),
        now + Duration::from_secs(3 * 24 * 60 * 60),
        "sre-oncall",
        "rollback gate promotion to warn-only and reset alarm threshold baseline",
        vec![
            ExceptionApproverRole::EngineeringOwner,
            ExceptionApproverRole::OnCallSre,
        ],
    )
    .expect("exception request");
    registry
        .activate_exception(exception, now)
        .expect("activate exception");

    let observations = vec![
        BudgetAlarmObservation::new(
            BudgetGateClass::new("latency").expect("gate class"),
            now - Duration::from_secs(7 * 24 * 60 * 60),
            true,
            true,
        ),
        BudgetAlarmObservation::new(
            error_rate,
            now - Duration::from_secs(30 * 24 * 60 * 60),
            true,
            true,
        ),
        BudgetAlarmObservation::new(
            BudgetGateClass::new("saturation").expect("gate class"),
            now - Duration::from_secs(30 * 24 * 60 * 60),
            false,
            true,
        ),
        BudgetAlarmObservation::new(
            BudgetGateClass::new("cost").expect("gate class"),
            now - Duration::from_secs(30 * 24 * 60 * 60),
            true,
            false,
        ),
    ];

    let evaluation =
        evaluate_budget_alarms(&observations, now, &registry, thresholds).expect("evaluation");
    let report = render_budget_alarm_report_markdown(now, thresholds, &evaluation);
    let report_path = env_path(
        "PHASE04_BUDGET_REPORT_PATH",
        "ci-artifacts/phase04-budget-alarms/phase04-budget-alarms-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report directory");
    }
    fs::write(&report_path, report).expect("write budget alarm report");

    let report_contents = fs::read_to_string(&report_path).expect("read budget alarm report");
    assert!(report_contents.contains("# Phase 04 Budget Alarm Governance Report"));
    assert!(report_contents.contains("`warn_only_calibration`"));
    assert!(report_contents.contains("`hard_block_bypassed_with_exception`"));
    assert!(report_contents.contains("`warn_only_missing_baseline`"));
    assert!(report_contents.contains("overall result"));

    if !evaluation.passed {
        let blocked = evaluation
            .results
            .iter()
            .filter(|result| !result.allow_deploy)
            .map(|result| result.gate_class.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        panic!("phase04 budget alarm governance blocked deployment for: {blocked}");
    }
}

#[test]
fn budget_alarm_governance_hard_blocks_after_calibration_without_exception() {
    let now = fixed_now();
    let thresholds = BudgetAlarmGovernanceThresholds::default();
    let registry = BudgetAlarmExceptionRegistry::new(thresholds).expect("registry");
    let observations = vec![BudgetAlarmObservation::new(
        BudgetGateClass::new("latency").expect("gate class"),
        now - Duration::from_secs(20 * 24 * 60 * 60),
        true,
        true,
    )];

    let evaluation =
        evaluate_budget_alarms(&observations, now, &registry, thresholds).expect("evaluation");
    assert!(!evaluation.passed);
    let blocked = &evaluation.results[0];
    assert_eq!(blocked.decision, BudgetAlarmDecision::HardBlock);
    assert!(!blocked.allow_deploy);
}

#[test]
fn budget_alarm_governance_enforces_dual_approval_ttl_and_max_active_exceptions() {
    let now = fixed_now();
    let thresholds = BudgetAlarmGovernanceThresholds::default();
    let mut registry = BudgetAlarmExceptionRegistry::new(thresholds).expect("registry");
    let latency = BudgetGateClass::new("latency").expect("gate class");

    let missing_dual_approval = BudgetAlarmExceptionRequest::new(
        "phase04-budget-exc-missing-dual",
        latency.clone(),
        now,
        now + Duration::from_secs(24 * 60 * 60),
        "owner-a",
        "rollback plan a",
        vec![ExceptionApproverRole::EngineeringOwner],
    )
    .expect("request");
    assert!(matches!(
        registry.activate_exception(missing_dual_approval, now),
        Err(BudgetAlarmGovernanceError::DualApprovalRequired)
    ));

    let ttl_too_long = BudgetAlarmExceptionRequest::new(
        "phase04-budget-exc-ttl-too-long",
        latency.clone(),
        now,
        now + DEFAULT_MAX_EXCEPTION_TTL + Duration::from_secs(1),
        "owner-b",
        "rollback plan b",
        vec![
            ExceptionApproverRole::EngineeringOwner,
            ExceptionApproverRole::OnCallSre,
        ],
    )
    .expect("request");
    assert!(matches!(
        registry.activate_exception(ttl_too_long, now),
        Err(BudgetAlarmGovernanceError::ExceptionTtlExceeded { .. })
    ));

    for index in 0..2 {
        let request = BudgetAlarmExceptionRequest::new(
            format!("phase04-budget-exc-active-{index}"),
            latency.clone(),
            now,
            now + Duration::from_secs(6 * 24 * 60 * 60),
            format!("owner-{index}"),
            format!("rollback plan {index}"),
            vec![
                ExceptionApproverRole::EngineeringOwner,
                ExceptionApproverRole::OnCallSre,
            ],
        )
        .expect("request");
        registry
            .activate_exception(request, now)
            .expect("activate exception");
    }

    let third_request = BudgetAlarmExceptionRequest::new(
        "phase04-budget-exc-active-2",
        latency.clone(),
        now,
        now + Duration::from_secs(6 * 24 * 60 * 60),
        "owner-2",
        "rollback plan 2",
        vec![
            ExceptionApproverRole::EngineeringOwner,
            ExceptionApproverRole::OnCallSre,
        ],
    )
    .expect("request");
    assert!(matches!(
        registry.activate_exception(third_request, now),
        Err(BudgetAlarmGovernanceError::MaxActiveExceptionsReached { .. })
    ));

    assert_eq!(registry.active_count_for(&latency, now), 2);
}

#[allow(dead_code)]
fn blocked_gates(results: &[BudgetAlarmResult]) -> Vec<String> {
    results
        .iter()
        .filter(|result| !result.allow_deploy)
        .map(|result| result.gate_class.as_str().to_string())
        .collect()
}

fn fixed_now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}
