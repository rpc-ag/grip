use grip::runtime::actor::WorkerKind;
use grip::runtime::actor_graph::{ActorMailboxCapacities, MailboxCapacityProfile};
use std::fs;

#[test]
fn phase01_actor_ownership_architecture_note_documents_capacity_and_boundary_overload_contracts() {
    let doc = fs::read_to_string("docs/phase01-actor-ownership-capacity-architecture.md")
        .expect("phase01 actor ownership architecture note should exist");

    assert!(doc.contains("# Phase 01 Actor Ownership and Queue Capacity Architecture"));
    assert!(doc.contains("## Actor Ownership Model"));
    assert!(doc.contains("## Queue Capacity Table"));
    assert!(doc.contains("## Overflow Strategy per Boundary"));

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
            doc.contains(&row),
            "architecture note should include capacity row: {row}"
        );
    }

    for boundary in [
        "`control-plane`",
        "`data-plane`",
        "`telemetry`",
        "`introspection`",
        "`replay`",
    ] {
        assert!(
            doc.contains(boundary),
            "architecture note should include overload boundary: {boundary}"
        );
    }

    assert!(doc.contains("docs/operator-runbook.md"));
    assert!(doc.contains("docs/adr/0002-tiered-overload-strategy.md"));
    assert!(doc.contains("docs/adr/0005-global-resource-budget-derivation.md"));
    assert!(doc.contains("docs/adr/0006-actor-ownership-and-locking-rules.md"));
    assert!(doc.contains("docs/lock-hierarchy-policy.md"));
}
