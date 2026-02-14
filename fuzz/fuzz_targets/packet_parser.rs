#![no_main]

use grip::introspection::decode::{decode_frame, DecodeLimits, EncodedFrame};
use grip::transport::metadata::decode_data_plane_header;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.is_empty() {
        return;
    }

    let split_index = (data[0] as usize) % data.len();
    let metadata = &data[..split_index];
    let payload = &data[split_index..];

    let _ = decode_data_plane_header(metadata);
    let _ = decode_frame(
        EncodedFrame::new(metadata, payload),
        DecodeLimits::new(64 * 1024),
    );
});
