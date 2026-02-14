use std::fs;

#[test]
fn phase03_parser_fuzz_runner_has_nightly_targets_and_artifact_prefixes() {
    let script = fs::read_to_string("scripts/phase03-nightly-parser-fuzz.sh")
        .expect("phase03 parser fuzz runner script should exist");

    assert!(script.contains("TOOLCHAIN"));
    assert!(script.contains("cargo \"+${TOOLCHAIN}\" fuzz run \"${target}\""));
    assert!(script.contains("packet_parser"));
    assert!(script.contains("archived_payload_access"));
    assert!(script.contains("-max_total_time=\"${FUZZ_TIME_SECONDS}\""));
    assert!(script.contains("-artifact_prefix=\"${ARTIFACT_ROOT}/${target}/\""));
    assert!(script.contains("DRY_RUN"));
}
