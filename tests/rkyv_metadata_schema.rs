use grip::transport::metadata::{
    decode_data_plane_header, encode_data_plane_header, DataPlaneHeader, DataPlaneHeaderError,
    DATA_PLANE_HEADER_SCHEMA_VERSION,
};

#[test]
fn metadata_header_round_trip_encodes_and_decodes_current_schema() {
    let header = DataPlaneHeader::new(17, 512).expect("header should be valid");
    let bytes = encode_data_plane_header(&header).expect("encoding should succeed");

    let decoded = decode_data_plane_header(&bytes).expect("decoding should succeed");
    assert_eq!(decoded.schema_version, DATA_PLANE_HEADER_SCHEMA_VERSION);
    assert_eq!(decoded.stream_id, 17);
    assert_eq!(decoded.payload_len, 512);
}

#[test]
fn metadata_header_compatibility_rejects_unsupported_versions() {
    for unsupported_version in [0, DATA_PLANE_HEADER_SCHEMA_VERSION + 1] {
        let header = DataPlaneHeader::with_schema_version(unsupported_version, 9, 64)
            .expect("header fixture should be constructible");
        let bytes = encode_data_plane_header(&header).expect("encoding should succeed");
        let err = decode_data_plane_header(&bytes)
            .expect_err("decode must fail for unsupported schema version");
        assert_eq!(
            err,
            DataPlaneHeaderError::UnsupportedSchemaVersion {
                expected: DATA_PLANE_HEADER_SCHEMA_VERSION,
                actual: unsupported_version,
            }
        );
    }
}

#[test]
fn metadata_header_rejects_invalid_payload() {
    let header = DataPlaneHeader::new(22, 128).expect("header should be valid");
    let mut bytes = encode_data_plane_header(&header).expect("encoding should succeed");
    bytes.truncate(bytes.len() / 2);

    let err = decode_data_plane_header(&bytes)
        .expect_err("truncated payload must fail archive validation");
    assert_eq!(err, DataPlaneHeaderError::InvalidArchive);

    let err = decode_data_plane_header(&[0x11, 0x22, 0x33]).expect_err("garbage payload must fail");
    assert_eq!(err, DataPlaneHeaderError::InvalidArchive);
}

#[test]
fn metadata_header_rejects_payload_length_overflow() {
    let err = DataPlaneHeader::new(3, u32::MAX as usize + 1)
        .expect_err("payload length larger than u32 must be rejected");
    assert_eq!(
        err,
        DataPlaneHeaderError::PayloadLengthOverflow {
            payload_len: u32::MAX as usize + 1,
        }
    );
}
