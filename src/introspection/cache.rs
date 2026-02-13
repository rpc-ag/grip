use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReflectionCacheConfig {
    pub ttl: Duration,
    pub capacity: usize,
}

impl ReflectionCacheConfig {
    pub fn new(ttl: Duration, capacity: usize) -> Result<Self, ReflectionCacheError> {
        if ttl.is_zero() {
            return Err(ReflectionCacheError::InvalidConfig {
                reason: "ttl must be >= 1ns",
            });
        }
        if capacity == 0 {
            return Err(ReflectionCacheError::InvalidConfig {
                reason: "capacity must be >= 1",
            });
        }
        Ok(Self { ttl, capacity })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReflectionCacheError {
    InvalidConfig { reason: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectionCache<K, V>
where
    K: Eq + Hash + Clone,
{
    config: ReflectionCacheConfig,
    entries: HashMap<K, CacheEntry<V>>,
    order: VecDeque<K>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CacheEntry<V> {
    value: V,
    expires_at: Instant,
}

impl<K, V> ReflectionCache<K, V>
where
    K: Eq + Hash + Clone,
{
    pub fn with_config(config: ReflectionCacheConfig) -> Self {
        Self {
            config,
            entries: HashMap::with_capacity(config.capacity),
            order: VecDeque::with_capacity(config.capacity),
        }
    }

    pub fn new(ttl: Duration, capacity: usize) -> Result<Self, ReflectionCacheError> {
        let config = ReflectionCacheConfig::new(ttl, capacity)?;
        Ok(Self::with_config(config))
    }

    pub fn config(&self) -> ReflectionCacheConfig {
        self.config
    }

    pub fn insert_at(&mut self, key: K, value: V, now: Instant) {
        self.sweep_expired_at(now);

        if let Some(position) = self.order.iter().position(|existing| existing == &key) {
            self.order.remove(position);
        }

        self.order.push_back(key.clone());
        self.entries.insert(
            key,
            CacheEntry {
                value,
                expires_at: now + self.config.ttl,
            },
        );

        self.evict_over_capacity();
    }

    pub fn get_at(&mut self, key: &K, now: Instant) -> Option<&V> {
        self.sweep_expired_at(now);
        self.entries.get(key).map(|entry| &entry.value)
    }

    pub fn len_at(&mut self, now: Instant) -> usize {
        self.sweep_expired_at(now);
        self.entries.len()
    }

    pub fn is_empty_at(&mut self, now: Instant) -> bool {
        self.len_at(now) == 0
    }

    pub fn sweep_expired_at(&mut self, now: Instant) {
        let expired_keys: Vec<K> = self
            .order
            .iter()
            .filter_map(|key| {
                self.entries
                    .get(key)
                    .filter(|entry| entry.expires_at <= now)
                    .map(|_| key.clone())
            })
            .collect();

        for key in expired_keys {
            self.entries.remove(&key);
        }

        self.order.retain(|key| self.entries.contains_key(key));
    }

    pub fn snapshot_at(&mut self, now: Instant) -> Vec<(K, V)>
    where
        K: Clone,
        V: Clone,
    {
        self.sweep_expired_at(now);
        self.order
            .iter()
            .filter_map(|key| {
                self.entries
                    .get(key)
                    .map(|entry| (key.clone(), entry.value.clone()))
            })
            .collect()
    }

    fn evict_over_capacity(&mut self) {
        while self.entries.len() > self.config.capacity {
            let Some(evicted_key) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&evicted_key);
        }
    }
}
