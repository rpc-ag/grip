use grip::domain::import_export_format::{CURRENT_SCHEMA_VERSION_TAG, IMPORT_EXPORT_FORMAT_KIND};
use grip::domain::migration_cookbook::{
    cookbook_examples, multi_tenant_scenario, run_cookbook_example, single_tenant_scenario,
    MULTI_TENANT_SCENARIO_ID, SINGLE_TENANT_SCENARIO_ID,
};
use serde_json::Value;

#[test]
fn cookbook_examples_cover_single_and_multi_tenant_operator_paths() {
    let examples = cookbook_examples().expect("cookbook examples");
    assert_eq!(examples.len(), 2);

    let single = examples
        .iter()
        .find(|example| example.scenario.scenario_id == SINGLE_TENANT_SCENARIO_ID)
        .expect("single-tenant example");
    assert!(single.dry_run_report.would_mutate_target);
    assert!(single.dry_run_report.deltas.iter().all(|delta| !matches!(
        delta.scope,
        grip::domain::migration_assistant::MigrationDeltaScope::Tunnel { .. }
    )));

    let multi = examples
        .iter()
        .find(|example| example.scenario.scenario_id == MULTI_TENANT_SCENARIO_ID)
        .expect("multi-tenant example");
    assert!(multi.has_tunnel_scoped_custom_domain_delta());
    assert!(multi.dry_run_report.would_mutate_target);
    assert!(multi.dry_run_report.change_summary.added >= 1);
    assert!(multi.dry_run_report.change_summary.updated >= 1);

    for example in examples {
        let exported: Value =
            serde_json::from_str(&example.export_bundle_json).expect("export json must parse");
        assert_eq!(exported["format_kind"], IMPORT_EXPORT_FORMAT_KIND);
        assert_eq!(exported["schema_version"], CURRENT_SCHEMA_VERSION_TAG);
    }
}

#[test]
fn cookbook_example_run_is_dry_run_and_does_not_mutate_input_scenario() {
    let scenario = multi_tenant_scenario().expect("scenario");
    let snapshot = scenario.clone();
    let outcome = run_cookbook_example(&scenario).expect("outcome");

    assert_eq!(scenario, snapshot);
    assert_eq!(outcome.scenario, snapshot);
    assert!(outcome.dry_run_report.would_mutate_target);
}

#[test]
fn cookbook_scenarios_have_expected_tunnel_counts() {
    let single = single_tenant_scenario().expect("single");
    let multi = multi_tenant_scenario().expect("multi");

    assert_eq!(single.source.tunnels.len(), 2);
    assert_eq!(single.current_target.tunnels.len(), 0);
    assert_eq!(multi.source.tunnels.len(), 3);
    assert_eq!(multi.current_target.tunnels.len(), 2);
}
