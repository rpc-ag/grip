use grip::domain::compatibility_profile::{
    CompatibilityProfile, CompatibilityWorkflow, KnownDeltaId, WorkflowVerification,
};
use grip::domain::compatibility_report::{
    build_platform_compatibility_report, render_platform_compatibility_report_markdown,
    CompatibilityReportError, MigrationScenarioCompatibility, MigrationScenarioId,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_platform_compatibility_report_publishes_migration_scenarios_and_known_gaps() {
    let profile = CompatibilityProfile::tier1_v1();
    let verifications = profile
        .workflows()
        .iter()
        .map(|workflow| WorkflowVerification::pass(workflow.workflow))
        .collect::<Vec<_>>();

    let scenario_results = vec![
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::SingleTenantCore,
            true,
            vec![KnownDeltaId::StatusDefaultOutputMode],
            "Single-tenant HTTP/TCP migration path validates core lifecycle parity.",
        )
        .expect("single-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::MultiTenantCustomDomain,
            true,
            vec![KnownDeltaId::CustomDomainBindingFlow],
            "Multi-tenant migration tracks custom-domain onboarding as a known gap.",
        )
        .expect("multi-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::ControlApiAutomation,
            true,
            vec![KnownDeltaId::TokenLifecycleApiSurface],
            "Control API migration uses stable validate+tunnel lifecycle mappings.",
        )
        .expect("control api scenario should be valid"),
    ];

    let report = build_platform_compatibility_report(&profile, &verifications, scenario_results)
        .expect("platform compatibility report should build");
    assert!(report.tier1_gate.gate_passed);
    assert!(report.published);
    assert_eq!(report.scenario_results.len(), 3);

    let markdown = render_platform_compatibility_report_markdown(&report);
    let report_path = env_path(
        "PHASE04_COMPATIBILITY_REPORT_PATH",
        "ci-artifacts/phase04-compatibility-report/phase04-platform-compatibility-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report parent directory");
    }
    fs::write(&report_path, markdown).expect("write compatibility report");

    let report_contents = fs::read_to_string(&report_path).expect("read compatibility report");
    assert!(report_contents.contains("# Phase 04 Platform Compatibility Report"));
    assert!(report_contents.contains("single-tenant-core"));
    assert!(report_contents.contains("multi-tenant-custom-domain"));
    assert!(report_contents.contains("control-api-automation"));
    assert!(report_contents.contains("status-default-output-mode"));
    assert!(report_contents.contains("token-lifecycle-api-surface"));
    assert!(report_contents.contains("custom-domain-binding-flow"));
    assert!(report_contents.contains("Compatibility report publication status: **pass**"));

    if report.has_blockers() {
        panic!("platform compatibility report unexpectedly contains blockers");
    }
}

#[test]
fn platform_compatibility_report_rejects_missing_or_duplicate_scenarios() {
    let profile = CompatibilityProfile::tier1_v1();
    let verifications = profile
        .workflows()
        .iter()
        .map(|workflow| WorkflowVerification::pass(workflow.workflow))
        .collect::<Vec<_>>();

    let missing = vec![
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::SingleTenantCore,
            true,
            vec![],
            "single tenant",
        )
        .expect("single-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::ControlApiAutomation,
            true,
            vec![],
            "control api",
        )
        .expect("control-api scenario should be valid"),
    ];
    let err = build_platform_compatibility_report(&profile, &verifications, missing)
        .expect_err("missing scenario should fail");
    assert!(matches!(
        err,
        CompatibilityReportError::MissingScenario {
            scenario: MigrationScenarioId::MultiTenantCustomDomain
        }
    ));

    let duplicate = vec![
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::SingleTenantCore,
            true,
            vec![],
            "single tenant",
        )
        .expect("single-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::MultiTenantCustomDomain,
            true,
            vec![],
            "multi tenant",
        )
        .expect("multi-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::ControlApiAutomation,
            true,
            vec![],
            "control api",
        )
        .expect("control-api scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::ControlApiAutomation,
            true,
            vec![],
            "control api duplicate",
        )
        .expect("duplicate control-api scenario should still be structurally valid"),
    ];
    let err = build_platform_compatibility_report(&profile, &verifications, duplicate)
        .expect_err("duplicate scenario should fail");
    assert!(matches!(
        err,
        CompatibilityReportError::DuplicateScenario {
            scenario: MigrationScenarioId::ControlApiAutomation
        }
    ));
}

#[test]
fn platform_compatibility_report_is_not_published_when_tier1_gate_or_scenario_fails() {
    let profile = CompatibilityProfile::tier1_v1();
    let verifications = profile
        .workflows()
        .iter()
        .map(|workflow| {
            if workflow.workflow == CompatibilityWorkflow::CliHttp {
                WorkflowVerification::fail(workflow.workflow)
            } else {
                WorkflowVerification::pass(workflow.workflow)
            }
        })
        .collect::<Vec<_>>();

    let scenario_results = vec![
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::SingleTenantCore,
            false,
            vec![KnownDeltaId::StatusDefaultOutputMode],
            "Single-tenant parity includes an unresolved CLI status workflow delta.",
        )
        .expect("single-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::MultiTenantCustomDomain,
            true,
            vec![KnownDeltaId::CustomDomainBindingFlow],
            "Multi-tenant scenario still tracks custom-domain gap.",
        )
        .expect("multi-tenant scenario should be valid"),
        MigrationScenarioCompatibility::new(
            MigrationScenarioId::ControlApiAutomation,
            true,
            vec![KnownDeltaId::TokenLifecycleApiSurface],
            "Control API automation maps lifecycle gap.",
        )
        .expect("control-api scenario should be valid"),
    ];

    let report = build_platform_compatibility_report(&profile, &verifications, scenario_results)
        .expect("report should build even when publication is blocked");
    assert!(!report.tier1_gate.gate_passed);
    assert!(!report.published);
    assert!(report.has_blockers());

    let markdown = render_platform_compatibility_report_markdown(&report);
    assert!(markdown.contains("Compatibility report publication status: **fail**"));
    assert!(markdown.contains("cli.http"));
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}
