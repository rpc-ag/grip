use grip::runtime::task::spawn_task;
use std::fmt::Debug;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::Subscriber;
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;

#[derive(Clone, Debug, PartialEq, Eq)]
struct CapturedTaskSpan {
    task_name: String,
    parent_id: String,
}

#[derive(Clone, Default)]
struct CaptureLayer {
    records: Arc<Mutex<Vec<CapturedTaskSpan>>>,
}

impl CaptureLayer {
    fn records(&self) -> Arc<Mutex<Vec<CapturedTaskSpan>>> {
        Arc::clone(&self.records)
    }
}

impl<S> Layer<S> for CaptureLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, _id: &Id, _ctx: Context<'_, S>) {
        let mut visitor = TaskFieldVisitor::default();
        attrs.record(&mut visitor);
        if let Some(task_name) = visitor.task_name {
            self.records
                .lock()
                .expect("capture lock should not be poisoned")
                .push(CapturedTaskSpan {
                    task_name,
                    parent_id: visitor.parent_id.unwrap_or_default(),
                });
        }
    }
}

#[derive(Default)]
struct TaskFieldVisitor {
    task_name: Option<String>,
    parent_id: Option<String>,
}

impl Visit for TaskFieldVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "task_name" => self.task_name = Some(value.to_string()),
            "parent_id" => self.parent_id = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let normalized = format!("{value:?}").trim_matches('"').to_string();
        match field.name() {
            "task_name" => self.task_name = Some(normalized),
            "parent_id" => self.parent_id = Some(normalized),
            _ => {}
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn spawn_wrapper_emits_root_parent_id_without_parent_span() {
    let capture = CaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    spawn_task("root_task", async {})
        .await
        .expect("task should finish");

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();
    let root_task = records
        .iter()
        .find(|entry| entry.task_name == "root_task")
        .expect("root_task span should be captured");
    assert_eq!(root_task.parent_id, "root");
}

#[tokio::test(flavor = "current_thread")]
async fn spawn_wrapper_emits_non_root_parent_id_with_parent_span() {
    let capture = CaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    let parent = tracing::info_span!("parent_span");
    let _entered = parent.enter();
    spawn_task("child_task", async {})
        .await
        .expect("task should finish");
    drop(_entered);

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();
    let child_task = records
        .iter()
        .find(|entry| entry.task_name == "child_task")
        .expect("child_task span should be captured");
    assert_ne!(child_task.parent_id, "root");
}
