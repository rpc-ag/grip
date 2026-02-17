use grip::runtime::fairness::{FairQueue, FairQueueError, SessionKey};

#[test]
fn noisy_session_cannot_starve_other_sessions_under_round_robin() {
    let noisy = SessionKey::new(1).expect("noisy session id");
    let quiet_a = SessionKey::new(2).expect("quiet_a session id");
    let quiet_b = SessionKey::new(3).expect("quiet_b session id");

    let mut queue = FairQueue::new(128).expect("queue should be valid");
    for item in 0..32 {
        queue
            .enqueue(noisy, item)
            .expect("noisy enqueue should fit");
    }
    queue
        .enqueue(quiet_a, 10_000)
        .expect("quiet_a enqueue should fit");
    queue
        .enqueue(quiet_b, 20_000)
        .expect("quiet_b enqueue should fit");

    let first = queue.dequeue().expect("first dequeue").0;
    let second = queue.dequeue().expect("second dequeue").0;
    let third = queue.dequeue().expect("third dequeue").0;

    assert_eq!(first, noisy);
    assert_eq!(second, quiet_a);
    assert_eq!(third, quiet_b);
}

#[test]
fn fairness_queue_preserves_global_progress_for_all_active_sessions() {
    let noisy = SessionKey::new(10).expect("noisy session id");
    let quiet = SessionKey::new(20).expect("quiet session id");
    let mut queue = FairQueue::new(256).expect("queue should be valid");

    for round in 0..50 {
        queue
            .enqueue(noisy, round)
            .expect("noisy enqueue should fit");
        if round < 10 {
            queue
                .enqueue(quiet, 1_000 + round)
                .expect("quiet enqueue should fit");
        }
    }

    let mut quiet_seen = 0usize;
    for _ in 0..20 {
        let (session, _value) = queue.dequeue().expect("item should be available");
        if session == quiet {
            quiet_seen += 1;
        }
    }

    assert!(
        quiet_seen >= 10,
        "quiet session should drain promptly despite noisy peer; observed {quiet_seen} quiet items in first 20 dequeues"
    );
}

#[test]
fn fairness_queue_rejects_per_session_overflow() {
    let session = SessionKey::new(42).expect("session id");
    let mut queue = FairQueue::new(2).expect("queue should be valid");

    queue.enqueue(session, 1).expect("first enqueue");
    queue.enqueue(session, 2).expect("second enqueue");
    let err = queue
        .enqueue(session, 3)
        .expect_err("third enqueue should exceed per-session cap");

    assert_eq!(
        err,
        FairQueueError::SessionQueueFull {
            session_id: 42,
            capacity: 2,
        }
    );
}
