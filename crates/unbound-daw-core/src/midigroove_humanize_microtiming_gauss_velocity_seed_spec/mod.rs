use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ_BASE: u32 = 960;
const MAX_PPQ: u32 = 9600;
const MAX_TIMING_LIMIT_TICKS: i64 = 120;
const MAX_TIMING_SIGMA_TICKS: f64 = 120.0;
const MAX_TIMING_BIAS_TICKS: i64 = 60;
const MAX_VELOCITY_LIMIT: i16 = 40;
const MAX_VELOCITY_SIGMA: f64 = 40.0;
const MAX_VELOCITY_BIAS: i16 = 20;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_TRUNCATION_SIGMA: f64 = 6.0;
const MIN_TRUNCATION_SIGMA: f64 = 0.5;
const MAX_DRIFT_DECAY: f64 = 0.95;
const MAX_BATCH_NOTES: usize = 8192;
const MAX_CHANNEL_TAG: u32 = 15;
const STREAM_TIMING: u64 = 0x5449_4D45_0000_0001;
const STREAM_VELOCITY: u64 = 0x5645_4C4F_0000_0002;
const TWO_PI: f64 = core::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanizeDistributionMode {
    TruncatedGaussian,
    IrwinHallApprox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingClampPolicy {
    ClampZero,
    ReflectAtZero,
    RejectUnderflow,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeSpecError {
    InvalidPpq {
        actual: u32,
    },
    TimingSigmaOutOfRange {
        sigma_ticks: f64,
        limit_ticks: f64,
    },
    TimingBoundOutOfRange {
        bound_ticks: i64,
        limit_ticks: i64,
    },
    TimingBiasOutOfRange {
        bias_ticks: i64,
        limit_ticks: i64,
    },
    VelocitySigmaOutOfRange {
        sigma_velocity: f64,
        limit_velocity: f64,
    },
    VelocityBoundOutOfRange {
        bound_velocity: i16,
        limit_velocity: i16,
    },
    VelocityBiasOutOfRange {
        bias_velocity: i16,
        limit_velocity: i16,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidInputVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidStrength {
        field: &'static str,
        value: f64,
    },
    InvalidTruncationSigma {
        value: f64,
    },
    InvalidDriftDecay {
        value: f64,
    },
    InvalidChannelTag {
        channel_tag: u32,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    BatchTooLarge {
        count: usize,
        limit: usize,
    },
    EmptyNotes,
    TickUnderflow {
        note_id: u64,
        base_tick: u64,
        offset_ticks: i64,
    },
    OffsetOverflow {
        raw_offset: i64,
    },
    BoundViolation {
        note_id: u64,
        field: &'static str,
        actual: i64,
        limit: i64,
    },
}

impl fmt::Display for HumanizeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "无效的时间基准分辨率：{actual}，允许范围为 1..={MAX_PPQ}"
                )
            }
            Self::TimingSigmaOutOfRange {
                sigma_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "微时值高斯标准差超出边界：{sigma_ticks}，允许范围为 0.0..={limit_ticks}"
                )
            }
            Self::TimingBoundOutOfRange {
                bound_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "微时值抖动硬边界超出上限：{bound_ticks}，允许范围为 0..={limit_ticks}"
                )
            }
            Self::TimingBiasOutOfRange {
                bias_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "微时值漂移偏置超出边界：{bias_ticks}，允许范围为 -{limit_ticks}..={limit_ticks}"
                )
            }
            Self::VelocitySigmaOutOfRange {
                sigma_velocity,
                limit_velocity,
            } => {
                write!(
                    f,
                    "力度高斯标准差超出边界：{sigma_velocity}，允许范围为 0.0..={limit_velocity}"
                )
            }
            Self::VelocityBoundOutOfRange {
                bound_velocity,
                limit_velocity,
            } => {
                write!(
                    f,
                    "力度漂移硬边界超出上限：{bound_velocity}，允许范围为 0..={limit_velocity}"
                )
            }
            Self::VelocityBiasOutOfRange {
                bias_velocity,
                limit_velocity,
            } => {
                write!(
                    f,
                    "力度漂移偏置超出边界：{bias_velocity}，允许范围为 -{limit_velocity}..={limit_velocity}"
                )
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度输出范围非法：[{min_velocity}, {max_velocity}]，须满足 1 <= min <= max <= 127"
                )
            }
            Self::InvalidInputVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 输入力度非法：{velocity}，允许范围为 1..=127"
                )
            }
            Self::InvalidStrength { field, value } => {
                write!(f, "权重参数 {field} 非法：{value}，允许范围为 0.0..=1.0")
            }
            Self::InvalidTruncationSigma { value } => {
                write!(
                    f,
                    "高斯截断倍数非法：{value}，允许范围为 {MIN_TRUNCATION_SIGMA}..={MAX_TRUNCATION_SIGMA}"
                )
            }
            Self::InvalidDriftDecay { value } => {
                write!(
                    f,
                    "时序漂移衰减系数非法：{value}，允许范围为 0.0..={MAX_DRIFT_DECAY}"
                )
            }
            Self::InvalidChannelTag { channel_tag } => {
                write!(
                    f,
                    "通道标签非法：{channel_tag}，允许范围为 0..={MAX_CHANNEL_TAG}"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识：{note_id}")
            }
            Self::BatchTooLarge { count, limit } => {
                write!(f, "批量音符数量超出上限：{count}，最大允许 {limit}")
            }
            Self::EmptyNotes => {
                write!(f, "输入音符序列为空，无法执行人性化计算")
            }
            Self::TickUnderflow {
                note_id,
                base_tick,
                offset_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 应用微时值偏移后发生下溢：基准 {base_tick}，偏移 {offset_ticks}"
                )
            }
            Self::OffsetOverflow { raw_offset } => {
                write!(f, "微时值比例换算溢出：{raw_offset}")
            }
            Self::BoundViolation {
                note_id,
                field,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "音符 {note_id} 字段 {field} 越界：实际值 {actual}，允许上限 {limit}"
                )
            }
        }
    }
}

impl Error for HumanizeSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeSeedSpec {
    pub seed: u64,
    pub ppq: u32,
    pub channel_tag: u32,
    pub distribution: HumanizeDistributionMode,
    pub timing_sigma_ticks: f64,
    pub timing_bound_ticks: i64,
    pub timing_bias_ticks: i64,
    pub timing_strength: f64,
    pub timing_clamp_policy: TimingClampPolicy,
    pub velocity_sigma: f64,
    pub velocity_bound: i16,
    pub velocity_bias: i16,
    pub velocity_strength: f64,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub truncation_sigma: f64,
    pub drift_decay: f64,
}

impl Default for HumanizeSeedSpec {
    fn default() -> Self {
        Self {
            seed: 0x2027_0102_0000_0189,
            ppq: PPQ_BASE,
            channel_tag: 0,
            distribution: HumanizeDistributionMode::TruncatedGaussian,
            timing_sigma_ticks: 8.0,
            timing_bound_ticks: 24,
            timing_bias_ticks: 0,
            timing_strength: 1.0,
            timing_clamp_policy: TimingClampPolicy::ClampZero,
            velocity_sigma: 6.0,
            velocity_bound: 18,
            velocity_bias: 0,
            velocity_strength: 1.0,
            velocity_min: MIN_MIDI_VELOCITY,
            velocity_max: MAX_MIDI_VELOCITY,
            truncation_sigma: 3.0,
            drift_decay: 0.25,
        }
    }
}

impl HumanizeSeedSpec {
    pub fn validate(&self) -> Result<(), HumanizeSpecError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(HumanizeSpecError::InvalidPpq { actual: self.ppq });
        }
        if self.channel_tag > MAX_CHANNEL_TAG {
            return Err(HumanizeSpecError::InvalidChannelTag {
                channel_tag: self.channel_tag,
            });
        }
        if !self.timing_sigma_ticks.is_finite()
            || self.timing_sigma_ticks < 0.0
            || self.timing_sigma_ticks > MAX_TIMING_SIGMA_TICKS
        {
            return Err(HumanizeSpecError::TimingSigmaOutOfRange {
                sigma_ticks: self.timing_sigma_ticks,
                limit_ticks: MAX_TIMING_SIGMA_TICKS,
            });
        }
        if self.timing_bound_ticks < 0 || self.timing_bound_ticks > MAX_TIMING_LIMIT_TICKS {
            return Err(HumanizeSpecError::TimingBoundOutOfRange {
                bound_ticks: self.timing_bound_ticks,
                limit_ticks: MAX_TIMING_LIMIT_TICKS,
            });
        }
        if self.timing_bias_ticks < -MAX_TIMING_BIAS_TICKS
            || self.timing_bias_ticks > MAX_TIMING_BIAS_TICKS
        {
            return Err(HumanizeSpecError::TimingBiasOutOfRange {
                bias_ticks: self.timing_bias_ticks,
                limit_ticks: MAX_TIMING_BIAS_TICKS,
            });
        }
        if !self.timing_strength.is_finite()
            || self.timing_strength < 0.0
            || self.timing_strength > 1.0
        {
            return Err(HumanizeSpecError::InvalidStrength {
                field: "timing_strength",
                value: self.timing_strength,
            });
        }
        if !self.velocity_sigma.is_finite()
            || self.velocity_sigma < 0.0
            || self.velocity_sigma > MAX_VELOCITY_SIGMA
        {
            return Err(HumanizeSpecError::VelocitySigmaOutOfRange {
                sigma_velocity: self.velocity_sigma,
                limit_velocity: MAX_VELOCITY_SIGMA,
            });
        }
        if self.velocity_bound < 0 || self.velocity_bound > MAX_VELOCITY_LIMIT {
            return Err(HumanizeSpecError::VelocityBoundOutOfRange {
                bound_velocity: self.velocity_bound,
                limit_velocity: MAX_VELOCITY_LIMIT,
            });
        }
        if self.velocity_bias < -MAX_VELOCITY_BIAS || self.velocity_bias > MAX_VELOCITY_BIAS {
            return Err(HumanizeSpecError::VelocityBiasOutOfRange {
                bias_velocity: self.velocity_bias,
                limit_velocity: MAX_VELOCITY_BIAS,
            });
        }
        if !self.velocity_strength.is_finite()
            || self.velocity_strength < 0.0
            || self.velocity_strength > 1.0
        {
            return Err(HumanizeSpecError::InvalidStrength {
                field: "velocity_strength",
                value: self.velocity_strength,
            });
        }
        if self.velocity_min < MIN_MIDI_VELOCITY
            || self.velocity_max > MAX_MIDI_VELOCITY
            || self.velocity_min > self.velocity_max
        {
            return Err(HumanizeSpecError::InvalidVelocityRange {
                min_velocity: self.velocity_min,
                max_velocity: self.velocity_max,
            });
        }
        if !self.truncation_sigma.is_finite()
            || self.truncation_sigma < MIN_TRUNCATION_SIGMA
            || self.truncation_sigma > MAX_TRUNCATION_SIGMA
        {
            return Err(HumanizeSpecError::InvalidTruncationSigma {
                value: self.truncation_sigma,
            });
        }
        if !self.drift_decay.is_finite()
            || self.drift_decay < 0.0
            || self.drift_decay > MAX_DRIFT_DECAY
        {
            return Err(HumanizeSpecError::InvalidDriftDecay {
                value: self.drift_decay,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawNoteEvent {
    pub note_id: u64,
    pub step_index: u32,
    pub note_on_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub pitch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizedNoteEvent {
    pub note_id: u64,
    pub original_tick: u64,
    pub humanized_tick: u64,
    pub timing_offset_ticks: i64,
    pub duration_ticks: u64,
    pub original_velocity: u8,
    pub humanized_velocity: u8,
    pub velocity_offset: i16,
    pub pitch: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeBatchStats {
    pub note_count: usize,
    pub mean_timing_offset_ticks: f64,
    pub min_timing_offset_ticks: i64,
    pub max_timing_offset_ticks: i64,
    pub std_timing_offset_ticks: f64,
    pub mean_velocity_offset: f64,
    pub min_velocity_offset: i16,
    pub max_velocity_offset: i16,
    pub std_velocity_offset: f64,
    pub timing_clamped_count: usize,
    pub velocity_clamped_count: usize,
    pub drift_state_by_channel: BTreeMap<u32, (f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeBatchReport {
    pub notes: Vec<HumanizedNoteEvent>,
    pub stats: HumanizeBatchStats,
    pub seen_note_ids: BTreeSet<u64>,
    pub first_offset_by_step: BTreeMap<u32, i64>,
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn mix_note_seed(
    seed: u64,
    note_id: u64,
    step_index: u32,
    channel_tag: u32,
    stream_id: u64,
) -> u64 {
    let s1 = splitmix64(seed ^ stream_id);
    let s2 = splitmix64(s1 ^ note_id);
    let s3 = splitmix64(s2 ^ u64::from(step_index));
    splitmix64(s3 ^ u64::from(channel_tag))
}

fn u64_to_unit_open(bits: u64) -> f64 {
    let mantissa = (bits >> 11) as f64;
    (mantissa + 0.5) / ((1_u64 << 53) as f64)
}

fn sample_standard_normal(seed: u64, mode: HumanizeDistributionMode) -> f64 {
    match mode {
        HumanizeDistributionMode::TruncatedGaussian => {
            let u1 = u64_to_unit_open(splitmix64(seed));
            let u2 = u64_to_unit_open(splitmix64(seed.wrapping_add(1)));
            let radius = (-2.0 * u1.ln()).sqrt();
            radius * (TWO_PI * u2).cos()
        }
        HumanizeDistributionMode::IrwinHallApprox => {
            let mut sum = 0.0;
            let mut state = seed;
            let mut idx = 0_u8;
            while idx < 12 {
                state = splitmix64(state);
                sum += u64_to_unit_open(state);
                idx += 1;
            }
            sum - 6.0
        }
    }
}

pub fn scale_offset_between_ppq(
    offset_ticks: i64,
    source_ppq: u32,
    target_ppq: u32,
) -> Result<i64, HumanizeSpecError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(HumanizeSpecError::InvalidPpq { actual: source_ppq });
    }
    if target_ppq == 0 || target_ppq > MAX_PPQ {
        return Err(HumanizeSpecError::InvalidPpq { actual: target_ppq });
    }
    let numerator = i128::from(offset_ticks) * i128::from(target_ppq);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| HumanizeSpecError::OffsetOverflow {
        raw_offset: offset_ticks,
    })
}

pub fn evaluate_single_note(
    spec: &HumanizeSeedSpec,
    note: &RawNoteEvent,
    prev_timing_drift: f64,
    prev_velocity_drift: f64,
) -> Result<(HumanizedNoteEvent, f64, f64, bool, bool), HumanizeSpecError> {
    spec.validate()?;
    if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
        return Err(HumanizeSpecError::InvalidInputVelocity {
            note_id: note.note_id,
            velocity: note.velocity,
        });
    }

    let timing_seed = mix_note_seed(
        spec.seed,
        note.note_id,
        note.step_index,
        spec.channel_tag,
        STREAM_TIMING,
    );
    let vel_seed = mix_note_seed(
        spec.seed,
        note.note_id,
        note.step_index,
        spec.channel_tag,
        STREAM_VELOCITY,
    );

    let z_t = sample_standard_normal(timing_seed, spec.distribution)
        .clamp(-spec.truncation_sigma, spec.truncation_sigma);
    let z_v = sample_standard_normal(vel_seed, spec.distribution)
        .clamp(-spec.truncation_sigma, spec.truncation_sigma);

    let innovation_scale = (1.0 - spec.drift_decay * spec.drift_decay).sqrt();
    let next_timing_drift = spec.drift_decay * prev_timing_drift + innovation_scale * z_t;
    let next_velocity_drift = spec.drift_decay * prev_velocity_drift + innovation_scale * z_v;

    let raw_timing = (next_timing_drift * spec.timing_sigma_ticks + spec.timing_bias_ticks as f64)
        * spec.timing_strength;
    let raw_timing_ticks = raw_timing.round() as i64;
    let clamped_timing_ticks =
        raw_timing_ticks.clamp(-spec.timing_bound_ticks, spec.timing_bound_ticks);
    let mut timing_clamped = clamped_timing_ticks != raw_timing_ticks;

    let scaled_timing_ticks = scale_offset_between_ppq(clamped_timing_ticks, PPQ_BASE, spec.ppq)?;

    let (humanized_tick, final_timing_offset) = if scaled_timing_ticks >= 0 {
        let added = note.note_on_tick.saturating_add(scaled_timing_ticks as u64);
        let eff = i64::try_from(added.saturating_sub(note.note_on_tick)).map_err(|_| {
            HumanizeSpecError::OffsetOverflow {
                raw_offset: scaled_timing_ticks,
            }
        })?;
        (added, eff)
    } else {
        let abs_shift = scaled_timing_ticks.unsigned_abs();
        if abs_shift <= note.note_on_tick {
            (note.note_on_tick - abs_shift, scaled_timing_ticks)
        } else {
            timing_clamped = true;
            match spec.timing_clamp_policy {
                TimingClampPolicy::ClampZero => {
                    let eff = -i64::try_from(note.note_on_tick).map_err(|_| {
                        HumanizeSpecError::OffsetOverflow {
                            raw_offset: scaled_timing_ticks,
                        }
                    })?;
                    (0, eff)
                }
                TimingClampPolicy::ReflectAtZero => {
                    let reflected = abs_shift - note.note_on_tick;
                    let eff = i64::try_from(reflected.saturating_sub(note.note_on_tick)).map_err(
                        |_| HumanizeSpecError::OffsetOverflow {
                            raw_offset: scaled_timing_ticks,
                        },
                    )?;
                    (reflected, eff)
                }
                TimingClampPolicy::RejectUnderflow => {
                    return Err(HumanizeSpecError::TickUnderflow {
                        note_id: note.note_id,
                        base_tick: note.note_on_tick,
                        offset_ticks: scaled_timing_ticks,
                    });
                }
            }
        }
    };

    let raw_vel = (next_velocity_drift * spec.velocity_sigma + f64::from(spec.velocity_bias))
        * spec.velocity_strength;
    let raw_vel_delta = raw_vel.round() as i16;
    let clamped_vel_delta = raw_vel_delta.clamp(-spec.velocity_bound, spec.velocity_bound);
    let mut velocity_clamped = clamped_vel_delta != raw_vel_delta;

    let candidate_vel = i16::from(note.velocity) + clamped_vel_delta;
    let min_v = i16::from(spec.velocity_min);
    let max_v = i16::from(spec.velocity_max);
    let bounded_vel = candidate_vel.clamp(min_v, max_v);
    if bounded_vel != candidate_vel {
        velocity_clamped = true;
    }
    let humanized_velocity = bounded_vel as u8;
    let final_velocity_offset = bounded_vel - i16::from(note.velocity);

    let event = HumanizedNoteEvent {
        note_id: note.note_id,
        original_tick: note.note_on_tick,
        humanized_tick,
        timing_offset_ticks: final_timing_offset,
        duration_ticks: note.duration_ticks,
        original_velocity: note.velocity,
        humanized_velocity,
        velocity_offset: final_velocity_offset,
        pitch: note.pitch,
    };

    Ok((
        event,
        next_timing_drift,
        next_velocity_drift,
        timing_clamped,
        velocity_clamped,
    ))
}

pub fn evaluate_humanize_batch(
    spec: &HumanizeSeedSpec,
    notes: &[RawNoteEvent],
) -> Result<HumanizeBatchReport, HumanizeSpecError> {
    spec.validate()?;
    if notes.is_empty() {
        return Err(HumanizeSpecError::EmptyNotes);
    }
    if notes.len() > MAX_BATCH_NOTES {
        return Err(HumanizeSpecError::BatchTooLarge {
            count: notes.len(),
            limit: MAX_BATCH_NOTES,
        });
    }

    let mut seen_note_ids = BTreeSet::new();
    let mut first_offset_by_step = BTreeMap::new();
    let mut out = Vec::with_capacity(notes.len());
    let mut prev_t = 0.0;
    let mut prev_v = 0.0;
    let mut timing_clamped_count = 0_usize;
    let mut velocity_clamped_count = 0_usize;

    let mut sum_t = 0.0;
    let mut sum_v = 0.0;
    let mut min_t = i64::MAX;
    let mut max_t = i64::MIN;
    let mut min_v = i16::MAX;
    let mut max_v = i16::MIN;

    for note in notes {
        if !seen_note_ids.insert(note.note_id) {
            return Err(HumanizeSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let (event, next_t, next_v, t_clamped, v_clamped) =
            evaluate_single_note(spec, note, prev_t, prev_v)?;
        prev_t = next_t;
        prev_v = next_v;
        if t_clamped {
            timing_clamped_count += 1;
        }
        if v_clamped {
            velocity_clamped_count += 1;
        }
        first_offset_by_step
            .entry(note.step_index)
            .or_insert(event.timing_offset_ticks);

        sum_t += event.timing_offset_ticks as f64;
        sum_v += f64::from(event.velocity_offset);
        if event.timing_offset_ticks < min_t {
            min_t = event.timing_offset_ticks;
        }
        if event.timing_offset_ticks > max_t {
            max_t = event.timing_offset_ticks;
        }
        if event.velocity_offset < min_v {
            min_v = event.velocity_offset;
        }
        if event.velocity_offset > max_v {
            max_v = event.velocity_offset;
        }
        out.push(event);
    }

    let n = out.len() as f64;
    let mean_t = sum_t / n;
    let mean_v = sum_v / n;
    let mut var_t = 0.0;
    let mut var_v = 0.0;
    for ev in &out {
        let dt = ev.timing_offset_ticks as f64 - mean_t;
        let dv = f64::from(ev.velocity_offset) - mean_v;
        var_t += dt * dt;
        var_v += dv * dv;
    }

    let mut drift_state_by_channel = BTreeMap::new();
    drift_state_by_channel.insert(spec.channel_tag, (prev_t, prev_v));

    let stats = HumanizeBatchStats {
        note_count: out.len(),
        mean_timing_offset_ticks: mean_t,
        min_timing_offset_ticks: min_t,
        max_timing_offset_ticks: max_t,
        std_timing_offset_ticks: (var_t / n).sqrt(),
        mean_velocity_offset: mean_v,
        min_velocity_offset: min_v,
        max_velocity_offset: max_v,
        std_velocity_offset: (var_v / n).sqrt(),
        timing_clamped_count,
        velocity_clamped_count,
        drift_state_by_channel,
    };

    Ok(HumanizeBatchReport {
        notes: out,
        stats,
        seen_note_ids,
        first_offset_by_step,
    })
}

pub fn verify_batch_bounds(
    spec: &HumanizeSeedSpec,
    report: &HumanizeBatchReport,
) -> Result<(), HumanizeSpecError> {
    spec.validate()?;
    let timing_limit = scale_offset_between_ppq(spec.timing_bound_ticks, PPQ_BASE, spec.ppq)?;
    let velocity_limit = i64::from(spec.velocity_bound);

    for ev in &report.notes {
        if ev.timing_offset_ticks.abs() > timing_limit
            && spec.timing_clamp_policy != TimingClampPolicy::ReflectAtZero
        {
            return Err(HumanizeSpecError::BoundViolation {
                note_id: ev.note_id,
                field: "timing_offset_ticks",
                actual: ev.timing_offset_ticks,
                limit: timing_limit,
            });
        }
        if i64::from(ev.velocity_offset).abs() > velocity_limit {
            return Err(HumanizeSpecError::BoundViolation {
                note_id: ev.note_id,
                field: "velocity_offset",
                actual: i64::from(ev.velocity_offset),
                limit: velocity_limit,
            });
        }
        if ev.humanized_velocity < spec.velocity_min || ev.humanized_velocity > spec.velocity_max {
            return Err(HumanizeSpecError::BoundViolation {
                note_id: ev.note_id,
                field: "humanized_velocity",
                actual: i64::from(ev.humanized_velocity),
                limit: i64::from(spec.velocity_max),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
