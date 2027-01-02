use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SEMITONE_BIAS: i8 = 24;
const MAX_PITCH_BEND_CENTS: i16 = 4800;
const MIDI_MAX_NOTE: u8 = 127;
const PITCH_CLASS_COUNT: u8 = 12;
const FULL_OCTAVE_MASK: u16 = 0x0FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    Chromatic,
    Custom(u16),
}

impl ScaleKind {
    pub fn interval_mask(self) -> u16 {
        match self {
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::Chromatic => FULL_OCTAVE_MASK,
            Self::Custom(mask) => mask & FULL_OCTAVE_MASK,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::Chromatic => "半音阶",
            Self::Custom(_) => "自定义音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleSnapMode {
    Off,
    HighlightOnly,
    SnapToScale,
    FoldInScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapDirection {
    Nearest,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TieBreakPolicy {
    PreferDown,
    PreferUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemitoneBiasPolicy {
    PreserveSignedOffset,
    Clamp,
    FoldOctave,
    RejectOutOfRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapConfig {
    pub root_pc: u8,
    pub scale: ScaleKind,
    pub mode: ScaleSnapMode,
    pub direction: SnapDirection,
    pub tie_break: TieBreakPolicy,
    pub bias_policy: SemitoneBiasPolicy,
    pub min_note: u8,
    pub max_note: u8,
}

impl Default for ScaleSnapConfig {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale: ScaleKind::Major,
            mode: ScaleSnapMode::SnapToScale,
            direction: SnapDirection::Nearest,
            tie_break: TieBreakPolicy::PreferDown,
            bias_policy: SemitoneBiasPolicy::Clamp,
            min_note: 0,
            max_note: MIDI_MAX_NOTE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapInputNote {
    pub note_id: u64,
    pub note_on_tick: u64,
    pub raw_midi_note: u8,
    pub semitone_bias: i8,
    pub pitch_bend_cents: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapResultNote {
    pub note_id: u64,
    pub note_on_tick: u64,
    pub raw_midi_note: u8,
    pub snapped_midi_note: u8,
    pub quant_delta_semitones: i8,
    pub applied_semitone_bias: i8,
    pub effective_pitch_semitones: i16,
    pub pitch_bend_cents: i16,
    pub snapped_degree_pc: u8,
    pub was_modified: bool,
    pub bias_clamped: bool,
    pub octave_folded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub config: ScaleSnapConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleSnapBatchReport {
    pub results: Vec<ScaleSnapResultNote>,
    pub modified_count: usize,
    pub clamped_count: usize,
    pub folded_count: usize,
    pub pitch_class_histogram: BTreeMap<u8, usize>,
    pub active_pitch_classes: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleSnapError {
    InvalidRootPitchClass {
        value: u8,
    },
    EmptyScaleMask,
    InvalidMidiNote {
        note_id: u64,
        value: u8,
    },
    InvalidNoteRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidBiasRange {
        note_id: u64,
        bias: i8,
        max_abs: i8,
    },
    InvalidPitchBendCents {
        note_id: u64,
        cents: i16,
    },
    BiasOutOfRangeAfterSnap {
        note_id: u64,
        effective_pitch: i16,
        min_note: u8,
        max_note: u8,
    },
    InvalidSegmentBounds {
        start_tick: u64,
        end_tick: u64,
    },
    UnsortedSegments {
        prev_start_tick: u64,
        next_start_tick: u64,
    },
    OverlappingSegments {
        prev_end_tick: u64,
        next_start_tick: u64,
    },
    EmptyNoteBatch,
    DuplicateNoteId {
        note_id: u64,
    },
    NoAllowedNoteInRange {
        min_note: u8,
        max_note: u8,
    },
}

impl fmt::Display for ScaleSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRootPitchClass { value } => {
                write!(f, "根音音级无效：{}，允许范围为 0..=11", value)
            }
            Self::EmptyScaleMask => write!(f, "音阶掩码不能为空"),
            Self::InvalidMidiNote { note_id, value } => {
                write!(
                    f,
                    "音符 {} 的 MIDI 音高 {} 超出允许范围 0..=127",
                    note_id, value
                )
            }
            Self::InvalidNoteRange { min_note, max_note } => {
                write!(
                    f,
                    "音高范围无效：下限 {}，上限 {}，须满足 0 <= 下限 <= 上限 <= 127",
                    min_note, max_note
                )
            }
            Self::InvalidBiasRange {
                note_id,
                bias,
                max_abs,
            } => {
                write!(
                    f,
                    "音符 {} 的半音偏置 {} 超出允许范围 {}..={}",
                    note_id, bias, -max_abs, max_abs
                )
            }
            Self::InvalidPitchBendCents { note_id, cents } => {
                write!(
                    f,
                    "音符 {} 的弯音音分 {} 超出允许范围 -4800..=4800",
                    note_id, cents
                )
            }
            Self::BiasOutOfRangeAfterSnap {
                note_id,
                effective_pitch,
                min_note,
                max_note,
            } => {
                write!(
                    f,
                    "音符 {} 吸附并叠加偏置后音高 {} 超出范围 {}..={}",
                    note_id, effective_pitch, min_note, max_note
                )
            }
            Self::InvalidSegmentBounds {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "音阶段落时间边界无效：起始 {} 必须小于结束 {}",
                    start_tick, end_tick
                )
            }
            Self::UnsortedSegments {
                prev_start_tick,
                next_start_tick,
            } => {
                write!(
                    f,
                    "音阶段落未按起始时间升序排列：前段 {} > 后段 {}",
                    prev_start_tick, next_start_tick
                )
            }
            Self::OverlappingSegments {
                prev_end_tick,
                next_start_tick,
            } => {
                write!(
                    f,
                    "音阶段落存在时间重叠：前段结束 {} > 后段起始 {}",
                    prev_end_tick, next_start_tick
                )
            }
            Self::EmptyNoteBatch => write!(f, "待量化的音符批次不能为空"),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "批次中存在重复的音符编号：{}", note_id)
            }
            Self::NoAllowedNoteInRange { min_note, max_note } => {
                write!(
                    f,
                    "音高范围 {}..={} 内没有符合目标音阶的音符",
                    min_note, max_note
                )
            }
        }
    }
}

impl Error for ScaleSnapError {}

pub fn rotated_scale_mask(root_pc: u8, scale: ScaleKind) -> Result<u16, ScaleSnapError> {
    if root_pc >= PITCH_CLASS_COUNT {
        return Err(ScaleSnapError::InvalidRootPitchClass { value: root_pc });
    }
    let base_mask = scale.interval_mask();
    if base_mask == 0 {
        return Err(ScaleSnapError::EmptyScaleMask);
    }
    let shift = u32::from(root_pc);
    let low = (base_mask << shift) & FULL_OCTAVE_MASK;
    let high = base_mask >> (u32::from(PITCH_CLASS_COUNT) - shift);
    Ok((low | high) & FULL_OCTAVE_MASK)
}

pub fn validate_config(config: &ScaleSnapConfig) -> Result<u16, ScaleSnapError> {
    if config.min_note > config.max_note || config.max_note > MIDI_MAX_NOTE {
        return Err(ScaleSnapError::InvalidNoteRange {
            min_note: config.min_note,
            max_note: config.max_note,
        });
    }
    rotated_scale_mask(config.root_pc, config.scale)
}

pub fn validate_segments(segments: &[ScaleSnapSegment]) -> Result<(), ScaleSnapError> {
    let mut prev: Option<&ScaleSnapSegment> = None;
    for seg in segments {
        validate_config(&seg.config)?;
        if seg.start_tick >= seg.end_tick {
            return Err(ScaleSnapError::InvalidSegmentBounds {
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        if let Some(last) = prev {
            if seg.start_tick < last.start_tick {
                return Err(ScaleSnapError::UnsortedSegments {
                    prev_start_tick: last.start_tick,
                    next_start_tick: seg.start_tick,
                });
            }
            if seg.start_tick < last.end_tick {
                return Err(ScaleSnapError::OverlappingSegments {
                    prev_end_tick: last.end_tick,
                    next_start_tick: seg.start_tick,
                });
            }
        }
        prev = Some(seg);
    }
    Ok(())
}

pub fn lookup_segment_for_tick(
    segments: &[ScaleSnapSegment],
    tick: u64,
) -> Option<&ScaleSnapSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn is_pitch_in_scale(midi_note: u8, root_pc: u8, mask: u16) -> Result<bool, ScaleSnapError> {
    if root_pc >= PITCH_CLASS_COUNT {
        return Err(ScaleSnapError::InvalidRootPitchClass { value: root_pc });
    }
    if midi_note > MIDI_MAX_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote {
            note_id: 0,
            value: midi_note,
        });
    }
    let pc = midi_note % PITCH_CLASS_COUNT;
    Ok((mask & (1_u16 << pc)) != 0)
}

pub fn allowed_notes_in_range(config: &ScaleSnapConfig) -> Result<Vec<u8>, ScaleSnapError> {
    let mask = validate_config(config)?;
    let mut notes = Vec::new();
    let mut note = config.min_note;
    loop {
        let pc = note % PITCH_CLASS_COUNT;
        if (mask & (1_u16 << pc)) != 0 {
            notes.push(note);
        }
        if note == config.max_note {
            break;
        }
        note += 1;
    }
    if notes.is_empty() {
        return Err(ScaleSnapError::NoAllowedNoteInRange {
            min_note: config.min_note,
            max_note: config.max_note,
        });
    }
    Ok(notes)
}

pub fn fold_into_range(value: i16, min_note: u8, max_note: u8) -> Option<u8> {
    let low = i16::from(min_note);
    let high = i16::from(max_note);
    if low > high || high > i16::from(MIDI_MAX_NOTE) {
        return None;
    }
    let mut folded = value;
    while folded < low {
        folded += i16::from(PITCH_CLASS_COUNT);
    }
    while folded > high {
        folded -= i16::from(PITCH_CLASS_COUNT);
    }
    if folded >= low && folded <= high {
        u8::try_from(folded).ok()
    } else {
        None
    }
}

pub fn snap_midi_note(raw_midi_note: u8, config: &ScaleSnapConfig) -> Result<u8, ScaleSnapError> {
    let mask = validate_config(config)?;
    if raw_midi_note > MIDI_MAX_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote {
            note_id: 0,
            value: raw_midi_note,
        });
    }
    if matches!(
        config.mode,
        ScaleSnapMode::Off | ScaleSnapMode::HighlightOnly
    ) {
        return Ok(raw_midi_note.clamp(config.min_note, config.max_note));
    }
    let allowed = allowed_notes_in_range(config)?;
    let clamped_input = raw_midi_note.clamp(config.min_note, config.max_note);
    let input_pc = clamped_input % PITCH_CLASS_COUNT;
    if (mask & (1_u16 << input_pc)) != 0 {
        return Ok(clamped_input);
    }
    let target = match config.direction {
        SnapDirection::Up => allowed
            .iter()
            .copied()
            .find(|&candidate| candidate >= clamped_input)
            .or_else(|| allowed.last().copied()),
        SnapDirection::Down => allowed
            .iter()
            .rev()
            .copied()
            .find(|&candidate| candidate <= clamped_input)
            .or_else(|| allowed.first().copied()),
        SnapDirection::Nearest => {
            let mut best: Option<(u8, u8)> = None;
            for &candidate in &allowed {
                let dist = candidate.abs_diff(clamped_input);
                match best {
                    None => best = Some((candidate, dist)),
                    Some((cur, cur_dist)) => {
                        let replace = if dist < cur_dist {
                            true
                        } else if dist == cur_dist {
                            match config.tie_break {
                                TieBreakPolicy::PreferDown => candidate < cur,
                                TieBreakPolicy::PreferUp => candidate > cur,
                            }
                        } else {
                            false
                        };
                        if replace {
                            best = Some((candidate, dist));
                        }
                    }
                }
            }
            best.map(|(note, _)| note)
        }
    };
    target.ok_or(ScaleSnapError::NoAllowedNoteInRange {
        min_note: config.min_note,
        max_note: config.max_note,
    })
}

pub fn evaluate_note(
    note: &ScaleSnapInputNote,
    config: &ScaleSnapConfig,
) -> Result<ScaleSnapResultNote, ScaleSnapError> {
    validate_config(config)?;
    if note.raw_midi_note > MIDI_MAX_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote {
            note_id: note.note_id,
            value: note.raw_midi_note,
        });
    }
    if note.semitone_bias < -MAX_SEMITONE_BIAS || note.semitone_bias > MAX_SEMITONE_BIAS {
        return Err(ScaleSnapError::InvalidBiasRange {
            note_id: note.note_id,
            bias: note.semitone_bias,
            max_abs: MAX_SEMITONE_BIAS,
        });
    }
    if note.pitch_bend_cents < -MAX_PITCH_BEND_CENTS || note.pitch_bend_cents > MAX_PITCH_BEND_CENTS
    {
        return Err(ScaleSnapError::InvalidPitchBendCents {
            note_id: note.note_id,
            cents: note.pitch_bend_cents,
        });
    }

    let snapped = snap_midi_note(note.raw_midi_note, config)?;
    let quant_delta = i16::from(snapped) - i16::from(note.raw_midi_note);
    let quant_delta_semitones =
        i8::try_from(quant_delta).map_err(|_| ScaleSnapError::InvalidMidiNote {
            note_id: note.note_id,
            value: note.raw_midi_note,
        })?;

    let raw_effective = i16::from(snapped) + i16::from(note.semitone_bias);
    let low = i16::from(config.min_note);
    let high = i16::from(config.max_note);
    let mut bias_clamped = false;
    let mut octave_folded = false;

    let effective_pitch_semitones = match config.bias_policy {
        SemitoneBiasPolicy::PreserveSignedOffset => raw_effective,
        SemitoneBiasPolicy::Clamp => {
            let clamped = raw_effective.clamp(low, high);
            if clamped != raw_effective {
                bias_clamped = true;
            }
            clamped
        }
        SemitoneBiasPolicy::FoldOctave => {
            if raw_effective >= low && raw_effective <= high {
                raw_effective
            } else if let Some(folded) =
                fold_into_range(raw_effective, config.min_note, config.max_note)
            {
                octave_folded = true;
                i16::from(folded)
            } else {
                bias_clamped = true;
                raw_effective.clamp(low, high)
            }
        }
        SemitoneBiasPolicy::RejectOutOfRange => {
            if raw_effective < low || raw_effective > high {
                return Err(ScaleSnapError::BiasOutOfRangeAfterSnap {
                    note_id: note.note_id,
                    effective_pitch: raw_effective,
                    min_note: config.min_note,
                    max_note: config.max_note,
                });
            }
            raw_effective
        }
    };

    let applied_bias_i16 = effective_pitch_semitones - i16::from(snapped);
    let applied_semitone_bias =
        i8::try_from(applied_bias_i16).map_err(|_| ScaleSnapError::InvalidBiasRange {
            note_id: note.note_id,
            bias: note.semitone_bias,
            max_abs: MAX_SEMITONE_BIAS,
        })?;

    let was_modified = snapped != note.raw_midi_note || bias_clamped || octave_folded;

    Ok(ScaleSnapResultNote {
        note_id: note.note_id,
        note_on_tick: note.note_on_tick,
        raw_midi_note: note.raw_midi_note,
        snapped_midi_note: snapped,
        quant_delta_semitones,
        applied_semitone_bias,
        effective_pitch_semitones,
        pitch_bend_cents: note.pitch_bend_cents,
        snapped_degree_pc: snapped % PITCH_CLASS_COUNT,
        was_modified,
        bias_clamped,
        octave_folded,
    })
}

pub fn evaluate_batch(
    notes: &[ScaleSnapInputNote],
    config: &ScaleSnapConfig,
) -> Result<ScaleSnapBatchReport, ScaleSnapError> {
    if notes.is_empty() {
        return Err(ScaleSnapError::EmptyNoteBatch);
    }
    validate_config(config)?;
    let mut seen_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(notes.len());
    let mut modified_count = 0_usize;
    let mut clamped_count = 0_usize;
    let mut folded_count = 0_usize;
    let mut pitch_class_histogram = BTreeMap::new();
    let mut active_pitch_classes = BTreeSet::new();

    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(ScaleSnapError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let item = evaluate_note(note, config)?;
        if item.was_modified {
            modified_count += 1;
        }
        if item.bias_clamped {
            clamped_count += 1;
        }
        if item.octave_folded {
            folded_count += 1;
        }
        *pitch_class_histogram
            .entry(item.snapped_degree_pc)
            .or_insert(0) += 1;
        active_pitch_classes.insert(item.snapped_degree_pc);
        results.push(item);
    }

    Ok(ScaleSnapBatchReport {
        results,
        modified_count,
        clamped_count,
        folded_count,
        pitch_class_histogram,
        active_pitch_classes,
    })
}

pub fn evaluate_batch_with_timeline(
    notes: &[ScaleSnapInputNote],
    segments: &[ScaleSnapSegment],
    fallback: &ScaleSnapConfig,
) -> Result<ScaleSnapBatchReport, ScaleSnapError> {
    if notes.is_empty() {
        return Err(ScaleSnapError::EmptyNoteBatch);
    }
    validate_segments(segments)?;
    validate_config(fallback)?;
    let mut seen_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(notes.len());
    let mut modified_count = 0_usize;
    let mut clamped_count = 0_usize;
    let mut folded_count = 0_usize;
    let mut pitch_class_histogram = BTreeMap::new();
    let mut active_pitch_classes = BTreeSet::new();

    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(ScaleSnapError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        let active_cfg = match lookup_segment_for_tick(segments, note.note_on_tick) {
            Some(seg) => &seg.config,
            None => fallback,
        };
        let item = evaluate_note(note, active_cfg)?;
        if item.was_modified {
            modified_count += 1;
        }
        if item.bias_clamped {
            clamped_count += 1;
        }
        if item.octave_folded {
            folded_count += 1;
        }
        *pitch_class_histogram
            .entry(item.snapped_degree_pc)
            .or_insert(0) += 1;
        active_pitch_classes.insert(item.snapped_degree_pc);
        results.push(item);
    }

    Ok(ScaleSnapBatchReport {
        results,
        modified_count,
        clamped_count,
        folded_count,
        pitch_class_histogram,
        active_pitch_classes,
    })
}

pub fn scale_degree_index(
    midi_note: u8,
    config: &ScaleSnapConfig,
) -> Result<Option<usize>, ScaleSnapError> {
    validate_config(config)?;
    if midi_note > MIDI_MAX_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote {
            note_id: 0,
            value: midi_note,
        });
    }
    let rel_pc = (midi_note + PITCH_CLASS_COUNT - config.root_pc) % PITCH_CLASS_COUNT;
    let base_mask = config.scale.interval_mask();
    if (base_mask & (1_u16 << rel_pc)) == 0 {
        return Ok(None);
    }
    let mut degree = 0_usize;
    for pc in 0..rel_pc {
        if (base_mask & (1_u16 << pc)) != 0 {
            degree += 1;
        }
    }
    Ok(Some(degree))
}

pub fn transpose_by_scale_degrees(
    midi_note: u8,
    degree_delta: i32,
    config: &ScaleSnapConfig,
) -> Result<u8, ScaleSnapError> {
    let allowed = allowed_notes_in_range(config)?;
    let snapped = snap_midi_note(midi_note, config)?;
    let cur_idx = allowed
        .iter()
        .position(|&candidate| candidate == snapped)
        .ok_or(ScaleSnapError::NoAllowedNoteInRange {
            min_note: config.min_note,
            max_note: config.max_note,
        })?;
    let max_idx = match i64::try_from(allowed.len().saturating_sub(1)) {
        Ok(val) => val,
        Err(_) => 0,
    };
    let cur_idx_i64 = match i64::try_from(cur_idx) {
        Ok(val) => val,
        Err(_) => 0,
    };
    let target_idx_i64 = (cur_idx_i64 + i64::from(degree_delta)).clamp(0, max_idx);
    let target_idx = match usize::try_from(target_idx_i64) {
        Ok(val) => val,
        Err(_) => 0,
    };
    allowed
        .get(target_idx)
        .copied()
        .ok_or(ScaleSnapError::NoAllowedNoteInRange {
            min_note: config.min_note,
            max_note: config.max_note,
        })
}

pub fn compute_bias_preservation_delta(results: &[ScaleSnapResultNote]) -> i64 {
    results
        .iter()
        .map(|item| {
            let target_pitch =
                i64::from(item.snapped_midi_note) + i64::from(item.applied_semitone_bias);
            i64::from(item.effective_pitch_semitones) - target_pitch
        })
        .sum()
}

#[cfg(test)]
mod tests;
