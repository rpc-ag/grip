use std::future::Future;
use tokio::task::JoinHandle;
use tracing::{info_span, Instrument, Span};

pub fn spawn_task<F, T>(task_name: &'static str, future: F) -> JoinHandle<T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let parent_id = Span::current()
        .id()
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| "root".to_string());

    let span = info_span!("runtime_task", task_name = task_name, parent_id = %parent_id);
    tokio::spawn(future.instrument(span))
}
