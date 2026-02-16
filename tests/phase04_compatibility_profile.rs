use grip::domain::compatibility_profile::{
    CompatibilityProfile, CompatibilityWorkflow, KnownDeltaId, WorkflowVerification,
    REQUIRED_P0_PASS_RATE_BPS, REQUIRED_TIER1_PASS_RATE_BPS,
};

#[test]
fn tier1_profile_covers_core_ngrok_cli_api_and_domain_binding_workflows() {
    let profile = CompatibilityProfile::tier1_v1();
    let workflows = profile
        .workflows()
        .iter()
        .map(|workflow| workflow.workflow)
        .collect::<Vec<_>>();

    assert!(workflows.contains(&CompatibilityWorkflow::CliLogin));
    assert!(workflows.contains(&CompatibilityWorkflow::CliHttp));
    assert!(workflows.contains(&CompatibilityWorkflow::CliTcp));
    assert!(workflows.contains(&CompatibilityWorkflow::CliStatus));
    assert!(workflows.contains(&CompatibilityWorkflow::CliLogout));
    assert!(workflows.contains(&CompatibilityWorkflow::ApiTunnelCreate));
    assert!(workflows.contains(&CompatibilityWorkflow::ApiTunnelList));
    assert!(workflows.contains(&CompatibilityWorkflow::ApiTunnelDelete));
    assert!(workflows.contains(&CompatibilityWorkflow::ApiTokenLifecycle));
    assert!(workflows.contains(&CompatibilityWorkflow::DomainSharedWildcardBinding));
    assert!(workflows.contains(&CompatibilityWorkflow::DomainCustomBinding));
}

#[test]
fn tier1_profile_tracks_known_deltas_and_shim_window_policy() {
    let profile = CompatibilityProfile::tier1_v1();

    assert_eq!(profile.version(), "tier1-v1");
    assert_eq!(profile.compatibility_shim_minor_window(), 1);

    let delta_ids = profile
        .known_deltas()
        .iter()
        .map(|delta| delta.id)
        .collect::<Vec<_>>();

    assert!(delta_ids.contains(&KnownDeltaId::StatusDefaultOutputMode));
    assert!(delta_ids.contains(&KnownDeltaId::TokenLifecycleApiSurface));
    assert!(delta_ids.contains(&KnownDeltaId::CustomDomainBindingFlow));

    let status_workflow = profile
        .workflows()
        .iter()
        .find(|workflow| workflow.workflow == CompatibilityWorkflow::CliStatus)
        .expect("status workflow must exist");
    assert_eq!(
        status_workflow.known_delta,
        Some(KnownDeltaId::StatusDefaultOutputMode)
    );
}

#[test]
fn tier1_gate_enforces_hundred_percent_p0_and_ninety_eight_percent_matrix_thresholds() {
    let profile = CompatibilityProfile::tier1_v1();
    let all_pass = profile
        .workflows()
        .iter()
        .map(|workflow| WorkflowVerification::pass(workflow.workflow))
        .collect::<Vec<_>>();

    let passing_report = profile.evaluate_tier1_gate(&all_pass);
    assert_eq!(passing_report.p0_pass_rate_bps, REQUIRED_P0_PASS_RATE_BPS);
    assert_eq!(passing_report.tier1_pass_rate_bps, 10_000);
    assert!(passing_report.gate_passed);
    assert!(passing_report.missing_or_failed.is_empty());

    let p0_failure_results = profile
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
    let p0_failure_report = profile.evaluate_tier1_gate(&p0_failure_results);
    assert!(!p0_failure_report.p0_gate_passed);
    assert!(!p0_failure_report.gate_passed);
    assert!(p0_failure_report
        .missing_or_failed
        .contains(&CompatibilityWorkflow::CliHttp));

    let matrix_failure_results = all_pass
        .iter()
        .filter(|verification| verification.workflow != CompatibilityWorkflow::ApiTokenLifecycle)
        .cloned()
        .collect::<Vec<_>>();
    let matrix_failure_report = profile.evaluate_tier1_gate(&matrix_failure_results);
    assert!(!matrix_failure_report.tier1_gate_passed);
    assert!(!matrix_failure_report.gate_passed);
    assert!(matrix_failure_report
        .missing_or_failed
        .contains(&CompatibilityWorkflow::ApiTokenLifecycle));
    assert!(matrix_failure_report.tier1_pass_rate_bps < REQUIRED_TIER1_PASS_RATE_BPS);
}
