use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use grip::runtime::task::spawn_task;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::{Instrument, Subscriber};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;

#[test]
fn spawn_wrapper_rejects_empty_task_name() {
    let result = std::panic::catch_unwind(|| {
        let _join = spawn_task("   ", async {});
    });
    assert!(
        result.is_err(),
        "spawn wrapper must reject empty task_name values"
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CapturedTaskSpan {
    task_name: Option<String>,
    parent_id: Option<String>,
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
        if attrs.metadata().name() != "runtime_task" {
            return;
        }

        let mut visitor = TaskFieldVisitor::default();
        attrs.record(&mut visitor);
        self.records
            .lock()
            .expect("capture lock should not be poisoned")
            .push(CapturedTaskSpan {
                task_name: visitor.task_name,
                parent_id: visitor.parent_id,
            });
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

fn assert_runtime_task_fields(records: &[CapturedTaskSpan]) -> Result<(), String> {
    for record in records {
        if record
            .task_name
            .as_ref()
            .map(|value| value.trim().is_empty())
            .unwrap_or(true)
        {
            return Err("runtime_task span missing required `task_name` field".to_string());
        }
        if record
            .parent_id
            .as_ref()
            .map(|value| value.trim().is_empty())
            .unwrap_or(true)
        {
            return Err(format!(
                "runtime_task span missing required `parent_id` field for task {:?}",
                record.task_name
            ));
        }
    }

    Ok(())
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
        .find(|entry| entry.task_name.as_deref() == Some("root_task"))
        .expect("root_task span should be captured");
    assert_eq!(root_task.parent_id.as_deref(), Some("root"));
    assert_runtime_task_fields(&records).expect("runtime_task fields should be complete");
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
        .find(|entry| entry.task_name.as_deref() == Some("child_task"))
        .expect("child_task span should be captured");
    assert_ne!(child_task.parent_id.as_deref(), Some("root"));
    assert_runtime_task_fields(&records).expect("runtime_task fields should be complete");
}

#[tokio::test(flavor = "current_thread")]
async fn tracing_validator_rejects_runtime_task_missing_parent_id() {
    let capture = CaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    let broken: tokio::task::JoinHandle<()> = tokio::spawn(async {}.instrument(
        tracing::info_span!("runtime_task", task_name = "broken_task"),
    ));
    broken.await.expect("task should finish");

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();
    let validation = assert_runtime_task_fields(&records).expect_err(
        "validator should fail when runtime_task spans omit required parent_id metadata",
    );
    assert!(validation.contains("parent_id"));
}

#[tokio::test(flavor = "current_thread")]
async fn tracing_validator_rejects_runtime_task_missing_task_name() {
    let capture = CaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    let broken: tokio::task::JoinHandle<()> =
        tokio::spawn(async {}.instrument(tracing::info_span!("runtime_task", parent_id = "root")));
    broken.await.expect("task should finish");

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();
    let validation = assert_runtime_task_fields(&records).expect_err(
        "validator should fail when runtime_task spans omit required task_name metadata",
    );
    assert!(validation.contains("task_name"));
}

fn collect_rs_files(root: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(root).expect("directory should be readable");
    for entry in entries {
        let entry = entry.expect("directory entry should be readable");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn contains_direct_tokio_spawn(content: &str) -> bool {
    content.contains("tokio::spawn(") || content.contains("tokio::task::spawn(")
}

#[test]
fn phase_owned_modules_use_spawn_wrapper_instead_of_tokio_spawn() {
    let mut rust_files = Vec::new();
    collect_rs_files(Path::new("src"), &mut rust_files);

    let offenders: Vec<String> = rust_files
        .into_iter()
        .filter(|path| path != Path::new("src/runtime/task.rs"))
        .filter_map(|path| {
            let content = fs::read_to_string(&path).expect("runtime source should be readable");
            if contains_direct_tokio_spawn(&content) {
                Some(path.display().to_string())
            } else {
                None
            }
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "direct tokio::spawn usage is disallowed in phase-owned modules: {offenders:?}"
    );
}

#[test]
fn runtime_task_span_name_is_centralized_in_spawn_wrapper_module() {
    let mut rust_files = Vec::new();
    collect_rs_files(Path::new("src"), &mut rust_files);

    let offenders: Vec<String> = rust_files
        .into_iter()
        .filter(|path| path != Path::new("src/runtime/task.rs"))
        .filter_map(|path| {
            let content = fs::read_to_string(&path).expect("source should be readable");
            if content.contains("info_span!(\"runtime_task\"")
                || content.contains("tracing::info_span!(\"runtime_task\"")
            {
                Some(path.display().to_string())
            } else {
                None
            }
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "`runtime_task` span emission must stay centralized in src/runtime/task.rs: {offenders:?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_tasks_emit_task_name_and_parent_id_fields() {
    let capture = CaptureLayer::default();
    let records = capture.records();
    let subscriber = tracing_subscriber::registry().with(capture);
    let _guard = tracing::subscriber::set_default(subscriber);

    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("persistence actor should start");
    handle
        .commit(CommitRequest::new(1, b"spawn-metadata".to_vec()))
        .await
        .expect("seed commit should succeed");

    let mut stream = handle
        .start_replay_stream(ReplayRequest::default())
        .await
        .expect("replay stream should start");
    let _chunk = stream.recv().await.expect("replay chunk should be emitted");
    let _metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be available");

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay");

    let records = records
        .lock()
        .expect("capture lock should not be poisoned")
        .clone();

    let write_actor = records
        .iter()
        .find(|entry| entry.task_name.as_deref() == Some("persistence_write_actor"))
        .expect("persistence write actor span should be captured");
    assert_eq!(write_actor.parent_id.as_deref(), Some("root"));

    let replay_worker = records
        .iter()
        .find(|entry| entry.task_name.as_deref() == Some("persistence_replay_stream"))
        .expect("persistence replay worker span should be captured");
    assert!(
        replay_worker
            .parent_id
            .as_ref()
            .is_some_and(|value| !value.trim().is_empty()),
        "persistence replay worker must emit non-empty parent_id"
    );

    assert_runtime_task_fields(&records).expect("runtime_task fields should be complete");
}

#[test]
fn transport_and_persistence_modules_use_spawn_wrapper_instead_of_tokio_spawn() {
    let mut rust_files = Vec::new();
    collect_rs_files(Path::new("src/transport"), &mut rust_files);
    collect_rs_files(Path::new("src/persistence"), &mut rust_files);

    let offenders: Vec<String> = rust_files
        .into_iter()
        .filter_map(|path| {
            let content = fs::read_to_string(&path).expect("source should be readable");
            if contains_direct_tokio_spawn(&content) {
                Some(path.display().to_string())
            } else {
                None
            }
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "direct tokio::spawn usage is disallowed in transport/persistence modules: {offenders:?}"
    );
}
