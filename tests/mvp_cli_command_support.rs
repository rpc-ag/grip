use assert_cmd::Command;
use predicates::str::contains;
use std::process::Stdio;
use std::time::{Duration, Instant};

fn grip_cmd(temp: &tempfile::TempDir, edge_url: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("grip"));
    cmd.current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .env("GRIP_EDGE_BASE_URL", edge_url)
        .env(
            "GRIP_AUTH_TOKEN_FILE",
            temp.path().join("auth-token.txt").display().to_string(),
        );
    cmd
}

fn spawn_edge(runtime: &tokio::runtime::Runtime) -> String {
    runtime.block_on(async {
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
    })
}

fn wait_for_tunnel_registration(
    runtime: &tokio::runtime::Runtime,
    edge_url: &str,
    tunnel_id: &str,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let registered = runtime.block_on(async {
            let response = match reqwest::Client::new()
                .get(format!("{edge_url}/v1/tunnels"))
                .bearer_auth("dev-token")
                .send()
                .await
            {
                Ok(response) => response,
                Err(_) => return false,
            };

            if !response.status().is_success() {
                return false;
            }

            let payload: serde_json::Value = match response.json().await {
                Ok(payload) => payload,
                Err(_) => return false,
            };

            payload["tunnels"].as_array().is_some_and(|tunnels| {
                tunnels
                    .iter()
                    .any(|tunnel| tunnel["id"].as_str().is_some_and(|id| id == tunnel_id))
            })
        });

        if registered {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn delete_tunnel_registration(runtime: &tokio::runtime::Runtime, edge_url: &str, tunnel_id: &str) {
    runtime.block_on(async {
        let response = reqwest::Client::new()
            .delete(format!("{edge_url}/v1/tunnels/{tunnel_id}"))
            .bearer_auth("dev-token")
            .header("Idempotency-Key", "test-http-heartbeat-delete")
            .send()
            .await
            .expect("delete tunnel request should complete");
        assert_eq!(
            response.status(),
            reqwest::StatusCode::NO_CONTENT,
            "delete tunnel should return 204"
        );
    });
}

#[test]
fn mvp_cli_supports_login_http_tcp_status_and_logout_commands() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = spawn_edge(&runtime);
    let requested_tunnel_id = "01khnmrv31bsawtp3k4t0p44dv";

    grip_cmd(&temp, &edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login succeeded"))
        .stderr(contains(format!(
            "[edge] GET {edge_url}/v1/tokens/validate -> 200 ("
        )));

    grip_cmd(&temp, &edge_url)
        .args([
            "http",
            "3000",
            "--oneshot",
            "--tunnel-id",
            requested_tunnel_id,
        ])
        .assert()
        .success()
        .stdout(contains("http tunnel created:"))
        .stdout(contains(format!("id={requested_tunnel_id}")))
        .stderr(contains(format!(
            "[edge] POST {edge_url}/v1/tunnels -> 201 ("
        )));

    grip_cmd(&temp, &edge_url)
        .args(["tcp", "5432", "--oneshot"])
        .assert()
        .success()
        .stdout(contains("tcp tunnel created:"))
        .stderr(contains(format!(
            "[edge] POST {edge_url}/v1/tunnels -> 201 ("
        )));

    grip_cmd(&temp, &edge_url)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("mode=plain"));

    grip_cmd(&temp, &edge_url)
        .arg("logout")
        .assert()
        .success()
        .stdout(contains("logout succeeded"));
}

#[test]
fn http_command_stays_running_by_default() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = spawn_edge(&runtime);

    grip_cmd(&temp, &edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login succeeded"));

    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin!("grip"))
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env(
            "GRIP_AUTH_TOKEN_FILE",
            temp.path().join("auth-token.txt").display().to_string(),
        )
        .args(["http", "3000"])
        .spawn()
        .expect("http command should spawn");

    std::thread::sleep(Duration::from_millis(300));
    let status = child
        .try_wait()
        .expect("http process status should be readable");
    assert!(
        status.is_none(),
        "default http command should remain active until interrupted"
    );

    child.kill().expect("http command should be killable");
    let _ = child.wait();
}

#[test]
fn tcp_command_stays_running_by_default() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = spawn_edge(&runtime);

    grip_cmd(&temp, &edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login succeeded"));

    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin!("grip"))
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env("GRIP_TCP_EDGE_HEARTBEAT_INTERVAL_MS", "250")
        .env(
            "GRIP_AUTH_TOKEN_FILE",
            temp.path().join("auth-token.txt").display().to_string(),
        )
        .args(["tcp", "5432"])
        .spawn()
        .expect("tcp command should spawn");

    std::thread::sleep(Duration::from_millis(300));
    let status = child
        .try_wait()
        .expect("tcp process status should be readable");
    assert!(
        status.is_none(),
        "default tcp command should remain active until interrupted"
    );

    child.kill().expect("tcp command should be killable");
    let _ = child.wait();
}

#[test]
fn login_retries_edge_connection_once_with_reconnect_notice_and_backoff() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let failing_edge_url = "http://127.0.0.1:1";
    let started = Instant::now();
    let output = grip_cmd(&temp, failing_edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let elapsed = started.elapsed();

    assert!(
        elapsed >= Duration::from_secs(3),
        "expected at least 3s reconnect backoff, got {:?}",
        elapsed
    );

    let stderr = String::from_utf8_lossy(&output);
    let request_log_prefix = "[edge] GET http://127.0.0.1:1/v1/tokens/validate -> transport_error";
    let request_attempts = stderr.matches(request_log_prefix).count();
    assert_eq!(
        request_attempts, 2,
        "expected one retry after initial failure, stderr:\n{}",
        stderr
    );
    assert!(
        stderr.contains(
            "[edge] connection failed, reconnecting in 3s and retrying GET \
http://127.0.0.1:1/v1/tokens/validate"
        ),
        "expected reconnect message, stderr:\n{}",
        stderr
    );
    assert!(
        stderr.contains("ms):"),
        "expected request timing logs in stderr:\n{}",
        stderr
    );
}

#[test]
fn http_command_re_registers_tunnel_when_control_plane_registration_is_lost() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = spawn_edge(&runtime);
    let requested_tunnel_id = "01khnpran6zpj1egmvdcmc8pk3";

    grip_cmd(&temp, &edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login succeeded"));

    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin!("grip"))
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env("GRIP_HTTP_EDGE_HEARTBEAT_INTERVAL_MS", "250")
        .env(
            "GRIP_AUTH_TOKEN_FILE",
            temp.path().join("auth-token.txt").display().to_string(),
        )
        .args(["http", "3000", "--tunnel-id", requested_tunnel_id])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("http command should spawn");

    let initially_registered = wait_for_tunnel_registration(
        &runtime,
        &edge_url,
        requested_tunnel_id,
        Duration::from_secs(12),
    );
    assert!(
        initially_registered,
        "expected tunnel to be registered before forced deletion"
    );

    delete_tunnel_registration(&runtime, &edge_url, requested_tunnel_id);

    let re_registered = wait_for_tunnel_registration(
        &runtime,
        &edge_url,
        requested_tunnel_id,
        Duration::from_secs(12),
    );

    child.kill().expect("http command should be killable");
    let output = child
        .wait_with_output()
        .expect("http command output should be readable");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        re_registered,
        "expected tunnel to be re-registered after deletion; stdout:\n{}\nstderr:\n{}",
        stdout, stderr
    );
    assert!(
        stdout.contains("http tunnel reconnected:")
            || stderr.contains("is not registered on control plane, reconnecting"),
        "expected reconnect logs; stdout:\n{}\nstderr:\n{}",
        stdout,
        stderr
    );
}

#[test]
fn tcp_command_re_registers_tunnel_when_control_plane_registration_is_lost() {
    let temp = tempfile::tempdir().expect("tempdir should exist");
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime should initialize");
    let edge_url = spawn_edge(&runtime);
    let requested_tunnel_id = "01khnpran6zpj1egmvdcmc8pk4";

    grip_cmd(&temp, &edge_url)
        .args(["login", "--token", "dev-token"])
        .assert()
        .success()
        .stdout(contains("login succeeded"));

    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin!("grip"))
        .current_dir(temp.path())
        .env_remove("GRIP_PROFILE")
        .env_remove("GRIP_CONFIG_PATH")
        .env("GRIP_EDGE_BASE_URL", &edge_url)
        .env("GRIP_TCP_EDGE_HEARTBEAT_INTERVAL_MS", "250")
        .env(
            "GRIP_AUTH_TOKEN_FILE",
            temp.path().join("auth-token.txt").display().to_string(),
        )
        .args(["tcp", "5432", "--tunnel-id", requested_tunnel_id])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("tcp command should spawn");

    let initially_registered = wait_for_tunnel_registration(
        &runtime,
        &edge_url,
        requested_tunnel_id,
        Duration::from_secs(12),
    );
    assert!(
        initially_registered,
        "expected tcp tunnel to be registered before forced deletion"
    );

    delete_tunnel_registration(&runtime, &edge_url, requested_tunnel_id);

    let re_registered = wait_for_tunnel_registration(
        &runtime,
        &edge_url,
        requested_tunnel_id,
        Duration::from_secs(12),
    );

    child.kill().expect("tcp command should be killable");
    let output = child
        .wait_with_output()
        .expect("tcp command output should be readable");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        re_registered,
        "expected tcp tunnel to be re-registered after deletion; stdout:\n{}\nstderr:\n{}",
        stdout, stderr
    );
    assert!(
        stdout.contains("tcp tunnel reconnected:")
            || stderr.contains("tcp tunnel")
                && stderr.contains("is not registered on control plane, reconnecting"),
        "expected tcp reconnect logs; stdout:\n{}\nstderr:\n{}",
        stdout,
        stderr
    );
}
