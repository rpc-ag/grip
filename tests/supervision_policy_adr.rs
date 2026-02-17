use std::fs;

#[test]
fn supervision_policy_adr_defines_fatal_restart_and_escalation_semantics() {
    let adr = fs::read_to_string("docs/adr/0007-supervision-policy-and-escalation.md")
        .expect("supervision policy ADR should exist");

    assert!(adr.contains("# ADR 0007: Supervision Policy and Escalation Semantics"));
    assert!(adr.contains("`Fatal`"));
    assert!(adr.contains("`RestartWithBackoff`"));
    assert!(adr.contains("`Escalate`"));
    assert!(adr.contains("## Escalation Semantics"));
    assert!(adr.contains("max restart attempts are exhausted"));
    assert!(adr.contains("Root escalation triggers coordinated shutdown"));
    assert!(adr.contains("Graceful shutdown mode disables restart loops"));
    assert!(adr.contains("## Default Policy Mapping (Phase 01 Control Plane)"));
    assert!(adr.contains("`conn_supervisor`"));
    assert!(adr.contains("`stream_registry`"));
    assert!(adr.contains("`persistence_worker`"));
    assert!(adr.contains("`introspection_worker`"));
}
