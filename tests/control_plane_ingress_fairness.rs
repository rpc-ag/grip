use grip::runtime::ingress::{
    ControlPlaneIngressConfig, ControlPlaneIngressError, ControlPlaneIngressLimiter,
};

#[test]
fn ingress_limiter_enforces_per_session_queue_quota() {
    let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
        max_per_session_queue: 2,
        token_burst: 8,
        token_refill_per_sec: 8,
    })
    .expect("config should be valid");

    let p1 = limiter.admit(7, 0).expect("first permit should pass");
    let _p2 = limiter.admit(7, 0).expect("second permit should pass");
    let err = limiter
        .admit(7, 0)
        .expect_err("third permit should exceed queue quota");
    assert_eq!(
        err,
        ControlPlaneIngressError::SessionQueueQuotaExceeded {
            session_id: 7,
            capacity: 2
        }
    );

    limiter.complete(p1);
    limiter
        .admit(7, 0)
        .expect("permit should pass after completion frees queue slot");
}

#[test]
fn ingress_limiter_refills_tokens_by_session() {
    let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
        max_per_session_queue: 8,
        token_burst: 2,
        token_refill_per_sec: 2,
    })
    .expect("config should be valid");

    let p1 = limiter.admit(11, 0).expect("first permit should pass");
    let p2 = limiter.admit(11, 0).expect("second permit should pass");
    limiter.complete(p1);
    limiter.complete(p2);

    let err = limiter
        .admit(11, 0)
        .expect_err("permit should be rate limited after burst is exhausted");
    assert_eq!(
        err,
        ControlPlaneIngressError::SessionRateLimited { session_id: 11 }
    );

    limiter
        .admit(11, 500)
        .expect("500ms at 2 tokens/s should refill one token");
    let err = limiter
        .admit(11, 500)
        .expect_err("same timestamp should not refill additional token");
    assert_eq!(
        err,
        ControlPlaneIngressError::SessionRateLimited { session_id: 11 }
    );
}

#[test]
fn ingress_tokens_and_queues_are_scoped_per_session() {
    let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
        max_per_session_queue: 1,
        token_burst: 1,
        token_refill_per_sec: 1,
    })
    .expect("config should be valid");

    let permit_a = limiter.admit(1, 0).expect("session 1 first permit");
    let permit_b = limiter.admit(2, 0).expect("session 2 first permit");

    let quota_err = limiter
        .admit(1, 0)
        .expect_err("session 1 should hit queue quota");
    assert_eq!(
        quota_err,
        ControlPlaneIngressError::SessionQueueQuotaExceeded {
            session_id: 1,
            capacity: 1
        }
    );

    limiter.complete(permit_a);
    limiter.complete(permit_b);

    let rate_err = limiter
        .admit(1, 0)
        .expect_err("session 1 still has no tokens at same timestamp");
    assert_eq!(
        rate_err,
        ControlPlaneIngressError::SessionRateLimited { session_id: 1 }
    );

    limiter
        .admit(2, 1_000)
        .expect("session 2 should refill independently");
}
