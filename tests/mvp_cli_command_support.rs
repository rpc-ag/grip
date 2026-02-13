use assert_cmd::Command;
use predicates::str::contains;

fn grip_cmd(temp: &tempfile::TempDir) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("grip"));
    cmd.current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH");
    cmd
}

#[test]
fn mvp_cli_supports_login_http_tcp_status_and_logout_commands() {
    let temp = tempfile::tempdir().expect("tempdir should exist");

    grip_cmd(&temp)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login command accepted"));

    grip_cmd(&temp)
        .args(["http", "3000"])
        .assert()
        .success()
        .stdout(contains("http tunnel requested on local port 3000"));

    grip_cmd(&temp)
        .args(["tcp", "5432"])
        .assert()
        .success()
        .stdout(contains("tcp tunnel requested on local port 5432"));

    grip_cmd(&temp)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("mode=plain"));

    grip_cmd(&temp)
        .arg("logout")
        .assert()
        .success()
        .stdout(contains("logout command accepted"));
}
