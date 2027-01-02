use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SPLITMIX_INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_MUL_A: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_MUL_B: u64 = 0x94d0_49bb_1331_11eb;
const BPS_SCALE: i64 = 10_000;
const BPS_SCALE_U32: u32 = 10_000;
const MAX_CHANNEL: u8 = 15;
const MAX_PITCH: u8 = 127;
const MIN_VELOCITY_VALUE: u8 = 1;
const MAX_VELOCITY_VALUE: u8 = 127;
const MAX_VELOCITY_JITTER: u8 = 64;
const MAX_TIMING_MULTIPLIER: i64 = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HumanizeError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidMaxTimingOffset {
        max_offset_ticks: i64,
        limit_ticks: i64,
    },
    InvalidTimingStrength {
        strength_bps: u32,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityJitter {
        jitter: u8,
    },
    InvalidVelocityStrength {
        strength_bps: u32,
    },
    InvalidOverlapGap {
        min_gap_ticks: i64,
        limit_ticks: i64,
    },
    InvalidMinimumDuration {
        min_duration_ticks: i64,
    },
    InvalidQuantizeGuardGrid {
        grid_ticks: i64,
    },
    InvalidDuration {
        note_id: u64,
        duration_ticks: i64,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidNoteStart {
        note_id: u64,
        start_tick: i64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度数无效：{ppq}，必须大于零")
            }
            Self::InvalidMaxTimingOffset {
                max_offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "最大时值微偏无效：{max_offset_ticks}，允许范围为 0 到 {limit_ticks}"
                )
            }
            Self::InvalidTimingStrength { strength_bps } => {
                write!(
                    f,
                    "时值人性化强度无效：{strength_bps}，允许范围为 0 到 10000"
                )
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度边界无效：最小值 {min_velocity}，最大值 {max_velocity}，须满足 1 <= 最小值 <= 最大值 <= 127"
                )
            }
            Self::InvalidVelocityJitter { jitter } => {
                write!(f, "力度抖动幅度无效：{jitter}，允许范围为 0 到 64")
            }
            Self::InvalidVelocityStrength { strength_bps } => {
                write!(
                    f,
                    "力度人性化强度无效：{strength_bps}，允许范围为 0 到 10000"
                )
            }
            Self::InvalidOverlapGap {
                min_gap_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "同音高音符最小防护间隔无效：{min_gap_ticks}，允许范围为 0 到 {limit_ticks}"
                )
            }
            Self::InvalidMinimumDuration { min_duration_ticks } => {
                write!(f, "最小允许音符时值无效：{min_duration_ticks}，必须大于零")
            }
            Self::InvalidQuantizeGuardGrid { grid_ticks } => {
                write!(f, "强拍保护网格刻度无效：{grid_ticks}，不能为负数")
            }
            Self::InvalidDuration {
                note_id,
                duration_ticks,
            } => {
                write!(f, "音符 {note_id} 的时值无效：{duration_ticks}，必须大于零")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 的通道编号无效：{channel}，允许范围为 0 到 15"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 的音高编号无效：{pitch}，允许范围为 0 到 127"
                )
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度值无效：{velocity}，允许范围为 1 到 127"
                )
            }
            Self::InvalidNoteStart {
                note_id,
                start_tick,
            } => {
                write!(f, "音符 {note_id} 的起始刻度无效：{start_tick}，不能为负数")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符集合存在重复编号：{note_id}")
            }
        }
    }
}

impl std::error::Error for HumanizeError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DistributionKind {
    Uniform,
    Triangular,
    GaussianApprox,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OverlapPolicy {
    TrimPrevious,
    DelayNext,
    PreserveShortest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub ppq: u32,
    pub timing_distribution: DistributionKind,
    pub max_timing_offset_ticks: i64,
    pub timing_strength_bps: u32,
    pub velocity_distribution: DistributionKind,
    pub velocity_jitter: u8,
    pub velocity_strength_bps: u32,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub overlap_policy: OverlapPolicy,
    pub min_overlap_gap_ticks: i64,
    pub min_note_duration_ticks: i64,
    pub preserve_downbeat: bool,
    pub quantize_guard_grid_ticks: i64,
}

impl HumanizeConfig {
    pub fn default_with_seed(seed: u64, ppq: u32) -> Self {
        let default_offset = i64::from(ppq / 16).max(1);
        let default_gap = i64::from(ppq / 64).max(1);
        Self {
            seed,
            ppq,
            timing_distribution: DistributionKind::Triangular,
            max_timing_offset_ticks: default_offset,
            timing_strength_bps: BPS_SCALE_U32,
            velocity_distribution: DistributionKind::GaussianApprox,
            velocity_jitter: 12,
            velocity_strength_bps: BPS_SCALE_U32,
            min_velocity: 16,
            max_velocity: 120,
            overlap_policy: OverlapPolicy::TrimPrevious,
            min_overlap_gap_ticks: default_gap,
            min_note_duration_ticks: 1,
            preserve_downbeat: true,
            quantize_guard_grid_ticks: i64::from(ppq) * 4,
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq == 0 {
            return Err(HumanizeError::InvalidPpq { ppq: self.ppq });
        }
        let timing_limit = i64::from(self.ppq).saturating_mul(MAX_TIMING_MULTIPLIER);
        if self.max_timing_offset_ticks < 0 || self.max_timing_offset_ticks > timing_limit {
            return Err(HumanizeError::InvalidMaxTimingOffset {
                max_offset_ticks: self.max_timing_offset_ticks,
                limit_ticks: timing_limit,
            });
        }
        if self.timing_strength_bps > BPS_SCALE_U32 {
            return Err(HumanizeError::InvalidTimingStrength {
                strength_bps: self.timing_strength_bps,
            });
        }
        if self.min_velocity < MIN_VELOCITY_VALUE
            || self.max_velocity > MAX_VELOCITY_VALUE
            || self.min_velocity > self.max_velocity
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        if self.velocity_jitter > MAX_VELOCITY_JITTER {
            return Err(HumanizeError::InvalidVelocityJitter {
                jitter: self.velocity_jitter,
            });
        }
        if self.velocity_strength_bps > BPS_SCALE_U32 {
            return Err(HumanizeError::InvalidVelocityStrength {
                strength_bps: self.velocity_strength_bps,
            });
        }
        let gap_limit = i64::from(self.ppq);
        if self.min_overlap_gap_ticks < 0 || self.min_overlap_gap_ticks > gap_limit {
            return Err(HumanizeError::InvalidOverlapGap {
                min_gap_ticks: self.min_overlap_gap_ticks,
                limit_ticks: gap_limit,
            });
        }
        if self.min_note_duration_ticks <= 0 {
            return Err(HumanizeError::InvalidMinimumDuration {
                min_duration_ticks: self.min_note_duration_ticks,
            });
        }
        if self.quantize_guard_grid_ticks < 0 {
            return Err(HumanizeError::InvalidQuantizeGuardGrid {
                grid_ticks: self.quantize_guard_grid_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: i64,
    pub duration_ticks: i64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn end_tick(&self) -> i64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HumanizedNote {
    pub note: MidiNoteEvent,
    pub timing_offset_ticks: i64,
    pub velocity_delta: i16,
    pub overlap_trimmed_ticks: i64,
    pub overlap_delayed_ticks: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverlapAdjustment {
    pub channel: u8,
    pub pitch: u8,
    pub previous_note_id: u64,
    pub next_note_id: u64,
    pub trimmed_ticks: i64,
    pub delayed_ticks: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HumanizeStats {
    pub note_count: usize,
    pub moved_note_count: usize,
    pub downbeat_protected_count: usize,
    pub velocity_changed_count: usize,
    pub overlap_adjusted_count: usize,
    pub min_timing_offset_ticks: i64,
    pub max_timing_offset_ticks: i64,
    pub total_abs_timing_offset_ticks: u64,
    pub min_velocity_delta: i16,
    pub max_velocity_delta: i16,
    pub total_abs_velocity_delta: u64,
    pub by_channel_counts: BTreeMap<u8, usize>,
    pub by_pitch_counts: BTreeMap<u8, usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HumanizeReport {
    pub notes: Vec<HumanizedNote>,
    pub adjustments: Vec<OverlapAdjustment>,
    pub stats: HumanizeStats,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(SPLITMIX_INCREMENT),
        }
    }

    pub fn derive_note_prng(base_seed: u64, channel: u8, pitch: u8, note_id: u64) -> Self {
        let mut mixed = base_seed.wrapping_add(SPLITMIX_INCREMENT);
        mixed = mix_u64(mixed ^ note_id.wrapping_mul(SPLITMIX_MUL_A));
        let key = (u64::from(channel) << 8) | u64::from(pitch);
        mixed = mix_u64(mixed ^ key.wrapping_mul(SPLITMIX_MUL_B));
        Self { state: mixed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        mix_u64(self.state)
    }

    pub fn next_unit_signed_bps(&mut self) -> i64 {
        let span = (BPS_SCALE * 2 + 1) as u64;
        let sample = (self.next_u64() % span) as i64;
        sample - BPS_SCALE
    }

    pub fn sample_distribution_bps(&mut self, kind: DistributionKind) -> i64 {
        match kind {
            DistributionKind::Uniform => self.next_unit_signed_bps(),
            DistributionKind::Triangular => {
                let a = self.next_unit_signed_bps();
                let b = self.next_unit_signed_bps();
                (a + b) / 2
            }
            DistributionKind::GaussianApprox => {
                let a = self.next_unit_signed_bps();
                let b = self.next_unit_signed_bps();
                let c = self.next_unit_signed_bps();
                let d = self.next_unit_signed_bps();
                (a + b + c + d) / 4
            }
        }
    }
}

fn mix_u64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(SPLITMIX_MUL_A);
    value = (value ^ (value >> 27)).wrapping_mul(SPLITMIX_MUL_B);
    value ^ (value >> 31)
}

fn round_div_i128(numerator: i128, denominator: i128) -> i128 {
    if denominator <= 0 {
        return 0;
    }
    if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    }
}

pub fn validate_notes(notes: &[MidiNoteEvent]) -> Result<(), HumanizeError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.id) {
            return Err(HumanizeError::DuplicateNoteId { note_id: note.id });
        }
        if note.channel > MAX_CHANNEL {
            return Err(HumanizeError::InvalidChannel {
                note_id: note.id,
                channel: note.channel,
            });
        }
        if note.pitch > MAX_PITCH {
            return Err(HumanizeError::InvalidPitch {
                note_id: note.id,
                pitch: note.pitch,
            });
        }
        if note.velocity < MIN_VELOCITY_VALUE || note.velocity > MAX_VELOCITY_VALUE {
            return Err(HumanizeError::InvalidVelocity {
                note_id: note.id,
                velocity: note.velocity,
            });
        }
        if note.start_tick < 0 {
            return Err(HumanizeError::InvalidNoteStart {
                note_id: note.id,
                start_tick: note.start_tick,
            });
        }
        if note.duration_ticks <= 0 {
            return Err(HumanizeError::InvalidDuration {
                note_id: note.id,
                duration_ticks: note.duration_ticks,
            });
        }
    }
    Ok(())
}

pub fn is_protected_downbeat(start_tick: i64, config: &HumanizeConfig) -> bool {
    config.preserve_downbeat
        && config.quantize_guard_grid_ticks > 0
        && start_tick % config.quantize_guard_grid_ticks == 0
}

pub fn compute_timing_offset(
    prng: &mut DeterministicPrng,
    config: &HumanizeConfig,
    start_tick: i64,
) -> (i64, bool) {
    if is_protected_downbeat(start_tick, config) {
        return (0, true);
    }
    if config.max_timing_offset_ticks == 0 || config.timing_strength_bps == 0 {
        return (0, false);
    }
    let sample_bps = prng.sample_distribution_bps(config.timing_distribution);
    let numerator = i128::from(sample_bps)
        * i128::from(config.max_timing_offset_ticks)
        * i128::from(config.timing_strength_bps);
    let denominator = i128::from(BPS_SCALE) * i128::from(BPS_SCALE);
    let raw_offset = round_div_i128(numerator, denominator) as i64;
    let clamped_offset = raw_offset.clamp(
        -config.max_timing_offset_ticks,
        config.max_timing_offset_ticks,
    );
    let final_start = start_tick.saturating_add(clamped_offset);
    if final_start < 0 {
        (-start_tick, false)
    } else {
        (clamped_offset, false)
    }
}

pub fn compute_velocity_delta(
    prng: &mut DeterministicPrng,
    config: &HumanizeConfig,
    velocity: u8,
) -> (u8, i16) {
    if config.velocity_jitter == 0 || config.velocity_strength_bps == 0 {
        let bounded = velocity.clamp(config.min_velocity, config.max_velocity);
        let delta = i16::from(bounded) - i16::from(velocity);
        return (bounded, delta);
    }
    let sample_bps = prng.sample_distribution_bps(config.velocity_distribution);
    let numerator = i128::from(sample_bps)
        * i128::from(config.velocity_jitter)
        * i128::from(config.velocity_strength_bps);
    let denominator = i128::from(BPS_SCALE) * i128::from(BPS_SCALE);
    let raw_delta = round_div_i128(numerator, denominator) as i64;
    let jitter_limit = i64::from(config.velocity_jitter);
    let bounded_delta = raw_delta.clamp(-jitter_limit, jitter_limit);
    let candidate = i64::from(velocity).saturating_add(bounded_delta);
    let final_velocity = candidate.clamp(
        i64::from(config.min_velocity),
        i64::from(config.max_velocity),
    ) as u8;
    let actual_delta = i16::from(final_velocity) - i16::from(velocity);
    (final_velocity, actual_delta)
}

pub fn apply_same_pitch_overlap_guard(
    notes: &mut [HumanizedNote],
    config: &HumanizeConfig,
) -> Vec<OverlapAdjustment> {
    let mut groups: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, item) in notes.iter().enumerate() {
        let key = (item.note.channel, item.note.pitch);
        groups.entry(key).or_default().push(idx);
    }

    let mut adjustments = Vec::new();
    for ((channel, pitch), mut indices) in groups {
        indices.sort_by_key(|&idx| (notes[idx].note.start_tick, notes[idx].note.id));
        for pair in indices.windows(2) {
            let prev_idx = pair[0];
            let next_idx = pair[1];
            let prev_start = notes[prev_idx].note.start_tick;
            let prev_dur = notes[prev_idx].note.duration_ticks;
            let prev_end = prev_start.saturating_add(prev_dur);
            let next_start = notes[next_idx].note.start_tick;
            let required_end = next_start.saturating_sub(config.min_overlap_gap_ticks);

            if prev_end <= required_end {
                continue;
            }

            let overlap = prev_end.saturating_sub(required_end);
            let prev_id = notes[prev_idx].note.id;
            let next_id = notes[next_idx].note.id;
            let mut trimmed_ticks = 0_i64;
            let mut delayed_ticks = 0_i64;

            match config.overlap_policy {
                OverlapPolicy::TrimPrevious => {
                    let target_dur = prev_dur.saturating_sub(overlap);
                    let clamped_dur = target_dur.max(config.min_note_duration_ticks);
                    trimmed_ticks = prev_dur.saturating_sub(clamped_dur);
                    notes[prev_idx].note.duration_ticks = clamped_dur;
                    notes[prev_idx].overlap_trimmed_ticks = notes[prev_idx]
                        .overlap_trimmed_ticks
                        .saturating_add(trimmed_ticks);
                    let residual_end = prev_start.saturating_add(clamped_dur);
                    let needed_next_start =
                        residual_end.saturating_add(config.min_overlap_gap_ticks);
                    if needed_next_start > next_start {
                        delayed_ticks = needed_next_start.saturating_sub(next_start);
                        notes[next_idx].note.start_tick = needed_next_start;
                        notes[next_idx].overlap_delayed_ticks = notes[next_idx]
                            .overlap_delayed_ticks
                            .saturating_add(delayed_ticks);
                    }
                }
                OverlapPolicy::DelayNext => {
                    let needed_next_start = prev_end.saturating_add(config.min_overlap_gap_ticks);
                    delayed_ticks = needed_next_start.saturating_sub(next_start);
                    notes[next_idx].note.start_tick = needed_next_start;
                    notes[next_idx].overlap_delayed_ticks = notes[next_idx]
                        .overlap_delayed_ticks
                        .saturating_add(delayed_ticks);
                }
                OverlapPolicy::PreserveShortest => {
                    let max_trim = prev_dur
                        .saturating_sub(config.min_note_duration_ticks)
                        .max(0);
                    trimmed_ticks = overlap.min(max_trim);
                    let new_prev_dur = prev_dur.saturating_sub(trimmed_ticks);
                    notes[prev_idx].note.duration_ticks = new_prev_dur;
                    notes[prev_idx].overlap_trimmed_ticks = notes[prev_idx]
                        .overlap_trimmed_ticks
                        .saturating_add(trimmed_ticks);
                    let remaining_overlap = overlap.saturating_sub(trimmed_ticks);
                    if remaining_overlap > 0 {
                        delayed_ticks = remaining_overlap;
                        notes[next_idx].note.start_tick = next_start.saturating_add(delayed_ticks);
                        notes[next_idx].overlap_delayed_ticks = notes[next_idx]
                            .overlap_delayed_ticks
                            .saturating_add(delayed_ticks);
                    }
                }
            }

            if trimmed_ticks > 0 || delayed_ticks > 0 {
                adjustments.push(OverlapAdjustment {
                    channel,
                    pitch,
                    previous_note_id: prev_id,
                    next_note_id: next_id,
                    trimmed_ticks,
                    delayed_ticks,
                });
            }
        }
    }

    adjustments
}

pub fn humanize_notes(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
) -> Result<HumanizeReport, HumanizeError> {
    config.validate()?;
    validate_notes(notes)?;

    let mut humanized = Vec::with_capacity(notes.len());
    let mut downbeat_protected_count = 0_usize;

    for note in notes {
        let mut prng =
            DeterministicPrng::derive_note_prng(config.seed, note.channel, note.pitch, note.id);
        let (timing_offset_ticks, protected) =
            compute_timing_offset(&mut prng, config, note.start_tick);
        if protected {
            downbeat_protected_count += 1;
        }
        let (final_velocity, velocity_delta) =
            compute_velocity_delta(&mut prng, config, note.velocity);

        let updated = MidiNoteEvent {
            id: note.id,
            channel: note.channel,
            pitch: note.pitch,
            start_tick: note.start_tick.saturating_add(timing_offset_ticks),
            duration_ticks: note.duration_ticks.max(config.min_note_duration_ticks),
            velocity: final_velocity,
        };

        humanized.push(HumanizedNote {
            note: updated,
            timing_offset_ticks,
            velocity_delta,
            overlap_trimmed_ticks: 0,
            overlap_delayed_ticks: 0,
        });
    }

    let adjustments = apply_same_pitch_overlap_guard(&mut humanized, config);
    humanized.sort_by_key(|item| {
        (
            item.note.start_tick,
            item.note.channel,
            item.note.pitch,
            item.note.id,
        )
    });

    let mut moved_note_count = 0_usize;
    let mut velocity_changed_count = 0_usize;
    let mut min_timing_offset_ticks = 0_i64;
    let mut max_timing_offset_ticks = 0_i64;
    let mut total_abs_timing_offset_ticks = 0_u64;
    let mut min_velocity_delta = 0_i16;
    let mut max_velocity_delta = 0_i16;
    let mut total_abs_velocity_delta = 0_u64;
    let mut by_channel_counts = BTreeMap::new();
    let mut by_pitch_counts = BTreeMap::new();

    for (idx, item) in humanized.iter().enumerate() {
        let effective_timing = item
            .timing_offset_ticks
            .saturating_add(item.overlap_delayed_ticks);
        if effective_timing != 0 || item.overlap_trimmed_ticks != 0 {
            moved_note_count += 1;
        }
        if item.velocity_delta != 0 {
            velocity_changed_count += 1;
        }
        if idx == 0 {
            min_timing_offset_ticks = item.timing_offset_ticks;
            max_timing_offset_ticks = item.timing_offset_ticks;
            min_velocity_delta = item.velocity_delta;
            max_velocity_delta = item.velocity_delta;
        } else {
            min_timing_offset_ticks = min_timing_offset_ticks.min(item.timing_offset_ticks);
            max_timing_offset_ticks = max_timing_offset_ticks.max(item.timing_offset_ticks);
            min_velocity_delta = min_velocity_delta.min(item.velocity_delta);
            max_velocity_delta = max_velocity_delta.max(item.velocity_delta);
        }
        total_abs_timing_offset_ticks =
            total_abs_timing_offset_ticks.saturating_add(item.timing_offset_ticks.unsigned_abs());
        total_abs_velocity_delta =
            total_abs_velocity_delta.saturating_add(u64::from(item.velocity_delta.unsigned_abs()));
        *by_channel_counts.entry(item.note.channel).or_insert(0) += 1;
        *by_pitch_counts.entry(item.note.pitch).or_insert(0) += 1;
    }

    let stats = HumanizeStats {
        note_count: humanized.len(),
        moved_note_count,
        downbeat_protected_count,
        velocity_changed_count,
        overlap_adjusted_count: adjustments.len(),
        min_timing_offset_ticks,
        max_timing_offset_ticks,
        total_abs_timing_offset_ticks,
        min_velocity_delta,
        max_velocity_delta,
        total_abs_velocity_delta,
        by_channel_counts,
        by_pitch_counts,
    };

    Ok(HumanizeReport {
        notes: humanized,
        adjustments,
        stats,
    })
}

pub fn verify_no_same_pitch_overlap(
    notes: &[MidiNoteEvent],
    min_gap_ticks: i64,
) -> BTreeSet<(u64, u64)> {
    let mut groups: BTreeMap<(u8, u8), Vec<&MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        groups
            .entry((note.channel, note.pitch))
            .or_default()
            .push(note);
    }

    let mut violations = BTreeSet::new();
    for (_, mut list) in groups {
        list.sort_by_key(|note| (note.start_tick, note.id));
        for pair in list.windows(2) {
            let prev_end = pair[0].end_tick();
            let next_start = pair[1].start_tick;
            if prev_end.saturating_add(min_gap_ticks) > next_start {
                violations.insert((pair[0].id, pair[1].id));
            }
        }
    }
    violations
}

#[cfg(test)]
mod tests;
