#![no_main]

use grip::introspection::decode::{decode_frame, DecodeLimits, EncodedFrame};
use grip::transport::metadata::decode_data_plane_header;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(header) = decode_data_plane_header(data) {
        let bounded_payload_len = usize::try_from(header.payload_len).unwrap_or(0).min(4096);
        let payload = vec![0u8; bounded_payload_len];
        let _ = decode_frame(
            EncodedFrame::new(data, &payload),
            DecodeLimits::new(4096),
        );
    } else {
        let _ = decode_data_plane_header(data);
    }
});
