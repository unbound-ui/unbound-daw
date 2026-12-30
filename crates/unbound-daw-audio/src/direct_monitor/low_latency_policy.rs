use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

pub const LOW_LATENCY_BUFFER_SIZES: [u32; 6] = [32, 64, 128, 256, 512, 1024];
pub const DYNAMIC_SWITCH_BUFFER_SIZES: [u32; 4] = [32, 64, 128, 256];
pub const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
pub const DEFAULT_SAFE_PLUGIN_LATENCY_MS: f64 = 2.0;
pub const SAFE_HEADROOM_RATIO: f64 = 0.70;
pub const CRITICAL_CEILING_RATIO: f64 = 0.90;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LowLatencyPolicyError {
    #[error("unsupported sample rate: {0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("unsupported buffer size: {0} frames")]
    UnsupportedBufferSize(u32),
    #[error("invalid latency threshold in milliseconds")]
    InvalidLatencyThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferTier {
    Frames32,
    Frames64,
    Frames128,
    Frames256,
    Frames512,
    Frames1024,
}

impl BufferTier {
    pub const fn frames(self) -> u32 {
        match self {
            Self::Frames32 => 32,
            Self::Frames64 => 64,
            Self::Frames128 => 128,
            Self::Frames256 => 256,
            Self::Frames512 => 512,
            Self::Frames1024 => 1024,
        }
    }

    pub const fn frames_usize(self) -> usize {
        self.frames() as usize
    }

    pub fn from_frames(frames: u32) -> Result<Self, LowLatencyPolicyError> {
        match frames {
            32 => Ok(Self::Frames32),
            64 => Ok(Self::Frames64),
            128 => Ok(Self::Frames128),
            256 => Ok(Self::Frames256),
            512 => Ok(Self::Frames512),
            1024 => Ok(Self::Frames1024),
            other => Err(LowLatencyPolicyError::UnsupportedBufferSize(other)),
        }
    }

    pub const fn is_dynamic_switch_tier(self) -> bool {
        matches!(
            self,
            Self::Frames32 | Self::Frames64 | Self::Frames128 | Self::Frames256
        )
    }

    pub const fn next_safer(self) -> Option<Self> {
        match self {
            Self::Frames32 => Some(Self::Frames64),
            Self::Frames64 => Some(Self::Frames128),
            Self::Frames128 => Some(Self::Frames256),
            Self::Frames256 => Some(Self::Frames512),
            Self::Frames512 => Some(Self::Frames1024),
            Self::Frames1024 => None,
        }
    }

    pub const fn next_lower(self) -> Option<Self> {
        match self {
            Self::Frames32 => None,
            Self::Frames64 => Some(Self::Frames32),
            Self::Frames128 => Some(Self::Frames64),
            Self::Frames256 => Some(Self::Frames128),
            Self::Frames512 => Some(Self::Frames256),
            Self::Frames1024 => Some(Self::Frames512),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowLatencyBudgetModel {
    sample_rate_hz: u32,
    tier: BufferTier,
}

impl LowLatencyBudgetModel {
    pub fn new(sample_rate_hz: u32, tier: BufferTier) -> Result<Self, LowLatencyPolicyError> {
        if !SUPPORTED_SAMPLE_RATES.contains(&sample_rate_hz) {
            return Err(LowLatencyPolicyError::UnsupportedSampleRate(sample_rate_hz));
        }
        Ok(Self {
            sample_rate_hz,
            tier,
        })
    }

    pub fn from_raw(
        sample_rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<Self, LowLatencyPolicyError> {
        let tier = BufferTier::from_frames(buffer_frames)?;
        Self::new(sample_rate_hz, tier)
    }

    pub const fn sample_rate_hz(self) -> u32 {
        self.sample_rate_hz
    }

    pub const fn tier(self) -> BufferTier {
        self.tier
    }

    pub const fn buffer_frames(self) -> u32 {
        self.tier.frames()
    }

    pub const fn with_tier(self, tier: BufferTier) -> Self {
        Self {
            sample_rate_hz: self.sample_rate_hz,
            tier,
        }
    }

    pub fn callback_budget_us(self) -> f64 {
        (f64::from(self.tier.frames()) / f64::from(self.sample_rate_hz)) * 1_000_000.0
    }

    pub fn callback_budget_ms(self) -> f64 {
        self.callback_budget_us() / 1_000.0
    }

    pub fn safe_headroom_us(self) -> f64 {
        self.callback_budget_us() * SAFE_HEADROOM_RATIO
    }

    pub fn critical_ceiling_us(self) -> f64 {
        self.callback_budget_us() * CRITICAL_CEILING_RATIO
    }

    pub const fn direct_monitor_max_loopback_frames(self) -> u32 {
        self.tier.frames().saturating_mul(2)
    }

    pub fn direct_monitor_max_loopback_ms(self) -> f64 {
        (f64::from(self.direct_monitor_max_loopback_frames()) / f64::from(self.sample_rate_hz))
            * 1_000.0
    }

    pub const fn recommended_subblock_frames(self) -> u32 {
        match self.tier {
            BufferTier::Frames32 => 32,
            BufferTier::Frames64 => 64,
            BufferTier::Frames128
            | BufferTier::Frames256
            | BufferTier::Frames512
            | BufferTier::Frames1024 => 64,
        }
    }

    pub fn frames_for_ms(self, latency_ms: f64) -> u32 {
        if !latency_ms.is_finite() || latency_ms <= 0.0 {
            return 0;
        }
        let raw = (latency_ms / 1_000.0) * f64::from(self.sample_rate_hz);
        if raw >= f64::from(u32::MAX) {
            u32::MAX
        } else {
            raw.floor() as u32
        }
    }

    pub fn ms_for_frames(self, frames: u32) -> f64 {
        (f64::from(frames) / f64::from(self.sample_rate_hz)) * 1_000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLatencyEntry {
    pub plugin_id: u64,
    pub track_id: u64,
    pub latency_frames: u32,
    pub is_essential_for_monitoring: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassReason {
    WithinLatencyBudget,
    EssentialMonitoringPlugin,
    ExceededTrackLatencyThreshold,
    TrackNotArmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BypassDecision {
    pub plugin_id: u64,
    pub track_id: u64,
    pub latency_frames: u32,
    pub should_bypass: bool,
    pub reason: BypassReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassEvaluationReport {
    pub threshold_frames: u32,
    pub decisions: BTreeMap<u64, BypassDecision>,
    pub bypassed_count: usize,
    pub saved_latency_frames: u32,
    pub saved_latency_ms: f64,
}

#[inline]
pub const fn should_bypass_plugin_rt(
    is_track_armed: bool,
    plugin_latency_frames: u32,
    is_essential_for_monitoring: bool,
    threshold_frames: u32,
) -> bool {
    is_track_armed && !is_essential_for_monitoring && plugin_latency_frames > threshold_frames
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingBypassTable {
    budget: LowLatencyBudgetModel,
    max_safe_plugin_latency_ms: f64,
    armed_tracks: BTreeSet<u64>,
    plugins: BTreeMap<u64, PluginLatencyEntry>,
}

impl RecordingBypassTable {
    pub fn new(
        budget: LowLatencyBudgetModel,
        max_safe_plugin_latency_ms: f64,
    ) -> Result<Self, LowLatencyPolicyError> {
        if !max_safe_plugin_latency_ms.is_finite() || max_safe_plugin_latency_ms < 0.0 {
            return Err(LowLatencyPolicyError::InvalidLatencyThreshold);
        }
        Ok(Self {
            budget,
            max_safe_plugin_latency_ms,
            armed_tracks: BTreeSet::new(),
            plugins: BTreeMap::new(),
        })
    }

    pub fn with_default_threshold(budget: LowLatencyBudgetModel) -> Self {
        Self {
            budget,
            max_safe_plugin_latency_ms: DEFAULT_SAFE_PLUGIN_LATENCY_MS,
            armed_tracks: BTreeSet::new(),
            plugins: BTreeMap::new(),
        }
    }

    pub fn set_budget(&mut self, budget: LowLatencyBudgetModel) {
        self.budget = budget;
    }

    pub fn set_track_armed(&mut self, track_id: u64, armed: bool) {
        if armed {
            self.armed_tracks.insert(track_id);
        } else {
            self.armed_tracks.remove(&track_id);
        }
    }

    pub fn is_track_armed(&self, track_id: u64) -> bool {
        self.armed_tracks.contains(&track_id)
    }

    pub fn register_plugin(&mut self, entry: PluginLatencyEntry) {
        self.plugins.insert(entry.plugin_id, entry);
    }

    pub fn remove_plugin(&mut self, plugin_id: u64) -> Option<PluginLatencyEntry> {
        self.plugins.remove(&plugin_id)
    }

    pub fn threshold_frames(&self) -> u32 {
        let ms_frames = self.budget.frames_for_ms(self.max_safe_plugin_latency_ms);
        ms_frames.max(self.budget.buffer_frames())
    }

    pub fn evaluate_plugin(&self, entry: PluginLatencyEntry) -> BypassDecision {
        let threshold_frames = self.threshold_frames();
        let armed = self.armed_tracks.contains(&entry.track_id);
        if !armed {
            return BypassDecision {
                plugin_id: entry.plugin_id,
                track_id: entry.track_id,
                latency_frames: entry.latency_frames,
                should_bypass: false,
                reason: BypassReason::TrackNotArmed,
            };
        }
        if entry.is_essential_for_monitoring {
            return BypassDecision {
                plugin_id: entry.plugin_id,
                track_id: entry.track_id,
                latency_frames: entry.latency_frames,
                should_bypass: false,
                reason: BypassReason::EssentialMonitoringPlugin,
            };
        }
        if should_bypass_plugin_rt(
            armed,
            entry.latency_frames,
            entry.is_essential_for_monitoring,
            threshold_frames,
        ) {
            BypassDecision {
                plugin_id: entry.plugin_id,
                track_id: entry.track_id,
                latency_frames: entry.latency_frames,
                should_bypass: true,
                reason: BypassReason::ExceededTrackLatencyThreshold,
            }
        } else {
            BypassDecision {
                plugin_id: entry.plugin_id,
                track_id: entry.track_id,
                latency_frames: entry.latency_frames,
                should_bypass: false,
                reason: BypassReason::WithinLatencyBudget,
            }
        }
    }

    pub fn evaluate_all(&self) -> BypassEvaluationReport {
        let threshold_frames = self.threshold_frames();
        let mut decisions = BTreeMap::new();
        let mut bypassed_count = 0usize;
        let mut saved_latency_frames = 0u32;

        for (&plugin_id, &entry) in &self.plugins {
            let decision = self.evaluate_plugin(entry);
            if decision.should_bypass {
                bypassed_count += 1;
                saved_latency_frames = saved_latency_frames.saturating_add(entry.latency_frames);
            }
            decisions.insert(plugin_id, decision);
        }

        BypassEvaluationReport {
            threshold_frames,
            decisions,
            bypassed_count,
            saved_latency_frames,
            saved_latency_ms: self.budget.ms_for_frames(saved_latency_frames),
        }
    }
}
