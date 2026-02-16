use grip::domain::control_plane_idempotency::{
    ControlPlaneIdempotencyError, ControlPlaneIdempotencyStore, ControlPlaneResponse,
    IdempotencyResolution, IDEMPOTENCY_PAYLOAD_CONFLICT_STATUS,
};
use grip::domain::id::RequestId;
use std::time::{Duration, SystemTime};

#[test]
fn idempotency_replays_prior_result_for_same_key_and_same_payload() {
    let mut store = ControlPlaneIdempotencyStore::default();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(100_000);
    let request_a = RequestId::try_from(11_u64).expect("request id");
    let request_b = RequestId::try_from(12_u64).expect("request id");
    let mut execution_count = 0_u32;

    let first = store
        .execute_mutation(
            request_a,
            "idem-abc",
            "route:/api/v1/tunnels;verb:create",
            now,
            || {
                execution_count += 1;
                ControlPlaneResponse::new(201, "created").expect("response")
            },
        )
        .expect("first request should execute");

    let second = store
        .execute_mutation(
            request_b,
            "idem-abc",
            "route:/api/v1/tunnels;verb:create",
            now + Duration::from_secs(60),
            || {
                execution_count += 1;
                ControlPlaneResponse::new(202, "should-not-run").expect("response")
            },
        )
        .expect("second request should replay");

    assert_eq!(execution_count, 1, "replayed requests must skip execution");
    assert!(matches!(
        first,
        IdempotencyResolution::Executed {
            request_id,
            response
        } if request_id == request_a && response.status_code == 201
    ));
    assert!(matches!(
        second,
        IdempotencyResolution::Replayed {
            request_id,
            original_request_id,
            response
        } if request_id == request_b
            && original_request_id == request_a
            && response.status_code == 201
            && response.body == "created"
    ));
}

#[test]
fn idempotency_rejects_payload_mismatch_with_409_conflict() {
    let mut store = ControlPlaneIdempotencyStore::default();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(200_000);
    let request_a = RequestId::try_from(21_u64).expect("request id");
    let request_b = RequestId::try_from(22_u64).expect("request id");

    store
        .execute_mutation(request_a, "idem-xyz", "payload=alpha", now, || {
            ControlPlaneResponse::new(200, "ok").expect("response")
        })
        .expect("first request should execute");

    let conflict = store.execute_mutation(
        request_b,
        "idem-xyz",
        "payload=beta",
        now + Duration::from_secs(30),
        || ControlPlaneResponse::new(200, "should-not-run").expect("response"),
    );

    assert!(matches!(
        conflict,
        Err(ControlPlaneIdempotencyError::PayloadMismatchConflict {
            existing_request_id,
            conflict_status,
            ..
        }) if existing_request_id == request_a
            && conflict_status == IDEMPOTENCY_PAYLOAD_CONFLICT_STATUS
    ));

    let error = conflict.expect_err("payload mismatch must return conflict");
    assert_eq!(
        error.http_status_code(),
        Some(IDEMPOTENCY_PAYLOAD_CONFLICT_STATUS)
    );
}

#[test]
fn idempotency_allows_reexecution_after_dedup_window_expiry() {
    let mut store = ControlPlaneIdempotencyStore::new(Duration::from_secs(10))
        .expect("dedup window should initialize");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(300_000);
    let request_a = RequestId::try_from(31_u64).expect("request id");
    let request_b = RequestId::try_from(32_u64).expect("request id");
    let mut execution_count = 0_u32;

    let first = store
        .execute_mutation(request_a, "idem-window", "payload=stable", now, || {
            execution_count += 1;
            ControlPlaneResponse::new(200, "first").expect("response")
        })
        .expect("first request should execute");

    let second = store
        .execute_mutation(
            request_b,
            "idem-window",
            "payload=stable",
            now + Duration::from_secs(11),
            || {
                execution_count += 1;
                ControlPlaneResponse::new(200, "second").expect("response")
            },
        )
        .expect("request should execute after dedup expiry");

    assert_eq!(execution_count, 2);
    assert_eq!(store.active_entry_count(), 1);
    assert!(matches!(
        first,
        IdempotencyResolution::Executed { request_id, .. } if request_id == request_a
    ));
    assert!(matches!(
        second,
        IdempotencyResolution::Executed { request_id, response }
            if request_id == request_b && response.body == "second"
    ));
}

#[test]
fn idempotency_validates_window_key_and_payload_inputs() {
    assert!(matches!(
        ControlPlaneIdempotencyStore::new(Duration::ZERO),
        Err(ControlPlaneIdempotencyError::InvalidDedupWindow)
    ));

    let mut store = ControlPlaneIdempotencyStore::default();
    assert_eq!(store.dedup_window(), Duration::from_secs(24 * 60 * 60));
    let request_id = RequestId::try_from(41_u64).expect("request id");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(400_000);

    let missing_key = store.execute_mutation(request_id, "   ", "payload=ok", now, || {
        ControlPlaneResponse::new(200, "ok").expect("response")
    });
    assert!(matches!(
        missing_key,
        Err(ControlPlaneIdempotencyError::InvalidIdempotencyKey)
    ));

    let missing_payload = store.execute_mutation(request_id, "idem-blank", "   ", now, || {
        ControlPlaneResponse::new(200, "ok").expect("response")
    });
    assert!(matches!(
        missing_payload,
        Err(ControlPlaneIdempotencyError::InvalidNormalizedPayload)
    ));

    assert!(matches!(
        ControlPlaneResponse::new(99, "bad-status"),
        Err(ControlPlaneIdempotencyError::InvalidStatusCode { status_code: 99 })
    ));
}
