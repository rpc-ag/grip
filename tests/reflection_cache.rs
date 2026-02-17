use grip::introspection::cache::ReflectionCache;
use std::time::{Duration, Instant};

#[test]
fn reflection_cache_rejects_invalid_config() {
    let zero_ttl = ReflectionCache::<String, String>::new(Duration::ZERO, 1)
        .expect_err("zero TTL config should fail");
    assert_eq!(
        zero_ttl,
        grip::introspection::cache::ReflectionCacheError::InvalidConfig {
            reason: "ttl must be >= 1ns"
        }
    );

    let zero_capacity = ReflectionCache::<String, String>::new(Duration::from_millis(1), 0)
        .expect_err("zero capacity config should fail");
    assert_eq!(
        zero_capacity,
        grip::introspection::cache::ReflectionCacheError::InvalidConfig {
            reason: "capacity must be >= 1"
        }
    );
}

#[test]
fn reflection_cache_evicts_in_deterministic_fifo_order_at_capacity() {
    let mut cache = ReflectionCache::new(Duration::from_secs(5), 2).expect("cache config is valid");
    let base = Instant::now();

    cache.insert_at("a".to_string(), "one".to_string(), base);
    cache.insert_at(
        "b".to_string(),
        "two".to_string(),
        base + Duration::from_millis(1),
    );
    cache.insert_at(
        "c".to_string(),
        "three".to_string(),
        base + Duration::from_millis(2),
    );

    assert!(
        cache
            .get_at(&"a".to_string(), base + Duration::from_millis(2))
            .is_none(),
        "oldest key should be evicted first at capacity"
    );
    assert_eq!(
        cache.snapshot_at(base + Duration::from_millis(2)),
        vec![
            ("b".to_string(), "two".to_string()),
            ("c".to_string(), "three".to_string())
        ]
    );
}

#[test]
fn reflection_cache_expires_entries_deterministically_by_ttl_cutoff() {
    let mut cache =
        ReflectionCache::new(Duration::from_millis(10), 3).expect("cache config is valid");
    let base = Instant::now();

    cache.insert_at("x".to_string(), "1".to_string(), base);
    cache.insert_at(
        "y".to_string(),
        "2".to_string(),
        base + Duration::from_millis(3),
    );
    cache.insert_at(
        "z".to_string(),
        "3".to_string(),
        base + Duration::from_millis(6),
    );

    assert_eq!(
        cache.snapshot_at(base + Duration::from_millis(9)),
        vec![
            ("x".to_string(), "1".to_string()),
            ("y".to_string(), "2".to_string()),
            ("z".to_string(), "3".to_string())
        ]
    );

    assert_eq!(
        cache.snapshot_at(base + Duration::from_millis(10)),
        vec![
            ("y".to_string(), "2".to_string()),
            ("z".to_string(), "3".to_string())
        ],
        "entry expiring at exact cutoff should be removed deterministically"
    );

    assert_eq!(
        cache.snapshot_at(base + Duration::from_millis(16)),
        Vec::<(String, String)>::new(),
        "all entries should be expired by deterministic TTL boundaries"
    );
}

#[test]
fn reflection_cache_produces_identical_snapshots_for_repeated_sequences() {
    let base = Instant::now();

    let run_sequence = |start: Instant| {
        let mut cache = ReflectionCache::new(Duration::from_millis(12), 2)
            .expect("cache config should be valid");
        cache.insert_at("k1".to_string(), "v1".to_string(), start);
        cache.insert_at(
            "k2".to_string(),
            "v2".to_string(),
            start + Duration::from_millis(1),
        );
        cache.insert_at(
            "k3".to_string(),
            "v3".to_string(),
            start + Duration::from_millis(2),
        );
        cache.snapshot_at(start + Duration::from_millis(8))
    };

    let first = run_sequence(base);
    let second = run_sequence(base + Duration::from_millis(100));
    assert_eq!(
        first, second,
        "identical operation sequences must yield deterministic cache state"
    );
}
