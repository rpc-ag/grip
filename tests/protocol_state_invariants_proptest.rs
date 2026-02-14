use grip::domain::connection_fsm::{transition, ConnEvent, ConnState, IllegalTransitionError};
use grip::introspection::decode::{decode_frame, DecodeErrorClass, DecodeLimits, EncodedFrame};
use grip::transport::metadata::{
    encode_data_plane_header, DataPlaneHeader, DATA_PLANE_HEADER_SCHEMA_VERSION,
};
use proptest::prelude::*;
use proptest::test_runner::Config as ProptestConfig;

fn conn_event_strategy() -> impl Strategy<Value = ConnEvent> {
    prop_oneof![
        Just(ConnEvent::HandshakeOk),
        Just(ConnEvent::HandshakeErr),
        Just(ConnEvent::BeginDrain),
        Just(ConnEvent::ClosedAck),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        .. ProptestConfig::default()
    })]

    #[test]
    fn decode_roundtrip_preserves_protocol_fields(
        stream_id in any::<u64>(),
        payload in proptest::collection::vec(any::<u8>(), 0..1024),
    ) {
        let header = DataPlaneHeader::new(stream_id, payload.len())
            .expect("payload bounds in strategy should keep header construction valid");
        let metadata = encode_data_plane_header(&header)
            .expect("header encoding should succeed for strategy inputs");

        let decoded = decode_frame(
            EncodedFrame::new(&metadata, &payload),
            DecodeLimits::new(payload.len().saturating_add(8)),
        )
        .expect("valid encoded frame should decode successfully");

        prop_assert_eq!(decoded.schema_version, DATA_PLANE_HEADER_SCHEMA_VERSION);
        prop_assert_eq!(decoded.stream_id, stream_id);
        prop_assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn decode_mismatch_is_classed_as_malformed(
        stream_id in any::<u64>(),
        payload in proptest::collection::vec(any::<u8>(), 0..1024),
        delta in 1usize..32usize,
    ) {
        let declared_len = payload.len().saturating_add(delta);
        let header = DataPlaneHeader::new(stream_id, declared_len)
            .expect("declared payload length should remain in range for property strategy");
        let metadata = encode_data_plane_header(&header)
            .expect("header encoding should succeed for strategy inputs");

        let error = decode_frame(
            EncodedFrame::new(&metadata, &payload),
            DecodeLimits::new(declared_len.saturating_add(8)),
        )
        .expect_err("payload/header mismatch must be rejected");

        prop_assert_eq!(error.class(), DecodeErrorClass::Malformed);
    }

    #[test]
    fn decode_unsupported_schema_is_classed_correctly(
        stream_id in any::<u64>(),
        payload in proptest::collection::vec(any::<u8>(), 0..1024),
        unsupported_version in any::<u16>().prop_filter(
            "schema version must be unsupported",
            |version| *version != DATA_PLANE_HEADER_SCHEMA_VERSION,
        ),
    ) {
        let header = DataPlaneHeader::with_schema_version(unsupported_version, stream_id, payload.len())
            .expect("payload bounds in strategy should keep header construction valid");
        let metadata = encode_data_plane_header(&header)
            .expect("header encoding should succeed for strategy inputs");

        let error = decode_frame(
            EncodedFrame::new(&metadata, &payload),
            DecodeLimits::new(payload.len().saturating_add(8)),
        )
        .expect_err("unsupported schema version must be rejected");

        prop_assert_eq!(error.class(), DecodeErrorClass::UnsupportedVersion);
    }

    #[test]
    fn connection_state_machine_keeps_closed_state_terminal(
        events in proptest::collection::vec(conn_event_strategy(), 0..128),
    ) {
        let mut state = ConnState::Init;
        let mut reached_closed = false;

        for event in events {
            let result = transition(state, event);
            if reached_closed {
                prop_assert_eq!(
                    result,
                    Err(IllegalTransitionError {
                        from: ConnState::Closed,
                        event
                    }),
                    "closed state must reject all further events"
                );
                state = ConnState::Closed;
                continue;
            }

            match result {
                Ok(next) => {
                    state = next;
                    if state == ConnState::Closed {
                        reached_closed = true;
                    }
                }
                Err(err) => {
                    prop_assert_eq!(err.from, state);
                }
            }
        }
    }
}
