use std::fs;

#[test]
fn phase02_seeded_chaos_doc_covers_transport_persistence_fault_scenarios_and_seed_contract() {
    let doc = fs::read_to_string("docs/phase02-seeded-chaos-tests.md")
        .expect("phase02 seeded chaos doc should exist");

    assert!(doc.contains("# Phase 02 Seeded Transport + Persistence Chaos Tests"));
    assert!(doc.contains("PHASE02_CHAOS_SEED"));
    assert!(doc.contains("20260216"));
    assert!(doc.contains("delay"));
    assert!(doc.contains("drop"));
    assert!(doc.contains("reset_connection"));
    assert!(doc.contains("slow_storage"));
    assert!(doc.contains(
        "seeded_transport_persistence_chaos_profiles_cover_delay_drop_reset_and_slow_storage"
    ));
    assert!(doc.contains("replay_cap_enforces_hard_max_length_and_start_index_normalization"));
    assert!(doc.contains("data_plane_version_migration_matrix_accepts_only_current_schema"));
}
