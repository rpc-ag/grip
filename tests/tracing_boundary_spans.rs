use grip::introspection::decode::{decode_frame, DecodeLimits, EncodedFrame};
use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use grip::transport::adapter::{CloseReason, TransportAdapter, TransportFrame, TransportTarget};
use grip::transport::metadata::{encode_data_plane_header, DataPlaneHeader};
use grip::transport::quic::QuicTransportAdapter;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::Subscriber;
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;

#[derive(Clone, Debug, Default)]
struct CapturedBoundarySpan {
    name: String,
    boundary: Option<String>,
    component: Option<String>,
    operation: Option<String>,
    parent_id: Option<String>,
}

#[derive(Clone, Default)]
struct BoundaryCaptureLayer {
    records: Arc<Mutex<Vec<CapturedBoundarySpan>>>,
}

impl BoundaryCaptureLayer {
    fn records(&self) -> Arc<Mutex<Vec<CapturedBoundarySpan>>> {
        Arc::clone(&self.records)
    }
}

impl<S> Layer<S> for BoundaryCaptureLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, _id: &Id, _ctx: Context<'_, S>) {
        let span_name = attrs.metadata().name();
        if !matches!(
            span_name,
            "transport_boundary" | "decode_boundary" | "persistence_boundary" | "replay_boundary"
        ) {
            return;
        }

        let mut visitor = BoundaryFieldVisitor::default();
        attrs.record(&mut visitor);

        self.records
            .lock()
            .expect("capture lock should not be poisoned")
            .push(CapturedBoundarySpan {
                name: span_name.to_string(),
                boundary: visitor.boundary,
                component: visitor.component,
                operation: visitor.operation,
                parent_id: visitor.parent_id,
            });
    }
}

#[derive(Default)]
struct BoundaryFieldVisitor {
    boundary: Option<String>,
    component: Option<String>,
    operation: Option<String>,
    parent_id: Option<String>,
}

impl Visit for BoundaryFieldVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "boundary" => self.boundary = Some(value.to_string()),
            "component" => self.component = Some(value.to_string()),
            "operation" => self.operation = Some(value.to_string()),
            "parent_id" => self.parent_id = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let normalized = format!("{value:?}").trim_matches('"').to_string();
        match field.name() {
            "boundary" => self.boundary = Some(normalized),
            "component" => self.component = Some(normalized),
            "operation" => self.operation = Some(normalized),
            "parent_id" => self.parent_id = Some(normalized),
            _ => {}
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn trace_spans_cover_transport_decode_persistence_and_replay_boundaries() {
    let capture = BoundaryCaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    run_transport_flow().await;
    run_decode_flow();
    run_persistence_replay_flow().await;

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();

    let expected_boundaries = BTreeSet::from([
        "transport".to_string(),
        "decode".to_string(),
        "persistence".to_string(),
        "replay".to_string(),
    ]);

    let observed_boundaries: BTreeSet<String> = records
        .iter()
        .filter_map(|record| record.boundary.clone())
        .collect();

    assert!(
        observed_boundaries.is_superset(&expected_boundaries),
        "trace spans must cover transport/decode/persistence/replay boundaries; observed={observed_boundaries:?}"
    );

    for record in &records {
        assert!(
            record
                .boundary
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty()),
            "boundary span `{}` missing non-empty `boundary` field",
            record.name
        );
        assert!(
            record
                .component
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty()),
            "boundary span `{}` missing non-empty `component` field",
            record.name
        );
        assert!(
            record
                .operation
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty()),
            "boundary span `{}` missing non-empty `operation` field",
            record.name
        );
        assert!(
            record
                .parent_id
                .as_ref()
                .is_some_and(|value| !value.trim().is_empty()),
            "boundary span `{}` missing non-empty `parent_id` field",
            record.name
        );
    }
}

async fn run_transport_flow() {
    let mut adapter = QuicTransportAdapter::default();
    let target =
        TransportTarget::try_new("trace.boundary.local").expect("transport target should be valid");

    adapter
        .connect(target)
        .await
        .expect("connect should succeed");
    adapter
        .send(TransportFrame::new(1, b"trace-frame".to_vec()))
        .await
        .expect("send should succeed");
    let _ = adapter.recv().await.expect("recv should observe event");
    let _ = adapter.recv().await.expect("recv should observe event");
    adapter
        .close(CloseReason::Graceful)
        .await
        .expect("close should succeed");
    let _ = adapter
        .recv()
        .await
        .expect("recv should observe close event");
}

fn run_decode_flow() {
    let payload = b"decode-boundary".to_vec();
    let header = DataPlaneHeader::new(3, payload.len()).expect("header should be valid");
    let metadata = encode_data_plane_header(&header).expect("header encode should succeed");

    let decoded = decode_frame(
        EncodedFrame::new(&metadata, &payload),
        DecodeLimits::new(256),
    )
    .expect("decode should succeed");
    assert_eq!(decoded.stream_id, 3);
}

async fn run_persistence_replay_flow() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("persistence actor should start");
    handle
        .commit(CommitRequest::new(8, b"persist-boundary".to_vec()))
        .await
        .expect("commit should succeed");

    let mut replay = handle
        .start_replay_stream(ReplayRequest::default())
        .await
        .expect("replay stream should start");
    let _ = replay
        .recv()
        .await
        .expect("replay chunk should be produced");
    let _ = replay
        .await_metrics()
        .await
        .expect("replay metrics should be produced");

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay");
}
