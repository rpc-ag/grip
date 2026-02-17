use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use grip::profile::resolve_profile;
use grip::runtime::async_debug::{init_async_debug_console, TOKIO_CONSOLE_OPT_IN_ENV_VAR};
use grip::transport::adapter::{CloseReason, TransportAdapter, TransportFrame, TransportTarget};
use grip::transport::quic::QuicTransportAdapter;
use grip::transport::ws::WsTransportAdapter;
use std::time::Duration;

const DEFAULT_TRANSPORT_TARGET: &str = "127.0.0.1:443";
const DEFAULT_ACTIVE_SECONDS: u64 = 20;
const MAX_ACTIVE_SECONDS: u64 = 60;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let resolved_profile = resolve_profile(None)?;
    let async_debug_console = init_async_debug_console(resolved_profile.profile);

    if async_debug_console.enabled {
        let source = async_debug_console
            .source
            .map(|value| value.as_str())
            .unwrap_or("unknown");
        eprintln!(
            "tokio-console runtime diagnostics enabled (source={source}); attach with `tokio-console`."
        );
        eprintln!("tokio-console focus tasks: persistence_write_actor, persistence_replay_stream.");
    } else {
        eprintln!(
            "tokio-console is disabled; use GRIP_PROFILE=debug or {TOKIO_CONSOLE_OPT_IN_ENV_VAR}=1."
        );
    }

    let target = TransportTarget::try_new(DEFAULT_TRANSPORT_TARGET)?;
    run_transport_smoke(target.clone()).await?;

    let active_seconds = resolve_active_seconds();
    eprintln!(
        "phase02 async-debug smoke running for {active_seconds}s; generating persistence activity."
    );
    run_persistence_smoke(active_seconds).await?;

    eprintln!("phase02 async-debug smoke complete.");
    Ok(())
}

async fn run_transport_smoke(target: TransportTarget) -> Result<(), Box<dyn std::error::Error>> {
    run_adapter_smoke(
        QuicTransportAdapter::default(),
        target.clone(),
        b"phase02-quic".to_vec(),
    )
    .await?;
    run_adapter_smoke(
        WsTransportAdapter::default(),
        target,
        b"phase02-ws".to_vec(),
    )
    .await?;
    Ok(())
}

async fn run_adapter_smoke(
    mut adapter: impl TransportAdapter,
    target: TransportTarget,
    payload: Vec<u8>,
) -> Result<(), Box<dyn std::error::Error>> {
    adapter.connect(target).await?;
    let _ = adapter.recv().await?;
    adapter.send(TransportFrame::new(1, payload)).await?;
    let _ = adapter.recv().await?;
    adapter
        .close(CloseReason::LocalError(
            "phase02 async-debug smoke shutdown".to_string(),
        ))
        .await?;
    let _ = adapter.recv().await?;
    Ok(())
}

async fn run_persistence_smoke(active_seconds: u64) -> Result<(), Box<dyn std::error::Error>> {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())?;

    for tick in 0..active_seconds {
        let payload = format!("phase02-async-debug-{tick}").into_bytes();
        let _ = handle.commit(CommitRequest::new(1, payload)).await?;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }

    let mut replay_stream = handle.start_replay_stream(ReplayRequest::default()).await?;
    while replay_stream.recv().await.is_some() {}
    let _ = replay_stream.await_metrics().await?;

    handle.shutdown().await?;
    Ok(())
}

fn resolve_active_seconds() -> u64 {
    std::env::var("GRIP_PHASE02_ASYNC_DEBUG_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(|value| value.min(MAX_ACTIVE_SECONDS))
        .unwrap_or(DEFAULT_ACTIVE_SECONDS)
}
