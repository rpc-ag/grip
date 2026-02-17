use std::fs;

#[test]
fn phase02_persistence_replay_overload_core_doc_covers_tasks_96_through_98_and_runner() {
    let doc = fs::read_to_string("docs/phase02-persistence-replay-overload-core.md")
        .expect("phase02 persistence/replay/overload core doc should exist");

    assert!(doc.contains("# Phase 02 Persistence/Replay/Overload Core Closure"));
    assert!(doc.contains("`96`"));
    assert!(doc.contains("`97`"));
    assert!(doc.contains("`98`"));
    assert!(doc.contains("PERSISTENCE_QUEUE_OVERFLOW"));
    assert!(doc.contains("REPLAY_BACKPRESSURE_TIMEOUT"));
    assert!(doc.contains("INGRESS_OVERLOAD"));
    assert!(doc.contains("scripts/phase02-persistence-replay-overload-core-check.sh"));
}
