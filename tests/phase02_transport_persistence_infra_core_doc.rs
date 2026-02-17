use std::fs;

#[test]
fn phase02_transport_persistence_infra_core_doc_covers_tasks_99_through_103_and_runner() {
    let doc = fs::read_to_string("docs/phase02-transport-persistence-infra-core.md")
        .expect("phase02 transport/persistence infra core doc should exist");

    assert!(doc.contains("# Phase 02 Transport/Persistence Infra Core Closure"));
    assert!(doc.contains("`99`"));
    assert!(doc.contains("`100`"));
    assert!(doc.contains("`101`"));
    assert!(doc.contains("`102`"));
    assert!(doc.contains("`103`"));
    assert!(doc.contains("TransportBufferPool"));
    assert!(doc.contains("DataPlaneHeader"));
    assert!(doc.contains("CommitPolicy"));
    assert!(doc.contains("spawn_task"));
    assert!(doc.contains("scripts/phase02-transport-persistence-infra-core-check.sh"));
}
