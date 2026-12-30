use std::collections::{BTreeMap, VecDeque};

pub const DEFAULT_LIVE_REGION_THROTTLE_MS: u64 = 250;
pub const DEFAULT_LIVE_REGION_CAPACITY: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnnouncementPriority {
    Polite,
    Assertive,
}

impl AnnouncementPriority {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Polite => "温和播报",
            Self::Assertive => "优先播报",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yAnnouncement {
    pub sequence: u64,
    pub source_id: String,
    pub priority: AnnouncementPriority,
    pub message: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub struct LiveRegionQueue {
    throttle_window_ms: u64,
    max_history: usize,
    next_sequence: u64,
    pending: VecDeque<A11yAnnouncement>,
    history: VecDeque<A11yAnnouncement>,
    last_emit_by_source: BTreeMap<String, u64>,
}

impl Default for LiveRegionQueue {
    fn default() -> Self {
        Self::new(
            DEFAULT_LIVE_REGION_THROTTLE_MS,
            DEFAULT_LIVE_REGION_CAPACITY,
        )
    }
}

impl LiveRegionQueue {
    pub fn new(throttle_window_ms: u64, max_history: usize) -> Self {
        Self {
            throttle_window_ms: throttle_window_ms.max(1),
            max_history: max_history.max(4),
            next_sequence: 1,
            pending: VecDeque::new(),
            history: VecDeque::new(),
            last_emit_by_source: BTreeMap::new(),
        }
    }

    pub const fn throttle_window_ms(&self) -> u64 {
        self.throttle_window_ms
    }

    pub fn push(
        &mut self,
        source_id: impl Into<String>,
        priority: AnnouncementPriority,
        message: impl Into<String>,
        timestamp_ms: u64,
    ) -> bool {
        let source = source_id.into();
        let text = message.into();
        let trimmed = text.trim();
        if source.trim().is_empty() || trimmed.is_empty() {
            return false;
        }

        if priority == AnnouncementPriority::Assertive {
            self.pending
                .retain(|item| item.priority == AnnouncementPriority::Assertive);
        }

        if priority == AnnouncementPriority::Polite
            && let Some(existing) = self.pending.iter_mut().rev().find(|item| {
                item.source_id == source && item.priority == AnnouncementPriority::Polite
            })
        {
            let elapsed = timestamp_ms.saturating_sub(existing.timestamp_ms);
            if elapsed < self.throttle_window_ms {
                existing.message = trimmed.to_string();
                existing.timestamp_ms = timestamp_ms;
                self.last_emit_by_source.insert(source, timestamp_ms);
                return true;
            }
        }

        if priority == AnnouncementPriority::Polite
            && let Some(&last_ts) = self.last_emit_by_source.get(&source)
            && timestamp_ms.saturating_sub(last_ts) < self.throttle_window_ms
            && let Some(last_history) = self.history.back()
            && last_history.source_id == source
            && last_history.message == trimmed
        {
            return false;
        }

        let item = A11yAnnouncement {
            sequence: self.next_sequence,
            source_id: source.clone(),
            priority,
            message: trimmed.to_string(),
            timestamp_ms,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.last_emit_by_source.insert(source, timestamp_ms);
        self.pending.push_back(item.clone());
        self.record_history(item);
        true
    }

    fn record_history(&mut self, item: A11yAnnouncement) {
        if let Some(last) = self.history.back_mut()
            && last.source_id == item.source_id
            && last.priority == AnnouncementPriority::Polite
            && item.priority == AnnouncementPriority::Polite
            && item.timestamp_ms.saturating_sub(last.timestamp_ms) < self.throttle_window_ms
        {
            *last = item;
            return;
        }
        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back(item);
    }

    pub fn pop_next(&mut self) -> Option<A11yAnnouncement> {
        self.pending.pop_front()
    }

    pub fn drain_all(&mut self) -> Vec<A11yAnnouncement> {
        self.pending.drain(..).collect()
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn latest(&self) -> Option<&A11yAnnouncement> {
        self.pending.back().or_else(|| self.history.back())
    }

    pub fn recent_messages(&self, limit: usize) -> Vec<&A11yAnnouncement> {
        let count = limit.min(self.history.len());
        self.history.iter().rev().take(count).collect()
    }

    pub fn clear_pending(&mut self) {
        self.pending.clear();
    }
}
