# Phase 04 Prolonged Adversarial Gate Report

## Observations

- campaign_duration_hours=`8`
- failure_injection_runs=`400`
- failure_injection_pass_rate_bps=`9950`
- chaos_suite_passed=`true`
- chaos_failed_scenarios=`0`
- control_plane_p99_latency_ms=`620`
- unauthorized_bypass_count=`0`
- sandbox_escape_count=`0`
- runtime_panic_count=`0`

## Thresholds

- min_campaign_duration_hours=`6`
- min_failure_injection_runs=`200`
- min_failure_injection_pass_rate_bps=`9900`
- max_control_plane_p99_latency_ms=`750`

## Decision

- overall result: **pass**
