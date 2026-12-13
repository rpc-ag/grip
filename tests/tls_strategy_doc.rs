use std::fs;

#[test]
fn tls_strategy_doc_and_artifacts_are_runnable_for_dev_and_staging() {
    let doc = fs::read_to_string("docs/tls-strategy.md").expect("tls strategy doc should exist");

    assert!(doc.contains("# TLS Strategy (Dev and Staging)"));
    assert!(doc.contains("Option A: Dev self-signed TLS (runnable)"));
    assert!(doc.contains("Option B: Staging proxy-terminated TLS (runnable)"));

    assert!(doc.contains("./deploy/tls/generate-self-signed.sh"));
    assert!(doc.contains(
        "docker compose -f docker-compose.yml -f deploy/tls/docker-compose.tls.yml up -d"
    ));
    assert!(doc.contains("curl -k -sS https://127.0.0.1:8443/healthz"));
    assert!(doc.contains("openssl s_client -connect 127.0.0.1:8443 -servername localhost"));

    let caddyfile =
        fs::read_to_string("deploy/tls/Caddyfile").expect("caddyfile should be present");
    assert!(caddyfile.contains("reverse_proxy grip-edge:8787"));
    assert!(caddyfile.contains("versions h2c"));
    assert!(caddyfile.contains("tls /certs/dev-cert.pem /certs/dev-key.pem"));

    let compose = fs::read_to_string("deploy/tls/docker-compose.tls.yml")
        .expect("tls compose overlay should exist");
    assert!(compose.contains("edge-tls-proxy"));
    assert!(compose.contains("caddy:2.8-alpine"));

    let script = fs::read_to_string("deploy/tls/generate-self-signed.sh")
        .expect("self-signed generation script should exist");
    assert!(script.contains("openssl req"));
    assert!(script.contains("subjectAltName=DNS:localhost,IP:127.0.0.1"));
}
