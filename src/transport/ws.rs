use crate::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterError, TransportAdapterKind, TransportEvent,
    TransportFrame, TransportResultFuture, TransportTarget,
};
use std::collections::VecDeque;

#[derive(Debug, Default)]
pub struct WsTransportAdapter {
    connected_authority: Option<String>,
    closed: bool,
    pending_events: VecDeque<TransportEvent>,
}

impl TransportAdapter for WsTransportAdapter {
    fn kind(&self) -> TransportAdapterKind {
        TransportAdapterKind::WebSocket
    }

    fn connect<'a>(&'a mut self, target: TransportTarget) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            if let Some(current) = &self.connected_authority {
                return Err(TransportAdapterError::AlreadyConnected(current.clone()));
            }
            self.closed = false;
            self.connected_authority = Some(target.authority.clone());
            self.pending_events.push_back(TransportEvent::Connected {
                authority: target.authority,
            });
            Ok(())
        })
    }

    fn send<'a>(&'a mut self, frame: TransportFrame) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            if self.closed {
                return Err(TransportAdapterError::Closed);
            }
            if self.connected_authority.is_none() {
                return Err(TransportAdapterError::NotConnected);
            }
            self.pending_events.push_back(TransportEvent::Frame(frame));
            Ok(())
        })
    }

    fn recv<'a>(&'a mut self) -> TransportResultFuture<'a, TransportEvent> {
        Box::pin(async move {
            self.pending_events
                .pop_front()
                .ok_or(TransportAdapterError::NoPendingEvent)
        })
    }

    fn close<'a>(&'a mut self, reason: CloseReason) -> TransportResultFuture<'a, ()> {
        Box::pin(async move {
            if self.closed {
                return Err(TransportAdapterError::Closed);
            }
            if self.connected_authority.is_none() {
                return Err(TransportAdapterError::NotConnected);
            }
            self.connected_authority = None;
            self.closed = true;
            self.pending_events.push_back(TransportEvent::Closed(reason));
            Ok(())
        })
    }
}
