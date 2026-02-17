use grip::domain::introspection_resilience::{
    generate_deterministic_chaos_timeline, render_deterministic_chaos_timeline_markdown,
    render_internal_event_export_markdown, render_runtime_self_protection_evaluation_markdown,
    DeterministicChaosConfig, InternalEvent, InternalEventRingBuffer, InternalEventSeverity,
    RuntimeHealthState, RuntimePressureSample, RuntimeSelfProtectionAction,
    RuntimeSelfProtectionController, RuntimeSelfProtectionThresholds,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase03_introspection_resilience_generates_report_for_ring_buffer_chaos_and_self_protection() {
    let ring_capacity = env_usize("PHASE03_RESILIENCE_RING_CAPACITY", 8);
    let mut ring = InternalEventRingBuffer::new(ring_capacity).expect("ring");
    for index in 0..ring_capacity {
        let event = InternalEvent::new(
            1_800_000_000 + u64::try_from(index).unwrap_or(0),
            "introspection.worker",
            format!("prelude_{index}"),
            format!("prelude event {index}"),
            InternalEventSeverity::Info,
            RuntimeHealthState::Healthy,
        )
        .expect("event");
        ring.push(event);
    }

    let mut controller =
        RuntimeSelfProtectionController::new(RuntimeSelfProtectionThresholds::default())
            .expect("controller");
    let sample =
        RuntimePressureSample::new(1_800_000_100, 97, 65, 70, 20, 55, 10, false).expect("sample");
    let evaluation = controller.evaluate(sample, &mut ring).expect("evaluation");
    assert_eq!(
        evaluation.action,
        RuntimeSelfProtectionAction::EnterDegraded
    );
    let export = evaluation
        .event_export
        .as_ref()
        .expect("degraded transition should export ring buffer");

    let chaos_config = DeterministicChaosConfig::new(
        env_u64("PHASE03_RESILIENCE_CHAOS_SEED", 20260216),
        env_u8("PHASE03_RESILIENCE_DELAY_PCT", 20),
        env_u8("PHASE03_RESILIENCE_DROP_PCT", 8),
        env_u8("PHASE03_RESILIENCE_RESET_PCT", 5),
        env_u8("PHASE03_RESILIENCE_SLOW_STORAGE_PCT", 10),
        env_u64("PHASE03_RESILIENCE_MAX_DELAY_MS", 250),
        env_u64("PHASE03_RESILIENCE_MAX_SLOW_STORAGE_MS", 500),
    )
    .expect("chaos config");
    let steps = env_usize("PHASE03_RESILIENCE_CHAOS_STEPS", 16);
    let timeline = generate_deterministic_chaos_timeline(chaos_config, steps).expect("timeline");
    let timeline_repeat =
        generate_deterministic_chaos_timeline(chaos_config, steps).expect("repeat timeline");
    assert_eq!(timeline, timeline_repeat);

    let report = format!(
        "{}\n\n{}\n\n{}\n",
        render_internal_event_export_markdown(export),
        render_deterministic_chaos_timeline_markdown(chaos_config, &timeline),
        render_runtime_self_protection_evaluation_markdown(&evaluation)
    );
    let report_path = env_path(
        "PHASE03_RESILIENCE_REPORT_PATH",
        "ci-artifacts/phase03-introspection-resilience/phase03-introspection-resilience-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report dir");
    }
    fs::write(&report_path, report).expect("write report");

    let report_contents = fs::read_to_string(&report_path).expect("read report");
    assert!(report_contents.contains("# Phase 03 Internal Event Ring Buffer Export"));
    assert!(report_contents.contains("# Phase 03 Deterministic Chaos Timeline"));
    assert!(report_contents.contains("# Phase 03 Runtime Self-Protection Evaluation"));
}

#[test]
fn internal_event_ring_buffer_is_bounded_and_ordered() {
    let mut ring = InternalEventRingBuffer::new(3).expect("ring");
    for index in 0..5 {
        ring.push(
            InternalEvent::new(
                1_800_000_000 + index,
                "introspection.worker",
                format!("evt_{index}"),
                format!("event {index}"),
                InternalEventSeverity::Info,
                RuntimeHealthState::Healthy,
            )
            .expect("event"),
        );
    }

    assert_eq!(ring.len(), 3);
    assert_eq!(ring.dropped_events(), 2);
    let export = ring
        .export_on_transition(RuntimeHealthState::Degraded)
        .expect("export");
    assert_eq!(export.events.len(), 3);
    assert_eq!(export.events[0].event_code, "evt_2");
    assert_eq!(export.events[2].event_code, "evt_4");
}

#[test]
fn deterministic_chaos_mode_is_seed_reproducible_and_seed_sensitive() {
    let a = DeterministicChaosConfig::new(42, 25, 25, 25, 20, 300, 700).expect("config a");
    let b = DeterministicChaosConfig::new(42, 25, 25, 25, 20, 300, 700).expect("config b");
    let c = DeterministicChaosConfig::new(43, 25, 25, 25, 20, 300, 700).expect("config c");

    let timeline_a = generate_deterministic_chaos_timeline(a, 64).expect("timeline a");
    let timeline_b = generate_deterministic_chaos_timeline(b, 64).expect("timeline b");
    let timeline_c = generate_deterministic_chaos_timeline(c, 64).expect("timeline c");

    assert_eq!(timeline_a, timeline_b);
    assert_ne!(timeline_a, timeline_c);
}

#[test]
fn runtime_self_protection_transitions_to_degraded_then_fatal() {
    let mut controller =
        RuntimeSelfProtectionController::new(RuntimeSelfProtectionThresholds::default())
            .expect("controller");
    let mut ring = InternalEventRingBuffer::new(6).expect("ring");

    let degraded = controller
        .evaluate(
            RuntimePressureSample::new(1_800_000_010, 98, 70, 86, 70, 92, 70, false)
                .expect("sample"),
            &mut ring,
        )
        .expect("degraded evaluation");
    assert_eq!(degraded.next_state, RuntimeHealthState::Degraded);
    assert_eq!(degraded.action, RuntimeSelfProtectionAction::EnterDegraded);
    assert!(degraded.event_export.is_some());

    let fatal = controller
        .evaluate(
            RuntimePressureSample::new(1_800_000_020, 50, 1, 40, 1, 30, 1, true).expect("sample"),
            &mut ring,
        )
        .expect("fatal evaluation");
    assert_eq!(fatal.next_state, RuntimeHealthState::Fatal);
    assert_eq!(fatal.action, RuntimeSelfProtectionAction::EscalateFatal);
    assert!(fatal
        .reasons
        .iter()
        .any(|reason| reason.contains("process safety failure")));
    assert!(fatal
        .event_export
        .as_ref()
        .is_some_and(|export| export.trigger_state == RuntimeHealthState::Fatal));
}

fn env_u8(name: &str, default: u8) -> u8 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(default)
}

fn env_u64(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default)
}

fn env_usize(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}
