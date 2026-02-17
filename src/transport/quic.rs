use crate::metrics::runtime_metrics;
use crate::transport::adapter::{
    connect_timeout_error_for_authority, CloseReason, TransportAdapter, TransportAdapterError,
    TransportAdapterKind, TransportEvent, TransportFrame, TransportResultFuture, TransportTarget,
};
use crate::transport::buffer_pool::{
    QueuedTransportFrame, TransportBufferPool, TransportBufferPoolConfig,
    TransportBufferPoolMetrics,
};
use crate::transport::profile::{TransportProfile, TransportProfileSettings};
use std::collections::{BTreeSet, VecDeque};
use tracing::{info_span, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuicConnectionState {
    #[default]
    Idle,
    Handshaking,
    Connected,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuicFlowControlConfig {
    pub max_bidirectional_streams: u32,
    pub send_window_bytes: usize,
    pub recv_window_bytes: usize,
}

impl Default for QuicFlowControlConfig {
    fn default() -> Self {
        Self {
            max_bidirectional_streams: 32,
            send_window_bytes: 256 * 1024,
            recv_window_bytes: 256 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuicTransportConfig {
    pub flow_control: QuicFlowControlConfig,
}

#[derive(Debug)]
pub struct QuicTransportAdapter {
    config: QuicTransportConfig,
    connected_authority: Option<String>,
    closed: bool,
    state: QuicConnectionState,
    open_streams: BTreeSet<u64>,
    pending_events: VecDeque<QuicQueuedEvent>,
    buffer_pool: TransportBufferPool,
}

impl QuicTransportAdapter {
    pub fn with_config(config: QuicTransportConfig) -> Result<Self, TransportAdapterError> {
        let settings = TransportProfileSettings::for_profile(TransportProfile::Default);
        Self::with_pool_config(config, settings.buffer_pool)
    }

    pub fn with_transport_profile(
        profile: TransportProfile,
    ) -> Result<Self, TransportAdapterError> {
        let settings = TransportProfileSettings::for_profile(profile);
        let config = QuicTransportConfig {
            flow_control: QuicFlowControlConfig {
                max_bidirectional_streams: settings.flow_control.max_streams,
                send_window_bytes: settings.flow_control.send_window_bytes,
                recv_window_bytes: settings.flow_control.recv_window_bytes,
            },
        };
        Self::with_pool_config(config, settings.buffer_pool)
    }

    pub fn with_pool_config(
        config: QuicTransportConfig,
        pool_config: TransportBufferPoolConfig,
    ) -> Result<Self, TransportAdapterError> {
        if config.flow_control.max_bidirectional_streams == 0 {
            return Err(TransportAdapterError::InvalidConfig {
                reason: "max_bidirectional_streams must be >= 1",
            });
        }
        if config.flow_control.send_window_bytes == 0 {
            return Err(TransportAdapterError::InvalidConfig {
                reason: "send_window_bytes must be >= 1",
            });
        }
        if config.flow_control.recv_window_bytes == 0 {
            return Err(TransportAdapterError::InvalidConfig {
                reason: "recv_window_bytes must be >= 1",
            });
        }

        Ok(Self {
            config,
            connected_authority: None,
            closed: false,
            state: QuicConnectionState::Idle,
            open_streams: BTreeSet::new(),
            pending_events: VecDeque::new(),
            buffer_pool: TransportBufferPool::new(pool_config),
        })
    }

    pub fn config(&self) -> QuicTransportConfig {
        self.config
    }

    pub fn state(&self) -> QuicConnectionState {
        self.state
    }

    pub fn buffer_pool_metrics(&self) -> TransportBufferPoolMetrics {
        self.buffer_pool.metrics()
    }
}

impl Default for QuicTransportAdapter {
    fn default() -> Self {
        Self::with_transport_profile(TransportProfile::Default)
            .expect("default transport profile should yield a valid QUIC adapter")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum QuicQueuedEvent {
    Connected { authority: String },
    Frame(QueuedTransportFrame),
    Closed(CloseReason),
}

impl TransportAdapter for QuicTransportAdapter {
    fn kind(&self) -> TransportAdapterKind {
        TransportAdapterKind::Quic
    }

    fn connect<'a>(&'a mut self, target: TransportTarget) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            let parent_id = current_parent_id();
            let authority = target.authority.clone();
            let _span = info_span!(
                "transport_boundary",
                boundary = "transport",
                component = "quic_adapter",
                operation = "connect",
                authority = %authority,
                parent_id = %parent_id
            )
            .entered();

            if let Some(current) = &self.connected_authority {
                return Err(TransportAdapterError::AlreadyConnected(current.clone()));
            }
            self.state = QuicConnectionState::Handshaking;
            if let Some(timeout_error) = connect_timeout_error_for_authority(&target.authority) {
                self.state = QuicConnectionState::Idle;
                runtime_metrics().inc_transport_quic_drop_total();
                return Err(timeout_error);
            }
            self.closed = false;
            self.connected_authority = Some(target.authority.clone());
            self.state = QuicConnectionState::Connected;
            self.pending_events.push_back(QuicQueuedEvent::Connected {
                authority: target.authority,
            });
            runtime_metrics().inc_transport_quic_connect_total();
            Ok(())
        })
    }

    fn send<'a>(&'a mut self, frame: TransportFrame) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            let parent_id = current_parent_id();
            let _span = info_span!(
                "transport_boundary",
                boundary = "transport",
                component = "quic_adapter",
                operation = "send",
                stream_id = frame.stream_id,
                payload_len = frame.payload.len(),
                parent_id = %parent_id
            )
            .entered();

            if self.closed {
                runtime_metrics().inc_transport_quic_drop_total();
                return Err(TransportAdapterError::Closed);
            }
            if self.connected_authority.is_none() {
                runtime_metrics().inc_transport_quic_drop_total();
                return Err(TransportAdapterError::NotConnected);
            }
            if !self.open_streams.contains(&frame.stream_id)
                && self.open_streams.len()
                    >= self.config.flow_control.max_bidirectional_streams as usize
            {
                runtime_metrics().inc_transport_quic_drop_total();
                return Err(TransportAdapterError::FlowControlExceeded {
                    max_streams: self.config.flow_control.max_bidirectional_streams,
                });
            }
            self.open_streams.insert(frame.stream_id);
            let queued_frame = self.buffer_pool.queue_frame(frame);
            self.pending_events
                .push_back(QuicQueuedEvent::Frame(queued_frame));
            runtime_metrics().inc_transport_quic_send_total();
            Ok(())
        })
    }

    fn recv<'a>(&'a mut self) -> TransportResultFuture<'a, TransportEvent> {
        Box::pin(async move {
            let parent_id = current_parent_id();
            let _span = info_span!(
                "transport_boundary",
                boundary = "transport",
                component = "quic_adapter",
                operation = "recv",
                queued_events = self.pending_events.len(),
                parent_id = %parent_id
            )
            .entered();

            let queued = self
                .pending_events
                .pop_front()
                .ok_or(TransportAdapterError::NoPendingEvent)?;
            let event = match queued {
                QuicQueuedEvent::Connected { authority } => TransportEvent::Connected { authority },
                QuicQueuedEvent::Frame(frame) => {
                    TransportEvent::Frame(self.buffer_pool.materialize_frame(frame))
                }
                QuicQueuedEvent::Closed(reason) => TransportEvent::Closed(reason),
            };
            runtime_metrics().inc_transport_quic_recv_total();
            Ok(event)
        })
    }

    fn close<'a>(&'a mut self, reason: CloseReason) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            let parent_id = current_parent_id();
            let _span = info_span!(
                "transport_boundary",
                boundary = "transport",
                component = "quic_adapter",
                operation = "close",
                reason = ?reason,
                parent_id = %parent_id
            )
            .entered();

            if self.closed {
                return Err(TransportAdapterError::Closed);
            }
            if self.connected_authority.is_none() {
                return Err(TransportAdapterError::NotConnected);
            }
            self.connected_authority = None;
            self.closed = true;
            self.state = QuicConnectionState::Closed;
            self.open_streams.clear();
            self.pending_events
                .push_back(QuicQueuedEvent::Closed(reason));
            Ok(())
        })
    }
}

fn current_parent_id() -> String {
    Span::current()
        .id()
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| "root".to_string())
}
