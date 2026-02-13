use crate::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterError, TransportEvent, TransportFrame,
    TransportTarget,
};

pub async fn run_canonical_trace<A>(
    adapter: &mut A,
) -> Result<Vec<TransportEvent>, TransportAdapterError>
where
    A: TransportAdapter + ?Sized,
{
    let target = TransportTarget::try_new("127.0.0.1:443")?;
    let frame = TransportFrame::new(1, b"ping".to_vec());

    adapter.connect(target).await?;
    let connected = adapter.recv().await?;
    adapter.send(frame.clone()).await?;
    let echoed_frame = adapter.recv().await?;
    adapter.close(CloseReason::Graceful).await?;
    let closed = adapter.recv().await?;

    Ok(vec![connected, echoed_frame, closed])
}
