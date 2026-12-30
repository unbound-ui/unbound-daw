use serde::{Deserialize, Serialize};

use super::budget::MemoryBudgetPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryPressureLevel {
    Normal,
    Elevated,
    High,
    Critical,
}

impl MemoryPressureLevel {
    pub fn evaluate(
        policy: MemoryBudgetPolicy,
        undo_stack_bytes: u64,
        redo_stack_bytes: u64,
        peak_cache_bytes: u64,
        pcm_cache_bytes: u64,
        total_bytes: u64,
    ) -> Self {
        if total_bytes >= policy.global_hard_cap_bytes {
            return Self::Critical;
        }
        let any_subsystem_over_cap = undo_stack_bytes > policy.undo_stack_max_bytes
            || redo_stack_bytes > policy.redo_stack_max_bytes
            || peak_cache_bytes > policy.peak_cache_max_bytes
            || pcm_cache_bytes > policy.pcm_cache_max_bytes;
        if total_bytes >= policy.global_soft_cap_bytes || any_subsystem_over_cap {
            return Self::High;
        }
        let elevated_threshold = u128::from(policy.global_soft_cap_bytes) * 75;
        let current_scaled = u128::from(total_bytes) * 100;
        let any_subsystem_near_cap =
            is_at_least_percent(undo_stack_bytes, policy.undo_stack_max_bytes, 85)
                || is_at_least_percent(redo_stack_bytes, policy.redo_stack_max_bytes, 85)
                || is_at_least_percent(peak_cache_bytes, policy.peak_cache_max_bytes, 85)
                || is_at_least_percent(pcm_cache_bytes, policy.pcm_cache_max_bytes, 85);
        if current_scaled >= elevated_threshold || any_subsystem_near_cap {
            return Self::Elevated;
        }
        Self::Normal
    }
}

fn is_at_least_percent(used: u64, cap: u64, percent: u128) -> bool {
    if cap == 0 {
        return used > 0;
    }
    u128::from(used) * 100 >= u128::from(cap) * percent
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryBudgetSnapshot {
    pub policy: MemoryBudgetPolicy,
    pub undo_stack_bytes: u64,
    pub redo_stack_bytes: u64,
    pub peak_cache_bytes: u64,
    pub pcm_cache_bytes: u64,
    pub other_bytes: u64,
    pub total_bytes: u64,
    pub pressure_level: MemoryPressureLevel,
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

impl MemoryBudgetSnapshot {
    pub fn global_utilization_ratio(&self) -> f64 {
        ratio_or_zero(self.total_bytes, self.policy.global_hard_cap_bytes)
    }

    pub fn undo_utilization_ratio(&self) -> f64 {
        ratio_or_zero(self.undo_stack_bytes, self.policy.undo_stack_max_bytes)
    }

    pub fn redo_utilization_ratio(&self) -> f64 {
        ratio_or_zero(self.redo_stack_bytes, self.policy.redo_stack_max_bytes)
    }

    pub fn peak_cache_utilization_ratio(&self) -> f64 {
        ratio_or_zero(self.peak_cache_bytes, self.policy.peak_cache_max_bytes)
    }

    pub fn peak_cache_hit_rate(&self) -> f64 {
        let total = self.peak_cache_hits.saturating_add(self.peak_cache_misses);
        ratio_or_zero(self.peak_cache_hits, total)
    }
}

fn ratio_or_zero(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        return 0.0;
    }
    (numerator as f64) / (denominator as f64)
}
