use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeError {
    InvalidPpq(u32),
    InvalidBarTicks(u64),
    InvalidTimingSigma { sigma_ticks: f64 },
    InvalidTimingMaxOffset { max_offset_ticks: u32 },
    InvalidVelocitySigma { sigma_velocity: f64 },
    InvalidVelocityMaxDelta { max_delta: u8 },
    InvalidVelocityRange { min_velocity: u8, max_velocity: u8 },
    InvalidDurationSigma { sigma_ratio: f64 },
    InvalidDurationMaxRatio { max_ratio: f64 },
    InvalidStrength { strength: f64 },
    DuplicateNoteId(u64),
    InvalidNoteVelocity { note_id: u64, velocity: u8 },
    InvalidNoteDuration { note_id: u64, duration_ticks: u64 },
    NoteNotFound(u64),
    SnapshotMismatch { note_id: u64 },
    NumericOverflow,
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符拍号精度 PPQ 必须大于 0，当前值为 {ppq}")
            }
            Self::InvalidBarTicks(ticks) => {
                write!(f, "小节长度 tick 必须大于 0，当前值为 {ticks}")
            }
            Self::InvalidTimingSigma { sigma_ticks } => {
                write!(f, "微时值标准差必须为有限非负数，当前值为 {sigma_ticks}")
            }
            Self::InvalidTimingMaxOffset { max_offset_ticks } => {
                write!(
                    f,
                    "微时值最大偏移 tick 不能超过 480，当前值为 {max_offset_ticks}"
                )
            }
            Self::InvalidVelocitySigma { sigma_velocity } => {
                write!(
                    f,
                    "力度高斯标准差必须为有限非负数，当前值为 {sigma_velocity}"
                )
            }
            Self::InvalidVelocityMaxDelta { max_delta } => {
                write!(f, "力度最大扰动幅度不能超过 64，当前值为 {max_delta}")
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度钳位范围无效，必须满足 1 <= {min_velocity} <= {max_velocity} <= 127"
                )
            }
            Self::InvalidDurationSigma { sigma_ratio } => {
                write!(
                    f,
                    "时值扰动标准差比例必须为有限非负数且不超过 0.5，当前值为 {sigma_ratio}"
                )
            }
            Self::InvalidDurationMaxRatio { max_ratio } => {
                write!(
                    f,
                    "时值扰动最大比例必须为有限非负数且不超过 0.8，当前值为 {max_ratio}"
                )
            }
            Self::InvalidStrength { strength } => {
                write!(
                    f,
                    "人性化强度系数必须位于 0.0 到 1.0 之间，当前值为 {strength}"
                )
            }
            Self::DuplicateNoteId(note_id) => {
                write!(f, "检测到重复的音符标识 {note_id}")
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度必须在 1 到 127 之间，当前值为 {velocity}"
                )
            }
            Self::InvalidNoteDuration {
                note_id,
                duration_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的时值长度必须大于 0，当前值为 {duration_ticks}"
                )
            }
            Self::NoteNotFound(note_id) => {
                write!(f, "未找到指定音符标识 {note_id}")
            }
            Self::SnapshotMismatch { note_id } => {
                write!(f, "快照还原失败，存在不匹配的音符标识 {note_id}")
            }
            Self::NumericOverflow => write!(f, "数值计算发生溢出"),
        }
    }
}

impl std::error::Error for HumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn derive(base_seed: u64, note_id: u64, channel: u8, domain_tag: u64) -> Self {
        let mut mixed = base_seed ^ 0x9E37_79B9_7F4A_7C15;
        mixed = mix_u64(mixed ^ note_id.rotate_left(17));
        mixed = mix_u64(mixed ^ (u64::from(channel) << 32) ^ domain_tag);
        Self { state: mixed }
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix_u64(self.state)
    }

    pub fn next_unit_open_closed(&mut self) -> f64 {
        let top_53 = self.next_u64() >> 11;
        ((top_53 as f64) + 1.0) / 9_007_199_254_740_992.0
    }

    pub fn next_approx_gaussian(&mut self) -> f64 {
        let mut sum = 0.0_f64;
        for _ in 0..12 {
            sum += self.next_unit_open_closed();
        }
        sum - 6.0
    }

    pub fn next_clamped_gaussian(&mut self, sigma: f64, max_abs: f64) -> f64 {
        if sigma <= 0.0 || max_abs <= 0.0 {
            return 0.0;
        }
        let sample = self.next_approx_gaussian() * sigma;
        sample.clamp(-max_abs, max_abs)
    }
}

fn mix_u64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarHeadProtectionPolicy {
    pub protect_downbeat: bool,
    pub guard_window_ticks: u32,
    pub allow_late_push_on_downbeat: bool,
    pub downbeat_max_offset_ticks: u32,
}

impl BarHeadProtectionPolicy {
    pub fn strict() -> Self {
        Self {
            protect_downbeat: true,
            guard_window_ticks: 16,
            allow_late_push_on_downbeat: false,
            downbeat_max_offset_ticks: 0,
        }
    }

    pub fn gentle_push() -> Self {
        Self {
            protect_downbeat: true,
            guard_window_ticks: 12,
            allow_late_push_on_downbeat: true,
            downbeat_max_offset_ticks: 4,
        }
    }

    pub fn disabled() -> Self {
        Self {
            protect_downbeat: false,
            guard_window_ticks: 0,
            allow_late_push_on_downbeat: true,
            downbeat_max_offset_ticks: 480,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub ppq: u32,
    pub bar_ticks: u64,
    pub strength: f64,
    pub timing_sigma_ticks: f64,
    pub timing_max_offset_ticks: u32,
    pub velocity_sigma: f64,
    pub velocity_max_delta: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub duration_sigma_ratio: f64,
    pub duration_max_ratio: f64,
    pub min_duration_ticks: u64,
    pub bar_head_policy: BarHeadProtectionPolicy,
    pub protected_note_ids: BTreeSet<u64>,
    pub protected_channels: BTreeSet<u8>,
}

impl HumanizeConfig {
    pub fn gentle_default(seed: u64) -> Self {
        Self {
            seed,
            ppq: 480,
            bar_ticks: 1920,
            strength: 0.6,
            timing_sigma_ticks: 6.0,
            timing_max_offset_ticks: 18,
            velocity_sigma: 5.0,
            velocity_max_delta: 14,
            min_velocity: 1,
            max_velocity: 127,
            duration_sigma_ratio: 0.04,
            duration_max_ratio: 0.12,
            min_duration_ticks: 12,
            bar_head_policy: BarHeadProtectionPolicy::strict(),
            protected_note_ids: BTreeSet::new(),
            protected_channels: BTreeSet::new(),
        }
    }

    pub fn expressive_groove(seed: u64) -> Self {
        Self {
            seed,
            ppq: 480,
            bar_ticks: 1920,
            strength: 0.85,
            timing_sigma_ticks: 10.0,
            timing_max_offset_ticks: 28,
            velocity_sigma: 8.5,
            velocity_max_delta: 24,
            min_velocity: 8,
            max_velocity: 127,
            duration_sigma_ratio: 0.08,
            duration_max_ratio: 0.22,
            min_duration_ticks: 16,
            bar_head_policy: BarHeadProtectionPolicy::gentle_push(),
            protected_note_ids: BTreeSet::new(),
            protected_channels: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq == 0 {
            return Err(HumanizeError::InvalidPpq(self.ppq));
        }
        if self.bar_ticks == 0 {
            return Err(HumanizeError::InvalidBarTicks(self.bar_ticks));
        }
        if !self.strength.is_finite() || self.strength < 0.0 || self.strength > 1.0 {
            return Err(HumanizeError::InvalidStrength {
                strength: self.strength,
            });
        }
        if !self.timing_sigma_ticks.is_finite() || self.timing_sigma_ticks < 0.0 {
            return Err(HumanizeError::InvalidTimingSigma {
                sigma_ticks: self.timing_sigma_ticks,
            });
        }
        if self.timing_max_offset_ticks > 480 {
            return Err(HumanizeError::InvalidTimingMaxOffset {
                max_offset_ticks: self.timing_max_offset_ticks,
            });
        }
        if !self.velocity_sigma.is_finite() || self.velocity_sigma < 0.0 {
            return Err(HumanizeError::InvalidVelocitySigma {
                sigma_velocity: self.velocity_sigma,
            });
        }
        if self.velocity_max_delta > 64 {
            return Err(HumanizeError::InvalidVelocityMaxDelta {
                max_delta: self.velocity_max_delta,
            });
        }
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        if !self.duration_sigma_ratio.is_finite()
            || self.duration_sigma_ratio < 0.0
            || self.duration_sigma_ratio > 0.5
        {
            return Err(HumanizeError::InvalidDurationSigma {
                sigma_ratio: self.duration_sigma_ratio,
            });
        }
        if !self.duration_max_ratio.is_finite()
            || self.duration_max_ratio < 0.0
            || self.duration_max_ratio > 0.8
        {
            return Err(HumanizeError::InvalidDurationMaxRatio {
                max_ratio: self.duration_max_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.velocity == 0 || self.velocity > 127 {
            return Err(HumanizeError::InvalidNoteVelocity {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeError::InvalidNoteDuration {
                note_id: self.note_id,
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteDelta {
    pub note_id: u64,
    pub timing_offset_ticks: i64,
    pub velocity_delta: i16,
    pub duration_delta_ticks: i64,
    pub bar_head_protected: bool,
    pub channel_or_id_protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSnapshot {
    pub seed: u64,
    pub original_notes: BTreeMap<u64, MidiNoteEvent>,
    pub deltas: BTreeMap<u64, NoteDelta>,
}

impl HumanizeSnapshot {
    pub fn note_count(&self) -> usize {
        self.original_notes.len()
    }

    pub fn modified_count(&self) -> usize {
        self.deltas
            .values()
            .filter(|delta| {
                delta.timing_offset_ticks != 0
                    || delta.velocity_delta != 0
                    || delta.duration_delta_ticks != 0
            })
            .count()
    }

    pub fn protected_count(&self) -> usize {
        self.deltas
            .values()
            .filter(|delta| delta.bar_head_protected || delta.channel_or_id_protected)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeStats {
    pub total_notes: usize,
    pub modified_notes: usize,
    pub protected_notes: usize,
    pub mean_timing_offset_ticks: f64,
    pub max_abs_timing_offset_ticks: u64,
    pub mean_velocity_delta: f64,
    pub max_abs_velocity_delta: u8,
    pub mean_duration_delta_ticks: f64,
    pub clamped_velocity_hits: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeResult {
    pub notes: Vec<MidiNoteEvent>,
    pub snapshot: HumanizeSnapshot,
    pub stats: HumanizeStats,
}

pub fn is_in_bar_head_window(start_tick: u64, bar_ticks: u64, guard_window_ticks: u32) -> bool {
    if bar_ticks == 0 {
        return false;
    }
    let remainder = start_tick % bar_ticks;
    let window = u64::from(guard_window_ticks);
    if remainder <= window {
        return true;
    }
    let distance_to_next = bar_ticks.saturating_sub(remainder);
    distance_to_next <= window
}

pub fn preview_note_delta(
    note: &MidiNoteEvent,
    config: &HumanizeConfig,
) -> Result<NoteDelta, HumanizeError> {
    config.validate()?;
    note.validate()?;
    let (delta, _) = compute_note_delta(note, config)?;
    Ok(delta)
}

pub fn apply_humanize(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
) -> Result<HumanizeResult, HumanizeError> {
    config.validate()?;

    let mut original_notes = BTreeMap::new();
    let mut deltas = BTreeMap::new();
    let mut output = Vec::with_capacity(notes.len());
    let mut clamped_velocity_hits = 0_usize;

    for note in notes {
        note.validate()?;
        if original_notes.contains_key(&note.note_id) {
            return Err(HumanizeError::DuplicateNoteId(note.note_id));
        }
        let (delta, clamped_vel) = compute_note_delta(note, config)?;
        if clamped_vel {
            clamped_velocity_hits = clamped_velocity_hits
                .checked_add(1)
                .ok_or(HumanizeError::NumericOverflow)?;
        }
        let transformed = apply_delta_to_note(note, &delta, config)?;
        original_notes.insert(note.note_id, *note);
        deltas.insert(note.note_id, delta);
        output.push(transformed);
    }

    let snapshot = HumanizeSnapshot {
        seed: config.seed,
        original_notes,
        deltas,
    };
    let mut stats = summarize_snapshot(&snapshot);
    stats.clamped_velocity_hits = clamped_velocity_hits;

    Ok(HumanizeResult {
        notes: output,
        snapshot,
        stats,
    })
}

pub fn revert_humanize(
    notes: &[MidiNoteEvent],
    snapshot: &HumanizeSnapshot,
) -> Result<Vec<MidiNoteEvent>, HumanizeError> {
    let mut reverted = Vec::with_capacity(notes.len());
    for note in notes {
        let original =
            snapshot
                .original_notes
                .get(&note.note_id)
                .ok_or(HumanizeError::SnapshotMismatch {
                    note_id: note.note_id,
                })?;
        reverted.push(*original);
    }
    Ok(reverted)
}

pub fn revert_single_note(
    note: &MidiNoteEvent,
    snapshot: &HumanizeSnapshot,
) -> Result<MidiNoteEvent, HumanizeError> {
    let original = snapshot
        .original_notes
        .get(&note.note_id)
        .ok_or(HumanizeError::NoteNotFound(note.note_id))?;
    Ok(*original)
}

pub fn summarize_snapshot(snapshot: &HumanizeSnapshot) -> HumanizeStats {
    let total_notes = snapshot.deltas.len();
    if total_notes == 0 {
        return HumanizeStats {
            total_notes: 0,
            modified_notes: 0,
            protected_notes: 0,
            mean_timing_offset_ticks: 0.0,
            max_abs_timing_offset_ticks: 0,
            mean_velocity_delta: 0.0,
            max_abs_velocity_delta: 0,
            mean_duration_delta_ticks: 0.0,
            clamped_velocity_hits: 0,
        };
    }

    let mut sum_timing = 0.0_f64;
    let mut max_abs_timing = 0_u64;
    let mut sum_velocity = 0.0_f64;
    let mut max_abs_velocity = 0_u8;
    let mut sum_duration = 0.0_f64;

    for delta in snapshot.deltas.values() {
        sum_timing += delta.timing_offset_ticks as f64;
        let abs_t = delta.timing_offset_ticks.unsigned_abs();
        if abs_t > max_abs_timing {
            max_abs_timing = abs_t;
        }
        sum_velocity += f64::from(delta.velocity_delta);
        let abs_v = delta.velocity_delta.unsigned_abs();
        let abs_v_u8 = if abs_v > u16::from(u8::MAX) {
            u8::MAX
        } else {
            abs_v as u8
        };
        if abs_v_u8 > max_abs_velocity {
            max_abs_velocity = abs_v_u8;
        }
        sum_duration += delta.duration_delta_ticks as f64;
    }

    let denom = total_notes as f64;
    HumanizeStats {
        total_notes,
        modified_notes: snapshot.modified_count(),
        protected_notes: snapshot.protected_count(),
        mean_timing_offset_ticks: sum_timing / denom,
        max_abs_timing_offset_ticks: max_abs_timing,
        mean_velocity_delta: sum_velocity / denom,
        max_abs_velocity_delta: max_abs_velocity,
        mean_duration_delta_ticks: sum_duration / denom,
        clamped_velocity_hits: 0,
    }
}

pub fn replay_matches(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
    expected: &HumanizeResult,
) -> Result<bool, HumanizeError> {
    let replayed = apply_humanize(notes, config)?;
    Ok(replayed.notes == expected.notes && replayed.snapshot == expected.snapshot)
}

fn compute_note_delta(
    note: &MidiNoteEvent,
    config: &HumanizeConfig,
) -> Result<(NoteDelta, bool), HumanizeError> {
    let channel_or_id_protected = config.protected_note_ids.contains(&note.note_id)
        || config.protected_channels.contains(&note.channel);

    let bar_head_protected = config.bar_head_policy.protect_downbeat
        && is_in_bar_head_window(
            note.start_tick,
            config.bar_ticks,
            config.bar_head_policy.guard_window_ticks,
        );

    if channel_or_id_protected || config.strength <= 0.0 {
        return Ok((
            NoteDelta {
                note_id: note.note_id,
                timing_offset_ticks: 0,
                velocity_delta: 0,
                duration_delta_ticks: 0,
                bar_head_protected,
                channel_or_id_protected,
            },
            false,
        ));
    }

    let mut timing_rng =
        DeterministicRng::derive(config.seed, note.note_id, note.channel, 0x5449_4D45);
    let mut velocity_rng =
        DeterministicRng::derive(config.seed, note.note_id, note.channel, 0x5645_4C4F);
    let mut duration_rng =
        DeterministicRng::derive(config.seed, note.note_id, note.channel, 0x4455_5241);

    let raw_timing = timing_rng.next_clamped_gaussian(
        config.timing_sigma_ticks * config.strength,
        f64::from(config.timing_max_offset_ticks),
    );
    let mut timing_offset_ticks = raw_timing.round() as i64;

    if bar_head_protected {
        if !config.bar_head_policy.allow_late_push_on_downbeat {
            timing_offset_ticks = 0;
        } else {
            let cap = i64::from(config.bar_head_policy.downbeat_max_offset_ticks);
            timing_offset_ticks = timing_offset_ticks.clamp(0, cap);
        }
    }

    if timing_offset_ticks < 0 {
        let shift = timing_offset_ticks.unsigned_abs();
        if shift > note.start_tick {
            timing_offset_ticks = -(note.start_tick as i64);
        }
    }

    let raw_velocity = velocity_rng.next_clamped_gaussian(
        config.velocity_sigma * config.strength,
        f64::from(config.velocity_max_delta),
    );
    let intended_vel = i16::from(note.velocity) + (raw_velocity.round() as i16);
    let min_vel = i16::from(config.min_velocity);
    let max_vel = i16::from(config.max_velocity);
    let clamped_vel = intended_vel.clamp(min_vel, max_vel);
    let velocity_clamped_hit = clamped_vel != intended_vel;
    let velocity_delta = clamped_vel - i16::from(note.velocity);

    let raw_duration_ratio = duration_rng.next_clamped_gaussian(
        config.duration_sigma_ratio * config.strength,
        config.duration_max_ratio,
    );
    let raw_duration_delta = ((note.duration_ticks as f64) * raw_duration_ratio).round() as i64;
    let min_dur = config.min_duration_ticks.min(note.duration_ticks);
    let target_duration = apply_signed_offset(note.duration_ticks, raw_duration_delta)
        .max(min_dur)
        .max(1);
    let duration_delta_ticks = (target_duration as i128)
        .checked_sub(i128::from(note.duration_ticks))
        .ok_or(HumanizeError::NumericOverflow)? as i64;

    Ok((
        NoteDelta {
            note_id: note.note_id,
            timing_offset_ticks,
            velocity_delta,
            duration_delta_ticks,
            bar_head_protected,
            channel_or_id_protected,
        },
        velocity_clamped_hit,
    ))
}

fn apply_delta_to_note(
    note: &MidiNoteEvent,
    delta: &NoteDelta,
    config: &HumanizeConfig,
) -> Result<MidiNoteEvent, HumanizeError> {
    if delta.channel_or_id_protected || config.strength <= 0.0 {
        return Ok(*note);
    }
    let start_tick = apply_signed_offset(note.start_tick, delta.timing_offset_ticks);
    let duration_ticks = apply_signed_offset(note.duration_ticks, delta.duration_delta_ticks)
        .max(config.min_duration_ticks.min(note.duration_ticks))
        .max(1);
    let velocity_i16 = (i16::from(note.velocity) + delta.velocity_delta).clamp(
        i16::from(config.min_velocity),
        i16::from(config.max_velocity),
    );

    Ok(MidiNoteEvent {
        note_id: note.note_id,
        channel: note.channel,
        pitch: note.pitch,
        start_tick,
        duration_ticks,
        velocity: velocity_i16 as u8,
    })
}

fn apply_signed_offset(base: u64, offset: i64) -> u64 {
    if offset >= 0 {
        base.saturating_add(offset as u64)
    } else {
        base.saturating_sub(offset.unsigned_abs())
    }
}

#[cfg(test)]
mod tests;
