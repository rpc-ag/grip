use assert_cmd::Command;
use predicates::str::contains;

fn grip_cmd() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("grip"))
}

#[test]
fn http_path_validation_rejects_non_slash_prefix() {
    grip_cmd()
        .args(["http", "8080", "--path", "api"])
        .assert()
        .failure()
        .code(2)
        .stderr(contains("http --path `api` is invalid"))
        .stderr(contains("grip::cli::http_path_invalid"))
        .stderr(contains(
            "Use a path such as `/` or `/api` with no whitespace.",
        ));
}

#[test]
fn login_validation_rejects_blank_token() {
    grip_cmd()
        .args(["login", "--token", " "])
        .assert()
        .failure()
        .code(2)
        .stderr(contains("login token cannot be empty"))
        .stderr(contains("grip::cli::login_token_empty"))
        .stderr(contains("Pass a non-empty `--token` value"));
}

#[test]
fn valid_command_specific_config_passes() {
    grip_cmd()
        .args(["http", "8080", "--path", "/api"])
        .assert()
        .success()
        .stdout(contains("http tunnel requested on local port 8080"));
}
