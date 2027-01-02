use core::f64::consts::TAU;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u32 = 960;
const MAX_TIMING_SIGMA_TICKS: u32 = 120;
const MAX_TIMING_ABS_CLAMP_TICKS: u32 = 480;
const MAX_VELOCITY_SIGMA: u8 = 40;
const MAX_DURATION_SIGMA_TICKS: u32 = 240;
const MAX_DURATION_ABS_CLAMP_TICKS: u32 = 960;
const MIN_SIGMA_TRUNCATION_TENTHS: u16 = 5;
const MAX_SIGMA_TRUNCATION_TENTHS: u16 = 40;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_DURATION_TICKS: u64 = 1;
const MAX_CORRELATION_MILLI: i16 = 1000;
const MAX_AMOUNT_PERMILLE: u16 = 1000;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_NOTES_PER_BATCH: usize = 16_384;
const MAX_RESAMPLE_ATTEMPTS: u32 = 64;

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn max_timing_sigma_ticks() -> u32 {
    MAX_TIMING_SIGMA_TICKS
}

pub fn max_velocity_sigma() -> u8 {
    MAX_VELOCITY_SIGMA
}

pub fn max_timing_abs_clamp_ticks() -> u32 {
    MAX_TIMING_ABS_CLAMP_TICKS
}

pub fn max_notes_per_batch() -> usize {
    MAX_NOTES_PER_BATCH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeError {
    UnsupportedPpq { actual: u32 },
    TimingSigmaOutOfRange { value: u32, max: u32 },
    TimingClampOutOfRange { value: u32, max: u32 },
    TimingBiasOutOfRange { bias: i32, clamp: u32 },
    VelocitySigmaOutOfRange { value: u8, max: u8 },
    VelocityBoundsInvalid { min: u8, max: u8 },
    VelocityBiasOutOfRange { bias: i16 },
    DurationSigmaOutOfRange { value: u32, max: u32 },
    DurationClampOutOfRange { value: u32, max: u32 },
    TruncationTenthsOutOfRange { value: u16, min: u16, max: u16 },
    CorrelationOutOfRange { value: i16, max_abs: i16 },
    AmountOutOfRange { value: u16, max: u16 },
    ChannelOutOfRange { channel: u8 },
    PitchOutOfRange { pitch: u8 },
    VelocityOutOfRange { velocity: u8 },
    DurationTooShort { duration_ticks: u64 },
    BatchTooLarge { count: usize, max: usize },
    DuplicateNoteId { note_id: u64 },
    LegacyTickOverflow { raw_tick: i64, source_ppq: u32 },
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPpq { actual } => {
                write!(f, "不支持的时间基准 PPQ：{actual}，必须为 960")
            }
            Self::TimingSigmaOutOfRange { value, max } => {
                write!(f, "时值标准差 {value} ticks 超出允许上限 {max} ticks")
            }
            Self::TimingClampOutOfRange { value, max } => {
                write!(f, "时值绝对限幅 {value} ticks 超出允许上限 {max} ticks")
            }
            Self::TimingBiasOutOfRange { bias, clamp } => {
                write!(f, "时值均值偏置 {bias} ticks 超出限幅范围 ±{clamp} ticks")
            }
            Self::VelocitySigmaOutOfRange { value, max } => {
                write!(f, "力度标准差 {value} 超出允许上限 {max}")
            }
            Self::VelocityBoundsInvalid { min, max } => {
                write!(
                    f,
                    "力度边界非法：下限 {min}，上限 {max}，须满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::VelocityBiasOutOfRange { bias } => {
                write!(f, "力度均值偏置 {bias} 超出允许范围 -126..=126")
            }
            Self::DurationSigmaOutOfRange { value, max } => {
                write!(f, "时长标准差 {value} ticks 超出允许上限 {max} ticks")
            }
            Self::DurationClampOutOfRange { value, max } => {
                write!(f, "时长绝对限幅 {value} ticks 超出允许上限 {max} ticks")
            }
            Self::TruncationTenthsOutOfRange { value, min, max } => {
                write!(f, "截断倍数（十分位）{value} 超出允许范围 {min}..={max}")
            }
            Self::CorrelationOutOfRange { value, max_abs } => {
                write!(
                    f,
                    "时值力度相关系数 {value} 超出允许范围 -{max_abs}..={max_abs}"
                )
            }
            Self::AmountOutOfRange { value, max } => {
                write!(f, "人性化总权重 {value} 千分比超出上限 {max}")
            }
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道 {channel} 非法，有效范围为 0..=15")
            }
            Self::PitchOutOfRange { pitch } => {
                write!(f, "MIDI 音高 {pitch} 非法，有效范围为 0..=127")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "MIDI 力度 {velocity} 非法，有效范围为 1..=127")
            }
            Self::DurationTooShort { duration_ticks } => {
                write!(f, "音符时长 {duration_ticks} ticks 非法，最小须为 1 tick")
            }
            Self::BatchTooLarge { count, max } => {
                write!(f, "单批音符数量 {count} 超出上限 {max}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "批次内存在重复音符编号：{note_id}")
            }
            Self::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "历史时间基准 {source_ppq} 下的 tick 值 {raw_tick} 换算至 960 PPQ 时溢出"
                )
            }
        }
    }
}

impl Error for HumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GaussChannelTag {
    Timing = 1,
    Velocity = 2,
    Duration = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationPolicy {
    Clamp,
    Fold,
    Resample,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeProfile {
    pub seed: u64,
    pub timing_sigma_ticks: u32,
    pub timing_mean_bias_ticks: i32,
    pub timing_clamp_ticks: u32,
    pub velocity_sigma: u8,
    pub velocity_mean_bias: i16,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub duration_sigma_ticks: u32,
    pub duration_clamp_ticks: u32,
    pub sigma_truncation_tenths: u16,
    pub timing_velocity_corr_milli: i16,
    pub amount_permille: u16,
    pub policy: TruncationPolicy,
    pub preserve_downbeat: bool,
    pub ppq: u32,
}

impl Default for HumanizeProfile {
    fn default() -> Self {
        Self {
            seed: 0x5EED_2027_0143_0001,
            timing_sigma_ticks: 18,
            timing_mean_bias_ticks: 0,
            timing_clamp_ticks: 60,
            velocity_sigma: 10,
            velocity_mean_bias: 0,
            velocity_min: 1,
            velocity_max: 127,
            duration_sigma_ticks: 12,
            duration_clamp_ticks: 48,
            sigma_truncation_tenths: 30,
            timing_velocity_corr_milli: 0,
            amount_permille: 1000,
            policy: TruncationPolicy::Clamp,
            preserve_downbeat: false,
            ppq: CANONICAL_PPQ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelConstraintOverride {
    pub timing_sigma_ticks: Option<u32>,
    pub velocity_sigma: Option<u8>,
    pub duration_sigma_ticks: Option<u32>,
    pub timing_mean_bias_ticks: Option<i32>,
    pub preserve_downbeat: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteInput {
    pub note_id: u64,
    pub step_index: u32,
    pub channel: u8,
    pub pitch: u8,
    pub tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizedNoteOffset {
    pub note_id: u64,
    pub timing_delta_ticks: i64,
    pub velocity_delta: i16,
    pub duration_delta_ticks: i64,
    pub applied_tick: u64,
    pub applied_duration_ticks: u64,
    pub applied_velocity: u8,
    pub truncated_timing: bool,
    pub truncated_velocity: bool,
    pub truncated_duration: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistributionStats {
    pub sample_count: usize,
    pub timing_mean: f64,
    pub timing_stddev: f64,
    pub timing_min: i64,
    pub timing_max: i64,
    pub velocity_mean: f64,
    pub velocity_stddev: f64,
    pub velocity_min: i16,
    pub velocity_max: i16,
    pub duration_mean: f64,
    pub duration_stddev: f64,
    pub timing_truncated_count: usize,
    pub velocity_truncated_count: usize,
    pub duration_truncated_count: usize,
    pub empirical_corr: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizePlan {
    pub profile: HumanizeProfile,
    pub channel_overrides: BTreeMap<u8, ChannelConstraintOverride>,
    pub locked_note_ids: BTreeSet<u64>,
    pub offsets: Vec<HumanizedNoteOffset>,
    pub stats: DistributionStats,
}

pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub fn derive_note_seed(
    master_seed: u64,
    note_id: u64,
    step_index: u32,
    tag: GaussChannelTag,
    attempt: u32,
) -> u64 {
    let a = splitmix64(master_seed ^ note_id.wrapping_mul(0xD1B5_4A32_D192_ED03));
    let b = splitmix64(a ^ (u64::from(step_index) << 32) ^ (u64::from(attempt) << 4));
    splitmix64(b ^ (tag as u64).wrapping_mul(0xA24B_AED4_963E_E407))
}

pub fn uniform_open_unit(state: u64) -> f64 {
    let bits = splitmix64(state) >> 11;
    ((bits as f64) + 0.5) / ((1_u64 << 53) as f64)
}

pub fn sample_standard_normal_pair(seed_a: u64, seed_b: u64) -> (f64, f64) {
    let u1 = uniform_open_unit(seed_a);
    let u2 = uniform_open_unit(seed_b);
    let radius = (-2.0 * u1.ln()).sqrt();
    let angle = TAU * u2;
    (radius * angle.cos(), radius * angle.sin())
}

pub fn fold_into_bounds(value: f64, limit: f64) -> f64 {
    if limit <= 0.0 {
        return 0.0;
    }
    let period = 4.0 * limit;
    let shifted = (value + limit).rem_euclid(period);
    if shifted <= 2.0 * limit {
        shifted - limit
    } else {
        3.0 * limit - shifted
    }
}

pub fn validate_profile(profile: &HumanizeProfile) -> Result<(), HumanizeError> {
    if profile.ppq != CANONICAL_PPQ {
        return Err(HumanizeError::UnsupportedPpq {
            actual: profile.ppq,
        });
    }
    if profile.timing_sigma_ticks > MAX_TIMING_SIGMA_TICKS {
        return Err(HumanizeError::TimingSigmaOutOfRange {
            value: profile.timing_sigma_ticks,
            max: MAX_TIMING_SIGMA_TICKS,
        });
    }
    if profile.timing_clamp_ticks > MAX_TIMING_ABS_CLAMP_TICKS {
        return Err(HumanizeError::TimingClampOutOfRange {
            value: profile.timing_clamp_ticks,
            max: MAX_TIMING_ABS_CLAMP_TICKS,
        });
    }
    if profile.timing_mean_bias_ticks.unsigned_abs() > profile.timing_clamp_ticks {
        return Err(HumanizeError::TimingBiasOutOfRange {
            bias: profile.timing_mean_bias_ticks,
            clamp: profile.timing_clamp_ticks,
        });
    }
    if profile.velocity_sigma > MAX_VELOCITY_SIGMA {
        return Err(HumanizeError::VelocitySigmaOutOfRange {
            value: profile.velocity_sigma,
            max: MAX_VELOCITY_SIGMA,
        });
    }
    if profile.velocity_min < MIN_MIDI_VELOCITY
        || profile.velocity_max > MAX_MIDI_VELOCITY
        || profile.velocity_min > profile.velocity_max
    {
        return Err(HumanizeError::VelocityBoundsInvalid {
            min: profile.velocity_min,
            max: profile.velocity_max,
        });
    }
    if profile.velocity_mean_bias.unsigned_abs() > 126 {
        return Err(HumanizeError::VelocityBiasOutOfRange {
            bias: profile.velocity_mean_bias,
        });
    }
    if profile.duration_sigma_ticks > MAX_DURATION_SIGMA_TICKS {
        return Err(HumanizeError::DurationSigmaOutOfRange {
            value: profile.duration_sigma_ticks,
            max: MAX_DURATION_SIGMA_TICKS,
        });
    }
    if profile.duration_clamp_ticks > MAX_DURATION_ABS_CLAMP_TICKS {
        return Err(HumanizeError::DurationClampOutOfRange {
            value: profile.duration_clamp_ticks,
            max: MAX_DURATION_ABS_CLAMP_TICKS,
        });
    }
    if profile.sigma_truncation_tenths < MIN_SIGMA_TRUNCATION_TENTHS
        || profile.sigma_truncation_tenths > MAX_SIGMA_TRUNCATION_TENTHS
    {
        return Err(HumanizeError::TruncationTenthsOutOfRange {
            value: profile.sigma_truncation_tenths,
            min: MIN_SIGMA_TRUNCATION_TENTHS,
            max: MAX_SIGMA_TRUNCATION_TENTHS,
        });
    }
    if profile.timing_velocity_corr_milli.unsigned_abs() > (MAX_CORRELATION_MILLI as u16) {
        return Err(HumanizeError::CorrelationOutOfRange {
            value: profile.timing_velocity_corr_milli,
            max_abs: MAX_CORRELATION_MILLI,
        });
    }
    if profile.amount_permille > MAX_AMOUNT_PERMILLE {
        return Err(HumanizeError::AmountOutOfRange {
            value: profile.amount_permille,
            max: MAX_AMOUNT_PERMILLE,
        });
    }
    Ok(())
}

pub fn validate_note(note: &MidiNoteInput) -> Result<(), HumanizeError> {
    if note.channel > MAX_MIDI_CHANNEL {
        return Err(HumanizeError::ChannelOutOfRange {
            channel: note.channel,
        });
    }
    if note.pitch > MAX_MIDI_PITCH {
        return Err(HumanizeError::PitchOutOfRange { pitch: note.pitch });
    }
    if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
        return Err(HumanizeError::VelocityOutOfRange {
            velocity: note.velocity,
        });
    }
    if note.duration_ticks < MIN_DURATION_TICKS {
        return Err(HumanizeError::DurationTooShort {
            duration_ticks: note.duration_ticks,
        });
    }
    Ok(())
}

pub fn validate_channel_override(
    channel: u8,
    ov: &ChannelConstraintOverride,
    base: &HumanizeProfile,
) -> Result<(), HumanizeError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(HumanizeError::ChannelOutOfRange { channel });
    }
    if let Some(t) = ov.timing_sigma_ticks
        && t > MAX_TIMING_SIGMA_TICKS
    {
        return Err(HumanizeError::TimingSigmaOutOfRange {
            value: t,
            max: MAX_TIMING_SIGMA_TICKS,
        });
    }
    if let Some(v) = ov.velocity_sigma
        && v > MAX_VELOCITY_SIGMA
    {
        return Err(HumanizeError::VelocitySigmaOutOfRange {
            value: v,
            max: MAX_VELOCITY_SIGMA,
        });
    }
    if let Some(d) = ov.duration_sigma_ticks
        && d > MAX_DURATION_SIGMA_TICKS
    {
        return Err(HumanizeError::DurationSigmaOutOfRange {
            value: d,
            max: MAX_DURATION_SIGMA_TICKS,
        });
    }
    if let Some(bias) = ov.timing_mean_bias_ticks
        && bias.unsigned_abs() > base.timing_clamp_ticks
    {
        return Err(HumanizeError::TimingBiasOutOfRange {
            bias,
            clamp: base.timing_clamp_ticks,
        });
    }
    Ok(())
}

fn constrain_standard_normal(
    master_seed: u64,
    note: &MidiNoteInput,
    tag: GaussChannelTag,
    trunc_sigma: f64,
    policy: TruncationPolicy,
) -> (f64, bool) {
    let s0 = derive_note_seed(master_seed, note.note_id, note.step_index, tag, 0);
    let s1 = derive_note_seed(master_seed, note.note_id, note.step_index, tag, 1);
    let (z0, _) = sample_standard_normal_pair(s0, s1);
    if z0.abs() <= trunc_sigma {
        return (z0, false);
    }
    match policy {
        TruncationPolicy::Clamp => (z0.clamp(-trunc_sigma, trunc_sigma), true),
        TruncationPolicy::Fold => (fold_into_bounds(z0, trunc_sigma), true),
        TruncationPolicy::Resample => {
            let mut attempt = 1_u32;
            while attempt <= MAX_RESAMPLE_ATTEMPTS {
                let sa =
                    derive_note_seed(master_seed, note.note_id, note.step_index, tag, attempt * 2);
                let sb = derive_note_seed(
                    master_seed,
                    note.note_id,
                    note.step_index,
                    tag,
                    attempt * 2 + 1,
                );
                let (za, zb) = sample_standard_normal_pair(sa, sb);
                if za.abs() <= trunc_sigma {
                    return (za, true);
                }
                if zb.abs() <= trunc_sigma {
                    return (zb, true);
                }
                attempt += 1;
            }
            (z0.clamp(-trunc_sigma, trunc_sigma), true)
        }
    }
}

pub fn humanize_note(
    profile: &HumanizeProfile,
    note: &MidiNoteInput,
    locked: bool,
    channel_override: Option<&ChannelConstraintOverride>,
) -> Result<HumanizedNoteOffset, HumanizeError> {
    validate_profile(profile)?;
    validate_note(note)?;
    if let Some(ov) = channel_override {
        validate_channel_override(note.channel, ov, profile)?;
    }

    let preserve_downbeat = channel_override
        .and_then(|ov| ov.preserve_downbeat)
        .unwrap_or(profile.preserve_downbeat);

    if locked || profile.amount_permille == 0 || (preserve_downbeat && note.is_downbeat) {
        let clamped_vel = note
            .velocity
            .clamp(profile.velocity_min, profile.velocity_max);
        return Ok(HumanizedNoteOffset {
            note_id: note.note_id,
            timing_delta_ticks: 0,
            velocity_delta: i16::from(clamped_vel) - i16::from(note.velocity),
            duration_delta_ticks: 0,
            applied_tick: note.tick,
            applied_duration_ticks: note.duration_ticks,
            applied_velocity: clamped_vel,
            truncated_timing: false,
            truncated_velocity: clamped_vel != note.velocity,
            truncated_duration: false,
        });
    }

    let timing_sigma = channel_override
        .and_then(|ov| ov.timing_sigma_ticks)
        .unwrap_or(profile.timing_sigma_ticks);
    let timing_bias = channel_override
        .and_then(|ov| ov.timing_mean_bias_ticks)
        .unwrap_or(profile.timing_mean_bias_ticks);
    let velocity_sigma = channel_override
        .and_then(|ov| ov.velocity_sigma)
        .unwrap_or(profile.velocity_sigma);
    let duration_sigma = channel_override
        .and_then(|ov| ov.duration_sigma_ticks)
        .unwrap_or(profile.duration_sigma_ticks);

    let trunc_sigma = f64::from(profile.sigma_truncation_tenths) / 10.0;
    let amount = f64::from(profile.amount_permille) / 1000.0;
    let rho = f64::from(profile.timing_velocity_corr_milli) / 1000.0;
    let ortho = (1.0 - rho * rho).max(0.0).sqrt();

    let (zt, mut trunc_t) = constrain_standard_normal(
        profile.seed,
        note,
        GaussChannelTag::Timing,
        trunc_sigma,
        profile.policy,
    );
    let (zv_raw, mut trunc_v) = constrain_standard_normal(
        profile.seed,
        note,
        GaussChannelTag::Velocity,
        trunc_sigma,
        profile.policy,
    );
    let (zd, mut trunc_d) = constrain_standard_normal(
        profile.seed,
        note,
        GaussChannelTag::Duration,
        trunc_sigma,
        profile.policy,
    );

    let zv_corr = (rho * zt + ortho * zv_raw).clamp(-trunc_sigma, trunc_sigma);
    if (zv_corr - (rho * zt + ortho * zv_raw)).abs() > f64::EPSILON {
        trunc_v = true;
    }

    let raw_timing = (f64::from(timing_bias) + zt * f64::from(timing_sigma)) * amount;
    let t_limit = f64::from(profile.timing_clamp_ticks);
    let bounded_timing = if raw_timing.abs() > t_limit {
        trunc_t = true;
        raw_timing.clamp(-t_limit, t_limit)
    } else {
        raw_timing
    };
    let mut timing_delta = bounded_timing.round() as i64;
    let applied_tick_i128 = i128::from(note.tick) + i128::from(timing_delta);
    let applied_tick = if applied_tick_i128 < 0 {
        trunc_t = true;
        timing_delta = -(note.tick as i64);
        0
    } else {
        applied_tick_i128 as u64
    };

    let raw_vel_delta =
        (f64::from(profile.velocity_mean_bias) + zv_corr * f64::from(velocity_sigma)) * amount;
    let candidate_vel = (f64::from(note.velocity) + raw_vel_delta).round() as i16;
    let vmin = i16::from(profile.velocity_min);
    let vmax = i16::from(profile.velocity_max);
    let applied_vel_i16 = if candidate_vel < vmin {
        trunc_v = true;
        vmin
    } else if candidate_vel > vmax {
        trunc_v = true;
        vmax
    } else {
        candidate_vel
    };
    let applied_velocity = applied_vel_i16 as u8;
    let velocity_delta = applied_vel_i16 - i16::from(note.velocity);

    let raw_dur = zd * f64::from(duration_sigma) * amount;
    let d_limit = f64::from(profile.duration_clamp_ticks);
    let bounded_dur = if raw_dur.abs() > d_limit {
        trunc_d = true;
        raw_dur.clamp(-d_limit, d_limit)
    } else {
        raw_dur
    };
    let mut duration_delta = bounded_dur.round() as i64;
    let applied_dur_i128 = i128::from(note.duration_ticks) + i128::from(duration_delta);
    let applied_duration_ticks = if applied_dur_i128 < i128::from(MIN_DURATION_TICKS) {
        trunc_d = true;
        duration_delta = (MIN_DURATION_TICKS as i64) - (note.duration_ticks as i64);
        MIN_DURATION_TICKS
    } else {
        applied_dur_i128 as u64
    };

    Ok(HumanizedNoteOffset {
        note_id: note.note_id,
        timing_delta_ticks: timing_delta,
        velocity_delta,
        duration_delta_ticks: duration_delta,
        applied_tick,
        applied_duration_ticks,
        applied_velocity,
        truncated_timing: trunc_t,
        truncated_velocity: trunc_v,
        truncated_duration: trunc_d,
    })
}

pub fn summarize_offsets(offsets: &[HumanizedNoteOffset]) -> DistributionStats {
    if offsets.is_empty() {
        return DistributionStats {
            sample_count: 0,
            timing_mean: 0.0,
            timing_stddev: 0.0,
            timing_min: 0,
            timing_max: 0,
            velocity_mean: 0.0,
            velocity_stddev: 0.0,
            velocity_min: 0,
            velocity_max: 0,
            duration_mean: 0.0,
            duration_stddev: 0.0,
            timing_truncated_count: 0,
            velocity_truncated_count: 0,
            duration_truncated_count: 0,
            empirical_corr: 0.0,
        };
    }

    let n = offsets.len() as f64;
    let mut sum_t = 0.0;
    let mut sum_v = 0.0;
    let mut sum_d = 0.0;
    let mut t_min = i64::MAX;
    let mut t_max = i64::MIN;
    let mut v_min = i16::MAX;
    let mut v_max = i16::MIN;
    let mut t_trunc = 0_usize;
    let mut v_trunc = 0_usize;
    let mut d_trunc = 0_usize;

    for off in offsets {
        sum_t += off.timing_delta_ticks as f64;
        sum_v += f64::from(off.velocity_delta);
        sum_d += off.duration_delta_ticks as f64;
        if off.timing_delta_ticks < t_min {
            t_min = off.timing_delta_ticks;
        }
        if off.timing_delta_ticks > t_max {
            t_max = off.timing_delta_ticks;
        }
        if off.velocity_delta < v_min {
            v_min = off.velocity_delta;
        }
        if off.velocity_delta > v_max {
            v_max = off.velocity_delta;
        }
        if off.truncated_timing {
            t_trunc += 1;
        }
        if off.truncated_velocity {
            v_trunc += 1;
        }
        if off.truncated_duration {
            d_trunc += 1;
        }
    }

    let mean_t = sum_t / n;
    let mean_v = sum_v / n;
    let mean_d = sum_d / n;

    let mut var_t = 0.0;
    let mut var_v = 0.0;
    let mut var_d = 0.0;
    let mut cov_tv = 0.0;

    for off in offsets {
        let dt = (off.timing_delta_ticks as f64) - mean_t;
        let dv = f64::from(off.velocity_delta) - mean_v;
        let dd = (off.duration_delta_ticks as f64) - mean_d;
        var_t += dt * dt;
        var_v += dv * dv;
        var_d += dd * dd;
        cov_tv += dt * dv;
    }

    let denom_corr = (var_t * var_v).sqrt();
    let empirical_corr = if denom_corr > 0.0 {
        cov_tv / denom_corr
    } else {
        0.0
    };

    DistributionStats {
        sample_count: offsets.len(),
        timing_mean: mean_t,
        timing_stddev: (var_t / n).sqrt(),
        timing_min: t_min,
        timing_max: t_max,
        velocity_mean: mean_v,
        velocity_stddev: (var_v / n).sqrt(),
        velocity_min: v_min,
        velocity_max: v_max,
        duration_mean: mean_d,
        duration_stddev: (var_d / n).sqrt(),
        timing_truncated_count: t_trunc,
        velocity_truncated_count: v_trunc,
        duration_truncated_count: d_trunc,
        empirical_corr,
    }
}

pub fn build_humanize_plan(
    profile: &HumanizeProfile,
    notes: &[MidiNoteInput],
    channel_overrides: BTreeMap<u8, ChannelConstraintOverride>,
    locked_note_ids: BTreeSet<u64>,
) -> Result<HumanizePlan, HumanizeError> {
    validate_profile(profile)?;
    if notes.len() > MAX_NOTES_PER_BATCH {
        return Err(HumanizeError::BatchTooLarge {
            count: notes.len(),
            max: MAX_NOTES_PER_BATCH,
        });
    }
    for (&channel, ov) in &channel_overrides {
        validate_channel_override(channel, ov, profile)?;
    }

    let mut seen = BTreeSet::new();
    let mut offsets = Vec::with_capacity(notes.len());
    for note in notes {
        if !seen.insert(note.note_id) {
            return Err(HumanizeError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let locked = locked_note_ids.contains(&note.note_id);
        let ov = channel_overrides.get(&note.channel);
        offsets.push(humanize_note(profile, note, locked, ov)?);
    }

    let stats = summarize_offsets(&offsets);
    Ok(HumanizePlan {
        profile: profile.clone(),
        channel_overrides,
        locked_note_ids,
        offsets,
        stats,
    })
}

pub fn invert_legacy_tick_to_canonical(
    raw_tick: i64,
    source_ppq: u32,
) -> Result<i64, HumanizeError> {
    if source_ppq == 0 || source_ppq > 9600 {
        return Err(HumanizeError::UnsupportedPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(CANONICAL_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| HumanizeError::LegacyTickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn export_constraint_snapshot(plan: &HumanizePlan) -> BTreeMap<u64, HumanizedNoteOffset> {
    let mut map = BTreeMap::new();
    for off in &plan.offsets {
        map.insert(off.note_id, *off);
    }
    map
}

#[cfg(test)]
mod tests;
