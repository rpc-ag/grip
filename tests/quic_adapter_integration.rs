use grip::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterError, TransportEvent, TransportFrame,
    TransportTarget,
};
use grip::transport::buffer_pool::TransportBufferPoolConfig;
use grip::transport::profile::TransportProfile;
use grip::transport::quic::{
    QuicConnectionState, QuicFlowControlConfig, QuicTransportAdapter, QuicTransportConfig,
};

#[tokio::test(flavor = "current_thread")]
async fn quic_handshake_connects_and_emits_connected_event() {
    let mut adapter = QuicTransportAdapter::default();
    assert_eq!(adapter.state(), QuicConnectionState::Idle);

    let target = TransportTarget::try_new("quic.example:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("connect should perform handshake and succeed");

    assert_eq!(adapter.state(), QuicConnectionState::Connected);
    let event = adapter
        .recv()
        .await
        .expect("connected event should be queued");
    assert_eq!(
        event,
        TransportEvent::Connected {
            authority: "quic.example:443".to_string()
        }
    );
}

#[tokio::test(flavor = "current_thread")]
async fn quic_stream_lifecycle_supports_send_recv_and_close() {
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

    let frame = TransportFrame::new(7, b"stream-frame".to_vec());
    adapter
        .send(frame.clone())
        .await
        .expect("send should succeed on open stream");
    let observed = adapter.recv().await.expect("frame event should be present");
    assert_eq!(observed, TransportEvent::Frame(frame));

    adapter
        .close(CloseReason::Graceful)
        .await
        .expect("close should succeed");
    assert_eq!(adapter.state(), QuicConnectionState::Closed);
    let closed = adapter.recv().await.expect("close event should be present");
    assert_eq!(closed, TransportEvent::Closed(CloseReason::Graceful));

    let err = adapter
        .send(TransportFrame::new(7, b"after-close".to_vec()))
        .await
        .expect_err("sending after close should fail");
    assert_eq!(err, TransportAdapterError::Closed);
}

#[tokio::test(flavor = "current_thread")]
async fn quic_flow_control_config_limits_new_streams() {
    let config = QuicTransportConfig {
        flow_control: QuicFlowControlConfig {
            max_bidirectional_streams: 1,
            send_window_bytes: 1024,
            recv_window_bytes: 1024,
        },
    };
    let mut adapter = QuicTransportAdapter::with_config(config).expect("config should be valid");
    assert_eq!(adapter.config(), config);

    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("connect should succeed");
    let _ = adapter
        .recv()
        .await
        .expect("connected event should be present");

    adapter
        .send(TransportFrame::new(1, b"first-stream".to_vec()))
        .await
        .expect("first stream should be admitted");
    adapter
        .send(TransportFrame::new(1, b"first-stream-reuse".to_vec()))
        .await
        .expect("existing stream id should remain admitted");

    let err = adapter
        .send(TransportFrame::new(2, b"second-stream".to_vec()))
        .await
        .expect_err("new stream beyond limit should be rejected");
    assert_eq!(
        err,
        TransportAdapterError::FlowControlExceeded { max_streams: 1 }
    );
}

#[test]
fn quic_rejects_invalid_flow_control_config() {
    let config = QuicTransportConfig {
        flow_control: QuicFlowControlConfig {
            max_bidirectional_streams: 0,
            send_window_bytes: 1024,
            recv_window_bytes: 1024,
        },
    };

    let err = QuicTransportAdapter::with_config(config)
        .expect_err("invalid flow-control config should be rejected");
    assert_eq!(
        err,
        TransportAdapterError::InvalidConfig {
            reason: "max_bidirectional_streams must be >= 1"
        }
    );
}

#[test]
fn quic_transport_profile_applies_flow_control_settings() {
    let dev = QuicTransportAdapter::with_transport_profile(TransportProfile::Dev)
        .expect("dev transport profile should build adapter");
    assert_eq!(
        dev.config().flow_control,
        QuicFlowControlConfig {
            max_bidirectional_streams: 16,
            send_window_bytes: 128 * 1024,
            recv_window_bytes: 128 * 1024,
        }
    );

    let high = QuicTransportAdapter::with_transport_profile(TransportProfile::HighThroughput)
        .expect("high-throughput transport profile should build adapter");
    assert_eq!(
        high.config().flow_control,
        QuicFlowControlConfig {
            max_bidirectional_streams: 128,
            send_window_bytes: 1024 * 1024,
            recv_window_bytes: 1024 * 1024,
        }
    );
}

async fn run_quic_frame_churn(adapter: &mut QuicTransportAdapter, frame_samples: usize) {
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("connect should succeed for churn test");
    let _ = adapter
        .recv()
        .await
        .expect("connected event should be present");

    for idx in 0..frame_samples {
        let stream_id = (idx % 8) as u64 + 1;
        let payload = vec![(idx % 251) as u8; 512];
        let frame = TransportFrame::new(stream_id, payload);
        adapter
            .send(frame.clone())
            .await
            .expect("send should succeed during churn test");
        let observed = adapter
            .recv()
            .await
            .expect("frame event should be emitted during churn test");
        assert_eq!(observed, TransportEvent::Frame(frame));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline() {
    const FRAME_SAMPLES: usize = 256;

    let mut baseline = QuicTransportAdapter::with_pool_config(
        QuicTransportConfig::default(),
        TransportBufferPoolConfig::disabled(),
    )
    .expect("baseline adapter config should be valid");
    run_quic_frame_churn(&mut baseline, FRAME_SAMPLES).await;
    let baseline_metrics = baseline.buffer_pool_metrics();
    assert_eq!(
        baseline_metrics.frame_fresh_allocation_samples.len(),
        FRAME_SAMPLES
    );

    let mut pooled = QuicTransportAdapter::with_pool_config(
        QuicTransportConfig::default(),
        TransportBufferPoolConfig::default(),
    )
    .expect("pooled adapter config should be valid");
    run_quic_frame_churn(&mut pooled, FRAME_SAMPLES).await;
    let pooled_metrics = pooled.buffer_pool_metrics();
    assert_eq!(
        pooled_metrics.frame_fresh_allocation_samples.len(),
        FRAME_SAMPLES
    );

    let baseline_p99 = baseline_metrics.p99_fresh_allocations_per_frame();
    let pooled_p99 = pooled_metrics.p99_fresh_allocations_per_frame();

    assert!(
        baseline_p99 > 0.0,
        "disabled pool should produce non-zero allocation baseline"
    );
    assert!(
        pooled_p99 <= baseline_p99 * 1.10 + f64::EPSILON,
        "pooled p99 ({pooled_p99}) exceeded +10% baseline ({baseline_p99})"
    );
}
