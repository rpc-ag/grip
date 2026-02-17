use grip::transport::metadata::{
    decode_data_plane_header, encode_data_plane_header, DataPlaneHeader, DataPlaneHeaderError,
    DATA_PLANE_HEADER_SCHEMA_VERSION,
};

#[test]
fn data_plane_version_migration_matrix_accepts_only_current_schema() {
    let current = DATA_PLANE_HEADER_SCHEMA_VERSION;
    let compatibility_matrix = [current.saturating_sub(1), current, current + 1, current + 2];

    for version in compatibility_matrix {
        let header = DataPlaneHeader::with_schema_version(version, 77, 256)
            .expect("header fixture should be constructible");
        let bytes = encode_data_plane_header(&header).expect("encoding should succeed");

        if version == current {
            let decoded = decode_data_plane_header(&bytes)
                .expect("current schema version should decode successfully");
            assert_eq!(decoded.schema_version, current);
            assert_eq!(decoded.stream_id, 77);
            assert_eq!(decoded.payload_len, 256);
        } else {
            let err = decode_data_plane_header(&bytes)
                .expect_err("non-current schema version should be rejected");
            assert_eq!(
                err,
                DataPlaneHeaderError::UnsupportedSchemaVersion {
                    expected: current,
                    actual: version,
                }
            );
        }
    }
}

#[test]
fn unsupported_schema_rejection_is_deterministic_across_retries() {
    let unsupported_version = DATA_PLANE_HEADER_SCHEMA_VERSION + 1;
    let header = DataPlaneHeader::with_schema_version(unsupported_version, 9, 64)
        .expect("header fixture should be constructible");
    let bytes = encode_data_plane_header(&header).expect("encoding should succeed");

    for _ in 0..3 {
        let err = decode_data_plane_header(&bytes)
            .expect_err("unsupported schema version should always reject deterministically");
        assert_eq!(
            err,
            DataPlaneHeaderError::UnsupportedSchemaVersion {
                expected: DATA_PLANE_HEADER_SCHEMA_VERSION,
                actual: unsupported_version,
            }
        );
    }
}
