use super::profiler::{TrackHotspotSlot, sanitize_non_negative_f32};
use super::{
    LoadShedderSnapshot, LoadShedderTelemetryPort, MAX_PROFILER_TRACKS, ShedTier, TrackCpuHotspot,
};

pub const TOP_HOTSPOT_COUNT: usize = 16;
pub const SHED_UPGRADE_CONSECUTIVE_BLOCKS: u16 = 2;
pub const SHED_DOWNGRADE_CONSECUTIVE_BLOCKS: u16 = 32;
pub const SHED_DOWNGRADE_HYSTERESIS_RATIO: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadShedderConfig {
    pub advisory_ratio: f32,
    pub suspend_analysis_ratio: f32,
    pub bypass_tails_ratio: f32,
    pub emergency_ratio: f32,
    pub upgrade_blocks: u16,
    pub downgrade_blocks: u16,
    pub downgrade_hysteresis_ratio: f32,
}

impl Default for LoadShedderConfig {
    fn default() -> Self {
        Self {
            advisory_ratio: 0.65,
            suspend_analysis_ratio: 0.80,
            bypass_tails_ratio: 0.90,
            emergency_ratio: 0.98,
            upgrade_blocks: SHED_UPGRADE_CONSECUTIVE_BLOCKS,
            downgrade_blocks: SHED_DOWNGRADE_CONSECUTIVE_BLOCKS,
            downgrade_hysteresis_ratio: SHED_DOWNGRADE_HYSTERESIS_RATIO,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RealtimeLoadShedder {
    config: LoadShedderConfig,
    slots: [TrackHotspotSlot; MAX_PROFILER_TRACKS],
    active_tier: ShedTier,
    pending_upgrade_tier: ShedTier,
    upgrade_streak: u16,
    downgrade_streak: u16,
    last_budget_us: f32,
    last_used_us: f32,
    last_xrun_risk: f32,
}

impl Default for RealtimeLoadShedder {
    fn default() -> Self {
        Self::new(LoadShedderConfig::default())
    }
}

impl RealtimeLoadShedder {
    #[must_use]
    pub fn new(config: LoadShedderConfig) -> Self {
        Self {
            config,
            slots: [TrackHotspotSlot::EMPTY; MAX_PROFILER_TRACKS],
            active_tier: ShedTier::Nominal,
            pending_upgrade_tier: ShedTier::Nominal,
            upgrade_streak: 0,
            downgrade_streak: 0,
            last_budget_us: 0.0,
            last_used_us: 0.0,
            last_xrun_risk: 0.0,
        }
    }

    pub fn configure_track_slot(
        &mut self,
        slot: usize,
        track_id: u64,
        static_weight: f32,
        frozen: bool,
    ) {
        if slot < MAX_PROFILER_TRACKS {
            self.slots[slot].configure(track_id, static_weight, frozen);
        }
    }

    pub fn set_track_frozen_rt(&mut self, slot: usize, frozen: bool) {
        if slot < MAX_PROFILER_TRACKS {
            self.slots[slot].frozen = frozen;
        }
    }

    #[must_use]
    pub const fn active_tier(&self) -> ShedTier {
        self.active_tier
    }

    fn tier_threshold(&self, tier: ShedTier) -> f32 {
        match tier {
            ShedTier::Nominal => 0.0,
            ShedTier::AdvisoryFreeze => self.config.advisory_ratio,
            ShedTier::SuspendNonAudibleAnalysis => self.config.suspend_analysis_ratio,
            ShedTier::BypassNonEssentialTails => self.config.bypass_tails_ratio,
            ShedTier::EmergencyAutoFreezeCandidate => self.config.emergency_ratio,
        }
    }

    fn raw_tier_for_ratio(&self, ratio: f32) -> ShedTier {
        if ratio >= self.config.emergency_ratio {
            ShedTier::EmergencyAutoFreezeCandidate
        } else if ratio >= self.config.bypass_tails_ratio {
            ShedTier::BypassNonEssentialTails
        } else if ratio >= self.config.suspend_analysis_ratio {
            ShedTier::SuspendNonAudibleAnalysis
        } else if ratio >= self.config.advisory_ratio {
            ShedTier::AdvisoryFreeze
        } else {
            ShedTier::Nominal
        }
    }

    fn insert_hotspot_sorted(
        top: &mut [TrackCpuHotspot; TOP_HOTSPOT_COUNT],
        item: TrackCpuHotspot,
    ) {
        if item.track_id == 0 {
            return;
        }
        let mut insert_at = TOP_HOTSPOT_COUNT;
        let mut idx = 0;
        while idx < TOP_HOTSPOT_COUNT {
            let cur = top[idx];
            let better = cur.track_id == 0
                || item.freeze_priority_score > cur.freeze_priority_score
                || (item.freeze_priority_score == cur.freeze_priority_score
                    && item.ema_block_us > cur.ema_block_us)
                || (item.freeze_priority_score == cur.freeze_priority_score
                    && item.ema_block_us == cur.ema_block_us
                    && item.track_id < cur.track_id);
            if better {
                insert_at = idx;
                break;
            }
            idx += 1;
        }
        if insert_at < TOP_HOTSPOT_COUNT {
            let mut shift = TOP_HOTSPOT_COUNT - 1;
            while shift > insert_at {
                top[shift] = top[shift - 1];
                shift -= 1;
            }
            top[insert_at] = item;
        }
    }
}

impl LoadShedderTelemetryPort for RealtimeLoadShedder {
    fn record_track_block_rt(
        &mut self,
        slot: usize,
        track_id: u64,
        elapsed_us: f32,
        pdc_samples: u32,
    ) {
        if slot >= MAX_PROFILER_TRACKS {
            return;
        }
        self.slots[slot].record_block_rt(track_id, elapsed_us, pdc_samples);
    }

    fn evaluate_block_rt(&mut self, block_budget_us: f32) -> ShedTier {
        let budget = sanitize_non_negative_f32(block_budget_us).max(1.0);
        let mut total_used = 0.0_f32;
        let mut idx = 0;
        while idx < MAX_PROFILER_TRACKS {
            let slot = &self.slots[idx];
            if slot.active {
                total_used += slot.last_block_us;
            }
            idx += 1;
        }
        total_used = sanitize_non_negative_f32(total_used);
        let ratio = sanitize_non_negative_f32(total_used / budget);
        self.last_budget_us = budget;
        self.last_used_us = total_used;
        self.last_xrun_risk = ratio.clamp(0.0, 2.0);

        let target = self.raw_tier_for_ratio(ratio);
        if target > self.active_tier {
            self.downgrade_streak = 0;
            if target >= self.pending_upgrade_tier {
                self.pending_upgrade_tier = target;
            }
            self.upgrade_streak = self.upgrade_streak.saturating_add(1);
            if self.upgrade_streak >= self.config.upgrade_blocks.max(1) {
                self.active_tier = self.pending_upgrade_tier;
                self.upgrade_streak = 0;
            }
        } else {
            self.upgrade_streak = 0;
            self.pending_upgrade_tier = self.active_tier;
            if self.active_tier > ShedTier::Nominal {
                let current_threshold = self.tier_threshold(self.active_tier);
                let recover_limit =
                    current_threshold * self.config.downgrade_hysteresis_ratio.clamp(0.5, 0.99);
                if ratio <= recover_limit {
                    self.downgrade_streak = self.downgrade_streak.saturating_add(1);
                    if self.downgrade_streak >= self.config.downgrade_blocks.max(1) {
                        let next_level = self.active_tier.level().saturating_sub(1);
                        self.active_tier = ShedTier::from_level(next_level);
                        self.downgrade_streak = 0;
                    }
                } else {
                    self.downgrade_streak = 0;
                }
            } else {
                self.downgrade_streak = 0;
            }
        }

        self.active_tier
    }

    fn snapshot_rt(&self) -> LoadShedderSnapshot {
        let mut top_hotspots = [TrackCpuHotspot::EMPTY; TOP_HOTSPOT_COUNT];
        let mut active_count: u16 = 0;
        let mut idx = 0;
        while idx < MAX_PROFILER_TRACKS {
            let slot = &self.slots[idx];
            if slot.active {
                active_count = active_count.saturating_add(1);
                let hotspot = slot.to_hotspot(self.last_budget_us);
                Self::insert_hotspot_sorted(&mut top_hotspots, hotspot);
            }
            idx += 1;
        }
        LoadShedderSnapshot {
            total_budget_us: self.last_budget_us,
            total_used_us: self.last_used_us,
            xrun_risk_score: self.last_xrun_risk,
            active_tier: self.active_tier,
            active_track_count: active_count,
            top_hotspots,
        }
    }
}
