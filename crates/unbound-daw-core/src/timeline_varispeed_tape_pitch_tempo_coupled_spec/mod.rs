use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_PERCENT: f64 = -50.0;
const MAX_PERCENT: f64 = 100.0;
const MIN_CENTS: f64 = -1200.0;
const MAX_CENTS: f64 = 1200.0;
const MIN_SEMITONES: f64 = -12.0;
const MAX_SEMITONES: f64 = 12.0;
const MIN_RATIO: f64 = 0.5;
const MAX_RATIO: f64 = 2.0;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarispeedMode {
    SpeedOnly,
    SpeedAndPitch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VarispeedExpression {
    Percent(f64),
    Cents(f64),
    Semitones(f64),
    TargetBpm { base_bpm: f64, target_bpm: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum VarispeedError {
    NonFiniteInput { field: &'static str },
    PercentOutOfRange { percent: f64 },
    CentsOutOfRange { cents: f64 },
    SemitonesOutOfRange { semitones: f64 },
    InvalidBpm { field: &'static str, bpm: f64 },
    RatioOutOfRange { ratio: f64 },
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidClipSpan { start_sample: u64, end_sample: u64 },
    SampleOverflow { value: f64 },
    InvalidMidiNote { note: u8 },
    InvalidMidiVelocity { velocity: u8 },
    InvalidMidiDuration { duration_ticks: u64 },
    MidiPitchOutOfRange { note_id: u64, shifted_note: i32 },
    MidiTimingOverflow { note_id: u64 },
}

impl fmt::Display for VarispeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "参数 {} 不是有限数值", field)
            }
            Self::PercentOutOfRange { percent } => {
                write!(f, "百分比 {} 超出允许范围 -50.0..=100.0", percent)
            }
            Self::CentsOutOfRange { cents } => {
                write!(f, "音分 {} 超出允许范围 -1200.0..=1200.0", cents)
            }
            Self::SemitonesOutOfRange { semitones } => {
                write!(f, "半音 {} 超出允许范围 -12.0..=12.0", semitones)
            }
            Self::InvalidBpm { field, bpm } => {
                write!(f, "速度参数 {} 必须为正有限数值，当前为 {}", field, bpm)
            }
            Self::RatioOutOfRange { ratio } => {
                write!(f, "变速比率 {} 超出允许范围 0.5..=2.0", ratio)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "基础采样率必须为正有限数值，当前为 {} Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidClipSpan {
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "片段采样区间无效，起始 {} 大于结束 {}",
                    start_sample, end_sample
                )
            }
            Self::SampleOverflow { value } => {
                write!(f, "采样点换算结果溢出或无效：{}", value)
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高 {} 超出有效范围 0..=127", note)
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(f, "MIDI 力度 {} 超出有效范围 0..=127", velocity)
            }
            Self::InvalidMidiDuration { duration_ticks } => {
                write!(f, "MIDI 音符时长必须大于 0，当前为 {}", duration_ticks)
            }
            Self::MidiPitchOutOfRange {
                note_id,
                shifted_note,
            } => {
                write!(
                    f,
                    "MIDI 音符 {} 移调后音高 {} 超出范围 0..=127",
                    note_id, shifted_note
                )
            }
            Self::MidiTimingOverflow { note_id } => {
                write!(f, "MIDI 音符 {} 重定时换算溢出", note_id)
            }
        }
    }
}

impl Error for VarispeedError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedState {
    pub mode: VarispeedMode,
    pub speed_ratio: f64,
    pub percent: f64,
    pub coupled_cents: f64,
    pub effective_pitch_cents: f64,
    pub effective_pitch_ratio: f64,
    pub effective_semitones: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedConversionSummary {
    pub speed_ratio: f64,
    pub percent: f64,
    pub cents: f64,
    pub semitones: f64,
    pub target_bpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveSampleRateResult {
    pub base_sample_rate_hz: f64,
    pub effective_sample_rate_hz: f64,
    pub speed_ratio: f64,
    pub pitch_ratio: f64,
    pub resampled_frame_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipSampleSpan {
    pub start_sample: u64,
    pub end_sample: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaledClipSpan {
    pub original_start_sample: u64,
    pub original_end_sample: u64,
    pub scaled_start_sample: u64,
    pub scaled_end_sample: u64,
    pub original_length_samples: u64,
    pub scaled_length_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetimedMidiNote {
    pub note_id: u64,
    pub original_note: u8,
    pub effective_note: u8,
    pub pitch_residual_cents: f64,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiRetimeReport {
    pub mode: VarispeedMode,
    pub speed_ratio: f64,
    pub notes: Vec<RetimedMidiNote>,
    pub unique_effective_pitches: BTreeSet<u8>,
    pub pitch_histogram: BTreeMap<u8, usize>,
}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, VarispeedError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(VarispeedError::NonFiniteInput { field })
    }
}

fn ensure_ratio_in_range(ratio: f64) -> Result<f64, VarispeedError> {
    ensure_finite(ratio, "speed_ratio")?;
    if ratio < MIN_RATIO - EPSILON || ratio > MAX_RATIO + EPSILON {
        return Err(VarispeedError::RatioOutOfRange { ratio });
    }
    Ok(ratio.clamp(MIN_RATIO, MAX_RATIO))
}

fn checked_round_u64(value: f64) -> Result<u64, VarispeedError> {
    if !value.is_finite() || value < 0.0 || value > u64::MAX as f64 {
        return Err(VarispeedError::SampleOverflow { value });
    }
    let rounded = value.round();
    if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
        return Err(VarispeedError::SampleOverflow { value: rounded });
    }
    Ok(rounded as u64)
}

pub fn percent_to_ratio(percent: f64) -> Result<f64, VarispeedError> {
    ensure_finite(percent, "percent")?;
    if percent < MIN_PERCENT || percent > MAX_PERCENT {
        return Err(VarispeedError::PercentOutOfRange { percent });
    }
    ensure_ratio_in_range(1.0 + percent / 100.0)
}

pub fn ratio_to_percent(ratio: f64) -> Result<f64, VarispeedError> {
    let clamped = ensure_ratio_in_range(ratio)?;
    Ok((clamped - 1.0) * 100.0)
}

pub fn cents_to_ratio(cents: f64) -> Result<f64, VarispeedError> {
    ensure_finite(cents, "cents")?;
    if cents < MIN_CENTS || cents > MAX_CENTS {
        return Err(VarispeedError::CentsOutOfRange { cents });
    }
    let ratio = 2.0_f64.powf(cents / CENTS_PER_OCTAVE);
    ensure_ratio_in_range(ratio)
}

pub fn ratio_to_cents(ratio: f64) -> Result<f64, VarispeedError> {
    let clamped = ensure_ratio_in_range(ratio)?;
    Ok(CENTS_PER_OCTAVE * clamped.log2())
}

pub fn semitones_to_cents(semitones: f64) -> Result<f64, VarispeedError> {
    ensure_finite(semitones, "semitones")?;
    if semitones < MIN_SEMITONES || semitones > MAX_SEMITONES {
        return Err(VarispeedError::SemitonesOutOfRange { semitones });
    }
    Ok(semitones * CENTS_PER_SEMITONE)
}

pub fn cents_to_semitones(cents: f64) -> Result<f64, VarispeedError> {
    ensure_finite(cents, "cents")?;
    if cents < MIN_CENTS || cents > MAX_CENTS {
        return Err(VarispeedError::CentsOutOfRange { cents });
    }
    Ok(cents / CENTS_PER_SEMITONE)
}

pub fn bpm_to_ratio(base_bpm: f64, target_bpm: f64) -> Result<f64, VarispeedError> {
    if !base_bpm.is_finite() || base_bpm <= 0.0 {
        return Err(VarispeedError::InvalidBpm {
            field: "base_bpm",
            bpm: base_bpm,
        });
    }
    if !target_bpm.is_finite() || target_bpm <= 0.0 {
        return Err(VarispeedError::InvalidBpm {
            field: "target_bpm",
            bpm: target_bpm,
        });
    }
    ensure_ratio_in_range(target_bpm / base_bpm)
}

pub fn ratio_to_bpm(base_bpm: f64, ratio: f64) -> Result<f64, VarispeedError> {
    if !base_bpm.is_finite() || base_bpm <= 0.0 {
        return Err(VarispeedError::InvalidBpm {
            field: "base_bpm",
            bpm: base_bpm,
        });
    }
    let clamped = ensure_ratio_in_range(ratio)?;
    let target = base_bpm * clamped;
    ensure_finite(target, "target_bpm")
}

pub fn expression_to_ratio(expression: VarispeedExpression) -> Result<f64, VarispeedError> {
    match expression {
        VarispeedExpression::Percent(percent) => percent_to_ratio(percent),
        VarispeedExpression::Cents(cents) => cents_to_ratio(cents),
        VarispeedExpression::Semitones(semitones) => {
            let cents = semitones_to_cents(semitones)?;
            cents_to_ratio(cents)
        }
        VarispeedExpression::TargetBpm {
            base_bpm,
            target_bpm,
        } => bpm_to_ratio(base_bpm, target_bpm),
    }
}

pub fn convert_expression(
    expression: VarispeedExpression,
    base_bpm: f64,
) -> Result<VarispeedConversionSummary, VarispeedError> {
    let speed_ratio = expression_to_ratio(expression)?;
    let percent = ratio_to_percent(speed_ratio)?;
    let cents = ratio_to_cents(speed_ratio)?;
    let semitones = cents_to_semitones(cents)?;
    let target_bpm = ratio_to_bpm(base_bpm, speed_ratio)?;
    Ok(VarispeedConversionSummary {
        speed_ratio,
        percent,
        cents,
        semitones,
        target_bpm,
    })
}

pub fn evaluate_varispeed_state(
    mode: VarispeedMode,
    expression: VarispeedExpression,
) -> Result<VarispeedState, VarispeedError> {
    let speed_ratio = expression_to_ratio(expression)?;
    let percent = ratio_to_percent(speed_ratio)?;
    let coupled_cents = ratio_to_cents(speed_ratio)?;
    let (effective_pitch_cents, effective_pitch_ratio) = match mode {
        VarispeedMode::SpeedOnly => (0.0, 1.0),
        VarispeedMode::SpeedAndPitch => (coupled_cents, speed_ratio),
    };
    let effective_semitones = effective_pitch_cents / CENTS_PER_SEMITONE;
    Ok(VarispeedState {
        mode,
        speed_ratio,
        percent,
        coupled_cents,
        effective_pitch_cents,
        effective_pitch_ratio,
        effective_semitones,
    })
}

pub fn calculate_effective_sample_rate(
    base_sample_rate_hz: f64,
    original_frame_count: u64,
    state: &VarispeedState,
) -> Result<EffectiveSampleRateResult, VarispeedError> {
    if !base_sample_rate_hz.is_finite() || base_sample_rate_hz <= 0.0 {
        return Err(VarispeedError::InvalidSampleRate {
            sample_rate_hz: base_sample_rate_hz,
        });
    }
    let speed_ratio = ensure_ratio_in_range(state.speed_ratio)?;
    let effective_sample_rate_hz = ensure_finite(
        base_sample_rate_hz * speed_ratio,
        "effective_sample_rate_hz",
    )?;
    let pitch_ratio = match state.mode {
        VarispeedMode::SpeedOnly => 1.0,
        VarispeedMode::SpeedAndPitch => speed_ratio,
    };
    let resampled_frame_count = checked_round_u64(original_frame_count as f64 / speed_ratio)?;
    Ok(EffectiveSampleRateResult {
        base_sample_rate_hz,
        effective_sample_rate_hz,
        speed_ratio,
        pitch_ratio,
        resampled_frame_count,
    })
}

pub fn scale_clip_sample_span(
    span: ClipSampleSpan,
    speed_ratio: f64,
    anchor_at_start: bool,
) -> Result<ScaledClipSpan, VarispeedError> {
    if span.end_sample < span.start_sample {
        return Err(VarispeedError::InvalidClipSpan {
            start_sample: span.start_sample,
            end_sample: span.end_sample,
        });
    }
    let ratio = ensure_ratio_in_range(speed_ratio)?;
    let original_length_samples = span.end_sample - span.start_sample;
    let scaled_length_samples = checked_round_u64(original_length_samples as f64 / ratio)?;
    let scaled_start_sample = if anchor_at_start {
        span.start_sample
    } else {
        checked_round_u64(span.start_sample as f64 / ratio)?
    };
    let scaled_end_sample = scaled_start_sample
        .checked_add(scaled_length_samples)
        .ok_or(VarispeedError::SampleOverflow {
            value: scaled_start_sample as f64 + scaled_length_samples as f64,
        })?;
    Ok(ScaledClipSpan {
        original_start_sample: span.start_sample,
        original_end_sample: span.end_sample,
        scaled_start_sample,
        scaled_end_sample,
        original_length_samples,
        scaled_length_samples,
    })
}

pub fn retime_midi_notes(
    notes: &[MidiNoteEvent],
    state: &VarispeedState,
) -> Result<MidiRetimeReport, VarispeedError> {
    let speed_ratio = ensure_ratio_in_range(state.speed_ratio)?;
    let pitch_shift_cents = match state.mode {
        VarispeedMode::SpeedOnly => 0.0,
        VarispeedMode::SpeedAndPitch => ratio_to_cents(speed_ratio)?,
    };
    let shift_semitones = pitch_shift_cents / CENTS_PER_SEMITONE;
    let rounded_semitones = shift_semitones.round() as i32;
    let residual_cents = (shift_semitones - rounded_semitones as f64) * CENTS_PER_SEMITONE;

    let mut retimed = Vec::with_capacity(notes.len());
    let mut unique_effective_pitches = BTreeSet::new();
    let mut pitch_histogram = BTreeMap::new();

    for event in notes {
        if event.note > 127 {
            return Err(VarispeedError::InvalidMidiNote { note: event.note });
        }
        if event.velocity > 127 {
            return Err(VarispeedError::InvalidMidiVelocity {
                velocity: event.velocity,
            });
        }
        if event.duration_ticks == 0 {
            return Err(VarispeedError::InvalidMidiDuration {
                duration_ticks: event.duration_ticks,
            });
        }

        let shifted_note = event.note as i32 + rounded_semitones;
        if !(0..=127).contains(&shifted_note) {
            return Err(VarispeedError::MidiPitchOutOfRange {
                note_id: event.note_id,
                shifted_note,
            });
        }
        let effective_note = shifted_note as u8;

        let scaled_start =
            checked_round_u64(event.start_tick as f64 / speed_ratio).map_err(|_| {
                VarispeedError::MidiTimingOverflow {
                    note_id: event.note_id,
                }
            })?;
        let raw_duration =
            checked_round_u64(event.duration_ticks as f64 / speed_ratio).map_err(|_| {
                VarispeedError::MidiTimingOverflow {
                    note_id: event.note_id,
                }
            })?;
        let scaled_duration = raw_duration.max(1);

        unique_effective_pitches.insert(effective_note);
        *pitch_histogram.entry(effective_note).or_insert(0) += 1;

        retimed.push(RetimedMidiNote {
            note_id: event.note_id,
            original_note: event.note,
            effective_note,
            pitch_residual_cents: residual_cents,
            velocity: event.velocity,
            start_tick: scaled_start,
            duration_ticks: scaled_duration,
        });
    }

    Ok(MidiRetimeReport {
        mode: state.mode,
        speed_ratio,
        notes: retimed,
        unique_effective_pitches,
        pitch_histogram,
    })
}

pub fn round_trip_max_error_cents(sample_cents: &[f64]) -> Result<f64, VarispeedError> {
    let mut max_err = 0.0_f64;
    for &cents in sample_cents {
        let ratio = cents_to_ratio(cents)?;
        let recovered = ratio_to_cents(ratio)?;
        let err = (recovered - cents).abs();
        if err > max_err {
            max_err = err;
        }
    }
    Ok(max_err)
}

#[cfg(test)]
mod tests;
