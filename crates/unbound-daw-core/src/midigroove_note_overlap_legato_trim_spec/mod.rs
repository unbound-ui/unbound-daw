use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const DEFAULT_MIN_GATE_TICKS: u64 = 15;
const DEFAULT_MAX_LEGATO_GAP_TICKS: u64 = 960;
const DEFAULT_MAX_TIMELINE_TICKS: u64 = 38_400_000;
const DEFAULT_MAX_NOTES: usize = 65_536;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapPolicy {
    TrimEarlier,
    KeepEarlierTrimLaterStart,
    RejectOverlap,
    KeepLongest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LegatoMode {
    Disabled,
    SamePitch,
    SameChannelMonophonic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShortNoteAction {
    Drop,
    ClampToMinGate,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropReason {
    ZeroDuration,
    BelowMinGate,
    TrimmedBelowMinGate,
    ClampedCollision,
    OverlapDominated,
    ExceedsTimelineBound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyNoteList,
    InvalidPpq {
        ppq: u32,
    },
    InvalidMinGate {
        min_gate_ticks: u64,
        ppq: u32,
    },
    InvalidLegatoMargin {
        margin_ticks: u64,
        max_timeline_ticks: u64,
    },
    InvalidTimelineBound {
        max_timeline_ticks: u64,
    },
    InvalidMaxNotes {
        max_notes: usize,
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
    DuplicateNoteId {
        note_id: u64,
    },
    ZeroDurationNote {
        note_id: u64,
    },
    DurationOverflow {
        note_id: u64,
        start_tick: u64,
        duration_ticks: u64,
    },
    NoteExceedsTimeline {
        note_id: u64,
        end_tick: u64,
        max_timeline_ticks: u64,
    },
    SamePitchOverlapConflict {
        earlier_id: u64,
        later_id: u64,
        channel: u8,
        pitch: u8,
        overlap_ticks: u64,
    },
    BelowMinGateRejected {
        note_id: u64,
        duration_ticks: u64,
        min_gate_ticks: u64,
    },
    TooManyNotes {
        count: usize,
        max_count: usize,
    },
    PostconditionViolation {
        detail: String,
    },
}

impl SpecError {
    pub fn message_zh(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteList => write!(f, "音符列表为空，无法执行裁切与连奏校验"),
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "无效的每拍刻数：{ppq}，合法范围为 {MIN_PPQ} 至 {MAX_PPQ}"
                )
            }
            Self::InvalidMinGate {
                min_gate_ticks,
                ppq,
            } => write!(
                f,
                "无效的最小门限刻数：{min_gate_ticks}，必须大于 0 且不超过每拍刻数 {ppq}"
            ),
            Self::InvalidLegatoMargin {
                margin_ticks,
                max_timeline_ticks,
            } => write!(
                f,
                "无效的连奏安全间隙刻数：{margin_ticks}，不得超过时间线上限 {max_timeline_ticks}"
            ),
            Self::InvalidTimelineBound { max_timeline_ticks } => {
                write!(f, "无效的时间线上限刻数：{max_timeline_ticks}，必须大于 0")
            }
            Self::InvalidMaxNotes { max_notes } => {
                write!(f, "无效的音符数量上限：{max_notes}，必须大于 0")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 的通道号无效：{channel}，合法范围为 0 至 {MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 的音高值无效：{pitch}，合法范围为 0 至 {MAX_MIDI_PITCH}"
                )
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度值无效：{velocity}，合法范围为 1 至 {MAX_MIDI_VELOCITY}"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符编号：{note_id}")
            }
            Self::ZeroDurationNote { note_id } => {
                write!(f, "音符 {note_id} 的时值为 0 刻，不允许输入零时值音符")
            }
            Self::DurationOverflow {
                note_id,
                start_tick,
                duration_ticks,
            } => write!(
                f,
                "音符 {note_id} 的结束刻数发生整数溢出：起点 {start_tick}，时值 {duration_ticks}"
            ),
            Self::NoteExceedsTimeline {
                note_id,
                end_tick,
                max_timeline_ticks,
            } => write!(
                f,
                "音符 {note_id} 的结束刻数 {end_tick} 超出时间线上限 {max_timeline_ticks}"
            ),
            Self::SamePitchOverlapConflict {
                earlier_id,
                later_id,
                channel,
                pitch,
                overlap_ticks,
            } => write!(
                f,
                "通道 {channel} 音高 {pitch} 存在同音高重叠冲突：前音 {earlier_id} 与后音 {later_id} 重叠 {overlap_ticks} 刻"
            ),
            Self::BelowMinGateRejected {
                note_id,
                duration_ticks,
                min_gate_ticks,
            } => write!(
                f,
                "音符 {note_id} 的时值 {duration_ticks} 刻低于最小门限 {min_gate_ticks} 刻，已按策略拒绝"
            ),
            Self::TooManyNotes { count, max_count } => {
                write!(f, "音符数量 {count} 超出配置上限 {max_count}")
            }
            Self::PostconditionViolation { detail } => {
                write!(f, "后置不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl MidiNote {
    pub fn end_tick(&self) -> Result<u64, SpecError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(SpecError::DurationOverflow {
                note_id: self.id,
                start_tick: self.start_tick,
                duration_ticks: self.duration_ticks,
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimLegatoConfig {
    pub ppq: u32,
    pub min_gate_ticks: u64,
    pub legato_margin_ticks: u64,
    pub max_legato_gap_ticks: u64,
    pub max_timeline_ticks: u64,
    pub max_notes: usize,
    pub overlap_policy: OverlapPolicy,
    pub legato_mode: LegatoMode,
    pub short_note_action: ShortNoteAction,
    pub reject_zero_duration_input: bool,
}

impl Default for TrimLegatoConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            min_gate_ticks: DEFAULT_MIN_GATE_TICKS,
            legato_margin_ticks: 0,
            max_legato_gap_ticks: DEFAULT_MAX_LEGATO_GAP_TICKS,
            max_timeline_ticks: DEFAULT_MAX_TIMELINE_TICKS,
            max_notes: DEFAULT_MAX_NOTES,
            overlap_policy: OverlapPolicy::TrimEarlier,
            legato_mode: LegatoMode::Disabled,
            short_note_action: ShortNoteAction::Drop,
            reject_zero_duration_input: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedNoteRecord {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub reason: DropReason,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PitchStats {
    pub input_count: usize,
    pub output_count: usize,
    pub trimmed_count: usize,
    pub extended_count: usize,
    pub clamped_count: usize,
    pub dropped_count: usize,
    pub total_overlap_removed_ticks: u64,
    pub total_legato_added_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessingReport {
    pub notes: Vec<MidiNote>,
    pub dropped: Vec<DroppedNoteRecord>,
    pub trimmed_note_ids: BTreeSet<u64>,
    pub extended_note_ids: BTreeSet<u64>,
    pub clamped_note_ids: BTreeSet<u64>,
    pub stats_by_channel_pitch: BTreeMap<(u8, u8), PitchStats>,
    pub total_overlap_removed_ticks: u64,
    pub total_legato_added_ticks: u64,
    pub fingerprint_fnv1a64: u64,
}

pub fn validate_config(config: &TrimLegatoConfig) -> Result<(), SpecError> {
    if config.ppq < MIN_PPQ || config.ppq > MAX_PPQ {
        return Err(SpecError::InvalidPpq { ppq: config.ppq });
    }
    if config.max_timeline_ticks == 0 {
        return Err(SpecError::InvalidTimelineBound {
            max_timeline_ticks: config.max_timeline_ticks,
        });
    }
    if config.max_notes == 0 {
        return Err(SpecError::InvalidMaxNotes {
            max_notes: config.max_notes,
        });
    }
    if config.min_gate_ticks == 0 || config.min_gate_ticks > u64::from(config.ppq) {
        return Err(SpecError::InvalidMinGate {
            min_gate_ticks: config.min_gate_ticks,
            ppq: config.ppq,
        });
    }
    if config.legato_margin_ticks > config.max_timeline_ticks {
        return Err(SpecError::InvalidLegatoMargin {
            margin_ticks: config.legato_margin_ticks,
            max_timeline_ticks: config.max_timeline_ticks,
        });
    }
    Ok(())
}

pub fn validate_notes(notes: &[MidiNote], config: &TrimLegatoConfig) -> Result<(), SpecError> {
    validate_config(config)?;
    if notes.is_empty() {
        return Err(SpecError::EmptyNoteList);
    }
    if notes.len() > config.max_notes {
        return Err(SpecError::TooManyNotes {
            count: notes.len(),
            max_count: config.max_notes,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(SpecError::InvalidChannel {
                note_id: note.id,
                channel: note.channel,
            });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(SpecError::InvalidPitch {
                note_id: note.id,
                pitch: note.pitch,
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(SpecError::InvalidVelocity {
                note_id: note.id,
                velocity: note.velocity,
            });
        }
        if !seen_ids.insert(note.id) {
            return Err(SpecError::DuplicateNoteId { note_id: note.id });
        }
        if config.reject_zero_duration_input && note.duration_ticks == 0 {
            return Err(SpecError::ZeroDurationNote { note_id: note.id });
        }
        let end_tick = note.end_tick()?;
        if end_tick > config.max_timeline_ticks {
            return Err(SpecError::NoteExceedsTimeline {
                note_id: note.id,
                end_tick,
                max_timeline_ticks: config.max_timeline_ticks,
            });
        }
    }
    Ok(())
}

pub fn compute_overlap_ticks(earlier: &MidiNote, later: &MidiNote) -> Result<u64, SpecError> {
    if earlier.channel != later.channel || earlier.pitch != later.pitch {
        return Ok(0);
    }
    let earlier_end = earlier.end_tick()?;
    let later_end = later.end_tick()?;
    let max_start = earlier.start_tick.max(later.start_tick);
    let min_end = earlier_end.min(later_end);
    if min_end > max_start {
        Ok(min_end - max_start)
    } else {
        Ok(0)
    }
}

fn fnv1a_feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_fingerprint(notes: &[MidiNote], dropped: &[DroppedNoteRecord]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, notes.len() as u64);
    for note in notes {
        fnv1a_feed_u64(&mut hash, note.id);
        fnv1a_feed_u64(&mut hash, u64::from(note.channel));
        fnv1a_feed_u64(&mut hash, u64::from(note.pitch));
        fnv1a_feed_u64(&mut hash, u64::from(note.velocity));
        fnv1a_feed_u64(&mut hash, note.start_tick);
        fnv1a_feed_u64(&mut hash, note.duration_ticks);
    }
    fnv1a_feed_u64(&mut hash, dropped.len() as u64);
    for rec in dropped {
        fnv1a_feed_u64(&mut hash, rec.note_id);
        fnv1a_feed_u64(&mut hash, rec.reason as u64);
    }
    hash
}

fn record_drop(
    dropped: &mut Vec<DroppedNoteRecord>,
    stats: &mut BTreeMap<(u8, u8), PitchStats>,
    note: &MidiNote,
    reason: DropReason,
) {
    dropped.push(DroppedNoteRecord {
        note_id: note.id,
        channel: note.channel,
        pitch: note.pitch,
        original_start_tick: note.start_tick,
        original_duration_ticks: note.duration_ticks,
        reason,
    });
    let entry = stats.entry((note.channel, note.pitch)).or_default();
    entry.dropped_count = entry.dropped_count.saturating_add(1);
}

fn apply_short_note_gate(
    note: &mut MidiNote,
    next_start_limit: Option<u64>,
    config: &TrimLegatoConfig,
    is_post_trim: bool,
    dropped: &mut Vec<DroppedNoteRecord>,
    clamped_ids: &mut BTreeSet<u64>,
    stats: &mut BTreeMap<(u8, u8), PitchStats>,
) -> Result<bool, SpecError> {
    if note.duration_ticks >= config.min_gate_ticks {
        return Ok(true);
    }
    let reason = if note.duration_ticks == 0 && !is_post_trim {
        DropReason::ZeroDuration
    } else if is_post_trim {
        DropReason::TrimmedBelowMinGate
    } else {
        DropReason::BelowMinGate
    };
    match config.short_note_action {
        ShortNoteAction::Drop => {
            record_drop(dropped, stats, note, reason);
            Ok(false)
        }
        ShortNoteAction::Reject => Err(SpecError::BelowMinGateRejected {
            note_id: note.id,
            duration_ticks: note.duration_ticks,
            min_gate_ticks: config.min_gate_ticks,
        }),
        ShortNoteAction::ClampToMinGate => {
            let new_end = note.start_tick.checked_add(config.min_gate_ticks).ok_or(
                SpecError::DurationOverflow {
                    note_id: note.id,
                    start_tick: note.start_tick,
                    duration_ticks: config.min_gate_ticks,
                },
            )?;
            if new_end > config.max_timeline_ticks {
                record_drop(dropped, stats, note, DropReason::ExceedsTimelineBound);
                return Ok(false);
            }
            if let Some(limit) = next_start_limit
                && new_end > limit
            {
                record_drop(dropped, stats, note, DropReason::ClampedCollision);
                return Ok(false);
            }
            note.duration_ticks = config.min_gate_ticks;
            clamped_ids.insert(note.id);
            let entry = stats.entry((note.channel, note.pitch)).or_default();
            entry.clamped_count = entry.clamped_count.saturating_add(1);
            Ok(true)
        }
    }
}

fn resolve_same_pitch_group(
    group: Vec<MidiNote>,
    config: &TrimLegatoConfig,
    dropped: &mut Vec<DroppedNoteRecord>,
    trimmed_ids: &mut BTreeSet<u64>,
    clamped_ids: &mut BTreeSet<u64>,
    stats: &mut BTreeMap<(u8, u8), PitchStats>,
    total_overlap_removed: &mut u64,
) -> Result<Vec<MidiNote>, SpecError> {
    let mut sorted = group;
    sorted.sort_by_key(|n| (n.start_tick, n.id));
    let mut active: Vec<MidiNote> = Vec::with_capacity(sorted.len());

    for mut current in sorted {
        if current.duration_ticks == 0 {
            record_drop(dropped, stats, &current, DropReason::ZeroDuration);
            continue;
        }
        if current.duration_ticks < config.min_gate_ticks {
            let keep = apply_short_note_gate(
                &mut current,
                None,
                config,
                false,
                dropped,
                clamped_ids,
                stats,
            )?;
            if !keep {
                continue;
            }
        }

        match config.overlap_policy {
            OverlapPolicy::RejectOverlap => {
                if let Some(prev) = active.last() {
                    let overlap = compute_overlap_ticks(prev, &current)?;
                    if overlap > 0 {
                        return Err(SpecError::SamePitchOverlapConflict {
                            earlier_id: prev.id,
                            later_id: current.id,
                            channel: current.channel,
                            pitch: current.pitch,
                            overlap_ticks: overlap,
                        });
                    }
                }
                active.push(current);
            }
            OverlapPolicy::TrimEarlier => {
                let mut surviving_prev: Vec<MidiNote> = Vec::new();
                while let Some(mut prev) = active.pop() {
                    let overlap = compute_overlap_ticks(&prev, &current)?;
                    if overlap == 0 {
                        surviving_prev.push(prev);
                        break;
                    }
                    let new_dur = current.start_tick.saturating_sub(prev.start_tick);
                    let removed = prev.duration_ticks.saturating_sub(new_dur);
                    *total_overlap_removed = total_overlap_removed.saturating_add(removed);
                    let entry = stats.entry((prev.channel, prev.pitch)).or_default();
                    entry.total_overlap_removed_ticks =
                        entry.total_overlap_removed_ticks.saturating_add(removed);
                    prev.duration_ticks = new_dur;
                    trimmed_ids.insert(prev.id);
                    entry.trimmed_count = entry.trimmed_count.saturating_add(1);
                    let keep = apply_short_note_gate(
                        &mut prev,
                        Some(current.start_tick),
                        config,
                        true,
                        dropped,
                        clamped_ids,
                        stats,
                    )?;
                    if keep {
                        surviving_prev.push(prev);
                    }
                }
                surviving_prev.reverse();
                active.extend(surviving_prev);
                active.push(current);
            }
            OverlapPolicy::KeepEarlierTrimLaterStart => {
                let mut drop_current = false;
                if let Some(prev) = active.last() {
                    let prev_end = prev.end_tick()?;
                    let overlap = compute_overlap_ticks(prev, &current)?;
                    if overlap > 0 {
                        let current_end = current.end_tick()?;
                        if current_end <= prev_end {
                            *total_overlap_removed =
                                total_overlap_removed.saturating_add(current.duration_ticks);
                            let entry = stats.entry((current.channel, current.pitch)).or_default();
                            entry.total_overlap_removed_ticks = entry
                                .total_overlap_removed_ticks
                                .saturating_add(current.duration_ticks);
                            record_drop(dropped, stats, &current, DropReason::OverlapDominated);
                            drop_current = true;
                        } else {
                            let new_dur = current_end - prev_end;
                            let removed = current.duration_ticks.saturating_sub(new_dur);
                            *total_overlap_removed = total_overlap_removed.saturating_add(removed);
                            let entry = stats.entry((current.channel, current.pitch)).or_default();
                            entry.total_overlap_removed_ticks =
                                entry.total_overlap_removed_ticks.saturating_add(removed);
                            entry.trimmed_count = entry.trimmed_count.saturating_add(1);
                            current.start_tick = prev_end;
                            current.duration_ticks = new_dur;
                            trimmed_ids.insert(current.id);
                            let keep = apply_short_note_gate(
                                &mut current,
                                None,
                                config,
                                true,
                                dropped,
                                clamped_ids,
                                stats,
                            )?;
                            if !keep {
                                drop_current = true;
                            }
                        }
                    }
                }
                if !drop_current {
                    active.push(current);
                }
            }
            OverlapPolicy::KeepLongest => {
                let mut discard_current = false;
                let mut kept_after_pop: Vec<MidiNote> = Vec::new();
                while let Some(prev) = active.pop() {
                    let overlap = compute_overlap_ticks(&prev, &current)?;
                    if overlap == 0 {
                        kept_after_pop.push(prev);
                        break;
                    }
                    let prev_wins = prev.duration_ticks > current.duration_ticks
                        || (prev.duration_ticks == current.duration_ticks
                            && (prev.start_tick, prev.id) < (current.start_tick, current.id));
                    if prev_wins {
                        *total_overlap_removed = total_overlap_removed.saturating_add(overlap);
                        let entry = stats.entry((current.channel, current.pitch)).or_default();
                        entry.total_overlap_removed_ticks =
                            entry.total_overlap_removed_ticks.saturating_add(overlap);
                        record_drop(dropped, stats, &current, DropReason::OverlapDominated);
                        kept_after_pop.push(prev);
                        discard_current = true;
                        break;
                    } else {
                        *total_overlap_removed = total_overlap_removed.saturating_add(overlap);
                        let entry = stats.entry((prev.channel, prev.pitch)).or_default();
                        entry.total_overlap_removed_ticks =
                            entry.total_overlap_removed_ticks.saturating_add(overlap);
                        record_drop(dropped, stats, &prev, DropReason::OverlapDominated);
                    }
                }
                kept_after_pop.reverse();
                active.extend(kept_after_pop);
                if !discard_current {
                    active.push(current);
                }
            }
        }
    }

    Ok(active)
}

fn apply_legato_extension(
    notes: &mut [MidiNote],
    config: &TrimLegatoConfig,
    extended_ids: &mut BTreeSet<u64>,
    stats: &mut BTreeMap<(u8, u8), PitchStats>,
    total_legato_added: &mut u64,
) -> Result<(), SpecError> {
    if config.legato_mode == LegatoMode::Disabled || notes.len() < 2 {
        return Ok(());
    }
    match config.legato_mode {
        LegatoMode::Disabled => Ok(()),
        LegatoMode::SamePitch => {
            notes.sort_by_key(|n| (n.channel, n.pitch, n.start_tick, n.id));
            for i in 0..(notes.len() - 1) {
                let next_channel = notes[i + 1].channel;
                let next_pitch = notes[i + 1].pitch;
                let next_start = notes[i + 1].start_tick;
                if notes[i].channel != next_channel || notes[i].pitch != next_pitch {
                    continue;
                }
                extend_single_note(
                    &mut notes[i],
                    next_start,
                    config,
                    extended_ids,
                    stats,
                    total_legato_added,
                )?;
            }
            Ok(())
        }
        LegatoMode::SameChannelMonophonic => {
            notes.sort_by_key(|n| (n.channel, n.start_tick, n.pitch, n.id));
            for i in 0..(notes.len() - 1) {
                let next_channel = notes[i + 1].channel;
                let next_start = notes[i + 1].start_tick;
                if notes[i].channel != next_channel {
                    continue;
                }
                extend_single_note(
                    &mut notes[i],
                    next_start,
                    config,
                    extended_ids,
                    stats,
                    total_legato_added,
                )?;
            }
            Ok(())
        }
    }
}

fn extend_single_note(
    note: &mut MidiNote,
    next_start: u64,
    config: &TrimLegatoConfig,
    extended_ids: &mut BTreeSet<u64>,
    stats: &mut BTreeMap<(u8, u8), PitchStats>,
    total_legato_added: &mut u64,
) -> Result<(), SpecError> {
    let target_end = next_start.saturating_sub(config.legato_margin_ticks);
    let current_end = note.end_tick()?;
    if target_end <= current_end {
        return Ok(());
    }
    let gap = target_end - current_end;
    if config.max_legato_gap_ticks > 0 && gap > config.max_legato_gap_ticks {
        return Ok(());
    }
    let capped_end = target_end.min(config.max_timeline_ticks);
    if capped_end <= current_end {
        return Ok(());
    }
    let added = capped_end - current_end;
    note.duration_ticks =
        note.duration_ticks
            .checked_add(added)
            .ok_or(SpecError::DurationOverflow {
                note_id: note.id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
            })?;
    extended_ids.insert(note.id);
    *total_legato_added = total_legato_added.saturating_add(added);
    let entry = stats.entry((note.channel, note.pitch)).or_default();
    entry.extended_count = entry.extended_count.saturating_add(1);
    entry.total_legato_added_ticks = entry.total_legato_added_ticks.saturating_add(added);
    Ok(())
}

pub fn process_notes(
    notes: &[MidiNote],
    config: &TrimLegatoConfig,
) -> Result<ProcessingReport, SpecError> {
    validate_notes(notes, config)?;

    let mut groups: BTreeMap<(u8, u8), Vec<MidiNote>> = BTreeMap::new();
    let mut stats: BTreeMap<(u8, u8), PitchStats> = BTreeMap::new();
    for note in notes {
        groups
            .entry((note.channel, note.pitch))
            .or_default()
            .push(*note);
        let entry = stats.entry((note.channel, note.pitch)).or_default();
        entry.input_count = entry.input_count.saturating_add(1);
    }

    let mut dropped: Vec<DroppedNoteRecord> = Vec::new();
    let mut trimmed_ids: BTreeSet<u64> = BTreeSet::new();
    let mut extended_ids: BTreeSet<u64> = BTreeSet::new();
    let mut clamped_ids: BTreeSet<u64> = BTreeSet::new();
    let mut total_overlap_removed: u64 = 0;
    let mut total_legato_added: u64 = 0;
    let mut output_notes: Vec<MidiNote> = Vec::with_capacity(notes.len());

    for (_key, group) in groups {
        let resolved = resolve_same_pitch_group(
            group,
            config,
            &mut dropped,
            &mut trimmed_ids,
            &mut clamped_ids,
            &mut stats,
            &mut total_overlap_removed,
        )?;
        output_notes.extend(resolved);
    }

    apply_legato_extension(
        &mut output_notes,
        config,
        &mut extended_ids,
        &mut stats,
        &mut total_legato_added,
    )?;

    output_notes.sort_by_key(|n| (n.channel, n.pitch, n.start_tick, n.id));
    dropped.sort_by_key(|d| (d.channel, d.pitch, d.original_start_tick, d.note_id));

    for note in &output_notes {
        let entry = stats.entry((note.channel, note.pitch)).or_default();
        entry.output_count = entry.output_count.saturating_add(1);
    }

    let fingerprint_fnv1a64 = compute_fingerprint(&output_notes, &dropped);
    let report = ProcessingReport {
        notes: output_notes,
        dropped,
        trimmed_note_ids: trimmed_ids,
        extended_note_ids: extended_ids,
        clamped_note_ids: clamped_ids,
        stats_by_channel_pitch: stats,
        total_overlap_removed_ticks: total_overlap_removed,
        total_legato_added_ticks: total_legato_added,
        fingerprint_fnv1a64,
    };
    verify_postconditions(&report, config)?;
    Ok(report)
}

pub fn verify_postconditions(
    report: &ProcessingReport,
    config: &TrimLegatoConfig,
) -> Result<(), SpecError> {
    validate_config(config)?;
    let mut seen_ids = BTreeSet::new();
    let mut prev_note: Option<MidiNote> = None;

    for note in &report.notes {
        if note.channel > MAX_MIDI_CHANNEL || note.pitch > MAX_MIDI_PITCH {
            return Err(SpecError::PostconditionViolation {
                detail: format!("音符 {} 的通道或音高越界", note.id),
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(SpecError::PostconditionViolation {
                detail: format!("音符 {} 的力度越界", note.id),
            });
        }
        if note.duration_ticks < config.min_gate_ticks {
            return Err(SpecError::PostconditionViolation {
                detail: format!(
                    "音符 {} 的时值 {} 低于最小门限 {}",
                    note.id, note.duration_ticks, config.min_gate_ticks
                ),
            });
        }
        let end_tick = note.end_tick()?;
        if end_tick > config.max_timeline_ticks {
            return Err(SpecError::PostconditionViolation {
                detail: format!("音符 {} 的结束刻数 {end_tick} 越界", note.id),
            });
        }
        if !seen_ids.insert(note.id) {
            return Err(SpecError::PostconditionViolation {
                detail: format!("输出中存在重复音符编号 {}", note.id),
            });
        }
        if let Some(prev) = prev_note {
            let prev_key = (prev.channel, prev.pitch, prev.start_tick, prev.id);
            let cur_key = (note.channel, note.pitch, note.start_tick, note.id);
            if cur_key < prev_key {
                return Err(SpecError::PostconditionViolation {
                    detail: format!(
                        "输出序列未按确定性顺序排列：音符 {} 与 {}",
                        prev.id, note.id
                    ),
                });
            }
            if prev.channel == note.channel && prev.pitch == note.pitch {
                let overlap = compute_overlap_ticks(&prev, note)?;
                if overlap > 0 {
                    return Err(SpecError::PostconditionViolation {
                        detail: format!(
                            "输出中仍残留同音高重叠：音符 {} 与 {} 重叠 {overlap} 刻",
                            prev.id, note.id
                        ),
                    });
                }
            }
        }
        prev_note = Some(*note);
    }

    for rec in &report.dropped {
        if !seen_ids.insert(rec.note_id) {
            return Err(SpecError::PostconditionViolation {
                detail: format!("输出与丢弃记录存在重复音符编号 {}", rec.note_id),
            });
        }
    }

    let expected_fp = compute_fingerprint(&report.notes, &report.dropped);
    if report.fingerprint_fnv1a64 != expected_fp {
        return Err(SpecError::PostconditionViolation {
            detail: "报告指纹与重新计算的确定性指纹不一致".to_string(),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests;
