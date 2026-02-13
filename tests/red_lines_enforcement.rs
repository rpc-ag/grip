use std::fs;

#[test]
fn red_lines_file_and_enforcement_hooks_exist() {
    let red_lines = fs::read_to_string("RED_LINES.md").expect("RED_LINES.md should exist");
    assert!(red_lines.contains("# Grip Red Lines"));
    assert!(red_lines.contains("PR checklist"));

    let pr_template =
        fs::read_to_string(".github/pull_request_template.md").expect("PR template should exist");
    assert!(pr_template.contains("RED_LINES.md"));
    assert!(pr_template.contains("Required Checklist"));

    let workflow = fs::read_to_string(".github/workflows/red-lines-check.yml")
        .expect("red-lines workflow should exist");
    assert!(workflow.contains("red-lines-check"));
    assert!(workflow.contains("RED_LINES.md"));
    assert!(workflow.contains(".github/pull_request_template.md"));
}
