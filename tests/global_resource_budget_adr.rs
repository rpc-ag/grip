use std::fs;

#[test]
fn global_resource_budget_adr_publishes_contract_inputs_and_formulas() {
    let adr = fs::read_to_string("docs/adr/0005-global-resource-budget-derivation.md")
        .expect("global resource budget ADR should exist");

    assert!(adr.contains("# ADR 0005: Global Resource Budget Derivation Contract"));
    assert!(adr.contains("## Budget Inputs"));
    assert!(adr.contains("## Derivation Formulas"));
    assert!(adr.contains("## Enforcement Rules"));

    assert!(adr.contains("`active_streams = S * P`"));
    assert!(adr.contains("`queue_bytes = sum(Q_i * M_i)`"));
    assert!(adr.contains("`memory_soft_limit_bytes >= memory_required`"));
    assert!(adr.contains("`memory_hard_limit_bytes >= ceil(memory_soft_limit_bytes * 1.20)`"));
    assert!(
        adr.contains("`fd_required = FD_base + (S * FD_session) + (active_streams * FD_stream)`")
    );
    assert!(adr.contains("`fd_required <= fd_budget`"));
    assert!(adr.contains("Config loader rejects invalid combinations at startup."));
    assert!(adr.contains("deterministic and side-effect free"));
}
