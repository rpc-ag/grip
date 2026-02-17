use grip::transport::adapter::{
    TransportAdapterError, TransportAdapterKind, TransportEvent, TransportFrame, TransportTarget,
    DEFAULT_AUTH_TIMEOUT_MS, DEFAULT_HANDSHAKE_TIMEOUT_MS, TEST_AUTH_TIMEOUT_AUTHORITY_PREFIX,
    TEST_HANDSHAKE_TIMEOUT_AUTHORITY_PREFIX,
};
use grip::transport::build_transport_adapter;

const RECOVERY_AUTHORITY: &str = "127.0.0.1:443";

async fn assert_timeout_behavior(
    kind: TransportAdapterKind,
    timeout_authority: String,
    expected_error: TransportAdapterError,
) {
    let mut adapter = build_transport_adapter(kind);
    let timeout_target =
        TransportTarget::try_new(timeout_authority).expect("timeout target should be valid");
    let err = adapter
        .connect(timeout_target)
        .await
        .expect_err("connect should fail for timeout-injected authority");
    assert_eq!(err, expected_error);

    let recv_err = adapter
        .recv()
        .await
        .expect_err("timeout connect should not queue events");
    assert_eq!(recv_err, TransportAdapterError::NoPendingEvent);

    let send_err = adapter
        .send(TransportFrame::new(7, b"probe".to_vec()))
        .await
        .expect_err("timeout connect should leave adapter disconnected");
    assert_eq!(send_err, TransportAdapterError::NotConnected);

    let recovery_target =
        TransportTarget::try_new(RECOVERY_AUTHORITY).expect("recovery target should be valid");
    adapter
        .connect(recovery_target)
        .await
        .expect("adapter should recover on next valid connect");
    let connected = adapter
        .recv()
        .await
        .expect("recovery connect should enqueue connected event");
    assert_eq!(
        connected,
        TransportEvent::Connected {
            authority: RECOVERY_AUTHORITY.to_string()
        }
    );
}

#[tokio::test(flavor = "current_thread")]
async fn quic_and_ws_handshake_timeout_is_reported_and_recoverable() {
    let timeout_authority = format!("{TEST_HANDSHAKE_TIMEOUT_AUTHORITY_PREFIX}:443");
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        assert_timeout_behavior(
            kind,
            timeout_authority.clone(),
            TransportAdapterError::HandshakeTimeout {
                timeout_ms: DEFAULT_HANDSHAKE_TIMEOUT_MS,
            },
        )
        .await;
    }
}

#[tokio::test(flavor = "current_thread")]
async fn quic_and_ws_auth_timeout_is_reported_and_recoverable() {
    let timeout_authority = format!("{TEST_AUTH_TIMEOUT_AUTHORITY_PREFIX}:443");
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        assert_timeout_behavior(
            kind,
            timeout_authority.clone(),
            TransportAdapterError::AuthTimeout {
                timeout_ms: DEFAULT_AUTH_TIMEOUT_MS,
            },
        )
        .await;
    }
}
