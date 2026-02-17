use grip::domain::introspection_resilience::{
    generate_deterministic_chaos_timeline, ChaosInjectionDecision, DeterministicChaosConfig,
};
use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use grip::reconnect::{ReconnectState, ReconnectTracker};
use grip::transport::adapter::{
    CloseReason, TransportAdapterKind, TransportEvent, TransportFrame, TransportTarget,
};
use grip::transport::build_transport_adapter;
use std::env;
use std::time::Duration;
use tokio::time::sleep;

const CHAOS_STEPS: usize = 12;

#[derive(Clone, Copy)]
struct SeededChaosScenario {
    name: &'static str,
    config: DeterministicChaosConfig,
    expected_decision: &'static str,
}

fn scenarios(base_seed: u64) -> [SeededChaosScenario; 4] {
    [
        SeededChaosScenario {
            name: "delay",
            config: DeterministicChaosConfig::new(base_seed ^ 0xd311, 100, 0, 0, 0, 3, 3)
                .expect("delay scenario config should be valid"),
            expected_decision: "delay",
        },
        SeededChaosScenario {
            name: "drop",
            config: DeterministicChaosConfig::new(base_seed ^ 0xd322, 0, 100, 0, 0, 3, 3)
                .expect("drop scenario config should be valid"),
            expected_decision: "drop",
        },
        SeededChaosScenario {
            name: "reset_connection",
            config: DeterministicChaosConfig::new(base_seed ^ 0xd333, 0, 0, 100, 0, 3, 3)
                .expect("reset scenario config should be valid"),
            expected_decision: "reset_connection",
        },
        SeededChaosScenario {
            name: "slow_storage",
            config: DeterministicChaosConfig::new(base_seed ^ 0xd344, 0, 0, 0, 100, 3, 4)
                .expect("slow-storage scenario config should be valid"),
            expected_decision: "slow_storage",
        },
    ]
}

fn kind_seed(kind: TransportAdapterKind) -> u64 {
    match kind {
        TransportAdapterKind::Quic => 0x51f0_0201,
        TransportAdapterKind::WebSocket => 0x51f0_0202,
    }
}

async fn run_seeded_scenario(
    kind: TransportAdapterKind,
    scenario: SeededChaosScenario,
) -> Result<(usize, usize), String> {
    let mut adapter = build_transport_adapter(kind);
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .map_err(|err| format!("failed to start persistence actor: {err}"))?;

    let target = TransportTarget::try_new("127.0.0.1:443")
        .map_err(|err| format!("invalid target: {err}"))?;
    adapter
        .connect(target.clone())
        .await
        .map_err(|err| format!("initial connect failed: {err}"))?;

    let expected_connected = TransportEvent::Connected {
        authority: "127.0.0.1:443".to_string(),
    };
    let connected = adapter
        .recv()
        .await
        .map_err(|err| format!("missing initial connected event: {err}"))?;
    if connected != expected_connected {
        return Err(format!(
            "unexpected initial connected event for {} scenario: {connected:?}",
            scenario.name
        ));
    }

    let mut reconnect = ReconnectTracker::new(scenario.config.seed ^ kind_seed(kind));
    let timeline = generate_deterministic_chaos_timeline(scenario.config, CHAOS_STEPS)
        .map_err(|err| format!("failed to generate chaos timeline: {err}"))?;

    let mut decision_count = 0usize;
    let mut persisted_count = 0usize;

    for event in timeline {
        if event.decision.as_str() != scenario.expected_decision {
            return Err(format!(
                "scenario {} produced unexpected decision at step {}: {}",
                scenario.name,
                event.step,
                event.decision.as_str()
            ));
        }
        decision_count += 1;

        match event.decision {
            ChaosInjectionDecision::Delay { millis } => {
                sleep(Duration::from_millis(millis.min(3))).await;
            }
            ChaosInjectionDecision::Drop | ChaosInjectionDecision::ResetConnection => {
                let reconnect_state =
                    reconnect.on_failure(format!("{} step {}", scenario.name, event.step));
                if let ReconnectState::NeedsAttention(status) = reconnect_state {
                    return Err(format!(
                        "unexpected terminal reconnect state in {} scenario: {status:?}",
                        scenario.name
                    ));
                }

                adapter
                    .close(CloseReason::LocalError(format!(
                        "{}-fault-step-{}",
                        scenario.name, event.step
                    )))
                    .await
                    .map_err(|err| format!("fault close failed: {err}"))?;
                let close_event = adapter
                    .recv()
                    .await
                    .map_err(|err| format!("missing close event during fault: {err}"))?;
                if !matches!(
                    close_event,
                    TransportEvent::Closed(CloseReason::LocalError(_))
                ) {
                    return Err(format!(
                        "unexpected close event during {} fault: {close_event:?}",
                        scenario.name
                    ));
                }

                adapter
                    .connect(target.clone())
                    .await
                    .map_err(|err| format!("reconnect failed during fault: {err}"))?;
                let reconnect_event = adapter
                    .recv()
                    .await
                    .map_err(|err| format!("missing reconnect event during fault: {err}"))?;
                if reconnect_event != expected_connected {
                    return Err(format!(
                        "unexpected reconnect event during {} fault: {reconnect_event:?}",
                        scenario.name
                    ));
                }
            }
            ChaosInjectionDecision::SlowStorage { millis } => {
                sleep(Duration::from_millis(millis.min(4))).await;
            }
            ChaosInjectionDecision::None => {}
        }

        let payload = format!("{}-{}-{}", kind.as_str(), scenario.name, event.step).into_bytes();
        let receipt = handle
            .commit(CommitRequest::new(1, payload.clone()))
            .await
            .map_err(|err| format!("commit failed during chaos scenario: {err}"))?;
        if receipt.payload_len != payload.len() {
            return Err(format!(
                "payload length mismatch during {} scenario: expected {}, got {}",
                scenario.name,
                payload.len(),
                receipt.payload_len
            ));
        }
        persisted_count += 1;

        if !matches!(event.decision, ChaosInjectionDecision::Drop) {
            let frame = TransportFrame::new(1, payload);
            adapter
                .send(frame.clone())
                .await
                .map_err(|err| format!("send failed during chaos scenario: {err}"))?;
            let observed = adapter
                .recv()
                .await
                .map_err(|err| format!("recv failed during chaos scenario: {err}"))?;
            if observed != TransportEvent::Frame(frame) {
                return Err(format!(
                    "unexpected frame event during {} scenario: {observed:?}",
                    scenario.name
                ));
            }
        }

        reconnect.on_success();
    }

    let probe = TransportFrame::new(99, format!("probe-{}", scenario.name).into_bytes());
    adapter
        .send(probe.clone())
        .await
        .map_err(|err| format!("probe send failed: {err}"))?;
    let probe_event = adapter
        .recv()
        .await
        .map_err(|err| format!("probe recv failed: {err}"))?;
    if probe_event != TransportEvent::Frame(probe) {
        return Err(format!("unexpected probe event: {probe_event:?}"));
    }

    let mut replay = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: usize::MAX,
            window_capacity: 4,
            chunk_send_timeout: Duration::from_millis(25),
        })
        .await
        .map_err(|err| format!("failed to start replay stream: {err}"))?;

    let mut replayed = 0usize;
    while replay.recv().await.is_some() {
        replayed += 1;
    }
    let replay_metrics = replay
        .await_metrics()
        .await
        .map_err(|err| format!("failed to collect replay metrics: {err}"))?;
    if replayed != persisted_count {
        return Err(format!(
            "replay count mismatch in {} scenario: replayed {}, persisted {}",
            scenario.name, replayed, persisted_count
        ));
    }
    if replay_metrics.emitted_chunks != persisted_count {
        return Err(format!(
            "replay metrics mismatch in {} scenario: emitted {}, persisted {}",
            scenario.name, replay_metrics.emitted_chunks, persisted_count
        ));
    }

    adapter
        .close(CloseReason::Graceful)
        .await
        .map_err(|err| format!("graceful close failed: {err}"))?;
    let graceful_close = adapter
        .recv()
        .await
        .map_err(|err| format!("missing graceful close event: {err}"))?;
    if graceful_close != TransportEvent::Closed(CloseReason::Graceful) {
        return Err(format!(
            "unexpected graceful close event: {graceful_close:?}"
        ));
    }

    handle
        .shutdown()
        .await
        .map_err(|err| format!("failed to shutdown persistence actor: {err}"))?;

    Ok((decision_count, persisted_count))
}

fn chaos_seed() -> u64 {
    env::var("PHASE02_CHAOS_SEED")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(20260216)
}

#[tokio::test(flavor = "current_thread")]
async fn seeded_transport_persistence_chaos_profiles_cover_delay_drop_reset_and_slow_storage() {
    let base_seed = chaos_seed();

    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        for scenario in scenarios(base_seed ^ kind_seed(kind)) {
            let (decision_count, persisted_count) = run_seeded_scenario(kind, scenario)
                .await
                .unwrap_or_else(|err| {
                    panic!(
                        "seeded chaos scenario {} for {} failed: {err}",
                        scenario.name,
                        kind.as_str()
                    )
                });

            assert_eq!(decision_count, CHAOS_STEPS);
            assert_eq!(persisted_count, CHAOS_STEPS);
        }
    }
}
