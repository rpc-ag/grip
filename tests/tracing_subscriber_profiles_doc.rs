use std::fs;

#[test]
fn tracing_subscriber_profiles_doc_covers_format_and_console_layers() {
    let doc = fs::read_to_string("docs/tracing-subscriber-profiles.md")
        .expect("tracing subscriber profile doc should exist");

    assert!(doc.contains("# Tracing Subscriber Profile Stack (Phase 03)"));
    assert!(doc.contains("production"));
    assert!(doc.contains("fmt_json"));
    assert!(doc.contains("fmt_pretty"));
    assert!(doc.contains("GRIP_ENABLE_TOKIO_CONSOLE=1"));
    assert!(doc.contains("127.0.0.1:6669"));
    assert!(doc.contains("`debug` profile enables `console_subscriber` automatically"));
    assert!(doc.contains("Structured event fields and redaction"));
    assert!(doc.contains("request_id"));
    assert!(doc.contains("session_id"));
    assert!(doc.contains("stream_id"));
    assert!(doc.contains("peer"));
    assert!(doc.contains("parent_id"));
    assert!(doc.contains("StructuredLogContext::try_new"));
    assert!(doc.contains("emit_structured_log_event"));
    assert!(doc.contains("[REDACTED]"));
    assert!(doc.contains("production_profile_uses_json_layers_without_console_by_default"));
    assert!(doc.contains("explicit_console_opt_in_enables_console_layer_for_non_debug_profiles"));
    assert!(doc.contains("production_profile_formats_logs_as_json_output"));
    assert!(
        doc.contains(
            "production_profile_structured_event_contains_correlation_fields_and_redacted_sensitive_value"
        )
    );
    assert!(doc.contains("debug_profile_exposes_default_console_endpoint"));
}
