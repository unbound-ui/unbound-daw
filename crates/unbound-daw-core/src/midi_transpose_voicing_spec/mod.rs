use std::fmt;

const MIDI_NOTE_MIN: u8 = 0;
const MIDI_NOTE_MAX: u8 = 127;
const SEMITONES_PER_OCTAVE: i16 = 12;
const DEFAULT_LOW_BOUND: u8 = 36;
const DEFAULT_HIGH_BOUND: u8 = 96;
const MIN_CHORD_NOTES: usize = 2;
const MAX_CHORD_NOTES: usize = 12;
const DROP2_MIN_NOTES: usize = 4;
const DROP3_MIN_NOTES: usize = 4;
const DROP24_MIN_NOTES: usize = 4;
const SPREAD_TRIAD_MIN_NOTES: usize = 3;
const MIN_TRANSPOSE_SEMITONES: i16 = -60;
const MAX_TRANSPOSE_SEMITONES: i16 = 60;
const MAX_INVERSION_ORDER: u8 = 8;
const LOW_INTERVAL_LIMIT_MIDI: u8 = 55;
const LOW_INTERVAL_MIN_SEMITONES: u8 = 5;
const MAX_GUARD_ITERATIONS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicingStyle {
    Close,
    Open,
    Drop2,
    Drop3,
    Drop2And4,
    SpreadTriad,
}

impl fmt::Display for VoicingStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Close => "密集排列",
            Self::Open => "开放排列",
            Self::Drop2 => "Drop-2",
            Self::Drop3 => "Drop-3",
            Self::Drop2And4 => "Drop-2&4",
            Self::SpreadTriad => "扩展三和弦",
        };
        f.write_str(label)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeGuardPolicy {
    Clamp,
    FoldOctave,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchRange {
    pub min: u8,
    pub max: u8,
}

impl PitchRange {
    pub fn new(min: u8, max: u8) -> Result<Self, TransposeVoicingError> {
        if min > MIDI_NOTE_MAX || max > MIDI_NOTE_MAX {
            return Err(TransposeVoicingError::RangeOutOfMidiBounds { min, max });
        }
        if min > max {
            return Err(TransposeVoicingError::InvalidRange { min, max });
        }
        Ok(Self { min, max })
    }

    pub fn default_piano() -> Self {
        Self {
            min: DEFAULT_LOW_BOUND,
            max: DEFAULT_HIGH_BOUND,
        }
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.min && note <= self.max
    }

    pub fn width_semitones(self) -> u8 {
        self.max.saturating_sub(self.min)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScaleConstraint {
    pitch_class_mask: u16,
}

impl ScaleConstraint {
    pub fn new(pitch_class_mask: u16) -> Result<Self, TransposeVoicingError> {
        let masked = pitch_class_mask & 0x0FFF;
        if masked == 0 {
            return Err(TransposeVoicingError::ZeroPitchClassMask);
        }
        Ok(Self {
            pitch_class_mask: masked,
        })
    }

    pub fn is_allowed(self, midi_note: u8) -> bool {
        let pc = midi_note % 12;
        (self.pitch_class_mask & (1_u16 << pc)) != 0
    }

    pub fn snap_nearest(self, raw_note: i16) -> i16 {
        let clamped = raw_note.clamp(i16::from(MIDI_NOTE_MIN), i16::from(MIDI_NOTE_MAX));
        let note_u8 = clamped as u8;
        if self.is_allowed(note_u8) {
            return clamped;
        }
        for delta in 1..=6_i16 {
            let down = clamped - delta;
            if down >= i16::from(MIDI_NOTE_MIN) && self.is_allowed(down as u8) {
                return down;
            }
            let up = clamped + delta;
            if up <= i16::from(MIDI_NOTE_MAX) && self.is_allowed(up as u8) {
                return up;
            }
        }
        clamped
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransposeVoicingError {
    EmptyChord,
    TooFewNotes {
        min: usize,
        actual: usize,
    },
    TooManyNotes {
        max: usize,
        actual: usize,
    },
    InvalidMidiNote {
        note: u8,
    },
    DuplicatePitchInChord {
        note: u8,
    },
    InvalidRange {
        min: u8,
        max: u8,
    },
    RangeOutOfMidiBounds {
        min: u8,
        max: u8,
    },
    TransposeOutOfRange {
        semitones: i16,
        min: i16,
        max: i16,
    },
    InvalidInversionOrder {
        order: u8,
        max: u8,
    },
    UnsupportedVoicingNoteCount {
        voicing: VoicingStyle,
        min: usize,
        actual: usize,
    },
    NoteOutOfRangeAfterTransform {
        original: u8,
        transformed: i16,
        min: u8,
        max: u8,
    },
    CannotFitIntoRange {
        note_count: usize,
        min: u8,
        max: u8,
    },
    ZeroPitchClassMask,
}

impl fmt::Display for TransposeVoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChord => f.write_str("和弦音符列表不能为空"),
            Self::TooFewNotes { min, actual } => {
                write!(f, "和弦音符数量不足：至少需要 {min} 个，实际为 {actual} 个")
            }
            Self::TooManyNotes { max, actual } => {
                write!(
                    f,
                    "和弦音符数量超出上限：最多支持 {max} 个，实际为 {actual} 个"
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音高编号：{note}（有效范围为 0..=127）")
            }
            Self::DuplicatePitchInChord { note } => {
                write!(f, "和弦中存在重复音高编号：{note}")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "无效的音域范围：下限 {min} 高于上限 {max}")
            }
            Self::RangeOutOfMidiBounds { min, max } => {
                write!(f, "音域范围超出 MIDI 标准边界：[{min}, {max}]")
            }
            Self::TransposeOutOfRange {
                semitones,
                min,
                max,
            } => {
                write!(
                    f,
                    "移调半音数超出允许范围：{semitones}（允许范围为 {min}..={max}）"
                )
            }
            Self::InvalidInversionOrder { order, max } => {
                write!(f, "转位阶数超出支持范围：{order}（最大支持 {max}）")
            }
            Self::UnsupportedVoicingNoteCount {
                voicing,
                min,
                actual,
            } => {
                write!(
                    f,
                    "声部排列模式 {voicing} 至少需要 {min} 个音符，实际为 {actual} 个"
                )
            }
            Self::NoteOutOfRangeAfterTransform {
                original,
                transformed,
                min,
                max,
            } => {
                write!(
                    f,
                    "变换后音符越界：原音高 {original}，目标音高 {transformed}，允许音域 [{min}, {max}]"
                )
            }
            Self::CannotFitIntoRange {
                note_count,
                min,
                max,
            } => {
                write!(
                    f,
                    "无法在音域 [{min}, {max}] 内无重复容纳 {note_count} 个和弦音"
                )
            }
            Self::ZeroPitchClassMask => f.write_str("音阶音级掩码不能为空"),
        }
    }
}

impl std::error::Error for TransposeVoicingError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransposeRequest {
    pub semitones: i16,
    pub range: PitchRange,
    pub policy: RangeGuardPolicy,
    pub scale: Option<ScaleConstraint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoicingRequest {
    pub style: VoicingStyle,
    pub inversion: u8,
    pub transpose_semitones: i16,
    pub range: PitchRange,
    pub policy: RangeGuardPolicy,
    pub preserve_bass: bool,
    pub scale: Option<ScaleConstraint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformAdjustment {
    pub original_note: u8,
    pub raw_note: i16,
    pub final_note: u8,
    pub was_guarded: bool,
    pub octave_shifts: i8,
    pub was_snapped_to_scale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicingMetrics {
    pub bass: u8,
    pub top: u8,
    pub span_semitones: u8,
    pub adjacent_intervals: Vec<u8>,
    pub min_interval: u8,
    pub max_interval: u8,
    pub low_interval_muddy: bool,
    pub center_midi_tenths: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicingResult {
    pub notes: Vec<u8>,
    pub bass_note: u8,
    pub top_note: u8,
    pub span_semitones: u8,
    pub style: VoicingStyle,
    pub inversion: u8,
    pub guarded_count: usize,
    pub low_interval_muddy: bool,
    pub adjustments: Vec<TransformAdjustment>,
}

pub fn validate_chord_notes(notes: &[u8]) -> Result<Vec<u8>, TransposeVoicingError> {
    if notes.is_empty() {
        return Err(TransposeVoicingError::EmptyChord);
    }
    if notes.len() < MIN_CHORD_NOTES {
        return Err(TransposeVoicingError::TooFewNotes {
            min: MIN_CHORD_NOTES,
            actual: notes.len(),
        });
    }
    if notes.len() > MAX_CHORD_NOTES {
        return Err(TransposeVoicingError::TooManyNotes {
            max: MAX_CHORD_NOTES,
            actual: notes.len(),
        });
    }
    let mut sorted = Vec::with_capacity(notes.len());
    for &note in notes {
        if note > MIDI_NOTE_MAX {
            return Err(TransposeVoicingError::InvalidMidiNote { note });
        }
        sorted.push(note);
    }
    sorted.sort_unstable();
    for pair in sorted.windows(2) {
        if pair[0] == pair[1] {
            return Err(TransposeVoicingError::DuplicatePitchInChord { note: pair[0] });
        }
    }
    Ok(sorted)
}

fn validate_range(range: PitchRange) -> Result<PitchRange, TransposeVoicingError> {
    PitchRange::new(range.min, range.max)
}

fn validate_transpose(semitones: i16) -> Result<(), TransposeVoicingError> {
    if semitones < MIN_TRANSPOSE_SEMITONES || semitones > MAX_TRANSPOSE_SEMITONES {
        return Err(TransposeVoicingError::TransposeOutOfRange {
            semitones,
            min: MIN_TRANSPOSE_SEMITONES,
            max: MAX_TRANSPOSE_SEMITONES,
        });
    }
    Ok(())
}

fn apply_range_guard(
    original: u8,
    raw_note: i16,
    range: PitchRange,
    policy: RangeGuardPolicy,
    was_snapped_to_scale: bool,
) -> Result<TransformAdjustment, TransposeVoicingError> {
    let min_i = i16::from(range.min);
    let max_i = i16::from(range.max);
    if raw_note >= min_i && raw_note <= max_i {
        return Ok(TransformAdjustment {
            original_note: original,
            raw_note,
            final_note: raw_note as u8,
            was_guarded: false,
            octave_shifts: 0,
            was_snapped_to_scale,
        });
    }
    match policy {
        RangeGuardPolicy::Reject => Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
            original,
            transformed: raw_note,
            min: range.min,
            max: range.max,
        }),
        RangeGuardPolicy::Clamp => {
            let final_note = raw_note.clamp(min_i, max_i) as u8;
            Ok(TransformAdjustment {
                original_note: original,
                raw_note,
                final_note,
                was_guarded: true,
                octave_shifts: 0,
                was_snapped_to_scale,
            })
        }
        RangeGuardPolicy::FoldOctave => {
            let mut candidate = raw_note;
            let mut shifts: i8 = 0;
            for _ in 0..MAX_GUARD_ITERATIONS {
                if candidate < min_i {
                    candidate += SEMITONES_PER_OCTAVE;
                    shifts = shifts.saturating_add(1);
                } else if candidate > max_i {
                    candidate -= SEMITONES_PER_OCTAVE;
                    shifts = shifts.saturating_sub(1);
                } else {
                    break;
                }
            }
            let final_note = candidate.clamp(min_i, max_i) as u8;
            Ok(TransformAdjustment {
                original_note: original,
                raw_note,
                final_note,
                was_guarded: true,
                octave_shifts: shifts,
                was_snapped_to_scale,
            })
        }
    }
}

pub fn transpose_notes(
    notes: &[u8],
    request: &TransposeRequest,
) -> Result<Vec<TransformAdjustment>, TransposeVoicingError> {
    let valid_range = validate_range(request.range)?;
    validate_transpose(request.semitones)?;
    if notes.is_empty() {
        return Err(TransposeVoicingError::EmptyChord);
    }
    let mut results = Vec::with_capacity(notes.len());
    for &note in notes {
        if note > MIDI_NOTE_MAX {
            return Err(TransposeVoicingError::InvalidMidiNote { note });
        }
        let shifted = i16::from(note) + request.semitones;
        let (target, snapped) = match request.scale {
            Some(scale) => {
                let s = scale.snap_nearest(shifted);
                (s, s != shifted)
            }
            None => (shifted, false),
        };
        let adj = apply_range_guard(note, target, valid_range, request.policy, snapped)?;
        results.push(adj);
    }
    Ok(results)
}

pub fn invert_chord(notes: &[u8], inversion: u8) -> Result<Vec<u8>, TransposeVoicingError> {
    let mut sorted = validate_chord_notes(notes)?;
    if inversion > MAX_INVERSION_ORDER {
        return Err(TransposeVoicingError::InvalidInversionOrder {
            order: inversion,
            max: MAX_INVERSION_ORDER,
        });
    }
    let count = sorted.len();
    let octave_lifts = (inversion as usize) / count;
    let rotations = (inversion as usize) % count;
    for _ in 0..rotations {
        let lowest = sorted.remove(0);
        let top = sorted.last().copied().unwrap_or(lowest);
        let mut raised = i16::from(lowest) + SEMITONES_PER_OCTAVE;
        while raised <= i16::from(top) {
            raised += SEMITONES_PER_OCTAVE;
        }
        if raised > i16::from(MIDI_NOTE_MAX) {
            return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                original: lowest,
                transformed: raised,
                min: MIDI_NOTE_MIN,
                max: MIDI_NOTE_MAX,
            });
        }
        sorted.push(raised as u8);
    }
    if octave_lifts > 0 {
        let lift_semitones = (octave_lifts as i16) * SEMITONES_PER_OCTAVE;
        for note in &mut sorted {
            let lifted = i16::from(*note) + lift_semitones;
            if lifted > i16::from(MIDI_NOTE_MAX) {
                return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                    original: *note,
                    transformed: lifted,
                    min: MIDI_NOTE_MIN,
                    max: MIDI_NOTE_MAX,
                });
            }
            *note = lifted as u8;
        }
    }
    Ok(sorted)
}

fn require_min_notes(
    style: VoicingStyle,
    min: usize,
    actual: usize,
) -> Result<(), TransposeVoicingError> {
    if actual < min {
        return Err(TransposeVoicingError::UnsupportedVoicingNoteCount {
            voicing: style,
            min,
            actual,
        });
    }
    Ok(())
}

pub fn apply_voicing(notes: &[u8], style: VoicingStyle) -> Result<Vec<u8>, TransposeVoicingError> {
    let mut voiced = validate_chord_notes(notes)?;
    let len = voiced.len();
    match style {
        VoicingStyle::Close => {
            let bass = voiced[0];
            for item in voiced.iter_mut().skip(1) {
                let mut current = i16::from(*item);
                while current - i16::from(bass) >= SEMITONES_PER_OCTAVE {
                    current -= SEMITONES_PER_OCTAVE;
                }
                if current < i16::from(bass) {
                    current += SEMITONES_PER_OCTAVE;
                }
                *item = current as u8;
            }
            voiced.sort_unstable();
        }
        VoicingStyle::Open => {
            let mut offset = 2_usize;
            while offset <= len {
                let idx = len - offset;
                let lowered = i16::from(voiced[idx]) - SEMITONES_PER_OCTAVE;
                if lowered >= i16::from(MIDI_NOTE_MIN) {
                    voiced[idx] = lowered as u8;
                } else {
                    let raised = i16::from(voiced[idx]) + SEMITONES_PER_OCTAVE;
                    if raised > i16::from(MIDI_NOTE_MAX) {
                        return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                            original: voiced[idx],
                            transformed: raised,
                            min: MIDI_NOTE_MIN,
                            max: MIDI_NOTE_MAX,
                        });
                    }
                    voiced[idx] = raised as u8;
                }
                offset += 2;
            }
            voiced.sort_unstable();
        }
        VoicingStyle::Drop2 => {
            require_min_notes(style, DROP2_MIN_NOTES, len)?;
            let idx = len - 2;
            let dropped = i16::from(voiced[idx]) - SEMITONES_PER_OCTAVE;
            if dropped < i16::from(MIDI_NOTE_MIN) {
                return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                    original: voiced[idx],
                    transformed: dropped,
                    min: MIDI_NOTE_MIN,
                    max: MIDI_NOTE_MAX,
                });
            }
            voiced[idx] = dropped as u8;
            voiced.sort_unstable();
        }
        VoicingStyle::Drop3 => {
            require_min_notes(style, DROP3_MIN_NOTES, len)?;
            let idx = len - 3;
            let dropped = i16::from(voiced[idx]) - SEMITONES_PER_OCTAVE;
            if dropped < i16::from(MIDI_NOTE_MIN) {
                return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                    original: voiced[idx],
                    transformed: dropped,
                    min: MIDI_NOTE_MIN,
                    max: MIDI_NOTE_MAX,
                });
            }
            voiced[idx] = dropped as u8;
            voiced.sort_unstable();
        }
        VoicingStyle::Drop2And4 => {
            require_min_notes(style, DROP24_MIN_NOTES, len)?;
            for step in [2_usize, 4_usize] {
                let idx = len - step;
                let dropped = i16::from(voiced[idx]) - SEMITONES_PER_OCTAVE;
                if dropped < i16::from(MIDI_NOTE_MIN) {
                    return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                        original: voiced[idx],
                        transformed: dropped,
                        min: MIDI_NOTE_MIN,
                        max: MIDI_NOTE_MAX,
                    });
                }
                voiced[idx] = dropped as u8;
            }
            voiced.sort_unstable();
        }
        VoicingStyle::SpreadTriad => {
            require_min_notes(style, SPREAD_TRIAD_MIN_NOTES, len)?;
            let idx = 1_usize;
            let raised = i16::from(voiced[idx]) + SEMITONES_PER_OCTAVE;
            if raised > i16::from(MIDI_NOTE_MAX) {
                return Err(TransposeVoicingError::NoteOutOfRangeAfterTransform {
                    original: voiced[idx],
                    transformed: raised,
                    min: MIDI_NOTE_MIN,
                    max: MIDI_NOTE_MAX,
                });
            }
            voiced[idx] = raised as u8;
            voiced.sort_unstable();
        }
    }
    Ok(voiced)
}

pub fn analyze_voicing(notes: &[u8]) -> Result<VoicingMetrics, TransposeVoicingError> {
    let sorted = validate_chord_notes(notes)?;
    let bass = sorted[0];
    let top = sorted[sorted.len() - 1];
    let span_semitones = top.saturating_sub(bass);
    let mut adjacent_intervals = Vec::with_capacity(sorted.len().saturating_sub(1));
    let mut min_interval = MIDI_NOTE_MAX;
    let mut max_interval = 0_u8;
    let mut low_interval_muddy = false;
    for pair in sorted.windows(2) {
        let interval = pair[1].saturating_sub(pair[0]);
        adjacent_intervals.push(interval);
        if interval < min_interval {
            min_interval = interval;
        }
        if interval > max_interval {
            max_interval = interval;
        }
        if pair[0] < LOW_INTERVAL_LIMIT_MIDI && interval < LOW_INTERVAL_MIN_SEMITONES {
            low_interval_muddy = true;
        }
    }
    let sum_notes: u32 = sorted.iter().map(|&n| u32::from(n)).sum();
    let count = sorted.len() as u32;
    let center_midi_tenths = ((sum_notes * 10 + count / 2) / count) as u16;
    Ok(VoicingMetrics {
        bass,
        top,
        span_semitones,
        adjacent_intervals,
        min_interval,
        max_interval,
        low_interval_muddy,
        center_midi_tenths,
    })
}

pub fn arrange_voicing(
    notes: &[u8],
    request: &VoicingRequest,
) -> Result<VoicingResult, TransposeVoicingError> {
    let valid_range = validate_range(request.range)?;
    validate_transpose(request.transpose_semitones)?;
    let base_sorted = validate_chord_notes(notes)?;
    if usize::from(valid_range.width_semitones()) + 1 < base_sorted.len() {
        return Err(TransposeVoicingError::CannotFitIntoRange {
            note_count: base_sorted.len(),
            min: valid_range.min,
            max: valid_range.max,
        });
    }
    let target_bass_pc = (i16::from(base_sorted[0]) + request.transpose_semitones)
        .rem_euclid(SEMITONES_PER_OCTAVE) as u8;

    let shifted_raw: Vec<i16> = base_sorted
        .iter()
        .map(|&n| i16::from(n) + request.transpose_semitones)
        .collect();
    let mut pre_guarded = Vec::with_capacity(shifted_raw.len());
    for (&orig, &raw) in base_sorted.iter().zip(shifted_raw.iter()) {
        let adj = apply_range_guard(orig, raw, valid_range, RangeGuardPolicy::FoldOctave, false)?;
        pre_guarded.push(adj.final_note);
    }

    let inverted = invert_chord(&pre_guarded, request.inversion)?;
    let voiced = apply_voicing(&inverted, request.style)?;

    let mut adjustments = Vec::with_capacity(voiced.len());
    let mut final_notes = Vec::with_capacity(voiced.len());
    let mut guarded_count = 0_usize;

    for (idx, &voiced_note) in voiced.iter().enumerate() {
        let orig = base_sorted.get(idx).copied().unwrap_or(voiced_note);
        let raw_i16 = i16::from(voiced_note);
        let (target, snapped) = match request.scale {
            Some(scale) => {
                let s = scale.snap_nearest(raw_i16);
                (s, s != raw_i16)
            }
            None => (raw_i16, false),
        };
        let adj = apply_range_guard(orig, target, valid_range, request.policy, snapped)?;
        if adj.was_guarded {
            guarded_count += 1;
        }
        final_notes.push(adj.final_note);
        adjustments.push(adj);
    }

    if request.preserve_bass {
        let min_i = i16::from(valid_range.min);
        let max_i = i16::from(valid_range.max);
        if let Some(bass_idx) = final_notes.iter().position(|&n| n % 12 == target_bass_pc) {
            let mut candidate = i16::from(final_notes[bass_idx]);
            let current_low = final_notes.iter().copied().min().unwrap_or(valid_range.min);
            while candidate >= i16::from(current_low) && candidate - SEMITONES_PER_OCTAVE >= min_i {
                candidate -= SEMITONES_PER_OCTAVE;
            }
            if candidate >= min_i && candidate <= max_i && candidate as u8 != final_notes[bass_idx]
            {
                final_notes[bass_idx] = candidate as u8;
                adjustments[bass_idx].final_note = candidate as u8;
                adjustments[bass_idx].was_guarded = true;
                guarded_count += 1;
            }
        }
    }

    final_notes.sort_unstable();
    for pair in final_notes.windows(2) {
        if pair[0] == pair[1] {
            return Err(TransposeVoicingError::CannotFitIntoRange {
                note_count: final_notes.len(),
                min: valid_range.min,
                max: valid_range.max,
            });
        }
    }

    let metrics = analyze_voicing(&final_notes)?;
    Ok(VoicingResult {
        notes: final_notes,
        bass_note: metrics.bass,
        top_note: metrics.top,
        span_semitones: metrics.span_semitones,
        style: request.style,
        inversion: request.inversion,
        guarded_count,
        low_interval_muddy: metrics.low_interval_muddy,
        adjustments,
    })
}

pub fn minimal_voice_leading_distance(
    source: &[u8],
    target: &[u8],
) -> Result<u32, TransposeVoicingError> {
    let s = validate_chord_notes(source)?;
    let t = validate_chord_notes(target)?;
    if s.len() == t.len() {
        let mut total = 0_u32;
        for (&a, &b) in s.iter().zip(t.iter()) {
            total += u32::from(a.abs_diff(b));
        }
        return Ok(total);
    }
    let mut total = 0_u32;
    for &b in &t {
        let best = s.iter().map(|&a| a.abs_diff(b)).min().unwrap_or(0);
        total += u32::from(best);
    }
    Ok(total)
}

#[cfg(test)]
mod tests;
