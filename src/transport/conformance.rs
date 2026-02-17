use crate::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterError, TransportEvent, TransportFrame,
    TransportTarget,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalTraceCase {
    SingleFrame,
    ReusedStream,
    MultiStream,
}

impl CanonicalTraceCase {
    pub const ALL: [Self; 3] = [Self::SingleFrame, Self::ReusedStream, Self::MultiStream];

    pub fn name(self) -> &'static str {
        match self {
            Self::SingleFrame => "single_frame",
            Self::ReusedStream => "reused_stream",
            Self::MultiStream => "multi_stream",
        }
    }

    pub fn expected_events(self) -> Vec<TransportEvent> {
        let mut events = vec![TransportEvent::Connected {
            authority: "127.0.0.1:443".to_string(),
        }];
        for (stream_id, payload) in self.frames() {
            events.push(TransportEvent::Frame(TransportFrame::new(
                *stream_id,
                payload.to_vec(),
            )));
        }
        events.push(TransportEvent::Closed(CloseReason::Graceful));
        events
    }

    fn frames(self) -> &'static [(u64, &'static [u8])] {
        match self {
            Self::SingleFrame => &[(1, b"ping")],
            Self::ReusedStream => &[(7, b"first-frame"), (7, b"second-frame")],
            Self::MultiStream => &[(1, b"ping"), (2, b"pong")],
        }
    }
}

pub async fn run_canonical_trace_case<A>(
    adapter: &mut A,
    case: CanonicalTraceCase,
) -> Result<Vec<TransportEvent>, TransportAdapterError>
where
    A: TransportAdapter + ?Sized,
{
    let target = TransportTarget::try_new("127.0.0.1:443")?;
    adapter.connect(target).await?;

    let mut observed = Vec::with_capacity(case.frames().len() + 2);
    observed.push(adapter.recv().await?);
    for (stream_id, payload) in case.frames() {
        adapter
            .send(TransportFrame::new(*stream_id, payload.to_vec()))
            .await?;
        observed.push(adapter.recv().await?);
    }
    adapter.close(CloseReason::Graceful).await?;
    observed.push(adapter.recv().await?);
    Ok(observed)
}

pub async fn run_canonical_trace<A>(
    adapter: &mut A,
) -> Result<Vec<TransportEvent>, TransportAdapterError>
where
    A: TransportAdapter + ?Sized,
{
    run_canonical_trace_case(adapter, CanonicalTraceCase::SingleFrame).await
}
