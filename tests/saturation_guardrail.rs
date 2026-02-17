use grip::runtime::saturation::{
    QueueSaturationGuardrail, SaturationGuardrailConfig, SaturationLevel, SaturationSample,
};

#[test]
fn warning_guardrail_triggers_after_thirty_seconds_above_ninety_percent() {
    let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
        .expect("default guardrail config should be valid");

    for second in 1..=30 {
        let level = guardrail
            .record(SaturationSample {
                queue_utilization_pct: 91,
                interval_secs: 1,
            })
            .expect("sample should be valid");
        if second < 30 {
            assert_eq!(level, SaturationLevel::Normal);
        } else {
            assert_eq!(level, SaturationLevel::Warning);
        }
    }
}

#[test]
fn degraded_guardrail_triggers_after_sixty_seconds_above_ninety_five_percent() {
    let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
        .expect("default guardrail config should be valid");

    for second in 1..=60 {
        let level = guardrail
            .record(SaturationSample {
                queue_utilization_pct: 96,
                interval_secs: 1,
            })
            .expect("sample should be valid");
        if second < 60 {
            assert_ne!(level, SaturationLevel::Degraded);
        } else {
            assert_eq!(level, SaturationLevel::Degraded);
        }
    }
}

#[test]
fn exact_ninety_percent_does_not_trigger_warning_signal() {
    let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
        .expect("default guardrail config should be valid");

    for _ in 0..120 {
        let level = guardrail
            .record(SaturationSample {
                queue_utilization_pct: 90,
                interval_secs: 1,
            })
            .expect("sample should be valid");
        assert_eq!(level, SaturationLevel::Normal);
    }
}

#[test]
fn guardrail_recovers_when_pressure_drops() {
    let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
        .expect("default guardrail config should be valid");

    for _ in 0..60 {
        guardrail
            .record(SaturationSample {
                queue_utilization_pct: 96,
                interval_secs: 1,
            })
            .expect("sample should be valid");
    }
    assert_eq!(guardrail.level(), SaturationLevel::Degraded);

    let level = guardrail
        .record(SaturationSample {
            queue_utilization_pct: 50,
            interval_secs: 1,
        })
        .expect("clear sample should be valid");
    assert_eq!(level, SaturationLevel::Normal);
}
