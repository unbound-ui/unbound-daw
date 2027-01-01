use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySignatureTranspositionError {
    InvalidFifths(i8),
    InvalidMidiNote(u8),
    UnsupportedAccidentalOffset(i32),
    ParallelKeyOutOfRange {
        tonic_label: String,
        target_fifths: i8,
    },
    PitchOutOfMidiRange(i32),
}

impl fmt::Display for KeySignatureTranspositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFifths(fifths) => {
                write!(f, "五度圈升降号计数超出合法范围（-7 至 +7）：{}", fifths)
            }
            Self::InvalidMidiNote(note) => {
                write!(f, "MIDI 音高超出合法范围（0 至 127）：{}", note)
            }
            Self::UnsupportedAccidentalOffset(offset) => {
                write!(f, "变音偏移量超出支持范围（-2 至 +2）：{}", offset)
            }
            Self::ParallelKeyOutOfRange {
                tonic_label,
                target_fifths,
            } => {
                write!(
                    f,
                    "同名大小调 {} 的五度圈计数 {} 超出合法范围（-7 至 +7）",
                    tonic_label, target_fifths
                )
            }
            Self::PitchOutOfMidiRange(midi) => {
                write!(f, "移调后的 MIDI 音高 {} 超出合法范围（0 至 127）", midi)
            }
        }
    }
}

impl std::error::Error for KeySignatureTranspositionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NaturalLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl NaturalLetter {
    pub fn diatonic_index(self) -> u8 {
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

    pub fn from_diatonic_index(index: u8) -> Self {
        match index % 7 {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn semitone(self) -> u8 {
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

    pub fn all() -> [Self; 7] {
        [
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
            Self::B,
        ]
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

    pub fn from_offset(offset: i32) -> Result<Self, KeySignatureTranspositionError> {
        match offset {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            other => Err(KeySignatureTranspositionError::UnsupportedAccidentalOffset(
                other,
            )),
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }

    pub fn complexity_cost(self) -> u8 {
        match self {
            Self::Natural => 0,
            Self::Sharp | Self::Flat => 1,
            Self::DoubleSharp | Self::DoubleFlat => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: NaturalLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(letter: NaturalLetter, accidental: Accidental, octave: i8) -> Self {
        Self {
            letter,
            accidental,
            octave,
        }
    }

    pub fn diatonic_position(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.letter.diatonic_index())
    }

    pub fn midi_note_i32(self) -> i32 {
        (i32::from(self.octave) + 1) * 12
            + i32::from(self.letter.semitone())
            + i32::from(self.accidental.semitone_offset())
    }

    pub fn midi_note(self) -> Result<u8, KeySignatureTranspositionError> {
        let midi = self.midi_note_i32();
        if !(0..=127).contains(&midi) {
            return Err(KeySignatureTranspositionError::PitchOutOfMidiRange(midi));
        }
        Ok(midi as u8)
    }

    pub fn transpose_diatonic(
        self,
        semitones: i8,
        diatonic_steps: i8,
    ) -> Result<Self, KeySignatureTranspositionError> {
        let target_midi = self.midi_note_i32() + i32::from(semitones);
        if !(0..=127).contains(&target_midi) {
            return Err(KeySignatureTranspositionError::PitchOutOfMidiRange(
                target_midi,
            ));
        }
        let target_diatonic = self.diatonic_position() + i32::from(diatonic_steps);
        let target_octave = target_diatonic.div_euclid(7);
        let target_letter_idx = target_diatonic.rem_euclid(7) as u8;
        let target_letter = NaturalLetter::from_diatonic_index(target_letter_idx);
        let natural_midi = (target_octave + 1) * 12 + i32::from(target_letter.semitone());
        let acc_offset = target_midi - natural_midi;
        let accidental = Accidental::from_offset(acc_offset)?;
        if !(i32::from(i8::MIN)..=i32::from(i8::MAX)).contains(&target_octave) {
            return Err(KeySignatureTranspositionError::PitchOutOfMidiRange(
                target_midi,
            ));
        }
        Ok(Self {
            letter: target_letter,
            accidental,
            octave: target_octave as i8,
        })
    }

    pub fn display_name(self) -> String {
        format!(
            "{}{}{}",
            self.letter.label(),
            self.accidental.symbol(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

fn sharp_order() -> [NaturalLetter; 7] {
    [
        NaturalLetter::F,
        NaturalLetter::C,
        NaturalLetter::G,
        NaturalLetter::D,
        NaturalLetter::A,
        NaturalLetter::E,
        NaturalLetter::B,
    ]
}

fn flat_order() -> [NaturalLetter; 7] {
    [
        NaturalLetter::B,
        NaturalLetter::E,
        NaturalLetter::A,
        NaturalLetter::D,
        NaturalLetter::G,
        NaturalLetter::C,
        NaturalLetter::F,
    ]
}

fn major_tonic_for_fifths(fifths: i8) -> (NaturalLetter, Accidental) {
    match fifths {
        -7 => (NaturalLetter::C, Accidental::Flat),
        -6 => (NaturalLetter::G, Accidental::Flat),
        -5 => (NaturalLetter::D, Accidental::Flat),
        -4 => (NaturalLetter::A, Accidental::Flat),
        -3 => (NaturalLetter::E, Accidental::Flat),
        -2 => (NaturalLetter::B, Accidental::Flat),
        -1 => (NaturalLetter::F, Accidental::Natural),
        0 => (NaturalLetter::C, Accidental::Natural),
        1 => (NaturalLetter::G, Accidental::Natural),
        2 => (NaturalLetter::D, Accidental::Natural),
        3 => (NaturalLetter::A, Accidental::Natural),
        4 => (NaturalLetter::E, Accidental::Natural),
        5 => (NaturalLetter::B, Accidental::Natural),
        6 => (NaturalLetter::F, Accidental::Sharp),
        _ => (NaturalLetter::C, Accidental::Sharp),
    }
}

fn minor_tonic_for_fifths(fifths: i8) -> (NaturalLetter, Accidental) {
    match fifths {
        -7 => (NaturalLetter::A, Accidental::Flat),
        -6 => (NaturalLetter::E, Accidental::Flat),
        -5 => (NaturalLetter::B, Accidental::Flat),
        -4 => (NaturalLetter::F, Accidental::Natural),
        -3 => (NaturalLetter::C, Accidental::Natural),
        -2 => (NaturalLetter::G, Accidental::Natural),
        -1 => (NaturalLetter::D, Accidental::Natural),
        0 => (NaturalLetter::A, Accidental::Natural),
        1 => (NaturalLetter::E, Accidental::Natural),
        2 => (NaturalLetter::B, Accidental::Natural),
        3 => (NaturalLetter::F, Accidental::Sharp),
        4 => (NaturalLetter::C, Accidental::Sharp),
        5 => (NaturalLetter::G, Accidental::Sharp),
        6 => (NaturalLetter::D, Accidental::Sharp),
        _ => (NaturalLetter::A, Accidental::Sharp),
    }
}

fn normalize_fifths_to_range(raw: i8) -> i8 {
    let mut value = raw;
    while value > 7 {
        value -= 12;
    }
    while value < -7 {
        value += 12;
    }
    value
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, KeySignatureTranspositionError> {
        if !(-7..=7).contains(&fifths) {
            return Err(KeySignatureTranspositionError::InvalidFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub fn is_sharp_key(self) -> bool {
        self.fifths > 0
    }

    pub fn is_flat_key(self) -> bool {
        self.fifths < 0
    }

    pub fn is_natural_key(self) -> bool {
        self.fifths == 0
    }

    pub fn tonic(self) -> (NaturalLetter, Accidental) {
        match self.mode {
            KeyMode::Major => major_tonic_for_fifths(self.fifths),
            KeyMode::Minor => minor_tonic_for_fifths(self.fifths),
        }
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let (letter, acc) = self.tonic();
        let raw = i32::from(letter.semitone()) + i32::from(acc.semitone_offset());
        raw.rem_euclid(12) as u8
    }

    pub fn affected_letters(self) -> Vec<NaturalLetter> {
        let count = self.accidental_count() as usize;
        if self.fifths > 0 {
            sharp_order().into_iter().take(count).collect()
        } else if self.fifths < 0 {
            flat_order().into_iter().take(count).collect()
        } else {
            Vec::new()
        }
    }

    pub fn signature_accidental_for(self, letter: NaturalLetter) -> Accidental {
        let affected = self.affected_letters();
        if affected.contains(&letter) {
            if self.fifths > 0 {
                Accidental::Sharp
            } else {
                Accidental::Flat
            }
        } else {
            Accidental::Natural
        }
    }

    pub fn relative_key(self) -> Self {
        let mode = match self.mode {
            KeyMode::Major => KeyMode::Minor,
            KeyMode::Minor => KeyMode::Major,
        };
        Self {
            fifths: self.fifths,
            mode,
        }
    }

    pub fn parallel_key(self) -> Result<Self, KeySignatureTranspositionError> {
        let (target_fifths, target_mode) = match self.mode {
            KeyMode::Major => (self.fifths - 3, KeyMode::Minor),
            KeyMode::Minor => (self.fifths + 3, KeyMode::Major),
        };
        if !(-7..=7).contains(&target_fifths) {
            let (letter, acc) = self.tonic();
            return Err(KeySignatureTranspositionError::ParallelKeyOutOfRange {
                tonic_label: format!("{}{}", letter.label(), acc.symbol()),
                target_fifths,
            });
        }
        Ok(Self {
            fifths: target_fifths,
            mode: target_mode,
        })
    }

    pub fn enharmonic_equivalent(self) -> Option<Self> {
        if self.fifths >= 5 {
            Some(Self {
                fifths: self.fifths - 12,
                mode: self.mode,
            })
        } else if self.fifths <= -5 {
            Some(Self {
                fifths: self.fifths + 12,
                mode: self.mode,
            })
        } else {
            None
        }
    }

    pub fn transpose_by_fifths(self, delta_fifths: i8) -> Self {
        let normalized = normalize_fifths_to_range(self.fifths + delta_fifths);
        Self {
            fifths: normalized,
            mode: self.mode,
        }
    }

    pub fn transpose_by_semitones(self, semitones: i8, prefer_flats: bool) -> Self {
        let target_pc =
            (i32::from(self.tonic_pitch_class()) + i32::from(semitones)).rem_euclid(12) as u8;
        let mut best: Option<(i32, Self)> = None;
        for f in -7..=7 {
            let candidate = Self {
                fifths: f,
                mode: self.mode,
            };
            if candidate.tonic_pitch_class() != target_pc {
                continue;
            }
            let direction_penalty = if prefer_flats && f > 0 {
                100
            } else if !prefer_flats && f < 0 {
                100
            } else {
                0
            };
            let score = i32::from(f.unsigned_abs()) + direction_penalty;
            match best {
                Some((best_score, _)) if score >= best_score => {}
                _ => best = Some((score, candidate)),
            }
        }
        match best {
            Some((_, chosen)) => chosen,
            None => self,
        }
    }

    pub fn chinese_label(self) -> String {
        let (letter, acc) = self.tonic();
        let mode_label = match self.mode {
            KeyMode::Major => "大调",
            KeyMode::Minor => "小调",
        };
        format!("{}{} {}", letter.label(), acc.symbol(), mode_label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransposingInstrument {
    C,
    Bb,
    Eb,
    F,
    A,
}

impl TransposingInstrument {
    pub fn written_to_concert_semitones(self) -> i8 {
        match self {
            Self::C => 0,
            Self::Bb => -2,
            Self::Eb => -9,
            Self::F => -7,
            Self::A => -3,
        }
    }

    pub fn written_to_concert_diatonic_steps(self) -> i8 {
        match self {
            Self::C => 0,
            Self::Bb => -1,
            Self::Eb => -5,
            Self::F => -4,
            Self::A => -2,
        }
    }

    pub fn concert_to_written_fifths_offset(self) -> i8 {
        match self {
            Self::C => 0,
            Self::Bb => 2,
            Self::Eb => 3,
            Self::F => 1,
            Self::A => -3,
        }
    }

    pub fn written_to_concert_pitch(
        self,
        written: SpelledPitch,
    ) -> Result<SpelledPitch, KeySignatureTranspositionError> {
        written.transpose_diatonic(
            self.written_to_concert_semitones(),
            self.written_to_concert_diatonic_steps(),
        )
    }

    pub fn concert_to_written_pitch(
        self,
        concert: SpelledPitch,
    ) -> Result<SpelledPitch, KeySignatureTranspositionError> {
        concert.transpose_diatonic(
            -self.written_to_concert_semitones(),
            -self.written_to_concert_diatonic_steps(),
        )
    }

    pub fn concert_to_written_key(self, concert_key: KeySignature) -> KeySignature {
        concert_key.transpose_by_fifths(self.concert_to_written_fifths_offset())
    }

    pub fn written_to_concert_key(self, written_key: KeySignature) -> KeySignature {
        written_key.transpose_by_fifths(-self.concert_to_written_fifths_offset())
    }

    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::C => "C 调乐器",
            Self::Bb => "Bb 调乐器",
            Self::Eb => "Eb 调乐器",
            Self::F => "F 调乐器",
            Self::A => "A 调乐器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnharmonicPolicy {
    PreferKeySignature,
    PreferSharps,
    PreferFlats,
    PreferNatural,
}

pub fn enumerate_enharmonic_spellings(
    midi: u8,
) -> Result<Vec<SpelledPitch>, KeySignatureTranspositionError> {
    if midi > 127 {
        return Err(KeySignatureTranspositionError::InvalidMidiNote(midi));
    }
    let mut results = Vec::new();
    let midi_i32 = i32::from(midi);
    for octave in -1..=10_i8 {
        for letter in NaturalLetter::all() {
            let natural_midi = (i32::from(octave) + 1) * 12 + i32::from(letter.semitone());
            let offset = midi_i32 - natural_midi;
            if (-2..=2).contains(&offset)
                && let Ok(accidental) = Accidental::from_offset(offset)
            {
                results.push(SpelledPitch::new(letter, accidental, octave));
            }
        }
    }
    Ok(results)
}

fn score_enharmonic_candidate(
    candidate: SpelledPitch,
    key: KeySignature,
    policy: EnharmonicPolicy,
) -> i32 {
    let key_acc = key.signature_accidental_for(candidate.letter);
    let in_key_bonus = if candidate.accidental == key_acc {
        -20
    } else {
        0
    };
    let complexity = i32::from(candidate.accidental.complexity_cost()) * 10;
    let policy_penalty = match policy {
        EnharmonicPolicy::PreferKeySignature => {
            if key.is_sharp_key() && candidate.accidental.semitone_offset() < 0 {
                6
            } else if key.is_flat_key() && candidate.accidental.semitone_offset() > 0 {
                6
            } else {
                0
            }
        }
        EnharmonicPolicy::PreferSharps => match candidate.accidental {
            Accidental::Natural => 0,
            Accidental::Sharp => 1,
            Accidental::Flat => 12,
            Accidental::DoubleSharp => 8,
            Accidental::DoubleFlat => 20,
        },
        EnharmonicPolicy::PreferFlats => match candidate.accidental {
            Accidental::Natural => 0,
            Accidental::Flat => 1,
            Accidental::Sharp => 12,
            Accidental::DoubleFlat => 8,
            Accidental::DoubleSharp => 20,
        },
        EnharmonicPolicy::PreferNatural => match candidate.accidental {
            Accidental::Natural => -10,
            Accidental::Sharp | Accidental::Flat => 5,
            Accidental::DoubleSharp | Accidental::DoubleFlat => 18,
        },
    };
    in_key_bonus + complexity + policy_penalty
}

pub fn normalize_enharmonic_spelling(
    pitch: SpelledPitch,
    key: KeySignature,
    policy: EnharmonicPolicy,
) -> Result<SpelledPitch, KeySignatureTranspositionError> {
    let midi = pitch.midi_note()?;
    let candidates = enumerate_enharmonic_spellings(midi)?;
    let mut best: Option<(i32, SpelledPitch)> = None;
    for candidate in candidates {
        let score = score_enharmonic_candidate(candidate, key, policy);
        match best {
            Some((best_score, _)) if score >= best_score => {}
            _ => best = Some((score, candidate)),
        }
    }
    match best {
        Some((_, chosen)) => Ok(chosen),
        None => Err(KeySignatureTranspositionError::InvalidMidiNote(midi)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccidentalDisplayReason {
    NoneNeeded,
    NewMeasureAccidental,
    OverridesActiveState,
    CancelsToKeySignature,
    ForcedCautionary,
    TiedCarryoverSuppressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderedAccidental {
    pub pitch: SpelledPitch,
    pub displayed: Option<Accidental>,
    pub reason: AccidentalDisplayReason,
    pub is_cautionary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarAccidentalState {
    key: KeySignature,
    overrides: BTreeMap<(i8, NaturalLetter), Accidental>,
    prev_bar_overrides: BTreeMap<(i8, NaturalLetter), Accidental>,
    tied_carryovers: BTreeMap<(i8, NaturalLetter), Accidental>,
}

impl BarAccidentalState {
    pub fn new(key: KeySignature) -> Self {
        Self {
            key,
            overrides: BTreeMap::new(),
            prev_bar_overrides: BTreeMap::new(),
            tied_carryovers: BTreeMap::new(),
        }
    }

    pub fn active_key(&self) -> KeySignature {
        self.key
    }

    pub fn begin_measure(&mut self, new_key: KeySignature) {
        self.prev_bar_overrides = std::mem::take(&mut self.overrides);
        self.tied_carryovers.clear();
        for (slot, acc) in &self.prev_bar_overrides {
            self.tied_carryovers.insert(*slot, *acc);
        }
        self.key = new_key;
    }

    pub fn effective_accidental(&self, octave: i8, letter: NaturalLetter) -> Accidental {
        if let Some(acc) = self.overrides.get(&(octave, letter)) {
            return *acc;
        }
        self.key.signature_accidental_for(letter)
    }

    pub fn active_overrides(&self) -> Vec<(NaturalLetter, Accidental)> {
        self.overrides
            .iter()
            .map(|((_, letter), acc)| (*letter, *acc))
            .collect()
    }

    pub fn process_note(
        &mut self,
        pitch: SpelledPitch,
        is_tied_from_prev_bar: bool,
        force_cautionary: bool,
    ) -> RenderedAccidental {
        let slot = (pitch.octave, pitch.letter);
        let key_acc = self.key.signature_accidental_for(pitch.letter);
        let current_override = self.overrides.get(&slot).copied();

        if is_tied_from_prev_bar && current_override.is_none() {
            if let Some(carried) = self.tied_carryovers.get(&slot).copied()
                && carried == pitch.accidental
            {
                self.overrides.insert(slot, carried);
                return RenderedAccidental {
                    pitch,
                    displayed: None,
                    reason: AccidentalDisplayReason::TiedCarryoverSuppressed,
                    is_cautionary: false,
                };
            }
        }

        let effective = current_override.unwrap_or(key_acc);

        if pitch.accidental == effective {
            if force_cautionary {
                return RenderedAccidental {
                    pitch,
                    displayed: Some(pitch.accidental),
                    reason: AccidentalDisplayReason::ForcedCautionary,
                    is_cautionary: true,
                };
            }
            if current_override.is_none()
                && self
                    .prev_bar_overrides
                    .get(&slot)
                    .is_some_and(|prev| *prev != pitch.accidental)
            {
                return RenderedAccidental {
                    pitch,
                    displayed: Some(pitch.accidental),
                    reason: AccidentalDisplayReason::CancelsToKeySignature,
                    is_cautionary: true,
                };
            }
            return RenderedAccidental {
                pitch,
                displayed: None,
                reason: AccidentalDisplayReason::NoneNeeded,
                is_cautionary: false,
            };
        }

        let reason = if current_override.is_some() {
            if pitch.accidental == key_acc {
                AccidentalDisplayReason::CancelsToKeySignature
            } else {
                AccidentalDisplayReason::OverridesActiveState
            }
        } else {
            AccidentalDisplayReason::NewMeasureAccidental
        };

        self.overrides.insert(slot, pitch.accidental);
        RenderedAccidental {
            pitch,
            displayed: Some(pitch.accidental),
            reason,
            is_cautionary: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CautionaryRecommendation {
    pub pitch: SpelledPitch,
    pub previous_effective: Accidental,
    pub new_effective: Accidental,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChangeAuditReport {
    pub measure_index: u32,
    pub old_key: KeySignature,
    pub new_key: KeySignature,
    pub requires_double_barline: bool,
    pub cancelled_letters: Vec<NaturalLetter>,
    pub switched_direction_letters: Vec<NaturalLetter>,
    pub cautionary_recommendations: Vec<CautionaryRecommendation>,
}

pub fn compute_cautionary_naturals(
    old_key: KeySignature,
    new_key: KeySignature,
) -> Vec<NaturalLetter> {
    let mut cancelled = Vec::new();
    for letter in old_key.affected_letters() {
        let new_acc = new_key.signature_accidental_for(letter);
        if new_acc == Accidental::Natural {
            cancelled.push(letter);
        }
    }
    cancelled
}

pub fn audit_key_change(
    measure_index: u32,
    old_key: KeySignature,
    new_key: KeySignature,
    active_bar_overrides: &[(NaturalLetter, Accidental)],
    next_measure_pitches: &[SpelledPitch],
) -> KeyChangeAuditReport {
    let cancelled_letters = compute_cautionary_naturals(old_key, new_key);
    let mut switched_direction_letters = Vec::new();
    for letter in NaturalLetter::all() {
        let old_acc = old_key.signature_accidental_for(letter);
        let new_acc = new_key.signature_accidental_for(letter);
        if (old_acc == Accidental::Sharp && new_acc == Accidental::Flat)
            || (old_acc == Accidental::Flat && new_acc == Accidental::Sharp)
        {
            switched_direction_letters.push(letter);
        }
    }

    let mut override_map: BTreeMap<NaturalLetter, Accidental> = BTreeMap::new();
    for (letter, acc) in active_bar_overrides {
        override_map.insert(*letter, *acc);
    }

    let mut cautionary_recommendations = Vec::new();
    for pitch in next_measure_pitches {
        let new_effective = new_key.signature_accidental_for(pitch.letter);
        let prev_effective = override_map
            .get(&pitch.letter)
            .copied()
            .unwrap_or_else(|| old_key.signature_accidental_for(pitch.letter));
        if pitch.accidental == new_effective && prev_effective != new_effective {
            let reason = if override_map.contains_key(&pitch.letter) {
                format!(
                    "音级 {} 取消上一小节临时变音记号并回归新调号",
                    pitch.letter.label()
                )
            } else {
                format!(
                    "音级 {} 受调号变更影响，建议加注警示记号",
                    pitch.letter.label()
                )
            };
            cautionary_recommendations.push(CautionaryRecommendation {
                pitch: *pitch,
                previous_effective: prev_effective,
                new_effective,
                reason,
            });
        }
    }

    KeyChangeAuditReport {
        measure_index,
        old_key,
        new_key,
        requires_double_barline: old_key != new_key,
        cancelled_letters,
        switched_direction_letters,
        cautionary_recommendations,
    }
}

#[cfg(test)]
mod tests;
