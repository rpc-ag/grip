use assert_cmd::Command;
use predicates::str::contains;
use std::fs;

fn grip_cmd() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("grip"))
}

#[test]
fn cli_profile_rejects_unknown_values() {
    let temp = tempfile::tempdir().expect("tempdir should exist");

    grip_cmd()
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .args(["--profile", "staging", "status"])
        .assert()
        .failure()
        .code(2)
        .stderr(contains("unknown runtime profile `staging` from --profile"))
        .stderr(contains("grip::cli::unknown_profile"));
}

#[test]
fn cli_profile_takes_precedence_over_invalid_env_profile() {
    let temp = tempfile::tempdir().expect("tempdir should exist");

    grip_cmd()
        .current_dir(temp.path())
        .env("GRIP_PROFILE", "invalid-profile")
        .env_remove("GRIP_CONFIG_PATH")
        .args(["--profile", "production", "status"])
        .assert()
        .success()
        .stdout(contains("mode=plain"));
}

#[test]
fn env_profile_takes_precedence_over_invalid_config_profile() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    fs::write(
        temp.path().join("grip.toml"),
        "profile = \"invalid-profile\"\n",
    )
    .expect("config file should be written");

    grip_cmd()
        .current_dir(temp.path())
        .env("GRIP_PROFILE", "debug")
        .env_remove("GRIP_CONFIG_PATH")
        .args(["status"])
        .assert()
        .success()
        .stdout(contains("mode=plain"));
}

#[test]
fn config_profile_rejects_unknown_values_when_higher_precedence_sources_absent() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    fs::write(
        temp.path().join("grip.toml"),
        "profile = \"invalid-profile\"\n",
    )
    .expect("config file should be written");

    grip_cmd()
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .args(["status"])
        .assert()
        .failure()
        .code(2)
        .stderr(contains(
            "unknown runtime profile `invalid-profile` from config file",
        ))
        .stderr(contains("grip::cli::unknown_profile"));
}
