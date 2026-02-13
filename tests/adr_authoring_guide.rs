use std::fs;

#[test]
fn adr_authoring_guide_and_update_policy_are_published() {
    let guide = fs::read_to_string("docs/adr/authoring-guide.md")
        .expect("ADR authoring guide should exist");

    assert!(guide.contains("# ADR Authoring Guide and Update Policy"));
    assert!(guide.contains("## When to write an ADR"));
    assert!(guide.contains("## Authoring workflow"));
    assert!(guide.contains("docs/adr/0000-adr-template.md"));
    assert!(guide.contains("docs/adr/README.md"));
    assert!(guide.contains("## Update policy"));
    assert!(guide.contains("Accepted ADRs are append-only historical records"));
    assert!(guide.contains("Behavior changes require a new ADR that supersedes the old one"));
    assert!(guide.contains("Do not rename or delete published ADR ids"));
    assert!(guide.contains("## Status transitions"));
    assert!(guide.contains("`proposed` -> `accepted`"));
    assert!(guide.contains("`accepted` -> `superseded`"));

    let readme = fs::read_to_string("docs/adr/README.md").expect("ADR README should exist");
    assert!(readme.contains("ADR Authoring Guide and Update Policy"));
    assert!(readme.contains("./authoring-guide.md"));
}

