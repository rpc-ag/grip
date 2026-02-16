use std::fs;

#[test]
fn phase04_dr_game_day_doc_covers_objectives_schedule_and_automation() {
    let doc = fs::read_to_string("docs/phase04-dr-game-day-validation.md")
        .expect("phase04 dr game day validation doc should exist");

    assert!(doc.contains("# Phase 04 DR Game Day Validation"));
    assert!(doc.contains("RTO <= 30m"));
    assert!(doc.contains("RPO <= 15m"));
    assert!(doc.contains("RTO <= 10m"));
    assert!(doc.contains("RPO <= 5m"));
    assert!(doc.contains("GameDayValidator"));
    assert!(doc.contains("GameDayObservation"));
    assert!(doc.contains("GameDayCadence"));
    assert!(doc.contains("ValidationFailure"));
    assert!(doc.contains("scripts/phase04-dr-game-day-validation.sh"));
    assert!(doc.contains("phase04-dr-game-day-report.md"));
    assert!(doc.contains(
        "cargo test --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_runner --test phase04_dr_game_day_validation_doc -- --test-threads=1"
    ));
}
