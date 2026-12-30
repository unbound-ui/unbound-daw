pub mod profiler;
pub mod shedder;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use profiler::{
    HOTSPOT_WINDOW_SAMPLES, TrackHotspotSlot, sanitize_f32, seed_static_weight_from_node_kinds,
};
pub use shedder::{
    LoadShedderConfig, RealtimeLoadShedder, SHED_DOWNGRADE_CONSECUTIVE_BLOCKS,
    SHED_DOWNGRADE_HYSTERESIS_RATIO, SHED_UPGRADE_CONSECUTIVE_BLOCKS, TOP_HOTSPOT_COUNT,
};

pub const MAX_PROFILER_TRACKS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShedTier {
    Nominal,
    AdvisoryFreeze,
    SuspendNonAudibleAnalysis,
    BypassNonEssentialTails,
    EmergencyAutoFreezeCandidate,
}

impl ShedTier {
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::AdvisoryFreeze => 1,
            Self::SuspendNonAudibleAnalysis => 2,
            Self::BypassNonEssentialTails => 3,
            Self::EmergencyAutoFreezeCandidate => 4,
        }
    }

    #[must_use]
    pub const fn from_level(level: u8) -> Self {
        match level {
            0 => Self::Nominal,
            1 => Self::AdvisoryFreeze,
            2 => Self::SuspendNonAudibleAnalysis,
            3 => Self::BypassNonEssentialTails,
            _ => Self::EmergencyAutoFreezeCandidate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackCpuHotspot {
    pub track_id: u64,
    pub static_weight: f32,
    pub ema_block_us: f32,
    pub p99_block_us: f32,
    pub cpu_share_pct: f32,
    pub pdc_samples: u32,
    pub frozen: bool,
    pub freeze_priority_score: f32,
}

impl TrackCpuHotspot {
    pub const EMPTY: Self = Self {
        track_id: 0,
        static_weight: 0.0,
        ema_block_us: 0.0,
        p99_block_us: 0.0,
        cpu_share_pct: 0.0,
        pdc_samples: 0,
        frozen: false,
        freeze_priority_score: 0.0,
    };
}

impl Default for TrackCpuHotspot {
    fn default() -> Self {
        Self::EMPTY
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadShedderSnapshot {
    pub total_budget_us: f32,
    pub total_used_us: f32,
    pub xrun_risk_score: f32,
    pub active_tier: ShedTier,
    pub active_track_count: u16,
    pub top_hotspots: [TrackCpuHotspot; 16],
}

impl Default for LoadShedderSnapshot {
    fn default() -> Self {
        Self {
            total_budget_us: 0.0,
            total_used_us: 0.0,
            xrun_risk_score: 0.0,
            active_tier: ShedTier::Nominal,
            active_track_count: 0,
            top_hotspots: [TrackCpuHotspot::EMPTY; 16],
        }
    }
}

pub trait LoadShedderTelemetryPort {
    fn record_track_block_rt(
        &mut self,
        slot: usize,
        track_id: u64,
        elapsed_us: f32,
        pdc_samples: u32,
    );
    fn evaluate_block_rt(&mut self, block_budget_us: f32) -> ShedTier;
    fn snapshot_rt(&self) -> LoadShedderSnapshot;
}
