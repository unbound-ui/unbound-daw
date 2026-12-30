use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const MIN_CROSSFADE_FRAMES: usize = 16;
pub const MAX_CROSSFADE_FRAMES: usize = 4_096;
pub const DEFAULT_CROSSFADE_FRAMES: usize = 128;
pub const DEFAULT_LOUDNESS_TAU_MS: f64 = 45.0;
pub const DEFAULT_LOUDNESS_MIN_GAIN_DB: f64 = -18.0;
pub const DEFAULT_LOUDNESS_MAX_GAIN_DB: f64 = 18.0;
pub const MAX_SNAPSHOT_PARAMS: usize = 32;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RouterError {
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error(
        "invalid crossfade frames {frames} (expected {MIN_CROSSFADE_FRAMES}..={MAX_CROSSFADE_FRAMES})"
    )]
    InvalidCrossfadeFrames { frames: usize },
    #[error("invalid loudness tau_ms {tau_ms}")]
    InvalidLoudnessTau { tau_ms: f64 },
    #[error("invalid loudness gain clamp range [{min_db}, {max_db}]")]
    InvalidGainClampRange { min_db: f64, max_db: f64 },
    #[error("snapshot parameter index {index} out of bounds (max {MAX_SNAPSHOT_PARAMS})")]
    ParamIndexOutOfBounds { index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveSnapshotSlot {
    #[default]
    A,
    B,
}

impl ActiveSnapshotSlot {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BypassMode {
    #[default]
    Active,
    Bypassed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RouterConfig {
    pub sample_rate_hz: f64,
    pub crossfade_frames: usize,
    pub loudness_match_enabled: bool,
    pub loudness_tau_ms: f64,
    pub loudness_min_gain_db: f64,
    pub loudness_max_gain_db: f64,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            crossfade_frames: DEFAULT_CROSSFADE_FRAMES,
            loudness_match_enabled: true,
            loudness_tau_ms: DEFAULT_LOUDNESS_TAU_MS,
            loudness_min_gain_db: DEFAULT_LOUDNESS_MIN_GAIN_DB,
            loudness_max_gain_db: DEFAULT_LOUDNESS_MAX_GAIN_DB,
        }
    }
}

impl RouterConfig {
    pub fn validate(&self) -> Result<(), RouterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(RouterError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.crossfade_frames < MIN_CROSSFADE_FRAMES
            || self.crossfade_frames > MAX_CROSSFADE_FRAMES
        {
            return Err(RouterError::InvalidCrossfadeFrames {
                frames: self.crossfade_frames,
            });
        }
        if !self.loudness_tau_ms.is_finite()
            || self.loudness_tau_ms < 1.0
            || self.loudness_tau_ms > 2_000.0
        {
            return Err(RouterError::InvalidLoudnessTau {
                tau_ms: self.loudness_tau_ms,
            });
        }
        if !self.loudness_min_gain_db.is_finite()
            || !self.loudness_max_gain_db.is_finite()
            || self.loudness_min_gain_db > self.loudness_max_gain_db
            || self.loudness_min_gain_db < -36.0
            || self.loudness_max_gain_db > 36.0
        {
            return Err(RouterError::InvalidGainClampRange {
                min_db: self.loudness_min_gain_db,
                max_db: self.loudness_max_gain_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapshotSlotParams {
    pub values: [f32; MAX_SNAPSHOT_PARAMS],
    pub trim_gain_db: f32,
}

impl Default for SnapshotSlotParams {
    fn default() -> Self {
        Self {
            values: [0.0; MAX_SNAPSHOT_PARAMS],
            trim_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SnapshotBank {
    pub slot_a: SnapshotSlotParams,
    pub slot_b: SnapshotSlotParams,
}

impl SnapshotBank {
    pub fn set_param(
        &mut self,
        slot: ActiveSnapshotSlot,
        index: usize,
        value: f32,
    ) -> Result<(), RouterError> {
        if index >= MAX_SNAPSHOT_PARAMS {
            return Err(RouterError::ParamIndexOutOfBounds { index });
        }
        let clean = sanitize_sample(value);
        match slot {
            ActiveSnapshotSlot::A => self.slot_a.values[index] = clean,
            ActiveSnapshotSlot::B => self.slot_b.values[index] = clean,
        }
        Ok(())
    }

    pub fn copy_a_to_b(&mut self) {
        self.slot_b = self.slot_a;
    }

    pub fn copy_b_to_a(&mut self) {
        self.slot_a = self.slot_b;
    }

    pub fn swap_ab(&mut self) {
        core::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RouterTelemetry {
    pub active_slot: ActiveSnapshotSlot,
    pub bypass_mode: BypassMode,
    pub wet_mix_current: f32,
    pub slot_b_mix_current: f32,
    pub loudness_gain_db: f32,
    pub dry_rms_dbfs: f32,
    pub wet_rms_dbfs: f32,
    pub output_peak_linear: f32,
    pub processed_frames: u64,
}

#[inline]
#[must_use]
pub fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-16.0, 16.0)
    } else {
        0.0
    }
}
