use grip::runtime::actor::WorkerKind;
use grip::runtime::actor_graph::{ActorMailboxCapacities, MailboxCapacityProfile};
use std::fs;

#[test]
fn operator_runbook_includes_capacity_table_and_overflow_matrix() {
    let runbook =
        fs::read_to_string("docs/operator-runbook.md").expect("operator runbook should exist");

    assert!(runbook.contains("# Operator Runbook (Phase 01 Control-Plane Mailboxes)"));
    assert!(runbook.contains("## Queue Capacity Table"));
    assert!(runbook.contains("## Overflow Behavior Matrix"));
    assert!(runbook.contains("reject-on-overflow"));
    assert!(runbook.contains("RuntimeError::MailboxOverflow"));

    let dev = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::Dev);
    let default = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::Default);
    let high = ActorMailboxCapacities::for_profile(MailboxCapacityProfile::HighThroughput);

    for worker in WorkerKind::STARTUP_ORDER {
        let row = format!(
            "| `{}` | {} | {} | {} |",
            worker.task_name(),
            dev.for_worker(worker),
            default.for_worker(worker),
            high.for_worker(worker)
        );
        assert!(
            runbook.contains(&row),
            "runbook should include capacity row: {row}"
        );

        assert!(
            runbook.contains(worker.overload_error_code()),
            "runbook should include overflow code for {}",
            worker.task_name()
        );
    }

    assert!(runbook.contains("GRIP_MAILBOX_CAPACITY_PROFILE"));
    assert!(runbook.contains("mailbox_capacity_profile = \"<PROFILE>\""));
}
