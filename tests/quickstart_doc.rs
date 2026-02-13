use std::fs;

#[test]
fn one_minute_quickstart_includes_mvp_commands() {
    let quickstart =
        fs::read_to_string("docs/quickstart-one-minute.md").expect("quickstart doc should exist");

    assert!(quickstart.contains("# One-Minute Quickstart (MVP)"));
    assert!(quickstart.contains("cp .env.sample .env"));
    assert!(quickstart.contains("docker compose up --build -d"));
    assert!(quickstart.contains("curl -sS http://127.0.0.1:8787/healthz"));
    assert!(quickstart.contains("Authorization: Bearer dev-token"));
    assert!(quickstart.contains("http://127.0.0.1:8787/v1/tokens/validate"));
    assert!(quickstart.contains("http://127.0.0.1:8787/v1/tunnels"));
    assert!(quickstart.contains("cargo run --bin grip -- status"));
    assert!(quickstart.contains("cargo run --bin grip -- status --live"));
    assert!(quickstart.contains("docker compose down"));
}
