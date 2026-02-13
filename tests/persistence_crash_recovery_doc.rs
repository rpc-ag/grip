use std::fs;

#[test]
fn persistence_crash_recovery_doc_covers_snapshot_interrupt_restart_contract() {
    let doc = fs::read_to_string("docs/persistence-crash-recovery-tests.md")
        .expect("persistence crash-recovery doc should exist");

    assert!(doc.contains("# Persistence Crash-Recovery Tests (Phase 02)"));
    assert!(doc.contains("PersistenceRecoverySnapshot"));
    assert!(doc.contains("interrupt()"));
    assert!(doc.contains("start_with_recovery_snapshot"));
    assert!(doc.contains("replay"));
    assert!(doc.contains("commit index progression"));
}
