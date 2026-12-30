use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{AudioAssetId, ProjectRevision, TrackId};

use super::telemetry::{MemoryBudgetSnapshot, MemoryPressureLevel};

pub const DEFAULT_UNDO_STACK_MAX_BYTES: u64 = 128 * 1024 * 1024;
pub const DEFAULT_REDO_STACK_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_PEAK_CACHE_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_PCM_CACHE_MAX_BYTES: u64 = 512 * 1024 * 1024;
pub const DEFAULT_GLOBAL_SOFT_CAP_BYTES: u64 = 768 * 1024 * 1024;
pub const DEFAULT_GLOBAL_HARD_CAP_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MemoryBudgetError {
    #[error("memory budget cap '{field}' must be greater than zero")]
    ZeroBudgetCap { field: &'static str },
    #[error(
        "global soft cap ({soft_cap_bytes} bytes) cannot exceed global hard cap ({hard_cap_bytes} bytes)"
    )]
    SoftCapExceedsHardCap {
        soft_cap_bytes: u64,
        hard_cap_bytes: u64,
    },
    #[error("hot snapshot count must be greater than zero")]
    InvalidHotSnapshotCount,
    #[error("undo stack is empty")]
    NothingToUndo,
    #[error("redo stack is empty")]
    NothingToRedo,
    #[error("project revision {} not found in undo history", .0.get())]
    RevisionNotFound(ProjectRevision),
    #[error(
        "compressed delta revision mismatch: expected {}, actual {}",
        expected.get(),
        actual.get()
    )]
    DeltaRevisionMismatch {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error("track {} not found in structural snapshot", .0.get())]
    MissingTrack(TrackId),
    #[error("audio asset {} not found in cache", .0.get())]
    MissingAudioAsset(AudioAssetId),
    #[error("entry size ({entry_bytes} bytes) exceeds budget cap ({max_bytes} bytes)")]
    EntryExceedsBudget { entry_bytes: u64, max_bytes: u64 },
    #[error(
        "cannot evict enough unpinned entries: need {required_bytes} bytes, pinned {pinned_bytes} bytes, max {max_bytes} bytes"
    )]
    EvictionBlockedByPins {
        required_bytes: u64,
        pinned_bytes: u64,
        max_bytes: u64,
    },
    #[error("monotonic access tick overflowed u64::MAX")]
    TickOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryBudgetPolicy {
    pub undo_stack_max_bytes: u64,
    pub redo_stack_max_bytes: u64,
    pub peak_cache_max_bytes: u64,
    pub pcm_cache_max_bytes: u64,
    pub global_soft_cap_bytes: u64,
    pub global_hard_cap_bytes: u64,
}

impl Default for MemoryBudgetPolicy {
    fn default() -> Self {
        Self {
            undo_stack_max_bytes: DEFAULT_UNDO_STACK_MAX_BYTES,
            redo_stack_max_bytes: DEFAULT_REDO_STACK_MAX_BYTES,
            peak_cache_max_bytes: DEFAULT_PEAK_CACHE_MAX_BYTES,
            pcm_cache_max_bytes: DEFAULT_PCM_CACHE_MAX_BYTES,
            global_soft_cap_bytes: DEFAULT_GLOBAL_SOFT_CAP_BYTES,
            global_hard_cap_bytes: DEFAULT_GLOBAL_HARD_CAP_BYTES,
        }
    }
}

impl MemoryBudgetPolicy {
    pub fn validate(&self) -> Result<(), MemoryBudgetError> {
        let caps = [
            ("undo_stack_max_bytes", self.undo_stack_max_bytes),
            ("redo_stack_max_bytes", self.redo_stack_max_bytes),
            ("peak_cache_max_bytes", self.peak_cache_max_bytes),
            ("pcm_cache_max_bytes", self.pcm_cache_max_bytes),
            ("global_soft_cap_bytes", self.global_soft_cap_bytes),
            ("global_hard_cap_bytes", self.global_hard_cap_bytes),
        ];
        for (field, value) in caps {
            if value == 0 {
                return Err(MemoryBudgetError::ZeroBudgetCap { field });
            }
        }
        if self.global_soft_cap_bytes > self.global_hard_cap_bytes {
            return Err(MemoryBudgetError::SoftCapExceedsHardCap {
                soft_cap_bytes: self.global_soft_cap_bytes,
                hard_cap_bytes: self.global_hard_cap_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryBudgetCategory {
    UndoStack,
    RedoStack,
    PeakCache,
    PcmCache,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemoryTelemetryCounters {
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub hot_snapshot_count: usize,
    pub compressed_delta_count: usize,
    pub peak_cache_entries: usize,
    pub peak_cache_pinned_entries: usize,
    pub peak_cache_evictions: u64,
    pub peak_cache_hits: u64,
    pub peak_cache_misses: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetCenter {
    policy: MemoryBudgetPolicy,
    usage_by_category: BTreeMap<MemoryBudgetCategory, u64>,
}

impl MemoryBudgetCenter {
    pub fn new(policy: MemoryBudgetPolicy) -> Result<Self, MemoryBudgetError> {
        policy.validate()?;
        let mut usage_by_category = BTreeMap::new();
        usage_by_category.insert(MemoryBudgetCategory::UndoStack, 0);
        usage_by_category.insert(MemoryBudgetCategory::RedoStack, 0);
        usage_by_category.insert(MemoryBudgetCategory::PeakCache, 0);
        usage_by_category.insert(MemoryBudgetCategory::PcmCache, 0);
        usage_by_category.insert(MemoryBudgetCategory::Other, 0);
        Ok(Self {
            policy,
            usage_by_category,
        })
    }

    pub const fn policy(&self) -> MemoryBudgetPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: MemoryBudgetPolicy) -> Result<(), MemoryBudgetError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn record_usage(&mut self, category: MemoryBudgetCategory, bytes: u64) {
        self.usage_by_category.insert(category, bytes);
    }

    pub fn usage_bytes(&self, category: MemoryBudgetCategory) -> u64 {
        self.usage_by_category.get(&category).copied().unwrap_or(0)
    }

    pub fn total_bytes(&self) -> u64 {
        self.usage_by_category
            .values()
            .copied()
            .fold(0_u64, u64::saturating_add)
    }

    pub fn pressure_level(&self) -> MemoryPressureLevel {
        MemoryPressureLevel::evaluate(
            self.policy,
            self.usage_bytes(MemoryBudgetCategory::UndoStack),
            self.usage_bytes(MemoryBudgetCategory::RedoStack),
            self.usage_bytes(MemoryBudgetCategory::PeakCache),
            self.usage_bytes(MemoryBudgetCategory::PcmCache),
            self.total_bytes(),
        )
    }

    pub fn snapshot(&self, counters: MemoryTelemetryCounters) -> MemoryBudgetSnapshot {
        let undo_stack_bytes = self.usage_bytes(MemoryBudgetCategory::UndoStack);
        let redo_stack_bytes = self.usage_bytes(MemoryBudgetCategory::RedoStack);
        let peak_cache_bytes = self.usage_bytes(MemoryBudgetCategory::PeakCache);
        let pcm_cache_bytes = self.usage_bytes(MemoryBudgetCategory::PcmCache);
        let other_bytes = self.usage_bytes(MemoryBudgetCategory::Other);
        let total_bytes = self.total_bytes();
        let pressure_level = MemoryPressureLevel::evaluate(
            self.policy,
            undo_stack_bytes,
            redo_stack_bytes,
            peak_cache_bytes,
            pcm_cache_bytes,
            total_bytes,
        );
        MemoryBudgetSnapshot {
            policy: self.policy,
            undo_stack_bytes,
            redo_stack_bytes,
            peak_cache_bytes,
            pcm_cache_bytes,
            other_bytes,
            total_bytes,
            pressure_level,
            undo_depth: counters.undo_depth,
            redo_depth: counters.redo_depth,
            hot_snapshot_count: counters.hot_snapshot_count,
            compressed_delta_count: counters.compressed_delta_count,
            peak_cache_entries: counters.peak_cache_entries,
            peak_cache_pinned_entries: counters.peak_cache_pinned_entries,
            peak_cache_evictions: counters.peak_cache_evictions,
            peak_cache_hits: counters.peak_cache_hits,
            peak_cache_misses: counters.peak_cache_misses,
        }
    }
}
