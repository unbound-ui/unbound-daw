use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_MIN_PITCH: u8 = 0;
const MIDI_MAX_PITCH: u8 = 127;
const SEMITONES_PER_OCTAVE: i16 = 12;
const MIN_VALID_OCTAVE: i8 = -1;
const MAX_VALID_OCTAVE: i8 = 9;
const MAX_CHORD_NOTES: usize = 16;
const MAX_EXACT_VOICE_LEADING_VOICES: usize = 6;
const MAX_SPREAD_OCTAVE_STEPS: u8 = 4;

const INTERVALS_MAJOR: &[u8] = &[0, 4, 7];
const INTERVALS_MINOR: &[u8] = &[0, 3, 7];
const INTERVALS_DIMINISHED: &[u8] = &[0, 3, 6];
const INTERVALS_AUGMENTED: &[u8] = &[0, 4, 8];
const INTERVALS_SUS2: &[u8] = &[0, 2, 7];
const INTERVALS_SUS4: &[u8] = &[0, 5, 7];
const INTERVALS_MAJOR7: &[u8] = &[0, 4, 7, 11];
const INTERVALS_MINOR7: &[u8] = &[0, 3, 7, 10];
const INTERVALS_DOMINANT7: &[u8] = &[0, 4, 7, 10];
const INTERVALS_HALF_DIMINISHED7: &[u8] = &[0, 3, 6, 10];
const INTERVALS_DIMINISHED7: &[u8] = &[0, 3, 6, 9];
const INTERVALS_MAJOR9: &[u8] = &[0, 4, 7, 11, 14];
const INTERVALS_MINOR9: &[u8] = &[0, 3, 7, 10, 14];
const INTERVALS_DOMINANT9: &[u8] = &[0, 4, 7, 10, 14];
const INTERVALS_ADD9: &[u8] = &[0, 4, 7, 14];
const INTERVALS_POWER5: &[u8] = &[0, 7];

const SCALE_MAJOR: &[u8] = &[0, 2, 4, 5, 7, 9, 11];
const SCALE_NATURAL_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 10];
const SCALE_HARMONIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 11];
const SCALE_MELODIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 9, 11];
const SCALE_DORIAN: &[u8] = &[0, 2, 3, 5, 7, 9, 10];
const SCALE_MIXOLYDIAN: &[u8] = &[0, 2, 4, 5, 7, 9, 10];
const SCALE_MAJOR_PENTATONIC: &[u8] = &[0, 2, 4, 7, 9];
const SCALE_MINOR_PENTATONIC: &[u8] = &[0, 3, 5, 7, 10];
const SCALE_BLUES: &[u8] = &[0, 3, 5, 6, 7, 10];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyNotes,
    TooManyNotes {
        count: usize,
        max: usize,
    },
    PitchOutOfRange {
        note: i16,
    },
    InvalidMidiRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidOctave {
        octave: i8,
    },
    InversionOutOfRange {
        inversion: usize,
        note_count: usize,
    },
    InsufficientNotesForVoicing {
        style_name: &'static str,
        required: usize,
        actual: usize,
    },
    InvalidSpreadSpan {
        span: u8,
    },
    NoValidVoiceLeadingCandidate,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNotes => write!(f, "和弦音高列表不能为空"),
            Self::TooManyNotes { count, max } => {
                write!(
                    f,
                    "和弦声部数量超出上限：当前 {} 个，最多允许 {} 个",
                    count, max
                )
            }
            Self::PitchOutOfRange { note } => {
                write!(
                    f,
                    "MIDI 音高 {} 超出合法范围 [{}..={}]",
                    note, MIDI_MIN_PITCH, MIDI_MAX_PITCH
                )
            }
            Self::InvalidMidiRange { min_note, max_note } => {
                write!(
                    f,
                    "非法 MIDI 音域边界：下限 {}，上限 {}（必须满足 0 <= 下限 <= 上限 <= 127）",
                    min_note, max_note
                )
            }
            Self::InvalidOctave { octave } => {
                write!(
                    f,
                    "八度编号 {} 超出合法范围 [{}..={}]",
                    octave, MIN_VALID_OCTAVE, MAX_VALID_OCTAVE
                )
            }
            Self::InversionOutOfRange {
                inversion,
                note_count,
            } => {
                write!(
                    f,
                    "转位阶数 {} 超出和弦音数 {} 的允许范围 [0..{}]",
                    inversion,
                    note_count,
                    note_count.saturating_sub(1)
                )
            }
            Self::InsufficientNotesForVoicing {
                style_name,
                required,
                actual,
            } => {
                write!(
                    f,
                    "声部排列「{}」至少需要 {} 个音符，当前仅有 {} 个",
                    style_name, required, actual
                )
            }
            Self::InvalidSpreadSpan { span } => {
                write!(
                    f,
                    "声部扩展目标跨度 {} 超出合法 MIDI 跨度上限 {}",
                    span, MIDI_MAX_PITCH
                )
            }
            Self::NoValidVoiceLeadingCandidate => {
                write!(
                    f,
                    "在当前音域与最大单声部跳跃约束下无法找到合法的声部进行方案"
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl PitchClass {
    pub fn from_midi(note: u8) -> Self {
        Self::from_semitone(i16::from(note))
    }

    pub fn from_semitone(semitone: i16) -> Self {
        match semitone.rem_euclid(SEMITONES_PER_OCTAVE) {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::C => 0,
            Self::CSharp => 1,
            Self::D => 2,
            Self::DSharp => 3,
            Self::E => 4,
            Self::F => 5,
            Self::FSharp => 6,
            Self::G => 7,
            Self::GSharp => 8,
            Self::A => 9,
            Self::ASharp => 10,
            Self::B => 11,
        }
    }

    pub fn transpose(self, semitones: i16) -> Self {
        Self::from_semitone(i16::from(self.as_u8()) + semitones)
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::C => "C音",
            Self::CSharp => "升C音",
            Self::D => "D音",
            Self::DSharp => "升D音",
            Self::E => "E音",
            Self::F => "F音",
            Self::FSharp => "升F音",
            Self::G => "G音",
            Self::GSharp => "升G音",
            Self::A => "A音",
            Self::ASharp => "升A音",
            Self::B => "B音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    Major9,
    Minor9,
    Dominant9,
    Add9,
    Power5,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => INTERVALS_MAJOR,
            Self::Minor => INTERVALS_MINOR,
            Self::Diminished => INTERVALS_DIMINISHED,
            Self::Augmented => INTERVALS_AUGMENTED,
            Self::Sus2 => INTERVALS_SUS2,
            Self::Sus4 => INTERVALS_SUS4,
            Self::Major7 => INTERVALS_MAJOR7,
            Self::Minor7 => INTERVALS_MINOR7,
            Self::Dominant7 => INTERVALS_DOMINANT7,
            Self::HalfDiminished7 => INTERVALS_HALF_DIMINISHED7,
            Self::Diminished7 => INTERVALS_DIMINISHED7,
            Self::Major9 => INTERVALS_MAJOR9,
            Self::Minor9 => INTERVALS_MINOR9,
            Self::Dominant9 => INTERVALS_DOMINANT9,
            Self::Add9 => INTERVALS_ADD9,
            Self::Power5 => INTERVALS_POWER5,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Major7 => "大七和弦",
            Self::Minor7 => "小七和弦",
            Self::Dominant7 => "属七和弦",
            Self::HalfDiminished7 => "半减七和弦",
            Self::Diminished7 => "减七和弦",
            Self::Major9 => "大九和弦",
            Self::Minor9 => "小九和弦",
            Self::Dominant9 => "属九和弦",
            Self::Add9 => "加九和弦",
            Self::Power5 => "强力五度和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicingStyle {
    Close,
    Open,
    Drop2,
    Drop3,
    Spread {
        min_span_semitones: u8,
        bass_drop_octaves: u8,
    },
}

impl VoicingStyle {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Close => "密集排列",
            Self::Open => "开放排列",
            Self::Drop2 => "第二声部下移排列",
            Self::Drop3 => "第三声部下移排列",
            Self::Spread { .. } => "声部扩展排列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashBassSpec {
    pub bass_pitch_class: PitchClass,
    pub preferred_octave: Option<i8>,
    pub remove_duplicate_pitch_class_in_upper: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Mixolydian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
}

impl ScaleKind {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => SCALE_MAJOR,
            Self::NaturalMinor => SCALE_NATURAL_MINOR,
            Self::HarmonicMinor => SCALE_HARMONIC_MINOR,
            Self::MelodicMinor => SCALE_MELODIC_MINOR,
            Self::Dorian => SCALE_DORIAN,
            Self::Mixolydian => SCALE_MIXOLYDIAN,
            Self::MajorPentatonic => SCALE_MAJOR_PENTATONIC,
            Self::MinorPentatonic => SCALE_MINOR_PENTATONIC,
            Self::Blues => SCALE_BLUES,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调音阶",
            Self::NaturalMinor => "自然小调音阶",
            Self::HarmonicMinor => "和声小调音阶",
            Self::MelodicMinor => "旋律小调音阶",
            Self::Dorian => "多利亚调式音阶",
            Self::Mixolydian => "混合利底亚调式音阶",
            Self::MajorPentatonic => "大调五声音阶",
            Self::MinorPentatonic => "小调五声音阶",
            Self::Blues => "蓝调音阶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleSnapDirection {
    Up,
    Down,
    Nearest { prefer_up_on_tie: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleLockSpec {
    pub root: PitchClass,
    pub kind: ScaleKind,
    pub direction: ScaleSnapDirection,
    pub deduplicate_after_snap: bool,
}

impl ScaleLockSpec {
    pub fn allowed_pitch_classes(self) -> BTreeSet<u8> {
        let root_val = self.root.as_u8();
        let mut allowed = BTreeSet::new();
        for &interval in self.kind.intervals() {
            allowed.insert((root_val + interval) % 12);
        }
        allowed
    }

    pub fn contains_midi(self, note: u8) -> bool {
        self.allowed_pitch_classes().contains(&(note % 12))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleSnapNoteResult {
    pub original_note: u8,
    pub snapped_note: u8,
    pub semitone_delta: i16,
    pub was_adjusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleLockReport {
    pub notes: Vec<u8>,
    pub adjustments: Vec<ScaleSnapNoteResult>,
    pub adjusted_count: usize,
    pub deduplicated_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeFoldPolicy {
    OctaveFoldThenClamp,
    WholeChordShiftThenFold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiRangeSpec {
    pub min_note: u8,
    pub max_note: u8,
    pub policy: RangeFoldPolicy,
}

impl MidiRangeSpec {
    pub fn new(min_note: u8, max_note: u8, policy: RangeFoldPolicy) -> Result<Self, SpecError> {
        if min_note > max_note || max_note > MIDI_MAX_PITCH {
            return Err(SpecError::InvalidMidiRange { min_note, max_note });
        }
        Ok(Self {
            min_note,
            max_note,
            policy,
        })
    }

    pub fn full_midi() -> Self {
        Self {
            min_note: MIDI_MIN_PITCH,
            max_note: MIDI_MAX_PITCH,
            policy: RangeFoldPolicy::WholeChordShiftThenFold,
        }
    }

    pub fn piano_standard() -> Self {
        Self {
            min_note: 21,
            max_note: 108,
            policy: RangeFoldPolicy::WholeChordShiftThenFold,
        }
    }

    pub fn validate(self) -> Result<(), SpecError> {
        if self.min_note > self.max_note || self.max_note > MIDI_MAX_PITCH {
            return Err(SpecError::InvalidMidiRange {
                min_note: self.min_note,
                max_note: self.max_note,
            });
        }
        Ok(())
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.min_note && note <= self.max_note
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeFoldReport {
    pub notes: Vec<u8>,
    pub whole_chord_octave_shift: i8,
    pub folded_note_count: usize,
    pub clamped_note_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub range: MidiRangeSpec,
    pub allow_voice_crossing: bool,
    pub max_single_voice_leap: Option<u8>,
    pub preserve_bass_pitch_class: Option<PitchClass>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceMovement {
    pub voice_index: usize,
    pub from_note: u8,
    pub to_note: u8,
    pub semitone_delta: i16,
    pub is_common_tone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingResult {
    pub target_notes: Vec<u8>,
    pub movements: Vec<VoiceMovement>,
    pub total_semitone_displacement: u32,
    pub max_single_leap: u8,
    pub common_tone_count: usize,
    pub average_displacement_hundredths: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicingRequest {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub base_octave: i8,
    pub inversion: usize,
    pub style: VoicingStyle,
    pub slash_bass: Option<SlashBassSpec>,
    pub scale_lock: Option<ScaleLockSpec>,
    pub previous_voicing: Option<Vec<u8>>,
    pub voice_leading: Option<VoiceLeadingConfig>,
    pub range: MidiRangeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingRealization {
    pub notes: Vec<u8>,
    pub pitch_classes: BTreeSet<u8>,
    pub octave_histogram: BTreeMap<i8, usize>,
    pub lowest_note: u8,
    pub highest_note: u8,
    pub span_semitones: u8,
    pub bass_pitch_class: PitchClass,
    pub applied_inversion: usize,
    pub scale_lock_report: Option<ScaleLockReport>,
    pub voice_leading_result: Option<VoiceLeadingResult>,
    pub range_fold_report: RangeFoldReport,
}

pub fn midi_note_octave(note: u8) -> i8 {
    (i16::from(note) / SEMITONES_PER_OCTAVE - 1) as i8
}

pub fn pitch_class_in_octave(pitch_class: PitchClass, octave: i8) -> Result<u8, SpecError> {
    if !(MIN_VALID_OCTAVE..=MAX_VALID_OCTAVE).contains(&octave) {
        return Err(SpecError::InvalidOctave { octave });
    }
    let raw = (i16::from(octave) + 1) * SEMITONES_PER_OCTAVE + i16::from(pitch_class.as_u8());
    if !(i16::from(MIDI_MIN_PITCH)..=i16::from(MIDI_MAX_PITCH)).contains(&raw) {
        return Err(SpecError::PitchOutOfRange { note: raw });
    }
    Ok(raw as u8)
}

pub fn build_root_position_notes(
    root: PitchClass,
    quality: ChordQuality,
    base_octave: i8,
) -> Result<Vec<i16>, SpecError> {
    if !(MIN_VALID_OCTAVE..=MAX_VALID_OCTAVE).contains(&base_octave) {
        return Err(SpecError::InvalidOctave {
            octave: base_octave,
        });
    }
    let base_midi = (i16::from(base_octave) + 1) * SEMITONES_PER_OCTAVE + i16::from(root.as_u8());
    let mut notes = Vec::new();
    for &interval in quality.intervals() {
        notes.push(base_midi + i16::from(interval));
    }
    Ok(notes)
}

pub fn apply_inversion(notes: &[i16], inversion: usize) -> Result<Vec<i16>, SpecError> {
    validate_note_count(notes.len())?;
    if inversion >= notes.len() {
        return Err(SpecError::InversionOutOfRange {
            inversion,
            note_count: notes.len(),
        });
    }
    let mut sorted = notes.to_vec();
    sorted.sort_unstable();
    for _ in 0..inversion {
        let lowest = sorted.remove(0);
        let mut raised = lowest + SEMITONES_PER_OCTAVE;
        if let Some(&highest) = sorted.last() {
            while raised <= highest {
                raised += SEMITONES_PER_OCTAVE;
            }
        }
        sorted.push(raised);
    }
    sorted.sort_unstable();
    Ok(sorted)
}

pub fn apply_voicing_style(notes: &[i16], style: VoicingStyle) -> Result<Vec<i16>, SpecError> {
    validate_note_count(notes.len())?;
    let mut sorted = notes.to_vec();
    sorted.sort_unstable();
    match style {
        VoicingStyle::Close => Ok(sorted),
        VoicingStyle::Open => {
            if sorted.len() < 3 {
                return Err(SpecError::InsufficientNotesForVoicing {
                    style_name: style.name_zh(),
                    required: 3,
                    actual: sorted.len(),
                });
            }
            let mut result = sorted;
            for idx in (1..result.len()).step_by(2) {
                result[idx] += SEMITONES_PER_OCTAVE;
            }
            result.sort_unstable();
            Ok(result)
        }
        VoicingStyle::Drop2 => {
            if sorted.len() < 3 {
                return Err(SpecError::InsufficientNotesForVoicing {
                    style_name: style.name_zh(),
                    required: 3,
                    actual: sorted.len(),
                });
            }
            let mut result = sorted;
            let drop_idx = result.len() - 2;
            result[drop_idx] -= SEMITONES_PER_OCTAVE;
            result.sort_unstable();
            Ok(result)
        }
        VoicingStyle::Drop3 => {
            if sorted.len() < 4 {
                return Err(SpecError::InsufficientNotesForVoicing {
                    style_name: style.name_zh(),
                    required: 4,
                    actual: sorted.len(),
                });
            }
            let mut result = sorted;
            let drop_idx = result.len() - 3;
            result[drop_idx] -= SEMITONES_PER_OCTAVE;
            result.sort_unstable();
            Ok(result)
        }
        VoicingStyle::Spread {
            min_span_semitones,
            bass_drop_octaves,
        } => {
            if min_span_semitones > MIDI_MAX_PITCH {
                return Err(SpecError::InvalidSpreadSpan {
                    span: min_span_semitones,
                });
            }
            let mut result = sorted;
            let clamped_drops = bass_drop_octaves.min(MAX_SPREAD_OCTAVE_STEPS);
            if clamped_drops > 0 && !result.is_empty() {
                result[0] -= i16::from(clamped_drops) * SEMITONES_PER_OCTAVE;
            }
            if result.len() >= 2 {
                let mut step = 0u8;
                while current_span(&result) < i16::from(min_span_semitones)
                    && step < MAX_SPREAD_OCTAVE_STEPS
                {
                    let len = result.len();
                    let start = len / 2;
                    for item in result.iter_mut().skip(start) {
                        *item += SEMITONES_PER_OCTAVE;
                    }
                    result.sort_unstable();
                    step += 1;
                }
            }
            result.sort_unstable();
            Ok(result)
        }
    }
}

pub fn apply_slash_bass(notes: &[i16], slash: SlashBassSpec) -> Result<Vec<i16>, SpecError> {
    validate_note_count(notes.len())?;
    let mut upper = notes.to_vec();
    upper.sort_unstable();
    let lowest_upper = upper[0];
    let target_pc = i16::from(slash.bass_pitch_class.as_u8());

    let bass_note = match slash.preferred_octave {
        Some(oct) => {
            let midi = pitch_class_in_octave(slash.bass_pitch_class, oct)?;
            i16::from(midi)
        }
        None => {
            let lowest_pc = lowest_upper.rem_euclid(SEMITONES_PER_OCTAVE);
            let mut delta = lowest_pc - target_pc;
            if delta <= 0 {
                delta += SEMITONES_PER_OCTAVE;
            }
            lowest_upper - delta
        }
    };

    if slash.remove_duplicate_pitch_class_in_upper {
        upper.retain(|&n| n.rem_euclid(SEMITONES_PER_OCTAVE) != target_pc);
    }

    let mut combined = Vec::with_capacity(upper.len() + 1);
    combined.push(bass_note);
    for note in upper {
        if note != bass_note {
            combined.push(note);
        }
    }
    validate_note_count(combined.len())?;
    combined.sort_unstable();
    Ok(combined)
}

pub fn fold_pitch_to_range(note: i16, range: MidiRangeSpec) -> Result<(u8, bool, bool), SpecError> {
    range.validate()?;
    let min_i = i16::from(range.min_note);
    let max_i = i16::from(range.max_note);
    if note >= min_i && note <= max_i {
        return Ok((note as u8, false, false));
    }

    let mut folded = note;
    let mut was_folded = false;
    while folded < min_i && folded + SEMITONES_PER_OCTAVE <= max_i {
        folded += SEMITONES_PER_OCTAVE;
        was_folded = true;
    }
    while folded > max_i && folded - SEMITONES_PER_OCTAVE >= min_i {
        folded -= SEMITONES_PER_OCTAVE;
        was_folded = true;
    }

    if folded >= min_i && folded <= max_i {
        return Ok((folded as u8, was_folded, false));
    }

    let target_pc = note.rem_euclid(SEMITONES_PER_OCTAVE);
    let mut best_in_range: Option<i16> = None;
    let mut best_dist = i16::MAX;
    for candidate in min_i..=max_i {
        if candidate.rem_euclid(SEMITONES_PER_OCTAVE) == target_pc {
            let dist = (candidate - note).abs();
            if dist < best_dist {
                best_dist = dist;
                best_in_range = Some(candidate);
            }
        }
    }
    if let Some(found) = best_in_range {
        return Ok((found as u8, true, false));
    }

    let clamped = folded.clamp(min_i, max_i);
    Ok((clamped as u8, was_folded, true))
}

pub fn fold_chord_to_range(
    notes: &[i16],
    range: MidiRangeSpec,
) -> Result<RangeFoldReport, SpecError> {
    validate_note_count(notes.len())?;
    range.validate()?;
    let mut working = notes.to_vec();
    working.sort_unstable();

    let min_i = i16::from(range.min_note);
    let max_i = i16::from(range.max_note);
    let mut whole_shift_octaves: i8 = 0;

    if range.policy == RangeFoldPolicy::WholeChordShiftThenFold {
        let low = working[0];
        let high = working[working.len() - 1];
        if high - low <= max_i - min_i {
            let mut shift = 0i16;
            if low < min_i {
                let needed = (min_i - low + SEMITONES_PER_OCTAVE - 1) / SEMITONES_PER_OCTAVE;
                if high + needed * SEMITONES_PER_OCTAVE <= max_i {
                    shift = needed;
                }
            } else if high > max_i {
                let needed = (high - max_i + SEMITONES_PER_OCTAVE - 1) / SEMITONES_PER_OCTAVE;
                if low - needed * SEMITONES_PER_OCTAVE >= min_i {
                    shift = -needed;
                }
            }
            if shift != 0 {
                whole_shift_octaves = shift as i8;
                let delta = shift * SEMITONES_PER_OCTAVE;
                for item in &mut working {
                    *item += delta;
                }
            }
        }
    }

    let mut folded_notes = Vec::with_capacity(working.len());
    let mut folded_note_count = 0usize;
    let mut clamped_note_count = 0usize;
    for note in working {
        let (final_note, was_folded, was_clamped) = fold_pitch_to_range(note, range)?;
        if was_folded {
            folded_note_count += 1;
        }
        if was_clamped {
            clamped_note_count += 1;
        }
        folded_notes.push(final_note);
    }
    folded_notes.sort_unstable();

    Ok(RangeFoldReport {
        notes: folded_notes,
        whole_chord_octave_shift: whole_shift_octaves,
        folded_note_count,
        clamped_note_count,
    })
}

pub fn snap_note_to_scale(
    note: u8,
    spec: ScaleLockSpec,
    range: MidiRangeSpec,
) -> Result<ScaleSnapNoteResult, SpecError> {
    range.validate()?;
    if note > MIDI_MAX_PITCH {
        return Err(SpecError::PitchOutOfRange {
            note: i16::from(note),
        });
    }
    let allowed = spec.allowed_pitch_classes();
    if allowed.contains(&(note % 12)) && range.contains(note) {
        return Ok(ScaleSnapNoteResult {
            original_note: note,
            snapped_note: note,
            semitone_delta: 0,
            was_adjusted: false,
        });
    }

    let note_i = i16::from(note);
    let min_i = i16::from(range.min_note);
    let max_i = i16::from(range.max_note);

    let up_candidate = (note_i.max(min_i)..=max_i)
        .find(|&cand| allowed.contains(&((cand.rem_euclid(SEMITONES_PER_OCTAVE)) as u8)));
    let down_candidate = (min_i..=note_i.min(max_i))
        .rev()
        .find(|&cand| allowed.contains(&((cand.rem_euclid(SEMITONES_PER_OCTAVE)) as u8)));

    let chosen = match spec.direction {
        ScaleSnapDirection::Up => up_candidate.or(down_candidate),
        ScaleSnapDirection::Down => down_candidate.or(up_candidate),
        ScaleSnapDirection::Nearest { prefer_up_on_tie } => match (down_candidate, up_candidate) {
            (Some(d), Some(u)) => {
                let dist_d = (note_i - d).abs();
                let dist_u = (u - note_i).abs();
                if dist_u < dist_d {
                    Some(u)
                } else if dist_d < dist_u {
                    Some(d)
                } else if prefer_up_on_tie {
                    Some(u)
                } else {
                    Some(d)
                }
            }
            (Some(d), None) => Some(d),
            (None, Some(u)) => Some(u),
            (None, None) => None,
        },
    };

    let snapped = match chosen {
        Some(val) => val as u8,
        None => note_i.clamp(min_i, max_i) as u8,
    };

    Ok(ScaleSnapNoteResult {
        original_note: note,
        snapped_note: snapped,
        semitone_delta: i16::from(snapped) - note_i,
        was_adjusted: snapped != note,
    })
}

pub fn lock_chord_to_scale(
    notes: &[u8],
    spec: ScaleLockSpec,
    range: MidiRangeSpec,
) -> Result<ScaleLockReport, SpecError> {
    validate_note_count(notes.len())?;
    range.validate()?;
    let mut adjustments = Vec::with_capacity(notes.len());
    let mut snapped_notes = Vec::with_capacity(notes.len());
    let mut adjusted_count = 0usize;

    for &note in notes {
        let res = snap_note_to_scale(note, spec, range)?;
        if res.was_adjusted {
            adjusted_count += 1;
        }
        snapped_notes.push(res.snapped_note);
        adjustments.push(res);
    }

    snapped_notes.sort_unstable();
    let before_dedup = snapped_notes.len();
    if spec.deduplicate_after_snap {
        snapped_notes.dedup();
    }
    let deduplicated_count = before_dedup - snapped_notes.len();

    Ok(ScaleLockReport {
        notes: snapped_notes,
        adjustments,
        adjusted_count,
        deduplicated_count,
    })
}

pub fn optimize_voice_leading(
    previous_notes: &[u8],
    target_notes: &[u8],
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingResult, SpecError> {
    validate_midi_notes(previous_notes)?;
    validate_midi_notes(target_notes)?;
    config.range.validate()?;

    let mut prev_sorted = previous_notes.to_vec();
    prev_sorted.sort_unstable();
    let mut target_sorted = target_notes.to_vec();
    target_sorted.sort_unstable();

    let target_pcs: Vec<PitchClass> = target_sorted
        .iter()
        .map(|&n| PitchClass::from_midi(n))
        .collect();

    if prev_sorted.len() == target_pcs.len() && target_pcs.len() <= MAX_EXACT_VOICE_LEADING_VOICES {
        let mut best: Option<VoiceLeadingResult> = None;
        let mut used = vec![false; target_pcs.len()];
        let mut current_perm = Vec::with_capacity(target_pcs.len());
        let mut unique_perms = BTreeSet::new();
        collect_unique_permutations(&target_pcs, &mut used, &mut current_perm, &mut unique_perms);

        for perm in unique_perms {
            if let Some(req_bass) = config.preserve_bass_pitch_class
                && perm[0] != req_bass
            {
                continue;
            }
            let mut per_voice_candidates: Vec<Vec<u8>> = Vec::with_capacity(perm.len());
            let mut feasible = true;
            for (idx, &pc) in perm.iter().enumerate() {
                let cands = nearest_pitch_class_candidates(prev_sorted[idx], pc, config.range, 3);
                if cands.is_empty() {
                    feasible = false;
                    break;
                }
                per_voice_candidates.push(cands);
            }
            if !feasible {
                continue;
            }
            let mut chosen = Vec::with_capacity(perm.len());
            search_voice_assignments(
                0,
                &prev_sorted,
                &per_voice_candidates,
                config,
                &mut chosen,
                &mut best,
            );
        }

        if let Some(result) = best {
            return Ok(result);
        }
        return Err(SpecError::NoValidVoiceLeadingCandidate);
    }

    let mut best: Option<VoiceLeadingResult> = None;
    let base_i16: Vec<i16> = target_sorted.iter().map(|&n| i16::from(n)).collect();
    for inv in 0..base_i16.len() {
        let inverted = apply_inversion(&base_i16, inv)?;
        for octave_shift in -5i16..=5i16 {
            let shifted: Vec<i16> = inverted
                .iter()
                .map(|&n| n + octave_shift * SEMITONES_PER_OCTAVE)
                .collect();
            let folded = fold_chord_to_range(&shifted, config.range)?;
            let candidate = folded.notes;
            if let Some(req_bass) = config.preserve_bass_pitch_class
                && PitchClass::from_midi(candidate[0]) != req_bass
            {
                continue;
            }
            if let Some(eval) = evaluate_general_voice_leading(&prev_sorted, &candidate, config) {
                update_best_voice_leading(&mut best, eval);
            }
        }
    }

    match best {
        Some(result) => Ok(result),
        None => Err(SpecError::NoValidVoiceLeadingCandidate),
    }
}

pub fn realize_chord_voicing(
    request: &ChordVoicingRequest,
) -> Result<VoicingRealization, SpecError> {
    request.range.validate()?;
    let root_notes = build_root_position_notes(request.root, request.quality, request.base_octave)?;
    let inverted = apply_inversion(&root_notes, request.inversion)?;
    let voiced = apply_voicing_style(&inverted, request.style)?;
    let with_bass = match request.slash_bass {
        Some(slash) => apply_slash_bass(&voiced, slash)?,
        None => voiced,
    };

    let mut range_fold_report = fold_chord_to_range(&with_bass, request.range)?;
    let mut current_notes = range_fold_report.notes.clone();

    let scale_lock_report = match request.scale_lock {
        Some(lock_spec) => {
            let report = lock_chord_to_scale(&current_notes, lock_spec, request.range)?;
            current_notes = report.notes.clone();
            Some(report)
        }
        None => None,
    };

    let voice_leading_result = match (&request.previous_voicing, &request.voice_leading) {
        (Some(prev), Some(vl_cfg)) => {
            let vl_res = optimize_voice_leading(prev, &current_notes, vl_cfg)?;
            current_notes = vl_res.target_notes.clone();
            let refold_i16: Vec<i16> = current_notes.iter().map(|&n| i16::from(n)).collect();
            range_fold_report = fold_chord_to_range(&refold_i16, request.range)?;
            current_notes = range_fold_report.notes.clone();
            Some(vl_res)
        }
        (Some(prev), None) => {
            let default_cfg = VoiceLeadingConfig {
                range: request.range,
                allow_voice_crossing: false,
                max_single_voice_leap: None,
                preserve_bass_pitch_class: request.slash_bass.map(|s| s.bass_pitch_class),
            };
            let vl_res = optimize_voice_leading(prev, &current_notes, &default_cfg)?;
            current_notes = vl_res.target_notes.clone();
            Some(vl_res)
        }
        _ => None,
    };

    current_notes.sort_unstable();
    validate_midi_notes(&current_notes)?;

    let mut pitch_classes = BTreeSet::new();
    let mut octave_histogram = BTreeMap::new();
    for &note in &current_notes {
        pitch_classes.insert(note % 12);
        let oct = midi_note_octave(note);
        *octave_histogram.entry(oct).or_insert(0) += 1;
    }

    let lowest_note = current_notes[0];
    let highest_note = current_notes[current_notes.len() - 1];
    let span_semitones = highest_note - lowest_note;
    let bass_pitch_class = PitchClass::from_midi(lowest_note);

    Ok(VoicingRealization {
        notes: current_notes,
        pitch_classes,
        octave_histogram,
        lowest_note,
        highest_note,
        span_semitones,
        bass_pitch_class,
        applied_inversion: request.inversion,
        scale_lock_report,
        voice_leading_result,
        range_fold_report,
    })
}

fn validate_note_count(len: usize) -> Result<(), SpecError> {
    if len == 0 {
        return Err(SpecError::EmptyNotes);
    }
    if len > MAX_CHORD_NOTES {
        return Err(SpecError::TooManyNotes {
            count: len,
            max: MAX_CHORD_NOTES,
        });
    }
    Ok(())
}

fn validate_midi_notes(notes: &[u8]) -> Result<(), SpecError> {
    validate_note_count(notes.len())?;
    for &note in notes {
        if note > MIDI_MAX_PITCH {
            return Err(SpecError::PitchOutOfRange {
                note: i16::from(note),
            });
        }
    }
    Ok(())
}

fn current_span(sorted_notes: &[i16]) -> i16 {
    if sorted_notes.len() < 2 {
        return 0;
    }
    sorted_notes[sorted_notes.len() - 1] - sorted_notes[0]
}

fn collect_unique_permutations(
    items: &[PitchClass],
    used: &mut [bool],
    current: &mut Vec<PitchClass>,
    out: &mut BTreeSet<Vec<PitchClass>>,
) {
    if current.len() == items.len() {
        out.insert(current.clone());
        return;
    }
    for idx in 0..items.len() {
        if used[idx] {
            continue;
        }
        used[idx] = true;
        current.push(items[idx]);
        collect_unique_permutations(items, used, current, out);
        current.pop();
        used[idx] = false;
    }
}

fn nearest_pitch_class_candidates(
    reference: u8,
    pc: PitchClass,
    range: MidiRangeSpec,
    limit: usize,
) -> Vec<u8> {
    let target_pc = pc.as_u8();
    let ref_i = i16::from(reference);
    let mut matches: Vec<(i16, u8)> = Vec::new();
    for note in range.min_note..=range.max_note {
        if note % 12 == target_pc {
            matches.push(((i16::from(note) - ref_i).abs(), note));
        }
    }
    matches.sort_unstable();
    matches.truncate(limit);
    matches.into_iter().map(|(_, n)| n).collect()
}

fn search_voice_assignments(
    depth: usize,
    prev_sorted: &[u8],
    per_voice_candidates: &[Vec<u8>],
    config: &VoiceLeadingConfig,
    chosen: &mut Vec<u8>,
    best: &mut Option<VoiceLeadingResult>,
) {
    if depth == prev_sorted.len() {
        let eval = build_paired_voice_leading(prev_sorted, chosen);
        update_best_voice_leading(best, eval);
        return;
    }

    for &cand in &per_voice_candidates[depth] {
        if !config.allow_voice_crossing
            && let Some(&last) = chosen.last()
            && cand < last
        {
            continue;
        }
        let leap = (i16::from(cand) - i16::from(prev_sorted[depth])).unsigned_abs() as u8;
        if let Some(max_leap) = config.max_single_voice_leap
            && leap > max_leap
        {
            continue;
        }
        chosen.push(cand);
        search_voice_assignments(
            depth + 1,
            prev_sorted,
            per_voice_candidates,
            config,
            chosen,
            best,
        );
        chosen.pop();
    }
}

fn build_paired_voice_leading(prev_sorted: &[u8], target: &[u8]) -> VoiceLeadingResult {
    let mut movements = Vec::with_capacity(target.len());
    let mut total_disp: u32 = 0;
    let mut max_leap: u8 = 0;
    let mut common_tones: usize = 0;

    for (idx, (&from_note, &to_note)) in prev_sorted.iter().zip(target.iter()).enumerate() {
        let delta = i16::from(to_note) - i16::from(from_note);
        let abs_delta = delta.unsigned_abs() as u8;
        total_disp += u32::from(abs_delta);
        if abs_delta > max_leap {
            max_leap = abs_delta;
        }
        let is_common = delta == 0;
        if is_common {
            common_tones += 1;
        }
        movements.push(VoiceMovement {
            voice_index: idx,
            from_note,
            to_note,
            semitone_delta: delta,
            is_common_tone: is_common,
        });
    }

    let mut target_notes = target.to_vec();
    target_notes.sort_unstable();
    let avg_hundredths = if target.is_empty() {
        0
    } else {
        (total_disp * 100) / (target.len() as u32)
    };

    VoiceLeadingResult {
        target_notes,
        movements,
        total_semitone_displacement: total_disp,
        max_single_leap: max_leap,
        common_tone_count: common_tones,
        average_displacement_hundredths: avg_hundredths,
    }
}

fn evaluate_general_voice_leading(
    prev_sorted: &[u8],
    candidate: &[u8],
    config: &VoiceLeadingConfig,
) -> Option<VoiceLeadingResult> {
    let mut movements = Vec::with_capacity(candidate.len());
    let mut total_disp: u32 = 0;
    let mut max_leap: u8 = 0;
    let mut common_tones: usize = 0;

    for (idx, &to_note) in candidate.iter().enumerate() {
        let mut nearest_prev = prev_sorted[0];
        let mut best_abs = (i16::from(to_note) - i16::from(nearest_prev)).abs();
        for &p in prev_sorted.iter().skip(1) {
            let d = (i16::from(to_note) - i16::from(p)).abs();
            if d < best_abs {
                best_abs = d;
                nearest_prev = p;
            }
        }
        let leap = best_abs as u8;
        if let Some(max_allowed) = config.max_single_voice_leap
            && leap > max_allowed
        {
            return None;
        }
        let delta = i16::from(to_note) - i16::from(nearest_prev);
        total_disp += u32::from(leap);
        if leap > max_leap {
            max_leap = leap;
        }
        let is_common = delta == 0;
        if is_common {
            common_tones += 1;
        }
        movements.push(VoiceMovement {
            voice_index: idx,
            from_note: nearest_prev,
            to_note,
            semitone_delta: delta,
            is_common_tone: is_common,
        });
    }

    let avg_hundredths = if candidate.is_empty() {
        0
    } else {
        (total_disp * 100) / (candidate.len() as u32)
    };

    Some(VoiceLeadingResult {
        target_notes: candidate.to_vec(),
        movements,
        total_semitone_displacement: total_disp,
        max_single_leap: max_leap,
        common_tone_count: common_tones,
        average_displacement_hundredths: avg_hundredths,
    })
}

fn update_best_voice_leading(best: &mut Option<VoiceLeadingResult>, candidate: VoiceLeadingResult) {
    let replace = match best {
        None => true,
        Some(current) => {
            if candidate.total_semitone_displacement != current.total_semitone_displacement {
                candidate.total_semitone_displacement < current.total_semitone_displacement
            } else if candidate.common_tone_count != current.common_tone_count {
                candidate.common_tone_count > current.common_tone_count
            } else if candidate.max_single_leap != current.max_single_leap {
                candidate.max_single_leap < current.max_single_leap
            } else {
                candidate.target_notes < current.target_notes
            }
        }
    };
    if replace {
        *best = Some(candidate);
    }
}

#[cfg(test)]
mod tests;
