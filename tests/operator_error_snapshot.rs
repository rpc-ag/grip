use grip::domain::id::SessionId;
use grip::error::{DomainError, GripError, RuntimeError};
use grip::runtime::actor::WorkerKind;
use miette::Report;

const DOMAIN_INVALID_ID_SNAPSHOT: &str = "Diagnostic { message: \"invalid domain identifier\", code: \"grip::domain::invalid_id\", help: \"Provide a non-zero identifier value within the supported numeric range.\", caused by: \"InvalidId { source: Zero { id_type: \\\"SessionId\\\" } }\" }\nNOTE: If you're looking for the fancy error reports, install miette with the `fancy` feature, or write your own and hook it up with miette::set_hook().";

const RUNTIME_SHUTDOWN_TIMEOUT_SNAPSHOT: &str = "Diagnostic { message: \"shutdown drain exceeded deadline (5000ms); timed out workers: [StreamRegistry]\", code: \"grip::runtime::shutdown_timeout\", help: \"Check blocked workers, then increase shutdown grace period or reduce in-flight work.\", caused by: \"ShutdownTimeout { deadline_ms: 5000, timed_out_workers: [StreamRegistry] }\" }\nNOTE: If you're looking for the fancy error reports, install miette with the `fancy` feature, or write your own and hook it up with miette::set_hook().";

const RUNTIME_MAILBOX_OVERFLOW_SNAPSHOT: &str = "Diagnostic { message: \"control-plane mailbox for actor `persistence_worker` is full at capacity 1024\", code: \"grip::runtime::persistence_worker_overflow\", help: \"Reduce control-plane command rate or use a larger mailbox capacity profile.\", caused by: \"MailboxOverflow { actor: PersistenceWorker, capacity: 1024 }\" }\nNOTE: If you're looking for the fancy error reports, install miette with the `fancy` feature, or write your own and hook it up with miette::set_hook().";

fn normalize_report(report: Report) -> String {
    format!("{report:?}")
        .replace("\r\n", "\n")
        .trim_end()
        .to_string()
}

#[test]
fn snapshot_runtime_mailbox_overflow_error() {
    let err = GripError::from(RuntimeError::MailboxOverflow {
        actor: WorkerKind::PersistenceWorker,
        capacity: 1024,
    });

    let rendered = normalize_report(Report::new(err));
    assert_eq!(rendered, RUNTIME_MAILBOX_OVERFLOW_SNAPSHOT);
}

#[test]
fn snapshot_runtime_shutdown_timeout_error() {
    let err = GripError::from(RuntimeError::ShutdownTimeout {
        deadline_ms: 5000,
        timed_out_workers: vec![WorkerKind::StreamRegistry],
    });

    let rendered = normalize_report(Report::new(err));
    assert_eq!(rendered, RUNTIME_SHUTDOWN_TIMEOUT_SNAPSHOT);
}

#[test]
fn snapshot_domain_invalid_id_error() {
    let invalid_id = SessionId::try_from(0_u64).expect_err("zero must be rejected");
    let err = GripError::from(DomainError::from(invalid_id));

    let rendered = normalize_report(Report::new(err));
    assert_eq!(rendered, DOMAIN_INVALID_ID_SNAPSHOT);
}
