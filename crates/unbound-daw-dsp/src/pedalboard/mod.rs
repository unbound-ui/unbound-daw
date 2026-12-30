pub mod chain;
pub mod drive_fuzz;
pub mod modulation;
pub mod spring_trem_wah;

#[cfg(test)]
mod tests;

use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use crate::fx_delay_mod::{
    MAX_SAMPLE_RATE_HZ as MAX_PEDAL_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ as MIN_PEDAL_SAMPLE_RATE_HZ,
};

pub use chain::{PedalConfig, PedalEngine, PedalSlot, PedalboardChain};
pub use drive_fuzz::{FuzzParams, FuzzPedal, OverdriveParams, OverdrivePedal, Oversampler4x};
pub use modulation::{
    ChorusParams, ChorusPedal, FlangerParams, FlangerPedal, PhaserParams, PhaserPedal, PhaserStages,
};
pub use spring_trem_wah::{
    AutoWahDirection, AutoWahFilterMode, AutoWahParams, AutoWahPedal, SpringReverbParams,
    SpringReverbPedal, TremoloParams, TremoloPedal, TremoloWaveform,
};

pub const MAX_PEDAL_SLOTS: usize = 8;
pub const PEDAL_BYPASS_CROSSFADE_FRAMES: usize = 64;
pub const DEFAULT_PARAM_SMOOTH_TAU_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PedalKind {
    Overdrive,
    Fuzz,
    Chorus,
    Phaser,
    Flanger,
    SpringReverb,
    Tremolo,
    AutoWah,
}

impl PedalKind {
    pub const fn all() -> [Self; 8] {
        [
            Self::Overdrive,
            Self::Fuzz,
            Self::Chorus,
            Self::Phaser,
            Self::Flanger,
            Self::SpringReverb,
            Self::Tremolo,
            Self::AutoWah,
        ]
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Overdrive => "经典过载",
            Self::Fuzz => "复古法兹",
            Self::Chorus => "模拟合唱",
            Self::Phaser => "复古移相",
            Self::Flanger => "过零镶边",
            Self::SpringReverb => "弹簧混响",
            Self::Tremolo => "光电颤音",
            Self::AutoWah => "自动哇音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PedalZone {
    PreAmp,
    PostAmpLoop,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PedalboardError {
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("non-finite parameter '{field}': {value}")]
    NonFiniteParam { field: &'static str, value: f64 },
    #[error("parameter '{field}' value {value} out of range [{min}, {max}]")]
    OutOfRangeParam {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid pedal slot index {index} (capacity {max_slots})")]
    InvalidSlotIndex { index: usize, max_slots: usize },
    #[error("pedal slot {index} is empty")]
    EmptySlot { index: usize },
    #[error("pedalboard is full (capacity {max_slots})")]
    BoardFull { max_slots: usize },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("output buffer length mismatch: input={input_len}, output={output_len}")]
    OutputLengthMismatch { input_len: usize, output_len: usize },
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), PedalboardError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_PEDAL_SAMPLE_RATE_HZ..=MAX_PEDAL_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(PedalboardError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_finite(field: &'static str, value: f64) -> Result<(), PedalboardError> {
    if !value.is_finite() {
        return Err(PedalboardError::NonFiniteParam { field, value });
    }
    Ok(())
}

pub fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), PedalboardError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(PedalboardError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_stereo_buffers<T>(
    in_l: &[T],
    in_r: &[T],
    out_l: &[T],
    out_r: &[T],
) -> Result<(), PedalboardError> {
    if in_l.len() != in_r.len() {
        return Err(PedalboardError::BufferLengthMismatch {
            left_len: in_l.len(),
            right_len: in_r.len(),
        });
    }
    if out_l.len() != out_r.len() {
        return Err(PedalboardError::BufferLengthMismatch {
            left_len: out_l.len(),
            right_len: out_r.len(),
        });
    }
    if in_l.len() != out_l.len() {
        return Err(PedalboardError::OutputLengthMismatch {
            input_len: in_l.len(),
            output_len: out_l.len(),
        });
    }
    Ok(())
}

#[inline]
pub(crate) fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
pub(crate) fn soft_limit(x: f64) -> f64 {
    let limit = 1.5;
    limit * (x / limit).tanh()
}

#[inline]
pub(crate) fn equal_power_mix(dry: f64, wet: f64, mix: f64) -> f64 {
    let m = mix.clamp(0.0, 1.0);
    let angle = m * FRAC_PI_2;
    dry * angle.cos() + wet * angle.sin()
}
