use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const BASE_PPQ: u64 = 960;
const MAX_LEGACY_PPQ: u32 = 9600;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_ALLOWED_DURATION_TICKS: u64 = 1;
const MAX_GAP_TICKS: u64 = 3840;
const MAX_NOTES_PER_BATCH: usize = 65_536;
const MAX_EXTENSION_LIMIT_TICKS: u64 = 1_000_000;
const MAX_PERMILLE: u16 = 1000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn base_ppq() -> u64 {
    BASE_PPQ
}

pub fn max_gap_ticks() -> u64 {
    MAX_GAP_TICKS
}

pub fn max_notes_per_batch() -> usize {
    MAX_NOTES_PER_BATCH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegatoTrimError {
    EmptyNoteBatch,
    TooManyNotes {
        count: usize,
        limit: usize,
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
    ZeroDuration {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    TickOverflow {
        note_id: u64,
    },
    InvalidGapTicks {
        gap_ticks: u64,
        limit: u64,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
    },
    InvalidMaxExtension {
        max_extension_ticks: u64,
        limit: u64,
    },
    InvalidLegacyPpq {
        ppq: u32,
    },
    InvalidGapPermille {
        permille: u16,
    },
    InvalidGridGap {
        grid_ticks: u64,
        min_gap_ticks: u64,
    },
    EmptyResultAfterTrim {
        note_id: u64,
    },
    InvalidClipTailLimit {
        tail_tick: u64,
        start_tick: u64,
        note_id: u64,
    },
}

impl fmt::Display for LegatoTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteBatch => write!(f, "音符批处理输入为空，无法执行连奏重叠裁剪"),
            Self::TooManyNotes { count, limit } => {
                write!(f, "音符数量超出单批上限：当前 {count}，上限 {limit}")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 的 MIDI 通道无效：{channel}（有效范围 0..=15）"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 的音高无效：{pitch}（有效范围 0..=127）")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度无效：{velocity}（有效范围 0..=127）"
                )
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0 Tick")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::TickOverflow { note_id } => {
                write!(f, "音符 {note_id} 的时间坐标计算发生整数溢出")
            }
            Self::InvalidGapTicks { gap_ticks, limit } => {
                write!(
                    f,
                    "强制间隙超出允许上限：当前 {gap_ticks} Tick，上限 {limit} Tick"
                )
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(
                    f,
                    "最小时值配置无效：{min_duration_ticks} Tick（必须至少为 1 Tick）"
                )
            }
            Self::InvalidMaxExtension {
                max_extension_ticks,
                limit,
            } => {
                write!(
                    f,
                    "最大延展时值超出允许上限：当前 {max_extension_ticks} Tick，上限 {limit} Tick"
                )
            }
            Self::InvalidLegacyPpq { ppq } => {
                write!(f, "不支持的历史 PPQ 基准：{ppq}（有效范围 1..=9600）")
            }
            Self::InvalidGapPermille { permille } => {
                write!(f, "比例间隙千分比无效：{permille}（有效范围 0..=1000）")
            }
            Self::InvalidGridGap {
                grid_ticks,
                min_gap_ticks,
            } => {
                write!(
                    f,
                    "网格间隙参数无效：网格 {grid_ticks} Tick，最小间隙 {min_gap_ticks} Tick"
                )
            }
            Self::EmptyResultAfterTrim { note_id } => {
                write!(
                    f,
                    "音符 {note_id} 在强制间隙裁剪后低于最小时值且策略禁止保留"
                )
            }
            Self::InvalidClipTailLimit {
                tail_tick,
                start_tick,
                note_id,
            } => {
                write!(
                    f,
                    "片段结束边界 {tail_tick} Tick 早于音符 {note_id} 起音 {start_tick} Tick"
                )
            }
        }
    }
}

impl Error for LegatoTrimError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapScope {
    SamePitchAndChannel,
    SameChannelMonophonic,
    GlobalMonophonic,
    CustomKeyGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegatoDirection {
    TrimAndExtend,
    TrimOverlapOnly,
    ExtendGapsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinDurationStrategy {
    ClampToMin,
    DropIfBelowMin,
    FailOnViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameStartPolicy {
    KeepHighestPitch,
    KeepLongestDuration,
    KeepHighestVelocity,
    KeepLowestNoteId,
    AllowSimultaneousChord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapAlignmentMode {
    FixedTicks(u64),
    RatioOfSourceDurationPermille { permille: u16, max_cap_ticks: u64 },
    GridQuantizedGap { grid_ticks: u64, min_gap_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimActionKind {
    Preserved,
    LegatoExtend,
    OverlapTrim,
    ForceGapTrim,
    ClampedToMinDuration,
    DroppedTooShort,
    DuplicateAttackResolved,
    PinnedPreserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LegatoGroupKey {
    pub channel: u8,
    pub pitch: u8,
    pub key_group: u32,
}

impl LegatoGroupKey {
    pub fn from_note(note: &LegatoNote, scope: OverlapScope) -> Self {
        match scope {
            OverlapScope::SamePitchAndChannel => Self {
                channel: note.channel,
                pitch: note.pitch,
                key_group: 0,
            },
            OverlapScope::SameChannelMonophonic => Self {
                channel: note.channel,
                pitch: 0,
                key_group: 0,
            },
            OverlapScope::GlobalMonophonic => Self {
                channel: 0,
                pitch: 0,
                key_group: 0,
            },
            OverlapScope::CustomKeyGroup => Self {
                channel: 0,
                pitch: 0,
                key_group: note.key_group,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoNote {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub key_group: u32,
    pub pinned: bool,
}

impl LegatoNote {
    pub fn end_tick(&self) -> Result<u64, LegatoTrimError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(LegatoTrimError::TickOverflow {
                note_id: self.note_id,
            })
    }

    pub fn validate(&self) -> Result<(), LegatoTrimError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(LegatoTrimError::InvalidChannel {
                note_id: self.note_id,
                channel: self.channel,
            });
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(LegatoTrimError::InvalidPitch {
                note_id: self.note_id,
                pitch: self.pitch,
            });
        }
        if self.velocity > MAX_MIDI_VELOCITY {
            return Err(LegatoTrimError::InvalidVelocity {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks < MIN_ALLOWED_DURATION_TICKS {
            return Err(LegatoTrimError::ZeroDuration {
                note_id: self.note_id,
            });
        }
        let _ = self.end_tick()?;
        Ok(())
    }

    pub fn from_legacy_ppq(
        note_id: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
        raw_start_tick: u64,
        raw_duration_ticks: u64,
        source_ppq: u32,
        key_group: u32,
        pinned: bool,
    ) -> Result<Self, LegatoTrimError> {
        let start_tick = scale_tick_to_ppq960(raw_start_tick, source_ppq)?;
        let scaled_duration = scale_tick_to_ppq960(raw_duration_ticks, source_ppq)?;
        let duration_ticks = if raw_duration_ticks > 0 && scaled_duration == 0 {
            1
        } else {
            scaled_duration
        };
        let note = Self {
            note_id,
            channel,
            pitch,
            velocity,
            start_tick,
            duration_ticks,
            key_group,
            pinned,
        };
        note.validate()?;
        Ok(note)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoForceGapConfig {
    pub scope: OverlapScope,
    pub direction: LegatoDirection,
    pub gap_mode: GapAlignmentMode,
    pub min_duration_ticks: u64,
    pub min_duration_strategy: MinDurationStrategy,
    pub same_start_policy: SameStartPolicy,
    pub max_extension_ticks: u64,
    pub tolerance_ticks: u64,
    pub clip_end_tick: Option<u64>,
    pub preserve_pinned: bool,
    pub require_non_empty: bool,
}

impl LegatoForceGapConfig {
    pub fn default_legato() -> Self {
        Self {
            scope: OverlapScope::SamePitchAndChannel,
            direction: LegatoDirection::TrimAndExtend,
            gap_mode: GapAlignmentMode::FixedTicks(0),
            min_duration_ticks: 10,
            min_duration_strategy: MinDurationStrategy::ClampToMin,
            same_start_policy: SameStartPolicy::AllowSimultaneousChord,
            max_extension_ticks: 0,
            tolerance_ticks: 0,
            clip_end_tick: None,
            preserve_pinned: true,
            require_non_empty: true,
        }
    }

    pub fn default_overlap_trim_only() -> Self {
        Self {
            scope: OverlapScope::SamePitchAndChannel,
            direction: LegatoDirection::TrimOverlapOnly,
            gap_mode: GapAlignmentMode::FixedTicks(0),
            min_duration_ticks: 10,
            min_duration_strategy: MinDurationStrategy::ClampToMin,
            same_start_policy: SameStartPolicy::AllowSimultaneousChord,
            max_extension_ticks: 0,
            tolerance_ticks: 0,
            clip_end_tick: None,
            preserve_pinned: true,
            require_non_empty: true,
        }
    }

    pub fn strict_monophonic_gap(gap_ticks: u64) -> Self {
        Self {
            scope: OverlapScope::SameChannelMonophonic,
            direction: LegatoDirection::TrimAndExtend,
            gap_mode: GapAlignmentMode::FixedTicks(gap_ticks),
            min_duration_ticks: 15,
            min_duration_strategy: MinDurationStrategy::ClampToMin,
            same_start_policy: SameStartPolicy::KeepHighestPitch,
            max_extension_ticks: 0,
            tolerance_ticks: 0,
            clip_end_tick: None,
            preserve_pinned: true,
            require_non_empty: true,
        }
    }

    pub fn validate(&self) -> Result<(), LegatoTrimError> {
        if self.min_duration_ticks < MIN_ALLOWED_DURATION_TICKS {
            return Err(LegatoTrimError::InvalidMinDuration {
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if self.max_extension_ticks > MAX_EXTENSION_LIMIT_TICKS {
            return Err(LegatoTrimError::InvalidMaxExtension {
                max_extension_ticks: self.max_extension_ticks,
                limit: MAX_EXTENSION_LIMIT_TICKS,
            });
        }
        if self.tolerance_ticks > MAX_GAP_TICKS {
            return Err(LegatoTrimError::InvalidGapTicks {
                gap_ticks: self.tolerance_ticks,
                limit: MAX_GAP_TICKS,
            });
        }
        match self.gap_mode {
            GapAlignmentMode::FixedTicks(ticks) => {
                if ticks > MAX_GAP_TICKS {
                    return Err(LegatoTrimError::InvalidGapTicks {
                        gap_ticks: ticks,
                        limit: MAX_GAP_TICKS,
                    });
                }
            }
            GapAlignmentMode::RatioOfSourceDurationPermille {
                permille,
                max_cap_ticks,
            } => {
                if permille > MAX_PERMILLE {
                    return Err(LegatoTrimError::InvalidGapPermille { permille });
                }
                if max_cap_ticks > MAX_GAP_TICKS {
                    return Err(LegatoTrimError::InvalidGapTicks {
                        gap_ticks: max_cap_ticks,
                        limit: MAX_GAP_TICKS,
                    });
                }
            }
            GapAlignmentMode::GridQuantizedGap {
                grid_ticks,
                min_gap_ticks,
            } => {
                if grid_ticks == 0 || grid_ticks > MAX_GAP_TICKS || min_gap_ticks > MAX_GAP_TICKS {
                    return Err(LegatoTrimError::InvalidGridGap {
                        grid_ticks,
                        min_gap_ticks,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteEditRecord {
    pub note_id: u64,
    pub group_key: LegatoGroupKey,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub new_start_tick: u64,
    pub new_duration_ticks: u64,
    pub delta_ticks: i64,
    pub action: TrimActionKind,
    pub target_gap_ticks: u64,
    pub resulting_gap_ticks: Option<u64>,
    pub next_onset_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoTrimSummary {
    pub total_input_notes: usize,
    pub total_output_notes: usize,
    pub group_count: usize,
    pub extended_count: usize,
    pub overlap_trimmed_count: usize,
    pub force_gap_trimmed_count: usize,
    pub preserved_count: usize,
    pub clamped_min_count: usize,
    pub dropped_count: usize,
    pub duplicate_attack_count: usize,
    pub pinned_preserved_count: usize,
    pub max_overlap_removed_ticks: u64,
    pub max_extension_added_ticks: u64,
    pub remaining_overlap_count: usize,
    pub remaining_gap_violation_count: usize,
    pub fingerprint_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoTrimPlan {
    pub notes: Vec<LegatoNote>,
    pub dropped_note_ids: BTreeSet<u64>,
    pub records: Vec<NoteEditRecord>,
    pub per_group_counts: BTreeMap<LegatoGroupKey, usize>,
    pub summary: LegatoTrimSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapViolation {
    pub group_key: LegatoGroupKey,
    pub earlier_note_id: u64,
    pub later_note_id: u64,
    pub overlap_ticks: u64,
    pub gap_shortfall_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapAuditReport {
    pub group_count: usize,
    pub overlap_count: usize,
    pub gap_violation_count: usize,
    pub violations: Vec<OverlapViolation>,
}

pub fn scale_tick_to_ppq960(raw_tick: u64, source_ppq: u32) -> Result<u64, LegatoTrimError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(LegatoTrimError::InvalidLegacyPpq { ppq: source_ppq });
    }
    if u64::from(source_ppq) == BASE_PPQ {
        return Ok(raw_tick);
    }
    let numerator = u128::from(raw_tick)
        .checked_mul(u128::from(BASE_PPQ))
        .ok_or(LegatoTrimError::TickOverflow { note_id: 0 })?;
    let denom = u128::from(source_ppq);
    let rounded = numerator
        .checked_add(denom / 2)
        .ok_or(LegatoTrimError::TickOverflow { note_id: 0 })?
        / denom;
    u64::try_from(rounded).map_err(|_| LegatoTrimError::TickOverflow { note_id: 0 })
}

pub fn compute_target_gap_ticks(
    duration_ticks: u64,
    mode: GapAlignmentMode,
) -> Result<u64, LegatoTrimError> {
    match mode {
        GapAlignmentMode::FixedTicks(ticks) => {
            if ticks > MAX_GAP_TICKS {
                return Err(LegatoTrimError::InvalidGapTicks {
                    gap_ticks: ticks,
                    limit: MAX_GAP_TICKS,
                });
            }
            Ok(ticks)
        }
        GapAlignmentMode::RatioOfSourceDurationPermille {
            permille,
            max_cap_ticks,
        } => {
            if permille > MAX_PERMILLE {
                return Err(LegatoTrimError::InvalidGapPermille { permille });
            }
            if max_cap_ticks > MAX_GAP_TICKS {
                return Err(LegatoTrimError::InvalidGapTicks {
                    gap_ticks: max_cap_ticks,
                    limit: MAX_GAP_TICKS,
                });
            }
            let raw = (u128::from(duration_ticks) * u128::from(permille) + 500) / 1000;
            let capped = raw.min(u128::from(max_cap_ticks));
            u64::try_from(capped).map_err(|_| LegatoTrimError::TickOverflow { note_id: 0 })
        }
        GapAlignmentMode::GridQuantizedGap {
            grid_ticks,
            min_gap_ticks,
        } => {
            if grid_ticks == 0 || grid_ticks > MAX_GAP_TICKS || min_gap_ticks > MAX_GAP_TICKS {
                return Err(LegatoTrimError::InvalidGridGap {
                    grid_ticks,
                    min_gap_ticks,
                });
            }
            if min_gap_ticks == 0 {
                return Ok(0);
            }
            let steps = min_gap_ticks.div_ceil(grid_ticks);
            let aligned =
                steps
                    .checked_mul(grid_ticks)
                    .ok_or(LegatoTrimError::InvalidGapTicks {
                        gap_ticks: min_gap_ticks,
                        limit: MAX_GAP_TICKS,
                    })?;
            Ok(aligned.min(MAX_GAP_TICKS))
        }
    }
}

fn validate_batch(
    input: &[LegatoNote],
    config: &LegatoForceGapConfig,
) -> Result<(), LegatoTrimError> {
    config.validate()?;
    if config.require_non_empty && input.is_empty() {
        return Err(LegatoTrimError::EmptyNoteBatch);
    }
    if input.len() > MAX_NOTES_PER_BATCH {
        return Err(LegatoTrimError::TooManyNotes {
            count: input.len(),
            limit: MAX_NOTES_PER_BATCH,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for note in input {
        note.validate()?;
        if !seen_ids.insert(note.note_id) {
            return Err(LegatoTrimError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

fn sort_group_notes(notes: &mut [LegatoNote]) {
    notes.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
}

fn pick_same_start_winner(slice: &[LegatoNote], policy: SameStartPolicy) -> usize {
    let mut best_idx = 0;
    for (idx, candidate) in slice.iter().enumerate().skip(1) {
        let current = &slice[best_idx];
        let replace = match policy {
            SameStartPolicy::KeepHighestPitch => {
                (
                    candidate.pitch,
                    candidate.velocity,
                    u64::MAX - candidate.note_id,
                ) > (current.pitch, current.velocity, u64::MAX - current.note_id)
            }
            SameStartPolicy::KeepLongestDuration => {
                (
                    candidate.duration_ticks,
                    candidate.pitch,
                    u64::MAX - candidate.note_id,
                ) > (
                    current.duration_ticks,
                    current.pitch,
                    u64::MAX - current.note_id,
                )
            }
            SameStartPolicy::KeepHighestVelocity => {
                (
                    candidate.velocity,
                    candidate.pitch,
                    u64::MAX - candidate.note_id,
                ) > (current.velocity, current.pitch, u64::MAX - current.note_id)
            }
            SameStartPolicy::KeepLowestNoteId => candidate.note_id < current.note_id,
            SameStartPolicy::AllowSimultaneousChord => false,
        };
        if replace {
            best_idx = idx;
        }
    }
    best_idx
}

fn compute_delta(old_dur: u64, new_dur: u64) -> i64 {
    let diff = i128::from(new_dur) - i128::from(old_dur);
    if diff > i128::from(i64::MAX) {
        i64::MAX
    } else if diff < i128::from(i64::MIN) {
        i64::MIN
    } else {
        diff as i64
    }
}

fn compute_resulting_gap(end_tick: u64, next_onset_tick: Option<u64>) -> Option<u64> {
    next_onset_tick.map(|next_start| next_start.saturating_sub(end_tick))
}

fn build_record_for_single_note(
    note: &LegatoNote,
    group_key: LegatoGroupKey,
    next_onset_tick: Option<u64>,
    config: &LegatoForceGapConfig,
) -> Result<(Option<LegatoNote>, NoteEditRecord), LegatoTrimError> {
    let orig_end = note.end_tick()?;
    let target_gap = compute_target_gap_ticks(note.duration_ticks, config.gap_mode)?;

    if config.preserve_pinned && note.pinned {
        let rec = NoteEditRecord {
            note_id: note.note_id,
            group_key,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            new_start_tick: note.start_tick,
            new_duration_ticks: note.duration_ticks,
            delta_ticks: 0,
            action: TrimActionKind::PinnedPreserved,
            target_gap_ticks: target_gap,
            resulting_gap_ticks: compute_resulting_gap(orig_end, next_onset_tick),
            next_onset_tick,
        };
        return Ok((Some(*note), rec));
    }

    let boundary_end = match (next_onset_tick, config.clip_end_tick) {
        (Some(next_start), Some(clip_end)) => Some(next_start.min(clip_end)),
        (Some(next_start), None) => Some(next_start),
        (None, Some(clip_end)) => {
            if clip_end < note.start_tick {
                return Err(LegatoTrimError::InvalidClipTailLimit {
                    tail_tick: clip_end,
                    start_tick: note.start_tick,
                    note_id: note.note_id,
                });
            }
            Some(clip_end)
        }
        (None, None) => None,
    };

    let Some(bound) = boundary_end else {
        let rec = NoteEditRecord {
            note_id: note.note_id,
            group_key,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            new_start_tick: note.start_tick,
            new_duration_ticks: note.duration_ticks,
            delta_ticks: 0,
            action: TrimActionKind::Preserved,
            target_gap_ticks: target_gap,
            resulting_gap_ticks: None,
            next_onset_tick: None,
        };
        return Ok((Some(*note), rec));
    };

    let is_clip_tail_only = next_onset_tick.is_none();
    let effective_gap = if is_clip_tail_only { 0 } else { target_gap };
    let desired_end = bound.saturating_sub(effective_gap);
    let desired_dur_raw = desired_end.saturating_sub(note.start_tick);

    let within_tolerance = !is_clip_tail_only
        && desired_end >= note.start_tick
        && orig_end.abs_diff(desired_end) <= config.tolerance_ticks;

    if within_tolerance {
        let rec = NoteEditRecord {
            note_id: note.note_id,
            group_key,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            new_start_tick: note.start_tick,
            new_duration_ticks: note.duration_ticks,
            delta_ticks: 0,
            action: TrimActionKind::Preserved,
            target_gap_ticks: effective_gap,
            resulting_gap_ticks: compute_resulting_gap(orig_end, next_onset_tick),
            next_onset_tick,
        };
        return Ok((Some(*note), rec));
    }

    let needs_trim = orig_end > desired_end;
    let needs_extend = !is_clip_tail_only && orig_end < desired_end;

    if needs_trim && config.direction != LegatoDirection::ExtendGapsOnly {
        if desired_dur_raw < config.min_duration_ticks {
            match config.min_duration_strategy {
                MinDurationStrategy::ClampToMin => {
                    let clamped_dur = config.min_duration_ticks;
                    let mut updated = *note;
                    updated.duration_ticks = clamped_dur;
                    let new_end = updated.end_tick()?;
                    let rec = NoteEditRecord {
                        note_id: note.note_id,
                        group_key,
                        original_start_tick: note.start_tick,
                        original_duration_ticks: note.duration_ticks,
                        new_start_tick: note.start_tick,
                        new_duration_ticks: clamped_dur,
                        delta_ticks: compute_delta(note.duration_ticks, clamped_dur),
                        action: TrimActionKind::ClampedToMinDuration,
                        target_gap_ticks: effective_gap,
                        resulting_gap_ticks: compute_resulting_gap(new_end, next_onset_tick),
                        next_onset_tick,
                    };
                    return Ok((Some(updated), rec));
                }
                MinDurationStrategy::DropIfBelowMin => {
                    let rec = NoteEditRecord {
                        note_id: note.note_id,
                        group_key,
                        original_start_tick: note.start_tick,
                        original_duration_ticks: note.duration_ticks,
                        new_start_tick: note.start_tick,
                        new_duration_ticks: 0,
                        delta_ticks: compute_delta(note.duration_ticks, 0),
                        action: TrimActionKind::DroppedTooShort,
                        target_gap_ticks: effective_gap,
                        resulting_gap_ticks: None,
                        next_onset_tick,
                    };
                    return Ok((None, rec));
                }
                MinDurationStrategy::FailOnViolation => {
                    return Err(LegatoTrimError::EmptyResultAfterTrim {
                        note_id: note.note_id,
                    });
                }
            }
        }

        let mut updated = *note;
        updated.duration_ticks = desired_dur_raw;
        let new_end = updated.end_tick()?;
        let action = if orig_end > bound {
            TrimActionKind::OverlapTrim
        } else {
            TrimActionKind::ForceGapTrim
        };
        let rec = NoteEditRecord {
            note_id: note.note_id,
            group_key,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            new_start_tick: note.start_tick,
            new_duration_ticks: desired_dur_raw,
            delta_ticks: compute_delta(note.duration_ticks, desired_dur_raw),
            action,
            target_gap_ticks: effective_gap,
            resulting_gap_ticks: compute_resulting_gap(new_end, next_onset_tick),
            next_onset_tick,
        };
        return Ok((Some(updated), rec));
    }

    if needs_extend && config.direction != LegatoDirection::TrimOverlapOnly {
        let raw_ext = desired_end - orig_end;
        let capped_ext = if config.max_extension_ticks == 0 {
            raw_ext
        } else {
            raw_ext.min(config.max_extension_ticks)
        };
        let new_dur =
            note.duration_ticks
                .checked_add(capped_ext)
                .ok_or(LegatoTrimError::TickOverflow {
                    note_id: note.note_id,
                })?;
        let mut updated = *note;
        updated.duration_ticks = new_dur;
        let new_end = updated.end_tick()?;
        let rec = NoteEditRecord {
            note_id: note.note_id,
            group_key,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            new_start_tick: note.start_tick,
            new_duration_ticks: new_dur,
            delta_ticks: compute_delta(note.duration_ticks, new_dur),
            action: TrimActionKind::LegatoExtend,
            target_gap_ticks: effective_gap,
            resulting_gap_ticks: compute_resulting_gap(new_end, next_onset_tick),
            next_onset_tick,
        };
        return Ok((Some(updated), rec));
    }

    let rec = NoteEditRecord {
        note_id: note.note_id,
        group_key,
        original_start_tick: note.start_tick,
        original_duration_ticks: note.duration_ticks,
        new_start_tick: note.start_tick,
        new_duration_ticks: note.duration_ticks,
        delta_ticks: 0,
        action: TrimActionKind::Preserved,
        target_gap_ticks: effective_gap,
        resulting_gap_ticks: compute_resulting_gap(orig_end, next_onset_tick),
        next_onset_tick,
    };
    Ok((Some(*note), rec))
}

pub fn compute_plan_fingerprint(notes: &[LegatoNote]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let mut sorted: Vec<LegatoNote> = notes.to_vec();
    sorted.sort_by(|a, b| a.note_id.cmp(&b.note_id));
    for n in sorted {
        for byte in n.note_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash ^= u64::from(n.channel);
        hash = hash.wrapping_mul(FNV_PRIME);
        hash ^= u64::from(n.pitch);
        hash = hash.wrapping_mul(FNV_PRIME);
        hash ^= u64::from(n.velocity);
        hash = hash.wrapping_mul(FNV_PRIME);
        for byte in n.start_tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in n.duration_ticks.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in n.key_group.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash ^= u64::from(u8::from(n.pinned));
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn audit_group_overlaps(
    notes: &[LegatoNote],
    scope: OverlapScope,
    required_gap_ticks: u64,
) -> Result<OverlapAuditReport, LegatoTrimError> {
    if required_gap_ticks > MAX_GAP_TICKS {
        return Err(LegatoTrimError::InvalidGapTicks {
            gap_ticks: required_gap_ticks,
            limit: MAX_GAP_TICKS,
        });
    }
    let mut groups: BTreeMap<LegatoGroupKey, Vec<LegatoNote>> = BTreeMap::new();
    for note in notes {
        note.validate()?;
        let key = LegatoGroupKey::from_note(note, scope);
        groups.entry(key).or_default().push(*note);
    }

    let mut violations = Vec::new();
    let mut overlap_count = 0usize;
    let mut gap_violation_count = 0usize;

    for (group_key, mut group_notes) in groups {
        sort_group_notes(&mut group_notes);
        let mut cursor = 0usize;
        while cursor < group_notes.len() {
            let current_start = group_notes[cursor].start_tick;
            let mut slice_end = cursor + 1;
            while slice_end < group_notes.len()
                && group_notes[slice_end].start_tick == current_start
            {
                slice_end += 1;
            }
            if slice_end < group_notes.len() {
                let next_note = &group_notes[slice_end];
                for earlier in &group_notes[cursor..slice_end] {
                    let end_tick = earlier.end_tick()?;
                    if end_tick > next_note.start_tick {
                        let overlap_ticks = end_tick - next_note.start_tick;
                        overlap_count += 1;
                        violations.push(OverlapViolation {
                            group_key,
                            earlier_note_id: earlier.note_id,
                            later_note_id: next_note.note_id,
                            overlap_ticks,
                            gap_shortfall_ticks: overlap_ticks.saturating_add(required_gap_ticks),
                        });
                    } else {
                        let actual_gap = next_note.start_tick - end_tick;
                        if actual_gap < required_gap_ticks {
                            gap_violation_count += 1;
                            violations.push(OverlapViolation {
                                group_key,
                                earlier_note_id: earlier.note_id,
                                later_note_id: next_note.note_id,
                                overlap_ticks: 0,
                                gap_shortfall_ticks: required_gap_ticks - actual_gap,
                            });
                        }
                    }
                }
            }
            cursor = slice_end;
        }
    }

    Ok(OverlapAuditReport {
        group_count: violations
            .iter()
            .map(|v| v.group_key)
            .collect::<BTreeSet<_>>()
            .len(),
        overlap_count,
        gap_violation_count,
        violations,
    })
}

pub fn plan_legato_overlap_trim(
    input: &[LegatoNote],
    config: &LegatoForceGapConfig,
) -> Result<LegatoTrimPlan, LegatoTrimError> {
    validate_batch(input, config)?;

    let mut groups: BTreeMap<LegatoGroupKey, Vec<LegatoNote>> = BTreeMap::new();
    for note in input {
        let key = LegatoGroupKey::from_note(note, config.scope);
        groups.entry(key).or_default().push(*note);
    }

    let group_count = groups.len();
    let mut output_notes = Vec::with_capacity(input.len());
    let mut dropped_note_ids = BTreeSet::new();
    let mut records = Vec::with_capacity(input.len());
    let mut per_group_counts = BTreeMap::new();

    let mut extended_count = 0usize;
    let mut overlap_trimmed_count = 0usize;
    let mut force_gap_trimmed_count = 0usize;
    let mut preserved_count = 0usize;
    let mut clamped_min_count = 0usize;
    let mut dropped_count = 0usize;
    let mut duplicate_attack_count = 0usize;
    let mut pinned_preserved_count = 0usize;
    let mut max_overlap_removed_ticks = 0u64;
    let mut max_extension_added_ticks = 0u64;

    for (group_key, mut group_notes) in groups {
        sort_group_notes(&mut group_notes);
        let mut group_output_count = 0usize;
        let mut cursor = 0usize;

        while cursor < group_notes.len() {
            let current_start = group_notes[cursor].start_tick;
            let mut slice_end = cursor + 1;
            while slice_end < group_notes.len()
                && group_notes[slice_end].start_tick == current_start
            {
                slice_end += 1;
            }
            let next_onset = group_notes.get(slice_end).map(|n| n.start_tick);
            let slice = &group_notes[cursor..slice_end];

            if slice.len() > 1
                && config.same_start_policy != SameStartPolicy::AllowSimultaneousChord
            {
                let winner_idx = pick_same_start_winner(slice, config.same_start_policy);
                for (local_idx, note) in slice.iter().enumerate() {
                    if local_idx == winner_idx {
                        let (maybe_note, rec) =
                            build_record_for_single_note(note, group_key, next_onset, config)?;
                        record_stats(
                            &rec,
                            &mut extended_count,
                            &mut overlap_trimmed_count,
                            &mut force_gap_trimmed_count,
                            &mut preserved_count,
                            &mut clamped_min_count,
                            &mut dropped_count,
                            &mut duplicate_attack_count,
                            &mut pinned_preserved_count,
                            &mut max_overlap_removed_ticks,
                            &mut max_extension_added_ticks,
                        );
                        if let Some(updated) = maybe_note {
                            output_notes.push(updated);
                            group_output_count += 1;
                        } else {
                            dropped_note_ids.insert(note.note_id);
                        }
                        records.push(rec);
                    } else if config.preserve_pinned && note.pinned {
                        let orig_end = note.end_tick()?;
                        let target_gap =
                            compute_target_gap_ticks(note.duration_ticks, config.gap_mode)?;
                        let rec = NoteEditRecord {
                            note_id: note.note_id,
                            group_key,
                            original_start_tick: note.start_tick,
                            original_duration_ticks: note.duration_ticks,
                            new_start_tick: note.start_tick,
                            new_duration_ticks: note.duration_ticks,
                            delta_ticks: 0,
                            action: TrimActionKind::PinnedPreserved,
                            target_gap_ticks: target_gap,
                            resulting_gap_ticks: compute_resulting_gap(orig_end, next_onset),
                            next_onset_tick: next_onset,
                        };
                        pinned_preserved_count += 1;
                        output_notes.push(*note);
                        group_output_count += 1;
                        records.push(rec);
                    } else {
                        let rec = NoteEditRecord {
                            note_id: note.note_id,
                            group_key,
                            original_start_tick: note.start_tick,
                            original_duration_ticks: note.duration_ticks,
                            new_start_tick: note.start_tick,
                            new_duration_ticks: 0,
                            delta_ticks: compute_delta(note.duration_ticks, 0),
                            action: TrimActionKind::DuplicateAttackResolved,
                            target_gap_ticks: compute_target_gap_ticks(
                                note.duration_ticks,
                                config.gap_mode,
                            )?,
                            resulting_gap_ticks: None,
                            next_onset_tick: next_onset,
                        };
                        duplicate_attack_count += 1;
                        dropped_count += 1;
                        dropped_note_ids.insert(note.note_id);
                        records.push(rec);
                    }
                }
            } else {
                for note in slice {
                    let (maybe_note, rec) =
                        build_record_for_single_note(note, group_key, next_onset, config)?;
                    record_stats(
                        &rec,
                        &mut extended_count,
                        &mut overlap_trimmed_count,
                        &mut force_gap_trimmed_count,
                        &mut preserved_count,
                        &mut clamped_min_count,
                        &mut dropped_count,
                        &mut duplicate_attack_count,
                        &mut pinned_preserved_count,
                        &mut max_overlap_removed_ticks,
                        &mut max_extension_added_ticks,
                    );
                    if let Some(updated) = maybe_note {
                        output_notes.push(updated);
                        group_output_count += 1;
                    } else {
                        dropped_note_ids.insert(note.note_id);
                    }
                    records.push(rec);
                }
            }

            cursor = slice_end;
        }

        per_group_counts.insert(group_key, group_output_count);
    }

    output_notes.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
    records.sort_by(|a, b| {
        a.original_start_tick
            .cmp(&b.original_start_tick)
            .then_with(|| a.note_id.cmp(&b.note_id))
    });

    let audit_gap = match config.gap_mode {
        GapAlignmentMode::FixedTicks(t) => t,
        GapAlignmentMode::RatioOfSourceDurationPermille { .. }
        | GapAlignmentMode::GridQuantizedGap { .. } => 0,
    };
    let audit = audit_group_overlaps(&output_notes, config.scope, audit_gap)?;
    let fingerprint_fnv64 = compute_plan_fingerprint(&output_notes);

    let summary = LegatoTrimSummary {
        total_input_notes: input.len(),
        total_output_notes: output_notes.len(),
        group_count,
        extended_count,
        overlap_trimmed_count,
        force_gap_trimmed_count,
        preserved_count,
        clamped_min_count,
        dropped_count,
        duplicate_attack_count,
        pinned_preserved_count,
        max_overlap_removed_ticks,
        max_extension_added_ticks,
        remaining_overlap_count: audit.overlap_count,
        remaining_gap_violation_count: audit.gap_violation_count,
        fingerprint_fnv64,
    };

    Ok(LegatoTrimPlan {
        notes: output_notes,
        dropped_note_ids,
        records,
        per_group_counts,
        summary,
    })
}

#[allow(clippy::too_many_arguments)]
fn record_stats(
    rec: &NoteEditRecord,
    extended_count: &mut usize,
    overlap_trimmed_count: &mut usize,
    force_gap_trimmed_count: &mut usize,
    preserved_count: &mut usize,
    clamped_min_count: &mut usize,
    dropped_count: &mut usize,
    duplicate_attack_count: &mut usize,
    pinned_preserved_count: &mut usize,
    max_overlap_removed_ticks: &mut u64,
    max_extension_added_ticks: &mut u64,
) {
    match rec.action {
        TrimActionKind::LegatoExtend => {
            *extended_count += 1;
            if rec.delta_ticks > 0 {
                let ext = rec.delta_ticks as u64;
                if ext > *max_extension_added_ticks {
                    *max_extension_added_ticks = ext;
                }
            }
        }
        TrimActionKind::OverlapTrim => {
            *overlap_trimmed_count += 1;
            if rec.delta_ticks < 0 {
                let removed = rec.delta_ticks.unsigned_abs();
                if removed > *max_overlap_removed_ticks {
                    *max_overlap_removed_ticks = removed;
                }
            }
        }
        TrimActionKind::ForceGapTrim => {
            *force_gap_trimmed_count += 1;
            if rec.delta_ticks < 0 {
                let removed = rec.delta_ticks.unsigned_abs();
                if removed > *max_overlap_removed_ticks {
                    *max_overlap_removed_ticks = removed;
                }
            }
        }
        TrimActionKind::Preserved => {
            *preserved_count += 1;
        }
        TrimActionKind::ClampedToMinDuration => {
            *clamped_min_count += 1;
            if rec.delta_ticks < 0 {
                let removed = rec.delta_ticks.unsigned_abs();
                if removed > *max_overlap_removed_ticks {
                    *max_overlap_removed_ticks = removed;
                }
            }
        }
        TrimActionKind::DroppedTooShort => {
            *dropped_count += 1;
        }
        TrimActionKind::DuplicateAttackResolved => {
            *duplicate_attack_count += 1;
            *dropped_count += 1;
        }
        TrimActionKind::PinnedPreserved => {
            *pinned_preserved_count += 1;
        }
    }
}

pub fn apply_legato_overlap_trim(
    input: &[LegatoNote],
    config: &LegatoForceGapConfig,
) -> Result<Vec<LegatoNote>, LegatoTrimError> {
    Ok(plan_legato_overlap_trim(input, config)?.notes)
}

pub fn verify_idempotence(
    input: &[LegatoNote],
    config: &LegatoForceGapConfig,
) -> Result<bool, LegatoTrimError> {
    let first = plan_legato_overlap_trim(input, config)?;
    if first.notes.is_empty() && config.require_non_empty {
        return Ok(true);
    }
    let second = plan_legato_overlap_trim(&first.notes, config)?;
    Ok(first.summary.fingerprint_fnv64 == second.summary.fingerprint_fnv64)
}

#[cfg(test)]
mod tests;
