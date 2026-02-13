use std::fs;

#[test]
fn troubleshooting_matrix_covers_dns_tls_auth_and_connectivity() {
    let matrix = fs::read_to_string("docs/troubleshooting-matrix.md")
        .expect("troubleshooting matrix doc should exist");

    assert!(matrix.contains("# Troubleshooting Matrix (MVP)"));

    for area in ["DNS", "TLS", "Auth", "Connectivity"] {
        assert!(
            matrix.contains(area),
            "matrix should include area {area}"
        );
    }

    assert!(matrix.contains("dig +short <public-host>"));
    assert!(matrix.contains("openssl s_client -connect <public-host>:443 -servername <public-host>"));
    assert!(matrix.contains("http://127.0.0.1:8787/v1/tokens/validate"));
    assert!(matrix.contains("http://127.0.0.1:8787/healthz"));
    assert!(matrix.contains("cargo run --bin grip -- status"));
    assert!(matrix.contains("docker compose logs -f grip-edge"));
}
