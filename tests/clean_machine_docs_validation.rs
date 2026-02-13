use assert_cmd::Command;
use predicates::str::contains;
use std::fs;

fn grip_cmd(temp: &tempfile::TempDir) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("grip"));
    cmd.current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH");
    cmd
}

#[test]
fn quickstart_and_troubleshooting_docs_are_clean_machine_validated() {
    let quickstart =
        fs::read_to_string("docs/quickstart-one-minute.md").expect("quickstart doc should exist");
    let troubleshooting = fs::read_to_string("docs/troubleshooting-matrix.md")
        .expect("troubleshooting matrix doc should exist");

    for forbidden in ["/Users/", "C:\\\\"] {
        assert!(
            !quickstart.contains(forbidden),
            "quickstart should avoid machine-specific path {forbidden}"
        );
        assert!(
            !troubleshooting.contains(forbidden),
            "troubleshooting should avoid machine-specific path {forbidden}"
        );
    }

    assert!(quickstart.contains("## Prerequisites"));
    assert!(quickstart.contains("Clean checkout of this repository"));
    assert!(quickstart.contains("Docker with Compose support"));
    assert!(quickstart.contains("Rust toolchain (`cargo`)"));
    assert!(quickstart.contains("cp .env.sample .env"));
    assert!(quickstart.contains("docker compose up --build -d"));
    assert!(quickstart.contains("curl -sS http://127.0.0.1:8787/healthz"));

    assert!(troubleshooting.contains("## Clean-machine prerequisites"));
    assert!(troubleshooting.contains("dig +short <public-host>"));
    assert!(troubleshooting.contains(
        "openssl s_client -connect <public-host>:443 -servername <public-host>"
    ));
    assert!(troubleshooting.contains("docker compose logs -f grip-edge"));

    let temp = tempfile::tempdir().expect("tempdir should exist");
    grip_cmd(&temp)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("mode=plain"));

    grip_cmd(&temp)
        .args(["status", "--live"])
        .assert()
        .success()
        .stdout(contains("requests/sec sparkline"));
}
