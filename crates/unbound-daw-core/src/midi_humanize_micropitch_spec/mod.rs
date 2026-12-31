use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const CANONICAL_PPQ: u32 = 960;
const MIN_SUPPORTED_PPQ: u32 = 24;
const MAX_SUPPORTED_PPQ: u32 = 9600;
const MAX_TIMING_JITTER_TICKS: i32 = 480;
const MAX_VELOCITY_JITTER: i16 = 64;
const MAX_DURATION_JITTER_BP: u16 = 5_000;
const MAX_STRENGTH_BP: u16 = 10_000;
const MAX_MICROPITCH_CENTS: f64 = 100.0;
const MAX_DRIFT_RATE_HZ: f64 = 20.0;
const MAX_MPE_BEND_RANGE_SEMITONES: f64 = 96.0;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_PITCH_BEND_14BIT: i32 = -8192;
const MAX_PITCH_BEND_14BIT: i32 = 8191;
const MAX_BATCH_NOTES: usize = 4096;
const DRIFT_CURVE_POINTS: usize = 16;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn drift_curve_point_count() -> usize {
    DRIFT_CURVE_POINTS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeMicroPitchError {
    InvalidPpq {
        actual: u32,
    },
    TimingJitterOutOfRange {
        ticks: i32,
        max_ticks: i32,
    },
    VelocityJitterOutOfRange {
        amount: i16,
        max_amount: i16,
    },
    DurationJitterOutOfRange {
        basis_points: u16,
        max_basis_points: u16,
    },
    StrengthOutOfRange {
        basis_points: u16,
        max_basis_points: u16,
    },
    MicroPitchCentsOutOfRange {
        actual_centi_cents: i64,
        max_centi_cents: i64,
    },
    DriftRateOutOfRange {
        millihz: u32,
        max_millihz: u32,
    },
    InvalidBendRange {
        millist: u32,
        max_millist: u32,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidNoteVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNoteDuration {
        duration_ticks: u64,
    },
    EmptyNoteBatch,
    BatchTooLarge {
        count: usize,
        max_count: usize,
    },
    PitchBendRangeExceeded {
        requested_centi_cents: i64,
        range_centi_cents: i64,
    },
}

impl fmt::Display for HumanizeMicroPitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "无效的 PPQ 时间基准值：{actual}（允许范围 {MIN_SUPPORTED_PPQ}..={MAX_SUPPORTED_PPQ}）"
                )
            }
            Self::TimingJitterOutOfRange { ticks, max_ticks } => {
                write!(
                    f,
                    "时序抖动幅度超出范围：{ticks} ticks（允许范围 0..={max_ticks}）"
                )
            }
            Self::VelocityJitterOutOfRange { amount, max_amount } => {
                write!(
                    f,
                    "力度抖动幅度超出范围：{amount}（允许范围 0..={max_amount}）"
                )
            }
            Self::DurationJitterOutOfRange {
                basis_points,
                max_basis_points,
            } => {
                write!(
                    f,
                    "时值抖动比例超出范围：{basis_points} bps（允许范围 0..={max_basis_points}）"
                )
            }
            Self::StrengthOutOfRange {
                basis_points,
                max_basis_points,
            } => {
                write!(
                    f,
                    "人性化作用强度超出范围：{basis_points} bps（允许范围 0..={max_basis_points}）"
                )
            }
            Self::MicroPitchCentsOutOfRange {
                actual_centi_cents,
                max_centi_cents,
            } => {
                write!(
                    f,
                    "微音高偏移超出范围：{:.2} 音分（允许绝对值上限 {:.2} 音分）",
                    (*actual_centi_cents as f64) / 100.0,
                    (*max_centi_cents as f64) / 100.0
                )
            }
            Self::DriftRateOutOfRange {
                millihz,
                max_millihz,
            } => {
                write!(
                    f,
                    "音高慢漂移速率超出范围：{:.3} Hz（允许范围 0..={:.3} Hz）",
                    (*millihz as f64) / 1000.0,
                    (*max_millihz as f64) / 1000.0
                )
            }
            Self::InvalidBendRange {
                millist,
                max_millist,
            } => {
                write!(
                    f,
                    "MPE 弯音范围无效：{:.3} 半音（允许大于 0 且不超过 {:.3} 半音）",
                    (*millist as f64) / 1000.0,
                    (*max_millist as f64) / 1000.0
                )
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 必须为有限数值，禁止 NaN 或无穷大")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "音符音高无效：{pitch}（允许范围 0..={MAX_MIDI_NOTE}）")
            }
            Self::InvalidNoteVelocity { velocity } => {
                write!(
                    f,
                    "音符力度无效：{velocity}（允许范围 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道无效：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidNoteDuration { duration_ticks } => {
                write!(f, "音符时值无效：{duration_ticks} ticks（必须大于 0）")
            }
            Self::EmptyNoteBatch => write!(f, "音符批处理列表为空，无法执行人性化规划"),
            Self::BatchTooLarge { count, max_count } => {
                write!(f, "音符批处理数量超出上限：{count}（允许上限 {max_count}）")
            }
            Self::PitchBendRangeExceeded {
                requested_centi_cents,
                range_centi_cents,
            } => {
                write!(
                    f,
                    "请求的微音高偏移 {:.2} 音分超出当前弯音范围 ±{:.2} 音分",
                    (*requested_centi_cents as f64) / 100.0,
                    (*range_centi_cents as f64) / 100.0
                )
            }
        }
    }
}

impl Error for HumanizeMicroPitchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HumanizeDistribution {
    Uniform,
    #[default]
    Triangular,
    GaussianApprox,
    Laplace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MicroPitchBiasMode {
    #[default]
    Centered,
    WarmFlat,
    BrightSharp,
    VelocityLinked,
    PitchRegisterScaled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PitchEncodingMode {
    PitchBend14Bit,
    #[default]
    MpePerNoteSemitones,
    Midi2PerNote32Bit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HumanizeScope {
    #[default]
    AllNotes,
    OffbeatOnly,
    NonDownbeatOnly,
    SelectedChannel {
        channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeMicroPitchConfig {
    pub ppq: u32,
    pub seed: u64,
    pub timing_jitter_ticks: i32,
    pub velocity_jitter: i16,
    pub duration_jitter_bp: u16,
    pub micropitch_depth_cents: f64,
    pub micropitch_bias_cents: f64,
    pub drift_rate_hz: f64,
    pub drift_depth_cents: f64,
    pub strength_bp: u16,
    pub distribution: HumanizeDistribution,
    pub bias_mode: MicroPitchBiasMode,
    pub mpe_bend_range_semitones: f64,
    pub encoding_mode: PitchEncodingMode,
    pub scope: HumanizeScope,
}

impl Default for HumanizeMicroPitchConfig {
    fn default() -> Self {
        Self::default_subtle()
    }
}

impl HumanizeMicroPitchConfig {
    pub fn default_subtle() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            seed: 0x51a7_c0de_2026_0031,
            timing_jitter_ticks: 12,
            velocity_jitter: 8,
            duration_jitter_bp: 400,
            micropitch_depth_cents: 4.5,
            micropitch_bias_cents: 0.0,
            drift_rate_hz: 1.2,
            drift_depth_cents: 2.0,
            strength_bp: 10_000,
            distribution: HumanizeDistribution::Triangular,
            bias_mode: MicroPitchBiasMode::Centered,
            mpe_bend_range_semitones: 48.0,
            encoding_mode: PitchEncodingMode::MpePerNoteSemitones,
            scope: HumanizeScope::AllNotes,
        }
    }

    pub fn default_vintage_analog() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            seed: 0x1983_a410_0031_cafe,
            timing_jitter_ticks: 24,
            velocity_jitter: 14,
            duration_jitter_bp: 900,
            micropitch_depth_cents: 9.0,
            micropitch_bias_cents: -1.5,
            drift_rate_hz: 2.6,
            drift_depth_cents: 5.5,
            strength_bp: 10_000,
            distribution: HumanizeDistribution::GaussianApprox,
            bias_mode: MicroPitchBiasMode::WarmFlat,
            mpe_bend_range_semitones: 24.0,
            encoding_mode: PitchEncodingMode::MpePerNoteSemitones,
            scope: HumanizeScope::AllNotes,
        }
    }

    pub fn default_expressive_mpe() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            seed: 0x2026_babe_face_0031,
            timing_jitter_ticks: 16,
            velocity_jitter: 12,
            duration_jitter_bp: 650,
            micropitch_depth_cents: 12.0,
            micropitch_bias_cents: 0.0,
            drift_rate_hz: 3.5,
            drift_depth_cents: 6.0,
            strength_bp: 10_000,
            distribution: HumanizeDistribution::Laplace,
            bias_mode: MicroPitchBiasMode::VelocityLinked,
            mpe_bend_range_semitones: 48.0,
            encoding_mode: PitchEncodingMode::Midi2PerNote32Bit,
            scope: HumanizeScope::AllNotes,
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeMicroPitchError> {
        if self.ppq < MIN_SUPPORTED_PPQ || self.ppq > MAX_SUPPORTED_PPQ {
            return Err(HumanizeMicroPitchError::InvalidPpq { actual: self.ppq });
        }
        if self.timing_jitter_ticks < 0 || self.timing_jitter_ticks > MAX_TIMING_JITTER_TICKS {
            return Err(HumanizeMicroPitchError::TimingJitterOutOfRange {
                ticks: self.timing_jitter_ticks,
                max_ticks: MAX_TIMING_JITTER_TICKS,
            });
        }
        if self.velocity_jitter < 0 || self.velocity_jitter > MAX_VELOCITY_JITTER {
            return Err(HumanizeMicroPitchError::VelocityJitterOutOfRange {
                amount: self.velocity_jitter,
                max_amount: MAX_VELOCITY_JITTER,
            });
        }
        if self.duration_jitter_bp > MAX_DURATION_JITTER_BP {
            return Err(HumanizeMicroPitchError::DurationJitterOutOfRange {
                basis_points: self.duration_jitter_bp,
                max_basis_points: MAX_DURATION_JITTER_BP,
            });
        }
        if self.strength_bp > MAX_STRENGTH_BP {
            return Err(HumanizeMicroPitchError::StrengthOutOfRange {
                basis_points: self.strength_bp,
                max_basis_points: MAX_STRENGTH_BP,
            });
        }
        validate_finite_cents(self.micropitch_depth_cents, "micropitch_depth_cents", false)?;
        validate_finite_cents(self.micropitch_bias_cents, "micropitch_bias_cents", true)?;
        validate_finite_cents(self.drift_depth_cents, "drift_depth_cents", false)?;
        if !self.drift_rate_hz.is_finite() {
            return Err(HumanizeMicroPitchError::NonFiniteParameter {
                field: "drift_rate_hz",
            });
        }
        if self.drift_rate_hz < 0.0 || self.drift_rate_hz > MAX_DRIFT_RATE_HZ {
            return Err(HumanizeMicroPitchError::DriftRateOutOfRange {
                millihz: (self.drift_rate_hz.max(0.0) * 1000.0).round() as u32,
                max_millihz: (MAX_DRIFT_RATE_HZ * 1000.0) as u32,
            });
        }
        if !self.mpe_bend_range_semitones.is_finite() {
            return Err(HumanizeMicroPitchError::NonFiniteParameter {
                field: "mpe_bend_range_semitones",
            });
        }
        if self.mpe_bend_range_semitones <= 0.0
            || self.mpe_bend_range_semitones > MAX_MPE_BEND_RANGE_SEMITONES
        {
            return Err(HumanizeMicroPitchError::InvalidBendRange {
                millist: (self.mpe_bend_range_semitones.max(0.0) * 1000.0).round() as u32,
                max_millist: (MAX_MPE_BEND_RANGE_SEMITONES * 1000.0) as u32,
            });
        }
        if let HumanizeScope::SelectedChannel { channel } = self.scope
            && channel > MAX_MIDI_CHANNEL
        {
            return Err(HumanizeMicroPitchError::InvalidChannel { channel });
        }
        Ok(())
    }
}

fn validate_finite_cents(
    value: f64,
    field: &'static str,
    allow_negative: bool,
) -> Result<(), HumanizeMicroPitchError> {
    if !value.is_finite() {
        return Err(HumanizeMicroPitchError::NonFiniteParameter { field });
    }
    let out_of_range = if allow_negative {
        value.abs() > MAX_MICROPITCH_CENTS
    } else {
        value < 0.0 || value > MAX_MICROPITCH_CENTS
    };
    if out_of_range {
        return Err(HumanizeMicroPitchError::MicroPitchCentsOutOfRange {
            actual_centi_cents: (value * 100.0).round() as i64,
            max_centi_cents: (MAX_MICROPITCH_CENTS * 100.0) as i64,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub step_index: u32,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), HumanizeMicroPitchError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(HumanizeMicroPitchError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.pitch > MAX_MIDI_NOTE {
            return Err(HumanizeMicroPitchError::InvalidNotePitch { pitch: self.pitch });
        }
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(HumanizeMicroPitchError::InvalidNoteVelocity {
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeMicroPitchError::InvalidNoteDuration {
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizedMidiNote {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub start_tick: u64,
    pub timing_offset_ticks: i64,
    pub original_velocity: u8,
    pub velocity: u8,
    pub velocity_offset: i16,
    pub original_duration_ticks: u64,
    pub duration_ticks: u64,
    pub micropitch_cents: f64,
    pub pitch_bend_14bit: i16,
    pub ump_pitch_7_25: u32,
    pub drift_curve_cents: [f32; DRIFT_CURVE_POINTS],
    pub applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeSummary {
    pub total_notes: usize,
    pub affected_notes: usize,
    pub max_abs_timing_offset_ticks: i64,
    pub max_abs_velocity_offset: i16,
    pub max_abs_micropitch_cents: f64,
    pub mean_micropitch_cents: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizePlan {
    pub notes: Vec<HumanizedMidiNote>,
    pub summary: HumanizeSummary,
}

pub fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn derive_note_seed(seed: u64, note_id: u64, step_index: u32, channel: u8, salt: u64) -> u64 {
    let mut state = seed
        ^ note_id.rotate_left(17)
        ^ u64::from(step_index).rotate_left(33)
        ^ (u64::from(channel) << 56)
        ^ salt;
    let _ = splitmix64_next(&mut state);
    splitmix64_next(&mut state)
}

fn u64_to_unit_open_closed(value: u64) -> f64 {
    let mantissa = value >> 11;
    (mantissa as f64) * (1.0 / ((1_u64 << 53) as f64))
}

pub fn sample_distribution(state: &mut u64, distribution: HumanizeDistribution) -> f64 {
    let raw = match distribution {
        HumanizeDistribution::Uniform => {
            u64_to_unit_open_closed(splitmix64_next(state)) * 2.0 - 1.0
        }
        HumanizeDistribution::Triangular => {
            let a = u64_to_unit_open_closed(splitmix64_next(state));
            let b = u64_to_unit_open_closed(splitmix64_next(state));
            a - b
        }
        HumanizeDistribution::GaussianApprox => {
            let s = u64_to_unit_open_closed(splitmix64_next(state))
                + u64_to_unit_open_closed(splitmix64_next(state))
                + u64_to_unit_open_closed(splitmix64_next(state))
                + u64_to_unit_open_closed(splitmix64_next(state));
            (s - 2.0) * 0.5
        }
        HumanizeDistribution::Laplace => {
            let u = u64_to_unit_open_closed(splitmix64_next(state)) - 0.5;
            let sign = if u >= 0.0 { 1.0 } else { -1.0 };
            let mag = (1.0 - 2.0 * u.abs()).clamp(1.0e-6, 1.0);
            -sign * (mag.ln() / 6.0)
        }
    };
    raw.clamp(-1.0, 1.0)
}

pub fn normalize_tick_to_canonical_ppq(
    raw_tick: i64,
    source_ppq: u32,
) -> Result<i64, HumanizeMicroPitchError> {
    if source_ppq < MIN_SUPPORTED_PPQ || source_ppq > MAX_SUPPORTED_PPQ {
        return Err(HumanizeMicroPitchError::InvalidPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(CANONICAL_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| HumanizeMicroPitchError::TimingJitterOutOfRange {
        ticks: MAX_TIMING_JITTER_TICKS,
        max_ticks: MAX_TIMING_JITTER_TICKS,
    })
}

pub fn cents_to_pitch_bend_14bit(
    cents: f64,
    bend_range_semitones: f64,
) -> Result<i16, HumanizeMicroPitchError> {
    if !cents.is_finite() {
        return Err(HumanizeMicroPitchError::NonFiniteParameter { field: "cents" });
    }
    if !bend_range_semitones.is_finite() {
        return Err(HumanizeMicroPitchError::NonFiniteParameter {
            field: "bend_range_semitones",
        });
    }
    if bend_range_semitones <= 0.0 || bend_range_semitones > MAX_MPE_BEND_RANGE_SEMITONES {
        return Err(HumanizeMicroPitchError::InvalidBendRange {
            millist: (bend_range_semitones.max(0.0) * 1000.0).round() as u32,
            max_millist: (MAX_MPE_BEND_RANGE_SEMITONES * 1000.0) as u32,
        });
    }
    let range_cents = bend_range_semitones * 100.0;
    if cents.abs() > range_cents {
        return Err(HumanizeMicroPitchError::PitchBendRangeExceeded {
            requested_centi_cents: (cents * 100.0).round() as i64,
            range_centi_cents: (range_cents * 100.0).round() as i64,
        });
    }
    let normalized = cents / range_cents;
    let scaled = if normalized >= 0.0 {
        (normalized * (MAX_PITCH_BEND_14BIT as f64)).round() as i32
    } else {
        (normalized * ((-MIN_PITCH_BEND_14BIT) as f64)).round() as i32
    };
    Ok(scaled.clamp(MIN_PITCH_BEND_14BIT, MAX_PITCH_BEND_14BIT) as i16)
}

pub fn midi_pitch_with_cents_to_ump_7_25(
    pitch: u8,
    cents: f64,
) -> Result<u32, HumanizeMicroPitchError> {
    if pitch > MAX_MIDI_NOTE {
        return Err(HumanizeMicroPitchError::InvalidNotePitch { pitch });
    }
    if !cents.is_finite() {
        return Err(HumanizeMicroPitchError::NonFiniteParameter { field: "cents" });
    }
    let semitones = (f64::from(pitch) + cents / 100.0).clamp(0.0, 127.999_999);
    let fixed = (semitones * ((1_u32 << 25) as f64)).round();
    Ok(fixed.clamp(0.0, f64::from(u32::MAX)) as u32)
}

pub fn eval_drift_curve(curve: &[f32; DRIFT_CURVE_POINTS], norm_pos: f32) -> f32 {
    let clamped = norm_pos.clamp(0.0, 1.0);
    let scaled = clamped * ((DRIFT_CURVE_POINTS - 1) as f32);
    let base_idx = scaled as usize;
    let next_idx = (base_idx + 1).min(DRIFT_CURVE_POINTS - 1);
    let frac = scaled - (base_idx as f32);
    let a = curve[base_idx];
    let b = curve[next_idx];
    a + (b - a) * frac
}

fn should_apply_scope(note: &MidiNoteEvent, ppq: u32, scope: HumanizeScope) -> bool {
    let beat_ticks = u64::from(ppq.max(1));
    let bar_ticks = beat_ticks.saturating_mul(4);
    match scope {
        HumanizeScope::AllNotes => true,
        HumanizeScope::OffbeatOnly => (note.start_tick % beat_ticks) != 0,
        HumanizeScope::NonDownbeatOnly => (note.start_tick % bar_ticks) != 0,
        HumanizeScope::SelectedChannel { channel } => note.channel == channel,
    }
}

fn compute_bias_cents(note: &MidiNoteEvent, config: &HumanizeMicroPitchConfig) -> f64 {
    let base = config.micropitch_bias_cents;
    let mode_offset = match config.bias_mode {
        MicroPitchBiasMode::Centered => 0.0,
        MicroPitchBiasMode::WarmFlat => -0.25 * config.micropitch_depth_cents,
        MicroPitchBiasMode::BrightSharp => 0.25 * config.micropitch_depth_cents,
        MicroPitchBiasMode::VelocityLinked => {
            let vel_norm = (f64::from(note.velocity) - 64.0) / 63.0;
            vel_norm * 0.35 * config.micropitch_depth_cents
        }
        MicroPitchBiasMode::PitchRegisterScaled => {
            let reg_norm = (f64::from(note.pitch) - 60.0) / 60.0;
            reg_norm * 0.30 * config.micropitch_depth_cents
        }
    };
    (base + mode_offset).clamp(-MAX_MICROPITCH_CENTS, MAX_MICROPITCH_CENTS)
}

fn build_drift_curve(
    base_cents: f64,
    phase: f64,
    drift_rate_hz: f64,
    drift_depth_cents: f64,
    duration_ticks: u64,
    ppq: u32,
) -> [f32; DRIFT_CURVE_POINTS] {
    let mut curve = [base_cents as f32; DRIFT_CURVE_POINTS];
    if drift_depth_cents <= 0.0 || drift_rate_hz <= 0.0 {
        return curve;
    }
    let beats = (duration_ticks as f64) / f64::from(ppq.max(1));
    let assumed_seconds = beats * 0.5;
    let tau = std::f64::consts::TAU;
    for (idx, slot) in curve.iter_mut().enumerate() {
        let t_norm = (idx as f64) / ((DRIFT_CURVE_POINTS - 1) as f64);
        let lfo = (phase + tau * drift_rate_hz * assumed_seconds * t_norm).sin();
        let value = (base_cents + lfo * drift_depth_cents)
            .clamp(-MAX_MICROPITCH_CENTS, MAX_MICROPITCH_CENTS);
        *slot = value as f32;
    }
    curve
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn apply_humanize_micropitch(
    notes: &[MidiNoteEvent],
    config: &HumanizeMicroPitchConfig,
) -> Result<HumanizePlan, HumanizeMicroPitchError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(HumanizeMicroPitchError::EmptyNoteBatch);
    }
    if notes.len() > MAX_BATCH_NOTES {
        return Err(HumanizeMicroPitchError::BatchTooLarge {
            count: notes.len(),
            max_count: MAX_BATCH_NOTES,
        });
    }

    let strength = f64::from(config.strength_bp) / f64::from(MAX_STRENGTH_BP);
    let mut output = Vec::with_capacity(notes.len());
    let mut affected_notes = 0_usize;
    let mut max_abs_timing = 0_i64;
    let mut max_abs_velocity = 0_i16;
    let mut max_abs_cents = 0.0_f64;
    let mut sum_cents = 0.0_f64;
    let mut fingerprint = FNV_OFFSET_BASIS;

    for note in notes {
        note.validate()?;
        let applied = should_apply_scope(note, config.ppq, config.scope) && config.strength_bp > 0;

        let humanized = if !applied {
            let ump = midi_pitch_with_cents_to_ump_7_25(note.pitch, 0.0)?;
            HumanizedMidiNote {
                note_id: note.note_id,
                channel: note.channel,
                pitch: note.pitch,
                original_start_tick: note.start_tick,
                start_tick: note.start_tick,
                timing_offset_ticks: 0,
                original_velocity: note.velocity,
                velocity: note.velocity,
                velocity_offset: 0,
                original_duration_ticks: note.duration_ticks,
                duration_ticks: note.duration_ticks,
                micropitch_cents: 0.0,
                pitch_bend_14bit: 0,
                ump_pitch_7_25: ump,
                drift_curve_cents: [0.0; DRIFT_CURVE_POINTS],
                applied: false,
            }
        } else {
            let mut rng_state = derive_note_seed(
                config.seed,
                note.note_id,
                note.step_index,
                note.channel,
                0x4855_4d41_4e49_5a45,
            );

            let timing_sample = sample_distribution(&mut rng_state, config.distribution);
            let velocity_sample = sample_distribution(&mut rng_state, config.distribution);
            let duration_sample = sample_distribution(&mut rng_state, config.distribution);
            let pitch_sample = sample_distribution(&mut rng_state, config.distribution);
            let phase_sample = u64_to_unit_open_closed(splitmix64_next(&mut rng_state));

            let timing_delta =
                (timing_sample * f64::from(config.timing_jitter_ticks) * strength).round() as i64;
            let new_start_tick = if timing_delta >= 0 {
                note.start_tick.saturating_add(timing_delta as u64)
            } else {
                note.start_tick.saturating_sub(timing_delta.unsigned_abs())
            };
            let actual_timing_offset = (new_start_tick as i128 - note.start_tick as i128) as i64;

            let vel_delta =
                (velocity_sample * f64::from(config.velocity_jitter) * strength).round() as i16;
            let new_velocity = (i16::from(note.velocity) + vel_delta)
                .clamp(i16::from(MIN_MIDI_VELOCITY), i16::from(MAX_MIDI_VELOCITY))
                as u8;
            let actual_vel_offset = i16::from(new_velocity) - i16::from(note.velocity);

            let dur_ratio =
                (f64::from(config.duration_jitter_bp) / f64::from(MAX_STRENGTH_BP)) * strength;
            let dur_scale = (1.0 + duration_sample * dur_ratio).clamp(0.1, 2.0);
            let new_duration = ((note.duration_ticks as f64) * dur_scale).round().max(1.0) as u64;

            let bias = compute_bias_cents(note, config);
            let micropitch_cents = ((bias + pitch_sample * config.micropitch_depth_cents)
                * strength)
                .clamp(-MAX_MICROPITCH_CENTS, MAX_MICROPITCH_CENTS);
            let pitch_bend_14bit =
                cents_to_pitch_bend_14bit(micropitch_cents, config.mpe_bend_range_semitones)?;
            let ump_pitch_7_25 = midi_pitch_with_cents_to_ump_7_25(note.pitch, micropitch_cents)?;

            let drift_curve_cents = build_drift_curve(
                micropitch_cents,
                phase_sample * std::f64::consts::TAU,
                config.drift_rate_hz,
                config.drift_depth_cents * strength,
                new_duration,
                config.ppq,
            );

            affected_notes += 1;
            max_abs_timing = max_abs_timing.max(actual_timing_offset.abs());
            max_abs_velocity = max_abs_velocity.max(actual_vel_offset.abs());
            max_abs_cents = max_abs_cents.max(micropitch_cents.abs());
            sum_cents += micropitch_cents;

            HumanizedMidiNote {
                note_id: note.note_id,
                channel: note.channel,
                pitch: note.pitch,
                original_start_tick: note.start_tick,
                start_tick: new_start_tick,
                timing_offset_ticks: actual_timing_offset,
                original_velocity: note.velocity,
                velocity: new_velocity,
                velocity_offset: actual_vel_offset,
                original_duration_ticks: note.duration_ticks,
                duration_ticks: new_duration,
                micropitch_cents,
                pitch_bend_14bit,
                ump_pitch_7_25,
                drift_curve_cents,
                applied: true,
            }
        };

        fnv1a_update(&mut fingerprint, &humanized.note_id.to_le_bytes());
        fnv1a_update(&mut fingerprint, &humanized.start_tick.to_le_bytes());
        fnv1a_update(&mut fingerprint, &[humanized.velocity]);
        fnv1a_update(&mut fingerprint, &humanized.duration_ticks.to_le_bytes());
        fnv1a_update(
            &mut fingerprint,
            &humanized.micropitch_cents.to_bits().to_le_bytes(),
        );
        fnv1a_update(&mut fingerprint, &humanized.pitch_bend_14bit.to_le_bytes());
        fnv1a_update(&mut fingerprint, &humanized.ump_pitch_7_25.to_le_bytes());

        output.push(humanized);
    }

    let mean_micropitch_cents = if affected_notes > 0 {
        sum_cents / (affected_notes as f64)
    } else {
        0.0
    };

    Ok(HumanizePlan {
        notes: output,
        summary: HumanizeSummary {
            total_notes: notes.len(),
            affected_notes,
            max_abs_timing_offset_ticks: max_abs_timing,
            max_abs_velocity_offset: max_abs_velocity,
            max_abs_micropitch_cents: max_abs_cents,
            mean_micropitch_cents,
            fingerprint,
        },
    })
}
