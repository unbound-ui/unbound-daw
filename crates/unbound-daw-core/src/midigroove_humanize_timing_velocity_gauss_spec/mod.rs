use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MAX_TIMING_CAP_TICKS: u32 = 120;
const MAX_VELOCITY_CAP: u32 = 40;
const MIN_GAUSS_SAMPLES: u8 = 2;
const MAX_GAUSS_SAMPLES: u8 = 12;
const MAX_INTENSITY_BPS: u16 = 10_000;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_BATCH_NOTES: usize = 8192;
const Q15_SCALE: i64 = 32_767;
const TIMING_LANE_SALT: u64 = 0x517c_c1b7_2722_0a95;
const VELOCITY_LANE_SALT: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeGaussError {
    InvalidPpq {
        actual: u64,
    },
    TimingLimitExceeded {
        requested: u32,
        max_allowed: u32,
    },
    VelocityLimitExceeded {
        requested: u32,
        max_allowed: u32,
    },
    InvalidGaussianSamples {
        samples: u8,
        min_allowed: u8,
        max_allowed: u8,
    },
    InvalidVelocityRange {
        min_vel: u8,
        max_vel: u8,
    },
    InvalidIntensityBps {
        intensity_bps: u16,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    ChannelTagOutOfRange {
        channel_tag: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    BatchTooLarge {
        count: usize,
        max_allowed: usize,
    },
    TimingClampViolation {
        note_id: u64,
        offset_ticks: i64,
        limit_ticks: i64,
    },
    VelocityClampViolation {
        note_id: u64,
        offset_vel: i16,
        limit_vel: i16,
    },
}

impl fmt::Display for HumanizeGaussError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "时间基准 PPQ 无效：实际值为 {actual}，必须为 {CANONICAL_PPQ}"
                )
            }
            Self::TimingLimitExceeded {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "时值微偏移上限超界：请求 {requested} ticks，允许最大值 {max_allowed} ticks"
                )
            }
            Self::VelocityLimitExceeded {
                requested,
                max_allowed,
            } => {
                write!(
                    f,
                    "力度微偏移上限超界：请求 {requested}，允许最大值 {max_allowed}"
                )
            }
            Self::InvalidGaussianSamples {
                samples,
                min_allowed,
                max_allowed,
            } => {
                write!(
                    f,
                    "伪高斯采样阶数无效：实际为 {samples}，允许范围 {min_allowed}..={max_allowed}"
                )
            }
            Self::InvalidVelocityRange { min_vel, max_vel } => {
                write!(
                    f,
                    "力度输出限幅区间无效：下限 {min_vel}，上限 {max_vel}，必须满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidIntensityBps { intensity_bps } => {
                write!(
                    f,
                    "人性化强度基点超界：实际为 {intensity_bps}，允许范围 0..={MAX_INTENSITY_BPS}"
                )
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度值无效：实际为 {velocity}，必须处于 1..=127"
                )
            }
            Self::ChannelTagOutOfRange { channel_tag } => {
                write!(
                    f,
                    "通道标识越界：实际为 {channel_tag}，允许范围 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "批处理输入存在重复音符编号：{note_id}")
            }
            Self::BatchTooLarge { count, max_allowed } => {
                write!(
                    f,
                    "批处理音符数量超限：实际 {count}，允许最大值 {max_allowed}"
                )
            }
            Self::TimingClampViolation {
                note_id,
                offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 时值偏移 {offset_ticks} ticks 超出限幅 ±{limit_ticks} ticks"
                )
            }
            Self::VelocityClampViolation {
                note_id,
                offset_vel,
                limit_vel,
            } => {
                write!(
                    f,
                    "音符 {note_id} 力度偏移 {offset_vel} 超出限幅 ±{limit_vel}"
                )
            }
        }
    }
}

impl std::error::Error for HumanizeGaussError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeGaussPolicy {
    pub ppq: u64,
    pub max_timing_ticks: u32,
    pub max_velocity_delta: u32,
    pub timing_intensity_bps: u16,
    pub velocity_intensity_bps: u16,
    pub gauss_samples: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub seed: u64,
    pub enforce_non_negative_tick: bool,
}

impl Default for HumanizeGaussPolicy {
    fn default() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            max_timing_ticks: 24,
            max_velocity_delta: 12,
            timing_intensity_bps: MAX_INTENSITY_BPS,
            velocity_intensity_bps: MAX_INTENSITY_BPS,
            gauss_samples: 6,
            min_velocity: MIN_MIDI_VELOCITY,
            max_velocity: MAX_MIDI_VELOCITY,
            seed: 0,
            enforce_non_negative_tick: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeNoteInput {
    pub note_id: u64,
    pub step_index: u32,
    pub channel_tag: u8,
    pub tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeOffset {
    pub note_id: u64,
    pub timing_offset_ticks: i64,
    pub velocity_offset: i16,
    pub humanized_tick: u64,
    pub humanized_velocity: u8,
    pub timing_clamped: bool,
    pub velocity_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeBatchReport {
    pub offsets: BTreeMap<u64, HumanizeOffset>,
    pub clamped_timing_notes: BTreeSet<u64>,
    pub clamped_velocity_notes: BTreeSet<u64>,
    pub max_abs_timing_offset: u64,
    pub max_abs_velocity_offset: u16,
    pub zero_tick_floor_hits: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeAuditVerdict {
    Pass,
    PassWithClamps {
        timing_clamped_count: usize,
        velocity_clamped_count: usize,
    },
    Empty,
}

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn max_timing_cap_ticks() -> u32 {
    MAX_TIMING_CAP_TICKS
}

pub fn max_velocity_cap() -> u32 {
    MAX_VELOCITY_CAP
}

pub fn splitmix64(input: u64) -> u64 {
    let mut z = input.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn derive_note_seed(
    base_seed: u64,
    note_id: u64,
    step_index: u32,
    channel_tag: u8,
    lane_salt: u64,
) -> u64 {
    let s1 = splitmix64(base_seed ^ lane_salt);
    let s2 = splitmix64(s1 ^ note_id);
    let step_ch = (u64::from(step_index) << 8) | u64::from(channel_tag);
    splitmix64(s2 ^ step_ch)
}

pub fn sample_pseudo_gaussian_q15(seed: u64, sample_count: u8) -> i32 {
    let count = sample_count.clamp(MIN_GAUSS_SAMPLES, MAX_GAUSS_SAMPLES);
    let mut state = seed;
    let mut sum: i64 = 0;
    let mut i: u8 = 0;
    while i < count {
        state = splitmix64(state.wrapping_add(u64::from(i)));
        let u = (state >> 48) as i64;
        sum += u;
        i += 1;
    }
    let max_sum = i64::from(count) * 65_535_i64;
    let centered = (sum * 2) - max_sum;
    let scaled = if centered >= 0 {
        (centered * Q15_SCALE + max_sum / 2) / max_sum
    } else {
        (centered * Q15_SCALE - max_sum / 2) / max_sum
    };
    scaled.clamp(-Q15_SCALE, Q15_SCALE) as i32
}

pub fn validate_policy(policy: &HumanizeGaussPolicy) -> Result<(), HumanizeGaussError> {
    if policy.ppq != CANONICAL_PPQ {
        return Err(HumanizeGaussError::InvalidPpq { actual: policy.ppq });
    }
    if policy.max_timing_ticks > MAX_TIMING_CAP_TICKS {
        return Err(HumanizeGaussError::TimingLimitExceeded {
            requested: policy.max_timing_ticks,
            max_allowed: MAX_TIMING_CAP_TICKS,
        });
    }
    if policy.max_velocity_delta > MAX_VELOCITY_CAP {
        return Err(HumanizeGaussError::VelocityLimitExceeded {
            requested: policy.max_velocity_delta,
            max_allowed: MAX_VELOCITY_CAP,
        });
    }
    if policy.gauss_samples < MIN_GAUSS_SAMPLES || policy.gauss_samples > MAX_GAUSS_SAMPLES {
        return Err(HumanizeGaussError::InvalidGaussianSamples {
            samples: policy.gauss_samples,
            min_allowed: MIN_GAUSS_SAMPLES,
            max_allowed: MAX_GAUSS_SAMPLES,
        });
    }
    if policy.min_velocity < MIN_MIDI_VELOCITY
        || policy.max_velocity > MAX_MIDI_VELOCITY
        || policy.min_velocity > policy.max_velocity
    {
        return Err(HumanizeGaussError::InvalidVelocityRange {
            min_vel: policy.min_velocity,
            max_vel: policy.max_velocity,
        });
    }
    if policy.timing_intensity_bps > MAX_INTENSITY_BPS {
        return Err(HumanizeGaussError::InvalidIntensityBps {
            intensity_bps: policy.timing_intensity_bps,
        });
    }
    if policy.velocity_intensity_bps > MAX_INTENSITY_BPS {
        return Err(HumanizeGaussError::InvalidIntensityBps {
            intensity_bps: policy.velocity_intensity_bps,
        });
    }
    Ok(())
}

fn scale_offset_i64(q15: i32, limit: u32, intensity_bps: u16) -> i64 {
    if limit == 0 || intensity_bps == 0 {
        return 0;
    }
    let effective_limit = i128::from(limit) * i128::from(intensity_bps);
    let denom = i128::from(Q15_SCALE) * i128::from(MAX_INTENSITY_BPS);
    let numerator = i128::from(q15) * effective_limit;
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    let max_i128 = i128::from(limit);
    rounded.clamp(-max_i128, max_i128) as i64
}

pub fn compute_note_offset(
    policy: &HumanizeGaussPolicy,
    note: &HumanizeNoteInput,
) -> Result<HumanizeOffset, HumanizeGaussError> {
    validate_policy(policy)?;
    if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
        return Err(HumanizeGaussError::InvalidNoteVelocity {
            note_id: note.note_id,
            velocity: note.velocity,
        });
    }
    if note.channel_tag > MAX_MIDI_CHANNEL {
        return Err(HumanizeGaussError::ChannelTagOutOfRange {
            channel_tag: note.channel_tag,
        });
    }

    let timing_seed = derive_note_seed(
        policy.seed,
        note.note_id,
        note.step_index,
        note.channel_tag,
        TIMING_LANE_SALT,
    );
    let vel_seed = derive_note_seed(
        policy.seed,
        note.note_id,
        note.step_index,
        note.channel_tag,
        VELOCITY_LANE_SALT,
    );

    let timing_q15 = sample_pseudo_gaussian_q15(timing_seed, policy.gauss_samples);
    let vel_q15 = sample_pseudo_gaussian_q15(vel_seed, policy.gauss_samples);

    let raw_timing_offset = scale_offset_i64(
        timing_q15,
        policy.max_timing_ticks,
        policy.timing_intensity_bps,
    );
    let raw_vel_offset = scale_offset_i64(
        vel_q15,
        policy.max_velocity_delta,
        policy.velocity_intensity_bps,
    );

    let timing_limit = i64::from(policy.max_timing_ticks);
    let mut timing_offset_ticks = raw_timing_offset.clamp(-timing_limit, timing_limit);
    let mut timing_clamped = timing_offset_ticks != raw_timing_offset;

    let raw_tick = i128::from(note.tick) + i128::from(timing_offset_ticks);
    let humanized_tick = if policy.enforce_non_negative_tick && raw_tick < 0 {
        timing_clamped = true;
        timing_offset_ticks = -(note.tick as i64);
        0_u64
    } else if raw_tick < 0 {
        0_u64
    } else if raw_tick > i128::from(u64::MAX) {
        timing_clamped = true;
        u64::MAX
    } else {
        raw_tick as u64
    };

    let vel_limit = i64::from(policy.max_velocity_delta);
    let clamped_vel_delta = raw_vel_offset.clamp(-vel_limit, vel_limit);
    let mut velocity_clamped = clamped_vel_delta != raw_vel_offset;

    let raw_vel = i32::from(note.velocity) + clamped_vel_delta as i32;
    let min_vel = i32::from(policy.min_velocity);
    let max_vel = i32::from(policy.max_velocity);
    let humanized_velocity = raw_vel.clamp(min_vel, max_vel) as u8;
    if i32::from(humanized_velocity) != raw_vel {
        velocity_clamped = true;
    }
    let velocity_offset = i16::from(humanized_velocity) - i16::from(note.velocity);

    let offset = HumanizeOffset {
        note_id: note.note_id,
        timing_offset_ticks,
        velocity_offset,
        humanized_tick,
        humanized_velocity,
        timing_clamped,
        velocity_clamped,
    };
    verify_offset_bounds(policy, note, &offset)?;
    Ok(offset)
}

pub fn verify_offset_bounds(
    policy: &HumanizeGaussPolicy,
    note: &HumanizeNoteInput,
    offset: &HumanizeOffset,
) -> Result<(), HumanizeGaussError> {
    let timing_limit = i64::from(policy.max_timing_ticks);
    if offset.timing_offset_ticks < -timing_limit || offset.timing_offset_ticks > timing_limit {
        return Err(HumanizeGaussError::TimingClampViolation {
            note_id: note.note_id,
            offset_ticks: offset.timing_offset_ticks,
            limit_ticks: timing_limit,
        });
    }
    let vel_limit = i16::try_from(policy.max_velocity_delta).unwrap_or(i16::MAX);
    if offset.velocity_offset < -vel_limit || offset.velocity_offset > vel_limit {
        return Err(HumanizeGaussError::VelocityClampViolation {
            note_id: note.note_id,
            offset_vel: offset.velocity_offset,
            limit_vel: vel_limit,
        });
    }
    Ok(())
}

pub fn apply_humanize_batch(
    policy: &HumanizeGaussPolicy,
    notes: &[HumanizeNoteInput],
) -> Result<HumanizeBatchReport, HumanizeGaussError> {
    validate_policy(policy)?;
    if notes.len() > MAX_BATCH_NOTES {
        return Err(HumanizeGaussError::BatchTooLarge {
            count: notes.len(),
            max_allowed: MAX_BATCH_NOTES,
        });
    }

    let mut offsets: BTreeMap<u64, HumanizeOffset> = BTreeMap::new();
    let mut clamped_timing_notes: BTreeSet<u64> = BTreeSet::new();
    let mut clamped_velocity_notes: BTreeSet<u64> = BTreeSet::new();
    let mut max_abs_timing_offset: u64 = 0;
    let mut max_abs_velocity_offset: u16 = 0;
    let mut zero_tick_floor_hits: usize = 0;

    for note in notes {
        if offsets.contains_key(&note.note_id) {
            return Err(HumanizeGaussError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let offset = compute_note_offset(policy, note)?;
        if offset.timing_clamped {
            clamped_timing_notes.insert(note.note_id);
        }
        if offset.velocity_clamped {
            clamped_velocity_notes.insert(note.note_id);
        }
        if note.tick > 0 && offset.humanized_tick == 0 {
            zero_tick_floor_hits += 1;
        }
        let abs_timing = offset.timing_offset_ticks.unsigned_abs();
        if abs_timing > max_abs_timing_offset {
            max_abs_timing_offset = abs_timing;
        }
        let abs_vel = offset.velocity_offset.unsigned_abs();
        if abs_vel > max_abs_velocity_offset {
            max_abs_velocity_offset = abs_vel;
        }
        offsets.insert(note.note_id, offset);
    }

    Ok(HumanizeBatchReport {
        offsets,
        clamped_timing_notes,
        clamped_velocity_notes,
        max_abs_timing_offset,
        max_abs_velocity_offset,
        zero_tick_floor_hits,
    })
}

pub fn summarize_batch_verdict(report: &HumanizeBatchReport) -> HumanizeAuditVerdict {
    if report.offsets.is_empty() {
        return HumanizeAuditVerdict::Empty;
    }
    let timing_clamped_count = report.clamped_timing_notes.len();
    let velocity_clamped_count = report.clamped_velocity_notes.len();
    if timing_clamped_count == 0 && velocity_clamped_count == 0 {
        HumanizeAuditVerdict::Pass
    } else {
        HumanizeAuditVerdict::PassWithClamps {
            timing_clamped_count,
            velocity_clamped_count,
        }
    }
}

pub fn compute_timing_histogram(offsets: &BTreeMap<u64, HumanizeOffset>) -> BTreeMap<i8, usize> {
    let mut bins: BTreeMap<i8, usize> = BTreeMap::new();
    for offset in offsets.values() {
        let bucket = (offset.timing_offset_ticks / 4).clamp(-32, 32) as i8;
        let entry = bins.entry(bucket).or_insert(0);
        *entry += 1;
    }
    bins
}

#[cfg(test)]
mod tests;
