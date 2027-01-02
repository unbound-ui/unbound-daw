use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MIDI_PITCH_MIN: u8 = 0;
const MIDI_PITCH_MAX: u8 = 127;
const MIDI_VELOCITY_MIN: u8 = 1;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;
const MAX_CLIP_DURATION_TICKS: u64 = 960 * 4 * 1024;
const MAX_NOTES_PER_CLIP: usize = 16_384;
const SCALE_MASK_FULL: u16 = 0x0FFF;

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn midi_pitch_min() -> u8 {
    MIDI_PITCH_MIN
}

pub fn midi_pitch_max() -> u8 {
    MIDI_PITCH_MAX
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetrogradeInvertError {
    InvalidPpq { actual: u64 },
    InvalidClipWindow { start_tick: u64, end_tick: u64 },
    ClipDurationExceeded { span_ticks: u64, max_ticks: u64 },
    TooManyNotes { count: usize, max: usize },
    DuplicateNoteId { note_id: u64 },
    ZeroDurationNote { note_id: u64 },
    PitchOutOfRange { note_id: u64, pitch: u8 },
    VelocityOutOfRange { note_id: u64, velocity: u8 },
    ChannelOutOfRange { note_id: u64, channel: u8 },
    InvalidAxisPitch { pitch: u8 },
    InvalidPitchBounds { min_pitch: u8, max_pitch: u8 },
    InvalidCustomScaleMask { mask: u16 },
    InvalidScaleRoot { root_pc: u8 },
    InvalidMinDuration { min_duration_ticks: u64 },
    EmptyClipForAutoAxis,
    TimeArithmeticOverflow { note_id: u64 },
}

impl fmt::Display for RetrogradeInvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(f, "时间基准必须为 {CANONICAL_PPQ} PPQ，实际为 {actual}")
            }
            Self::InvalidClipWindow {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "片段时间窗口无效：起点 {start_tick} 必须小于终点 {end_tick}"
                )
            }
            Self::ClipDurationExceeded {
                span_ticks,
                max_ticks,
            } => {
                write!(f, "片段跨度 {span_ticks} ticks 超过上限 {max_ticks} ticks")
            }
            Self::TooManyNotes { count, max } => {
                write!(f, "片段音符数量 {count} 超过上限 {max}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::ZeroDurationNote { note_id } => {
                write!(f, "音符 {note_id} 时值不能为零")
            }
            Self::PitchOutOfRange { note_id, pitch } => {
                write!(f, "音符 {note_id} 音高 {pitch} 超出 MIDI 范围 0..=127")
            }
            Self::VelocityOutOfRange { note_id, velocity } => {
                write!(f, "音符 {note_id} 力度 {velocity} 超出有效范围 1..=127")
            }
            Self::ChannelOutOfRange { note_id, channel } => {
                write!(f, "音符 {note_id} 通道 {channel} 超出 MIDI 范围 0..=15")
            }
            Self::InvalidAxisPitch { pitch } => {
                write!(f, "倒影轴心音高 {pitch} 超出 MIDI 范围 0..=127")
            }
            Self::InvalidPitchBounds {
                min_pitch,
                max_pitch,
            } => {
                write!(f, "音高边界无效：下限 {min_pitch}、上限 {max_pitch}")
            }
            Self::InvalidCustomScaleMask { mask } => {
                write!(
                    f,
                    "自定义音阶掩码 {mask:#06x} 无效，必须包含至少一个音级且仅使用低 12 位"
                )
            }
            Self::InvalidScaleRoot { root_pc } => {
                write!(f, "音阶主音音级 {root_pc} 超出范围 0..=11")
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(f, "最小时值 {min_duration_ticks} ticks 无效，必须大于 0")
            }
            Self::EmptyClipForAutoAxis => {
                write!(f, "空片段无法自动计算倒影轴心音高")
            }
            Self::TimeArithmeticOverflow { note_id } => {
                write!(f, "音符 {note_id} 时间镜像计算发生溢出")
            }
        }
    }
}

impl std::error::Error for RetrogradeInvertError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
}

impl MidiNoteEvent {
    pub fn end_tick(self) -> Option<u64> {
        self.start_tick.checked_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipWindow {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl ClipWindow {
    pub fn span_ticks(self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn validate(self) -> Result<(), RetrogradeInvertError> {
        if self.end_tick <= self.start_tick {
            return Err(RetrogradeInvertError::InvalidClipWindow {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        let span = self.end_tick - self.start_tick;
        if span > MAX_CLIP_DURATION_TICKS {
            return Err(RetrogradeInvertError::ClipDurationExceeded {
                span_ticks: span,
                max_ticks: MAX_CLIP_DURATION_TICKS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformMode {
    Retrograde,
    Invert,
    RetrogradeInvert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchAxisSpec {
    FixedPitch(u8),
    MedianPitch,
    MeanPitchRounded,
    RangeMidpoint,
    FirstNotePitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchOverflowPolicy {
    Clamp,
    FoldOctave,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryClampPolicy {
    TrimToWindow,
    ShiftInsideWindow,
    KeepUnclamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleConstraintSpec {
    Chromatic,
    DiatonicMask { mask: u16, root_pc: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransformSpec {
    pub ppq: u64,
    pub window: ClipWindow,
    pub mode: TransformMode,
    pub pitch_axis: PitchAxisSpec,
    pub pitch_overflow: PitchOverflowPolicy,
    pub pitch_min: u8,
    pub pitch_max: u8,
    pub boundary_policy: BoundaryClampPolicy,
    pub min_duration_ticks: u64,
    pub scale: ScaleConstraintSpec,
}

impl TransformSpec {
    pub fn default_for_window(window: ClipWindow, mode: TransformMode) -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            window,
            mode,
            pitch_axis: PitchAxisSpec::MedianPitch,
            pitch_overflow: PitchOverflowPolicy::Clamp,
            pitch_min: MIDI_PITCH_MIN,
            pitch_max: MIDI_PITCH_MAX,
            boundary_policy: BoundaryClampPolicy::TrimToWindow,
            min_duration_ticks: 1,
            scale: ScaleConstraintSpec::Chromatic,
        }
    }

    pub fn validate(&self) -> Result<(), RetrogradeInvertError> {
        if self.ppq != CANONICAL_PPQ {
            return Err(RetrogradeInvertError::InvalidPpq { actual: self.ppq });
        }
        self.window.validate()?;
        if let PitchAxisSpec::FixedPitch(p) = self.pitch_axis
            && p > MIDI_PITCH_MAX
        {
            return Err(RetrogradeInvertError::InvalidAxisPitch { pitch: p });
        }
        if self.pitch_min > self.pitch_max || self.pitch_max > MIDI_PITCH_MAX {
            return Err(RetrogradeInvertError::InvalidPitchBounds {
                min_pitch: self.pitch_min,
                max_pitch: self.pitch_max,
            });
        }
        if self.min_duration_ticks == 0 {
            return Err(RetrogradeInvertError::InvalidMinDuration {
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if let ScaleConstraintSpec::DiatonicMask { mask, root_pc } = self.scale {
            if mask == 0 || (mask & !SCALE_MASK_FULL) != 0 {
                return Err(RetrogradeInvertError::InvalidCustomScaleMask { mask });
            }
            if root_pc >= 12 {
                return Err(RetrogradeInvertError::InvalidScaleRoot { root_pc });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformStatus {
    Transformed,
    Clamped,
    DroppedOutsideWindow,
    DroppedOutOfPitchRange,
    DroppedBelowMinDuration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteTransformOutcome {
    pub source_note_id: u64,
    pub status: TransformStatus,
    pub was_time_clamped: bool,
    pub was_pitch_clamped: bool,
    pub was_pitch_folded: bool,
    pub was_scale_snapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformReport {
    pub resolved_axis_pitch: Option<u8>,
    pub notes: Vec<MidiNoteEvent>,
    pub outcomes: BTreeMap<u64, NoteTransformOutcome>,
    pub dropped_ids: BTreeSet<u64>,
    pub input_count: usize,
    pub output_count: usize,
    pub time_clamped_count: usize,
    pub pitch_clamped_count: usize,
    pub pitch_folded_count: usize,
    pub scale_snapped_count: usize,
    pub dropped_count: usize,
}

pub fn validate_clip(
    notes: &[MidiNoteEvent],
    spec: &TransformSpec,
) -> Result<(), RetrogradeInvertError> {
    spec.validate()?;
    if notes.len() > MAX_NOTES_PER_CLIP {
        return Err(RetrogradeInvertError::TooManyNotes {
            count: notes.len(),
            max: MAX_NOTES_PER_CLIP,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(RetrogradeInvertError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.duration_ticks == 0 {
            return Err(RetrogradeInvertError::ZeroDurationNote {
                note_id: note.note_id,
            });
        }
        if note.pitch > MIDI_PITCH_MAX {
            return Err(RetrogradeInvertError::PitchOutOfRange {
                note_id: note.note_id,
                pitch: note.pitch,
            });
        }
        if note.velocity < MIDI_VELOCITY_MIN || note.velocity > MIDI_VELOCITY_MAX {
            return Err(RetrogradeInvertError::VelocityOutOfRange {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.channel > MIDI_CHANNEL_MAX {
            return Err(RetrogradeInvertError::ChannelOutOfRange {
                note_id: note.note_id,
                channel: note.channel,
            });
        }
        if note.end_tick().is_none() {
            return Err(RetrogradeInvertError::TimeArithmeticOverflow {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

pub fn resolve_pitch_axis(
    notes: &[MidiNoteEvent],
    axis: PitchAxisSpec,
) -> Result<u8, RetrogradeInvertError> {
    match axis {
        PitchAxisSpec::FixedPitch(pitch) => {
            if pitch > MIDI_PITCH_MAX {
                Err(RetrogradeInvertError::InvalidAxisPitch { pitch })
            } else {
                Ok(pitch)
            }
        }
        PitchAxisSpec::MedianPitch => {
            if notes.is_empty() {
                return Err(RetrogradeInvertError::EmptyClipForAutoAxis);
            }
            let mut pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
            pitches.sort_unstable();
            let mid = (pitches.len() - 1) / 2;
            Ok(pitches[mid])
        }
        PitchAxisSpec::MeanPitchRounded => {
            if notes.is_empty() {
                return Err(RetrogradeInvertError::EmptyClipForAutoAxis);
            }
            let sum: u64 = notes.iter().map(|n| u64::from(n.pitch)).sum();
            let len = notes.len() as u64;
            let rounded = (sum + len / 2) / len;
            Ok(rounded.min(u64::from(MIDI_PITCH_MAX)) as u8)
        }
        PitchAxisSpec::RangeMidpoint => {
            if notes.is_empty() {
                return Err(RetrogradeInvertError::EmptyClipForAutoAxis);
            }
            let mut low = MIDI_PITCH_MAX;
            let mut high = MIDI_PITCH_MIN;
            for note in notes {
                if note.pitch < low {
                    low = note.pitch;
                }
                if note.pitch > high {
                    high = note.pitch;
                }
            }
            Ok(low + (high - low) / 2)
        }
        PitchAxisSpec::FirstNotePitch => {
            let mut first: Option<MidiNoteEvent> = None;
            for &note in notes {
                match first {
                    None => first = Some(note),
                    Some(prev) => {
                        if (note.start_tick, note.note_id) < (prev.start_tick, prev.note_id) {
                            first = Some(note);
                        }
                    }
                }
            }
            match first {
                Some(note) => Ok(note.pitch),
                None => Err(RetrogradeInvertError::EmptyClipForAutoAxis),
            }
        }
    }
}

pub fn invert_pitch_raw(pitch: u8, axis_pitch: u8) -> i32 {
    2 * i32::from(axis_pitch) - i32::from(pitch)
}

pub fn apply_pitch_overflow(
    raw_pitch: i32,
    min_pitch: u8,
    max_pitch: u8,
    policy: PitchOverflowPolicy,
) -> Option<(u8, bool, bool)> {
    let low = i32::from(min_pitch);
    let high = i32::from(max_pitch);
    if raw_pitch >= low && raw_pitch <= high {
        return Some((raw_pitch as u8, false, false));
    }
    match policy {
        PitchOverflowPolicy::Clamp => {
            let clamped = raw_pitch.clamp(low, high) as u8;
            Some((clamped, true, false))
        }
        PitchOverflowPolicy::FoldOctave => {
            if high - low < 11 {
                let clamped = raw_pitch.clamp(low, high) as u8;
                return Some((clamped, true, false));
            }
            let mut folded = raw_pitch;
            while folded < low {
                folded += 12;
            }
            while folded > high {
                folded -= 12;
            }
            if folded < low || folded > high {
                let clamped = folded.clamp(low, high) as u8;
                Some((clamped, true, true))
            } else {
                Some((folded as u8, false, true))
            }
        }
        PitchOverflowPolicy::Drop => None,
    }
}

pub fn snap_pitch_to_scale(
    pitch: u8,
    min_pitch: u8,
    max_pitch: u8,
    scale: ScaleConstraintSpec,
) -> (u8, bool) {
    let (mask, root_pc) = match scale {
        ScaleConstraintSpec::Chromatic => return (pitch, false),
        ScaleConstraintSpec::DiatonicMask { mask, root_pc } => (mask, root_pc),
    };
    let rel_pc = (pitch + 12 - root_pc) % 12;
    if (mask & (1_u16 << rel_pc)) != 0 {
        return (pitch, false);
    }
    let mut best_pitch = pitch;
    let mut best_dist: u8 = u8::MAX;
    for delta in 1_u8..=12 {
        if pitch >= delta {
            let down = pitch - delta;
            if down >= min_pitch {
                let pc = (down + 12 - root_pc) % 12;
                if (mask & (1_u16 << pc)) != 0 && delta < best_dist {
                    best_dist = delta;
                    best_pitch = down;
                }
            }
        }
        if let Some(up) = pitch.checked_add(delta)
            && up <= max_pitch
        {
            let pc = (up + 12 - root_pc) % 12;
            if (mask & (1_u16 << pc)) != 0 && delta < best_dist {
                best_dist = delta;
                best_pitch = up;
            }
        }
        if best_dist != u8::MAX {
            break;
        }
    }
    (best_pitch, best_pitch != pitch)
}

pub fn mirror_note_time(
    start_tick: u64,
    duration_ticks: u64,
    window: ClipWindow,
) -> Option<(u64, u64, bool)> {
    let w_start = i128::from(window.start_tick);
    let w_end = i128::from(window.end_tick);
    let s = i128::from(start_tick);
    let d = i128::from(duration_ticks);
    let mirrored_end = w_start + (w_end - s);
    let mirrored_start = mirrored_end - d;
    if mirrored_start < 0 {
        let clamped_end = mirrored_end.max(0);
        let new_dur = u64::try_from(clamped_end).ok()?;
        Some((0, new_dur, true))
    } else {
        let new_start = u64::try_from(mirrored_start).ok()?;
        Some((new_start, duration_ticks, false))
    }
}

fn clamp_note_to_window(
    note: MidiNoteEvent,
    window: ClipWindow,
    policy: BoundaryClampPolicy,
    min_duration_ticks: u64,
) -> Result<Option<(u64, u64, bool)>, TransformStatus> {
    let end = match note.end_tick() {
        Some(e) => e,
        None => return Err(TransformStatus::DroppedOutsideWindow),
    };
    match policy {
        BoundaryClampPolicy::TrimToWindow => {
            let trimmed_start = note.start_tick.max(window.start_tick);
            let trimmed_end = end.min(window.end_tick);
            if trimmed_end <= trimmed_start {
                return Err(TransformStatus::DroppedOutsideWindow);
            }
            let new_dur = trimmed_end - trimmed_start;
            let clamped = trimmed_start != note.start_tick || trimmed_end != end;
            if new_dur < min_duration_ticks {
                return Err(TransformStatus::DroppedBelowMinDuration);
            }
            Ok(Some((trimmed_start, new_dur, clamped)))
        }
        BoundaryClampPolicy::ShiftInsideWindow => {
            let span = window.span_ticks();
            let target_dur = note.duration_ticks.min(span);
            if target_dur < min_duration_ticks {
                return Err(TransformStatus::DroppedBelowMinDuration);
            }
            let max_start = window.end_tick - target_dur;
            let shifted_start = note.start_tick.clamp(window.start_tick, max_start);
            let clamped = shifted_start != note.start_tick || target_dur != note.duration_ticks;
            Ok(Some((shifted_start, target_dur, clamped)))
        }
        BoundaryClampPolicy::KeepUnclamped => {
            Ok(Some((note.start_tick, note.duration_ticks, false)))
        }
    }
}

pub fn transform_clip(
    notes: &[MidiNoteEvent],
    spec: &TransformSpec,
) -> Result<TransformReport, RetrogradeInvertError> {
    validate_clip(notes, spec)?;

    let do_retrograde = matches!(
        spec.mode,
        TransformMode::Retrograde | TransformMode::RetrogradeInvert
    );
    let do_invert = matches!(
        spec.mode,
        TransformMode::Invert | TransformMode::RetrogradeInvert
    );

    let resolved_axis_pitch = if do_invert && !notes.is_empty() {
        Some(resolve_pitch_axis(notes, spec.pitch_axis)?)
    } else if do_invert {
        match spec.pitch_axis {
            PitchAxisSpec::FixedPitch(p) => Some(p),
            _ => None,
        }
    } else {
        None
    };

    let mut out_notes = Vec::with_capacity(notes.len());
    let mut outcomes = BTreeMap::new();
    let mut dropped_ids = BTreeSet::new();
    let mut time_clamped_count = 0usize;
    let mut pitch_clamped_count = 0usize;
    let mut pitch_folded_count = 0usize;
    let mut scale_snapped_count = 0usize;
    let mut dropped_count = 0usize;

    for &note in notes {
        let (base_start, base_dur, mut was_time_clamped) = match clamp_note_to_window(
            note,
            spec.window,
            spec.boundary_policy,
            spec.min_duration_ticks,
        ) {
            Ok(Some(val)) => val,
            Ok(None) => {
                dropped_count += 1;
                dropped_ids.insert(note.note_id);
                outcomes.insert(
                    note.note_id,
                    NoteTransformOutcome {
                        source_note_id: note.note_id,
                        status: TransformStatus::DroppedOutsideWindow,
                        was_time_clamped: false,
                        was_pitch_clamped: false,
                        was_pitch_folded: false,
                        was_scale_snapped: false,
                    },
                );
                continue;
            }
            Err(status) => {
                dropped_count += 1;
                dropped_ids.insert(note.note_id);
                outcomes.insert(
                    note.note_id,
                    NoteTransformOutcome {
                        source_note_id: note.note_id,
                        status,
                        was_time_clamped: false,
                        was_pitch_clamped: false,
                        was_pitch_folded: false,
                        was_scale_snapped: false,
                    },
                );
                continue;
            }
        };

        let mut was_pitch_clamped = false;
        let mut was_pitch_folded = false;
        let mut was_scale_snapped = false;

        let (final_start, final_dur) = if do_retrograde {
            match mirror_note_time(base_start, base_dur, spec.window) {
                Some((ms, md, mc)) => {
                    if mc {
                        was_time_clamped = true;
                    }
                    if md < spec.min_duration_ticks {
                        dropped_count += 1;
                        dropped_ids.insert(note.note_id);
                        outcomes.insert(
                            note.note_id,
                            NoteTransformOutcome {
                                source_note_id: note.note_id,
                                status: TransformStatus::DroppedBelowMinDuration,
                                was_time_clamped,
                                was_pitch_clamped: false,
                                was_pitch_folded: false,
                                was_scale_snapped: false,
                            },
                        );
                        continue;
                    }
                    (ms, md)
                }
                None => {
                    return Err(RetrogradeInvertError::TimeArithmeticOverflow {
                        note_id: note.note_id,
                    });
                }
            }
        } else {
            (base_start, base_dur)
        };

        let final_pitch = if do_invert {
            let axis = match resolved_axis_pitch {
                Some(a) => a,
                None => return Err(RetrogradeInvertError::EmptyClipForAutoAxis),
            };
            let raw = invert_pitch_raw(note.pitch, axis);
            let (overflow_pitch, p_clamped, p_folded) = match apply_pitch_overflow(
                raw,
                spec.pitch_min,
                spec.pitch_max,
                spec.pitch_overflow,
            ) {
                Some(val) => val,
                None => {
                    dropped_count += 1;
                    dropped_ids.insert(note.note_id);
                    outcomes.insert(
                        note.note_id,
                        NoteTransformOutcome {
                            source_note_id: note.note_id,
                            status: TransformStatus::DroppedOutOfPitchRange,
                            was_time_clamped,
                            was_pitch_clamped: false,
                            was_pitch_folded: false,
                            was_scale_snapped: false,
                        },
                    );
                    continue;
                }
            };
            was_pitch_clamped = p_clamped;
            was_pitch_folded = p_folded;
            let (snapped, s_changed) =
                snap_pitch_to_scale(overflow_pitch, spec.pitch_min, spec.pitch_max, spec.scale);
            was_scale_snapped = s_changed;
            snapped
        } else {
            note.pitch
        };

        if was_time_clamped {
            time_clamped_count += 1;
        }
        if was_pitch_clamped {
            pitch_clamped_count += 1;
        }
        if was_pitch_folded {
            pitch_folded_count += 1;
        }
        if was_scale_snapped {
            scale_snapped_count += 1;
        }

        let status =
            if was_time_clamped || was_pitch_clamped || was_pitch_folded || was_scale_snapped {
                TransformStatus::Clamped
            } else {
                TransformStatus::Transformed
            };

        outcomes.insert(
            note.note_id,
            NoteTransformOutcome {
                source_note_id: note.note_id,
                status,
                was_time_clamped,
                was_pitch_clamped,
                was_pitch_folded,
                was_scale_snapped,
            },
        );

        out_notes.push(MidiNoteEvent {
            note_id: note.note_id,
            start_tick: final_start,
            duration_ticks: final_dur,
            pitch: final_pitch,
            velocity: note.velocity,
            channel: note.channel,
        });
    }

    out_notes.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));

    let output_count = out_notes.len();
    Ok(TransformReport {
        resolved_axis_pitch,
        notes: out_notes,
        outcomes,
        dropped_ids,
        input_count: notes.len(),
        output_count,
        time_clamped_count,
        pitch_clamped_count,
        pitch_folded_count,
        scale_snapped_count,
        dropped_count,
    })
}

pub fn verify_involution(
    notes: &[MidiNoteEvent],
    spec: &TransformSpec,
) -> Result<bool, RetrogradeInvertError> {
    let first = transform_clip(notes, spec)?;
    if first.time_clamped_count > 0
        || first.pitch_clamped_count > 0
        || first.pitch_folded_count > 0
        || first.scale_snapped_count > 0
        || first.dropped_count > 0
    {
        return Ok(false);
    }
    let second_spec = if let Some(axis) = first.resolved_axis_pitch {
        TransformSpec {
            pitch_axis: PitchAxisSpec::FixedPitch(axis),
            ..*spec
        }
    } else {
        *spec
    };
    let second = transform_clip(&first.notes, &second_spec)?;
    let mut expected = notes.to_vec();
    expected.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
    Ok(second.notes == expected)
}

pub fn compute_fingerprint(notes: &[MidiNoteEvent]) -> u64 {
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for note in sorted {
        let fields = [
            note.note_id,
            note.start_tick,
            note.duration_ticks,
            u64::from(note.pitch),
            u64::from(note.velocity),
            u64::from(note.channel),
        ];
        for val in fields {
            for b in val.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    hash
}

#[cfg(test)]
mod tests;
