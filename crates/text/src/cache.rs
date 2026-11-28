//! A two-generation cache: entries used recently survive, the rest are dropped in bulk.

use std::{collections::HashMap, hash::Hash};

/// Keeps up to `limit` entries in the current generation. When it fills up, it becomes the
/// previous generation and the old previous one is dropped. Reading an entry from the
/// previous generation moves it back to the current one, so entries in use are never lost.
pub(crate) struct GenCache<K, V> {
    current: HashMap<K, V>,
    previous: HashMap<K, V>,
    limit: usize,
}

impl<K: Eq + Hash, V> GenCache<K, V> {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            current: HashMap::new(),
            previous: HashMap::new(),
            limit: limit.max(1),
        }
    }

    pub(crate) fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &V {
        if self.current.contains_key(&key) {
            return &self.current[&key];
        }
        let value = self.previous.remove(&key).unwrap_or_else(make);
        if self.current.len() >= self.limit {
            self.previous = std::mem::take(&mut self.current);
        }
        self.current.entry(key).or_insert(value)
    }

    pub(crate) fn clear(&mut self) {
        self.current.clear();
        self.previous.clear();
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.current.len() + self.previous.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recently_used_entries_survive_a_generation_change() {
        let mut cache = GenCache::new(2);
        let mut made = 0;
        let mut get = |cache: &mut GenCache<&str, usize>, key| {
            *cache.get_or_insert_with(key, || {
                made += 1;
                made
            })
        };
        assert_eq!(get(&mut cache, "a"), 1);
        assert_eq!(get(&mut cache, "b"), 2);
        // Full: "a" and "b" become the previous generation.
        assert_eq!(get(&mut cache, "c"), 3);
        // "a" is found in the previous generation instead of being made again.
        assert_eq!(get(&mut cache, "a"), 1);
        // Full again: "b" was not used and is dropped with the old previous generation.
        assert_eq!(get(&mut cache, "d"), 4);
        assert_eq!(get(&mut cache, "b"), 5);
        assert!(cache.len() <= 4);
        cache.clear();
        assert_eq!(cache.len(), 0);
    }
}
