pub mod adapter;
pub mod buffer_pool;
pub mod conformance;
pub mod metadata;
pub mod profile;
pub mod quic;
pub mod ws;

use adapter::{TransportAdapter, TransportAdapterKind};
use quic::QuicTransportAdapter;
use ws::WsTransportAdapter;

pub fn build_transport_adapter(kind: TransportAdapterKind) -> Box<dyn TransportAdapter> {
    match kind {
        TransportAdapterKind::Quic => Box::new(QuicTransportAdapter::default()),
        TransportAdapterKind::WebSocket => Box::new(WsTransportAdapter::default()),
    }
}
