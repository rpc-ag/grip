use std::fs;

#[test]
fn production_deployment_guide_covers_systemd_caddy_and_wildcard_subdomains() {
    let doc = fs::read_to_string("docs/production-deployment-guide.md")
        .expect("production deployment guide should exist");
    let caddy = fs::read_to_string("deploy/caddy/Caddyfile.production.example")
        .expect("production caddy example should exist");
    let unit = fs::read_to_string("deploy/systemd/grip-edge.service")
        .expect("systemd service unit should exist");
    let env = fs::read_to_string("deploy/systemd/grip-edge.env.example")
        .expect("systemd env example should exist");

    assert!(doc.contains("# Production Deployment Guide (Systemd + Caddy Wildcard)"));
    assert!(doc.contains("systemctl enable --now grip-edge"));
    assert!(doc.contains("journalctl -u grip-edge -f"));
    assert!(doc.contains("A *.grip.example.com -> <EDGE_PUBLIC_IP>"));
    assert!(doc.contains("GRIP_TUNNEL_BASE_DOMAIN"));
    assert!(doc.contains("https://grip.example.com/v1/tokens/validate"));
    assert!(doc.contains("https://01khnmrv31bsawtp3k4t0p44dv.grip.example.com/"));
    assert!(doc.contains("control-plane tunnel state is in-memory"));
    assert!(doc.contains("Caddy HTTP/2 cleartext (`h2c`) upstream"));

    assert!(caddy.contains("grip.example.com, *.grip.example.com"));
    assert!(caddy.contains("reverse_proxy 127.0.0.1:8787"));
    assert!(caddy.contains("header_up Host {http.request.host}"));
    assert!(caddy.contains("header_up X-Grip-Original-Host {http.request.host}"));
    assert!(caddy.contains("versions h2c"));
    assert!(caddy.contains("tls {"));

    assert!(unit.contains("EnvironmentFile=/etc/grip/grip-edge.env"));
    assert!(unit.contains("ExecStart=/usr/local/bin/grip-edge"));
    assert!(unit.contains("Restart=always"));
    assert!(unit.contains("ProtectSystem=strict"));

    assert!(env.contains("GRIP_EDGE_LISTEN_ADDR=127.0.0.1:8787"));
    assert!(env.contains("GRIP_TUNNEL_BASE_DOMAIN=grip.example.com"));
}
