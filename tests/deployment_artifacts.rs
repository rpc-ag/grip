use std::fs;

#[test]
fn dockerfile_builds_grip_edge_binary() {
    let dockerfile = fs::read_to_string("Dockerfile").expect("Dockerfile should be present");
    assert!(dockerfile.contains("cargo build --release --bin grip-edge"));
    assert!(dockerfile.contains("ENTRYPOINT [\"/usr/local/bin/grip-edge\"]"));
}

#[test]
fn compose_wires_build_env_and_port_mapping() {
    let compose =
        fs::read_to_string("docker-compose.yml").expect("docker-compose.yml should be present");
    assert!(compose.contains("services:"));
    assert!(compose.contains("grip-edge:"));
    assert!(compose.contains("dockerfile: Dockerfile"));
    assert!(compose.contains("env_file:"));
    assert!(compose.contains("${GRIP_EDGE_PORT:-8787}:8787"));
}

#[test]
fn env_sample_documents_required_variables() {
    let env_sample = fs::read_to_string(".env.sample").expect(".env.sample should be present");
    for key in [
        "GRIP_EDGE_LISTEN_ADDR=",
        "GRIP_EDGE_PORT=",
        "GRIP_SEED_OWNER_ID=",
        "GRIP_SEED_TOKEN=",
    ] {
        assert!(env_sample.contains(key), ".env.sample should include {key}");
    }
}
