use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MAX_PPQ: u32 = 9600;
const MIN_CHANNEL: u8 = 0;
const MAX_CHANNEL: u8 = 15;
const MAX_PITCH: u8 = 127;
const MIN_NOTE_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const BPS_SCALE: i64 = 10_000;
const MAX_BPS: u16 = 20_000;
const MIN_SWING_BPS: u16 = 5_000;
const MAX_SWING_BPS: u16 = 7_500;
const MAX_BEATS_PER_BAR: u8 = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SPLITMIX_INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_MULT_A: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_MULT_B: u64 = 0x94d0_49bb_1331_11eb;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HumanizeMicrotimingError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidBeatsPerBar {
        beats_per_bar: u8,
    },
    InvalidSwingRatio {
        swing_bps: u16,
    },
    InvalidEarlyLateWindow {
        max_early_ticks: i64,
        max_late_ticks: i64,
    },
    InvalidVelocityWeight {
        weight_bps: u16,
    },
    InvalidVelocityJitter {
        max_jitter: u8,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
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
    InvalidDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
}

impl HumanizeMicrotimingError {
    pub fn message_zh(&self) -> String {
        match *self {
            Self::InvalidPpq { ppq } => {
                format!("每四分音符刻度数无效：{ppq}，有效范围为 1..={MAX_PPQ}")
            }
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                format!("每小节拍数无效：{beats_per_bar}，有效范围为 1..={MAX_BEATS_PER_BAR}")
            }
            Self::InvalidSwingRatio { swing_bps } => {
                format!(
                    "摇摆比例无效：{swing_bps} 基点，有效范围为 {MIN_SWING_BPS}..={MAX_SWING_BPS}"
                )
            }
            Self::InvalidEarlyLateWindow {
                max_early_ticks,
                max_late_ticks,
            } => {
                format!(
                    "前后拍偏移窗口无效：提前上限={max_early_ticks}，推迟上限={max_late_ticks}，两者均不得为负数"
                )
            }
            Self::InvalidVelocityWeight { weight_bps } => {
                format!("强弱拍力度权重无效：{weight_bps} 基点，有效范围为 0..={MAX_BPS}")
            }
            Self::InvalidVelocityJitter { max_jitter } => {
                format!("力度抖动幅度无效：{max_jitter}，有效范围为 0..={MAX_VELOCITY}")
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                format!("最小时值无效：{min_duration_ticks}，必须大于 0")
            }
            Self::InvalidChannel { note_id, channel } => {
                format!(
                    "音符 {note_id} 通道号无效：{channel}，有效范围为 {MIN_CHANNEL}..={MAX_CHANNEL}"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                format!("音符 {note_id} 音高无效：{pitch}，有效范围为 0..={MAX_PITCH}")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                format!("音符 {note_id} 力度无效：{velocity}，有效范围为 0..={MAX_VELOCITY}")
            }
            Self::InvalidDuration {
                note_id,
                duration_ticks,
            } => {
                format!("音符 {note_id} 时值无效：{duration_ticks}，必须大于 0")
            }
            Self::DuplicateNoteId { note_id } => {
                format!("检测到重复音符编号：{note_id}")
            }
        }
    }
}

impl fmt::Display for HumanizeMicrotimingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for HumanizeMicrotimingError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JitterDistribution {
    Uniform,
    Triangular,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BeatAccentTier {
    Downbeat,
    StrongBeat,
    WeakBeat,
    Offbeat,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BeatVelocityWeights {
    pub downbeat_bps: u16,
    pub strong_beat_bps: u16,
    pub weak_beat_bps: u16,
    pub offbeat_bps: u16,
}

impl Default for BeatVelocityWeights {
    fn default() -> Self {
        Self {
            downbeat_bps: 11_500,
            strong_beat_bps: 10_500,
            weak_beat_bps: 9_200,
            offbeat_bps: 8_400,
        }
    }
}

impl BeatVelocityWeights {
    pub fn validate(&self) -> Result<(), HumanizeMicrotimingError> {
        for weight_bps in [
            self.downbeat_bps,
            self.strong_beat_bps,
            self.weak_beat_bps,
            self.offbeat_bps,
        ] {
            if weight_bps > MAX_BPS {
                return Err(HumanizeMicrotimingError::InvalidVelocityWeight { weight_bps });
            }
        }
        Ok(())
    }

    pub fn weight_for_tier(&self, tier: BeatAccentTier) -> u16 {
        match tier {
            BeatAccentTier::Downbeat => self.downbeat_bps,
            BeatAccentTier::StrongBeat => self.strong_beat_bps,
            BeatAccentTier::WeakBeat => self.weak_beat_bps,
            BeatAccentTier::Offbeat => self.offbeat_bps,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HumanizeMicrotimingConfig {
    pub seed: u64,
    pub ppq: u32,
    pub beats_per_bar: u8,
    pub max_early_ticks: i64,
    pub max_late_ticks: i64,
    pub swing_bps: u16,
    pub max_velocity_jitter: u8,
    pub distribution: JitterDistribution,
    pub velocity_weights: BeatVelocityWeights,
    pub min_gap_ticks: u64,
    pub min_duration_ticks: u64,
}

impl Default for HumanizeMicrotimingConfig {
    fn default() -> Self {
        Self {
            seed: 0x2026_1231_u64,
            ppq: DEFAULT_PPQ,
            beats_per_bar: 4,
            max_early_ticks: 18,
            max_late_ticks: 24,
            swing_bps: MIN_SWING_BPS,
            max_velocity_jitter: 10,
            distribution: JitterDistribution::Triangular,
            velocity_weights: BeatVelocityWeights::default(),
            min_gap_ticks: 2,
            min_duration_ticks: 12,
        }
    }
}

impl HumanizeMicrotimingConfig {
    pub fn validate(&self) -> Result<(), HumanizeMicrotimingError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(HumanizeMicrotimingError::InvalidPpq { ppq: self.ppq });
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(HumanizeMicrotimingError::InvalidBeatsPerBar {
                beats_per_bar: self.beats_per_bar,
            });
        }
        if self.swing_bps < MIN_SWING_BPS || self.swing_bps > MAX_SWING_BPS {
            return Err(HumanizeMicrotimingError::InvalidSwingRatio {
                swing_bps: self.swing_bps,
            });
        }
        if self.max_early_ticks < 0 || self.max_late_ticks < 0 {
            return Err(HumanizeMicrotimingError::InvalidEarlyLateWindow {
                max_early_ticks: self.max_early_ticks,
                max_late_ticks: self.max_late_ticks,
            });
        }
        if self.max_velocity_jitter > MAX_VELOCITY {
            return Err(HumanizeMicrotimingError::InvalidVelocityJitter {
                max_jitter: self.max_velocity_jitter,
            });
        }
        self.velocity_weights.validate()?;
        if self.min_duration_ticks == 0 {
            return Err(HumanizeMicrotimingError::InvalidMinDuration {
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), HumanizeMicrotimingError> {
        if self.channel > MAX_CHANNEL {
            return Err(HumanizeMicrotimingError::InvalidChannel {
                note_id: self.note_id,
                channel: self.channel,
            });
        }
        if self.pitch > MAX_PITCH {
            return Err(HumanizeMicrotimingError::InvalidPitch {
                note_id: self.note_id,
                pitch: self.pitch,
            });
        }
        if self.velocity > MAX_VELOCITY {
            return Err(HumanizeMicrotimingError::InvalidVelocity {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeMicrotimingError::InvalidDuration {
                note_id: self.note_id,
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HumanizedNoteRecord {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub start_tick: u64,
    pub applied_offset_ticks: i64,
    pub original_duration_ticks: u64,
    pub duration_ticks: u64,
    pub original_velocity: u8,
    pub velocity: u8,
    pub beat_tier: BeatAccentTier,
    pub tick_floor_clamped: bool,
    pub overlap_trimmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HumanizeMicrotimingReport {
    pub notes: Vec<HumanizedNoteRecord>,
    pub tick_floor_clamped_count: usize,
    pub overlap_trimmed_count: usize,
    pub unresolved_collision_count: usize,
    pub velocity_clamped_count: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn from_event(seed: u64, note_id: u64, channel: u8, pitch: u8, salt: u64) -> Self {
        let mut mixed = seed ^ note_id.wrapping_mul(SPLITMIX_MULT_A);
        mixed ^= u64::from(channel).wrapping_shl(8) | u64::from(pitch);
        mixed = mixed.wrapping_add(salt.wrapping_mul(SPLITMIX_INCREMENT));
        Self { state: mixed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(SPLITMIX_MULT_A);
        value = (value ^ (value >> 27)).wrapping_mul(SPLITMIX_MULT_B);
        value ^ (value >> 31)
    }

    fn sample_signed_unit(&mut self, max_abs: i64, distribution: JitterDistribution) -> i64 {
        if max_abs <= 0 {
            return 0;
        }
        let span = i128::from(max_abs).saturating_mul(2).saturating_add(1);
        match distribution {
            JitterDistribution::Uniform => {
                let raw = i128::from(self.next_u64()) % span;
                (raw - i128::from(max_abs)) as i64
            }
            JitterDistribution::Triangular => {
                let a = (i128::from(self.next_u64()) % span) - i128::from(max_abs);
                let b = (i128::from(self.next_u64()) % span) - i128::from(max_abs);
                ((a + b) / 2) as i64
            }
        }
    }
}

pub fn classify_beat_tier(tick: u64, ppq: u32, beats_per_bar: u8) -> BeatAccentTier {
    let beat_ticks = u64::from(ppq.max(1));
    let sub_ticks = beat_ticks / 2;
    let beat_pos = tick % beat_ticks;
    if sub_ticks > 0
        && beat_pos >= sub_ticks / 2
        && beat_pos <= beat_ticks.saturating_sub(sub_ticks / 2)
    {
        return BeatAccentTier::Offbeat;
    }
    let rounded_beat = tick.saturating_add(beat_ticks / 4) / beat_ticks;
    let bar_beats = u64::from(beats_per_bar.max(1));
    let beat_in_bar = rounded_beat % bar_beats;
    if beat_in_bar == 0 {
        BeatAccentTier::Downbeat
    } else if bar_beats >= 4 && bar_beats % 2 == 0 && beat_in_bar == bar_beats / 2 {
        BeatAccentTier::StrongBeat
    } else {
        BeatAccentTier::WeakBeat
    }
}

fn compute_swing_shift(tick: u64, ppq: u32, swing_bps: u16) -> i64 {
    if swing_bps == MIN_SWING_BPS {
        return 0;
    }
    let beat_ticks = u64::from(ppq);
    let eighth_ticks = beat_ticks / 2;
    if eighth_ticks == 0 {
        return 0;
    }
    let beat_pos = tick % beat_ticks;
    let near_offbeat = beat_pos.abs_diff(eighth_ticks) <= (eighth_ticks / 4).max(1);
    if !near_offbeat {
        return 0;
    }
    let delta_bps = i128::from(swing_bps) - i128::from(MIN_SWING_BPS);
    let shift = (i128::from(beat_ticks) * delta_bps) / i128::from(BPS_SCALE);
    shift as i64
}

fn compute_timing_offset(note: MidiNoteEvent, cfg: &HumanizeMicrotimingConfig) -> (u64, i64, bool) {
    let mut rng = DeterministicRng::from_event(cfg.seed, note.note_id, note.channel, note.pitch, 1);
    let raw_offset = if cfg.max_early_ticks == 0 && cfg.max_late_ticks == 0 {
        0
    } else {
        let half_span = cfg.max_early_ticks.max(cfg.max_late_ticks);
        let sample = rng.sample_signed_unit(half_span, cfg.distribution);
        sample.clamp(-cfg.max_early_ticks, cfg.max_late_ticks)
    };
    let swing_shift = compute_swing_shift(note.start_tick, cfg.ppq, cfg.swing_bps);
    let combined = raw_offset
        .saturating_add(swing_shift)
        .clamp(-cfg.max_early_ticks, cfg.max_late_ticks);
    let raw_start = i128::from(note.start_tick) + i128::from(combined);
    if raw_start < 0 {
        (0, -(note.start_tick as i64), true)
    } else {
        let final_start = raw_start.min(i128::from(u64::MAX)) as u64;
        (
            final_start,
            final_start as i64 - note.start_tick as i64,
            false,
        )
    }
}

fn compute_humanized_velocity(
    note: MidiNoteEvent,
    tier: BeatAccentTier,
    cfg: &HumanizeMicrotimingConfig,
) -> (u8, bool) {
    if note.velocity == 0 {
        return (0, false);
    }
    let weight_bps = i128::from(cfg.velocity_weights.weight_for_tier(tier));
    let weighted = (i128::from(note.velocity) * weight_bps + (i128::from(BPS_SCALE) / 2))
        / i128::from(BPS_SCALE);
    let mut rng = DeterministicRng::from_event(cfg.seed, note.note_id, note.channel, note.pitch, 2);
    let jitter =
        i128::from(rng.sample_signed_unit(i64::from(cfg.max_velocity_jitter), cfg.distribution));
    let candidate = weighted + jitter;
    let clamped = candidate.clamp(i128::from(MIN_NOTE_VELOCITY), i128::from(MAX_VELOCITY));
    (clamped as u8, clamped != candidate)
}

fn trim_same_pitch_overlaps(
    records: &mut [HumanizedNoteRecord],
    min_gap_ticks: u64,
    min_duration_ticks: u64,
) -> (usize, usize) {
    let mut buckets: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, rec) in records.iter().enumerate() {
        buckets
            .entry((rec.channel, rec.pitch))
            .or_default()
            .push(idx);
    }
    let mut trimmed_count = 0usize;
    let mut unresolved_count = 0usize;
    for indices in buckets.values_mut() {
        indices.sort_by_key(|&idx| (records[idx].start_tick, records[idx].note_id));
        for pair in indices.windows(2) {
            let prev_idx = pair[0];
            let next_idx = pair[1];
            let next_start = records[next_idx].start_tick;
            let prev_start = records[prev_idx].start_tick;
            let prev_dur = records[prev_idx].duration_ticks;
            let prev_end = prev_start.saturating_add(prev_dur);
            let allowed_end = next_start.saturating_sub(min_gap_ticks);
            if prev_end > allowed_end {
                let available = allowed_end.saturating_sub(prev_start);
                if available >= min_duration_ticks {
                    records[prev_idx].duration_ticks = available;
                    records[prev_idx].overlap_trimmed = true;
                    trimmed_count += 1;
                } else {
                    let target = min_duration_ticks.min(prev_dur);
                    if target < prev_dur {
                        records[prev_idx].duration_ticks = target;
                        records[prev_idx].overlap_trimmed = true;
                        trimmed_count += 1;
                    }
                    unresolved_count += 1;
                }
            }
        }
    }
    (trimmed_count, unresolved_count)
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_report_digest(cfg: &HumanizeMicrotimingConfig, records: &[HumanizedNoteRecord]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, cfg.seed);
    fnv1a_update_u64(&mut hash, u64::from(cfg.ppq));
    fnv1a_update_u64(&mut hash, u64::from(cfg.beats_per_bar));
    fnv1a_update_u64(&mut hash, cfg.max_early_ticks as u64);
    fnv1a_update_u64(&mut hash, cfg.max_late_ticks as u64);
    fnv1a_update_u64(&mut hash, u64::from(cfg.swing_bps));
    fnv1a_update_u64(&mut hash, u64::from(cfg.max_velocity_jitter));
    fnv1a_update_u64(&mut hash, cfg.min_gap_ticks);
    fnv1a_update_u64(&mut hash, cfg.min_duration_ticks);
    for rec in records {
        fnv1a_update_u64(&mut hash, rec.note_id);
        fnv1a_update_u64(&mut hash, u64::from(rec.channel));
        fnv1a_update_u64(&mut hash, u64::from(rec.pitch));
        fnv1a_update_u64(&mut hash, rec.start_tick);
        fnv1a_update_u64(&mut hash, rec.duration_ticks);
        fnv1a_update_u64(&mut hash, u64::from(rec.velocity));
    }
    hash
}

pub fn humanize_notes_microtiming(
    notes: &[MidiNoteEvent],
    cfg: &HumanizeMicrotimingConfig,
) -> Result<HumanizeMicrotimingReport, HumanizeMicrotimingError> {
    cfg.validate()?;
    let mut seen_ids: BTreeMap<u64, ()> = BTreeMap::new();
    let mut records = Vec::with_capacity(notes.len());
    let mut tick_floor_clamped_count = 0usize;
    let mut velocity_clamped_count = 0usize;

    for &note in notes {
        note.validate()?;
        if seen_ids.insert(note.note_id, ()).is_some() {
            return Err(HumanizeMicrotimingError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let beat_tier = classify_beat_tier(note.start_tick, cfg.ppq, cfg.beats_per_bar);
        let (start_tick, applied_offset_ticks, tick_floor_clamped) =
            compute_timing_offset(note, cfg);
        if tick_floor_clamped {
            tick_floor_clamped_count += 1;
        }
        let (velocity, velocity_clamped) = compute_humanized_velocity(note, beat_tier, cfg);
        if velocity_clamped {
            velocity_clamped_count += 1;
        }
        records.push(HumanizedNoteRecord {
            note_id: note.note_id,
            channel: note.channel,
            pitch: note.pitch,
            original_start_tick: note.start_tick,
            start_tick,
            applied_offset_ticks,
            original_duration_ticks: note.duration_ticks,
            duration_ticks: note.duration_ticks,
            original_velocity: note.velocity,
            velocity,
            beat_tier,
            tick_floor_clamped,
            overlap_trimmed: false,
        });
    }

    let (overlap_trimmed_count, unresolved_collision_count) =
        trim_same_pitch_overlaps(&mut records, cfg.min_gap_ticks, cfg.min_duration_ticks);
    records.sort_by_key(|rec| (rec.start_tick, rec.channel, rec.pitch, rec.note_id));
    let digest_fnv1a64 = compute_report_digest(cfg, &records);

    Ok(HumanizeMicrotimingReport {
        notes: records,
        tick_floor_clamped_count,
        overlap_trimmed_count,
        unresolved_collision_count,
        velocity_clamped_count,
        digest_fnv1a64,
    })
}

#[cfg(test)]
mod tests;
