use assert_cmd::Command;

const HTTP_PATH_INVALID_SNAPSHOT: &str = "Diagnostic { message: \"http --path `api` is invalid: it must start with `/` and contain no whitespace\", code: \"grip::cli::http_path_invalid\", help: \"Use a path such as `/` or `/api` with no whitespace.\", caused by: \"HttpPathInvalid(\\\"api\\\")\" }\nNOTE: If you're looking for the fancy error reports, install miette with the `fancy` feature, or write your own and hook it up with miette::set_hook().";

const LOGIN_TOKEN_EMPTY_SNAPSHOT: &str = "Diagnostic { message: \"login token cannot be empty\", code: \"grip::cli::login_token_empty\", help: \"Pass a non-empty `--token` value, for example `grip login --token <TOKEN>`.\", caused by: \"LoginTokenEmpty\" }\nNOTE: If you're looking for the fancy error reports, install miette with the `fancy` feature, or write your own and hook it up with miette::set_hook().";

fn grip_cmd() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("grip"))
}

#[test]
fn miette_snapshot_for_http_path_validation_error() {
    let output = grip_cmd()
        .args(["http", "8080", "--path", "api"])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let stderr = normalize_stderr(&output);
    assert!(stderr.contains("grip::cli::http_path_invalid"));
    assert!(stderr.contains("Use a path such as `/` or `/api` with no whitespace."));
    assert!(stderr.contains("HttpPathInvalid(\\\"api\\\")"));
    assert_eq!(stderr, HTTP_PATH_INVALID_SNAPSHOT);
}

#[test]
fn miette_snapshot_for_login_token_validation_error() {
    let output = grip_cmd()
        .args(["login", "--token", " "])
        .assert()
        .failure()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let stderr = normalize_stderr(&output);
    assert!(stderr.contains("grip::cli::login_token_empty"));
    assert!(stderr
        .contains("Pass a non-empty `--token` value, for example `grip login --token <TOKEN>`.",));
    assert!(stderr.contains("LoginTokenEmpty"));
    assert_eq!(stderr, LOGIN_TOKEN_EMPTY_SNAPSHOT);
}

fn normalize_stderr(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .replace("\r\n", "\n")
        .trim_end()
        .to_string()
}
