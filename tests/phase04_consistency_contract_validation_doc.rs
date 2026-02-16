use std::fs;

#[test]
fn phase04_consistency_contract_doc_covers_data_classes_and_partition_failover_checks() {
    let doc = fs::read_to_string("docs/phase04-consistency-contract-validation.md")
        .expect("phase04 consistency contract validation doc should exist");

    assert!(doc.contains("# Phase 04 Consistency Contract Validation"));
    assert!(doc.contains("`Strong`"));
    assert!(doc.contains("`Eventual`"));
    assert!(doc.contains("`NonReplicated`"));
    assert!(doc.contains("Partition validation"));
    assert!(doc.contains("Failover validation"));
    assert!(doc.contains("ConsistencyContractValidator"));
    assert!(doc.contains("ConsistencyFailure"));
    assert!(doc.contains("scripts/phase04-consistency-contract-validation.sh"));
    assert!(doc.contains("phase04-consistency-contract-report.md"));
    assert!(doc.contains(
        "cargo test --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_runner --test phase04_consistency_contract_validation_doc -- --test-threads=1"
    ));
}
