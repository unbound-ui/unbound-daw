use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_FIFTHS: i8 = -7;
const MAX_FIFTHS: i8 = 7;
const CIRCLE_LEN: i16 = 12;
const SHARP_ORDER: [PitchLetter; 7] = [
    PitchLetter::F,
    PitchLetter::C,
    PitchLetter::G,
    PitchLetter::D,
    PitchLetter::A,
    PitchLetter::E,
    PitchLetter::B,
];
const FLAT_ORDER: [PitchLetter; 7] = [
    PitchLetter::B,
    PitchLetter::E,
    PitchLetter::A,
    PitchLetter::D,
    PitchLetter::G,
    PitchLetter::C,
    PitchLetter::F,
];
const ALL_LETTERS: [PitchLetter; 7] = [
    PitchLetter::C,
    PitchLetter::D,
    PitchLetter::E,
    PitchLetter::F,
    PitchLetter::G,
    PitchLetter::A,
    PitchLetter::B,
];
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_MAX_LEDGER_LINES: u8 = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeySignatureSpecError {
    FifthsOutOfRange(i8),
    InvalidAccidentalValue(i8),
    InvalidMidiNote(i16),
    TransposedFifthsOutOfRange(i16),
    ParallelModeOutOfRange {
        fifths: i8,
        mode: Mode,
    },
    DoubleAccidentalNotSimplified {
        note: String,
    },
    EmptyNoteSequence,
    EmptyClefCandidates,
    ClefOffsetExceeded {
        clef: ClefKind,
        ledger_lines: u8,
        max_ledger_lines: u8,
    },
    UnsupportedIntervalSpelling {
        diatonic_steps: i8,
        semitones: i8,
    },
}

impl KeySignatureSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::FifthsOutOfRange(fifths) => {
                format!("调号五度圈索引超出合法范围（-7..=7）：{fifths}")
            }
            Self::InvalidAccidentalValue(value) => {
                format!("变音记号偏移值超出合法范围（-2..=2）：{value}")
            }
            Self::InvalidMidiNote(midi) => {
                format!("MIDI 音高超出合法范围（0..=127）：{midi}")
            }
            Self::TransposedFifthsOutOfRange(fifths) => {
                format!("移调后的五度圈索引超出可表示范围：{fifths}")
            }
            Self::ParallelModeOutOfRange { fifths, mode } => {
                format!(
                    "当前调号（五度圈 {fifths}，调式 {}）无法转换到同主音平行调式",
                    mode.name_zh()
                )
            }
            Self::DoubleAccidentalNotSimplified { note } => {
                format!("音符 {note} 仍包含未简并的重升或重降记号")
            }
            Self::EmptyNoteSequence => "音符序列不能为空，无法评估谱号偏移".to_string(),
            Self::EmptyClefCandidates => "候选谱号列表不能为空".to_string(),
            Self::ClefOffsetExceeded {
                clef,
                ledger_lines,
                max_ledger_lines,
            } => {
                format!(
                    "谱号 {} 下加线数 {ledger_lines} 超过上限 {max_ledger_lines}",
                    clef.name_zh()
                )
            }
            Self::UnsupportedIntervalSpelling {
                diatonic_steps,
                semitones,
            } => {
                format!(
                    "音程跨度（自然音级 {diatonic_steps}，半音 {semitones}）无法用合法变音记号拼写"
                )
            }
        }
    }
}

impl fmt::Display for KeySignatureSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for KeySignatureSpecError {}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum PitchLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl PitchLetter {
    pub fn diatonic_step(self) -> u8 {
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

    pub fn from_diatonic_step(step: i32) -> Self {
        match step.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn natural_semitone(self) -> u8 {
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

    pub fn as_str(self) -> &'static str {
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
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn from_semitones(value: i8) -> Result<Self, KeySignatureSpecError> {
        match value {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(KeySignatureSpecError::InvalidAccidentalValue(value)),
        }
    }

    pub fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn is_double(self) -> bool {
        matches!(self, Self::DoubleFlat | Self::DoubleSharp)
    }

    pub fn symbol_ascii(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::Flat => "降",
            Self::Natural => "还原",
            Self::Sharp => "升",
            Self::DoubleSharp => "重升",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum Mode {
    Major,
    Minor,
}

impl Mode {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Major => Self::Minor,
            Self::Minor => Self::Major,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum ClefKind {
    Treble,
    TrebleOctaveUp,
    TrebleOctaveDown,
    Alto,
    Tenor,
    Bass,
    BassOctaveUp,
    BassOctaveDown,
}

impl ClefKind {
    pub fn middle_c_staff_position(self) -> i32 {
        match self {
            Self::Treble => -2,
            Self::TrebleOctaveUp => -9,
            Self::TrebleOctaveDown => 5,
            Self::Alto => 4,
            Self::Tenor => 6,
            Self::Bass => 10,
            Self::BassOctaveUp => 3,
            Self::BassOctaveDown => 17,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::TrebleOctaveUp => "高音谱号高八度",
            Self::TrebleOctaveDown => "高音谱号低八度",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Bass => "低音谱号",
            Self::BassOctaveUp => "低音谱号高八度",
            Self::BassOctaveDown => "低音谱号低八度",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SpelledPitchClass {
    pub letter: PitchLetter,
    pub accidental: Accidental,
}

impl SpelledPitchClass {
    pub fn new(letter: PitchLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    pub fn semitone(self) -> u8 {
        let raw =
            i16::from(self.letter.natural_semitone()) + i16::from(self.accidental.semitones());
        raw.rem_euclid(12) as u8
    }

    pub fn from_fifths_position(pos: i16) -> Result<Self, KeySignatureSpecError> {
        let letter = match pos.rem_euclid(7) {
            0 => PitchLetter::C,
            1 => PitchLetter::G,
            2 => PitchLetter::D,
            3 => PitchLetter::A,
            4 => PitchLetter::E,
            5 => PitchLetter::B,
            _ => PitchLetter::F,
        };
        let acc_raw = (pos + 1).div_euclid(7);
        let acc_i8 = i8::try_from(acc_raw)
            .map_err(|_| KeySignatureSpecError::TransposedFifthsOutOfRange(pos))?;
        let accidental = Accidental::from_semitones(acc_i8)?;
        Ok(Self { letter, accidental })
    }

    pub fn format_ascii(self) -> String {
        format!("{}{}", self.letter.as_str(), self.accidental.symbol_ascii())
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: Mode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: Mode) -> Result<Self, KeySignatureSpecError> {
        if !(MIN_FIFTHS..=MAX_FIFTHS).contains(&fifths) {
            return Err(KeySignatureSpecError::FifthsOutOfRange(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> Mode {
        self.mode
    }

    pub fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub fn accidental_kind(self) -> Accidental {
        if self.fifths > 0 {
            Accidental::Sharp
        } else if self.fifths < 0 {
            Accidental::Flat
        } else {
            Accidental::Natural
        }
    }

    pub fn affected_letters(self) -> Vec<PitchLetter> {
        let count = usize::from(self.fifths.unsigned_abs());
        if self.fifths > 0 {
            SHARP_ORDER[..count].to_vec()
        } else if self.fifths < 0 {
            FLAT_ORDER[..count].to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn accidental_for_letter(self, letter: PitchLetter) -> Accidental {
        let count = usize::from(self.fifths.unsigned_abs());
        if self.fifths > 0 {
            if SHARP_ORDER[..count].contains(&letter) {
                Accidental::Sharp
            } else {
                Accidental::Natural
            }
        } else if self.fifths < 0 {
            if FLAT_ORDER[..count].contains(&letter) {
                Accidental::Flat
            } else {
                Accidental::Natural
            }
        } else {
            Accidental::Natural
        }
    }

    pub fn accidental_map(self) -> BTreeMap<PitchLetter, Accidental> {
        let mut map = BTreeMap::new();
        for letter in ALL_LETTERS {
            map.insert(letter, self.accidental_for_letter(letter));
        }
        map
    }

    pub fn tonic_spelling(self) -> Result<SpelledPitchClass, KeySignatureSpecError> {
        let offset = match self.mode {
            Mode::Major => 0,
            Mode::Minor => 3,
        };
        SpelledPitchClass::from_fifths_position(i16::from(self.fifths) + offset)
    }

    pub fn relative(self) -> Self {
        Self {
            fifths: self.fifths,
            mode: self.mode.toggled(),
        }
    }

    pub fn parallel(self) -> Result<Self, KeySignatureSpecError> {
        let target = match self.mode {
            Mode::Major => i16::from(self.fifths) - 3,
            Mode::Minor => i16::from(self.fifths) + 3,
        };
        if !(i16::from(MIN_FIFTHS)..=i16::from(MAX_FIFTHS)).contains(&target) {
            return Err(KeySignatureSpecError::ParallelModeOutOfRange {
                fifths: self.fifths,
                mode: self.mode,
            });
        }
        Ok(Self {
            fifths: target as i8,
            mode: self.mode.toggled(),
        })
    }

    pub fn enharmonic_equivalent(self) -> Option<Self> {
        let alt = if self.fifths >= 5 {
            self.fifths - 12
        } else if self.fifths <= -5 {
            self.fifths + 12
        } else {
            return None;
        };
        Some(Self {
            fifths: alt,
            mode: self.mode,
        })
    }

    pub fn simplify_enharmonic(self) -> Self {
        if let Some(alt) = self.enharmonic_equivalent() {
            if alt.fifths.unsigned_abs() < self.fifths.unsigned_abs() {
                return alt;
            }
        }
        self
    }

    pub fn circle_distance(self, other: Self) -> i8 {
        let mut diff = (i16::from(other.fifths) - i16::from(self.fifths)).rem_euclid(CIRCLE_LEN);
        if diff > 6 {
            diff -= CIRCLE_LEN;
        }
        diff as i8
    }

    pub fn display_name_zh(self) -> String {
        let tonic = match self.tonic_spelling() {
            Ok(spelled) => spelled.format_ascii(),
            Err(_) => "?".to_string(),
        };
        format!("{tonic} {}", self.mode.name_zh())
    }

    pub fn fingerprint(self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.fifths as u8);
        let mode_tag = match self.mode {
            Mode::Major => 1,
            Mode::Minor => 2,
        };
        fnv1a_byte(hash, mode_tag)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct DiatonicInterval {
    pub diatonic_steps: i8,
    pub semitones: i8,
}

impl DiatonicInterval {
    pub fn new(diatonic_steps: i8, semitones: i8) -> Self {
        Self {
            diatonic_steps,
            semitones,
        }
    }

    pub fn negate(self) -> Self {
        Self {
            diatonic_steps: -self.diatonic_steps,
            semitones: -self.semitones,
        }
    }

    pub fn unison() -> Self {
        Self::new(0, 0)
    }

    pub fn major_second() -> Self {
        Self::new(1, 2)
    }

    pub fn minor_third() -> Self {
        Self::new(2, 3)
    }

    pub fn major_third() -> Self {
        Self::new(2, 4)
    }

    pub fn perfect_fourth() -> Self {
        Self::new(3, 5)
    }

    pub fn perfect_fifth() -> Self {
        Self::new(4, 7)
    }

    pub fn minor_sixth() -> Self {
        Self::new(5, 8)
    }

    pub fn major_sixth() -> Self {
        Self::new(5, 9)
    }

    pub fn minor_seventh() -> Self {
        Self::new(6, 10)
    }

    pub fn octave() -> Self {
        Self::new(7, 12)
    }

    pub fn fifths_delta(self) -> Result<i16, KeySignatureSpecError> {
        let mut best: Option<i16> = None;
        for f in -14_i16..=14_i16 {
            let steps_mod = (f * 4).rem_euclid(7);
            let semis_mod = (f * 7).rem_euclid(12);
            if steps_mod == i16::from(self.diatonic_steps).rem_euclid(7)
                && semis_mod == i16::from(self.semitones).rem_euclid(12)
            {
                let replace = match best {
                    None => true,
                    Some(prev) => f.abs() < prev.abs(),
                };
                if replace {
                    best = Some(f);
                }
            }
        }
        best.ok_or(KeySignatureSpecError::UnsupportedIntervalSpelling {
            diatonic_steps: self.diatonic_steps,
            semitones: self.semitones,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub enum EnharmonicSimplificationPolicy {
    PreserveSpelling,
    CollapseDoubleAccidentals,
    SimplifyWhiteKeyAccidentals,
    MatchKeySignature,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SpelledNote {
    pub letter: PitchLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl SpelledNote {
    pub fn new(
        letter: PitchLetter,
        accidental: Accidental,
        octave: i8,
    ) -> Result<Self, KeySignatureSpecError> {
        let note = Self {
            letter,
            accidental,
            octave,
        };
        let _ = note.midi_note()?;
        Ok(note)
    }

    pub fn midi_note(self) -> Result<u8, KeySignatureSpecError> {
        let midi = (i16::from(self.octave) + 1) * 12
            + i16::from(self.letter.natural_semitone())
            + i16::from(self.accidental.semitones());
        if !(0..=127).contains(&midi) {
            return Err(KeySignatureSpecError::InvalidMidiNote(midi));
        }
        Ok(midi as u8)
    }

    pub fn pitch_class(self) -> SpelledPitchClass {
        SpelledPitchClass::new(self.letter, self.accidental)
    }

    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.letter.diatonic_step())
    }

    pub fn format_ascii(self) -> String {
        format!(
            "{}{}{}",
            self.letter.as_str(),
            self.accidental.symbol_ascii(),
            self.octave
        )
    }

    pub fn transpose_by_interval(
        self,
        interval: DiatonicInterval,
    ) -> Result<Self, KeySignatureSpecError> {
        let target_midi = i16::from(self.midi_note()?) + i16::from(interval.semitones);
        if !(0..=127).contains(&target_midi) {
            return Err(KeySignatureSpecError::InvalidMidiNote(target_midi));
        }
        let target_diatonic = self.diatonic_index() + i32::from(interval.diatonic_steps);
        let target_octave = target_diatonic.div_euclid(7) as i8;
        let target_letter = PitchLetter::from_diatonic_step(target_diatonic);
        let natural_midi =
            (i16::from(target_octave) + 1) * 12 + i16::from(target_letter.natural_semitone());
        let diff = target_midi - natural_midi;
        let acc_i8 = i8::try_from(diff).map_err(|_| {
            KeySignatureSpecError::InvalidAccidentalValue(diff.clamp(-127, 127) as i8)
        })?;
        let accidental = Accidental::from_semitones(acc_i8).map_err(|_| {
            KeySignatureSpecError::UnsupportedIntervalSpelling {
                diatonic_steps: interval.diatonic_steps,
                semitones: interval.semitones,
            }
        })?;
        Self::new(target_letter, accidental, target_octave)
    }

    pub fn apply_enharmonic_policy(
        self,
        policy: EnharmonicSimplificationPolicy,
        key_hint: KeySignature,
    ) -> Result<Self, KeySignatureSpecError> {
        match policy {
            EnharmonicSimplificationPolicy::PreserveSpelling => Ok(self),
            EnharmonicSimplificationPolicy::CollapseDoubleAccidentals => {
                if self.accidental.is_double() {
                    simplify_to_single_or_natural(self, key_hint)
                } else {
                    Ok(self)
                }
            }
            EnharmonicSimplificationPolicy::SimplifyWhiteKeyAccidentals => {
                let is_white_enharmonic = matches!(
                    (self.letter, self.accidental),
                    (PitchLetter::E, Accidental::Sharp)
                        | (PitchLetter::F, Accidental::Flat)
                        | (PitchLetter::B, Accidental::Sharp)
                        | (PitchLetter::C, Accidental::Flat)
                );
                if self.accidental.is_double() || is_white_enharmonic {
                    simplify_to_single_or_natural(self, key_hint)
                } else {
                    Ok(self)
                }
            }
            EnharmonicSimplificationPolicy::MatchKeySignature => {
                let midi = self.midi_note()?;
                let target_pc = (midi % 12) as u8;
                let prefer_flats = key_hint.fifths() < 0;
                let mut candidates = Vec::new();
                for oct in (self.octave.saturating_sub(1))..=(self.octave.saturating_add(1)) {
                    for letter in ALL_LETTERS {
                        for acc in [Accidental::Natural, Accidental::Sharp, Accidental::Flat] {
                            let cand = Self {
                                letter,
                                accidental: acc,
                                octave: oct,
                            };
                            if let Ok(m) = cand.midi_note() {
                                if m == midi && (m % 12) == target_pc {
                                    candidates.push(cand);
                                }
                            }
                        }
                    }
                }
                if candidates.is_empty() {
                    return Ok(self);
                }
                let mut best = candidates[0];
                let mut best_score = score_enharmonic_candidate(best, key_hint, prefer_flats);
                for cand in candidates.into_iter().skip(1) {
                    let score = score_enharmonic_candidate(cand, key_hint, prefer_flats);
                    if score < best_score {
                        best = cand;
                        best_score = score;
                    }
                }
                Ok(best)
            }
        }
    }

    pub fn staff_position(self, clef: ClefKind) -> i32 {
        let middle_c_index = 4 * 7;
        let offset = self.diatonic_index() - middle_c_index;
        clef.middle_c_staff_position() + offset
    }

    pub fn ledger_lines(self, clef: ClefKind) -> u8 {
        let pos = self.staff_position(clef);
        if pos < 0 {
            ((-pos) / 2) as u8
        } else if pos > 8 {
            ((pos - 8) / 2) as u8
        } else {
            0
        }
    }

    pub fn validate_clef_offset(
        self,
        clef: ClefKind,
        max_ledger_lines: u8,
    ) -> Result<ClefOffsetReport, KeySignatureSpecError> {
        let pos = self.staff_position(clef);
        let ledger = self.ledger_lines(clef);
        if ledger > max_ledger_lines {
            return Err(KeySignatureSpecError::ClefOffsetExceeded {
                clef,
                ledger_lines: ledger,
                max_ledger_lines,
            });
        }
        Ok(ClefOffsetReport {
            staff_position: pos,
            ledger_lines: ledger,
            above_staff: pos > 8,
            below_staff: pos < 0,
            within_limit: true,
        })
    }
}

fn score_enharmonic_candidate(
    cand: SpelledNote,
    key_hint: KeySignature,
    prefer_flats: bool,
) -> (u8, u8, u8) {
    let key_acc = key_hint.accidental_for_letter(cand.letter);
    let matches_key = if cand.accidental == key_acc { 0 } else { 1 };
    let is_natural = if cand.accidental == Accidental::Natural {
        0
    } else {
        1
    };
    let direction_penalty = match (prefer_flats, cand.accidental) {
        (true, Accidental::Sharp) => 2,
        (false, Accidental::Flat) => 2,
        (_, Accidental::DoubleFlat | Accidental::DoubleSharp) => 4,
        _ => 0,
    };
    (matches_key, is_natural, direction_penalty)
}

fn simplify_to_single_or_natural(
    note: SpelledNote,
    key_hint: KeySignature,
) -> Result<SpelledNote, KeySignatureSpecError> {
    let midi = note.midi_note()?;
    let prefer_flats = key_hint.fifths() < 0;
    let base_oct = (i16::from(midi) / 12) - 1;
    let mut matches = Vec::new();
    for oct in (base_oct - 1)..=(base_oct + 1) {
        if !(-1..=10).contains(&oct) {
            continue;
        }
        for letter in ALL_LETTERS {
            for acc in [Accidental::Natural, Accidental::Sharp, Accidental::Flat] {
                let cand = SpelledNote {
                    letter,
                    accidental: acc,
                    octave: oct as i8,
                };
                if cand.midi_note().ok() == Some(midi) {
                    matches.push(cand);
                }
            }
        }
    }
    if let Some(natural) = matches
        .iter()
        .copied()
        .find(|n| n.accidental == Accidental::Natural)
    {
        return Ok(natural);
    }
    let mut best = matches.first().copied().ok_or_else(|| {
        KeySignatureSpecError::DoubleAccidentalNotSimplified {
            note: note.format_ascii(),
        }
    })?;
    let mut best_score = score_enharmonic_candidate(best, key_hint, prefer_flats);
    for cand in matches.into_iter().skip(1) {
        let score = score_enharmonic_candidate(cand, key_hint, prefer_flats);
        if score < best_score {
            best = cand;
            best_score = score;
        }
    }
    Ok(best)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClefOffsetReport {
    pub staff_position: i32,
    pub ledger_lines: u8,
    pub above_staff: bool,
    pub below_staff: bool,
    pub within_limit: bool,
}

pub fn recommend_clef_for_range(
    notes: &[SpelledNote],
    candidates: &[ClefKind],
) -> Result<ClefKind, KeySignatureSpecError> {
    if notes.is_empty() {
        return Err(KeySignatureSpecError::EmptyNoteSequence);
    }
    if candidates.is_empty() {
        return Err(KeySignatureSpecError::EmptyClefCandidates);
    }
    let mut best_clef = candidates[0];
    let mut best_cost = clef_range_cost(notes, best_clef);
    for &clef in candidates.iter().skip(1) {
        let cost = clef_range_cost(notes, clef);
        if cost < best_cost {
            best_clef = clef;
            best_cost = cost;
        }
    }
    Ok(best_clef)
}

fn clef_range_cost(notes: &[SpelledNote], clef: ClefKind) -> (u8, i32) {
    let mut max_ledger = 0_u8;
    let mut total_dist = 0_i32;
    for note in notes {
        let ledger = note.ledger_lines(clef);
        if ledger > max_ledger {
            max_ledger = ledger;
        }
        total_dist += (note.staff_position(clef) - 4).abs();
    }
    (max_ledger, total_dist)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TranspositionDirection {
    ConcertToWritten,
    WrittenToConcert,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TranspositionInstrumentSpec {
    pub name_zh: &'static str,
    pub written_to_concert: DiatonicInterval,
    pub preferred_clef: ClefKind,
    pub max_ledger_lines: u8,
}

impl TranspositionInstrumentSpec {
    pub fn concert_to_written(self) -> DiatonicInterval {
        self.written_to_concert.negate()
    }

    pub fn interval_for(self, direction: TranspositionDirection) -> DiatonicInterval {
        match direction {
            TranspositionDirection::ConcertToWritten => self.concert_to_written(),
            TranspositionDirection::WrittenToConcert => self.written_to_concert,
        }
    }

    pub fn concert_c() -> Self {
        Self {
            name_zh: "C 调实音乐器",
            written_to_concert: DiatonicInterval::new(0, 0),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn b_flat_clarinet() -> Self {
        Self {
            name_zh: "降 B 调单簧管",
            written_to_concert: DiatonicInterval::new(-1, -2),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn b_flat_trumpet() -> Self {
        Self {
            name_zh: "降 B 调小号",
            written_to_concert: DiatonicInterval::new(-1, -2),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn b_flat_tenor_sax() -> Self {
        Self {
            name_zh: "降 B 调次中音萨克斯",
            written_to_concert: DiatonicInterval::new(-8, -14),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn e_flat_alto_sax() -> Self {
        Self {
            name_zh: "降 E 调中音萨克斯",
            written_to_concert: DiatonicInterval::new(-5, -9),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn f_horn() -> Self {
        Self {
            name_zh: "F 调圆号",
            written_to_concert: DiatonicInterval::new(-4, -7),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn a_clarinet() -> Self {
        Self {
            name_zh: "A 调单簧管",
            written_to_concert: DiatonicInterval::new(-2, -3),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn g_alto_flute() -> Self {
        Self {
            name_zh: "G 调中音长笛",
            written_to_concert: DiatonicInterval::new(-3, -5),
            preferred_clef: ClefKind::Treble,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }

    pub fn double_bass() -> Self {
        Self {
            name_zh: "低音提琴",
            written_to_concert: DiatonicInterval::new(-7, -12),
            preferred_clef: ClefKind::Bass,
            max_ledger_lines: DEFAULT_MAX_LEDGER_LINES,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeySignatureTranspositionResult {
    pub source_key: KeySignature,
    pub target_key: KeySignature,
    pub interval: DiatonicInterval,
    pub raw_target_fifths: i16,
    pub enharmonic_wrapped: bool,
    pub affected_letters: BTreeSet<PitchLetter>,
    pub digest: u64,
}

pub fn transpose_key_signature(
    source_key: KeySignature,
    instrument: TranspositionInstrumentSpec,
    direction: TranspositionDirection,
    prefer_fewer_accidentals: bool,
) -> Result<KeySignatureTranspositionResult, KeySignatureSpecError> {
    let interval = instrument.interval_for(direction);
    let fifths_delta = interval.fifths_delta()?;
    let raw_fifths = i16::from(source_key.fifths()) + fifths_delta;
    let mut wrapped = false;
    let mut normalized = raw_fifths;
    while normalized > i16::from(MAX_FIFTHS) {
        normalized -= CIRCLE_LEN;
        wrapped = true;
    }
    while normalized < i16::from(MIN_FIFTHS) {
        normalized += CIRCLE_LEN;
        wrapped = true;
    }
    let mut target_key = KeySignature::new(normalized as i8, source_key.mode())?;
    if prefer_fewer_accidentals {
        let simplified = target_key.simplify_enharmonic();
        if simplified != target_key {
            target_key = simplified;
            wrapped = true;
        }
    }
    let affected_letters: BTreeSet<PitchLetter> =
        target_key.affected_letters().into_iter().collect();
    let mut digest = FNV_OFFSET_BASIS;
    digest = fnv1a_u64(digest, source_key.fingerprint());
    digest = fnv1a_u64(digest, target_key.fingerprint());
    digest = fnv1a_byte(digest, interval.diatonic_steps as u8);
    digest = fnv1a_byte(digest, interval.semitones as u8);
    digest = fnv1a_byte(digest, u8::from(wrapped));
    Ok(KeySignatureTranspositionResult {
        source_key,
        target_key,
        interval,
        raw_target_fifths: raw_fifths,
        enharmonic_wrapped: wrapped,
        affected_letters,
        digest,
    })
}

pub fn transpose_notes_with_policy(
    notes: &[SpelledNote],
    source_key: KeySignature,
    instrument: TranspositionInstrumentSpec,
    direction: TranspositionDirection,
    policy: EnharmonicSimplificationPolicy,
    prefer_fewer_accidentals: bool,
) -> Result<(KeySignatureTranspositionResult, Vec<SpelledNote>), KeySignatureSpecError> {
    let key_result =
        transpose_key_signature(source_key, instrument, direction, prefer_fewer_accidentals)?;
    let mut transposed = Vec::with_capacity(notes.len());
    for &note in notes {
        let shifted = note.transpose_by_interval(key_result.interval)?;
        let spelled = shifted.apply_enharmonic_policy(policy, key_result.target_key)?;
        transposed.push(spelled);
    }
    Ok((key_result, transposed))
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for b in value.to_le_bytes() {
        h = fnv1a_byte(h, b);
    }
    h
}
