use bolero::check;
use grip::introspection::decode::{decode_frame, DecodeErrorClass, DecodeLimits, EncodedFrame};
use grip::transport::metadata::{
    decode_data_plane_header, encode_data_plane_header, DataPlaneHeader,
    DATA_PLANE_HEADER_SCHEMA_VERSION,
};

fn main() {
    check!().with_type::<Vec<u8>>().for_each(|input| {
        if input.len() < 9 {
            return;
        }

        let stream_id = u64::from_le_bytes(input[0..8].try_into().expect("slice length is fixed"));
        let payload = &input[8..];

        let Ok(header) = DataPlaneHeader::new(stream_id, payload.len()) else {
            return;
        };
        let Ok(metadata) = encode_data_plane_header(&header) else {
            return;
        };

        let decoded_header = decode_data_plane_header(&metadata)
            .expect("encoded header should always decode with supported schema");
        assert_eq!(decoded_header, header);

        let decoded = decode_frame(
            EncodedFrame::new(&metadata, payload),
            DecodeLimits::new(payload.len().saturating_add(1)),
        )
        .expect("frame should decode when metadata and payload lengths match");
        assert_eq!(decoded.stream_id, stream_id);
        assert_eq!(decoded.payload, payload);

        if let Some(malformed_len) = payload.len().checked_add(1) {
            let Ok(malformed_header) = DataPlaneHeader::new(stream_id, malformed_len) else {
                return;
            };
            let Ok(malformed_metadata) = encode_data_plane_header(&malformed_header) else {
                return;
            };
            let malformed = decode_frame(
                EncodedFrame::new(&malformed_metadata, payload),
                DecodeLimits::new(malformed_len.saturating_add(1)),
            )
            .expect_err("mismatched payload size should produce malformed classification");
            assert_eq!(malformed.class(), DecodeErrorClass::Malformed);
        }

        let unsupported_schema = if DATA_PLANE_HEADER_SCHEMA_VERSION == u16::MAX {
            0
        } else {
            DATA_PLANE_HEADER_SCHEMA_VERSION + 1
        };

        let Ok(unsupported_header) =
            DataPlaneHeader::with_schema_version(unsupported_schema, stream_id, payload.len())
        else {
            return;
        };
        let Ok(unsupported_metadata) = encode_data_plane_header(&unsupported_header) else {
            return;
        };
        let unsupported = decode_frame(
            EncodedFrame::new(&unsupported_metadata, payload),
            DecodeLimits::new(payload.len().saturating_add(1)),
        )
        .expect_err("unsupported schema should fail decode classification");
        assert_eq!(unsupported.class(), DecodeErrorClass::UnsupportedVersion);
    });
}
