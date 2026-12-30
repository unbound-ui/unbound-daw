use crate::mpe_expression::{
    DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES, MAX_PITCH_BEND_SEMITONES, MIN_PITCH_BEND_SEMITONES,
};

use super::error::ScalaExchangeError;

pub const MIN_MPE_BEND_RANGE_SEMITONES: u8 = 1;
pub const MAX_MPE_BEND_RANGE_SEMITONES: u8 = 96;
pub const DEFAULT_SCALA_MPE_BEND_RANGE_SEMITONES: u8 = DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES;
pub const MPE_PITCH_BEND_CENTER: u16 = 8192;
pub const MPE_PITCH_BEND_MAX: u16 = 16383;
const MPE_PITCH_BEND_HALF_SPAN: f64 = 8192.0;
const MPE_A4_MIDI_KEY: f64 = 69.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeMicrotonalBend {
    pub base_midi_key: u8,
    pub pitch_bend_14bit: u16,
    pub pitch_bend_range_semitones: u8,
    pub residual_error_cents: f64,
}

#[must_use]
pub fn is_within_default_mpe_bend_limits(semitones: f64) -> bool {
    semitones.is_finite()
        && (MIN_PITCH_BEND_SEMITONES..=MAX_PITCH_BEND_SEMITONES).contains(&semitones)
}

pub fn compute_mpe_bend_for_freq(
    target_freq_hz: f64,
    reference_a4_hz: f64,
    pitch_bend_range_semitones: u8,
) -> Result<MpeMicrotonalBend, ScalaExchangeError> {
    if !target_freq_hz.is_finite() || target_freq_hz <= 0.0 {
        return Err(ScalaExchangeError::InvalidFrequency {
            freq_hz: target_freq_hz,
            message: "目标频率必须为有限正数".to_string(),
        });
    }
    if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0 {
        return Err(ScalaExchangeError::InvalidFrequency {
            freq_hz: reference_a4_hz,
            message: "A4 参考频率必须为有限正数".to_string(),
        });
    }
    if !(MIN_MPE_BEND_RANGE_SEMITONES..=MAX_MPE_BEND_RANGE_SEMITONES)
        .contains(&pitch_bend_range_semitones)
    {
        return Err(ScalaExchangeError::InvalidMpeParameter {
            message: format!(
                "MPE 弯音范围必须在 {MIN_MPE_BEND_RANGE_SEMITONES}..={MAX_MPE_BEND_RANGE_SEMITONES} 半音内，实际为 {pitch_bend_range_semitones}"
            ),
        });
    }

    let midi_float = MPE_A4_MIDI_KEY + 12.0 * (target_freq_hz / reference_a4_hz).log2();
    let base_key_f = midi_float.round().clamp(0.0, 127.0);
    let base_midi_key = base_key_f as u8;
    let delta_semitones = midi_float - base_key_f;
    let range_f = f64::from(pitch_bend_range_semitones);
    if delta_semitones.abs() > range_f {
        return Err(ScalaExchangeError::InvalidFrequency {
            freq_hz: target_freq_hz,
            message: format!(
                "目标频率相对最近 MIDI 键 {base_midi_key} 的偏差 {delta_semitones:.3} 半音超出弯音范围 ±{pitch_bend_range_semitones}"
            ),
        });
    }

    let raw_bend =
        MPE_PITCH_BEND_HALF_SPAN + (delta_semitones / range_f) * MPE_PITCH_BEND_HALF_SPAN;
    let pitch_bend_14bit = raw_bend.round().clamp(0.0, f64::from(MPE_PITCH_BEND_MAX)) as u16;
    let actual_cents = ((f64::from(pitch_bend_14bit) - MPE_PITCH_BEND_HALF_SPAN)
        / MPE_PITCH_BEND_HALF_SPAN)
        * range_f
        * 100.0;
    let delta_cents = delta_semitones * 100.0;
    let residual_error_cents = actual_cents - delta_cents;

    Ok(MpeMicrotonalBend {
        base_midi_key,
        pitch_bend_14bit,
        pitch_bend_range_semitones,
        residual_error_cents,
    })
}

#[must_use]
pub fn recommended_mpe_bend_range_for_cent_precision(
    max_deviation_cents: f64,
    target_error_cents: f64,
) -> u8 {
    let min_required = if max_deviation_cents.is_finite() && max_deviation_cents > 0.0 {
        (max_deviation_cents.abs() / 100.0).ceil().clamp(
            f64::from(MIN_MPE_BEND_RANGE_SEMITONES),
            f64::from(MAX_MPE_BEND_RANGE_SEMITONES),
        ) as u8
    } else {
        MIN_MPE_BEND_RANGE_SEMITONES
    };

    if !target_error_cents.is_finite() || target_error_cents <= 0.0 {
        return min_required;
    }

    let max_for_precision = ((target_error_cents.abs() * (MPE_PITCH_BEND_HALF_SPAN * 2.0)) / 100.0)
        .floor()
        .clamp(
            f64::from(MIN_MPE_BEND_RANGE_SEMITONES),
            f64::from(MAX_MPE_BEND_RANGE_SEMITONES),
        ) as u8;

    if min_required <= max_for_precision {
        min_required
    } else {
        min_required.min(MAX_MPE_BEND_RANGE_SEMITONES)
    }
}
