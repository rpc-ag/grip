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
fn http_tunnel_id_validation_rejects_non_ulid() {
    grip_cmd()
        .args(["http", "8080", "--tunnel-id", "not-a-ulid"])
        .assert()
        .failure()
        .code(2)
        .stderr(contains("http --tunnel-id `not-a-ulid` is invalid"))
        .stderr(contains("grip::cli::http_tunnel_id_invalid"))
        .stderr(contains("Use a valid ULID"));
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
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener should bind");
        let addr = listener.local_addr().expect("listener addr should exist");
        let app =
            grip::control_api::router(grip::control_api::ControlApiState::with_seed_tokens([
                grip::control_api::SeedToken {
                    owner_id: "dev-owner".to_string(),
                    token: "dev-token".to_string(),
                },
            ]));
        tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("control api test server should run");
        });
        format!("http://{addr}")
    });

    let token_file = temp.path().join("auth-token.txt");
    grip_cmd()
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env("GRIP_AUTH_TOKEN_FILE", token_file.display().to_string())
        .args(["login", "--token", "dev-token"])
        .assert()
        .success();

    grip_cmd()
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env("GRIP_AUTH_TOKEN_FILE", token_file.display().to_string())
        .args(["http", "8080", "--path", "/api", "--oneshot"])
        .assert()
        .success()
        .stdout(contains("http tunnel created:"));
}
