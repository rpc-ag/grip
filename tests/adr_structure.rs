use std::fs;

#[test]
fn adr_directory_has_index_and_template() {
    let readme = fs::read_to_string("docs/adr/README.md").expect("ADR README should exist");
    assert!(readme.contains("# Architecture Decision Records (ADR)"));
    assert!(readme.contains("## Index"));
    assert!(readme.contains("0001 - Shared-Nothing Actor Runtime"));
    assert!(readme.contains("0002 - Tiered Overload Strategy"));
    assert!(readme.contains("0003 - Data-Plane Serialization via rkyv + bytecheck"));
    assert!(readme.contains("0004 - Persistence Engine Choice (redb)"));
    assert!(readme.contains("0005 - Global Resource Budget Derivation Contract"));
    assert!(readme.contains("0006 - Actor Ownership and Locking Rules"));
    assert!(readme.contains("0007 - Supervision Policy and Escalation Semantics"));
    assert!(readme.contains("0000 ADR Template"));

    let template =
        fs::read_to_string("docs/adr/0000-adr-template.md").expect("ADR template should exist");
    assert!(template.contains("## Context"));
    assert!(template.contains("## Decision"));
    assert!(template.contains("## Consequences"));

    for path in [
        "docs/adr/0001-shared-nothing-actor-runtime.md",
        "docs/adr/0002-tiered-overload-strategy.md",
        "docs/adr/0003-data-plane-rkyv-bytecheck.md",
        "docs/adr/0004-persistence-engine-redb.md",
        "docs/adr/0005-global-resource-budget-derivation.md",
        "docs/adr/0006-actor-ownership-and-locking-rules.md",
        "docs/adr/0007-supervision-policy-and-escalation.md",
    ] {
        assert!(
            fs::metadata(path).is_ok(),
            "expected ADR file missing: {path}"
        );
    }
}
