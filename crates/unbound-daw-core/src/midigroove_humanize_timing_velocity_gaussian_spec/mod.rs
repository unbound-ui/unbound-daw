use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MAX_TIMING_SIGMA_TICKS: u32 = 120;
const MAX_TIMING_BOUND_TICKS: u32 = 480;
const MAX_VELOCITY_SIGMA: u8 = 40;
const MAX_VELOCITY_BOUND: u8 = 64;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_NOTE_DURATION_TICKS: u64 = 1;
const MAX_NOTE_COUNT: usize = 16_384;
const MIN_CLAMP_SIGMA_MULTIPLIER_MILLI: u16 = 1_000;
const DEFAULT_CLAMP_SIGMA_MULTIPLIER_MILLI: u16 = 3_000;
const MAX_CLAMP_SIGMA_MULTIPLIER_MILLI: u16 = 4_000;
const MAX_STRENGTH_PERMILLE: u16 = 1_000;
const IRWIN_HALL_SAMPLES: u32 = 12;
const MILLI_SCALE: i128 = 1_000;
const TWO_POW_32: i128 = 1_i128 << 32;
const MAX_TIMING_BIAS_TICKS: i32 = 240;
const MAX_VELOCITY_BIAS: i16 = 48;

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn max_timing_sigma_ticks() -> u32 {
    MAX_TIMING_SIGMA_TICKS
}

pub fn max_timing_bound_ticks() -> u32 {
    MAX_TIMING_BOUND_TICKS
}

pub fn max_velocity_sigma() -> u8 {
    MAX_VELOCITY_SIGMA
}

pub fn max_velocity_bound() -> u8 {
    MAX_VELOCITY_BOUND
}

pub fn default_clamp_sigma_multiplier_milli() -> u16 {
    DEFAULT_CLAMP_SIGMA_MULTIPLIER_MILLI
}

pub fn max_note_count() -> usize {
    MAX_NOTE_COUNT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HumanizeLane {
    Timing,
    Velocity,
    Duration,
}

impl HumanizeLane {
    pub fn tag(self) -> u64 {
        match self {
            Self::Timing => 0x5449_4D45_0000_0001_u64,
            Self::Velocity => 0x5645_4C4F_0000_0002_u64,
            Self::Duration => 0x4455_5241_0000_0003_u64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeError {
    InvalidPpq {
        actual: u64,
    },
    TimingSigmaOutOfRange {
        sigma_ticks: u32,
        max_ticks: u32,
    },
    TimingBoundOutOfRange {
        bound_ticks: u32,
        max_ticks: u32,
    },
    VelocitySigmaOutOfRange {
        sigma: u8,
        max_sigma: u8,
    },
    VelocityBoundOutOfRange {
        bound: u8,
        max_bound: u8,
    },
    ClampMultiplierOutOfRange {
        multiplier_milli: u16,
        min_milli: u16,
        max_milli: u16,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    TooManyNotes {
        count: usize,
        max_count: usize,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidStrength {
        strength_permille: u16,
    },
    InvalidTimingBias {
        bias_ticks: i32,
        limit_ticks: i32,
    },
    InvalidVelocityBias {
        bias: i16,
        limit: i16,
    },
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "PPQ 基准无效：当前为 {actual}，必须等于权威基准 {CANONICAL_PPQ}"
                )
            }
            Self::TimingSigmaOutOfRange {
                sigma_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "时值抖动标准差越界：{sigma_ticks} ticks，允许上限为 {max_ticks} ticks"
                )
            }
            Self::TimingBoundOutOfRange {
                bound_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "时值微偏边界越界：{bound_ticks} ticks，允许上限为 {max_ticks} ticks"
                )
            }
            Self::VelocitySigmaOutOfRange { sigma, max_sigma } => {
                write!(f, "力度抖动标准差越界：{sigma}，允许上限为 {max_sigma}")
            }
            Self::VelocityBoundOutOfRange { bound, max_bound } => {
                write!(f, "力度抖动边界越界：{bound}，允许上限为 {max_bound}")
            }
            Self::ClampMultiplierOutOfRange {
                multiplier_milli,
                min_milli,
                max_milli,
            } => {
                write!(
                    f,
                    "截断倍数越界：{multiplier_milli} 毫倍，允许范围为 {min_milli}..={max_milli}"
                )
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度输出范围无效：{min_velocity}..={max_velocity}，需满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 力度无效：{velocity}，有效范围为 1..=127")
            }
            Self::InvalidDuration {
                note_id,
                duration_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 时值无效：{duration_ticks} ticks，至少需为 {MIN_NOTE_DURATION_TICKS} tick"
                )
            }
            Self::TooManyNotes { count, max_count } => {
                write!(f, "批处理音符数量超限：{count}，允许上限为 {max_count}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识：{note_id}")
            }
            Self::InvalidStrength { strength_permille } => {
                write!(
                    f,
                    "人性化强度无效：{strength_permille} 千分比，允许范围为 0..={MAX_STRENGTH_PERMILLE}"
                )
            }
            Self::InvalidTimingBias {
                bias_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "时值系统偏置越界：{bias_ticks} ticks，允许范围为 -{limit_ticks}..={limit_ticks}"
                )
            }
            Self::InvalidVelocityBias { bias, limit } => {
                write!(f, "力度系统偏置越界：{bias}，允许范围为 -{limit}..={limit}")
            }
        }
    }
}

impl std::error::Error for HumanizeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizePolicy {
    pub seed: u64,
    pub ppq: u64,
    pub timing_sigma_ticks: u32,
    pub timing_max_abs_ticks: u32,
    pub timing_bias_ticks: i32,
    pub velocity_sigma: u8,
    pub velocity_max_abs: u8,
    pub velocity_bias: i16,
    pub strength_permille: u16,
    pub clamp_sigma_multiplier_milli: u16,
    pub prevent_negative_tick: bool,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub channel_filter: BTreeSet<u8>,
}

impl HumanizePolicy {
    pub fn default_spec(seed: u64) -> Self {
        Self {
            seed,
            ppq: CANONICAL_PPQ,
            timing_sigma_ticks: 18,
            timing_max_abs_ticks: 60,
            timing_bias_ticks: 0,
            velocity_sigma: 8,
            velocity_max_abs: 24,
            velocity_bias: 0,
            strength_permille: MAX_STRENGTH_PERMILLE,
            clamp_sigma_multiplier_milli: DEFAULT_CLAMP_SIGMA_MULTIPLIER_MILLI,
            prevent_negative_tick: true,
            min_velocity: MIN_MIDI_VELOCITY,
            max_velocity: MAX_MIDI_VELOCITY,
            channel_filter: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq != CANONICAL_PPQ {
            return Err(HumanizeError::InvalidPpq { actual: self.ppq });
        }
        if self.timing_sigma_ticks > MAX_TIMING_SIGMA_TICKS {
            return Err(HumanizeError::TimingSigmaOutOfRange {
                sigma_ticks: self.timing_sigma_ticks,
                max_ticks: MAX_TIMING_SIGMA_TICKS,
            });
        }
        if self.timing_max_abs_ticks > MAX_TIMING_BOUND_TICKS {
            return Err(HumanizeError::TimingBoundOutOfRange {
                bound_ticks: self.timing_max_abs_ticks,
                max_ticks: MAX_TIMING_BOUND_TICKS,
            });
        }
        if self.timing_bias_ticks.unsigned_abs() > MAX_TIMING_BIAS_TICKS as u32 {
            return Err(HumanizeError::InvalidTimingBias {
                bias_ticks: self.timing_bias_ticks,
                limit_ticks: MAX_TIMING_BIAS_TICKS,
            });
        }
        if self.velocity_sigma > MAX_VELOCITY_SIGMA {
            return Err(HumanizeError::VelocitySigmaOutOfRange {
                sigma: self.velocity_sigma,
                max_sigma: MAX_VELOCITY_SIGMA,
            });
        }
        if self.velocity_max_abs > MAX_VELOCITY_BOUND {
            return Err(HumanizeError::VelocityBoundOutOfRange {
                bound: self.velocity_max_abs,
                max_bound: MAX_VELOCITY_BOUND,
            });
        }
        if self.velocity_bias.unsigned_abs() > MAX_VELOCITY_BIAS as u16 {
            return Err(HumanizeError::InvalidVelocityBias {
                bias: self.velocity_bias,
                limit: MAX_VELOCITY_BIAS,
            });
        }
        if self.strength_permille > MAX_STRENGTH_PERMILLE {
            return Err(HumanizeError::InvalidStrength {
                strength_permille: self.strength_permille,
            });
        }
        if self.clamp_sigma_multiplier_milli < MIN_CLAMP_SIGMA_MULTIPLIER_MILLI
            || self.clamp_sigma_multiplier_milli > MAX_CLAMP_SIGMA_MULTIPLIER_MILLI
        {
            return Err(HumanizeError::ClampMultiplierOutOfRange {
                multiplier_milli: self.clamp_sigma_multiplier_milli,
                min_milli: MIN_CLAMP_SIGMA_MULTIPLIER_MILLI,
                max_milli: MAX_CLAMP_SIGMA_MULTIPLIER_MILLI,
            });
        }
        if self.min_velocity < MIN_MIDI_VELOCITY
            || self.max_velocity > MAX_MIDI_VELOCITY
            || self.min_velocity > self.max_velocity
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        Ok(())
    }

    pub fn allows_channel(&self, channel: u8) -> bool {
        self.channel_filter.is_empty() || self.channel_filter.contains(&channel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeNoteInput {
    pub note_id: u64,
    pub step_index: u32,
    pub channel: u8,
    pub note_on_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeNoteResult {
    pub note_id: u64,
    pub channel: u8,
    pub original_tick: u64,
    pub adjusted_tick: u64,
    pub timing_delta_ticks: i64,
    pub timing_z_milli: i32,
    pub timing_clamped: bool,
    pub original_velocity: u8,
    pub adjusted_velocity: u8,
    pub velocity_delta: i16,
    pub velocity_z_milli: i32,
    pub velocity_clamped: bool,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeChannelSummary {
    pub channel: u8,
    pub note_count: usize,
    pub mean_timing_delta_ticks_milli: i64,
    pub max_abs_timing_delta_ticks: u64,
    pub mean_velocity_delta_milli: i64,
    pub max_abs_velocity_delta: u8,
    pub timing_clamp_count: usize,
    pub velocity_clamp_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeReport {
    pub seed: u64,
    pub ppq: u64,
    pub notes: Vec<HumanizeNoteResult>,
    pub channel_summaries: BTreeMap<u8, HumanizeChannelSummary>,
    pub total_timing_clamps: usize,
    pub total_velocity_clamps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistributionStats {
    pub sample_count: usize,
    pub mean_milli: i64,
    pub variance_milli: i64,
    pub min_z_milli: i32,
    pub max_z_milli: i32,
    pub within_one_sigma_permille: u16,
    pub within_two_sigma_permille: u16,
    pub within_three_sigma_permille: u16,
}

pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15_u64);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9_u64);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB_u64);
    x ^ (x >> 31)
}

pub fn derive_lane_seed(
    seed: u64,
    note_id: u64,
    step_index: u32,
    channel: u8,
    lane: HumanizeLane,
) -> u64 {
    let mut state = splitmix64(seed ^ lane.tag());
    state = splitmix64(state ^ note_id);
    let packed = (u64::from(step_index) << 8) | u64::from(channel);
    splitmix64(state ^ packed)
}

fn round_div_i128(numerator: i128, denominator: i128) -> i128 {
    if denominator == 0 {
        return 0;
    }
    let half = denominator.abs() / 2;
    if (numerator >= 0) == (denominator > 0) {
        (numerator + half) / denominator
    } else {
        (numerator - half) / denominator
    }
}

pub fn pseudo_gaussian_z_milli(
    seed: u64,
    note_id: u64,
    step_index: u32,
    channel: u8,
    lane: HumanizeLane,
) -> i32 {
    let base = derive_lane_seed(seed, note_id, step_index, channel, lane);
    let mut sum_sym: i128 = 0;
    let mut idx: u32 = 0;
    while idx < IRWIN_HALL_SAMPLES {
        let h =
            splitmix64(base.wrapping_add(u64::from(idx).wrapping_mul(0xD6E8_FEB8_6659_FD93_u64)));
        let hi = i128::from(h >> 32);
        let sym = hi * 2 + 1 - TWO_POW_32;
        sum_sym += sym;
        idx += 1;
    }
    let scaled = round_div_i128(sum_sym * MILLI_SCALE, 2 * TWO_POW_32);
    let bounded = scaled.clamp(-6_000, 6_000);
    bounded as i32
}

pub fn clamp_z_milli(z_milli: i32, clamp_sigma_multiplier_milli: u16) -> (i32, bool) {
    let limit = i32::from(clamp_sigma_multiplier_milli);
    if z_milli > limit {
        (limit, true)
    } else if z_milli < -limit {
        (-limit, true)
    } else {
        (z_milli, false)
    }
}

fn scale_delta(
    z_milli: i32,
    sigma: i128,
    strength_permille: u16,
    bias: i128,
    max_abs: i128,
) -> (i128, bool) {
    let raw_gauss = round_div_i128(i128::from(z_milli) * sigma, MILLI_SCALE);
    let combined = raw_gauss + bias;
    let weighted = round_div_i128(
        combined * i128::from(strength_permille),
        i128::from(MAX_STRENGTH_PERMILLE),
    );
    if weighted > max_abs {
        (max_abs, true)
    } else if weighted < -max_abs {
        (-max_abs, true)
    } else {
        (weighted, false)
    }
}

pub fn compute_timing_offset_ticks(
    policy: &HumanizePolicy,
    note: &HumanizeNoteInput,
) -> (i64, i32, bool) {
    if !policy.allows_channel(note.channel) || policy.strength_permille == 0 {
        return (0, 0, false);
    }
    let raw_z = pseudo_gaussian_z_milli(
        policy.seed,
        note.note_id,
        note.step_index,
        note.channel,
        HumanizeLane::Timing,
    );
    let (clamped_z, z_clamped) = clamp_z_milli(raw_z, policy.clamp_sigma_multiplier_milli);
    let (delta, bound_clamped) = scale_delta(
        clamped_z,
        i128::from(policy.timing_sigma_ticks),
        policy.strength_permille,
        i128::from(policy.timing_bias_ticks),
        i128::from(policy.timing_max_abs_ticks),
    );
    (delta as i64, clamped_z, z_clamped || bound_clamped)
}

pub fn compute_velocity_delta(
    policy: &HumanizePolicy,
    note: &HumanizeNoteInput,
) -> (i16, i32, bool) {
    if !policy.allows_channel(note.channel) || policy.strength_permille == 0 {
        return (0, 0, false);
    }
    let raw_z = pseudo_gaussian_z_milli(
        policy.seed,
        note.note_id,
        note.step_index,
        note.channel,
        HumanizeLane::Velocity,
    );
    let (clamped_z, z_clamped) = clamp_z_milli(raw_z, policy.clamp_sigma_multiplier_milli);
    let (delta, bound_clamped) = scale_delta(
        clamped_z,
        i128::from(policy.velocity_sigma),
        policy.strength_permille,
        i128::from(policy.velocity_bias),
        i128::from(policy.velocity_max_abs),
    );
    (delta as i16, clamped_z, z_clamped || bound_clamped)
}

pub fn apply_humanize_note(
    policy: &HumanizePolicy,
    note: &HumanizeNoteInput,
) -> Result<HumanizeNoteResult, HumanizeError> {
    policy.validate()?;
    if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
        return Err(HumanizeError::InvalidVelocity {
            note_id: note.note_id,
            velocity: note.velocity,
        });
    }
    if note.duration_ticks < MIN_NOTE_DURATION_TICKS {
        return Err(HumanizeError::InvalidDuration {
            note_id: note.note_id,
            duration_ticks: note.duration_ticks,
        });
    }

    let (raw_timing_delta, timing_z_milli, timing_flag) = compute_timing_offset_ticks(policy, note);
    let (adjusted_tick, effective_timing_delta, tick_clamped) = if raw_timing_delta >= 0 {
        let add = raw_timing_delta as u64;
        let next = note.note_on_tick.saturating_add(add);
        let eff = next.saturating_sub(note.note_on_tick) as i64;
        (next, eff, eff != raw_timing_delta)
    } else {
        let sub = raw_timing_delta.unsigned_abs();
        if policy.prevent_negative_tick && sub > note.note_on_tick {
            (0, -(note.note_on_tick as i64), true)
        } else {
            let next = note.note_on_tick.saturating_sub(sub);
            let eff = -((note.note_on_tick.saturating_sub(next)) as i64);
            (next, eff, eff != raw_timing_delta)
        }
    };

    let (raw_vel_delta, velocity_z_milli, vel_flag) = compute_velocity_delta(policy, note);
    let candidate_vel = i16::from(note.velocity) + raw_vel_delta;
    let min_v = i16::from(policy.min_velocity);
    let max_v = i16::from(policy.max_velocity);
    let adjusted_vel_i16 = candidate_vel.clamp(min_v, max_v);
    let vel_bound_clamped = adjusted_vel_i16 != candidate_vel;
    let adjusted_velocity = adjusted_vel_i16 as u8;
    let effective_vel_delta = adjusted_vel_i16 - i16::from(note.velocity);

    Ok(HumanizeNoteResult {
        note_id: note.note_id,
        channel: note.channel,
        original_tick: note.note_on_tick,
        adjusted_tick,
        timing_delta_ticks: effective_timing_delta,
        timing_z_milli,
        timing_clamped: timing_flag || tick_clamped,
        original_velocity: note.velocity,
        adjusted_velocity,
        velocity_delta: effective_vel_delta,
        velocity_z_milli,
        velocity_clamped: vel_flag || vel_bound_clamped,
        duration_ticks: note.duration_ticks,
    })
}

pub fn apply_humanize_batch(
    policy: &HumanizePolicy,
    notes: &[HumanizeNoteInput],
) -> Result<HumanizeReport, HumanizeError> {
    policy.validate()?;
    if notes.len() > MAX_NOTE_COUNT {
        return Err(HumanizeError::TooManyNotes {
            count: notes.len(),
            max_count: MAX_NOTE_COUNT,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(notes.len());
    let mut total_timing_clamps = 0usize;
    let mut total_velocity_clamps = 0usize;

    let mut accum: BTreeMap<u8, (usize, i128, u64, i128, u8, usize, usize)> = BTreeMap::new();

    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(HumanizeError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let res = apply_humanize_note(policy, note)?;
        if res.timing_clamped {
            total_timing_clamps += 1;
        }
        if res.velocity_clamped {
            total_velocity_clamps += 1;
        }
        let entry = accum.entry(res.channel).or_insert((0, 0, 0, 0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += i128::from(res.timing_delta_ticks);
        let abs_t = res.timing_delta_ticks.unsigned_abs();
        if abs_t > entry.2 {
            entry.2 = abs_t;
        }
        entry.3 += i128::from(res.velocity_delta);
        let abs_v = res.velocity_delta.unsigned_abs() as u8;
        if abs_v > entry.4 {
            entry.4 = abs_v;
        }
        if res.timing_clamped {
            entry.5 += 1;
        }
        if res.velocity_clamped {
            entry.6 += 1;
        }
        results.push(res);
    }

    let mut channel_summaries = BTreeMap::new();
    for (channel, (count, sum_t, max_t, sum_v, max_v, tc, vc)) in accum {
        let count_i128 = count as i128;
        let mean_t = round_div_i128(sum_t * MILLI_SCALE, count_i128) as i64;
        let mean_v = round_div_i128(sum_v * MILLI_SCALE, count_i128) as i64;
        channel_summaries.insert(
            channel,
            HumanizeChannelSummary {
                channel,
                note_count: count,
                mean_timing_delta_ticks_milli: mean_t,
                max_abs_timing_delta_ticks: max_t,
                mean_velocity_delta_milli: mean_v,
                max_abs_velocity_delta: max_v,
                timing_clamp_count: tc,
                velocity_clamp_count: vc,
            },
        );
    }

    Ok(HumanizeReport {
        seed: policy.seed,
        ppq: policy.ppq,
        notes: results,
        channel_summaries,
        total_timing_clamps,
        total_velocity_clamps,
    })
}

pub fn verify_bit_exact_reproducibility(
    policy: &HumanizePolicy,
    notes: &[HumanizeNoteInput],
) -> Result<bool, HumanizeError> {
    let first = apply_humanize_batch(policy, notes)?;
    let second = apply_humanize_batch(policy, notes)?;
    Ok(first == second)
}

pub fn summarize_distribution_stats(z_samples: &[i32]) -> DistributionStats {
    if z_samples.is_empty() {
        return DistributionStats {
            sample_count: 0,
            mean_milli: 0,
            variance_milli: 0,
            min_z_milli: 0,
            max_z_milli: 0,
            within_one_sigma_permille: 0,
            within_two_sigma_permille: 0,
            within_three_sigma_permille: 0,
        };
    }

    let n = z_samples.len() as i128;
    let mut sum: i128 = 0;
    let mut min_z = z_samples[0];
    let mut max_z = z_samples[0];
    let mut c1: i128 = 0;
    let mut c2: i128 = 0;
    let mut c3: i128 = 0;

    for &z in z_samples {
        sum += i128::from(z);
        if z < min_z {
            min_z = z;
        }
        if z > max_z {
            max_z = z;
        }
        let abs_z = z.unsigned_abs();
        if abs_z <= 1_000 {
            c1 += 1;
        }
        if abs_z <= 2_000 {
            c2 += 1;
        }
        if abs_z <= 3_000 {
            c3 += 1;
        }
    }

    let mean = round_div_i128(sum, n);
    let mut sq_sum: i128 = 0;
    for &z in z_samples {
        let diff = i128::from(z) - mean;
        sq_sum += diff * diff;
    }
    let variance_milli = round_div_i128(sq_sum, n * MILLI_SCALE) as i64;
    let p1 = round_div_i128(c1 * 1_000, n) as u16;
    let p2 = round_div_i128(c2 * 1_000, n) as u16;
    let p3 = round_div_i128(c3 * 1_000, n) as u16;

    DistributionStats {
        sample_count: z_samples.len(),
        mean_milli: mean as i64,
        variance_milli,
        min_z_milli: min_z,
        max_z_milli: max_z,
        within_one_sigma_permille: p1,
        within_two_sigma_permille: p2,
        within_three_sigma_permille: p3,
    }
}

#[cfg(test)]
mod tests;
