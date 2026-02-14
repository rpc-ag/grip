use grip::introspection::decode::{decode_frame, DecodeErrorClass, DecodeLimits, EncodedFrame};
use grip::transport::metadata::{encode_data_plane_header, DataPlaneHeader};

#[test]
fn typed_decode_pipeline_decodes_valid_frame() {
    let payload = b"frame-payload".to_vec();
    let header = DataPlaneHeader::new(41, payload.len()).expect("header fixture should be valid");
    let metadata = encode_data_plane_header(&header).expect("header encoding should succeed");

    let decoded = decode_frame(
        EncodedFrame::new(&metadata, &payload),
        DecodeLimits::new(256),
    )
    .expect("valid frame should decode");

    assert_eq!(decoded.schema_version, header.schema_version);
    assert_eq!(decoded.stream_id, 41);
    assert_eq!(decoded.payload, payload);
}

#[test]
fn typed_decode_pipeline_classifies_malformed_frames() {
    let payload = b"abc".to_vec();
    let header =
        DataPlaneHeader::new(9, payload.len() + 1).expect("header fixture should be constructible");
    let metadata = encode_data_plane_header(&header).expect("header encoding should succeed");

    let err = decode_frame(
        EncodedFrame::new(&metadata, &payload),
        DecodeLimits::new(256),
    )
    .expect_err("mismatched payload length must fail decode");

    assert_eq!(err.class(), DecodeErrorClass::Malformed);
    assert!(
        err.message().contains("payload length mismatch"),
        "malformed class should preserve mismatch context"
    );
}

#[test]
fn typed_decode_pipeline_classifies_oversized_frames() {
    let payload = vec![0x44; 32];
    let header = DataPlaneHeader::new(77, payload.len()).expect("header fixture should be valid");
    let metadata = encode_data_plane_header(&header).expect("header encoding should succeed");

    let err = decode_frame(
        EncodedFrame::new(&metadata, &payload),
        DecodeLimits::new(16),
    )
    .expect_err("oversized payload must fail decode");

    assert_eq!(err.class(), DecodeErrorClass::LimitExceeded);
    assert!(
        err.message().contains("decode limit"),
        "limit class should preserve configured budget context"
    );
}
