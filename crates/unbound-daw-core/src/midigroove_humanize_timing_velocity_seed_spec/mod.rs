use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const LANE_TIMING: u64 = 0x5449_4D49_4E47_0001;
const LANE_VELOCITY: u64 = 0x5645_4C4F_4349_0002;
const LANE_DURATION: u64 = 0x4455_5241_5449_0003;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SPLITMIX_INC: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_M2: u64 = 0x94d0_49bb_1331_11eb;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HumanizeError {
    InvalidPpq {
        value: u32,
    },
    InvalidTimingRange {
        max_early_ticks: i32,
        max_late_ticks: i32,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityJitter {
        max_delta: u8,
    },
    InvalidStrength {
        field: &'static str,
        percent: u8,
    },
    InvalidDurationJitter {
        ticks: i32,
    },
    InvalidNoteDuration {
        note_id: u64,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidStepGrid {
        ticks_per_step: u32,
    },
    InvalidBias {
        permille: i16,
    },
    EmptySelection,
    ReplayDigestMismatch {
        expected: u64,
        actual: u64,
    },
    ReplayCountMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { value } => {
                write!(f, "PPQ 分辨率必须大于 0，当前为 {value}")
            }
            Self::InvalidTimingRange {
                max_early_ticks,
                max_late_ticks,
            } => write!(
                f,
                "时值偏移范围非法：提前 {max_early_ticks} 与延后 {max_late_ticks} tick 均须非负"
            ),
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "力度范围非法：最小力度 {min_velocity} 与最大力度 {max_velocity} 须满足 1 <= 最小 <= 最大 <= 127"
            ),
            Self::InvalidVelocityJitter { max_delta } => {
                write!(f, "力度抖动幅度超出 MIDI 范围：{max_delta}，须不超过 127")
            }
            Self::InvalidStrength { field, percent } => {
                write!(f, "{field}强度百分比非法：{percent}，须位于 0 到 100 之间")
            }
            Self::InvalidDurationJitter { ticks } => {
                write!(f, "音符时长抖动幅度必须非负，当前为 {ticks}")
            }
            Self::InvalidNoteDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0 tick")
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度 {velocity} 非法，须位于 1 到 127 之间"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 的音高 {pitch} 非法，须位于 0 到 127 之间"
                )
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 的 MIDI 通道 {channel} 非法，须位于 0 到 15 之间"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::InvalidStepGrid { ticks_per_step } => {
                write!(f, "重拍保护网格 tick 数必须大于 0，当前为 {ticks_per_step}")
            }
            Self::InvalidBias { permille } => {
                write!(
                    f,
                    "时值偏移倾向千分比 {permille} 非法，须位于 -1000 到 1000 之间"
                )
            }
            Self::EmptySelection => write!(f, "拟人化目标音符集合为空"),
            Self::ReplayDigestMismatch { expected, actual } => write!(
                f,
                "确定性重放校验失败：摘要不匹配，预期 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::ReplayCountMismatch { expected, actual } => {
                write!(
                    f,
                    "确定性重放校验失败：音符数量不匹配，预期 {expected}，实际 {actual}"
                )
            }
        }
    }
}

impl Error for HumanizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistributionMode {
    Uniform,
    Triangular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HumanizeSeed {
    pub master: u64,
    pub stream: u64,
}

impl HumanizeSeed {
    pub fn new(master: u64, stream: u64) -> Self {
        Self { master, stream }
    }

    pub fn mix_with_salt(self, salt: u64) -> Self {
        Self {
            master: splitmix64(self.master ^ salt.rotate_left(17)),
            stream: splitmix64(self.stream.wrapping_add(salt)),
        }
    }

    pub fn derive_for_note(self, note_id: u64, channel: u8, pitch: u8, lane_tag: u64) -> u64 {
        let meta = (u64::from(channel) << 8) | u64::from(pitch);
        let a = splitmix64(self.master ^ lane_tag);
        let b = splitmix64(self.stream.wrapping_add(note_id));
        splitmix64(a ^ b.rotate_left(29) ^ meta.wrapping_mul(SPLITMIX_INC))
    }

    pub fn fingerprint(self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.master);
        fnv_update_u64(hash, self.stream)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            state: splitmix64(seed),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INC);
        splitmix64(self.state)
    }

    pub fn next_signed_unit_permille(&mut self, mode: DistributionMode) -> i32 {
        match mode {
            DistributionMode::Uniform => {
                let raw = (self.next_u64() % 2001) as i32;
                raw - 1000
            }
            DistributionMode::Triangular => {
                let a = (self.next_u64() % 2001) as i32 - 1000;
                let b = (self.next_u64() % 2001) as i32 - 1000;
                (a + b) / 2
            }
        }
    }

    pub fn next_range_i32(
        &mut self,
        min_inclusive: i32,
        max_inclusive: i32,
        mode: DistributionMode,
    ) -> i32 {
        if min_inclusive >= max_inclusive {
            return min_inclusive;
        }
        let span = i64::from(max_inclusive) - i64::from(min_inclusive);
        let u = match mode {
            DistributionMode::Uniform => self.next_u64() % (span as u64 + 1),
            DistributionMode::Triangular => {
                let a = self.next_u64() % (span as u64 + 1);
                let b = self.next_u64() % (span as u64 + 1);
                (a + b) / 2
            }
        };
        (i64::from(min_inclusive) + u as i64) as i32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
        if self.channel > 15 {
            return Err(HumanizeError::InvalidChannel {
                note_id: self.note_id,
                channel: self.channel,
            });
        }
        if self.pitch > 127 {
            return Err(HumanizeError::InvalidPitch {
                note_id: self.note_id,
                pitch: self.pitch,
            });
        }
        if self.duration_ticks == 0 {
            return Err(HumanizeError::InvalidNoteDuration {
                note_id: self.note_id,
            });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(HumanizeError::InvalidNoteVelocity {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeConfig {
    pub ppq: u32,
    pub max_early_ticks: i32,
    pub max_late_ticks: i32,
    pub timing_strength_pct: u8,
    pub timing_bias_permille: i16,
    pub velocity_max_delta: u8,
    pub velocity_strength_pct: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub duration_jitter_ticks: i32,
    pub preserve_downbeat_ticks: Option<u32>,
    pub downbeat_scale_pct: u8,
    pub distribution: DistributionMode,
    pub seed: HumanizeSeed,
}

impl HumanizeConfig {
    pub fn default_groove(seed: HumanizeSeed) -> Self {
        Self {
            ppq: 480,
            max_early_ticks: 16,
            max_late_ticks: 24,
            timing_strength_pct: 65,
            timing_bias_permille: 80,
            velocity_max_delta: 14,
            velocity_strength_pct: 70,
            min_velocity: 18,
            max_velocity: 122,
            duration_jitter_ticks: 8,
            preserve_downbeat_ticks: Some(1920),
            downbeat_scale_pct: 25,
            distribution: DistributionMode::Triangular,
            seed,
        }
    }

    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq == 0 {
            return Err(HumanizeError::InvalidPpq { value: self.ppq });
        }
        if self.max_early_ticks < 0 || self.max_late_ticks < 0 {
            return Err(HumanizeError::InvalidTimingRange {
                max_early_ticks: self.max_early_ticks,
                max_late_ticks: self.max_late_ticks,
            });
        }
        if self.timing_strength_pct > 100 {
            return Err(HumanizeError::InvalidStrength {
                field: "时值",
                percent: self.timing_strength_pct,
            });
        }
        if self.timing_bias_permille < -1000 || self.timing_bias_permille > 1000 {
            return Err(HumanizeError::InvalidBias {
                permille: self.timing_bias_permille,
            });
        }
        if self.velocity_max_delta > 127 {
            return Err(HumanizeError::InvalidVelocityJitter {
                max_delta: self.velocity_max_delta,
            });
        }
        if self.velocity_strength_pct > 100 {
            return Err(HumanizeError::InvalidStrength {
                field: "力度",
                percent: self.velocity_strength_pct,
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
        if self.duration_jitter_ticks < 0 {
            return Err(HumanizeError::InvalidDurationJitter {
                ticks: self.duration_jitter_ticks,
            });
        }
        if let Some(grid) = self.preserve_downbeat_ticks {
            if grid == 0 {
                return Err(HumanizeError::InvalidStepGrid {
                    ticks_per_step: grid,
                });
            }
        }
        if self.downbeat_scale_pct > 100 {
            return Err(HumanizeError::InvalidStrength {
                field: "重拍缩放",
                percent: self.downbeat_scale_pct,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteDelta {
    pub note_id: u64,
    pub timing_offset_ticks: i64,
    pub velocity_delta: i16,
    pub duration_delta_ticks: i64,
    pub original_start_tick: u64,
    pub adjusted_start_tick: u64,
    pub original_velocity: u8,
    pub adjusted_velocity: u8,
    pub original_duration_ticks: u64,
    pub adjusted_duration_ticks: u64,
    pub on_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSummary {
    pub note_count: usize,
    pub max_abs_timing_offset_ticks: u64,
    pub total_abs_timing_offset_ticks: u64,
    pub max_abs_velocity_delta: u8,
    pub total_abs_velocity_delta: u64,
    pub clamped_start_count: usize,
    pub clamped_velocity_count: usize,
    pub downbeat_protected_count: usize,
    pub channel_counts: BTreeMap<u8, usize>,
    pub touched_note_ids: BTreeSet<u64>,
    pub digest_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeResult {
    pub events: Vec<MidiNoteEvent>,
    pub deltas: Vec<NoteDelta>,
    pub summary: HumanizeSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSnapshot {
    pub seed: HumanizeSeed,
    pub digest_fnv64: u64,
    pub note_count: usize,
}

impl HumanizeSnapshot {
    pub fn verify_replay(&self, result: &HumanizeResult) -> Result<(), HumanizeError> {
        if self.note_count != result.summary.note_count {
            return Err(HumanizeError::ReplayCountMismatch {
                expected: self.note_count,
                actual: result.summary.note_count,
            });
        }
        if self.digest_fnv64 != result.summary.digest_fnv64 {
            return Err(HumanizeError::ReplayDigestMismatch {
                expected: self.digest_fnv64,
                actual: result.summary.digest_fnv64,
            });
        }
        Ok(())
    }
}

pub fn humanize_notes(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
) -> Result<HumanizeResult, HumanizeError> {
    run_humanize(notes, None, config)
}

pub fn humanize_subset(
    notes: &[MidiNoteEvent],
    selected_ids: &BTreeSet<u64>,
    config: &HumanizeConfig,
) -> Result<HumanizeResult, HumanizeError> {
    if selected_ids.is_empty() {
        return Err(HumanizeError::EmptySelection);
    }
    run_humanize(notes, Some(selected_ids), config)
}

pub fn create_snapshot(config: &HumanizeConfig, result: &HumanizeResult) -> HumanizeSnapshot {
    HumanizeSnapshot {
        seed: config.seed,
        digest_fnv64: result.summary.digest_fnv64,
        note_count: result.summary.note_count,
    }
}

pub fn verify_reproducibility(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
) -> Result<HumanizeSnapshot, HumanizeError> {
    let first = humanize_notes(notes, config)?;
    let second = humanize_notes(notes, config)?;
    let snapshot = create_snapshot(config, &first);
    snapshot.verify_replay(&second)?;
    Ok(snapshot)
}

pub fn compute_digest(events: &[MidiNoteEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for note in events {
        hash = fnv_update_u64(hash, note.note_id);
        hash = fnv_update_u8(hash, note.channel);
        hash = fnv_update_u8(hash, note.pitch);
        hash = fnv_update_u64(hash, note.start_tick);
        hash = fnv_update_u64(hash, note.duration_ticks);
        hash = fnv_update_u8(hash, note.velocity);
    }
    hash
}

pub fn diff_results(a: &HumanizeResult, b: &HumanizeResult) -> BTreeMap<u64, (i64, i16)> {
    let mut map_a = BTreeMap::new();
    for ev in &a.events {
        map_a.insert(ev.note_id, (ev.start_tick, ev.velocity));
    }
    let mut diffs = BTreeMap::new();
    for ev in &b.events {
        if let Some((start_a, vel_a)) = map_a.get(&ev.note_id) {
            let dt = ev.start_tick as i64 - *start_a as i64;
            let dv = i16::from(ev.velocity) - i16::from(*vel_a);
            if dt != 0 || dv != 0 {
                diffs.insert(ev.note_id, (dt, dv));
            }
        }
    }
    diffs
}

pub fn channel_timing_bounds(result: &HumanizeResult) -> BTreeMap<u8, (i64, i64)> {
    let mut note_channel = BTreeMap::new();
    for ev in &result.events {
        note_channel.insert(ev.note_id, ev.channel);
    }
    let mut bounds: BTreeMap<u8, (i64, i64)> = BTreeMap::new();
    for delta in &result.deltas {
        if let Some(&ch) = note_channel.get(&delta.note_id) {
            let offset = delta.timing_offset_ticks;
            bounds
                .entry(ch)
                .and_modify(|(min_off, max_off)| {
                    if offset < *min_off {
                        *min_off = offset;
                    }
                    if offset > *max_off {
                        *max_off = offset;
                    }
                })
                .or_insert((offset, offset));
        }
    }
    bounds
}

fn run_humanize(
    notes: &[MidiNoteEvent],
    selected_ids: Option<&BTreeSet<u64>>,
    config: &HumanizeConfig,
) -> Result<HumanizeResult, HumanizeError> {
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut ordered: Vec<&MidiNoteEvent> = Vec::with_capacity(notes.len());
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.note_id) {
            return Err(HumanizeError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        ordered.push(note);
    }
    ordered.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.note_id));

    let mut events = Vec::with_capacity(ordered.len());
    let mut deltas = Vec::with_capacity(ordered.len());
    let mut channel_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut touched_note_ids = BTreeSet::new();
    let mut max_abs_timing_offset_ticks = 0u64;
    let mut total_abs_timing_offset_ticks = 0u64;
    let mut max_abs_velocity_delta = 0u8;
    let mut total_abs_velocity_delta = 0u64;
    let mut clamped_start_count = 0usize;
    let mut clamped_velocity_count = 0usize;
    let mut downbeat_protected_count = 0usize;

    for note in ordered {
        let should_process = match selected_ids {
            Some(ids) => ids.contains(&note.note_id),
            None => true,
        };
        let on_downbeat = match config.preserve_downbeat_ticks {
            Some(grid) => note.start_tick % u64::from(grid) == 0,
            None => false,
        };
        if !should_process {
            let cloned = note.clone();
            events.push(cloned);
            deltas.push(NoteDelta {
                note_id: note.note_id,
                timing_offset_ticks: 0,
                velocity_delta: 0,
                duration_delta_ticks: 0,
                original_start_tick: note.start_tick,
                adjusted_start_tick: note.start_tick,
                original_velocity: note.velocity,
                adjusted_velocity: note.velocity,
                original_duration_ticks: note.duration_ticks,
                adjusted_duration_ticks: note.duration_ticks,
                on_downbeat,
            });
            *channel_counts.entry(note.channel).or_insert(0) += 1;
            continue;
        }

        if on_downbeat {
            downbeat_protected_count += 1;
        }

        let mut timing_rng = DeterministicRng::from_seed(config.seed.derive_for_note(
            note.note_id,
            note.channel,
            note.pitch,
            LANE_TIMING,
        ));
        let mut velocity_rng = DeterministicRng::from_seed(config.seed.derive_for_note(
            note.note_id,
            note.channel,
            note.pitch,
            LANE_VELOCITY,
        ));
        let mut duration_rng = DeterministicRng::from_seed(config.seed.derive_for_note(
            note.note_id,
            note.channel,
            note.pitch,
            LANE_DURATION,
        ));

        let raw_timing = compute_timing_offset(&mut timing_rng, config, on_downbeat);
        let raw_start = i128::from(note.start_tick) + i128::from(raw_timing);
        let (adjusted_start_tick, clamped_start) = if raw_start < 0 {
            (0u64, true)
        } else {
            (raw_start as u64, false)
        };
        let actual_timing_offset = adjusted_start_tick as i64 - note.start_tick as i64;
        if clamped_start {
            clamped_start_count += 1;
        }

        let raw_vel_delta = compute_velocity_delta(&mut velocity_rng, config);
        let unclamped_vel = i16::from(note.velocity) + raw_vel_delta;
        let min_v = i16::from(config.min_velocity);
        let max_v = i16::from(config.max_velocity);
        let clamped_vel = unclamped_vel.clamp(min_v, max_v);
        if clamped_vel != unclamped_vel {
            clamped_velocity_count += 1;
        }
        let adjusted_velocity = clamped_vel as u8;
        let actual_vel_delta = i16::from(adjusted_velocity) - i16::from(note.velocity);

        let raw_dur_delta = compute_duration_delta(&mut duration_rng, config);
        let raw_dur = i128::from(note.duration_ticks) + i128::from(raw_dur_delta);
        let adjusted_duration_ticks = if raw_dur < 1 { 1u64 } else { raw_dur as u64 };
        let actual_dur_delta = adjusted_duration_ticks as i64 - note.duration_ticks as i64;

        let abs_t = actual_timing_offset.unsigned_abs();
        if abs_t > max_abs_timing_offset_ticks {
            max_abs_timing_offset_ticks = abs_t;
        }
        total_abs_timing_offset_ticks = total_abs_timing_offset_ticks.saturating_add(abs_t);

        let abs_v = actual_vel_delta.unsigned_abs() as u8;
        if abs_v > max_abs_velocity_delta {
            max_abs_velocity_delta = abs_v;
        }
        total_abs_velocity_delta = total_abs_velocity_delta.saturating_add(u64::from(abs_v));

        if actual_timing_offset != 0 || actual_vel_delta != 0 || actual_dur_delta != 0 {
            touched_note_ids.insert(note.note_id);
        }

        *channel_counts.entry(note.channel).or_insert(0) += 1;
        events.push(MidiNoteEvent {
            note_id: note.note_id,
            channel: note.channel,
            pitch: note.pitch,
            start_tick: adjusted_start_tick,
            duration_ticks: adjusted_duration_ticks,
            velocity: adjusted_velocity,
        });
        deltas.push(NoteDelta {
            note_id: note.note_id,
            timing_offset_ticks: actual_timing_offset,
            velocity_delta: actual_vel_delta,
            duration_delta_ticks: actual_dur_delta,
            original_start_tick: note.start_tick,
            adjusted_start_tick,
            original_velocity: note.velocity,
            adjusted_velocity,
            original_duration_ticks: note.duration_ticks,
            adjusted_duration_ticks,
            on_downbeat,
        });
    }

    let digest_fnv64 = compute_digest(&events);
    let summary = HumanizeSummary {
        note_count: events.len(),
        max_abs_timing_offset_ticks,
        total_abs_timing_offset_ticks,
        max_abs_velocity_delta,
        total_abs_velocity_delta,
        clamped_start_count,
        clamped_velocity_count,
        downbeat_protected_count,
        channel_counts,
        touched_note_ids,
        digest_fnv64,
    };

    Ok(HumanizeResult {
        events,
        deltas,
        summary,
    })
}

fn compute_timing_offset(
    rng: &mut DeterministicRng,
    config: &HumanizeConfig,
    on_downbeat: bool,
) -> i64 {
    if config.timing_strength_pct == 0
        || (config.max_early_ticks == 0 && config.max_late_ticks == 0)
    {
        return 0;
    }
    let unit = rng.next_signed_unit_permille(config.distribution);
    let biased = (unit + i32::from(config.timing_bias_permille)).clamp(-1000, 1000);
    let base = if biased < 0 {
        i64::from(biased) * i64::from(config.max_early_ticks) / 1000
    } else {
        i64::from(biased) * i64::from(config.max_late_ticks) / 1000
    };
    let scaled = base * i64::from(config.timing_strength_pct) / 100;
    if on_downbeat {
        scaled * i64::from(config.downbeat_scale_pct) / 100
    } else {
        scaled
    }
}

fn compute_velocity_delta(rng: &mut DeterministicRng, config: &HumanizeConfig) -> i16 {
    if config.velocity_strength_pct == 0 || config.velocity_max_delta == 0 {
        return 0;
    }
    let max_d = i32::from(config.velocity_max_delta);
    let raw = rng.next_range_i32(-max_d, max_d, config.distribution);
    (raw * i32::from(config.velocity_strength_pct) / 100) as i16
}

fn compute_duration_delta(rng: &mut DeterministicRng, config: &HumanizeConfig) -> i64 {
    if config.duration_jitter_ticks == 0 || config.timing_strength_pct == 0 {
        return 0;
    }
    let max_d = config.duration_jitter_ticks;
    let raw = rng.next_range_i32(-max_d, max_d, config.distribution);
    i64::from(raw) * i64::from(config.timing_strength_pct) / 100
}

fn splitmix64(x: u64) -> u64 {
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_M1);
    z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_M2);
    z ^ (z >> 31)
}

fn fnv_update_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv_update_u8(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
