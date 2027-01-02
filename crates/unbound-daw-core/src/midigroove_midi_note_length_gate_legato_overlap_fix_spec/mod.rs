use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u32 = 960;
const MIN_GATE_BPS: u32 = 500;
const MAX_GATE_BPS: u32 = 20_000;
const DEFAULT_GATE_BPS: u32 = 10_000;
const MAX_NOTE_DURATION_TICKS: u64 = 960 * 64;
const MAX_LEGATO_GAP_TICKS: u64 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_NOTE_BATCH_COUNT: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteLengthSpecError {
    EmptyBatch,
    BatchTooLarge {
        count: usize,
        limit: usize,
    },
    InvalidPpq {
        actual: u32,
        expected: u32,
    },
    InvalidGateBps {
        gate_bps: u32,
        min_bps: u32,
        max_bps: u32,
    },
    InvalidMinDuration {
        min_ticks: u64,
    },
    InvalidMaxDuration {
        max_ticks: u64,
        min_ticks: u64,
    },
    NoteDurationZero {
        note_id: u64,
    },
    NoteDurationOutOfRange {
        note_id: u64,
        duration_ticks: u64,
        limit: u64,
    },
    InvalidMidiChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidMidiPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidMidiVelocity {
        note_id: u64,
        velocity: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    LegatoGapOutOfRange {
        gap_ticks: u64,
        limit: u64,
    },
    InvalidTickBounds {
        start_tick: u64,
        end_tick: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    OverlapTooShortToTruncate {
        earlier_id: u64,
        later_id: u64,
        min_ticks: u64,
    },
}

impl fmt::Display for NoteLengthSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBatch => write!(f, "音符批处理输入为空"),
            Self::BatchTooLarge { count, limit } => {
                write!(f, "音符数量 {count} 超出上限 {limit}")
            }
            Self::InvalidPpq { actual, expected } => {
                write!(f, "无效的 PPQ 基准 {actual}，必须等于 {expected}")
            }
            Self::InvalidGateBps {
                gate_bps,
                min_bps,
                max_bps,
            } => {
                write!(
                    f,
                    "门限百分比万分比 {gate_bps} 超出允许范围 [{min_bps}, {max_bps}]"
                )
            }
            Self::InvalidMinDuration { min_ticks } => {
                write!(f, "最小时值 {min_ticks} tick 无效，必须大于 0")
            }
            Self::InvalidMaxDuration {
                max_ticks,
                min_ticks,
            } => {
                write!(f, "最大时值 {max_ticks} tick 小于最小时值 {min_ticks} tick")
            }
            Self::NoteDurationZero { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0")
            }
            Self::NoteDurationOutOfRange {
                note_id,
                duration_ticks,
                limit,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的时值 {duration_ticks} tick 超出上限 {limit}"
                )
            }
            Self::InvalidMidiChannel { note_id, channel } => {
                write!(f, "音符 {note_id} 的通道 {channel} 超出范围 0..=15")
            }
            Self::InvalidMidiPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 的音高 {pitch} 超出范围 0..=127")
            }
            Self::InvalidMidiVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 的力度 {velocity} 超出范围 0..=127")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识 {note_id}")
            }
            Self::LegatoGapOutOfRange { gap_ticks, limit } => {
                write!(f, "连奏间隙 {gap_ticks} tick 超出上限 {limit}")
            }
            Self::InvalidTickBounds {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间范围非法：起点 {start_tick} 大于或等于终点 {end_tick}"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数运算溢出：{context}")
            }
            Self::OverlapTooShortToTruncate {
                earlier_id,
                later_id,
                min_ticks,
            } => {
                write!(
                    f,
                    "重叠音符 {earlier_id} 与 {later_id} 之间空间不足以保留最小时值 {min_ticks} tick"
                )
            }
        }
    }
}

impl Error for NoteLengthSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn end_tick(&self) -> Result<u64, NoteLengthSpecError> {
        self.start_tick.checked_add(self.duration_ticks).ok_or(
            NoteLengthSpecError::ArithmeticOverflow {
                context: "计算音符结束 tick",
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateRuleConfig {
    pub gate_bps: u32,
    pub min_duration_ticks: u64,
    pub max_duration_ticks: u64,
    pub clamp_to_grid_step: bool,
    pub grid_step_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegatoMode {
    Off,
    ExtendToNextSamePitch,
    ExtendToNextAnyPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoPolicyConfig {
    pub mode: LegatoMode,
    pub gap_ticks: u64,
    pub respect_channel: bool,
    pub max_extension_ticks: u64,
    pub shorten_if_longer: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapFixPolicy {
    TruncateEarlier,
    DropEarlierIfCollapsed,
    KeepHigherVelocity,
    MergeSamePitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteLengthPipelineConfig {
    pub ppq: u32,
    pub gate: GateRuleConfig,
    pub legato: LegatoPolicyConfig,
    pub overlap: OverlapFixPolicy,
    pub min_gap_ticks: u64,
    pub min_duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustmentKind {
    GateScaled,
    GateClampedMin,
    GateClampedMax,
    LegatoExtended,
    LegatoShortened,
    OverlapTruncated,
    OverlapDropped,
    OverlapMerged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteAdjustmentRecord {
    pub note_id: u64,
    pub kind: AdjustmentKind,
    pub old_duration_ticks: u64,
    pub new_duration_ticks: u64,
    pub related_note_id: Option<u64>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLengthFixSummary {
    pub input_count: usize,
    pub output_count: usize,
    pub gate_adjusted_count: usize,
    pub legato_extended_count: usize,
    pub legato_shortened_count: usize,
    pub overlap_truncated_count: usize,
    pub overlap_dropped_count: usize,
    pub overlap_merged_count: usize,
    pub total_delta_ticks: i128,
    pub affected_pitches: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLengthFixReport {
    pub notes: Vec<MidiNoteEvent>,
    pub records: Vec<NoteAdjustmentRecord>,
    pub summary: NoteLengthFixSummary,
}

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn default_gate_config() -> GateRuleConfig {
    GateRuleConfig {
        gate_bps: DEFAULT_GATE_BPS,
        min_duration_ticks: 15,
        max_duration_ticks: MAX_NOTE_DURATION_TICKS,
        clamp_to_grid_step: false,
        grid_step_ticks: 240,
    }
}

pub fn default_legato_config() -> LegatoPolicyConfig {
    LegatoPolicyConfig {
        mode: LegatoMode::Off,
        gap_ticks: 0,
        respect_channel: true,
        max_extension_ticks: u64::from(CANONICAL_PPQ) * 4,
        shorten_if_longer: false,
    }
}

pub fn default_pipeline_config() -> NoteLengthPipelineConfig {
    NoteLengthPipelineConfig {
        ppq: CANONICAL_PPQ,
        gate: default_gate_config(),
        legato: default_legato_config(),
        overlap: OverlapFixPolicy::TruncateEarlier,
        min_gap_ticks: 0,
        min_duration_ticks: 1,
    }
}

pub fn validate_note_event(note: &MidiNoteEvent) -> Result<(), NoteLengthSpecError> {
    if note.channel > MAX_MIDI_CHANNEL {
        return Err(NoteLengthSpecError::InvalidMidiChannel {
            note_id: note.note_id,
            channel: note.channel,
        });
    }
    if note.pitch > MAX_MIDI_PITCH {
        return Err(NoteLengthSpecError::InvalidMidiPitch {
            note_id: note.note_id,
            pitch: note.pitch,
        });
    }
    if note.velocity > MAX_MIDI_VELOCITY {
        return Err(NoteLengthSpecError::InvalidMidiVelocity {
            note_id: note.note_id,
            velocity: note.velocity,
        });
    }
    if note.duration_ticks == 0 {
        return Err(NoteLengthSpecError::NoteDurationZero {
            note_id: note.note_id,
        });
    }
    if note.duration_ticks > MAX_NOTE_DURATION_TICKS {
        return Err(NoteLengthSpecError::NoteDurationOutOfRange {
            note_id: note.note_id,
            duration_ticks: note.duration_ticks,
            limit: MAX_NOTE_DURATION_TICKS,
        });
    }
    let _ = note.end_tick()?;
    Ok(())
}

pub fn validate_gate_config(cfg: &GateRuleConfig) -> Result<(), NoteLengthSpecError> {
    if cfg.gate_bps < MIN_GATE_BPS || cfg.gate_bps > MAX_GATE_BPS {
        return Err(NoteLengthSpecError::InvalidGateBps {
            gate_bps: cfg.gate_bps,
            min_bps: MIN_GATE_BPS,
            max_bps: MAX_GATE_BPS,
        });
    }
    if cfg.min_duration_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration {
            min_ticks: cfg.min_duration_ticks,
        });
    }
    if cfg.max_duration_ticks < cfg.min_duration_ticks {
        return Err(NoteLengthSpecError::InvalidMaxDuration {
            max_ticks: cfg.max_duration_ticks,
            min_ticks: cfg.min_duration_ticks,
        });
    }
    if cfg.clamp_to_grid_step && cfg.grid_step_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration { min_ticks: 0 });
    }
    Ok(())
}

pub fn validate_legato_config(cfg: &LegatoPolicyConfig) -> Result<(), NoteLengthSpecError> {
    if cfg.gap_ticks > MAX_LEGATO_GAP_TICKS {
        return Err(NoteLengthSpecError::LegatoGapOutOfRange {
            gap_ticks: cfg.gap_ticks,
            limit: MAX_LEGATO_GAP_TICKS,
        });
    }
    Ok(())
}

pub fn validate_pipeline_config(cfg: &NoteLengthPipelineConfig) -> Result<(), NoteLengthSpecError> {
    if cfg.ppq != CANONICAL_PPQ {
        return Err(NoteLengthSpecError::InvalidPpq {
            actual: cfg.ppq,
            expected: CANONICAL_PPQ,
        });
    }
    validate_gate_config(&cfg.gate)?;
    validate_legato_config(&cfg.legato)?;
    if cfg.min_duration_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration {
            min_ticks: cfg.min_duration_ticks,
        });
    }
    if cfg.min_gap_ticks > MAX_LEGATO_GAP_TICKS {
        return Err(NoteLengthSpecError::LegatoGapOutOfRange {
            gap_ticks: cfg.min_gap_ticks,
            limit: MAX_LEGATO_GAP_TICKS,
        });
    }
    Ok(())
}

pub fn validate_note_batch(notes: &[MidiNoteEvent]) -> Result<(), NoteLengthSpecError> {
    if notes.is_empty() {
        return Err(NoteLengthSpecError::EmptyBatch);
    }
    if notes.len() > MAX_NOTE_BATCH_COUNT {
        return Err(NoteLengthSpecError::BatchTooLarge {
            count: notes.len(),
            limit: MAX_NOTE_BATCH_COUNT,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        validate_note_event(note)?;
        if !seen_ids.insert(note.note_id) {
            return Err(NoteLengthSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

pub fn scale_duration_by_gate_bps(
    duration_ticks: u64,
    gate_bps: u32,
    min_ticks: u64,
    max_ticks: u64,
) -> Result<(u64, AdjustmentKind), NoteLengthSpecError> {
    if gate_bps < MIN_GATE_BPS || gate_bps > MAX_GATE_BPS {
        return Err(NoteLengthSpecError::InvalidGateBps {
            gate_bps,
            min_bps: MIN_GATE_BPS,
            max_bps: MAX_GATE_BPS,
        });
    }
    if min_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration { min_ticks });
    }
    if max_ticks < min_ticks {
        return Err(NoteLengthSpecError::InvalidMaxDuration {
            max_ticks,
            min_ticks,
        });
    }
    let numerator = u128::from(duration_ticks) * u128::from(gate_bps);
    let rounded = (numerator + 5_000) / 10_000;
    let raw = u64::try_from(rounded).map_err(|_| NoteLengthSpecError::ArithmeticOverflow {
        context: "门限缩放结果超出 u64",
    })?;
    if raw < min_ticks {
        Ok((min_ticks, AdjustmentKind::GateClampedMin))
    } else if raw > max_ticks {
        Ok((max_ticks, AdjustmentKind::GateClampedMax))
    } else {
        Ok((raw, AdjustmentKind::GateScaled))
    }
}

pub fn apply_gate_scaling(
    notes: &[MidiNoteEvent],
    cfg: &GateRuleConfig,
) -> Result<(Vec<MidiNoteEvent>, Vec<NoteAdjustmentRecord>), NoteLengthSpecError> {
    validate_gate_config(cfg)?;
    let mut output = Vec::with_capacity(notes.len());
    let mut records = Vec::new();
    for note in notes {
        validate_note_event(note)?;
        let effective_max = if cfg.clamp_to_grid_step {
            cfg.max_duration_ticks.min(cfg.grid_step_ticks)
        } else {
            cfg.max_duration_ticks
        };
        let bounded_max = effective_max.max(cfg.min_duration_ticks);
        let (new_duration, kind) = scale_duration_by_gate_bps(
            note.duration_ticks,
            cfg.gate_bps,
            cfg.min_duration_ticks,
            bounded_max,
        )?;
        let mut updated = *note;
        updated.duration_ticks = new_duration;
        if new_duration != note.duration_ticks {
            let reason_zh = match kind {
                AdjustmentKind::GateClampedMin => {
                    "门限缩放后低于最小时值，已钳制到下限".to_string()
                }
                AdjustmentKind::GateClampedMax => {
                    "门限缩放后高于最大时值，已钳制到上限".to_string()
                }
                _ => "已按门限百分比缩放音符时值".to_string(),
            };
            records.push(NoteAdjustmentRecord {
                note_id: note.note_id,
                kind,
                old_duration_ticks: note.duration_ticks,
                new_duration_ticks: new_duration,
                related_note_id: None,
                reason_zh,
            });
        }
        output.push(updated);
    }
    Ok((output, records))
}

fn sort_notes_canonically(notes: &mut [MidiNoteEvent]) {
    notes.sort_by_key(|note| (note.start_tick, note.channel, note.pitch, note.note_id));
}

pub fn apply_legato_fill(
    notes: &[MidiNoteEvent],
    cfg: &LegatoPolicyConfig,
    min_duration_ticks: u64,
) -> Result<(Vec<MidiNoteEvent>, Vec<NoteAdjustmentRecord>), NoteLengthSpecError> {
    validate_legato_config(cfg)?;
    if min_duration_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration {
            min_ticks: min_duration_ticks,
        });
    }
    let mut result = notes.to_vec();
    if cfg.mode == LegatoMode::Off || result.len() < 2 {
        sort_notes_canonically(&mut result);
        return Ok((result, Vec::new()));
    }
    let mut groups: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
    for (idx, note) in result.iter().enumerate() {
        validate_note_event(note)?;
        let channel_key = if cfg.respect_channel { note.channel } else { 0 };
        let pitch_key = match cfg.mode {
            LegatoMode::ExtendToNextSamePitch => note.pitch,
            LegatoMode::ExtendToNextAnyPitch | LegatoMode::Off => 0,
        };
        groups
            .entry((channel_key, pitch_key))
            .or_default()
            .push(idx);
    }
    let mut records = Vec::new();
    for indices in groups.values_mut() {
        indices.sort_by_key(|&i| (result[i].start_tick, result[i].note_id));
        let len = indices.len();
        for pos in 0..len.saturating_sub(1) {
            let cur_idx = indices[pos];
            let next_idx = indices[pos + 1];
            let cur_start = result[cur_idx].start_tick;
            let cur_dur = result[cur_idx].duration_ticks;
            let cur_id = result[cur_idx].note_id;
            let next_start = result[next_idx].start_tick;
            let next_id = result[next_idx].note_id;
            if next_start <= cur_start {
                continue;
            }
            let target_end = next_start.saturating_sub(cfg.gap_ticks);
            if target_end <= cur_start {
                continue;
            }
            let ideal_dur = target_end - cur_start;
            let desired_dur = ideal_dur.max(min_duration_ticks);
            if desired_dur > cur_dur {
                let extension = desired_dur - cur_dur;
                let capped_extension = extension.min(cfg.max_extension_ticks);
                let new_dur = cur_dur
                    .checked_add(capped_extension)
                    .ok_or(NoteLengthSpecError::ArithmeticOverflow {
                        context: "连奏延长计算溢出",
                    })?
                    .min(MAX_NOTE_DURATION_TICKS);
                if new_dur != cur_dur {
                    result[cur_idx].duration_ticks = new_dur;
                    records.push(NoteAdjustmentRecord {
                        note_id: cur_id,
                        kind: AdjustmentKind::LegatoExtended,
                        old_duration_ticks: cur_dur,
                        new_duration_ticks: new_dur,
                        related_note_id: Some(next_id),
                        reason_zh: "已执行连奏补齐，延长音符至下一音符起音之前".to_string(),
                    });
                }
            } else if cfg.shorten_if_longer && desired_dur < cur_dur {
                result[cur_idx].duration_ticks = desired_dur;
                records.push(NoteAdjustmentRecord {
                    note_id: cur_id,
                    kind: AdjustmentKind::LegatoShortened,
                    old_duration_ticks: cur_dur,
                    new_duration_ticks: desired_dur,
                    related_note_id: Some(next_id),
                    reason_zh: "已按连奏策略缩短过长音符以留出目标间隙".to_string(),
                });
            }
        }
    }
    sort_notes_canonically(&mut result);
    Ok((result, records))
}

pub fn detect_same_pitch_overlaps(
    notes: &[MidiNoteEvent],
    min_gap_ticks: u64,
) -> Result<Vec<(u64, u64, u64)>, NoteLengthSpecError> {
    let mut grouped: BTreeMap<(u8, u8), Vec<&MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        validate_note_event(note)?;
        grouped
            .entry((note.channel, note.pitch))
            .or_default()
            .push(note);
    }
    let mut overlaps = Vec::new();
    for group in grouped.values_mut() {
        group.sort_by_key(|note| (note.start_tick, note.note_id));
        for pair in group.windows(2) {
            let earlier = pair[0];
            let later = pair[1];
            let earlier_end = earlier.end_tick()?;
            let boundary = earlier_end.checked_add(min_gap_ticks).ok_or(
                NoteLengthSpecError::ArithmeticOverflow {
                    context: "重叠检测边界计算溢出",
                },
            )?;
            if boundary > later.start_tick {
                overlaps.push((earlier.note_id, later.note_id, boundary - later.start_tick));
            }
        }
    }
    Ok(overlaps)
}

pub fn fix_same_pitch_overlaps(
    notes: &[MidiNoteEvent],
    policy: OverlapFixPolicy,
    min_gap_ticks: u64,
    min_duration_ticks: u64,
) -> Result<(Vec<MidiNoteEvent>, Vec<NoteAdjustmentRecord>), NoteLengthSpecError> {
    if min_duration_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration {
            min_ticks: min_duration_ticks,
        });
    }
    let mut grouped: BTreeMap<(u8, u8), Vec<MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        validate_note_event(note)?;
        grouped
            .entry((note.channel, note.pitch))
            .or_default()
            .push(*note);
    }
    let mut output = Vec::with_capacity(notes.len());
    let mut records = Vec::new();
    for mut group in grouped.into_values() {
        group.sort_by_key(|note| (note.start_tick, note.note_id));
        let mut resolved: Vec<MidiNoteEvent> = Vec::with_capacity(group.len());
        for next in group {
            if let Some(prev) = resolved.last_mut() {
                let prev_end = prev.end_tick()?;
                let required_start = prev_end.checked_add(min_gap_ticks).ok_or(
                    NoteLengthSpecError::ArithmeticOverflow {
                        context: "重叠修复间隙计算溢出",
                    },
                )?;
                if required_start > next.start_tick {
                    match policy {
                        OverlapFixPolicy::TruncateEarlier => {
                            if next.start_tick <= prev.start_tick.saturating_add(min_gap_ticks) {
                                return Err(NoteLengthSpecError::OverlapTooShortToTruncate {
                                    earlier_id: prev.note_id,
                                    later_id: next.note_id,
                                    min_ticks: min_duration_ticks,
                                });
                            }
                            let available = next.start_tick - prev.start_tick - min_gap_ticks;
                            if available < min_duration_ticks {
                                return Err(NoteLengthSpecError::OverlapTooShortToTruncate {
                                    earlier_id: prev.note_id,
                                    later_id: next.note_id,
                                    min_ticks: min_duration_ticks,
                                });
                            }
                            let old_dur = prev.duration_ticks;
                            prev.duration_ticks = available;
                            records.push(NoteAdjustmentRecord {
                                note_id: prev.note_id,
                                kind: AdjustmentKind::OverlapTruncated,
                                old_duration_ticks: old_dur,
                                new_duration_ticks: available,
                                related_note_id: Some(next.note_id),
                                reason_zh: "检测到同音高重叠，已截断前序音符尾部".to_string(),
                            });
                            resolved.push(next);
                        }
                        OverlapFixPolicy::DropEarlierIfCollapsed => {
                            let available = next
                                .start_tick
                                .saturating_sub(prev.start_tick)
                                .saturating_sub(min_gap_ticks);
                            if available < min_duration_ticks {
                                let dropped_id = prev.note_id;
                                let old_dur = prev.duration_ticks;
                                let _ = resolved.pop();
                                records.push(NoteAdjustmentRecord {
                                    note_id: dropped_id,
                                    kind: AdjustmentKind::OverlapDropped,
                                    old_duration_ticks: old_dur,
                                    new_duration_ticks: 0,
                                    related_note_id: Some(next.note_id),
                                    reason_zh: "截断后低于最小时值，已丢弃前序重叠音符".to_string(),
                                });
                            } else {
                                let old_dur = prev.duration_ticks;
                                prev.duration_ticks = available;
                                records.push(NoteAdjustmentRecord {
                                    note_id: prev.note_id,
                                    kind: AdjustmentKind::OverlapTruncated,
                                    old_duration_ticks: old_dur,
                                    new_duration_ticks: available,
                                    related_note_id: Some(next.note_id),
                                    reason_zh: "检测到同音高重叠，已截断前序音符尾部".to_string(),
                                });
                            }
                            resolved.push(next);
                        }
                        OverlapFixPolicy::KeepHigherVelocity => {
                            if next.velocity >= prev.velocity {
                                let dropped_id = prev.note_id;
                                let old_dur = prev.duration_ticks;
                                let _ = resolved.pop();
                                records.push(NoteAdjustmentRecord {
                                    note_id: dropped_id,
                                    kind: AdjustmentKind::OverlapDropped,
                                    old_duration_ticks: old_dur,
                                    new_duration_ticks: 0,
                                    related_note_id: Some(next.note_id),
                                    reason_zh: "同音高重叠时保留力度更高音符，已丢弃前序音符"
                                        .to_string(),
                                });
                                resolved.push(next);
                            } else {
                                records.push(NoteAdjustmentRecord {
                                    note_id: next.note_id,
                                    kind: AdjustmentKind::OverlapDropped,
                                    old_duration_ticks: next.duration_ticks,
                                    new_duration_ticks: 0,
                                    related_note_id: Some(prev.note_id),
                                    reason_zh: "同音高重叠时保留力度更高音符，已丢弃后续音符"
                                        .to_string(),
                                });
                            }
                        }
                        OverlapFixPolicy::MergeSamePitch => {
                            let next_end = next.end_tick()?;
                            let merged_end = prev_end.max(next_end);
                            let old_dur = prev.duration_ticks;
                            let new_dur =
                                (merged_end - prev.start_tick).min(MAX_NOTE_DURATION_TICKS);
                            prev.duration_ticks = new_dur;
                            if next.velocity > prev.velocity {
                                prev.velocity = next.velocity;
                            }
                            records.push(NoteAdjustmentRecord {
                                note_id: prev.note_id,
                                kind: AdjustmentKind::OverlapMerged,
                                old_duration_ticks: old_dur,
                                new_duration_ticks: new_dur,
                                related_note_id: Some(next.note_id),
                                reason_zh: "已合并同音高重叠音符并取最大结束位置".to_string(),
                            });
                        }
                    }
                } else {
                    resolved.push(next);
                }
            } else {
                resolved.push(next);
            }
        }
        output.extend(resolved);
    }
    sort_notes_canonically(&mut output);
    Ok((output, records))
}

pub fn compute_gate_stats_by_pitch(
    notes: &[MidiNoteEvent],
    grid_step_ticks: u64,
) -> Result<BTreeMap<u8, u32>, NoteLengthSpecError> {
    if grid_step_ticks == 0 {
        return Err(NoteLengthSpecError::InvalidMinDuration { min_ticks: 0 });
    }
    let mut totals: BTreeMap<u8, (u128, u64)> = BTreeMap::new();
    for note in notes {
        validate_note_event(note)?;
        let entry = totals.entry(note.pitch).or_insert((0, 0));
        let note_gate_bps =
            (u128::from(note.duration_ticks) * 10_000) / u128::from(grid_step_ticks);
        entry.0 =
            entry
                .0
                .checked_add(note_gate_bps)
                .ok_or(NoteLengthSpecError::ArithmeticOverflow {
                    context: "统计音高门限均值溢出",
                })?;
        entry.1 = entry
            .1
            .checked_add(1)
            .ok_or(NoteLengthSpecError::ArithmeticOverflow {
                context: "统计音高数量溢出",
            })?;
    }
    let mut stats = BTreeMap::new();
    for (pitch, (sum_bps, count)) in totals {
        if count > 0 {
            let avg = sum_bps / u128::from(count);
            let clamped = avg.min(u128::from(u32::MAX)) as u32;
            stats.insert(pitch, clamped);
        }
    }
    Ok(stats)
}

pub fn run_note_length_pipeline(
    notes: &[MidiNoteEvent],
    cfg: &NoteLengthPipelineConfig,
) -> Result<NoteLengthFixReport, NoteLengthSpecError> {
    validate_pipeline_config(cfg)?;
    validate_note_batch(notes)?;
    let (gated, mut records) = apply_gate_scaling(notes, &cfg.gate)?;
    let (legatoed, legato_records) =
        apply_legato_fill(&gated, &cfg.legato, cfg.min_duration_ticks)?;
    records.extend(legato_records);
    let (fixed, overlap_records) = fix_same_pitch_overlaps(
        &legatoed,
        cfg.overlap,
        cfg.min_gap_ticks,
        cfg.min_duration_ticks,
    )?;
    records.extend(overlap_records);

    let mut gate_adjusted_count = 0usize;
    let mut legato_extended_count = 0usize;
    let mut legato_shortened_count = 0usize;
    let mut overlap_truncated_count = 0usize;
    let mut overlap_dropped_count = 0usize;
    let mut overlap_merged_count = 0usize;
    let mut affected_pitches = BTreeSet::new();
    let mut pitch_by_id = BTreeMap::new();
    for note in notes {
        pitch_by_id.insert(note.note_id, note.pitch);
    }

    for rec in &records {
        if let Some(&pitch) = pitch_by_id.get(&rec.note_id) {
            affected_pitches.insert(pitch);
        }
        match rec.kind {
            AdjustmentKind::GateScaled
            | AdjustmentKind::GateClampedMin
            | AdjustmentKind::GateClampedMax => {
                gate_adjusted_count += 1;
            }
            AdjustmentKind::LegatoExtended => {
                legato_extended_count += 1;
            }
            AdjustmentKind::LegatoShortened => {
                legato_shortened_count += 1;
            }
            AdjustmentKind::OverlapTruncated => {
                overlap_truncated_count += 1;
            }
            AdjustmentKind::OverlapDropped => {
                overlap_dropped_count += 1;
            }
            AdjustmentKind::OverlapMerged => {
                overlap_merged_count += 1;
            }
        }
    }

    let input_total: i128 = notes.iter().map(|n| i128::from(n.duration_ticks)).sum();
    let output_total: i128 = fixed.iter().map(|n| i128::from(n.duration_ticks)).sum();

    let summary = NoteLengthFixSummary {
        input_count: notes.len(),
        output_count: fixed.len(),
        gate_adjusted_count,
        legato_extended_count,
        legato_shortened_count,
        overlap_truncated_count,
        overlap_dropped_count,
        overlap_merged_count,
        total_delta_ticks: output_total - input_total,
        affected_pitches,
    };

    Ok(NoteLengthFixReport {
        notes: fixed,
        records,
        summary,
    })
}

#[cfg(test)]
mod tests;
