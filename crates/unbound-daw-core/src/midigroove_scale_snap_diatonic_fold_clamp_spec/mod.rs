use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SEMITONES_PER_OCTAVE: u8 = 12;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_STRENGTH_PERMILLE: u16 = 1000;

const INTERVALS_IONIAN: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const INTERVALS_AEOLIAN: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const INTERVALS_HARMONIC_MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];
const INTERVALS_MELODIC_MINOR: [u8; 7] = [0, 2, 3, 5, 7, 9, 11];
const INTERVALS_DORIAN: [u8; 7] = [0, 2, 3, 5, 7, 9, 10];
const INTERVALS_PHRYGIAN: [u8; 7] = [0, 1, 3, 5, 7, 8, 10];
const INTERVALS_LYDIAN: [u8; 7] = [0, 2, 4, 6, 7, 9, 11];
const INTERVALS_MIXOLYDIAN: [u8; 7] = [0, 2, 4, 5, 7, 9, 10];
const INTERVALS_LOCRIAN: [u8; 7] = [0, 1, 3, 5, 6, 8, 10];
const INTERVALS_MAJOR_PENTATONIC: [u8; 5] = [0, 2, 4, 7, 9];
const INTERVALS_MINOR_PENTATONIC: [u8; 5] = [0, 3, 5, 7, 10];
const INTERVALS_BLUES: [u8; 6] = [0, 3, 5, 6, 7, 10];
const INTERVALS_WHOLE_TONE: [u8; 6] = [0, 2, 4, 6, 8, 10];
const INTERVALS_CHROMATIC: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl PitchClass {
    pub fn from_semitone(semitone: u8) -> Result<Self, ScaleSnapError> {
        match semitone {
            0 => Ok(Self::C),
            1 => Ok(Self::Cs),
            2 => Ok(Self::D),
            3 => Ok(Self::Ds),
            4 => Ok(Self::E),
            5 => Ok(Self::F),
            6 => Ok(Self::Fs),
            7 => Ok(Self::G),
            8 => Ok(Self::Gs),
            9 => Ok(Self::A),
            10 => Ok(Self::As),
            11 => Ok(Self::B),
            other => Err(ScaleSnapError::InvalidPitchClass { value: other }),
        }
    }

    pub fn from_midi(note: u8) -> Result<Self, ScaleSnapError> {
        if note > MAX_MIDI_NOTE {
            return Err(ScaleSnapError::InvalidMidiNote { value: note });
        }
        Self::from_semitone(note % SEMITONES_PER_OCTAVE)
    }

    pub fn from_wrapped_i32(value: i32) -> Self {
        let modulo = value.rem_euclid(i32::from(SEMITONES_PER_OCTAVE)) as u8;
        match modulo {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn as_semitone(self) -> u8 {
        self as u8
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::C => "C（大调主音）",
            Self::Cs => "C#/Db",
            Self::D => "D",
            Self::Ds => "D#/Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#/Gb",
            Self::G => "G",
            Self::Gs => "G#/Ab",
            Self::A => "A",
            Self::As => "A#/Bb",
            Self::B => "B",
        }
    }

    pub fn transpose(self, semitones: i8) -> Self {
        let total = i32::from(self.as_semitone()) + i32::from(semitones);
        Self::from_wrapped_i32(total)
    }

    pub fn distance_up(self, target: Self) -> u8 {
        let raw = i16::from(target.as_semitone()) - i16::from(self.as_semitone());
        raw.rem_euclid(i16::from(SEMITONES_PER_OCTAVE)) as u8
    }

    pub fn distance_down(self, target: Self) -> u8 {
        let raw = i16::from(self.as_semitone()) - i16::from(target.as_semitone());
        raw.rem_euclid(i16::from(SEMITONES_PER_OCTAVE)) as u8
    }

    pub fn octave_fold_distance(self, target: Self) -> u8 {
        let up = self.distance_up(target);
        let down = self.distance_down(target);
        up.min(down)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleMode {
    IonianMajor,
    AeolianMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    WholeTone,
    Chromatic,
}

impl ScaleMode {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::IonianMajor => &INTERVALS_IONIAN,
            Self::AeolianMinor => &INTERVALS_AEOLIAN,
            Self::HarmonicMinor => &INTERVALS_HARMONIC_MINOR,
            Self::MelodicMinor => &INTERVALS_MELODIC_MINOR,
            Self::Dorian => &INTERVALS_DORIAN,
            Self::Phrygian => &INTERVALS_PHRYGIAN,
            Self::Lydian => &INTERVALS_LYDIAN,
            Self::Mixolydian => &INTERVALS_MIXOLYDIAN,
            Self::Locrian => &INTERVALS_LOCRIAN,
            Self::MajorPentatonic => &INTERVALS_MAJOR_PENTATONIC,
            Self::MinorPentatonic => &INTERVALS_MINOR_PENTATONIC,
            Self::Blues => &INTERVALS_BLUES,
            Self::WholeTone => &INTERVALS_WHOLE_TONE,
            Self::Chromatic => &INTERVALS_CHROMATIC,
        }
    }

    pub fn degree_count(self) -> usize {
        self.intervals().len()
    }

    pub fn step_pattern(self) -> Vec<u8> {
        let ints = self.intervals();
        let mut steps = Vec::with_capacity(ints.len());
        for idx in 0..ints.len() {
            let current = ints[idx];
            let next = if idx + 1 < ints.len() {
                ints[idx + 1]
            } else {
                SEMITONES_PER_OCTAVE
            };
            steps.push(next - current);
        }
        steps
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::IonianMajor => "自然大调",
            Self::AeolianMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::MajorPentatonic => "大调五声音阶",
            Self::MinorPentatonic => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音阶",
            Self::Chromatic => "十二平均律半音阶",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleDefinition {
    root: PitchClass,
    mode: Option<ScaleMode>,
    intervals: Vec<u8>,
}

impl ScaleDefinition {
    pub fn from_mode(root: PitchClass, mode: ScaleMode) -> Self {
        Self {
            root,
            mode: Some(mode),
            intervals: mode.intervals().to_vec(),
        }
    }

    pub fn from_custom(root: PitchClass, intervals: Vec<u8>) -> Result<Self, ScaleSnapError> {
        validate_custom_intervals(&intervals)?;
        Ok(Self {
            root,
            mode: None,
            intervals,
        })
    }

    pub fn root(&self) -> PitchClass {
        self.root
    }

    pub fn mode(&self) -> Option<ScaleMode> {
        self.mode
    }

    pub fn intervals(&self) -> &[u8] {
        &self.intervals
    }

    pub fn degree_count(&self) -> usize {
        self.intervals.len()
    }

    pub fn pitch_class_set(&self) -> BTreeSet<PitchClass> {
        let mut set = BTreeSet::new();
        for &offset in &self.intervals {
            let pc = PitchClass::from_wrapped_i32(
                i32::from(self.root.as_semitone()) + i32::from(offset),
            );
            set.insert(pc);
        }
        set
    }

    pub fn degree_of_pitch_class(&self, pc: PitchClass) -> Option<usize> {
        let offset = self.root.distance_up(pc);
        self.intervals.iter().position(|&v| v == offset)
    }

    pub fn contains_pitch_class(&self, pc: PitchClass) -> bool {
        self.degree_of_pitch_class(pc).is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapDirection {
    Nearest,
    Up,
    Down,
    FoldOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TieBreakPolicy {
    PreferUp,
    PreferDown,
    PreferRoot,
    PreserveOriginal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutOfRangePolicy {
    Clamp,
    OctaveFold,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBounds {
    pub min_note: u8,
    pub max_note: u8,
}

impl PitchBounds {
    pub fn full_midi() -> Self {
        Self {
            min_note: 0,
            max_note: MAX_MIDI_NOTE,
        }
    }

    pub fn new(min_note: u8, max_note: u8) -> Result<Self, ScaleSnapError> {
        if min_note > MAX_MIDI_NOTE {
            return Err(ScaleSnapError::InvalidMidiNote { value: min_note });
        }
        if max_note > MAX_MIDI_NOTE {
            return Err(ScaleSnapError::InvalidMidiNote { value: max_note });
        }
        if min_note > max_note {
            return Err(ScaleSnapError::InvalidPitchBounds { min_note, max_note });
        }
        Ok(Self { min_note, max_note })
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.min_note && note <= self.max_note
    }

    pub fn span(self) -> u8 {
        self.max_note - self.min_note
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapSpec {
    pub scale: ScaleDefinition,
    pub direction: SnapDirection,
    pub tie_break: TieBreakPolicy,
    pub bounds: PitchBounds,
    pub out_of_range: OutOfRangePolicy,
    pub strength_permille: u16,
}

impl SnapSpec {
    pub fn new(
        scale: ScaleDefinition,
        direction: SnapDirection,
        tie_break: TieBreakPolicy,
        bounds: PitchBounds,
        out_of_range: OutOfRangePolicy,
        strength_permille: u16,
    ) -> Result<Self, ScaleSnapError> {
        if strength_permille > MAX_STRENGTH_PERMILLE {
            return Err(ScaleSnapError::InvalidStrengthPermille {
                value: strength_permille,
            });
        }
        PitchBounds::new(bounds.min_note, bounds.max_note)?;
        Ok(Self {
            scale,
            direction,
            tie_break,
            bounds,
            out_of_range,
            strength_permille,
        })
    }

    pub fn full_strength(scale: ScaleDefinition) -> Self {
        Self {
            scale,
            direction: SnapDirection::Nearest,
            tie_break: TieBreakPolicy::PreferUp,
            bounds: PitchBounds::full_midi(),
            out_of_range: OutOfRangePolicy::OctaveFold,
            strength_permille: MAX_STRENGTH_PERMILLE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapAdjustmentReason {
    AlreadyInScale,
    SnappedUp,
    SnappedDown,
    TieBrokeUp,
    TieBrokeDown,
    TieBrokeRoot,
    TieBrokeOriginal,
    FoldedIntoRange,
    ClampedToBounds,
    BlendedByStrength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapResult {
    pub original_note: u8,
    pub snapped_note: u8,
    pub pitch_delta: i8,
    pub octave_shift: i8,
    pub degree_index: Option<usize>,
    pub in_scale_before: bool,
    pub in_scale_after: bool,
    pub folded: bool,
    pub clamped: bool,
    pub reason: SnapAdjustmentReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub event_id: u64,
    pub tick: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapBatchReport {
    pub events: Vec<MidiNoteEvent>,
    pub results: Vec<SnapResult>,
    pub moved_count: usize,
    pub unchanged_count: usize,
    pub folded_count: usize,
    pub clamped_count: usize,
    pub max_abs_delta: u8,
    pub degree_histogram: BTreeMap<usize, usize>,
    pub pitch_class_histogram: BTreeMap<u8, usize>,
    pub distinct_output_pitches: BTreeSet<u8>,
    pub reason_counts: BTreeMap<SnapAdjustmentReason, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleSnapError {
    InvalidMidiNote {
        value: u8,
    },
    InvalidPitchClass {
        value: u8,
    },
    EmptyCustomIntervals,
    RootIntervalMustBeZero {
        first: u8,
    },
    IntervalOutOfRange {
        value: u8,
    },
    IntervalsNotStrictlyAscending {
        prev: u8,
        current: u8,
    },
    InvalidPitchBounds {
        min_note: u8,
        max_note: u8,
    },
    InvalidStrengthPermille {
        value: u16,
    },
    NoteOutOfBounds {
        note: u8,
        min_note: u8,
        max_note: u8,
    },
    NoScalePitchInBounds {
        min_note: u8,
        max_note: u8,
    },
    DuplicateEventId {
        event_id: u64,
    },
    InvalidVelocity {
        value: u8,
    },
    InvalidChannel {
        value: u8,
    },
}

impl fmt::Display for ScaleSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { value } => {
                write!(f, "非法 MIDI 音高值：{value}，允许范围为 0..=127")
            }
            Self::InvalidPitchClass { value } => {
                write!(f, "非法音级半音值：{value}，允许范围为 0..=11")
            }
            Self::EmptyCustomIntervals => write!(f, "自定义调式音程表不能为空"),
            Self::RootIntervalMustBeZero { first } => {
                write!(f, "自定义调式首个音程必须为 0（根音），当前为 {first}")
            }
            Self::IntervalOutOfRange { value } => {
                write!(f, "自定义调式音程越界：{value}，允许范围为 0..=11")
            }
            Self::IntervalsNotStrictlyAscending { prev, current } => {
                write!(f, "自定义调式音程必须严格递增且去重：{prev} -> {current}")
            }
            Self::InvalidPitchBounds { min_note, max_note } => {
                write!(f, "非法音域边界：下界 {min_note} 大于上界 {max_note}")
            }
            Self::InvalidStrengthPermille { value } => {
                write!(f, "非法吸附强度千分比：{value}，允许范围为 0..=1000")
            }
            Self::NoteOutOfBounds {
                note,
                min_note,
                max_note,
            } => {
                write!(f, "音符音高 {note} 超出目标音域 [{min_note}, {max_note}]")
            }
            Self::NoScalePitchInBounds { min_note, max_note } => {
                write!(f, "目标音域 [{min_note}, {max_note}] 内不存在任何调内音高")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "批处理输入包含重复事件编号：{event_id}")
            }
            Self::InvalidVelocity { value } => {
                write!(f, "非法 MIDI 力度值：{value}，允许范围为 0..=127")
            }
            Self::InvalidChannel { value } => {
                write!(f, "非法 MIDI 通道号：{value}，允许范围为 0..=15")
            }
        }
    }
}

impl std::error::Error for ScaleSnapError {}

fn validate_custom_intervals(intervals: &[u8]) -> Result<(), ScaleSnapError> {
    if intervals.is_empty() {
        return Err(ScaleSnapError::EmptyCustomIntervals);
    }
    if intervals[0] != 0 {
        return Err(ScaleSnapError::RootIntervalMustBeZero {
            first: intervals[0],
        });
    }
    for &value in intervals {
        if value >= SEMITONES_PER_OCTAVE {
            return Err(ScaleSnapError::IntervalOutOfRange { value });
        }
    }
    for pair in intervals.windows(2) {
        if pair[1] <= pair[0] {
            return Err(ScaleSnapError::IntervalsNotStrictlyAscending {
                prev: pair[0],
                current: pair[1],
            });
        }
    }
    Ok(())
}

pub fn fold_note_into_bounds(note: u8, bounds: PitchBounds) -> Result<(u8, i8), ScaleSnapError> {
    if note > MAX_MIDI_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote { value: note });
    }
    PitchBounds::new(bounds.min_note, bounds.max_note)?;
    let mut current = i16::from(note);
    let min_v = i16::from(bounds.min_note);
    let max_v = i16::from(bounds.max_note);
    let mut shift: i8 = 0;
    let step = i16::from(SEMITONES_PER_OCTAVE);

    while current < min_v {
        if current + step > max_v {
            let clamped = bounds.min_note;
            return Ok((clamped, shift));
        }
        current += step;
        shift = shift.saturating_add(1);
    }

    while current > max_v {
        if current - step < min_v {
            let clamped = bounds.max_note;
            return Ok((clamped, shift));
        }
        current -= step;
        shift = shift.saturating_sub(1);
    }

    Ok((current as u8, shift))
}

pub fn clamp_note_into_bounds(note: u8, bounds: PitchBounds) -> Result<u8, ScaleSnapError> {
    if note > MAX_MIDI_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote { value: note });
    }
    PitchBounds::new(bounds.min_note, bounds.max_note)?;
    Ok(note.clamp(bounds.min_note, bounds.max_note))
}

pub fn is_note_in_scale(note: u8, scale: &ScaleDefinition) -> Result<bool, ScaleSnapError> {
    let pc = PitchClass::from_midi(note)?;
    Ok(scale.contains_pitch_class(pc))
}

pub fn degree_of_note(note: u8, scale: &ScaleDefinition) -> Result<Option<usize>, ScaleSnapError> {
    let pc = PitchClass::from_midi(note)?;
    Ok(scale.degree_of_pitch_class(pc))
}

pub fn build_scale_pitch_set(
    scale: &ScaleDefinition,
    bounds: PitchBounds,
) -> Result<BTreeSet<u8>, ScaleSnapError> {
    PitchBounds::new(bounds.min_note, bounds.max_note)?;
    let mut result = BTreeSet::new();
    for note in bounds.min_note..=bounds.max_note {
        let pc = PitchClass::from_midi(note)?;
        if scale.contains_pitch_class(pc) {
            result.insert(note);
        }
    }
    Ok(result)
}

fn find_nearest_lower(note: u8, scale_pitches: &BTreeSet<u8>) -> Option<u8> {
    scale_pitches.range(..=note).next_back().copied()
}

fn find_nearest_upper(note: u8, scale_pitches: &BTreeSet<u8>) -> Option<u8> {
    scale_pitches.range(note..).next().copied()
}

fn resolve_tie(
    original: u8,
    lower: u8,
    upper: u8,
    scale: &ScaleDefinition,
    policy: TieBreakPolicy,
) -> (u8, SnapAdjustmentReason) {
    match policy {
        TieBreakPolicy::PreferUp => (upper, SnapAdjustmentReason::TieBrokeUp),
        TieBreakPolicy::PreferDown => (lower, SnapAdjustmentReason::TieBrokeDown),
        TieBreakPolicy::PreserveOriginal => (original, SnapAdjustmentReason::TieBrokeOriginal),
        TieBreakPolicy::PreferRoot => {
            let lower_is_root = PitchClass::from_wrapped_i32(i32::from(lower)) == scale.root();
            let upper_is_root = PitchClass::from_wrapped_i32(i32::from(upper)) == scale.root();
            if upper_is_root && !lower_is_root {
                (upper, SnapAdjustmentReason::TieBrokeRoot)
            } else if lower_is_root && !upper_is_root {
                (lower, SnapAdjustmentReason::TieBrokeRoot)
            } else {
                (upper, SnapAdjustmentReason::TieBrokeUp)
            }
        }
    }
}

fn apply_strength_blend(original: u8, target: u8, strength_permille: u16) -> u8 {
    if strength_permille >= MAX_STRENGTH_PERMILLE || original == target {
        return target;
    }
    if strength_permille == 0 {
        return original;
    }
    let delta = i32::from(target) - i32::from(original);
    let numerator = delta * i32::from(strength_permille);
    let half = i32::from(MAX_STRENGTH_PERMILLE) / 2;
    let rounded = if numerator >= 0 {
        (numerator + half) / i32::from(MAX_STRENGTH_PERMILLE)
    } else {
        (numerator - half) / i32::from(MAX_STRENGTH_PERMILLE)
    };
    (i32::from(original) + rounded).clamp(0, i32::from(MAX_MIDI_NOTE)) as u8
}

pub fn snap_note(note: u8, spec: &SnapSpec) -> Result<SnapResult, ScaleSnapError> {
    if note > MAX_MIDI_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote { value: note });
    }
    if spec.strength_permille > MAX_STRENGTH_PERMILLE {
        return Err(ScaleSnapError::InvalidStrengthPermille {
            value: spec.strength_permille,
        });
    }
    PitchBounds::new(spec.bounds.min_note, spec.bounds.max_note)?;

    let in_scale_before = is_note_in_scale(note, &spec.scale)?;
    let mut working_note = note;
    let mut folded = false;
    let mut clamped = false;
    let mut octave_shift: i8 = 0;

    if !spec.bounds.contains(working_note) {
        match spec.out_of_range {
            OutOfRangePolicy::Reject => {
                return Err(ScaleSnapError::NoteOutOfBounds {
                    note,
                    min_note: spec.bounds.min_note,
                    max_note: spec.bounds.max_note,
                });
            }
            OutOfRangePolicy::Clamp => {
                working_note = clamp_note_into_bounds(working_note, spec.bounds)?;
                clamped = working_note != note;
            }
            OutOfRangePolicy::OctaveFold => {
                let (next_note, shift) = fold_note_into_bounds(working_note, spec.bounds)?;
                working_note = next_note;
                octave_shift = shift;
                folded = shift != 0;
                if !spec.bounds.contains(working_note) {
                    working_note = clamp_note_into_bounds(working_note, spec.bounds)?;
                    clamped = true;
                } else if shift == 0 && working_note != note {
                    clamped = true;
                }
            }
        }
    }

    if spec.direction == SnapDirection::FoldOnly {
        let final_note = apply_strength_blend(note, working_note, spec.strength_permille);
        let reason = if final_note != working_note {
            SnapAdjustmentReason::BlendedByStrength
        } else if folded {
            SnapAdjustmentReason::FoldedIntoRange
        } else if clamped {
            SnapAdjustmentReason::ClampedToBounds
        } else {
            SnapAdjustmentReason::AlreadyInScale
        };
        let in_scale_after = is_note_in_scale(final_note, &spec.scale)?;
        let degree_index = degree_of_note(final_note, &spec.scale)?;
        return Ok(SnapResult {
            original_note: note,
            snapped_note: final_note,
            pitch_delta: i8::try_from(i16::from(final_note) - i16::from(note)).unwrap_or(0),
            octave_shift,
            degree_index,
            in_scale_before,
            in_scale_after,
            folded,
            clamped,
            reason,
        });
    }

    let scale_pitches = build_scale_pitch_set(&spec.scale, spec.bounds)?;
    if scale_pitches.is_empty() {
        return Err(ScaleSnapError::NoScalePitchInBounds {
            min_note: spec.bounds.min_note,
            max_note: spec.bounds.max_note,
        });
    }

    let (target_note, mut reason) = if scale_pitches.contains(&working_note) {
        let base_reason = if folded {
            SnapAdjustmentReason::FoldedIntoRange
        } else if clamped {
            SnapAdjustmentReason::ClampedToBounds
        } else {
            SnapAdjustmentReason::AlreadyInScale
        };
        (working_note, base_reason)
    } else {
        let lower = find_nearest_lower(working_note, &scale_pitches);
        let upper = find_nearest_upper(working_note, &scale_pitches);
        match spec.direction {
            SnapDirection::Up => match (upper, lower) {
                (Some(u), _) => (u, SnapAdjustmentReason::SnappedUp),
                (None, Some(l)) => (l, SnapAdjustmentReason::SnappedDown),
                (None, None) => {
                    return Err(ScaleSnapError::NoScalePitchInBounds {
                        min_note: spec.bounds.min_note,
                        max_note: spec.bounds.max_note,
                    });
                }
            },
            SnapDirection::Down => match (lower, upper) {
                (Some(l), _) => (l, SnapAdjustmentReason::SnappedDown),
                (None, Some(u)) => (u, SnapAdjustmentReason::SnappedUp),
                (None, None) => {
                    return Err(ScaleSnapError::NoScalePitchInBounds {
                        min_note: spec.bounds.min_note,
                        max_note: spec.bounds.max_note,
                    });
                }
            },
            SnapDirection::Nearest => match (lower, upper) {
                (Some(l), Some(u)) => {
                    let dist_down = working_note - l;
                    let dist_up = u - working_note;
                    if dist_down < dist_up {
                        (l, SnapAdjustmentReason::SnappedDown)
                    } else if dist_up < dist_down {
                        (u, SnapAdjustmentReason::SnappedUp)
                    } else {
                        resolve_tie(working_note, l, u, &spec.scale, spec.tie_break)
                    }
                }
                (Some(l), None) => (l, SnapAdjustmentReason::SnappedDown),
                (None, Some(u)) => (u, SnapAdjustmentReason::SnappedUp),
                (None, None) => {
                    return Err(ScaleSnapError::NoScalePitchInBounds {
                        min_note: spec.bounds.min_note,
                        max_note: spec.bounds.max_note,
                    });
                }
            },
            SnapDirection::FoldOnly => (working_note, SnapAdjustmentReason::AlreadyInScale),
        }
    };

    let final_note =
        if spec.strength_permille < MAX_STRENGTH_PERMILLE && target_note != working_note {
            let blended = apply_strength_blend(working_note, target_note, spec.strength_permille);
            if blended != target_note {
                reason = SnapAdjustmentReason::BlendedByStrength;
            }
            blended
        } else {
            target_note
        };

    let in_scale_after = is_note_in_scale(final_note, &spec.scale)?;
    let degree_index = degree_of_note(final_note, &spec.scale)?;
    let pitch_delta = i8::try_from(i16::from(final_note) - i16::from(note)).unwrap_or(0);

    Ok(SnapResult {
        original_note: note,
        snapped_note: final_note,
        pitch_delta,
        octave_shift,
        degree_index,
        in_scale_before,
        in_scale_after,
        folded,
        clamped,
        reason,
    })
}

pub fn transpose_diatonic(
    note: u8,
    degree_steps: i32,
    scale: &ScaleDefinition,
    bounds: PitchBounds,
    out_of_range: OutOfRangePolicy,
) -> Result<u8, ScaleSnapError> {
    if note > MAX_MIDI_NOTE {
        return Err(ScaleSnapError::InvalidMidiNote { value: note });
    }
    PitchBounds::new(bounds.min_note, bounds.max_note)?;

    let full_spec = SnapSpec::full_strength(scale.clone());
    let base_note = snap_note(note, &full_spec)?.snapped_note;
    let base_pc = PitchClass::from_midi(base_note)?;
    let base_degree = match scale.degree_of_pitch_class(base_pc) {
        Some(idx) => idx as i32,
        None => {
            return Err(ScaleSnapError::NoScalePitchInBounds {
                min_note: bounds.min_note,
                max_note: bounds.max_note,
            });
        }
    };

    let degree_count = scale.degree_count() as i32;
    let base_octave = i32::from(base_note / SEMITONES_PER_OCTAVE);
    let root_semitone = i32::from(scale.root().as_semitone());
    let base_offset = i32::from(base_pc.as_semitone()) - root_semitone;
    let adjusted_octave = if base_offset < 0 {
        base_octave - 1
    } else {
        base_octave
    };

    let target_total_degree = base_degree + degree_steps;
    let octave_delta = target_total_degree.div_euclid(degree_count);
    let degree_mod = target_total_degree.rem_euclid(degree_count) as usize;
    let target_semitone_offset = i32::from(scale.intervals()[degree_mod]);
    let raw_note = (adjusted_octave + octave_delta) * i32::from(SEMITONES_PER_OCTAVE)
        + root_semitone
        + target_semitone_offset;

    if raw_note < i32::from(bounds.min_note) || raw_note > i32::from(bounds.max_note) {
        match out_of_range {
            OutOfRangePolicy::Reject => {
                let clamped_report = raw_note.clamp(0, 255) as u8;
                Err(ScaleSnapError::NoteOutOfBounds {
                    note: clamped_report,
                    min_note: bounds.min_note,
                    max_note: bounds.max_note,
                })
            }
            OutOfRangePolicy::Clamp => {
                Ok(raw_note.clamp(i32::from(bounds.min_note), i32::from(bounds.max_note)) as u8)
            }
            OutOfRangePolicy::OctaveFold => {
                let mut current = raw_note;
                let min_v = i32::from(bounds.min_note);
                let max_v = i32::from(bounds.max_note);
                let step = i32::from(SEMITONES_PER_OCTAVE);
                while current < min_v && current + step <= max_v {
                    current += step;
                }
                while current > max_v && current - step >= min_v {
                    current -= step;
                }
                Ok(current.clamp(min_v, max_v) as u8)
            }
        }
    } else {
        Ok(raw_note as u8)
    }
}

pub fn snap_batch(
    events: &[MidiNoteEvent],
    spec: &SnapSpec,
) -> Result<SnapBatchReport, ScaleSnapError> {
    let mut seen_ids = BTreeSet::new();
    let mut out_events = Vec::with_capacity(events.len());
    let mut results = Vec::with_capacity(events.len());
    let mut degree_histogram = BTreeMap::new();
    let mut pitch_class_histogram = BTreeMap::new();
    let mut distinct_output_pitches = BTreeSet::new();
    let mut reason_counts = BTreeMap::new();

    let mut moved_count: usize = 0;
    let mut unchanged_count: usize = 0;
    let mut folded_count: usize = 0;
    let mut clamped_count: usize = 0;
    let mut max_abs_delta: u8 = 0;

    for ev in events {
        if !seen_ids.insert(ev.event_id) {
            return Err(ScaleSnapError::DuplicateEventId {
                event_id: ev.event_id,
            });
        }
        if ev.velocity > MAX_MIDI_VELOCITY {
            return Err(ScaleSnapError::InvalidVelocity { value: ev.velocity });
        }
        if ev.channel > MAX_MIDI_CHANNEL {
            return Err(ScaleSnapError::InvalidChannel { value: ev.channel });
        }

        let res = snap_note(ev.pitch, spec)?;
        let mut snapped_ev = *ev;
        snapped_ev.pitch = res.snapped_note;
        out_events.push(snapped_ev);

        if res.snapped_note == res.original_note {
            unchanged_count += 1;
        } else {
            moved_count += 1;
        }
        if res.folded {
            folded_count += 1;
        }
        if res.clamped {
            clamped_count += 1;
        }
        let abs_delta = res.pitch_delta.unsigned_abs();
        if abs_delta > max_abs_delta {
            max_abs_delta = abs_delta;
        }
        if let Some(deg) = res.degree_index {
            *degree_histogram.entry(deg).or_insert(0) += 1;
        }
        let out_pc = res.snapped_note % SEMITONES_PER_OCTAVE;
        *pitch_class_histogram.entry(out_pc).or_insert(0) += 1;
        distinct_output_pitches.insert(res.snapped_note);
        *reason_counts.entry(res.reason).or_insert(0) += 1;

        results.push(res);
    }

    Ok(SnapBatchReport {
        events: out_events,
        results,
        moved_count,
        unchanged_count,
        folded_count,
        clamped_count,
        max_abs_delta,
        degree_histogram,
        pitch_class_histogram,
        distinct_output_pitches,
        reason_counts,
    })
}

#[cfg(test)]
mod tests;
