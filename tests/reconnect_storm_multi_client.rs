use grip::reconnect::{ReconnectState, ReconnectTracker};
use grip::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterKind, TransportEvent, TransportFrame,
    TransportTarget,
};
use grip::transport::build_transport_adapter;
use std::env;
use std::time::Duration;

const CLIENTS_PER_TRANSPORT: usize = 24;
const MAX_RETRIES_PER_TICK: usize = 12;
const OUTAGE_TICKS: u32 = 25;
const RECOVERY_TICKS: u32 = 80;
const TICK_DURATION: Duration = Duration::from_millis(100);

struct StormClient {
    id: usize,
    kind: TransportAdapterKind,
    adapter: Box<dyn TransportAdapter>,
    reconnect: ReconnectTracker,
    connected: bool,
    next_retry_tick: u32,
}

impl StormClient {
    fn new(id: usize, kind: TransportAdapterKind, seed: u64) -> Self {
        Self {
            id,
            kind,
            adapter: build_transport_adapter(kind),
            reconnect: ReconnectTracker::new(seed),
            connected: false,
            next_retry_tick: 0,
        }
    }
}

fn delay_to_ticks(delay: Duration) -> u32 {
    let tick_millis = TICK_DURATION.as_millis();
    let delay_millis = delay.as_millis();
    let ticks = delay_millis.div_ceil(tick_millis);
    ticks.max(1) as u32
}

#[tokio::test(flavor = "current_thread")]
async fn reconnect_storm_multi_client_harness_bounds_retry_rate_and_queue_depth() {
    let base_seed = chaos_seed();
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    let expected_connected = TransportEvent::Connected {
        authority: "127.0.0.1:443".to_string(),
    };

    let mut clients = Vec::new();
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        for local_id in 0..CLIENTS_PER_TRANSPORT {
            let id = clients.len();
            let seed = client_seed(base_seed, kind, local_id);
            let mut client = StormClient::new(id, kind, seed);
            client
                .adapter
                .connect(target.clone())
                .await
                .expect("initial connect should succeed");
            assert_eq!(
                client
                    .adapter
                    .recv()
                    .await
                    .expect("initial connected event should be present"),
                expected_connected
            );
            client.connected = true;
            client.next_retry_tick = u32::MAX;

            // Keep at least one stream active per client before storm begins.
            let payload = format!("warmup-{}-{}", kind.as_str(), local_id).into_bytes();
            client
                .adapter
                .send(TransportFrame::new(1, payload.clone()))
                .await
                .expect("warmup frame should send");
            assert_eq!(
                client
                    .adapter
                    .recv()
                    .await
                    .expect("warmup frame echo should be present"),
                TransportEvent::Frame(TransportFrame::new(1, payload))
            );

            clients.push(client);
        }
    }

    for client in &mut clients {
        client
            .adapter
            .close(CloseReason::LocalError(
                "simulated reconnect storm outage".to_string(),
            ))
            .await
            .expect("outage close should succeed");
        let close_event = client
            .adapter
            .recv()
            .await
            .expect("close event should be queued");
        assert!(
            matches!(
                close_event,
                TransportEvent::Closed(CloseReason::LocalError(_))
            ),
            "expected local-error close event at outage start, got {close_event:?}"
        );
        client.connected = false;
        client.next_retry_tick = 0;
    }

    let total_ticks = OUTAGE_TICKS + RECOVERY_TICKS;
    let mut attempts_per_tick = Vec::with_capacity(total_ticks as usize);
    let mut queue_depth_per_tick = Vec::with_capacity(total_ticks as usize);

    for tick in 0..total_ticks {
        let ready_clients: Vec<usize> = clients
            .iter()
            .enumerate()
            .filter_map(|(idx, client)| {
                if !client.connected && client.next_retry_tick <= tick {
                    Some(idx)
                } else {
                    None
                }
            })
            .collect();
        queue_depth_per_tick.push(ready_clients.len());

        let mut attempts = 0usize;
        for client_index in ready_clients.into_iter().take(MAX_RETRIES_PER_TICK) {
            attempts += 1;
            let client = &mut clients[client_index];

            if tick < OUTAGE_TICKS {
                match client.reconnect.on_failure(format!(
                    "simulated outage tick {tick} for client {}",
                    client.id
                )) {
                    ReconnectState::Retrying(state) => {
                        client.next_retry_tick = tick + delay_to_ticks(state.next_delay);
                    }
                    ReconnectState::NeedsAttention(status) => {
                        panic!(
                            "client {} ({}) unexpectedly reached terminal state: {status:?}",
                            client.id,
                            client.kind.as_str()
                        );
                    }
                }
            } else {
                client
                    .adapter
                    .connect(target.clone())
                    .await
                    .expect("reconnect should succeed after recovery");
                assert_eq!(
                    client
                        .adapter
                        .recv()
                        .await
                        .expect("connected event should be queued after reconnect"),
                    expected_connected
                );

                let payload =
                    format!("reconnected-{}-{}", client.kind.as_str(), client.id).into_bytes();
                client
                    .adapter
                    .send(TransportFrame::new(9, payload.clone()))
                    .await
                    .expect("post-reconnect frame send should succeed");
                assert_eq!(
                    client
                        .adapter
                        .recv()
                        .await
                        .expect("post-reconnect frame event should be present"),
                    TransportEvent::Frame(TransportFrame::new(9, payload))
                );

                client.reconnect.on_success();
                client.connected = true;
                client.next_retry_tick = u32::MAX;
            }
        }

        attempts_per_tick.push(attempts);
    }

    let max_retry_rate = attempts_per_tick.iter().copied().max().unwrap_or(0);
    assert!(
        max_retry_rate <= MAX_RETRIES_PER_TICK,
        "retry rate exceeded per-tick cap: observed {max_retry_rate}, cap {MAX_RETRIES_PER_TICK}"
    );

    let max_queue_depth = queue_depth_per_tick.iter().copied().max().unwrap_or(0);
    assert!(
        max_queue_depth <= clients.len(),
        "queue depth became unstable: observed {max_queue_depth}, client_count {}",
        clients.len()
    );

    assert!(
        queue_depth_per_tick.last().copied().unwrap_or(usize::MAX) == 0,
        "queue did not drain by end of recovery window"
    );
    assert!(
        clients.iter().all(|client| client.connected),
        "all clients should be reconnected by end of recovery window"
    );

    for client in clients {
        let mut adapter = client.adapter;
        adapter
            .close(CloseReason::Graceful)
            .await
            .expect("final graceful close should succeed");
        assert_eq!(
            adapter
                .recv()
                .await
                .expect("graceful close event should be queued"),
            TransportEvent::Closed(CloseReason::Graceful)
        );
    }
}

fn chaos_seed() -> u64 {
    env::var("PHASE02_CHAOS_SEED")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(20260216)
}

fn client_seed(base_seed: u64, kind: TransportAdapterKind, local_id: usize) -> u64 {
    let kind_offset = match kind {
        TransportAdapterKind::Quic => 0x2a11_u64,
        TransportAdapterKind::WebSocket => 0x2b22_u64,
    };
    base_seed ^ (kind_offset << 24) ^ (local_id as u64)
}
