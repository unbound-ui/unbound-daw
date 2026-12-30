use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MAX_BREADCRUMBS: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BreadcrumbEvent {
    pub seq: u64,
    pub elapsed_ms: u64,
    pub subsystem: String,
    pub action_code: String,
    pub detail_redacted: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BreadcrumbRing {
    capacity: usize,
    next_seq: u64,
    events: VecDeque<BreadcrumbEvent>,
}

impl Default for BreadcrumbRing {
    fn default() -> Self {
        Self::new()
    }
}

impl BreadcrumbRing {
    pub fn new() -> Self {
        Self::with_capacity(MAX_BREADCRUMBS)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let clamped = capacity.clamp(1, MAX_BREADCRUMBS);
        Self {
            capacity: clamped,
            next_seq: 1,
            events: VecDeque::with_capacity(clamped),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub fn push(
        &mut self,
        elapsed_ms: u64,
        subsystem: impl Into<String>,
        action_code: impl Into<String>,
        detail_redacted: impl Into<String>,
    ) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        if self.events.len() >= self.capacity {
            self.events.pop_front();
        }
        self.events.push_back(BreadcrumbEvent {
            seq,
            elapsed_ms,
            subsystem: subsystem.into(),
            action_code: action_code.into(),
            detail_redacted: detail_redacted.into(),
        });
        seq
    }

    pub fn snapshot(&self) -> Vec<BreadcrumbEvent> {
        self.events.iter().cloned().collect()
    }
}
