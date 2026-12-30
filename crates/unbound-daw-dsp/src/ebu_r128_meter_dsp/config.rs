use serde::{Deserialize, Serialize};

use super::error::EbuR128MeterError;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const SUPPORTED_STANDARD_SAMPLE_RATES_HZ: [u32; 4] = [44_100, 48_000, 88_200, 96_000];

pub const BS1770_OFFSET_DB: f64 = -0.691;
pub const ABSOLUTE_GATE_LUFS: f64 = -70.0;
pub const INTEGRATED_RELATIVE_GATE_LU: f64 = -10.0;
pub const LRA_RELATIVE_GATE_LU: f64 = -20.0;

pub const MOMENTARY_HOPS: usize = 4;
pub const SHORT_TERM_HOPS: usize = 30;
pub const HOP_DURATION_SECS: f64 = 0.1;

pub const STEREO_CHANNEL_WEIGHT_L: f64 = 1.0;
pub const STEREO_CHANNEL_WEIGHT_R: f64 = 1.0;

pub const SILENCE_FLOOR_LUFS: f64 = -120.0;
pub const SILENCE_FLOOR_DBTP: f64 = -120.0;
pub const SILENCE_FLOOR_DBFS: f64 = -120.0;

pub const DEFAULT_HISTORY_CAPACITY: usize = 600;
pub const DEFAULT_MAX_EXACT_GATE_BLOCKS: usize = 18_000;

pub const DEFAULT_TARGET_LOUDNESS_LUFS: f64 = -14.0;
pub const DEFAULT_MAX_MOMENTARY_LUFS: f64 = -8.0;
pub const DEFAULT_MAX_SHORT_TERM_LUFS: f64 = -11.0;
pub const DEFAULT_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
pub const DEFAULT_MAX_SAMPLE_PEAK_DBFS: f64 = -0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OversamplingFactor {
    #[default]
    X4,
    X8,
}

impl OversamplingFactor {
    pub const fn factor(self) -> usize {
        match self {
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessThresholds {
    pub target_lufs: f64,
    pub max_momentary_lufs: f64,
    pub max_short_term_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub max_sample_peak_dbfs: f64,
}

impl Default for LoudnessThresholds {
    fn default() -> Self {
        Self {
            target_lufs: DEFAULT_TARGET_LOUDNESS_LUFS,
            max_momentary_lufs: DEFAULT_MAX_MOMENTARY_LUFS,
            max_short_term_lufs: DEFAULT_MAX_SHORT_TERM_LUFS,
            max_true_peak_dbtp: DEFAULT_MAX_TRUE_PEAK_DBTP,
            max_sample_peak_dbfs: DEFAULT_MAX_SAMPLE_PEAK_DBFS,
        }
    }
}

impl LoudnessThresholds {
    pub fn validate(&self) -> Result<(), EbuR128MeterError> {
        let checks = [
            ("target_lufs", self.target_lufs),
            ("max_momentary_lufs", self.max_momentary_lufs),
            ("max_short_term_lufs", self.max_short_term_lufs),
            ("max_true_peak_dbtp", self.max_true_peak_dbtp),
            ("max_sample_peak_dbfs", self.max_sample_peak_dbfs),
        ];
        for (field, value) in checks {
            if !value.is_finite() {
                return Err(EbuR128MeterError::InvalidThreshold { field, value });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EbuR128MeterConfig {
    pub sample_rate_hz: f64,
    pub oversampling: OversamplingFactor,
    pub history_capacity: usize,
    pub max_exact_gate_blocks: usize,
    pub thresholds: LoudnessThresholds,
}

impl Default for EbuR128MeterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            oversampling: OversamplingFactor::X4,
            history_capacity: DEFAULT_HISTORY_CAPACITY,
            max_exact_gate_blocks: DEFAULT_MAX_EXACT_GATE_BLOCKS,
            thresholds: LoudnessThresholds::default(),
        }
    }
}

impl EbuR128MeterConfig {
    pub fn for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), EbuR128MeterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EbuR128MeterError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
                min_hz: MIN_SAMPLE_RATE_HZ,
                max_hz: MAX_SAMPLE_RATE_HZ,
            });
        }
        if self.history_capacity == 0 {
            return Err(EbuR128MeterError::InvalidHistoryCapacity);
        }
        if self.max_exact_gate_blocks == 0 {
            return Err(EbuR128MeterError::InvalidGateCapacity);
        }
        self.thresholds.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LoudnessExceedFlags {
    pub momentary_exceeded: bool,
    pub short_term_exceeded: bool,
    pub integrated_exceeded: bool,
    pub true_peak_exceeded: bool,
    pub sample_peak_exceeded: bool,
}

impl LoudnessExceedFlags {
    pub const fn any_exceeded(self) -> bool {
        self.momentary_exceeded
            || self.short_term_exceeded
            || self.integrated_exceeded
            || self.true_peak_exceeded
            || self.sample_peak_exceeded
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMeterSnapshot {
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub lra_lu: f64,
    pub true_peak_dbtp: f64,
    pub block_true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub plr_lu: f64,
    pub phase_correlation: f64,
    pub exceed_flags: LoudnessExceedFlags,
    pub processed_frames: u64,
    pub valid_integrated_blocks: u64,
    pub valid_lra_blocks: u64,
}

impl Default for LoudnessMeterSnapshot {
    fn default() -> Self {
        Self {
            momentary_lufs: SILENCE_FLOOR_LUFS,
            short_term_lufs: SILENCE_FLOOR_LUFS,
            integrated_lufs: SILENCE_FLOOR_LUFS,
            lra_lu: 0.0,
            true_peak_dbtp: SILENCE_FLOOR_DBTP,
            block_true_peak_dbtp: SILENCE_FLOOR_DBTP,
            sample_peak_dbfs: SILENCE_FLOOR_DBFS,
            plr_lu: 0.0,
            phase_correlation: 0.0,
            exceed_flags: LoudnessExceedFlags::default(),
            processed_frames: 0,
            valid_integrated_blocks: 0,
            valid_lra_blocks: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessHistorySample {
    pub timestamp_secs: f64,
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub true_peak_exceeded: bool,
}

impl Default for LoudnessHistorySample {
    fn default() -> Self {
        Self {
            timestamp_secs: 0.0,
            momentary_lufs: SILENCE_FLOOR_LUFS,
            short_term_lufs: SILENCE_FLOOR_LUFS,
            integrated_lufs: SILENCE_FLOOR_LUFS,
            true_peak_dbtp: SILENCE_FLOOR_DBTP,
            true_peak_exceeded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessHistoryRing {
    buffer: Vec<LoudnessHistorySample>,
    write_index: usize,
    len: usize,
}

impl LoudnessHistoryRing {
    pub fn new(capacity: usize) -> Result<Self, EbuR128MeterError> {
        if capacity == 0 {
            return Err(EbuR128MeterError::InvalidHistoryCapacity);
        }
        Ok(Self {
            buffer: vec![LoudnessHistorySample::default(); capacity],
            write_index: 0,
            len: 0,
        })
    }

    pub fn push(&mut self, sample: LoudnessHistorySample) {
        let cap = self.buffer.len();
        if cap == 0 {
            return;
        }
        self.buffer[self.write_index] = sample;
        self.write_index = (self.write_index + 1) % cap;
        if self.len < cap {
            self.len += 1;
        }
    }

    pub fn clear(&mut self) {
        self.buffer.fill(LoudnessHistorySample::default());
        self.write_index = 0;
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    pub fn get_chronological(&self, index: usize) -> Option<LoudnessHistorySample> {
        if index >= self.len || self.buffer.is_empty() {
            return None;
        }
        let cap = self.buffer.len();
        let start = if self.len == cap { self.write_index } else { 0 };
        let slot = (start + index) % cap;
        self.buffer.get(slot).copied()
    }

    pub fn latest(&self) -> Option<LoudnessHistorySample> {
        if self.len == 0 {
            return None;
        }
        self.get_chronological(self.len - 1)
    }

    pub fn copy_chronological_into(&self, dst: &mut [LoudnessHistorySample]) -> usize {
        let count = self.len.min(dst.len());
        let skip = self.len - count;
        for (i, out) in dst.iter_mut().take(count).enumerate() {
            if let Some(sample) = self.get_chronological(skip + i) {
                *out = sample;
            }
        }
        count
    }
}
