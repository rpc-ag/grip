use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use grip::cli::validation::{validate, SshConfig, SshTarget, ValidatedCommand};
use grip::cli::Cli;
use grip::control_api::{CreateTunnelRequest, Tunnel, TunnelProtocol};
use grip::error::{CliRuntimeError, GripError};
use grip::http_proxy::HttpForwarder;
use grip::runtime::task::spawn_task;
use grip::ssh_share::{
    random_token, SessionCipher, FRAME_CONTROL, FRAME_CREDIT, FRAME_REPLAY, FRAME_RESIZE,
    FRAME_TERMINAL,
};
use grip::status::{render_live, render_plain, StatusSnapshot};
use miette::Report;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, PtySize};
use qrcode::render::unicode;
use qrcode::{EcLevel, QrCode};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::env;
use std::io::{IsTerminal, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as ClientWsMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const AUTH_TOKEN_ENV: &str = "GRIP_TOKEN";
const AUTH_TOKEN_FILE_ENV: &str = "GRIP_AUTH_TOKEN_FILE";
const SSH_INVITE_STATE_DIR_ENV: &str = "GRIP_SSH_STATE_DIR";
const TUNNEL_BASE_DOMAIN_ENV: &str = "GRIP_TUNNEL_BASE_DOMAIN";
const DEFAULT_TUNNEL_BASE_DOMAIN: &str = "grip.local";
const HTTP_EDGE_HEARTBEAT_INTERVAL_MS_ENV: &str = "GRIP_HTTP_EDGE_HEARTBEAT_INTERVAL_MS";
const DEFAULT_HTTP_EDGE_HEARTBEAT_INTERVAL_MS: u64 = 5_000;
const TCP_EDGE_HEARTBEAT_INTERVAL_MS_ENV: &str = "GRIP_TCP_EDGE_HEARTBEAT_INTERVAL_MS";
const DEFAULT_TCP_EDGE_HEARTBEAT_INTERVAL_MS: u64 = 5_000;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let exit_code = err.exit_code();
            eprintln!("{:?}", Report::new(err));
            ExitCode::from(exit_code)
        }
    }
}

async fn run() -> Result<(), GripError> {
    let cli = Cli::parse();
    let validated = validate(cli)?;
    let edge = EdgeClient::new(&validated.edge_base_url)?;
    let tunnel_base_domain = tunnel_base_domain();

    match validated.command {
        ValidatedCommand::Login(login) => {
            let token_info = edge.validate_token(&login.token).await?;
            persist_auth_token(&login.token)?;
            println!(
                "login succeeded (owner_id={}); edge={}",
                token_info.owner_id, edge.base_url
            );
        }
        ValidatedCommand::Http(http) => {
            let token = load_auth_token()?;
            if http.oneshot {
                let created = create_http_tunnel(
                    &edge,
                    &token,
                    http.port,
                    http.port,
                    &http.path,
                    http.tunnel_id.as_deref(),
                )
                .await?;
                println!(
                    "http tunnel created: id={} name={} local_port={}",
                    created.id, created.name, http.port
                );
                println!(
                    "forward test URL: {}",
                    edge.tunnel_public_url(&created.id, &http.path, &tunnel_base_domain)
                );
            } else {
                run_http_relay_session(
                    &edge,
                    &token,
                    http.port,
                    &http.path,
                    &tunnel_base_domain,
                    http.tunnel_id.as_deref(),
                )
                .await?;
            }
        }
        ValidatedCommand::Tcp(tcp) => {
            let token = load_auth_token()?;
            if tcp.oneshot {
                let created =
                    create_tcp_tunnel(&edge, &token, tcp.port, tcp.tunnel_id.as_deref()).await?;
                println!(
                    "tcp tunnel created: id={} name={} local_port={}",
                    created.id, created.name, created.destination_port
                );
            } else {
                run_tcp_tunnel_session(&edge, &token, tcp.port, tcp.tunnel_id.as_deref()).await?;
            }
        }
        ValidatedCommand::Ssh(ssh) => {
            let token = load_auth_token()?;
            run_ssh_share_session(&edge, &token, &tunnel_base_domain, ssh).await?;
        }
        ValidatedCommand::SshList => {
            let token = load_auth_token()?;
            print_ssh_shares(&edge.list_ssh_shares(&token).await?.shares, None);
        }
        ValidatedCommand::SshSessions(share_id) => {
            let token = load_auth_token()?;
            print_ssh_shares(&edge.list_ssh_shares(&token).await?.shares, Some(&share_id));
        }
        ValidatedCommand::SshInvite(share_id) => {
            let token = load_auth_token()?;
            let state = load_local_ssh_invite_state(&share_id)?;
            let invite = edge.mint_ssh_join_token(&token, &share_id).await?;
            let url = format!(
                "{}://{}.{}/#join={}&k={}",
                state.scheme, share_id, state.tunnel_base_domain, invite.join_token, state.key
            );
            print_ssh_invite(&url, invite.expires_at_unix);
        }
        ValidatedCommand::SshStop(share_id) => {
            let token = load_auth_token()?;
            edge.revoke_ssh_share(&token, &share_id).await?;
            remove_local_ssh_invite_state(&share_id)?;
            println!("SSH share stopped: {share_id}");
        }
        ValidatedCommand::Status(status) => {
            let snapshot = StatusSnapshot::sample();
            if status.live {
                println!("{}", render_live(&snapshot))
            } else {
                println!("{}", render_plain(&snapshot))
            }
        }
        ValidatedCommand::Logout => {
            clear_auth_token()?;
            println!("logout succeeded");
        }
    }
    Ok(())
}

const SSH_RING_BUFFER_BYTES: usize = 256 * 1024;
const SSH_NETWORK_WINDOW_BYTES: u64 = 256 * 1024;
const SSH_PTY_READ_CHUNK_BYTES: usize = 8 * 1024;
const SSH_DETACH_GRACE: Duration = Duration::from_secs(15 * 60);

enum PtyInput {
    Data(Vec<u8>),
    Resize { cols: u16, rows: u16 },
}

enum LocalTerminalEvent {
    Key(KeyEvent),
    Resize { cols: u16, rows: u16 },
}

struct PtyRuntime {
    input: mpsc::Sender<PtyInput>,
    output: Option<mpsc::Receiver<axum::body::Bytes>>,
    exited: oneshot::Receiver<String>,
    process_group: Option<i32>,
    child_killer: Arc<Mutex<Box<dyn ChildKiller + Send + Sync>>>,
}

impl PtyRuntime {
    fn terminate(&self) {
        #[cfg(unix)]
        if let Some(process_group) = self.process_group {
            let process_group = nix::unistd::Pid::from_raw(process_group);
            let _ = nix::sys::signal::killpg(process_group, nix::sys::signal::Signal::SIGTERM);
            thread::sleep(Duration::from_millis(300));
            let _ = nix::sys::signal::killpg(process_group, nix::sys::signal::Signal::SIGKILL);
            return;
        }

        if let Ok(mut killer) = self.child_killer.lock() {
            let _ = killer.kill();
        }
    }
}

struct RawTerminalGuard {
    enabled: bool,
}

impl RawTerminalGuard {
    fn enter(enabled: bool) -> Result<Self, GripError> {
        if enabled {
            enable_raw_mode().map_err(|error| {
                CliRuntimeError::SshSessionFailed(format!(
                    "could not enable terminal input: {error}"
                ))
            })?;
            if let Err(error) = execute!(std::io::stdout(), EnterAlternateScreen) {
                let _ = disable_raw_mode();
                return Err(CliRuntimeError::SshSessionFailed(format!(
                    "could not enter terminal watch view: {error}"
                ))
                .into());
            }
        }
        Ok(Self { enabled })
    }
}

impl Drop for RawTerminalGuard {
    fn drop(&mut self) {
        if self.enabled {
            let _ = execute!(std::io::stdout(), LeaveAlternateScreen);
            let _ = disable_raw_mode();
        }
    }
}

fn spawn_local_pty(target: &SshTarget) -> Result<PtyRuntime, GripError> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| {
            CliRuntimeError::SshSessionFailed(format!("could not create local PTY: {error}"))
        })?;

    let mut command = match target {
        SshTarget::LocalPty { cwd } => {
            let mut command = CommandBuilder::new_default_prog();
            if let Some(cwd) = cwd {
                command.cwd(cwd);
            }
            command
        }
        SshTarget::Docker { container, cwd } => {
            let mut command = CommandBuilder::new("docker");
            command.args(["exec", "-it"]);
            if let Some(cwd) = cwd {
                command.args(["--workdir", &cwd.to_string_lossy()]);
            }
            command.args([container.as_str(), "/bin/sh", "-l"]);
            command
        }
        SshTarget::OpenSsh { destination } => {
            let mut command = CommandBuilder::new("ssh");
            command.args(["-tt", destination.as_str()]);
            command
        }
    };
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    // NO_COLOR is inherited from the owner's login shell. It makes TUIs such
    // as Codex deliberately emit a monochrome interface even though Grip's
    // browser terminal supports ANSI and truecolor output.
    command.env_remove("NO_COLOR");

    let child = pair.slave.spawn_command(command).map_err(|error| {
        CliRuntimeError::SshSessionFailed(format!("could not start local target: {error}"))
    })?;
    let child_killer = Arc::new(Mutex::new(child.clone_killer()));
    #[cfg(unix)]
    let process_group = pair.master.process_group_leader().map(|value| value as i32);
    #[cfg(not(unix))]
    let process_group = None;

    let reader = pair.master.try_clone_reader().map_err(|error| {
        CliRuntimeError::SshSessionFailed(format!("could not read local PTY: {error}"))
    })?;
    let writer = pair.master.take_writer().map_err(|error| {
        CliRuntimeError::SshSessionFailed(format!("could not write local PTY: {error}"))
    })?;
    let master = Arc::new(Mutex::new(pair.master));

    let (input_tx, mut input_rx) = mpsc::channel::<PtyInput>(64);
    let writer_master = Arc::clone(&master);
    thread::spawn(move || {
        let mut writer = writer;
        while let Some(input) = input_rx.blocking_recv() {
            match input {
                PtyInput::Data(bytes) => {
                    if writer.write_all(&bytes).is_err() || writer.flush().is_err() {
                        break;
                    }
                }
                PtyInput::Resize { cols, rows } => {
                    if let Ok(master) = writer_master.lock() {
                        let _ = master.resize(PtySize {
                            rows,
                            cols,
                            pixel_width: 0,
                            pixel_height: 0,
                        });
                    }
                }
            }
        }
    });

    let (output_tx, output_rx) = mpsc::channel(32);
    thread::spawn(move || {
        let mut reader = reader;
        let mut buffer = vec![0u8; SSH_PTY_READ_CHUNK_BYTES];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(length) => {
                    if output_tx
                        .blocking_send(axum::body::Bytes::copy_from_slice(&buffer[..length]))
                        .is_err()
                    {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });

    let (exit_tx, exited) = oneshot::channel();
    thread::spawn(move || {
        let mut child = child;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let _ = exit_tx.send(format!(
                        "local target exited with status {}",
                        status.exit_code()
                    ));
                    break;
                }
                Ok(None) => thread::sleep(Duration::from_millis(150)),
                Err(error) => {
                    let _ = exit_tx.send(format!("could not observe local target exit: {error}"));
                    break;
                }
            }
        }
    });

    Ok(PtyRuntime {
        input: input_tx,
        output: Some(output_rx),
        exited,
        process_group,
        child_killer,
    })
}

fn local_terminal_events(interactive: bool) -> mpsc::Receiver<LocalTerminalEvent> {
    let (sender, receiver) = mpsc::channel(64);
    if interactive {
        thread::spawn(move || loop {
            match event::poll(Duration::from_millis(100)) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(key)) => {
                        if key.kind == KeyEventKind::Release {
                            continue;
                        }
                        if sender.blocking_send(LocalTerminalEvent::Key(key)).is_err() {
                            break;
                        }
                    }
                    Ok(Event::Resize(cols, rows)) => {
                        if sender
                            .blocking_send(LocalTerminalEvent::Resize { cols, rows })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                },
                Ok(false) => {}
                Err(_) => break,
            }
        });
    }
    receiver
}

fn terminal_display_channel(watch_output: Arc<AtomicBool>) -> mpsc::Sender<axum::body::Bytes> {
    let (sender, mut receiver) = mpsc::channel::<axum::body::Bytes>(32);
    thread::spawn(move || {
        while let Some(bytes) = receiver.blocking_recv() {
            if !watch_output.load(Ordering::Relaxed) {
                continue;
            }
            let stdout = std::io::stdout();
            let mut stdout = stdout.lock();
            if stdout.write_all(&bytes).is_err() || stdout.flush().is_err() {
                break;
            }
        }
    });
    sender
}

fn key_event_bytes(key: KeyEvent) -> Option<Vec<u8>> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char(character) = key.code {
            let character = character.to_ascii_lowercase();
            if character.is_ascii_lowercase() {
                return Some(vec![character as u8 - b'a' + 1]);
            }
        }
    }
    let bytes = match key.code {
        KeyCode::Char(character) => character.to_string().into_bytes(),
        KeyCode::Enter => b"\r".to_vec(),
        KeyCode::Tab => b"\t".to_vec(),
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => b"\x1b[A".to_vec(),
        KeyCode::Down => b"\x1b[B".to_vec(),
        KeyCode::Right => b"\x1b[C".to_vec(),
        KeyCode::Left => b"\x1b[D".to_vec(),
        KeyCode::Home => b"\x1b[H".to_vec(),
        KeyCode::End => b"\x1b[F".to_vec(),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        _ => return None,
    };
    Some(bytes)
}

fn copy_share_url(url: &str) -> bool {
    #[cfg(target_os = "macos")]
    let commands: &[(&str, &[&str])] = &[("pbcopy", &[])];
    #[cfg(target_os = "windows")]
    let commands: &[(&str, &[&str])] = &[("clip", &[])];
    #[cfg(target_os = "linux")]
    let commands: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let commands: &[(&str, &[&str])] = &[];

    for (program, args) in commands {
        let Ok(mut child) = ProcessCommand::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut input) = child.stdin.take() {
            if input.write_all(url.as_bytes()).is_err() {
                continue;
            }
        }
        if child.wait().map(|status| status.success()).unwrap_or(false) {
            return true;
        }
    }
    false
}

fn show_qr(url: &str) {
    let Ok(code) = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::L) else {
        return;
    };
    let rendered = code
        .render::<unicode::Dense1x2>()
        .quiet_zone(true)
        .dark_color(unicode::Dense1x2::Light)
        .light_color(unicode::Dense1x2::Dark)
        .build();
    for row in rendered.lines() {
        terminal_line(row);
    }
}

fn terminal_line(message: &str) {
    // Raw terminal mode disables the usual LF-to-CRLF conversion. Explicitly
    // return to column zero so successive QR rows stay vertically aligned.
    let stdout = std::io::stdout();
    let mut stdout = stdout.lock();
    let _ = write!(stdout, "\r{message}\r\n");
    let _ = stdout.flush();
}

fn print_ssh_share_details(url: &str, expires_at_unix: u64, copy_to_clipboard: bool) {
    terminal_line(&format!("Grip SSH share: {url}"));
    terminal_line(&format!("Expires at unix time {expires_at_unix}"));
    if copy_to_clipboard && copy_share_url(url) {
        terminal_line("Share URL copied to clipboard.");
    }
    show_qr(url);
    terminal_line(
        "Warning: this shell has your user-level access. Share only with people you trust.",
    );
}

#[derive(Debug, Serialize, Deserialize)]
struct LocalSshInviteState {
    share_id: String,
    tunnel_base_domain: String,
    scheme: String,
    key: String,
    expires_at_unix: u64,
}

struct LocalSshInviteStateGuard {
    path: PathBuf,
}

impl Drop for LocalSshInviteStateGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn ssh_invite_state_path(share_id: &str) -> Result<PathBuf, GripError> {
    let directory = env::var(SSH_INVITE_STATE_DIR_ENV)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| PathBuf::from(value).join("ssh-shares"))
        .or_else(|| {
            env::var("HOME")
                .or_else(|_| env::var("USERPROFILE"))
                .ok()
                .map(|home| PathBuf::from(home).join(".grip").join("ssh-shares"))
        })
        .ok_or_else(|| {
            CliRuntimeError::SshSessionFailed(
                "cannot locate a private local directory for SSH invite state; set HOME or GRIP_SSH_STATE_DIR".into(),
            )
        })?;
    Ok(directory.join(format!("{share_id}.json")))
}

fn persist_local_ssh_invite_state(
    state: LocalSshInviteState,
) -> Result<LocalSshInviteStateGuard, GripError> {
    let path = ssh_invite_state_path(&state.share_id)?;
    let directory = path
        .parent()
        .ok_or_else(|| CliRuntimeError::SshSessionFailed("invalid SSH invite state path".into()))?;
    std::fs::create_dir_all(directory).map_err(|source| CliRuntimeError::SshInviteStateFailed {
        path: directory.display().to_string(),
        source,
    })?;
    #[cfg(unix)]
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700)).map_err(
        |source| CliRuntimeError::SshInviteStateFailed {
            path: directory.display().to_string(),
            source,
        },
    )?;

    let content = serde_json::to_vec(&state)
        .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(&path)
        .map_err(|source| CliRuntimeError::SshInviteStateFailed {
            path: path.display().to_string(),
            source,
        })?;
    if let Err(source) = file.write_all(&content).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(CliRuntimeError::SshInviteStateFailed {
            path: path.display().to_string(),
            source,
        }
        .into());
    }
    #[cfg(unix)]
    if let Err(source) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
        let _ = std::fs::remove_file(&path);
        return Err(CliRuntimeError::SshInviteStateFailed {
            path: path.display().to_string(),
            source,
        }
        .into());
    }
    Ok(LocalSshInviteStateGuard { path })
}

fn load_local_ssh_invite_state(share_id: &str) -> Result<LocalSshInviteState, GripError> {
    let path = ssh_invite_state_path(share_id)?;
    let metadata =
        std::fs::metadata(&path).map_err(|source| CliRuntimeError::SshInviteStateFailed {
            path: path.display().to_string(),
            source,
        })?;
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(CliRuntimeError::SshSessionFailed(format!(
            "SSH invite state at `{}` must have mode 0600",
            path.display()
        ))
        .into());
    }
    let bytes = std::fs::read(&path).map_err(|source| CliRuntimeError::SshInviteStateFailed {
        path: path.display().to_string(),
        source,
    })?;
    let state: LocalSshInviteState = serde_json::from_slice(&bytes)
        .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
    if state.share_id != share_id {
        return Err(CliRuntimeError::SshSessionFailed(
            "local SSH invite state does not match the requested share".into(),
        )
        .into());
    }
    if state.expires_at_unix
        <= SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    {
        let _ = std::fs::remove_file(path);
        return Err(CliRuntimeError::SshSessionFailed(
            "the share has expired; start a new `grip ssh` session".into(),
        )
        .into());
    }
    Ok(state)
}

fn remove_local_ssh_invite_state(share_id: &str) -> Result<(), GripError> {
    let path = ssh_invite_state_path(share_id)?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CliRuntimeError::SshInviteStateFailed {
            path: path.display().to_string(),
            source,
        }
        .into()),
    }
}

fn print_ssh_invite(url: &str, expires_at_unix: u64) {
    println!("Grip SSH invite: {url}");
    println!("Expires at unix time {expires_at_unix}");
    if copy_share_url(url) {
        println!("Invite URL copied to clipboard.");
    }
    show_qr(url);
    println!("This invite is single-use and joins the existing shared terminal.");
}

async fn run_ssh_share_session(
    edge: &EdgeClient,
    token: &str,
    _tunnel_base_domain: &str,
    config: SshConfig,
) -> Result<(), GripError> {
    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    let created = edge
        .create_ssh_share(
            token,
            &unique_idempotency_key("ssh-create", &[random_token()]),
            config.ttl_secs,
            config.approve,
            config.readonly,
        )
        .await?;
    let mut pty = match spawn_local_pty(&config.target) {
        Ok(pty) => pty,
        Err(error) => {
            let _ = edge.revoke_ssh_share(token, &created.share_id).await;
            return Err(error);
        }
    };
    let share_id = created.share_id.clone();
    let (mut ws_tx, mut ws_rx) =
        match connect_ssh_agent(edge, &created.share_id, &created.agent_token).await {
            Ok(socket) => socket,
            Err(error) => {
                pty.terminate();
                let _ = edge.revoke_ssh_share(token, &created.share_id).await;
                return Err(error);
            }
        };
    let scheme = reqwest::Url::parse(&edge.base_url)
        .map(|url| url.scheme().to_string())
        .unwrap_or_else(|_| "https".into());
    let share_url = format!(
        "{}://{}.{}/#join={}&k={}",
        scheme,
        created.share_id,
        created.tunnel_base_domain,
        created.join_token,
        URL_SAFE_NO_PAD.encode(key)
    );
    let _invite_state = persist_local_ssh_invite_state(LocalSshInviteState {
        share_id: created.share_id.clone(),
        tunnel_base_domain: created.tunnel_base_domain.clone(),
        scheme: scheme.clone(),
        key: URL_SAFE_NO_PAD.encode(key),
        expires_at_unix: created.expires_at_unix,
    })?;
    print_ssh_share_details(&share_url, created.expires_at_unix, true);
    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let terminal_guard = match RawTerminalGuard::enter(interactive) {
        Ok(guard) => guard,
        Err(error) => {
            pty.terminate();
            let _ = edge.revoke_ssh_share(token, &created.share_id).await;
            return Err(error);
        }
    };
    // The alternate screen hides the normal terminal scrollback. Repeat the
    // URL and QR inside the live watcher so they remain available while the
    // share is running; the copy above remains in the normal screen after exit.
    if interactive {
        print_ssh_share_details(&share_url, created.expires_at_unix, false);
    }
    let watch_output = Arc::new(AtomicBool::new(false));
    let display = terminal_display_channel(Arc::clone(&watch_output));
    let mut events = local_terminal_events(interactive);
    // The browser sends direction 0 and receives direction 1; the owner
    // agent uses the inverse pair when decrypting input and encrypting output.
    let mut cipher = SessionCipher::new(&key, share_id, 1, 0)
        .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
    let mut ring = VecDeque::<u8>::with_capacity(SSH_RING_BUFFER_BYTES);
    let mut pending_output = VecDeque::<u8>::new();
    let mut credit = 0u64;
    let mut replay_remaining = 0usize;
    let mut replay_end_pending = false;
    let mut owner_takeover = false;
    let local_shell_target = matches!(&config.target, SshTarget::LocalPty { .. });
    let mut target_available = true;
    let mut target_exit_reason: Option<String> = None;
    let mut target_exit_notified = false;
    let mut last_pty_size = (100u16, 30u16);
    let mut local_shell_restarts = VecDeque::<Instant>::new();
    let mut replayed = false;
    let mut pending_approval: Option<String> = None;
    let mut detach_deadline: Option<Instant> = None;
    let mut connected_participants = HashSet::<String>::new();
    let mut last_dashboard_update = Instant::now();
    let expiry = tokio::time::sleep(Duration::from_secs(config.ttl_secs));
    tokio::pin!(expiry);
    let local_expiry = Instant::now() + Duration::from_secs(config.ttl_secs);
    let mut heartbeat = tokio::time::interval(Duration::from_secs(1));
    terminal_line("Session dashboard. Ctrl+W toggles local watch; Ctrl+G toggles takeover; Ctrl+K or q ends the share.");

    let result = async {
      loop {
        tokio::select! {
            maybe_bytes = async { pty.output.as_mut().expect("PTY output receiver").recv().await }, if pty.output.is_some() && pending_output.len() < SSH_RING_BUFFER_BYTES => {
                let Some(bytes) = maybe_bytes else {
                    pty.output = None;
                    target_available = false;
                    continue;
                };
                // Never drop PTY chunks from the local mirror. Missing even a
                // single escape-sequence chunk corrupts full-screen TUIs such
                // as Codex. The bounded channel naturally backpressures PTY
                // reads while the owner's terminal catches up.
                let _ = display.send(bytes.clone()).await;
                for byte in bytes.iter().copied() {
                    if ring.len() == SSH_RING_BUFFER_BYTES { ring.pop_front(); }
                    ring.push_back(byte);
                    pending_output.push_back(byte);
                }
                flush_ssh_output(
                    &mut pending_output,
                    &mut credit,
                    &mut replay_remaining,
                    &mut replay_end_pending,
                    &mut cipher,
                    &mut ws_tx,
                )
                .await?;
            }
            event = events.recv() => {
                match event {
                    Some(LocalTerminalEvent::Key(key)) if pending_approval.is_some() && matches!(key.code, KeyCode::Char('y'|'Y')) => {
                        if let Some(participant) = pending_approval.take() {
                            edge.approve_ssh_participant(token, &created.share_id, &participant).await?;
                            terminal_line("Participant approved.");
                        }
                    }
                    Some(LocalTerminalEvent::Key(key)) if pending_approval.is_some() && (matches!(key.code, KeyCode::Char('n'|'N')) || key.code == KeyCode::Esc) => {
                        if let Some(participant) = pending_approval.take() {
                            edge.revoke_ssh_participant(token, &created.share_id, &participant).await?;
                            terminal_line("Participant declined.");
                        }
                    }
                    Some(LocalTerminalEvent::Key(key))
                        if key.modifiers.contains(KeyModifiers::CONTROL)
                            && (matches!(key.code, KeyCode::Char('k'|'K'))
                                || (!owner_takeover && matches!(key.code, KeyCode::Char('c'|'C')))) => break Ok(()),
                    Some(LocalTerminalEvent::Key(key)) if !owner_takeover && matches!(key.code, KeyCode::Char('q'|'Q')) => {
                        break Ok(());
                    },
                    Some(LocalTerminalEvent::Key(key))
                        if !owner_takeover
                            && key.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(key.code, KeyCode::Char('w'|'W')) => {
                        let enabled = !watch_output.load(Ordering::Relaxed);
                        watch_output.store(enabled, Ordering::Relaxed);
                        terminal_line(if enabled {"Local watch enabled (Ctrl+W to return to the dashboard)."} else {"Local watch disabled."});
                    }
                    Some(LocalTerminalEvent::Key(key)) if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('g'|'G')) => {
                        owner_takeover = !owner_takeover;
                        let state = serde_json::json!({"type":"owner_takeover","enabled":owner_takeover});
                        let encrypted = cipher.encrypt(FRAME_CONTROL, state.to_string().as_bytes()).map_err(|e| CliRuntimeError::SshSessionFailed(e.to_string()))?;
                        let _ = ws_tx.send(ClientWsMessage::Binary(encrypted)).await;
                        terminal_line(if owner_takeover {"Owner takeover enabled"} else {"Participant has control"});
                    }
                    Some(LocalTerminalEvent::Key(key))
                        if !target_available
                            && key.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(key.code, KeyCode::Char('r'|'R')) => {
                        match spawn_local_pty(&config.target) {
                            Ok(restarted) => {
                                let _ = restarted.input.try_send(PtyInput::Resize {
                                    cols: last_pty_size.0,
                                    rows: last_pty_size.1,
                                });
                                pty = restarted;
                                target_available = true;
                                target_exit_reason = None;
                                target_exit_notified = false;
                                terminal_line("Terminal target restarted.");
                                let frame = encrypt_target_state(
                                    &mut cipher,
                                    "target_restarted",
                                    "Terminal target restarted.",
                                )?;
                                let _ = ws_tx.send(ClientWsMessage::Binary(frame)).await;
                            }
                            Err(error) => {
                                terminal_line(&format!("Could not restart terminal target: {error}"));
                            }
                        }
                    }
                    Some(LocalTerminalEvent::Key(key)) if owner_takeover && target_available => {
                        if let Some(bytes) = key_event_bytes(key) { let _ = pty.input.send(PtyInput::Data(bytes)).await; }
                    }
                    Some(LocalTerminalEvent::Resize { cols, rows }) => {
                        // The owner is a watcher unless they explicitly take over;
                        // their terminal dimensions must not resize the participant PTY.
                        if owner_takeover {
                            last_pty_size = (cols, rows);
                            let _ = pty.input.send(PtyInput::Resize { cols, rows }).await;
                        }
                    }
                    Some(_) => {}
                    None => {}
                }
            }
            message = ws_rx.next() => {
                match message {
                    Some(Ok(ClientWsMessage::Binary(frame))) => {
                        // Owner control-plane notifications are not encrypted; terminal frames
                        // always begin with protocol version 1.
                        if frame.first() == Some(&FRAME_CONTROL) {
                            if let Ok(event) = serde_json::from_slice::<serde_json::Value>(&frame[1..]) {
                                if event["type"] == "join_requested" {
                                    let id = event["participant_id"].as_str().unwrap_or_default().to_string();
                                    if !id.is_empty() {
                                        pending_approval = Some(id);
                                        terminal_line("Participant wants to join. Approve? [y/N]");
                                    }
                                }
                                if event["type"] == "participant_reconnected" { replayed = false; }
                                if event["type"] == "participant_connected" || event["type"] == "participant_reconnected" {
                                    if let Some(id) = event["participant_id"].as_str() { connected_participants.insert(id.to_string()); }
                                    detach_deadline = None;
                                }
                                if event["type"] == "participant_disconnected" {
                                    if let Some(id) = event["participant_id"].as_str() { connected_participants.remove(id); }
                                    if connected_participants.is_empty() {
                                        detach_deadline = Some(Instant::now() + SSH_DETACH_GRACE);
                                        terminal_line("All participants disconnected; terminal remains available for 15 minutes.");
                                    }
                                }
                            }
                            continue;
                        }
                        let (kind, payload) = cipher.decrypt(&frame).map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
                        match kind {
                            FRAME_TERMINAL if target_available && !config.readonly && !owner_takeover => { let _ = pty.input.send(PtyInput::Data(payload)).await; }
                            FRAME_RESIZE if payload.len() == 4 && !owner_takeover => {
                                let cols = u16::from_be_bytes([payload[0],payload[1]]).clamp(2,500);
                                let rows = u16::from_be_bytes([payload[2],payload[3]]).clamp(2,300);
                                last_pty_size = (cols, rows);
                                if target_available {
                                    let _ = pty.input.send(PtyInput::Resize { cols, rows }).await;
                                }
                            }
                            FRAME_CREDIT if payload.len() == 4 => {
                                credit = credit.saturating_add(u32::from_be_bytes(payload[..4].try_into().unwrap()) as u64).min(SSH_NETWORK_WINDOW_BYTES);
                                // Credits arrive from every viewer, including read-only
                                // observers that are not allowed to send resize frames.
                                if !replayed {
                                    replayed = true;
                                    let replay: Vec<u8> = ring.iter().copied().collect();
                                    pending_output.clear();
                                    for chunk in replay.chunks(SSH_PTY_READ_CHUNK_BYTES) {
                                        pending_output.extend(chunk);
                                    }
                                    replay_remaining = replay.len();
                                    replay_end_pending = true;
                                }
                                flush_ssh_output(
                                    &mut pending_output,
                                    &mut credit,
                                    &mut replay_remaining,
                                    &mut replay_end_pending,
                                    &mut cipher,
                                    &mut ws_tx,
                                )
                                .await?;
                            }
                            grip::ssh_share::FRAME_PING => {
                                let pong = cipher.encrypt(grip::ssh_share::FRAME_PING, &payload)
                                    .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
                                ws_tx.send(ClientWsMessage::Binary(pong)).await
                                    .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
                            }
                            _ => {}
                        }
                    }
                    Some(Ok(ClientWsMessage::Close(Some(frame))))
                        if frame.reason == "share_ended" => break Ok(()),
                    Some(Ok(ClientWsMessage::Close(_))) | None => {
                        terminal_line("Edge connection lost; reconnecting while keeping the local PTY alive...");
                        let mut reconnected = false;
                        while Instant::now() < local_expiry {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            match connect_ssh_agent(edge, &created.share_id, &created.agent_token).await {
                                Ok((sender, receiver)) => { ws_tx = sender; ws_rx = receiver; replayed = false; reconnected = true; break; }
                                Err(_) => {}
                            }
                        }
                        if !reconnected { break Ok(()); }
                    },
                    Some(Err(error)) => break Err(CliRuntimeError::SshSessionFailed(format!("edge WebSocket closed: {error}" )).into()),
                    _ => {}
                }
            }
            _ = &mut expiry => break Ok(()),
            _ = heartbeat.tick() => {
                if detach_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    break Ok(());
                }
                if interactive
                    && !watch_output.load(Ordering::Relaxed)
                    && last_dashboard_update.elapsed() >= Duration::from_secs(5)
                {
                    let remaining = local_expiry.saturating_duration_since(Instant::now()).as_secs();
                    eprint!("\rExpires in {:02}:{:02}:{:02} · {} participant(s) · {} · Ctrl+G control · Ctrl+K end   ",
                        remaining / 3600, (remaining % 3600) / 60, remaining % 60,
                        connected_participants.len(), if owner_takeover { "owner driving" } else { "dashboard" });
                    let _ = std::io::stderr().flush();
                    last_dashboard_update = Instant::now();
                }
                if target_exit_reason.is_none() {
                    if let Ok(reason) = pty.exited.try_recv() {
                        target_available = false;
                        target_exit_reason = Some(reason);
                    }
                }
                if let Some(reason) = target_exit_reason.clone() {
                    if pty.output.is_none() && !target_exit_notified {
                        if local_shell_target {
                            while local_shell_restarts
                                .front()
                                .is_some_and(|started| started.elapsed() > Duration::from_secs(60))
                            {
                                local_shell_restarts.pop_front();
                            }
                            if local_shell_restarts.len() >= 5 {
                                let message = "Local shell exited repeatedly. Press Ctrl+R to retry.";
                                terminal_line(message);
                                let frame = encrypt_target_state(
                                    &mut cipher,
                                    "target_exited",
                                    message,
                                )?;
                                let _ = ws_tx.send(ClientWsMessage::Binary(frame)).await;
                                target_exit_notified = true;
                            } else {
                                local_shell_restarts.push_back(Instant::now());
                                terminal_line(&format!("{reason}; starting a fresh local shell."));
                                let restarting = encrypt_target_state(
                                    &mut cipher,
                                    "target_restarting",
                                    "The shell exited; starting a fresh local shell.",
                                )?;
                                let _ = ws_tx.send(ClientWsMessage::Binary(restarting)).await;
                                tokio::time::sleep(Duration::from_millis(250)).await;
                                match spawn_local_pty(&config.target) {
                                    Ok(restarted) => {
                                        let _ = restarted.input.try_send(PtyInput::Resize {
                                            cols: last_pty_size.0,
                                            rows: last_pty_size.1,
                                        });
                                        pty = restarted;
                                        target_available = true;
                                        target_exit_reason = None;
                                        target_exit_notified = false;
                                        let frame = encrypt_target_state(
                                            &mut cipher,
                                            "target_restarted",
                                            "A fresh local shell is ready.",
                                        )?;
                                        let _ = ws_tx.send(ClientWsMessage::Binary(frame)).await;
                                    }
                                    Err(error) => {
                                        let message = format!(
                                            "Could not restart local shell: {error}. Press Ctrl+R to retry."
                                        );
                                        terminal_line(&message);
                                        let frame = encrypt_target_state(
                                            &mut cipher,
                                            "target_exited",
                                            &message,
                                        )?;
                                        let _ = ws_tx.send(ClientWsMessage::Binary(frame)).await;
                                        target_exit_notified = true;
                                    }
                                }
                            }
                        } else {
                            let message = format!(
                                "The SSH/Docker target ended ({reason}). Press Ctrl+R to reconnect."
                            );
                            terminal_line(&message);
                            let frame = encrypt_target_state(
                                &mut cipher,
                                "target_exited",
                                &message,
                            )?;
                            let _ = ws_tx.send(ClientWsMessage::Binary(frame)).await;
                            target_exit_notified = true;
                        }
                    }
                }
            }
        }
      }
    }.await;
    if target_available {
        pty.terminate();
    }
    drop(terminal_guard);
    // Restore the owner's terminal and stop the PTY before network cleanup so
    // a slow or unavailable edge can never make the local share appear stuck.
    let _ = tokio::time::timeout(
        Duration::from_secs(5),
        edge.revoke_ssh_share(token, &created.share_id),
    )
    .await;
    result
}

type SshAgentSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;
async fn connect_ssh_agent(
    edge: &EdgeClient,
    share_id: &str,
    agent_token: &str,
) -> Result<
    (
        SplitSink<SshAgentSocket, ClientWsMessage>,
        SplitStream<SshAgentSocket>,
    ),
    GripError,
> {
    let url = edge.ssh_agent_websocket_url(share_id)?;
    let mut request = url
        .into_client_request()
        .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
    request.headers_mut().insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {agent_token}").parse().map_err(|error| {
            CliRuntimeError::SshSessionFailed(format!("invalid agent token header: {error}"))
        })?,
    );
    let (socket, _) = connect_async(request).await.map_err(|error| {
        CliRuntimeError::SshSessionFailed(format!("could not connect to Grip edge: {error}"))
    })?;
    Ok(socket.split())
}

async fn flush_ssh_output<S>(
    pending: &mut VecDeque<u8>,
    credit: &mut u64,
    replay_remaining: &mut usize,
    replay_end_pending: &mut bool,
    cipher: &mut SessionCipher,
    sender: &mut S,
) -> Result<(), GripError>
where
    S: futures_util::Sink<ClientWsMessage> + Unpin,
    S::Error: std::fmt::Display,
{
    while *credit > 0 && !pending.is_empty() {
        let is_replay = *replay_remaining > 0;
        let mut amount = pending
            .len()
            .min((*credit).min(SSH_PTY_READ_CHUNK_BYTES as u64) as usize);
        if is_replay {
            amount = amount.min(*replay_remaining);
        }
        let chunk: Vec<u8> = pending.drain(..amount).collect();
        let encrypted = cipher
            .encrypt(
                if is_replay {
                    FRAME_REPLAY
                } else {
                    FRAME_TERMINAL
                },
                &chunk,
            )
            .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
        sender
            .send(ClientWsMessage::Binary(encrypted))
            .await
            .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
        *credit -= amount as u64;
        if is_replay {
            *replay_remaining -= amount;
        }
    }
    if *replay_end_pending && *replay_remaining == 0 {
        let state = serde_json::json!({"type":"replay_end"});
        let encrypted = cipher
            .encrypt(FRAME_CONTROL, state.to_string().as_bytes())
            .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
        sender
            .send(ClientWsMessage::Binary(encrypted))
            .await
            .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()))?;
        *replay_end_pending = false;
    }
    Ok(())
}

fn encrypt_target_state(
    cipher: &mut SessionCipher,
    event_type: &str,
    message: &str,
) -> Result<axum::body::Bytes, GripError> {
    let state = serde_json::json!({"type": event_type, "message": message});
    cipher
        .encrypt(FRAME_CONTROL, state.to_string().as_bytes())
        .map_err(|error| CliRuntimeError::SshSessionFailed(error.to_string()).into())
}

#[derive(Clone)]
struct EdgeClient {
    base_url: String,
    http: reqwest::Client,
}

impl EdgeClient {
    fn new(base_url: &str) -> Result<Self, GripError> {
        let parsed = reqwest::Url::parse(base_url.trim())
            .map_err(|_| CliRuntimeError::EdgeUrlInvalid(base_url.to_string()))?;
        if parsed.host_str().is_none() || !matches!(parsed.scheme(), "http" | "https") {
            return Err(CliRuntimeError::EdgeUrlInvalid(base_url.to_string()).into());
        }
        if parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
            return Err(CliRuntimeError::EdgeUrlInvalid(base_url.to_string()).into());
        }

        Ok(Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .map_err(|source| CliRuntimeError::EdgeRequestFailed {
                    url: base_url.to_string(),
                    source,
                })?,
        })
    }

    async fn validate_token(&self, token: &str) -> Result<EdgeValidateTokenResponse, GripError> {
        let url = format!("{}/v1/tokens/validate", self.base_url);
        let response = self
            .send_with_retry("GET", &url, || self.http.get(&url).bearer_auth(token))
            .await?;
        decode_response(response, url).await
    }

    async fn create_tunnel(
        &self,
        token: &str,
        idempotency_key: &str,
        request: CreateTunnelRequest,
    ) -> Result<Tunnel, GripError> {
        let url = format!("{}/v1/tunnels", self.base_url);
        let response = self
            .send_with_retry("POST", &url, || {
                self.http
                    .post(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", idempotency_key)
                    .json(&request)
            })
            .await?;

        let created: EdgeCreateTunnelResponse = decode_response(response, url).await?;
        Ok(created.tunnel)
    }

    async fn list_tunnels(&self, token: &str) -> Result<Vec<Tunnel>, GripError> {
        let url = format!("{}/v1/tunnels", self.base_url);
        let response = self
            .send_with_retry("GET", &url, || self.http.get(&url).bearer_auth(token))
            .await?;
        let listed: EdgeListTunnelsResponse = decode_response(response, url).await?;
        Ok(listed.tunnels)
    }

    async fn delete_tunnel(
        &self,
        token: &str,
        idempotency_key: &str,
        tunnel_id: &str,
    ) -> Result<(), GripError> {
        let url = format!("{}/v1/tunnels/{tunnel_id}", self.base_url);
        let response = self
            .send_with_retry("DELETE", &url, || {
                self.http
                    .delete(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", idempotency_key)
            })
            .await?;
        decode_empty_response(response, url).await
    }

    async fn create_ssh_share(
        &self,
        token: &str,
        idempotency_key: &str,
        ttl_secs: u64,
        require_approval: bool,
        read_only: bool,
    ) -> Result<EdgeCreateSshShareResponse, GripError> {
        let url = format!("{}/v1/ssh-shares", self.base_url);
        let response = self
            .send_with_retry("POST", &url, || {
                self.http
                    .post(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", idempotency_key)
                    .json(&serde_json::json!({
                        "ttl_secs": ttl_secs,
                        "require_approval": require_approval,
                        "read_only": read_only,
                    }))
            })
            .await?;
        decode_response(response, url).await
    }

    async fn mint_ssh_join_token(
        &self,
        token: &str,
        share_id: &str,
    ) -> Result<EdgeMintSshInviteResponse, GripError> {
        let url = format!("{}/v1/ssh-shares/{share_id}/invites", self.base_url);
        let response = self
            .send_with_retry("POST", &url, || self.http.post(&url).bearer_auth(token))
            .await?;
        decode_response(response, url).await
    }

    async fn approve_ssh_participant(
        &self,
        token: &str,
        share_id: &str,
        participant_id: &str,
    ) -> Result<(), GripError> {
        let url = format!(
            "{}/v1/ssh-shares/{share_id}/approve/{participant_id}",
            self.base_url
        );
        let key = unique_idempotency_key(
            "ssh-approve",
            &[share_id.to_string(), participant_id.to_string()],
        );
        let response = self
            .send_with_retry("POST", &url, || {
                self.http
                    .post(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", &key)
            })
            .await?;
        decode_empty_response(response, url).await
    }

    async fn revoke_ssh_participant(
        &self,
        token: &str,
        share_id: &str,
        participant_id: &str,
    ) -> Result<(), GripError> {
        let url = format!(
            "{}/v1/ssh-shares/{share_id}/participants/{participant_id}",
            self.base_url
        );
        let key = unique_idempotency_key(
            "ssh-revoke-participant",
            &[share_id.to_string(), participant_id.to_string()],
        );
        let response = self
            .send_with_retry("DELETE", &url, || {
                self.http
                    .delete(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", &key)
            })
            .await?;
        decode_empty_response(response, url).await
    }

    async fn list_ssh_shares(&self, token: &str) -> Result<EdgeListSshSharesResponse, GripError> {
        let url = format!("{}/v1/ssh-shares", self.base_url);
        let response = self
            .send_with_retry("GET", &url, || self.http.get(&url).bearer_auth(token))
            .await?;
        decode_response(response, url).await
    }

    async fn revoke_ssh_share(&self, token: &str, share_id: &str) -> Result<(), GripError> {
        let url = format!("{}/v1/ssh-shares/{share_id}", self.base_url);
        let key = unique_idempotency_key("ssh-revoke", &[share_id.to_string()]);
        let response = self
            .send_with_retry("DELETE", &url, || {
                self.http
                    .delete(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", &key)
            })
            .await?;
        decode_empty_response(response, url).await
    }

    fn ssh_agent_websocket_url(&self, share_id: &str) -> Result<String, GripError> {
        let mut url = reqwest::Url::parse(&self.base_url)
            .map_err(|_| CliRuntimeError::EdgeUrlInvalid(self.base_url.clone()))?;
        let scheme = match url.scheme() {
            "http" => "ws",
            "https" => "wss",
            _ => return Err(CliRuntimeError::EdgeUrlInvalid(self.base_url.clone()).into()),
        };
        url.set_scheme(scheme)
            .map_err(|_| CliRuntimeError::EdgeUrlInvalid(self.base_url.clone()))?;
        url.set_path(&format!("/v1/ssh-shares/{share_id}/agent"));
        url.set_query(None);
        url.set_fragment(None);
        Ok(url.to_string())
    }

    async fn send_with_retry<F>(
        &self,
        method: &'static str,
        url: &str,
        make_request: F,
    ) -> Result<reqwest::Response, GripError>
    where
        F: Fn() -> reqwest::RequestBuilder,
    {
        let mut attempt = 0usize;
        loop {
            let started = Instant::now();
            match make_request().send().await {
                Ok(response) => {
                    eprintln!(
                        "[edge] {} {} -> {} ({} ms)",
                        method,
                        url,
                        response.status().as_u16(),
                        started.elapsed().as_millis()
                    );
                    return Ok(response);
                }
                Err(source) => {
                    eprintln!(
                        "[edge] {} {} -> transport_error ({} ms): {}",
                        method,
                        url,
                        started.elapsed().as_millis(),
                        source
                    );

                    if attempt == 0 && is_retriable_edge_error(&source) {
                        eprintln!(
                            "[edge] connection failed, reconnecting in 3s and retrying {} {}",
                            method, url
                        );
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        attempt += 1;
                        continue;
                    }

                    return Err(CliRuntimeError::EdgeRequestFailed {
                        url: url.to_string(),
                        source,
                    }
                    .into());
                }
            }
        }
    }

    fn tunnel_public_url(&self, tunnel_id: &str, path: &str, tunnel_base_domain: &str) -> String {
        let scheme = reqwest::Url::parse(&self.base_url)
            .ok()
            .map(|parsed| parsed.scheme().to_string())
            .unwrap_or_else(|| "http".to_string());
        format!("{scheme}://{tunnel_id}.{tunnel_base_domain}{path}")
    }
}

async fn create_http_tunnel(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    destination_port: u16,
    path: &str,
    tunnel_id: Option<&str>,
) -> Result<Tunnel, GripError> {
    let idempotency_key = unique_idempotency_key(
        "http-create",
        &[
            local_port.to_string(),
            destination_port.to_string(),
            path.to_string(),
            tunnel_id.unwrap_or_default().to_string(),
        ],
    );
    edge.create_tunnel(
        token,
        &idempotency_key,
        CreateTunnelRequest {
            tunnel_id: tunnel_id.map(ToOwned::to_owned),
            name: format!("http-{}", local_port),
            protocol: TunnelProtocol::Http,
            destination_port,
        },
    )
    .await
}

async fn create_tcp_tunnel(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: Option<&str>,
) -> Result<Tunnel, GripError> {
    let idempotency_key = unique_idempotency_key(
        "tcp-create",
        &[
            local_port.to_string(),
            tunnel_id.unwrap_or_default().to_string(),
        ],
    );
    edge.create_tunnel(
        token,
        &idempotency_key,
        CreateTunnelRequest {
            tunnel_id: tunnel_id.map(ToOwned::to_owned),
            name: format!("tcp-{}", local_port),
            protocol: TunnelProtocol::Tcp,
            destination_port: local_port,
        },
    )
    .await
}

async fn decode_response<T>(response: reqwest::Response, url: String) -> Result<T, GripError>
where
    T: DeserializeOwned,
{
    let status = response.status();
    if !status.is_success() {
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "<unreadable response body>".to_string());
        return Err(CliRuntimeError::EdgeResponseInvalid {
            status: status.as_u16(),
            url,
            body,
        }
        .into());
    }

    response
        .json::<T>()
        .await
        .map_err(|source| CliRuntimeError::EdgeRequestFailed { url, source }.into())
}

async fn decode_empty_response(response: reqwest::Response, url: String) -> Result<(), GripError> {
    let status = response.status();
    if !status.is_success() {
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "<unreadable response body>".to_string());
        return Err(CliRuntimeError::EdgeResponseInvalid {
            status: status.as_u16(),
            url,
            body,
        }
        .into());
    }

    Ok(())
}

#[derive(Clone)]
struct HttpRelayState {
    upstream_base_url: String,
    forwarder: HttpForwarder,
}

async fn run_http_relay_session(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    path: &str,
    tunnel_base_domain: &str,
    tunnel_id: Option<&str>,
) -> Result<(), GripError> {
    let relay_bind_address = "0.0.0.0:0";
    let relay_listener = tokio::net::TcpListener::bind(relay_bind_address)
        .await
        .map_err(|source| CliRuntimeError::HttpRelayBindFailed {
            address: relay_bind_address.to_string(),
            source,
        })?;
    let relay_port = relay_listener
        .local_addr()
        .map_err(|source| CliRuntimeError::HttpRelayBindFailed {
            address: relay_bind_address.to_string(),
            source,
        })?
        .port();

    let created = create_http_tunnel(edge, token, local_port, relay_port, path, tunnel_id).await?;

    println!(
        "http tunnel created: id={} name={} local_port={} relay_port={}",
        created.id, created.name, local_port, relay_port
    );
    println!(
        "forward test URL: {}",
        edge.tunnel_public_url(&created.id, path, tunnel_base_domain)
    );
    println!(
        "relay session active: edge -> relay:{} -> 127.0.0.1:{} (Ctrl-C to stop)",
        relay_port, local_port
    );

    let relay_app = Router::new()
        .route("/", any(relay_http_request))
        .route("/*tail", any(relay_http_request))
        .with_state(HttpRelayState {
            upstream_base_url: format!("http://127.0.0.1:{local_port}"),
            forwarder: HttpForwarder::new(),
        });

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let mut relay_task = spawn_task("cli_http_relay_server", async move {
        axum::serve(relay_listener, relay_app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });
    let mut edge_heartbeat = tokio::time::interval(http_edge_heartbeat_interval());
    edge_heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    edge_heartbeat.tick().await;

    loop {
        tokio::select! {
            signal = tokio::signal::ctrl_c() => {
                signal.map_err(|source| CliRuntimeError::SignalWaitFailed { source })?;
                break;
            }
            relay_outcome = &mut relay_task => {
                let relay_outcome =
                    relay_outcome.map_err(|source| CliRuntimeError::HttpRelayJoinFailed { source })?;
                relay_outcome.map_err(|source| CliRuntimeError::HttpRelayServeFailed { source })?;
                return Err(CliRuntimeError::HttpRelayStoppedUnexpectedly.into());
            }
            _ = edge_heartbeat.tick() => {
                if let Err(error) = ensure_http_tunnel_registered(
                    edge,
                    token,
                    local_port,
                    relay_port,
                    path,
                    &created.id,
                ).await {
                    eprintln!(
                        "warning: tunnel heartbeat check failed for {}: {}",
                        created.id, error
                    );
                }
            }
        }
    }

    let _ = shutdown_tx.send(());
    let relay_outcome = relay_task
        .await
        .map_err(|source| CliRuntimeError::HttpRelayJoinFailed { source })?;
    relay_outcome.map_err(|source| CliRuntimeError::HttpRelayServeFailed { source })?;

    let delete_idempotency_key = unique_idempotency_key("http-delete", &[created.id.clone()]);
    if let Err(error) = edge
        .delete_tunnel(token, &delete_idempotency_key, &created.id)
        .await
    {
        eprintln!(
            "warning: failed to delete tunnel {} on shutdown: {}",
            created.id, error
        );
    } else {
        println!("http tunnel deleted: id={}", created.id);
    }

    Ok(())
}

async fn run_tcp_tunnel_session(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: Option<&str>,
) -> Result<(), GripError> {
    let created = create_tcp_tunnel(edge, token, local_port, tunnel_id).await?;
    println!(
        "tcp tunnel created: id={} name={} local_port={}",
        created.id, created.name, created.destination_port
    );
    println!(
        "tcp session active: control-plane heartbeat enabled for local_port={} (Ctrl-C to stop)",
        local_port
    );

    let mut edge_heartbeat = tokio::time::interval(tcp_edge_heartbeat_interval());
    edge_heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    edge_heartbeat.tick().await;

    loop {
        tokio::select! {
            signal = tokio::signal::ctrl_c() => {
                signal.map_err(|source| CliRuntimeError::SignalWaitFailed { source })?;
                break;
            }
            _ = edge_heartbeat.tick() => {
                if let Err(error) = ensure_tcp_tunnel_registered(edge, token, local_port, &created.id).await {
                    eprintln!(
                        "warning: tcp tunnel heartbeat check failed for {}: {}",
                        created.id, error
                    );
                }
            }
        }
    }

    let delete_idempotency_key = unique_idempotency_key("tcp-delete", &[created.id.clone()]);
    if let Err(error) = edge
        .delete_tunnel(token, &delete_idempotency_key, &created.id)
        .await
    {
        eprintln!(
            "warning: failed to delete tcp tunnel {} on shutdown: {}",
            created.id, error
        );
    } else {
        println!("tcp tunnel deleted: id={}", created.id);
    }

    Ok(())
}

async fn relay_http_request(
    State(state): State<HttpRelayState>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, StatusCode> {
    let target_url = format!(
        "{}{}",
        state.upstream_base_url,
        uri_path_and_query(&original_uri)
    );
    let method_name = method.as_str().to_string();
    let started = Instant::now();
    let target_uri = target_url.parse().map_err(|_| StatusCode::BAD_GATEWAY)?;
    let upstream_response = match state
        .forwarder
        .forward(method, target_uri, &headers, body)
        .await
    {
        Ok(response) => response,
        Err(source) => {
            eprintln!(
                "[relay] {} {} -> transport_error ({} ms): {}",
                method_name,
                target_url,
                started.elapsed().as_millis(),
                source
            );
            return Err(StatusCode::BAD_GATEWAY);
        }
    };
    let status = upstream_response.status();
    eprintln!(
        "[relay] {} {} -> {} ({} ms)",
        method_name,
        target_url,
        status.as_u16(),
        started.elapsed().as_millis()
    );

    Ok(upstream_response)
}

async fn ensure_http_tunnel_registered(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    relay_port: u16,
    path: &str,
    tunnel_id: &str,
) -> Result<(), GripError> {
    let tunnels = edge.list_tunnels(token).await?;
    let is_registered = tunnels.iter().any(|tunnel| tunnel.id == tunnel_id);
    if is_registered {
        return Ok(());
    }

    eprintln!(
        "[edge] tunnel {} is not registered on control plane, reconnecting",
        tunnel_id
    );
    let recreated =
        create_http_tunnel(edge, token, local_port, relay_port, path, Some(tunnel_id)).await?;
    println!(
        "http tunnel reconnected: id={} name={} local_port={} relay_port={}",
        recreated.id, recreated.name, local_port, relay_port
    );
    Ok(())
}

async fn ensure_tcp_tunnel_registered(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: &str,
) -> Result<(), GripError> {
    let tunnels = edge.list_tunnels(token).await?;
    let is_registered = tunnels.iter().any(|tunnel| tunnel.id == tunnel_id);
    if is_registered {
        return Ok(());
    }

    eprintln!(
        "[edge] tcp tunnel {} is not registered on control plane, reconnecting",
        tunnel_id
    );
    let recreated = create_tcp_tunnel(edge, token, local_port, Some(tunnel_id)).await?;
    println!(
        "tcp tunnel reconnected: id={} name={} local_port={}",
        recreated.id, recreated.name, local_port
    );
    Ok(())
}

fn uri_path_and_query(uri: &Uri) -> String {
    uri.path_and_query()
        .map(|path_and_query| path_and_query.as_str().to_string())
        .unwrap_or_else(|| "/".to_string())
}

fn is_retriable_edge_error(error: &reqwest::Error) -> bool {
    error.is_connect() || error.is_timeout() || (error.status().is_none() && !error.is_builder())
}

#[derive(Debug, Deserialize)]
struct EdgeCreateTunnelResponse {
    tunnel: Tunnel,
}

#[derive(Debug, Deserialize)]
struct EdgeListTunnelsResponse {
    tunnels: Vec<Tunnel>,
}

#[derive(Debug, Deserialize)]
struct EdgeValidateTokenResponse {
    owner_id: String,
}

#[derive(Debug, Deserialize)]
struct EdgeCreateSshShareResponse {
    share_id: String,
    tunnel_base_domain: String,
    agent_token: String,
    join_token: String,
    expires_at_unix: u64,
}

#[derive(Debug, Deserialize)]
struct EdgeMintSshInviteResponse {
    join_token: String,
    expires_at_unix: u64,
}

#[derive(Debug, Deserialize)]
struct EdgeListSshSharesResponse {
    shares: Vec<EdgeSshShareSummary>,
}

#[derive(Debug, Deserialize)]
struct EdgeSshShareSummary {
    share_id: String,
    expires_at_unix: u64,
    agent_connected: bool,
    read_only: bool,
    require_approval: bool,
    participants: Vec<EdgeSshParticipantSummary>,
}

#[derive(Debug, Deserialize)]
struct EdgeSshParticipantSummary {
    participant_id: String,
    connected: bool,
    approved: bool,
    read_only: bool,
}

fn print_ssh_shares(shares: &[EdgeSshShareSummary], selected_share: Option<&str>) {
    let filtered: Vec<_> = shares
        .iter()
        .filter(|share| selected_share.is_none_or(|id| share.share_id == id))
        .collect();
    if filtered.is_empty() {
        match selected_share {
            Some(id) => println!("No active SSH share found: {id}"),
            None => println!("No active SSH shares. Start one with `grip ssh`."),
        }
        return;
    }

    if selected_share.is_none() {
        println!("SSH AGENTS / SHARES");
        println!("SHARE ID                        AGENT       SESSIONS  EXPIRES (UNIX)");
    }
    for share in filtered {
        if selected_share.is_none() {
            println!(
                "{:<32} {:<11} {:>8}  {}",
                share.share_id,
                if share.agent_connected {
                    "connected"
                } else {
                    "offline"
                },
                share.participants.len(),
                share.expires_at_unix
            );
        } else {
            println!("Share: {}", share.share_id);
            println!(
                "Agent: {}",
                if share.agent_connected {
                    "connected"
                } else {
                    "offline"
                }
            );
            println!(
                "Access: {}",
                if share.read_only {
                    "read-only"
                } else {
                    "interactive"
                }
            );
            println!("Approval required: {}", share.require_approval);
            println!("Expires (unix): {}", share.expires_at_unix);
            if share.participants.is_empty() {
                println!("No participant sessions.");
            } else {
                println!("PARTICIPANT ID                   STATE             MODE");
                for participant in &share.participants {
                    let state = if !participant.approved {
                        "awaiting approval"
                    } else if participant.connected {
                        "connected"
                    } else {
                        "detached"
                    };
                    println!(
                        "{:<32} {:<17} {}",
                        participant.participant_id,
                        state,
                        if participant.read_only {
                            "read-only"
                        } else {
                            "driver"
                        }
                    );
                }
            }
        }
    }
}

fn persist_auth_token(token: &str) -> Result<(), GripError> {
    let path = auth_token_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| {
            CliRuntimeError::AuthTokenStoreFailed {
                path: path.display().to_string(),
                source,
            }
        })?;
        #[cfg(unix)]
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700)).map_err(
            |source| CliRuntimeError::AuthTokenStoreFailed {
                path: parent.display().to_string(),
                source,
            },
        )?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(&path)
        .map_err(|source| CliRuntimeError::AuthTokenStoreFailed {
            path: path.display().to_string(),
            source,
        })?;
    file.write_all(format!("{}\n", token.trim()).as_bytes())
        .map_err(|source| CliRuntimeError::AuthTokenStoreFailed {
            path: path.display().to_string(),
            source,
        })?;
    #[cfg(unix)]
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|source| {
        CliRuntimeError::AuthTokenStoreFailed {
            path: path.display().to_string(),
            source,
        }
    })?;
    Ok(())
}

fn load_auth_token() -> Result<String, GripError> {
    if let Ok(value) = env::var(AUTH_TOKEN_ENV) {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(CliRuntimeError::AuthTokenEmpty.into());
        }
        return Ok(trimmed);
    }

    let path = auth_token_path();
    let raw = std::fs::read_to_string(&path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            CliRuntimeError::AuthTokenMissing
        } else {
            CliRuntimeError::AuthTokenReadFailed {
                path: path.display().to_string(),
                source,
            }
        }
    })?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        return Err(CliRuntimeError::AuthTokenEmpty.into());
    }
    Ok(trimmed)
}

fn clear_auth_token() -> Result<(), GripError> {
    let path = auth_token_path();
    if !path.exists() {
        return Ok(());
    }
    std::fs::remove_file(&path).map_err(|source| CliRuntimeError::AuthTokenClearFailed {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

fn auth_token_path() -> PathBuf {
    if let Ok(value) = env::var(AUTH_TOKEN_FILE_ENV) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Path::new(trimmed).to_path_buf();
        }
    }

    if let Ok(home) = env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Path::new(trimmed).join(".grip").join("token");
        }
    }

    PathBuf::from(".grip-token")
}

fn tunnel_base_domain() -> String {
    env::var(TUNNEL_BASE_DOMAIN_ENV)
        .ok()
        .map(|value| value.trim().trim_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_TUNNEL_BASE_DOMAIN.to_string())
}

fn unique_idempotency_key(prefix: &str, fields: &[String]) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let suffix = if fields.is_empty() {
        String::new()
    } else {
        format!("-{}", fields.join("-"))
    };
    format!("grip-{prefix}{suffix}-{nanos}")
}

fn http_edge_heartbeat_interval() -> Duration {
    env::var(HTTP_EDGE_HEARTBEAT_INTERVAL_MS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(DEFAULT_HTTP_EDGE_HEARTBEAT_INTERVAL_MS))
}

fn tcp_edge_heartbeat_interval() -> Duration {
    env::var(TCP_EDGE_HEARTBEAT_INTERVAL_MS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(DEFAULT_TCP_EDGE_HEARTBEAT_INTERVAL_MS))
}
