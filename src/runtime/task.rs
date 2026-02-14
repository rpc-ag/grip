use std::future::Future;
use tokio::task::JoinHandle;
use tracing::{info_span, Instrument, Span};

pub const ROOT_PARENT_ID: &str = "root";

pub fn spawn_task<F, T>(task_name: &'static str, future: F) -> JoinHandle<T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    assert!(
        !task_name.trim().is_empty(),
        "runtime_task span requires non-empty task_name"
    );

    let parent_id = current_parent_id();
    let span = info_span!("runtime_task", task_name = task_name, parent_id = %parent_id);
    tokio::spawn(future.instrument(span))
}

fn current_parent_id() -> String {
    Span::current()
        .id()
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| ROOT_PARENT_ID.to_string())
}
