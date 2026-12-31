use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_KEY_FIFTHS: i8 = -7;
const MAX_KEY_FIFTHS: i8 = 7;
const FIFTHS_ENHARMONIC_CYCLE: i8 = 12;
const MIN_ALTER_OFFSET: i8 = -2;
const MAX_ALTER_OFFSET: i8 = 2;
const MIN_MIDI_PITCH: i16 = 0;
const MAX_MIDI_PITCH: i16 = 127;
const DIATONIC_STEP_COUNT: i32 = 7;
const CHROMATIC_OCTAVE_SEMITONES: i32 = 12;

const SHARP_ORDER: [DiatonicStep; 7] = [
    DiatonicStep::F,
    DiatonicStep::C,
    DiatonicStep::G,
    DiatonicStep::D,
    DiatonicStep::A,
    DiatonicStep::E,
    DiatonicStep::B,
];

const FLAT_ORDER: [DiatonicStep; 7] = [
    DiatonicStep::B,
    DiatonicStep::E,
    DiatonicStep::A,
    DiatonicStep::D,
    DiatonicStep::G,
    DiatonicStep::C,
    DiatonicStep::F,
];

const MAJOR_TONICS_SHARP: [(DiatonicStep, Accidental); 8] = [
    (DiatonicStep::C, Accidental::Natural),
    (DiatonicStep::G, Accidental::Natural),
    (DiatonicStep::D, Accidental::Natural),
    (DiatonicStep::A, Accidental::Natural),
    (DiatonicStep::E, Accidental::Natural),
    (DiatonicStep::B, Accidental::Natural),
    (DiatonicStep::F, Accidental::Sharp),
    (DiatonicStep::C, Accidental::Sharp),
];

const MAJOR_TONICS_FLAT: [(DiatonicStep, Accidental); 7] = [
    (DiatonicStep::F, Accidental::Natural),
    (DiatonicStep::B, Accidental::Flat),
    (DiatonicStep::E, Accidental::Flat),
    (DiatonicStep::A, Accidental::Flat),
    (DiatonicStep::D, Accidental::Flat),
    (DiatonicStep::G, Accidental::Flat),
    (DiatonicStep::C, Accidental::Flat),
];

const MINOR_TONICS_SHARP: [(DiatonicStep, Accidental); 8] = [
    (DiatonicStep::A, Accidental::Natural),
    (DiatonicStep::E, Accidental::Natural),
    (DiatonicStep::B, Accidental::Natural),
    (DiatonicStep::F, Accidental::Sharp),
    (DiatonicStep::C, Accidental::Sharp),
    (DiatonicStep::G, Accidental::Sharp),
    (DiatonicStep::D, Accidental::Sharp),
    (DiatonicStep::A, Accidental::Sharp),
];

const MINOR_TONICS_FLAT: [(DiatonicStep, Accidental); 7] = [
    (DiatonicStep::D, Accidental::Natural),
    (DiatonicStep::G, Accidental::Natural),
    (DiatonicStep::C, Accidental::Natural),
    (DiatonicStep::F, Accidental::Natural),
    (DiatonicStep::B, Accidental::Flat),
    (DiatonicStep::E, Accidental::Flat),
    (DiatonicStep::A, Accidental::Flat),
];

const ALL_STEPS: [DiatonicStep; 7] = [
    DiatonicStep::C,
    DiatonicStep::D,
    DiatonicStep::E,
    DiatonicStep::F,
    DiatonicStep::G,
    DiatonicStep::A,
    DiatonicStep::B,
];

const ALL_ACCIDENTALS: [Accidental; 5] = [
    Accidental::Natural,
    Accidental::Sharp,
    Accidental::Flat,
    Accidental::DoubleSharp,
    Accidental::DoubleFlat,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranspositionSpecError {
    InvalidKeyFifths(i8),
    InvalidAlterOffset(i8),
    InvalidMidiPitch(i16),
    InvalidMeasureNumber(u32),
    UnsupportedStepLetter(char),
    ExcessiveKeyAccidentals { target_fifths: i8, max_allowed: i8 },
    NoEnharmonicCandidate(u8),
}

impl fmt::Display for TranspositionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeyFifths(v) => {
                write!(f, "调号五度圈索引超出有效范围（-7..=7）：{}", v)
            }
            Self::InvalidAlterOffset(v) => {
                write!(f, "变音偏移量超出有效范围（-2..=2）：{}", v)
            }
            Self::InvalidMidiPitch(v) => {
                write!(f, "MIDI 音高超出有效范围（0..=127）：{}", v)
            }
            Self::InvalidMeasureNumber(m) => {
                write!(f, "小节号必须从 1 开始，当前值：{}", m)
            }
            Self::UnsupportedStepLetter(ch) => {
                write!(f, "不支持的自然音级字母：{}", ch)
            }
            Self::ExcessiveKeyAccidentals {
                target_fifths,
                max_allowed,
            } => {
                write!(
                    f,
                    "移调后调号五度圈索引 {} 超出允许上限 ±{}，且未启用等音简化",
                    target_fifths, max_allowed
                )
            }
            Self::NoEnharmonicCandidate(midi) => {
                write!(f, "MIDI 音高 {} 未找到满足约束的等音拼写候选", midi)
            }
        }
    }
}

impl Error for TranspositionSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicStep {
    pub fn index(self) -> usize {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx % 7 {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn base_semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }

    pub fn from_letter(ch: char) -> Result<Self, TranspositionSpecError> {
        match ch.to_ascii_uppercase() {
            'C' => Ok(Self::C),
            'D' => Ok(Self::D),
            'E' => Ok(Self::E),
            'F' => Ok(Self::F),
            'G' => Ok(Self::G),
            'A' => Ok(Self::A),
            'B' => Ok(Self::B),
            other => Err(TranspositionSpecError::UnsupportedStepLetter(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_offset(offset: i8) -> Result<Self, TranspositionSpecError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            other => Err(TranspositionSpecError::InvalidAlterOffset(other)),
        }
    }

    pub fn ascii_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn unicode_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "𝄫",
            Self::Flat => "♭",
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::DoubleSharp => "𝄪",
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, TranspositionSpecError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(TranspositionSpecError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn has_sharps(self) -> bool {
        self.fifths > 0
    }

    pub fn has_flats(self) -> bool {
        self.fifths < 0
    }

    pub fn accidental_for_step(self, step: DiatonicStep) -> Accidental {
        if self.fifths > 0 {
            let count = self.fifths as usize;
            let mut idx = 0;
            while idx < count && idx < SHARP_ORDER.len() {
                if SHARP_ORDER[idx] == step {
                    return Accidental::Sharp;
                }
                idx += 1;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            let mut idx = 0;
            while idx < count && idx < FLAT_ORDER.len() {
                if FLAT_ORDER[idx] == step {
                    return Accidental::Flat;
                }
                idx += 1;
            }
        }
        Accidental::Natural
    }

    pub fn tonic_spelling(self) -> (DiatonicStep, Accidental) {
        if self.fifths >= 0 {
            let idx = self.fifths as usize;
            match self.mode {
                KeyMode::Major => MAJOR_TONICS_SHARP[idx.min(7)],
                KeyMode::Minor => MINOR_TONICS_SHARP[idx.min(7)],
            }
        } else {
            let idx = (-self.fifths - 1) as usize;
            match self.mode {
                KeyMode::Major => MAJOR_TONICS_FLAT[idx.min(6)],
                KeyMode::Minor => MINOR_TONICS_FLAT[idx.min(6)],
            }
        }
    }

    pub fn display_name_zh(self) -> String {
        let (step, acc) = self.tonic_spelling();
        let mode_label = match self.mode {
            KeyMode::Major => "大调",
            KeyMode::Minor => "小调",
        };
        format!("{}{} {}", step.label(), acc.ascii_symbol(), mode_label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpelledPitch {
    pub step: DiatonicStep,
    pub alter: Accidental,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(step: DiatonicStep, alter: Accidental, octave: i8) -> Self {
        Self {
            step,
            alter,
            octave,
        }
    }

    pub fn semitone_abs(self) -> i32 {
        (i32::from(self.octave) + 1) * CHROMATIC_OCTAVE_SEMITONES
            + i32::from(self.step.base_semitone())
            + i32::from(self.alter.semitone_offset())
    }

    pub fn pitch_class(self) -> u8 {
        self.semitone_abs().rem_euclid(CHROMATIC_OCTAVE_SEMITONES) as u8
    }

    pub fn to_midi(self) -> Result<u8, TranspositionSpecError> {
        let raw = self.semitone_abs();
        if raw < i32::from(MIN_MIDI_PITCH) || raw > i32::from(MAX_MIDI_PITCH) {
            return Err(TranspositionSpecError::InvalidMidiPitch(raw as i16));
        }
        Ok(raw as u8)
    }

    pub fn display_code(self) -> String {
        format!(
            "{}{}{}",
            self.step.label(),
            self.alter.ascii_symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranspositionInstrument {
    ConcertC,
    Bb,
    Eb,
    F,
    A,
}

impl TranspositionInstrument {
    pub fn fifths_delta_to_written(self) -> i8 {
        match self {
            Self::ConcertC => 0,
            Self::Bb => 2,
            Self::Eb => 3,
            Self::F => 1,
            Self::A => -3,
        }
    }

    pub fn semitone_delta_to_written(self) -> i32 {
        match self {
            Self::ConcertC => 0,
            Self::Bb => 2,
            Self::Eb => 9,
            Self::F => 7,
            Self::A => 3,
        }
    }

    pub fn diatonic_step_delta_to_written(self) -> i32 {
        match self {
            Self::ConcertC => 0,
            Self::Bb => 1,
            Self::Eb => 5,
            Self::F => 4,
            Self::A => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConcertC => "C 调实音",
            Self::Bb => "Bb 调移调乐器",
            Self::Eb => "Eb 调移调乐器",
            Self::F => "F 调移调乐器",
            Self::A => "A 调移调乐器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranspositionDirection {
    ConcertToWritten,
    WrittenToConcert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEnharmonicPolicy {
    StrictRange,
    SimplifyToRange,
    PreferFlatsAtTie,
    PreferSharpsAtTie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposedKeyResult {
    pub source_key: KeySignature,
    pub target_key: KeySignature,
    pub raw_fifths: i8,
    pub enharmonic_simplified: bool,
    pub enharmonic_shift_fifths: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnharmonicPreference {
    AutoByKey,
    PreferSharps,
    PreferFlats,
    PreserveDiatonicInterval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnharmonicCandidate {
    pub pitch: SpelledPitch,
    pub score: i32,
    pub matches_key: bool,
    pub uses_double_accidental: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNoteInput {
    pub note_id: u32,
    pub measure: u32,
    pub beat_tick: u32,
    pub voice: u8,
    pub pitch: SpelledPitch,
    pub tied_from_prev: bool,
    pub tie_continues: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayedAccidental {
    None,
    Printed(Accidental),
    Cautionary(Accidental),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedScoreNote {
    pub note_id: u32,
    pub measure: u32,
    pub beat_tick: u32,
    pub voice: u8,
    pub written_pitch: SpelledPitch,
    pub displayed_accidental: DisplayedAccidental,
    pub enharmonic_rewritten: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalResolutionConfig {
    pub cautionary_after_barline: bool,
    pub cautionary_on_key_change: bool,
    pub allow_double_accidentals: bool,
    pub enharmonic_preference: EnharmonicPreference,
    pub key_policy: KeyEnharmonicPolicy,
}

impl Default for AccidentalResolutionConfig {
    fn default() -> Self {
        Self {
            cautionary_after_barline: true,
            cautionary_on_key_change: true,
            allow_double_accidentals: false,
            enharmonic_preference: EnharmonicPreference::AutoByKey,
            key_policy: KeyEnharmonicPolicy::SimplifyToRange,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionPlan {
    pub instrument: TranspositionInstrument,
    pub direction: TranspositionDirection,
    pub octave_shift: i8,
    pub key_result: TransposedKeyResult,
    pub resolved_notes: Vec<ResolvedScoreNote>,
    pub printed_accidental_count: usize,
    pub cautionary_accidental_count: usize,
    pub enharmonic_rewrite_count: usize,
}

pub fn transpose_key_signature(
    source: KeySignature,
    instrument: TranspositionInstrument,
    direction: TranspositionDirection,
    policy: KeyEnharmonicPolicy,
) -> Result<TransposedKeyResult, TranspositionSpecError> {
    let delta = match direction {
        TranspositionDirection::ConcertToWritten => instrument.fifths_delta_to_written(),
        TranspositionDirection::WrittenToConcert => -instrument.fifths_delta_to_written(),
    };
    let raw_fifths = source.fifths().saturating_add(delta);

    let (target_fifths, shift) = match policy {
        KeyEnharmonicPolicy::StrictRange => {
            if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&raw_fifths) {
                return Err(TranspositionSpecError::ExcessiveKeyAccidentals {
                    target_fifths: raw_fifths,
                    max_allowed: MAX_KEY_FIFTHS,
                });
            }
            (raw_fifths, 0)
        }
        KeyEnharmonicPolicy::SimplifyToRange => normalize_fifths_to_range(raw_fifths, None),
        KeyEnharmonicPolicy::PreferFlatsAtTie => normalize_fifths_to_range(raw_fifths, Some(false)),
        KeyEnharmonicPolicy::PreferSharpsAtTie => normalize_fifths_to_range(raw_fifths, Some(true)),
    };

    let target_key = KeySignature::new(target_fifths, source.mode())?;
    Ok(TransposedKeyResult {
        source_key: source,
        target_key,
        raw_fifths,
        enharmonic_simplified: shift != 0,
        enharmonic_shift_fifths: shift,
    })
}

fn normalize_fifths_to_range(raw_fifths: i8, prefer_sharps_at_tie: Option<bool>) -> (i8, i8) {
    let mut candidate = raw_fifths;
    let mut shift: i8 = 0;

    while candidate > MAX_KEY_FIFTHS {
        candidate -= FIFTHS_ENHARMONIC_CYCLE;
        shift -= FIFTHS_ENHARMONIC_CYCLE;
    }
    while candidate < MIN_KEY_FIFTHS {
        candidate += FIFTHS_ENHARMONIC_CYCLE;
        shift += FIFTHS_ENHARMONIC_CYCLE;
    }

    if candidate == 6 {
        if let Some(false) = prefer_sharps_at_tie {
            return (
                candidate - FIFTHS_ENHARMONIC_CYCLE,
                shift - FIFTHS_ENHARMONIC_CYCLE,
            );
        }
    } else if candidate == -6 {
        if let Some(true) = prefer_sharps_at_tie {
            return (
                candidate + FIFTHS_ENHARMONIC_CYCLE,
                shift + FIFTHS_ENHARMONIC_CYCLE,
            );
        }
    } else if candidate == 7 && prefer_sharps_at_tie != Some(true) {
        return (
            candidate - FIFTHS_ENHARMONIC_CYCLE,
            shift - FIFTHS_ENHARMONIC_CYCLE,
        );
    } else if candidate == -7 && prefer_sharps_at_tie == Some(true) {
        return (
            candidate + FIFTHS_ENHARMONIC_CYCLE,
            shift + FIFTHS_ENHARMONIC_CYCLE,
        );
    }

    (candidate, shift)
}

pub fn transpose_pitch_diatonic(
    pitch: SpelledPitch,
    instrument: TranspositionInstrument,
    direction: TranspositionDirection,
    octave_shift: i8,
    enharmonic_shift_fifths: i8,
) -> Result<SpelledPitch, TranspositionSpecError> {
    let source_midi = pitch.to_midi()?;
    let (semitone_delta, step_delta) = match direction {
        TranspositionDirection::ConcertToWritten => (
            instrument.semitone_delta_to_written(),
            instrument.diatonic_step_delta_to_written(),
        ),
        TranspositionDirection::WrittenToConcert => (
            -instrument.semitone_delta_to_written(),
            -instrument.diatonic_step_delta_to_written(),
        ),
    };

    let target_midi_raw = i32::from(source_midi)
        + semitone_delta
        + i32::from(octave_shift) * CHROMATIC_OCTAVE_SEMITONES;
    if target_midi_raw < i32::from(MIN_MIDI_PITCH) || target_midi_raw > i32::from(MAX_MIDI_PITCH) {
        return Err(TranspositionSpecError::InvalidMidiPitch(
            target_midi_raw as i16,
        ));
    }

    let enharmonic_step_delta = if enharmonic_shift_fifths > 0 {
        -1
    } else if enharmonic_shift_fifths < 0 {
        1
    } else {
        0
    };

    let source_diatonic_abs =
        i32::from(pitch.octave) * DIATONIC_STEP_COUNT + pitch.step.index() as i32;
    let target_diatonic_abs = source_diatonic_abs
        + step_delta
        + i32::from(octave_shift) * DIATONIC_STEP_COUNT
        + enharmonic_step_delta;

    let target_octave = target_diatonic_abs.div_euclid(DIATONIC_STEP_COUNT);
    let target_step_idx = target_diatonic_abs.rem_euclid(DIATONIC_STEP_COUNT) as usize;
    let target_step = DiatonicStep::from_index(target_step_idx);

    let natural_semitone =
        (target_octave + 1) * CHROMATIC_OCTAVE_SEMITONES + i32::from(target_step.base_semitone());
    let alter_offset = target_midi_raw - natural_semitone;

    if alter_offset >= i32::from(MIN_ALTER_OFFSET) && alter_offset <= i32::from(MAX_ALTER_OFFSET) {
        let alter = Accidental::from_offset(alter_offset as i8)?;
        return Ok(SpelledPitch::new(target_step, alter, target_octave as i8));
    }

    let neutral_key = KeySignature::new(0, KeyMode::Major)?;
    let fallback_pref = if enharmonic_shift_fifths > 0 {
        EnharmonicPreference::PreferSharps
    } else if enharmonic_shift_fifths < 0 {
        EnharmonicPreference::PreferFlats
    } else {
        EnharmonicPreference::AutoByKey
    };
    let best =
        choose_best_enharmonic_spelling(target_midi_raw as u8, neutral_key, fallback_pref, false)?;
    Ok(best.pitch)
}

pub fn choose_best_enharmonic_spelling(
    midi: u8,
    target_key: KeySignature,
    pref: EnharmonicPreference,
    allow_double: bool,
) -> Result<EnharmonicCandidate, TranspositionSpecError> {
    if i16::from(midi) > MAX_MIDI_PITCH {
        return Err(TranspositionSpecError::InvalidMidiPitch(i16::from(midi)));
    }

    let target_semitone = i32::from(midi);
    let base_octave = target_semitone.div_euclid(CHROMATIC_OCTAVE_SEMITONES) - 1;
    let mut best: Option<EnharmonicCandidate> = None;

    for octave_offset in -1..=1 {
        let octave = base_octave + octave_offset;
        for step in ALL_STEPS {
            for alter in ALL_ACCIDENTALS {
                if !allow_double && alter.is_double() {
                    continue;
                }
                let candidate_pitch = SpelledPitch::new(step, alter, octave as i8);
                if candidate_pitch.semitone_abs() != target_semitone {
                    continue;
                }

                let key_acc = target_key.accidental_for_step(step);
                let matches_key = alter == key_acc;
                let uses_double_accidental = alter.is_double();

                let score = score_enharmonic_candidate(
                    step,
                    alter,
                    target_key,
                    key_acc,
                    pref,
                    matches_key,
                    uses_double_accidental,
                );

                let candidate = EnharmonicCandidate {
                    pitch: candidate_pitch,
                    score,
                    matches_key,
                    uses_double_accidental,
                };

                best = match best {
                    None => Some(candidate),
                    Some(current) => {
                        if candidate.score < current.score {
                            Some(candidate)
                        } else {
                            Some(current)
                        }
                    }
                };
            }
        }
    }

    match best {
        Some(winner) => Ok(winner),
        None => Err(TranspositionSpecError::NoEnharmonicCandidate(midi)),
    }
}

fn score_enharmonic_candidate(
    step: DiatonicStep,
    alter: Accidental,
    target_key: KeySignature,
    key_acc: Accidental,
    pref: EnharmonicPreference,
    matches_key: bool,
    uses_double_accidental: bool,
) -> i32 {
    let mut score: i32 = 0;

    if matches_key {
        score -= 100;
    } else if alter == Accidental::Natural && key_acc == Accidental::Natural {
        score -= 50;
    }

    if uses_double_accidental {
        score += 120;
    } else if alter != Accidental::Natural {
        score += 15;
    }

    let unusual_white_accidental = matches!(
        (step, alter),
        (DiatonicStep::E, Accidental::Sharp)
            | (DiatonicStep::B, Accidental::Sharp)
            | (DiatonicStep::F, Accidental::Flat)
            | (DiatonicStep::C, Accidental::Flat)
    );
    if unusual_white_accidental && !matches_key {
        score += 40;
    }

    match pref {
        EnharmonicPreference::AutoByKey | EnharmonicPreference::PreserveDiatonicInterval => {
            if target_key.has_sharps() && alter == Accidental::Flat {
                score += 25;
            } else if target_key.has_flats() && alter == Accidental::Sharp {
                score += 25;
            } else if !target_key.has_sharps()
                && !target_key.has_flats()
                && alter == Accidental::Flat
            {
                score += 2;
            }
        }
        EnharmonicPreference::PreferSharps => {
            if alter == Accidental::Sharp {
                score -= 35;
            } else if alter == Accidental::Flat {
                score += 35;
            }
        }
        EnharmonicPreference::PreferFlats => {
            if alter == Accidental::Flat {
                score -= 35;
            } else if alter == Accidental::Sharp {
                score += 35;
            }
        }
    }

    score
}

pub fn resolve_score_accidentals(
    notes: &[ScoreNoteInput],
    target_key: KeySignature,
    config: &AccidentalResolutionConfig,
) -> Result<Vec<ResolvedScoreNote>, TranspositionSpecError> {
    let mut ordered: Vec<ScoreNoteInput> = notes.to_vec();
    ordered.sort_by_key(|item| (item.measure, item.beat_tick, item.voice, item.note_id));

    let mut resolved = Vec::with_capacity(ordered.len());
    let mut current_measure: Option<u32> = None;
    let mut active_in_measure: BTreeMap<(usize, i8), Accidental> = BTreeMap::new();
    let mut prev_measure_altered: BTreeMap<(usize, i8), Accidental> = BTreeMap::new();
    let mut prev_measure_number: Option<u32> = None;

    for note in ordered {
        if note.measure == 0 {
            return Err(TranspositionSpecError::InvalidMeasureNumber(note.measure));
        }

        if current_measure != Some(note.measure) {
            if let Some(prev_m) = current_measure {
                prev_measure_number = Some(prev_m);
                prev_measure_altered.clear();
                for (key, acc) in &active_in_measure {
                    let step = DiatonicStep::from_index(key.0);
                    if *acc != target_key.accidental_for_step(step) {
                        prev_measure_altered.insert(*key, *acc);
                    }
                }
            }
            active_in_measure.clear();
            current_measure = Some(note.measure);
        }

        let mut written_pitch = note.pitch;
        let mut enharmonic_rewritten = false;

        let needs_rewrite = (!config.allow_double_accidentals && written_pitch.alter.is_double())
            || matches!(
                config.enharmonic_preference,
                EnharmonicPreference::PreferSharps | EnharmonicPreference::PreferFlats
            );

        if needs_rewrite {
            let midi = written_pitch.to_midi()?;
            let best = choose_best_enharmonic_spelling(
                midi,
                target_key,
                config.enharmonic_preference,
                config.allow_double_accidentals,
            )?;
            if best.pitch != written_pitch {
                written_pitch = best.pitch;
                enharmonic_rewritten = true;
            }
        }

        let slot = (written_pitch.step.index(), written_pitch.octave);
        let key_acc = target_key.accidental_for_step(written_pitch.step);

        let displayed_accidental = match active_in_measure.get(&slot).copied() {
            Some(active_acc) => {
                if active_acc == written_pitch.alter {
                    DisplayedAccidental::None
                } else {
                    active_in_measure.insert(slot, written_pitch.alter);
                    DisplayedAccidental::Printed(written_pitch.alter)
                }
            }
            None => {
                let is_consecutive_measure =
                    prev_measure_number == Some(note.measure.saturating_sub(1));
                let prev_altered_acc = if is_consecutive_measure {
                    prev_measure_altered.get(&slot).copied()
                } else {
                    None
                };

                active_in_measure.insert(slot, written_pitch.alter);

                if note.tied_from_prev && prev_altered_acc == Some(written_pitch.alter) {
                    DisplayedAccidental::None
                } else if written_pitch.alter != key_acc {
                    DisplayedAccidental::Printed(written_pitch.alter)
                } else if config.cautionary_after_barline && prev_altered_acc.is_some() {
                    DisplayedAccidental::Cautionary(written_pitch.alter)
                } else {
                    DisplayedAccidental::None
                }
            }
        };

        resolved.push(ResolvedScoreNote {
            note_id: note.note_id,
            measure: note.measure,
            beat_tick: note.beat_tick,
            voice: note.voice,
            written_pitch,
            displayed_accidental,
            enharmonic_rewritten,
        });
    }

    Ok(resolved)
}

pub fn build_transposition_plan(
    notes: &[ScoreNoteInput],
    source_key: KeySignature,
    instrument: TranspositionInstrument,
    direction: TranspositionDirection,
    octave_shift: i8,
    config: &AccidentalResolutionConfig,
) -> Result<TranspositionPlan, TranspositionSpecError> {
    let key_result = transpose_key_signature(source_key, instrument, direction, config.key_policy)?;

    let mut transposed_notes = Vec::with_capacity(notes.len());
    for note in notes {
        let written_pitch = transpose_pitch_diatonic(
            note.pitch,
            instrument,
            direction,
            octave_shift,
            key_result.enharmonic_shift_fifths,
        )?;
        transposed_notes.push(ScoreNoteInput {
            note_id: note.note_id,
            measure: note.measure,
            beat_tick: note.beat_tick,
            voice: note.voice,
            pitch: written_pitch,
            tied_from_prev: note.tied_from_prev,
            tie_continues: note.tie_continues,
        });
    }

    let resolved_notes =
        resolve_score_accidentals(&transposed_notes, key_result.target_key, config)?;

    let mut printed_accidental_count = 0usize;
    let mut cautionary_accidental_count = 0usize;
    let mut enharmonic_rewrite_count = 0usize;

    for item in &resolved_notes {
        match item.displayed_accidental {
            DisplayedAccidental::None => {}
            DisplayedAccidental::Printed(_) => printed_accidental_count += 1,
            DisplayedAccidental::Cautionary(_) => cautionary_accidental_count += 1,
        }
        if item.enharmonic_rewritten {
            enharmonic_rewrite_count += 1;
        }
    }

    Ok(TranspositionPlan {
        instrument,
        direction,
        octave_shift,
        key_result,
        resolved_notes,
        printed_accidental_count,
        cautionary_accidental_count,
        enharmonic_rewrite_count,
    })
}

#[cfg(test)]
mod tests;
