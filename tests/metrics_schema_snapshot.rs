use grip::introspection::decode::{decode_frame, DecodeLimits, EncodedFrame};
use grip::metrics::runtime_metrics;
use grip::metrics::schema::METRIC_DESCRIPTORS;
use grip::transport::metadata::{encode_data_plane_header, DataPlaneHeader};

#[test]
fn metrics_schema_snapshot_matches_centralized_descriptor_contract() {
    let rendered = runtime_metrics().render_prometheus();
    let normalized = normalize_metric_values(&rendered);

    let mut expected_lines = Vec::with_capacity(METRIC_DESCRIPTORS.len() * 3);
    for descriptor in METRIC_DESCRIPTORS {
        expected_lines.push(format!("# HELP {} {}", descriptor.name, descriptor.help));
        expected_lines.push(format!(
            "# TYPE {} {}",
            descriptor.name,
            descriptor.metric_type.as_prometheus_type()
        ));
        expected_lines.push(format!("{} <value>", descriptor.name));
    }
    let expected = expected_lines.join("\n");

    assert_eq!(
        normalized.trim(),
        expected.trim(),
        "metrics output schema should match centralized descriptor ordering and help/type text"
    );
}

#[test]
fn metrics_emitters_record_decode_success_and_classed_errors() {
    let before = runtime_metrics().render_prometheus();
    let before_success = metric_value(&before, "grip_decode_success_total");
    let before_malformed = metric_value(&before, "grip_decode_error_malformed_total");
    let before_unsupported = metric_value(&before, "grip_decode_error_unsupported_version_total");
    let before_limit = metric_value(&before, "grip_decode_error_limit_exceeded_total");
    let before_internal = metric_value(&before, "grip_decode_error_internal_total");

    let success_payload = b"snapshot-success".to_vec();
    let success_header =
        DataPlaneHeader::new(31, success_payload.len()).expect("success header should be valid");
    let success_metadata = encode_data_plane_header(&success_header).expect("header should encode");
    let _ = decode_frame(
        EncodedFrame::new(&success_metadata, &success_payload),
        DecodeLimits::new(1024),
    )
    .expect("decode success fixture should pass");

    let malformed_payload = b"abc".to_vec();
    let malformed_header = DataPlaneHeader::new(32, malformed_payload.len() + 1)
        .expect("malformed header fixture should be valid");
    let malformed_metadata =
        encode_data_plane_header(&malformed_header).expect("header should encode");
    let _ = decode_frame(
        EncodedFrame::new(&malformed_metadata, &malformed_payload),
        DecodeLimits::new(1024),
    )
    .expect_err("mismatched payload length should be malformed");

    let unsupported_payload = b"unsupported-version".to_vec();
    let unsupported_header =
        DataPlaneHeader::with_schema_version(99, 33, unsupported_payload.len())
            .expect("unsupported-version fixture should be valid");
    let unsupported_metadata =
        encode_data_plane_header(&unsupported_header).expect("header should encode");
    let _ = decode_frame(
        EncodedFrame::new(&unsupported_metadata, &unsupported_payload),
        DecodeLimits::new(1024),
    )
    .expect_err("unsupported version should fail");

    let oversized_payload = vec![0xCC; 48];
    let oversized_header = DataPlaneHeader::new(34, oversized_payload.len())
        .expect("oversized header should be valid");
    let oversized_metadata =
        encode_data_plane_header(&oversized_header).expect("header should encode");
    let _ = decode_frame(
        EncodedFrame::new(&oversized_metadata, &oversized_payload),
        DecodeLimits::new(8),
    )
    .expect_err("oversized payload should fail");

    let internal_payload = b"internal-error".to_vec();
    let internal_header =
        DataPlaneHeader::new(35, internal_payload.len()).expect("internal fixture should be valid");
    let internal_metadata =
        encode_data_plane_header(&internal_header).expect("header should encode");
    let _ = decode_frame(
        EncodedFrame::new(&internal_metadata, &internal_payload),
        DecodeLimits::new(0),
    )
    .expect_err("zero decode limit should produce internal classification");

    let after = runtime_metrics().render_prometheus();
    assert!(
        metric_value(&after, "grip_decode_success_total") > before_success,
        "decode success metric must increase on successful decode"
    );
    assert!(
        metric_value(&after, "grip_decode_error_malformed_total") > before_malformed,
        "malformed decode metric must increase on malformed error"
    );
    assert!(
        metric_value(&after, "grip_decode_error_unsupported_version_total") > before_unsupported,
        "unsupported-version decode metric must increase on schema mismatch"
    );
    assert!(
        metric_value(&after, "grip_decode_error_limit_exceeded_total") > before_limit,
        "limit-exceeded decode metric must increase on oversized payload"
    );
    assert!(
        metric_value(&after, "grip_decode_error_internal_total") > before_internal,
        "internal decode metric must increase on internal decode guard failure"
    );
}

fn metric_value(metrics: &str, metric_name: &str) -> u64 {
    metrics
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(name), Some(value)) if name == metric_name => value.parse::<u64>().ok(),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("metric value for {metric_name} should be present"))
}

fn normalize_metric_values(rendered: &str) -> String {
    rendered
        .lines()
        .map(|line| {
            if line.starts_with("# ") || line.starts_with("#HELP") || line.starts_with("#TYPE") {
                return line.to_string();
            }

            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next(), parts.next()) {
                (Some(name), Some(_value), None) => format!("{name} <value>"),
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
