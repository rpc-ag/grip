use grip::reconnect::{ReconnectState, ReconnectTracker};
use grip::transport::adapter::{
    CloseReason, TransportAdapterKind, TransportEvent, TransportFrame, TransportTarget,
};
use grip::transport::build_transport_adapter;
use std::env;

#[derive(Debug, Clone, Copy)]
enum PacketLossProfile {
    OnePercent,
    FivePercent,
    Burst,
}

impl PacketLossProfile {
    fn name(self) -> &'static str {
        match self {
            Self::OnePercent => "1%",
            Self::FivePercent => "5%",
            Self::Burst => "burst",
        }
    }

    fn should_drop(self, frame_index: usize) -> bool {
        match self {
            Self::OnePercent => (frame_index + 1).is_multiple_of(100),
            Self::FivePercent => (frame_index + 1).is_multiple_of(20),
            Self::Burst => (40..50).contains(&frame_index) || (90..100).contains(&frame_index),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct LossScenario {
    profile: PacketLossProfile,
    total_frames: usize,
}

impl LossScenario {
    fn expected_drops(self) -> usize {
        (0..self.total_frames)
            .filter(|&idx| self.profile.should_drop(idx))
            .count()
    }
}

#[derive(Debug, Default)]
struct ChaosRunStats {
    dropped_frames: usize,
    reconnect_count: usize,
    delivered_frames: usize,
}

async fn run_packet_loss_scenario(
    kind: TransportAdapterKind,
    scenario: LossScenario,
) -> Result<ChaosRunStats, String> {
    let base_seed = chaos_seed();
    let mut adapter = build_transport_adapter(kind);
    let target = TransportTarget::try_new("127.0.0.1:443")
        .map_err(|err| format!("invalid target: {err}"))?;

    adapter
        .connect(target.clone())
        .await
        .map_err(|err| format!("initial connect failed: {err}"))?;
    let connected = adapter
        .recv()
        .await
        .map_err(|err| format!("missing initial connected event: {err}"))?;
    let expected_connected = TransportEvent::Connected {
        authority: "127.0.0.1:443".to_string(),
    };
    if connected != expected_connected {
        return Err(format!(
            "unexpected initial connected event: expected authority 127.0.0.1:443, got {connected:?}"
        ));
    }

    let mut stats = ChaosRunStats::default();
    let mut tracker = ReconnectTracker::new(scenario_seed(base_seed, kind, scenario));

    for frame_index in 0..scenario.total_frames {
        let stream_id = (frame_index % 8) as u64 + 1;
        let payload = format!("{}-frame-{frame_index}", scenario.profile.name()).into_bytes();
        let frame = TransportFrame::new(stream_id, payload);

        if scenario.profile.should_drop(frame_index) {
            stats.dropped_frames += 1;

            match tracker.on_failure(format!(
                "simulated {} packet drop at frame {frame_index}",
                scenario.profile.name()
            )) {
                ReconnectState::Retrying(_) => {}
                ReconnectState::NeedsAttention(state) => {
                    return Err(format!(
                        "unexpected terminal reconnect state during {} scenario: {state:?}",
                        scenario.profile.name()
                    ));
                }
            }

            adapter
                .close(CloseReason::LocalError(format!(
                    "simulated-loss-{}-{frame_index}",
                    scenario.profile.name()
                )))
                .await
                .map_err(|err| format!("close during loss simulation failed: {err}"))?;
            let closed_event = adapter
                .recv()
                .await
                .map_err(|err| format!("missing close event during loss simulation: {err}"))?;
            if !matches!(
                closed_event,
                TransportEvent::Closed(CloseReason::LocalError(_))
            ) {
                return Err(format!(
                    "unexpected close event during loss simulation: {closed_event:?}"
                ));
            }

            adapter
                .connect(target.clone())
                .await
                .map_err(|err| format!("reconnect after loss failed: {err}"))?;
            let reconnect_event = adapter
                .recv()
                .await
                .map_err(|err| format!("missing connected event after reconnect: {err}"))?;
            if reconnect_event != expected_connected {
                return Err(format!(
                    "unexpected connected event after reconnect: {reconnect_event:?}"
                ));
            }
            stats.reconnect_count += 1;
        }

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
                "unexpected frame event during chaos scenario: {observed:?}"
            ));
        }

        stats.delivered_frames += 1;
        tracker.on_success();
    }

    adapter
        .close(CloseReason::Graceful)
        .await
        .map_err(|err| format!("graceful close failed after chaos scenario: {err}"))?;
    let closed = adapter
        .recv()
        .await
        .map_err(|err| format!("missing graceful close event: {err}"))?;
    if closed != TransportEvent::Closed(CloseReason::Graceful) {
        return Err(format!(
            "unexpected graceful close event after chaos scenario: {closed:?}"
        ));
    }

    Ok(stats)
}

fn chaos_seed() -> u64 {
    env::var("PHASE02_CHAOS_SEED")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(20260216)
}

fn scenario_seed(base_seed: u64, kind: TransportAdapterKind, scenario: LossScenario) -> u64 {
    let kind_offset = match kind {
        TransportAdapterKind::Quic => 0x51f0_02a1_u64,
        TransportAdapterKind::WebSocket => 0x51f0_02b2_u64,
    };
    let profile_offset = match scenario.profile {
        PacketLossProfile::OnePercent => 0x1001_u64,
        PacketLossProfile::FivePercent => 0x1005_u64,
        PacketLossProfile::Burst => 0x10ff_u64,
    };

    base_seed ^ (kind_offset << 16) ^ profile_offset
}

#[tokio::test(flavor = "current_thread")]
async fn packet_loss_chaos_profiles_keep_adapters_stable_and_reconnectable() {
    let scenarios = [
        LossScenario {
            profile: PacketLossProfile::OnePercent,
            total_frames: 200,
        },
        LossScenario {
            profile: PacketLossProfile::FivePercent,
            total_frames: 200,
        },
        LossScenario {
            profile: PacketLossProfile::Burst,
            total_frames: 140,
        },
    ];

    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        for scenario in scenarios {
            let stats = run_packet_loss_scenario(kind, scenario)
                .await
                .unwrap_or_else(|message| {
                    panic!(
                        "{} adapter failed under {} packet-loss scenario: {message}",
                        kind.as_str(),
                        scenario.profile.name()
                    )
                });

            let expected_drops = scenario.expected_drops();
            assert_eq!(
                stats.dropped_frames,
                expected_drops,
                "{} scenario expected deterministic drop count mismatch for {} adapter",
                scenario.profile.name(),
                kind.as_str()
            );
            assert_eq!(
                stats.reconnect_count,
                expected_drops,
                "{} scenario reconnect count mismatch for {} adapter",
                scenario.profile.name(),
                kind.as_str()
            );
            assert_eq!(
                stats.delivered_frames,
                scenario.total_frames,
                "{} scenario should still deliver all frames after reconnect for {} adapter",
                scenario.profile.name(),
                kind.as_str()
            );
            assert!(
                stats.reconnect_count > 0,
                "{} scenario must exercise reconnect path for {} adapter",
                scenario.profile.name(),
                kind.as_str()
            );
        }
    }
}
