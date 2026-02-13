use grip::transport::adapter::{TransportAdapter, TransportEvent, TransportFrame, TransportTarget};
use grip::transport::quic::QuicTransportAdapter;
use grip::transport::ws::WsTransportAdapter;
use std::process::Command;

const SIMULATED_SOAK_SECONDS: usize = 30 * 60;
const OPS_PER_SECOND: usize = 6;
const TOTAL_FRAMES: usize = SIMULATED_SOAK_SECONDS * OPS_PER_SECOND;
const WARMUP_FRAMES: usize = 4_096;
const FRAME_BYTES: usize = 512;
const MIN_POOL_HIT_RATIO: f64 = 0.95;
const MAX_RSS_DRIFT_RATIO: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
struct SoakMetrics {
    pool_hit_ratio: f64,
    rss_drift_ratio: f64,
    rss_peak_drift_ratio: f64,
}

fn current_rss_kib() -> Option<u64> {
    let pid = std::process::id().to_string();
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8(output.stdout).ok()?;
    stdout.trim().parse::<u64>().ok()
}

fn assert_echoed_frame(
    observed: TransportEvent,
    expected_stream_id: u64,
    expected_fill_byte: u8,
    expected_len: usize,
) {
    match observed {
        TransportEvent::Frame(frame) => {
            assert_eq!(frame.stream_id, expected_stream_id);
            assert_eq!(frame.payload.len(), expected_len);
            assert!(
                frame.payload.iter().all(|&byte| byte == expected_fill_byte),
                "frame payload bytes should be preserved across transport roundtrip"
            );
        }
        other => panic!("expected frame event, observed {other:?}"),
    }
}

fn drift_ratio(start_kib: u64, observed_kib: u64) -> f64 {
    if start_kib == 0 {
        return 0.0;
    }
    observed_kib.saturating_sub(start_kib) as f64 / start_kib as f64
}

async fn run_quic_soak() -> SoakMetrics {
    let mut adapter = QuicTransportAdapter::default();
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("connect should succeed");
    let _ = adapter
        .recv()
        .await
        .expect("connected event should be present");

    for idx in 0..WARMUP_FRAMES {
        let fill_byte = (idx % 251) as u8;
        let stream_id = (idx % 16) as u64 + 1;
        let frame = TransportFrame::new(stream_id, vec![fill_byte; FRAME_BYTES]);
        adapter
            .send(frame)
            .await
            .expect("send should succeed in warm-up");
        let observed = adapter.recv().await.expect("frame event should be present");
        assert_echoed_frame(observed, stream_id, fill_byte, FRAME_BYTES);
    }

    let rss_start = current_rss_kib().expect("RSS should be readable at soak start");
    let mut rss_peak = rss_start;
    let mut rss_latest = rss_start;
    for idx in 0..TOTAL_FRAMES {
        let fill_byte = (idx % 251) as u8;
        let stream_id = (idx % 16) as u64 + 1;
        let frame = TransportFrame::new(stream_id, vec![fill_byte; FRAME_BYTES]);
        adapter
            .send(frame)
            .await
            .expect("send should succeed in soak");
        let observed = adapter.recv().await.expect("frame event should be present");
        assert_echoed_frame(observed, stream_id, fill_byte, FRAME_BYTES);

        if idx % 128 == 0 {
            if let Some(rss) = current_rss_kib() {
                rss_peak = rss_peak.max(rss);
                rss_latest = rss;
            }
        }
    }
    let rss_end = current_rss_kib().unwrap_or(rss_latest);
    let rss_drift_ratio = drift_ratio(rss_start, rss_end);
    let rss_peak_drift_ratio = drift_ratio(rss_start, rss_peak);

    let metrics = adapter.buffer_pool_metrics();
    SoakMetrics {
        pool_hit_ratio: metrics.pool_hit_ratio(),
        rss_drift_ratio,
        rss_peak_drift_ratio,
    }
}

async fn run_ws_soak() -> SoakMetrics {
    let mut adapter = WsTransportAdapter::default();
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("connect should succeed");
    let _ = adapter
        .recv()
        .await
        .expect("connected event should be present");

    for idx in 0..WARMUP_FRAMES {
        let fill_byte = (idx % 251) as u8;
        let stream_id = (idx % 16) as u64 + 1;
        let frame = TransportFrame::new(stream_id, vec![fill_byte; FRAME_BYTES]);
        adapter
            .send(frame)
            .await
            .expect("send should succeed in warm-up");
        let observed = adapter.recv().await.expect("frame event should be present");
        assert_echoed_frame(observed, stream_id, fill_byte, FRAME_BYTES);
    }

    let rss_start = current_rss_kib().expect("RSS should be readable at soak start");
    let mut rss_peak = rss_start;
    let mut rss_latest = rss_start;
    for idx in 0..TOTAL_FRAMES {
        let fill_byte = (idx % 251) as u8;
        let stream_id = (idx % 16) as u64 + 1;
        let frame = TransportFrame::new(stream_id, vec![fill_byte; FRAME_BYTES]);
        adapter
            .send(frame)
            .await
            .expect("send should succeed in soak");
        let observed = adapter.recv().await.expect("frame event should be present");
        assert_echoed_frame(observed, stream_id, fill_byte, FRAME_BYTES);

        if idx % 128 == 0 {
            if let Some(rss) = current_rss_kib() {
                rss_peak = rss_peak.max(rss);
                rss_latest = rss;
            }
        }
    }
    let rss_end = current_rss_kib().unwrap_or(rss_latest);
    let rss_drift_ratio = drift_ratio(rss_start, rss_end);
    let rss_peak_drift_ratio = drift_ratio(rss_start, rss_peak);

    let metrics = adapter.buffer_pool_metrics();
    SoakMetrics {
        pool_hit_ratio: metrics.pool_hit_ratio(),
        rss_drift_ratio,
        rss_peak_drift_ratio,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds() {
    let quic = run_quic_soak().await;
    assert!(
        quic.pool_hit_ratio >= MIN_POOL_HIT_RATIO,
        "QUIC pool hit ratio below threshold: observed={:.4}, required={MIN_POOL_HIT_RATIO:.2}",
        quic.pool_hit_ratio
    );
    assert!(
        quic.rss_drift_ratio <= MAX_RSS_DRIFT_RATIO,
        "QUIC RSS drift exceeded threshold: observed={:.4}, required={MAX_RSS_DRIFT_RATIO:.2}, peak_drift={:.4}",
        quic.rss_drift_ratio,
        quic.rss_peak_drift_ratio
    );

    let ws = run_ws_soak().await;
    assert!(
        ws.pool_hit_ratio >= MIN_POOL_HIT_RATIO,
        "WS pool hit ratio below threshold: observed={:.4}, required={MIN_POOL_HIT_RATIO:.2}",
        ws.pool_hit_ratio
    );
    assert!(
        ws.rss_drift_ratio <= MAX_RSS_DRIFT_RATIO,
        "WS RSS drift exceeded threshold: observed={:.4}, required={MAX_RSS_DRIFT_RATIO:.2}, peak_drift={:.4}",
        ws.rss_drift_ratio,
        ws.rss_peak_drift_ratio
    );
}
