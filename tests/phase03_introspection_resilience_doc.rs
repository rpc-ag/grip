use std::fs;

#[test]
fn phase03_introspection_resilience_docs_cover_ring_buffer_chaos_and_self_protection() {
    let overview = fs::read_to_string("docs/phase03-introspection-resilience.md")
        .expect("phase03 introspection resilience doc should exist");
    let chaos_guide = fs::read_to_string("docs/phase03-deterministic-chaos-guide.md")
        .expect("phase03 deterministic chaos guide should exist");
    let runbook = fs::read_to_string("docs/phase03-runtime-self-protection-runbook.md")
        .expect("phase03 runtime self-protection runbook should exist");

    assert!(overview.contains("# Phase 03 Introspection Resilience"));
    assert!(overview.contains("internal event ring buffer"));
    assert!(overview.contains("deterministic chaos mode"));
    assert!(overview.contains("runtime self-protection"));
    assert!(overview.contains("src/domain/introspection_resilience.rs"));
    assert!(overview.contains("scripts/phase03-introspection-resilience-check.sh"));
    assert!(overview.contains("phase03-introspection-resilience-report.md"));
    assert!(overview.contains(
        "cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1"
    ));
    assert!(overview.contains("bash scripts/phase03-introspection-resilience-check.sh"));

    assert!(chaos_guide.contains("# Phase 03 Deterministic Chaos Usage Guide"));
    assert!(chaos_guide.contains("Seed management"));
    assert!(chaos_guide.contains("Replay workflow"));
    assert!(chaos_guide.contains("delay/drop/reset/slow-storage"));

    assert!(runbook.contains("# Phase 03 Runtime Self-Protection Runbook"));
    assert!(runbook.contains("queue saturation"));
    assert!(runbook.contains("memory"));
    assert!(runbook.contains("fd"));
    assert!(runbook.contains("degraded"));
    assert!(runbook.contains("fatal"));
}
