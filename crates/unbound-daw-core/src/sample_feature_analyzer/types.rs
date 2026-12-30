use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_CHANNELS: u16 = 1;
pub const MAX_CHANNELS: u16 = 32;
pub const MIN_ALLOWED_BPM: f32 = 20.0;
pub const MAX_ALLOWED_BPM: f32 = 300.0;
pub const DEFAULT_MIN_BPM: f32 = 60.0;
pub const DEFAULT_MAX_BPM: f32 = 200.0;
pub const DEFAULT_TRANSIENT_SENSITIVITY: f32 = 0.5;
pub const DEFAULT_MIN_TRANSIENT_GAP_MS: f32 = 35.0;
pub const DEFAULT_MAX_TRANSIENTS: usize = 256;
pub const SILENCE_FLOOR_DB: f32 = -120.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureAnalysisConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub min_bpm: f32,
    pub max_bpm: f32,
    pub transient_sensitivity: f32,
    pub min_transient_gap_ms: f32,
    pub max_transients: usize,
}

impl FeatureAnalysisConfig {
    pub fn new(sample_rate_hz: u32, channels: u16) -> Self {
        Self {
            sample_rate_hz,
            channels,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            transient_sensitivity: DEFAULT_TRANSIENT_SENSITIVITY,
            min_transient_gap_ms: DEFAULT_MIN_TRANSIENT_GAP_MS,
            max_transients: DEFAULT_MAX_TRANSIENTS,
        }
    }

    pub fn validate(&self) -> Result<(), FeatureAnalyzerError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FeatureAnalyzerError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channels < MIN_CHANNELS || self.channels > MAX_CHANNELS {
            return Err(FeatureAnalyzerError::InvalidChannelCount(self.channels));
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_ALLOWED_BPM
            || self.max_bpm > MAX_ALLOWED_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(FeatureAnalyzerError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.transient_sensitivity.is_finite()
            || self.transient_sensitivity < 0.0
            || self.transient_sensitivity > 1.0
        {
            return Err(FeatureAnalyzerError::InvalidConfigValue {
                field: "transient_sensitivity",
                value: self.transient_sensitivity,
            });
        }
        if !self.min_transient_gap_ms.is_finite() || self.min_transient_gap_ms < 1.0 {
            return Err(FeatureAnalyzerError::InvalidConfigValue {
                field: "min_transient_gap_ms",
                value: self.min_transient_gap_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransientMarker {
    pub sample_frame: usize,
    pub time_ms: f32,
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMeasurement {
    pub integrated_lufs: f32,
    pub sample_peak_dbfs: f32,
    pub true_peak_dbfs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralProfile {
    pub centroid_hz: f32,
    pub brightness_norm: f32,
    pub spectral_flatness: f32,
    pub low_energy_ratio: f32,
    pub mid_energy_ratio: f32,
    pub high_energy_ratio: f32,
    pub punch_norm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KeyEstimate {
    pub pitch_class: u8,
    pub is_minor: bool,
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoEstimate {
    pub bpm: f32,
    pub confidence: f32,
    pub periodicity_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoopClassification {
    pub is_loop: bool,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleAudioFeatures {
    pub duration_ms: u32,
    pub bpm: f32,
    pub bpm_confidence: f32,
    pub key_pitch_class: u8,
    pub key_is_minor: bool,
    pub key_confidence: f32,
    pub integrated_lufs: f32,
    pub peak_dbfs: f32,
    pub is_loop: bool,
    pub loop_confidence: f32,
    pub brightness_norm: f32,
    pub punch_norm: f32,
    pub spectral_flatness: f32,
    pub transients: Vec<TransientMarker>,
    pub auto_tags: BTreeSet<String>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FeatureAnalyzerError {
    #[error("input PCM buffer is empty")]
    EmptyInput,
    #[error("invalid sample rate {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid channel count {0}")]
    InvalidChannelCount(u16),
    #[error("interleaved PCM length {samples} is not divisible by {channels} channels")]
    MisalignedInterleavedBuffer { samples: usize, channels: u16 },
    #[error("invalid BPM range [{min_bpm}, {max_bpm}]")]
    InvalidBpmRange { min_bpm: f32, max_bpm: f32 },
    #[error("invalid config value for {field}: {value}")]
    InvalidConfigValue { field: &'static str, value: f32 },
    #[error("non-finite sample detected at index {index}")]
    NonFiniteInput { index: usize },
}

pub fn pitch_class_slug(pitch_class: u8) -> &'static str {
    match pitch_class % 12 {
        0 => "c",
        1 => "c-sharp",
        2 => "d",
        3 => "d-sharp",
        4 => "e",
        5 => "f",
        6 => "f-sharp",
        7 => "g",
        8 => "g-sharp",
        9 => "a",
        10 => "a-sharp",
        _ => "b",
    }
}
