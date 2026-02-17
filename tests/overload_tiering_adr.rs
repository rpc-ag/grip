use std::fs;

#[test]
fn overload_tiering_adr_defines_all_boundary_classes_and_invariants() {
    let adr = fs::read_to_string("docs/adr/0002-tiered-overload-strategy.md")
        .expect("overload tiering ADR should exist");

    assert!(adr.contains("# ADR 0002: Tiered Overload Strategy"));
    assert!(adr.contains("Boundary class"));
    assert!(adr.contains("Overload behavior"));
    assert!(adr.contains("Recovery contract"));

    for boundary in [
        "`control-plane`",
        "`data-plane`",
        "`telemetry`",
        "`introspection`",
        "`replay`",
    ] {
        assert!(
            adr.contains(boundary),
            "overload ADR should include boundary class: {boundary}"
        );
    }

    assert!(adr.contains("Every bounded queue boundary must declare its overload class."));
    assert!(adr.contains("No silent drops on control-plane boundaries."));
    assert!(adr.contains("deterministic and typed"));
}
