use std::error::Error;
use std::fmt;

const MAX_NOTE_COUNT: usize = 64;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_SPREAD_MS: f64 = 0.0;
const MAX_SPREAD_MS: f64 = 2000.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9600;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const MIN_VELOCITY_TAPER: f64 = -0.8;
const MAX_VELOCITY_TAPER: f64 = 0.8;
const MIN_CURVE_GAMMA: f64 = 0.25;
const MAX_CURVE_GAMMA: f64 = 4.0;
const MIN_ANCHOR_OFFSET_MS: f64 = -1000.0;
const MAX_ANCHOR_OFFSET_MS: f64 = 1000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpreadDirection {
    Upward,
    Downward,
    CenterOutward,
    EdgesInward,
    Alternating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpreadCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentStyle {
    ConcertHarp,
    CelticHarp,
    PizzicatoStrings,
    AcousticStrum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarpSpreadError {
    EmptyNotes,
    TooManyNotes,
    InvalidPitch,
    InvalidVelocity,
    InvalidDuration,
    InvalidSpreadMs,
    InvalidTempoBpm,
    InvalidPpq,
    InvalidSampleRate,
    InvalidVelocityTaper,
    InvalidHumanizeAmount,
    InvalidCurveGamma,
    InvalidAnchorOffset,
    InvalidCurvePosition,
    NumericOverflow,
}

impl fmt::Display for HarpSpreadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyNotes => "输入音符列表不能为空",
            Self::TooManyNotes => "输入音符数量超过竖琴与拨奏扩散上限",
            Self::InvalidPitch => "音高超出标准音符范围零至一百二十七",
            Self::InvalidVelocity => "力度超出标准音符范围一至一百二十七",
            Self::InvalidDuration => "音符时值必须大于零",
            Self::InvalidSpreadMs => "扫弦扩散总时长必须在零至两千毫秒之间",
            Self::InvalidTempoBpm => "速度必须在每分钟二十至四百拍之间",
            Self::InvalidPpq => "每拍分辨率必须在二十四至九千六百之间",
            Self::InvalidSampleRate => "采样率必须在八千至三十八万四千赫兹之间",
            Self::InvalidVelocityTaper => "力度衰减系数必须在负零点八至零点八之间",
            Self::InvalidHumanizeAmount => "人性化抖动比例必须在零至零点五之间",
            Self::InvalidCurveGamma => "曲线指数系数必须在零点二五至四点零之间",
            Self::InvalidAnchorOffset => "锚点偏移时长必须在负一千至一千毫秒之间",
            Self::InvalidCurvePosition => "归一化曲线位置必须在零至一点零之间",
            Self::NumericOverflow => "时间扩散计算发生数值溢出或非有限值",
        };
        f.write_str(message)
    }
}

impl Error for HarpSpreadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputNote {
    pub pitch: u8,
    pub velocity: u8,
    pub duration_ticks: u32,
    pub string_index: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarpSpreadConfig {
    pub direction: SpreadDirection,
    pub curve: SpreadCurve,
    pub style: InstrumentStyle,
    pub total_spread_ms: f64,
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub velocity_taper: f64,
    pub curve_gamma: f64,
    pub humanize_amount: f64,
    pub seed: u64,
    pub anchor_offset_ms: f64,
    pub keep_chord_end_aligned: bool,
    pub min_note_duration_ticks: u32,
}

impl HarpSpreadConfig {
    pub fn default_for_style(style: InstrumentStyle) -> Self {
        match style {
            InstrumentStyle::ConcertHarp => Self {
                direction: SpreadDirection::Upward,
                curve: SpreadCurve::SCurve,
                style,
                total_spread_ms: 95.0,
                tempo_bpm: 120.0,
                ppq: 480,
                sample_rate_hz: 48000,
                velocity_taper: -0.18,
                curve_gamma: 1.35,
                humanize_amount: 0.08,
                seed: 0x51a7_42c0_19de_0001,
                anchor_offset_ms: 0.0,
                keep_chord_end_aligned: true,
                min_note_duration_ticks: 30,
            },
            InstrumentStyle::CelticHarp => Self {
                direction: SpreadDirection::Upward,
                curve: SpreadCurve::Logarithmic,
                style,
                total_spread_ms: 72.0,
                tempo_bpm: 112.0,
                ppq: 480,
                sample_rate_hz: 48000,
                velocity_taper: -0.12,
                curve_gamma: 1.15,
                humanize_amount: 0.1,
                seed: 0x51a7_42c0_19de_0002,
                anchor_offset_ms: 0.0,
                keep_chord_end_aligned: true,
                min_note_duration_ticks: 24,
            },
            InstrumentStyle::PizzicatoStrings => Self {
                direction: SpreadDirection::Upward,
                curve: SpreadCurve::Exponential,
                style,
                total_spread_ms: 42.0,
                tempo_bpm: 120.0,
                ppq: 480,
                sample_rate_hz: 48000,
                velocity_taper: 0.05,
                curve_gamma: 1.4,
                humanize_amount: 0.12,
                seed: 0x51a7_42c0_19de_0003,
                anchor_offset_ms: 0.0,
                keep_chord_end_aligned: false,
                min_note_duration_ticks: 16,
            },
            InstrumentStyle::AcousticStrum => Self {
                direction: SpreadDirection::Upward,
                curve: SpreadCurve::Linear,
                style,
                total_spread_ms: 36.0,
                tempo_bpm: 120.0,
                ppq: 480,
                sample_rate_hz: 48000,
                velocity_taper: -0.08,
                curve_gamma: 1.0,
                humanize_amount: 0.06,
                seed: 0x51a7_42c0_19de_0004,
                anchor_offset_ms: 0.0,
                keep_chord_end_aligned: true,
                min_note_duration_ticks: 20,
            },
        }
    }

    pub fn validate(&self) -> Result<(), HarpSpreadError> {
        if !self.total_spread_ms.is_finite()
            || self.total_spread_ms < MIN_SPREAD_MS
            || self.total_spread_ms > MAX_SPREAD_MS
        {
            return Err(HarpSpreadError::InvalidSpreadMs);
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(HarpSpreadError::InvalidTempoBpm);
        }
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(HarpSpreadError::InvalidPpq);
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(HarpSpreadError::InvalidSampleRate);
        }
        if !self.velocity_taper.is_finite()
            || self.velocity_taper < MIN_VELOCITY_TAPER
            || self.velocity_taper > MAX_VELOCITY_TAPER
        {
            return Err(HarpSpreadError::InvalidVelocityTaper);
        }
        if !self.humanize_amount.is_finite()
            || self.humanize_amount < 0.0
            || self.humanize_amount > 0.5
        {
            return Err(HarpSpreadError::InvalidHumanizeAmount);
        }
        if !self.curve_gamma.is_finite()
            || self.curve_gamma < MIN_CURVE_GAMMA
            || self.curve_gamma > MAX_CURVE_GAMMA
        {
            return Err(HarpSpreadError::InvalidCurveGamma);
        }
        if !self.anchor_offset_ms.is_finite()
            || self.anchor_offset_ms < MIN_ANCHOR_OFFSET_MS
            || self.anchor_offset_ms > MAX_ANCHOR_OFFSET_MS
        {
            return Err(HarpSpreadError::InvalidAnchorOffset);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlannedSpreadNote {
    pub pitch: u8,
    pub velocity: u8,
    pub string_order: usize,
    pub original_index: usize,
    pub onset_offset_ms: f64,
    pub onset_offset_ticks: i64,
    pub onset_offset_samples: i64,
    pub duration_ticks: u32,
    pub accent_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarpSpreadPlan {
    pub notes: Vec<PlannedSpreadNote>,
    pub total_span_ms: f64,
    pub total_span_ticks: i64,
    pub total_span_samples: i64,
    pub direction: SpreadDirection,
    pub curve: SpreadCurve,
    pub style: InstrumentStyle,
    pub checksum: u64,
}

pub fn validate_notes(notes: &[InputNote]) -> Result<(), HarpSpreadError> {
    if notes.is_empty() {
        return Err(HarpSpreadError::EmptyNotes);
    }
    if notes.len() > MAX_NOTE_COUNT {
        return Err(HarpSpreadError::TooManyNotes);
    }
    for note in notes {
        if note.pitch > MAX_MIDI_PITCH {
            return Err(HarpSpreadError::InvalidPitch);
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(HarpSpreadError::InvalidVelocity);
        }
        if note.duration_ticks == 0 {
            return Err(HarpSpreadError::InvalidDuration);
        }
    }
    Ok(())
}

pub fn evaluate_spread_curve(
    t: f64,
    curve: SpreadCurve,
    gamma: f64,
) -> Result<f64, HarpSpreadError> {
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(HarpSpreadError::InvalidCurvePosition);
    }
    if !gamma.is_finite() || gamma < MIN_CURVE_GAMMA || gamma > MAX_CURVE_GAMMA {
        return Err(HarpSpreadError::InvalidCurveGamma);
    }
    let raw = match curve {
        SpreadCurve::Linear => t,
        SpreadCurve::Exponential => t.powf(gamma),
        SpreadCurve::Logarithmic => 1.0 - (1.0 - t).powf(gamma),
        SpreadCurve::SCurve => {
            let smooth = t * t * (3.0 - 2.0 * t);
            smooth.powf(gamma)
        }
    };
    if !raw.is_finite() {
        return Err(HarpSpreadError::NumericOverflow);
    }
    Ok(raw.clamp(0.0, 1.0))
}

pub fn ms_to_ticks(ms: f64, tempo_bpm: f64, ppq: u32) -> Result<i64, HarpSpreadError> {
    if !ms.is_finite() {
        return Err(HarpSpreadError::NumericOverflow);
    }
    if !tempo_bpm.is_finite() || tempo_bpm < MIN_TEMPO_BPM || tempo_bpm > MAX_TEMPO_BPM {
        return Err(HarpSpreadError::InvalidTempoBpm);
    }
    if ppq < MIN_PPQ || ppq > MAX_PPQ {
        return Err(HarpSpreadError::InvalidPpq);
    }
    let beats_per_ms = tempo_bpm / 60_000.0;
    let ticks = ms * beats_per_ms * f64::from(ppq);
    if !ticks.is_finite() || ticks < i64::MIN as f64 || ticks > i64::MAX as f64 {
        return Err(HarpSpreadError::NumericOverflow);
    }
    Ok(ticks.round() as i64)
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> Result<i64, HarpSpreadError> {
    if !ms.is_finite() {
        return Err(HarpSpreadError::NumericOverflow);
    }
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(HarpSpreadError::InvalidSampleRate);
    }
    let samples = ms * f64::from(sample_rate_hz) / 1000.0;
    if !samples.is_finite() || samples < i64::MIN as f64 || samples > i64::MAX as f64 {
        return Err(HarpSpreadError::NumericOverflow);
    }
    Ok(samples.round() as i64)
}

pub fn order_note_indices(notes: &[InputNote], direction: SpreadDirection) -> Vec<usize> {
    let mut base: Vec<usize> = (0..notes.len()).collect();
    base.sort_by(|&a, &b| {
        let key_a = (
            notes[a].string_index.unwrap_or(notes[a].pitch),
            notes[a].pitch,
            a,
        );
        let key_b = (
            notes[b].string_index.unwrap_or(notes[b].pitch),
            notes[b].pitch,
            b,
        );
        key_a.cmp(&key_b)
    });

    match direction {
        SpreadDirection::Upward => base,
        SpreadDirection::Downward => {
            base.reverse();
            base
        }
        SpreadDirection::CenterOutward => {
            let len = base.len();
            let mut result = Vec::with_capacity(len);
            if len == 0 {
                return result;
            }
            let mid = (len - 1) / 2;
            result.push(base[mid]);
            let mut step = 1usize;
            while result.len() < len {
                if mid + step < len {
                    result.push(base[mid + step]);
                }
                if step <= mid {
                    result.push(base[mid - step]);
                }
                step += 1;
            }
            result
        }
        SpreadDirection::EdgesInward => {
            let len = base.len();
            let mut result = Vec::with_capacity(len);
            if len == 0 {
                return result;
            }
            let mut left = 0usize;
            let mut right = len - 1;
            while left <= right {
                result.push(base[left]);
                if left < right {
                    result.push(base[right]);
                }
                left += 1;
                if right == 0 {
                    break;
                }
                right -= 1;
            }
            result
        }
        SpreadDirection::Alternating => {
            let mut evens = Vec::with_capacity(base.len().div_ceil(2));
            let mut odds = Vec::with_capacity(base.len() / 2);
            for (pos, idx) in base.into_iter().enumerate() {
                if pos % 2 == 0 {
                    evens.push(idx);
                } else {
                    odds.push(idx);
                }
            }
            evens.extend(odds);
            evens
        }
    }
}

pub fn compute_deterministic_jitter(seed: u64, index: usize, amount: f64) -> f64 {
    if amount <= 0.0 || !amount.is_finite() {
        return 0.0;
    }
    let mut state = seed
        .wrapping_add((index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .wrapping_add(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    state ^= state >> 31;
    let unit = (state as f64) / (u64::MAX as f64);
    (unit * 2.0 - 1.0) * amount
}

fn style_accent_multiplier(style: InstrumentStyle, normalized_pos: f64) -> f64 {
    match style {
        InstrumentStyle::ConcertHarp => 1.0 + 0.08 * (1.0 - (normalized_pos - 0.5).abs() * 2.0),
        InstrumentStyle::CelticHarp => 1.0 + 0.05 * (1.0 - normalized_pos),
        InstrumentStyle::PizzicatoStrings => 1.0 + 0.1 * normalized_pos,
        InstrumentStyle::AcousticStrum => 1.0 + 0.06 * (1.0 - normalized_pos),
    }
}

fn direction_code(direction: SpreadDirection) -> u8 {
    match direction {
        SpreadDirection::Upward => 1,
        SpreadDirection::Downward => 2,
        SpreadDirection::CenterOutward => 3,
        SpreadDirection::EdgesInward => 4,
        SpreadDirection::Alternating => 5,
    }
}

fn curve_code(curve: SpreadCurve) -> u8 {
    match curve {
        SpreadCurve::Linear => 1,
        SpreadCurve::Exponential => 2,
        SpreadCurve::Logarithmic => 3,
        SpreadCurve::SCurve => 4,
    }
}

fn style_code(style: InstrumentStyle) -> u8 {
    match style {
        InstrumentStyle::ConcertHarp => 1,
        InstrumentStyle::CelticHarp => 2,
        SpreadStyleAlias::PizzicatoStrings => 3,
        InstrumentStyle::AcousticStrum => 4,
    }
}

type SpreadStyleAlias = InstrumentStyle;

fn hash_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn compute_plan_checksum(
    notes: &[PlannedSpreadNote],
    direction: SpreadDirection,
    curve: SpreadCurve,
    style: InstrumentStyle,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = hash_bytes(
        hash,
        &[
            direction_code(direction),
            curve_code(curve),
            style_code(style),
        ],
    );
    for note in notes {
        hash = hash_bytes(hash, &[note.pitch, note.velocity]);
        hash = hash_bytes(hash, &(note.string_order as u64).to_le_bytes());
        hash = hash_bytes(hash, &(note.original_index as u64).to_le_bytes());
        hash = hash_bytes(hash, &note.onset_offset_ticks.to_le_bytes());
        hash = hash_bytes(hash, &note.onset_offset_samples.to_le_bytes());
        hash = hash_bytes(hash, &note.duration_ticks.to_le_bytes());
    }
    hash
}

pub fn plan_harp_strum_spread(
    notes: &[InputNote],
    config: &HarpSpreadConfig,
) -> Result<HarpSpreadPlan, HarpSpreadError> {
    validate_notes(notes)?;
    config.validate()?;

    let ordered_indices = order_note_indices(notes, config.direction);
    let count = ordered_indices.len();
    let step_denominator = if count > 1 { (count - 1) as f64 } else { 1.0 };
    let avg_step_ms = if count > 1 {
        config.total_spread_ms / step_denominator
    } else {
        0.0
    };

    let mut planned = Vec::with_capacity(count);
    let mut min_onset_ms = f64::INFINITY;
    let mut max_onset_ms = f64::NEG_INFINITY;

    for (order_pos, &original_index) in ordered_indices.iter().enumerate() {
        let note = notes[original_index];
        let t = if count > 1 {
            (order_pos as f64) / step_denominator
        } else {
            0.0
        };
        let shaped = evaluate_spread_curve(t, config.curve, config.curve_gamma)?;
        let jitter_ms = if count > 1 && order_pos > 0 && order_pos + 1 < count {
            compute_deterministic_jitter(config.seed, original_index, config.humanize_amount)
                * avg_step_ms
        } else {
            0.0
        };
        let raw_onset_ms = config.anchor_offset_ms + shaped * config.total_spread_ms + jitter_ms;
        if !raw_onset_ms.is_finite() {
            return Err(HarpSpreadError::NumericOverflow);
        }
        let onset_offset_ms = raw_onset_ms.clamp(
            config.anchor_offset_ms - MAX_SPREAD_MS,
            config.anchor_offset_ms + MAX_SPREAD_MS,
        );
        let onset_offset_ticks = ms_to_ticks(onset_offset_ms, config.tempo_bpm, config.ppq)?;
        let onset_offset_samples = ms_to_samples(onset_offset_ms, config.sample_rate_hz)?;

        let taper_factor = 1.0 + config.velocity_taper * t;
        let accent_factor = style_accent_multiplier(config.style, t);
        let scaled_velocity = (f64::from(note.velocity) * taper_factor * accent_factor)
            .round()
            .clamp(1.0, f64::from(MAX_MIDI_VELOCITY)) as u8;

        let adjusted_duration = if config.keep_chord_end_aligned && onset_offset_ticks > 0 {
            let trimmed = i64::from(note.duration_ticks).saturating_sub(onset_offset_ticks);
            let floor = i64::from(config.min_note_duration_ticks.max(1));
            trimmed.max(floor).min(i64::from(u32::MAX)) as u32
        } else {
            note.duration_ticks
                .max(config.min_note_duration_ticks.max(1))
        };

        if onset_offset_ms < min_onset_ms {
            min_onset_ms = onset_offset_ms;
        }
        if onset_offset_ms > max_onset_ms {
            max_onset_ms = onset_offset_ms;
        }

        planned.push(PlannedSpreadNote {
            pitch: note.pitch,
            velocity: scaled_velocity,
            string_order: order_pos,
            original_index,
            onset_offset_ms,
            onset_offset_ticks,
            onset_offset_samples,
            duration_ticks: adjusted_duration,
            accent_factor,
        });
    }

    let total_span_ms = if count > 1 {
        (max_onset_ms - min_onset_ms).max(0.0)
    } else {
        0.0
    };
    let total_span_ticks = ms_to_ticks(total_span_ms, config.tempo_bpm, config.ppq)?;
    let total_span_samples = ms_to_samples(total_span_ms, config.sample_rate_hz)?;
    let checksum = compute_plan_checksum(&planned, config.direction, config.curve, config.style);

    Ok(HarpSpreadPlan {
        notes: planned,
        total_span_ms,
        total_span_ticks,
        total_span_samples,
        direction: config.direction,
        curve: config.curve,
        style: config.style,
        checksum,
    })
}

#[cfg(test)]
mod tests;
