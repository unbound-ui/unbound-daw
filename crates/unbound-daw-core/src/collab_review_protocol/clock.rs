use std::collections::BTreeMap;

use super::types::{CausalStamp, VectorClock};

impl CausalStamp {
    pub fn new(lamport: u64, peer_id: impl Into<String>) -> Self {
        Self {
            lamport,
            peer_id: peer_id.into(),
        }
    }
}

impl Default for VectorClock {
    fn default() -> Self {
        Self::new()
    }
}

impl VectorClock {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, peer_id: &str) -> u64 {
        self.entries.get(peer_id).copied().unwrap_or(0)
    }

    pub fn tick(&mut self, peer_id: &str) -> u64 {
        let next = self.get(peer_id).saturating_add(1);
        self.entries.insert(peer_id.to_owned(), next);
        next
    }

    pub fn observe(&mut self, peer_id: &str, value: u64) {
        let entry = self.entries.entry(peer_id.to_owned()).or_insert(0);
        if value > *entry {
            *entry = value;
        }
    }

    pub fn merge(&mut self, other: &Self) {
        for (peer_id, value) in &other.entries {
            self.observe(peer_id, *value);
        }
    }

    pub fn dominates_or_equal(&self, other: &Self) -> bool {
        other
            .entries
            .iter()
            .all(|(peer_id, value)| self.get(peer_id) >= *value)
    }

    pub fn happens_before(&self, other: &Self) -> bool {
        other.dominates_or_equal(self) && self != other
    }

    pub fn is_concurrent(&self, other: &Self) -> bool {
        !self.dominates_or_equal(other) && !other.dominates_or_equal(self)
    }
}
