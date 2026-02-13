use assert_cmd::Command;
use predicates::str::contains;

fn grip_cmd() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("grip"))
}

#[test]
fn root_help_lists_mvp_commands_and_exit_codes() {
    grip_cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("login"))
        .stdout(contains("http"))
        .stdout(contains("tcp"))
        .stdout(contains("status"))
        .stdout(contains("logout"))
        .stdout(contains("--profile <PROFILE>"))
        .stdout(contains("GRIP_PROFILE"))
        .stdout(contains("Exit codes:"))
        .stdout(contains("0 = success"))
        .stdout(contains("2 = usage/configuration error"))
        .stdout(contains("10+ = runtime/operator error"));
}

#[test]
fn status_help_marks_live_mode_as_opt_in() {
    grip_cmd()
        .args(["status", "--help"])
        .assert()
        .success()
        .stdout(contains("--live"))
        .stdout(contains("opt in with --live"));
}

#[test]
fn clap_usage_errors_exit_with_code_two() {
    grip_cmd().arg("http").assert().failure().code(2);
}
