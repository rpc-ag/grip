use std::fs;

#[test]
fn self_host_deployment_guide_includes_compose_and_native_paths() {
    let guide = fs::read_to_string("docs/self-host-deployment-guide.md")
        .expect("self-host deployment guide should exist");

    assert!(guide.contains("# Self-Host Deployment Guide (MVP)"));
    assert!(guide.contains("docker compose up --build -d"));
    assert!(guide.contains("docker compose down"));
    assert!(guide.contains("cargo build --release --bin grip-edge"));
    assert!(guide.contains("./target/release/grip-edge"));

    assert!(guide.contains("http://127.0.0.1:8787/healthz"));
    assert!(guide.contains("http://127.0.0.1:8787/v1/tokens/validate"));
    assert!(guide.contains("http://127.0.0.1:8787/v1/tunnels"));

    for env_key in [
        "GRIP_EDGE_LISTEN_ADDR",
        "GRIP_EDGE_PORT",
        "GRIP_SEED_OWNER_ID",
        "GRIP_SEED_TOKEN",
    ] {
        assert!(
            guide.contains(env_key),
            "guide should mention env var {env_key}"
        );
    }
}
