use grip::transport::metadata::{
    decode_data_plane_header, encode_data_plane_header, DataPlaneHeader, DataPlaneHeaderError,
    DATA_PLANE_HEADER_SCHEMA_VERSION,
};

fn deterministic_bytes(seed: u64, len: usize) -> Vec<u8> {
    let mut state = seed;
    let mut bytes = Vec::with_capacity(len);
    for _ in 0..len {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        bytes.push((state >> 32) as u8);
    }
    bytes
}

fn malformed_archive_corpus() -> Vec<Vec<u8>> {
    let canonical = encode_data_plane_header(
        &DataPlaneHeader::new(42, 512).expect("canonical fixture should be valid"),
    )
    .expect("canonical archive should encode");

    let mut corpus = Vec::new();
    corpus.push(Vec::new());

    // Truncation corpus from a canonical valid archive.
    for len in 1..canonical.len() {
        corpus.push(canonical[..len].to_vec());
    }

    // Deterministic short random-like payloads that remain below archived struct size.
    for len in 1..=13 {
        corpus.push(deterministic_bytes(0xD00D_F00D ^ len as u64, len));
    }

    // Well-formed but unsupported schema versions must still reject deterministically.
    for version in [0, DATA_PLANE_HEADER_SCHEMA_VERSION + 1, u16::MAX] {
        let unsupported = DataPlaneHeader::with_schema_version(version, 7, 128)
            .expect("unsupported schema fixture should encode");
        corpus.push(
            encode_data_plane_header(&unsupported)
                .expect("unsupported schema fixture archive should encode"),
        );
    }

    corpus
}

#[test]
fn metadata_header_malformed_corpus_rejects_deterministically_without_panic() {
    let corpus = malformed_archive_corpus();
    assert!(
        corpus.len() >= 20,
        "expected non-trivial malformed corpus size"
    );

    let mut saw_invalid_archive = false;
    let mut saw_unsupported_schema = false;

    for (index, payload) in corpus.iter().enumerate() {
        let first = std::panic::catch_unwind(|| decode_data_plane_header(payload));
        assert!(
            first.is_ok(),
            "decode panicked for corpus entry index={index}, len={}",
            payload.len()
        );

        let first_error = first
            .expect("panic state already checked")
            .expect_err("malformed corpus entry unexpectedly decoded");

        let second = std::panic::catch_unwind(|| decode_data_plane_header(payload));
        assert!(
            second.is_ok(),
            "second decode panicked for corpus entry index={index}, len={}",
            payload.len()
        );
        let second_error = second
            .expect("panic state already checked")
            .expect_err("malformed corpus entry unexpectedly decoded on second pass");

        assert_eq!(
            first_error,
            second_error,
            "error classification drift for corpus entry index={index}, len={}",
            payload.len()
        );

        match first_error {
            DataPlaneHeaderError::InvalidArchive => saw_invalid_archive = true,
            DataPlaneHeaderError::UnsupportedSchemaVersion { .. } => saw_unsupported_schema = true,
            other => panic!("unexpected error class from malformed corpus: {other:?}"),
        }
    }

    assert!(
        saw_invalid_archive,
        "malformed corpus should include InvalidArchive cases"
    );
    assert!(
        saw_unsupported_schema,
        "malformed corpus should include UnsupportedSchemaVersion cases"
    );
}
