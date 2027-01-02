use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u32 = 960;
const MAX_PPQ: u32 = 9600;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_LEGATO_GAP_TICKS: u64 = 9600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteLengthError {
    InvalidPpq { ppq: u32 },
    ZeroLength { note_id: u64 },
    InvalidFixedLength { length_ticks: u64 },
    InvalidScaleRatio { numerator: u32, denominator: u32 },
    ZeroMinGate { min_ticks: u64 },
    InvalidGateBounds { min_ticks: u64, max_ticks: u64 },
    InvalidLegatoGap { gap_ticks: u64 },
    InvalidFallbackLength { fallback_ticks: u64 },
    PitchOutOfRange { note_id: u64, pitch: u8 },
    ChannelOutOfRange { note_id: u64, channel: u8 },
    VelocityOutOfRange { note_id: u64, velocity: u8 },
    DuplicateNoteId { note_id: u64 },
    ArithmeticOverflow { context: &'static str },
    UnresolvableOverlap { note_id: u64, next_start_tick: u64 },
}

impl fmt::Display for NoteLengthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 基准值：{ppq}，合法范围为 1..={MAX_PPQ}")
            }
            Self::ZeroLength { note_id } => {
                write!(f, "音符 {note_id} 的原始时值必须大于 0 ticks")
            }
            Self::InvalidFixedLength { length_ticks } => {
                write!(f, "固定目标时值必须大于 0 ticks，当前为 {length_ticks}")
            }
            Self::InvalidScaleRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "比例缩放因子无效：{numerator} 比 {denominator}，分子与分母均须大于 0"
                )
            }
            Self::ZeroMinGate { min_ticks } => {
                write!(f, "最小门限钳位值必须大于 0 ticks，当前为 {min_ticks}")
            }
            Self::InvalidGateBounds {
                min_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "门限钳位范围无效：最小 {min_ticks} ticks 大于最大 {max_ticks} ticks"
                )
            }
            Self::InvalidLegatoGap { gap_ticks } => {
                write!(
                    f,
                    "连奏防重叠间隔超出合理范围：{gap_ticks} ticks，上限为 {MAX_LEGATO_GAP_TICKS}"
                )
            }
            Self::InvalidFallbackLength { fallback_ticks } => {
                write!(
                    f,
                    "连奏尾音回退时值必须大于 0 ticks，当前为 {fallback_ticks}"
                )
            }
            Self::PitchOutOfRange { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 音高 {pitch} 超出 MIDI 合法范围 0..={MAX_MIDI_PITCH}"
                )
            }
            Self::ChannelOutOfRange { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 通道 {channel} 超出 MIDI 合法范围 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::VelocityOutOfRange { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度 {velocity} 超出 MIDI 合法范围 1..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时值批处理计算发生整数溢出：{context}")
            }
            Self::UnresolvableOverlap {
                note_id,
                next_start_tick,
            } => {
                write!(
                    f,
                    "音符 {note_id} 无法在不低于最小门限的前提下消除与下一音符起点 {next_start_tick} 的重叠"
                )
            }
        }
    }
}

impl Error for NoteLengthError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl MidiNoteEvent {
    pub fn end_tick(self) -> Result<u64, NoteLengthError> {
        self.start_tick.checked_add(self.duration_ticks).ok_or(
            NoteLengthError::ArithmeticOverflow {
                context: "计算音符结束位置",
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthTransformMode {
    Fixed { target_ticks: u64 },
    ScaleRatio { numerator: u32, denominator: u32 },
    LegatoToNext { gap_ticks: u64, fallback_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Allow,
    TrimToNextStart { gap_ticks: u64 },
    TrimOrError { gap_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapScope {
    SameChannelAndPitch,
    MonophonicPerChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateClampSpec {
    pub min_ticks: u64,
    pub max_ticks: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteLengthBatchSpec {
    pub ppq: u32,
    pub mode: LengthTransformMode,
    pub gate_clamp: GateClampSpec,
    pub overlap_policy: OverlapPolicy,
    pub overlap_scope: OverlapScope,
}

impl NoteLengthBatchSpec {
    pub fn default_fixed_960(target_ticks: u64) -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            mode: LengthTransformMode::Fixed { target_ticks },
            gate_clamp: GateClampSpec {
                min_ticks: 1,
                max_ticks: None,
            },
            overlap_policy: OverlapPolicy::TrimToNextStart { gap_ticks: 1 },
            overlap_scope: OverlapScope::SameChannelAndPitch,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransformedNoteResult {
    pub note: MidiNoteEvent,
    pub original_duration_ticks: u64,
    pub clamped_by_min_gate: bool,
    pub clamped_by_max_gate: bool,
    pub trimmed_for_overlap: bool,
    pub extended_for_legato: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatchSummary {
    pub total_notes: usize,
    pub modified_notes: usize,
    pub min_gate_clamps: usize,
    pub max_gate_clamps: usize,
    pub overlap_trims: usize,
    pub legato_extensions: usize,
    pub total_duration_before: u64,
    pub total_duration_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchTransformOutput {
    pub items: Vec<TransformedNoteResult>,
    pub summary: BatchSummary,
    pub group_counts: BTreeMap<(u8, u8), usize>,
    pub remaining_overlap_ids: BTreeSet<u64>,
}

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn scale_tick_to_ppq(
    ticks: u64,
    source_ppq: u32,
    target_ppq: u32,
) -> Result<u64, NoteLengthError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(NoteLengthError::InvalidPpq { ppq: source_ppq });
    }
    if target_ppq == 0 || target_ppq > MAX_PPQ {
        return Err(NoteLengthError::InvalidPpq { ppq: target_ppq });
    }
    if source_ppq == target_ppq {
        return Ok(ticks);
    }
    let numerator = u128::from(ticks)
        .checked_mul(u128::from(target_ppq))
        .ok_or(NoteLengthError::ArithmeticOverflow {
            context: "PPQ 换算分子乘法",
        })?;
    let denom = u128::from(source_ppq);
    let rounded = numerator
        .checked_add(denom / 2)
        .ok_or(NoteLengthError::ArithmeticOverflow {
            context: "PPQ 换算四舍五入",
        })?
        / denom;
    u64::try_from(rounded).map_err(|_| NoteLengthError::ArithmeticOverflow {
        context: "PPQ 换算结果转换",
    })
}

pub fn compute_scaled_duration(
    duration_ticks: u64,
    numerator: u32,
    denominator: u32,
) -> Result<u64, NoteLengthError> {
    if numerator == 0 || denominator == 0 {
        return Err(NoteLengthError::InvalidScaleRatio {
            numerator,
            denominator,
        });
    }
    let scaled_num = u128::from(duration_ticks)
        .checked_mul(u128::from(numerator))
        .ok_or(NoteLengthError::ArithmeticOverflow {
            context: "比例缩放分子乘法",
        })?;
    let denom = u128::from(denominator);
    let rounded = scaled_num
        .checked_add(denom / 2)
        .ok_or(NoteLengthError::ArithmeticOverflow {
            context: "比例缩放四舍五入",
        })?
        / denom;
    u64::try_from(rounded).map_err(|_| NoteLengthError::ArithmeticOverflow {
        context: "比例缩放结果转换",
    })
}

pub fn validate_spec(spec: &NoteLengthBatchSpec) -> Result<(), NoteLengthError> {
    if spec.ppq == 0 || spec.ppq > MAX_PPQ {
        return Err(NoteLengthError::InvalidPpq { ppq: spec.ppq });
    }
    if spec.gate_clamp.min_ticks == 0 {
        return Err(NoteLengthError::ZeroMinGate {
            min_ticks: spec.gate_clamp.min_ticks,
        });
    }
    if let Some(max_ticks) = spec.gate_clamp.max_ticks
        && spec.gate_clamp.min_ticks > max_ticks
    {
        return Err(NoteLengthError::InvalidGateBounds {
            min_ticks: spec.gate_clamp.min_ticks,
            max_ticks,
        });
    }
    match spec.mode {
        LengthTransformMode::Fixed { target_ticks } => {
            if target_ticks == 0 {
                return Err(NoteLengthError::InvalidFixedLength {
                    length_ticks: target_ticks,
                });
            }
        }
        LengthTransformMode::ScaleRatio {
            numerator,
            denominator,
        } => {
            if numerator == 0 || denominator == 0 {
                return Err(NoteLengthError::InvalidScaleRatio {
                    numerator,
                    denominator,
                });
            }
        }
        LengthTransformMode::LegatoToNext {
            gap_ticks,
            fallback_ticks,
        } => {
            if gap_ticks > MAX_LEGATO_GAP_TICKS {
                return Err(NoteLengthError::InvalidLegatoGap { gap_ticks });
            }
            if fallback_ticks == 0 {
                return Err(NoteLengthError::InvalidFallbackLength { fallback_ticks });
            }
        }
    }
    match spec.overlap_policy {
        OverlapPolicy::Allow => {}
        OverlapPolicy::TrimToNextStart { gap_ticks } | OverlapPolicy::TrimOrError { gap_ticks } => {
            if gap_ticks > MAX_LEGATO_GAP_TICKS {
                return Err(NoteLengthError::InvalidLegatoGap { gap_ticks });
            }
        }
    }
    Ok(())
}

pub fn validate_notes(notes: &[MidiNoteEvent]) -> Result<(), NoteLengthError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(NoteLengthError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(NoteLengthError::ChannelOutOfRange {
                note_id: note.note_id,
                channel: note.channel,
            });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(NoteLengthError::PitchOutOfRange {
                note_id: note.note_id,
                pitch: note.pitch,
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(NoteLengthError::VelocityOutOfRange {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(NoteLengthError::ZeroLength {
                note_id: note.note_id,
            });
        }
        let _ = note.end_tick()?;
    }
    Ok(())
}

fn group_key(note: &MidiNoteEvent, scope: OverlapScope) -> (u8, u8) {
    match scope {
        OverlapScope::SameChannelAndPitch => (note.channel, note.pitch),
        OverlapScope::MonophonicPerChannel => (note.channel, 0),
    }
}

pub fn detect_overlaps(notes: &[MidiNoteEvent], scope: OverlapScope) -> BTreeSet<u64> {
    let mut groups: BTreeMap<(u8, u8), Vec<MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        groups
            .entry(group_key(note, scope))
            .or_default()
            .push(*note);
    }
    let mut overlapping = BTreeSet::new();
    for list in groups.values_mut() {
        list.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
        for idx in 0..list.len() {
            let current = list[idx];
            if let Some(next) = list.get(idx + 1) {
                let end = current.start_tick.saturating_add(current.duration_ticks);
                if end > next.start_tick {
                    overlapping.insert(current.note_id);
                }
            }
        }
    }
    overlapping
}

pub fn apply_note_length_batch(
    notes: &[MidiNoteEvent],
    spec: &NoteLengthBatchSpec,
) -> Result<BatchTransformOutput, NoteLengthError> {
    validate_spec(spec)?;
    validate_notes(notes)?;

    let mut groups: BTreeMap<(u8, u8), Vec<MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        groups
            .entry(group_key(note, spec.overlap_scope))
            .or_default()
            .push(*note);
    }

    let mut items = Vec::with_capacity(notes.len());
    let mut group_counts = BTreeMap::new();
    let mut remaining_overlap_ids = BTreeSet::new();
    let mut summary = BatchSummary {
        total_notes: notes.len(),
        ..BatchSummary::default()
    };

    for (key, mut list) in groups {
        list.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
        group_counts.insert(key, list.len());

        for idx in 0..list.len() {
            let current = list[idx];
            let next_start_opt = list.get(idx + 1).map(|n| n.start_tick);
            let mut extended_for_legato = false;

            let mut target_duration = match spec.mode {
                LengthTransformMode::Fixed { target_ticks } => target_ticks,
                LengthTransformMode::ScaleRatio {
                    numerator,
                    denominator,
                } => compute_scaled_duration(current.duration_ticks, numerator, denominator)?,
                LengthTransformMode::LegatoToNext {
                    gap_ticks,
                    fallback_ticks,
                } => {
                    if let Some(next_start) = next_start_opt {
                        let span = next_start
                            .saturating_sub(current.start_tick)
                            .saturating_sub(gap_ticks);
                        if span > 0 {
                            if span > current.duration_ticks {
                                extended_for_legato = true;
                            }
                            span
                        } else {
                            fallback_ticks
                        }
                    } else {
                        fallback_ticks
                    }
                }
            };

            let mut clamped_by_min_gate = false;
            let mut clamped_by_max_gate = false;
            if target_duration < spec.gate_clamp.min_ticks {
                target_duration = spec.gate_clamp.min_ticks;
                clamped_by_min_gate = true;
            }
            if let Some(max_ticks) = spec.gate_clamp.max_ticks
                && target_duration > max_ticks
            {
                target_duration = max_ticks;
                clamped_by_max_gate = true;
            }

            let mut trimmed_for_overlap = false;
            if let Some(next_start) = next_start_opt {
                match spec.overlap_policy {
                    OverlapPolicy::Allow => {
                        let end = current.start_tick.saturating_add(target_duration);
                        if end > next_start {
                            remaining_overlap_ids.insert(current.note_id);
                        }
                    }
                    OverlapPolicy::TrimToNextStart { gap_ticks } => {
                        let max_allowed = next_start
                            .saturating_sub(current.start_tick)
                            .saturating_sub(gap_ticks);
                        if target_duration > max_allowed {
                            target_duration = max_allowed.max(1);
                            trimmed_for_overlap = true;
                        }
                        let end = current.start_tick.saturating_add(target_duration);
                        if end > next_start {
                            remaining_overlap_ids.insert(current.note_id);
                        }
                    }
                    OverlapPolicy::TrimOrError { gap_ticks } => {
                        let max_allowed = next_start
                            .saturating_sub(current.start_tick)
                            .saturating_sub(gap_ticks);
                        if target_duration > max_allowed {
                            if max_allowed < spec.gate_clamp.min_ticks {
                                return Err(NoteLengthError::UnresolvableOverlap {
                                    note_id: current.note_id,
                                    next_start_tick: next_start,
                                });
                            }
                            target_duration = max_allowed;
                            trimmed_for_overlap = true;
                        }
                    }
                }
            }

            let end_checked = current.start_tick.checked_add(target_duration).ok_or(
                NoteLengthError::ArithmeticOverflow {
                    context: "计算变换后音符结束位置",
                },
            )?;
            let _ = end_checked;

            summary.total_duration_before = summary
                .total_duration_before
                .checked_add(current.duration_ticks)
                .ok_or(NoteLengthError::ArithmeticOverflow {
                    context: "累加原始总时值",
                })?;
            summary.total_duration_after = summary
                .total_duration_after
                .checked_add(target_duration)
                .ok_or(NoteLengthError::ArithmeticOverflow {
                    context: "累加变换后总时值",
                })?;

            if target_duration != current.duration_ticks {
                summary.modified_notes += 1;
            }
            if clamped_by_min_gate {
                summary.min_gate_clamps += 1;
            }
            if clamped_by_max_gate {
                summary.max_gate_clamps += 1;
            }
            if trimmed_for_overlap {
                summary.overlap_trims += 1;
            }
            if extended_for_legato {
                summary.legato_extensions += 1;
            }

            let updated_note = MidiNoteEvent {
                duration_ticks: target_duration,
                ..current
            };
            items.push(TransformedNoteResult {
                note: updated_note,
                original_duration_ticks: current.duration_ticks,
                clamped_by_min_gate,
                clamped_by_max_gate,
                trimmed_for_overlap,
                extended_for_legato,
            });
        }
    }

    items.sort_by_key(|item| {
        (
            item.note.start_tick,
            item.note.channel,
            item.note.pitch,
            item.note.note_id,
        )
    });

    Ok(BatchTransformOutput {
        items,
        summary,
        group_counts,
        remaining_overlap_ids,
    })
}

#[cfg(test)]
mod tests;
