use std::future::Future;
use std::pin::Pin;
use thiserror::Error;

pub const DEFAULT_HANDSHAKE_TIMEOUT_MS: u64 = 1_500;
pub const DEFAULT_AUTH_TIMEOUT_MS: u64 = 1_000;
pub const TEST_HANDSHAKE_TIMEOUT_AUTHORITY_PREFIX: &str = "__grip_test_handshake_timeout__";
pub const TEST_AUTH_TIMEOUT_AUTHORITY_PREFIX: &str = "__grip_test_auth_timeout__";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportAdapterKind {
    Quic,
    WebSocket,
}

impl TransportAdapterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quic => "quic",
            Self::WebSocket => "websocket",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTarget {
    pub authority: String,
}

impl TransportTarget {
    pub fn try_new(authority: impl Into<String>) -> Result<Self, TransportAdapterError> {
        let authority = authority.into();
        if authority.trim().is_empty() {
            return Err(TransportAdapterError::EmptyTargetAuthority);
        }
        Ok(Self { authority })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportFrame {
    pub stream_id: u64,
    pub payload: Vec<u8>,
}

impl TransportFrame {
    pub fn new(stream_id: u64, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            stream_id,
            payload: payload.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseReason {
    Graceful,
    LocalError(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportEvent {
    Connected { authority: String },
    Frame(TransportFrame),
    Closed(CloseReason),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TransportAdapterError {
    #[error("transport target authority cannot be empty")]
    EmptyTargetAuthority,
    #[error("transport adapter is already connected to `{0}`")]
    AlreadyConnected(String),
    #[error("transport adapter is not connected")]
    NotConnected,
    #[error("transport adapter is already closed")]
    Closed,
    #[error("transport adapter has no pending events")]
    NoPendingEvent,
    #[error("flow-control stream limit exceeded: max_streams={max_streams}")]
    FlowControlExceeded { max_streams: u32 },
    #[error("transport handshake exceeded timeout: timeout_ms={timeout_ms}")]
    HandshakeTimeout { timeout_ms: u64 },
    #[error("transport authentication exceeded timeout: timeout_ms={timeout_ms}")]
    AuthTimeout { timeout_ms: u64 },
    #[error("invalid transport configuration: {reason}")]
    InvalidConfig { reason: &'static str },
}

pub(crate) fn connect_timeout_error_for_authority(
    authority: &str,
) -> Option<TransportAdapterError> {
    if authority.starts_with(TEST_HANDSHAKE_TIMEOUT_AUTHORITY_PREFIX) {
        return Some(TransportAdapterError::HandshakeTimeout {
            timeout_ms: DEFAULT_HANDSHAKE_TIMEOUT_MS,
        });
    }
    if authority.starts_with(TEST_AUTH_TIMEOUT_AUTHORITY_PREFIX) {
        return Some(TransportAdapterError::AuthTimeout {
            timeout_ms: DEFAULT_AUTH_TIMEOUT_MS,
        });
    }
    None
}

pub type TransportResultFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, TransportAdapterError>> + Send + 'a>>;

pub trait TransportAdapter: Send {
    fn kind(&self) -> TransportAdapterKind;

    fn connect<'a>(&'a mut self, target: TransportTarget) -> TransportResultFuture<'a, ()>;

    fn send<'a>(&'a mut self, frame: TransportFrame) -> TransportResultFuture<'a, ()>;

    fn recv<'a>(&'a mut self) -> TransportResultFuture<'a, TransportEvent>;

    fn close<'a>(&'a mut self, reason: CloseReason) -> TransportResultFuture<'a, ()>;
}
