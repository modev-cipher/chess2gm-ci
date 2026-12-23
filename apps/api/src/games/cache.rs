use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

use crate::games::analysis::PositionEvalResult;

pub const OPENING_CACHE_MAX_PLY: usize = 20;
pub const DEFAULT_OPENING_CACHE_CAPACITY: usize = 4_096;

struct Entry {
    key: (String, String),
    value: PositionEvalResult,
    prev: Option<usize>,
    next: Option<usize>,
}

struct LruInner {
    entries: Vec<Entry>,
    map: HashMap<(String, String), usize>,
    head: Option<usize>,
    tail: Option<usize>,
}

impl LruInner {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            map: HashMap::new(),
            head: None,
            tail: None,
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.map.clear();
        self.head = None;
        self.tail = None;
    }

    fn move_to_head(&mut self, idx: usize) {
        if self.head == Some(idx) {
            return;
        }
        let prev = self.entries[idx].prev;
        let next = self.entries[idx].next;
        if let Some(p) = prev {
            self.entries[p].next = next;
        }
        if let Some(n) = next {
            self.entries[n].prev = prev;
        } else {
            self.tail = prev;
        }

        self.entries[idx].prev = None;
        self.entries[idx].next = self.head;
        if let Some(old_head) = self.head {
            self.entries[old_head].prev = Some(idx);
        } else {
            self.tail = Some(idx);
        }
        self.head = Some(idx);
    }
}

pub struct OpeningEvalCache {
    capacity: usize,
    inner: Mutex<LruInner>,
}

impl OpeningEvalCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            inner: Mutex::new(LruInner::new()),
        }
    }

    fn lock_inner(&self) -> MutexGuard<'_, LruInner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => {
                // Drop any partially mutated links after a panic before unlocking.
                let mut guard = poisoned.into_inner();
                guard.clear();
                self.inner.clear_poison();
                guard
            }
        }
    }

    pub fn get(&self, config_version: &str, position_key: &str) -> Option<PositionEvalResult> {
        if self.capacity == 0 {
            return None;
        }
        let key = (config_version.to_owned(), position_key.to_owned());
        let mut guard = self.lock_inner();
        let idx = *guard.map.get(&key)?;
        guard.move_to_head(idx);
        Some(guard.entries[idx].value.clone())
    }

    pub fn insert(&self, config_version: &str, position_key: &str, value: PositionEvalResult) {
        if self.capacity == 0 {
            return;
        }
        let key = (config_version.to_owned(), position_key.to_owned());
        let mut guard = self.lock_inner();
        if let Some(&idx) = guard.map.get(&key) {
            guard.entries[idx].value = value;
            guard.move_to_head(idx);
            return;
        }

        if guard.entries.len() < self.capacity {
            let idx = guard.entries.len();
            let old_head = guard.head;
            guard.entries.push(Entry {
                key: key.clone(),
                value,
                prev: None,
                next: old_head,
            });
            if let Some(h) = old_head {
                guard.entries[h].prev = Some(idx);
            } else {
                guard.tail = Some(idx);
            }
            guard.head = Some(idx);
            guard.map.insert(key, idx);
            return;
        }

        let Some(tail_idx) = guard.tail else {
            guard.clear();
            guard.entries.push(Entry {
                key: key.clone(),
                value,
                prev: None,
                next: None,
            });
            guard.head = Some(0);
            guard.tail = Some(0);
            guard.map.insert(key, 0);
            return;
        };

        let old_key = std::mem::replace(&mut guard.entries[tail_idx].key, key.clone());
        guard.map.remove(&old_key);
        guard.entries[tail_idx].value = value;
        guard.map.insert(key, tail_idx);
        guard.move_to_head(tail_idx);
    }

    #[cfg(test)]
    fn slab_len(&self) -> usize {
        self.lock_inner().entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(cp: i32) -> PositionEvalResult {
        PositionEvalResult {
            centipawns_white: Some(cp),
            mate_white: None,
            best_uci: Some("e2e4".to_owned()),
        }
    }

    #[test]
    fn capacity_zero_is_noop() {
        let cache = OpeningEvalCache::new(0);
        cache.insert("cfg1", "pos1", eval(10));
        assert!(cache.get("cfg1", "pos1").is_none());
        assert_eq!(cache.slab_len(), 0);
    }

    #[test]
    fn capacity_one_reuses_single_slot_and_evicts_previous() {
        let cache = OpeningEvalCache::new(1);
        cache.insert("cfg1", "p1", eval(1));
        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(1));
        assert_eq!(cache.slab_len(), 1);

        cache.insert("cfg1", "p1", eval(10));
        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(10));
        assert_eq!(cache.slab_len(), 1);

        cache.insert("cfg1", "p2", eval(2));
        assert!(cache.get("cfg1", "p1").is_none());
        assert_eq!(cache.get("cfg1", "p2").unwrap().centipawns_white, Some(2));
        assert_eq!(cache.slab_len(), 1);
    }

    #[test]
    fn capacity_two_promotes_on_hit_and_evicts_lru_tail() {
        let cache = OpeningEvalCache::new(2);
        cache.insert("cfg1", "p1", eval(1));
        cache.insert("cfg1", "p2", eval(2));
        assert_eq!(cache.slab_len(), 2);

        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(1));
        cache.insert("cfg1", "p3", eval(3));

        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(1));
        assert!(cache.get("cfg1", "p2").is_none());
        assert_eq!(cache.get("cfg1", "p3").unwrap().centipawns_white, Some(3));
        assert_eq!(cache.slab_len(), 2);
    }

    #[test]
    fn capacity_three_relinks_middle_node_to_head() {
        let cache = OpeningEvalCache::new(3);
        cache.insert("cfg1", "p1", eval(1));
        cache.insert("cfg1", "p2", eval(2));
        cache.insert("cfg1", "p3", eval(3));
        // Order head->tail: p3, p2, p1. Hit middle node p2 -> p2, p3, p1.
        assert_eq!(cache.get("cfg1", "p2").unwrap().centipawns_white, Some(2));
        cache.insert("cfg1", "p4", eval(4));
        // p1 (tail) evicted; p4, p2, p3 remain.
        assert!(cache.get("cfg1", "p1").is_none());
        assert_eq!(cache.get("cfg1", "p2").unwrap().centipawns_white, Some(2));
        assert_eq!(cache.get("cfg1", "p3").unwrap().centipawns_white, Some(3));
        assert_eq!(cache.get("cfg1", "p4").unwrap().centipawns_white, Some(4));
        assert_eq!(cache.slab_len(), 3);
    }

    #[test]
    fn duplicate_key_insert_updates_in_place_and_promotes_without_evicting_tail() {
        let cache = OpeningEvalCache::new(2);
        cache.insert("cfg1", "p1", eval(1));
        cache.insert("cfg1", "p2", eval(2));

        cache.insert("cfg1", "p1", eval(11));
        assert_eq!(cache.slab_len(), 2);

        assert_eq!(cache.get("cfg1", "p2").unwrap().centipawns_white, Some(2));
        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(11));

        cache.insert("cfg1", "p1", eval(111));
        cache.insert("cfg1", "p3", eval(3));
        assert_eq!(cache.slab_len(), 2);
        assert_eq!(cache.get("cfg1", "p1").unwrap().centipawns_white, Some(111));
        assert!(cache.get("cfg1", "p2").is_none());
        assert_eq!(cache.get("cfg1", "p3").unwrap().centipawns_white, Some(3));
    }

    #[test]
    fn config_version_isolates_identical_position_keys() {
        let cache = OpeningEvalCache::new(2);
        cache.insert("v1", "same-pos", eval(15));
        cache.insert("v2", "same-pos", eval(-40));

        assert_eq!(
            cache.get("v1", "same-pos").unwrap().centipawns_white,
            Some(15)
        );
        assert_eq!(
            cache.get("v2", "same-pos").unwrap().centipawns_white,
            Some(-40)
        );
        assert!(cache.get("v3", "same-pos").is_none());
        assert_eq!(cache.slab_len(), 2);
    }

    #[test]
    fn poisoned_mutex_clears_inner_slab_and_recovers() {
        let cache = std::sync::Arc::new(OpeningEvalCache::new(2));
        cache.insert("cfg1", "p1", eval(5));

        let poisoned_ref = std::sync::Arc::clone(&cache);
        let _ = std::thread::spawn(move || {
            let _guard = poisoned_ref.inner.lock().unwrap();
            panic!("simulate panic while holding cache lock");
        })
        .join();

        assert!(cache.get("cfg1", "p1").is_none());
        assert_eq!(cache.slab_len(), 0);
        cache.insert("cfg1", "p2", eval(9));
        assert_eq!(cache.get("cfg1", "p2").unwrap().centipawns_white, Some(9));
        assert_eq!(cache.slab_len(), 1);
    }
}
