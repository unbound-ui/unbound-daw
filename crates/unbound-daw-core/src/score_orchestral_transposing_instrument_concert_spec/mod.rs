use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TranspositionError {
    MidiOutOfRange(i16),
    OctaveOutOfRange(i8),
    InvalidLetter(String),
    AlterationOutOfRange(i8),
    InvalidKeyFifths(i8),
    InstrumentNotFound(String),
    DuplicateInstrumentId(String),
    EmptyPartId,
    EmptyLabel,
    PartNotFound(String),
    DuplicatePartId(String),
    DuplicateNoteId(String),
    EnharmonicLimitExceeded(i8, i8),
    InvalidMeasure(u32),
    InvalidTick(u32),
    PolicyViolation(String),
    InvalidInterval(i8, i8),
    InvalidReferencePitch(String),
    KeySignatureMismatch(String, String),
    CueRangeInvalid(u32, u32),
}

impl fmt::Display for TranspositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MidiOutOfRange(m) => write!(f, "MIDI 音高超出有效范围 (0..=127): {m}"),
            Self::OctaveOutOfRange(o) => write!(f, "八度值超出有效范围 (-1..=9): {o}"),
            Self::InvalidLetter(r) => write!(f, "无效的音名字符: {r}"),
            Self::AlterationOutOfRange(a) => write!(f, "变音记号偏移超出允许范围 (-3..=3): {a}"),
            Self::InvalidKeyFifths(k) => write!(f, "调号五度圈索引超出有效范围 (-7..=7): {k}"),
            Self::InstrumentNotFound(id) => write!(f, "未找到移调乐器定义: {id}"),
            Self::DuplicateInstrumentId(id) => write!(f, "移调乐器标识重复: {id}"),
            Self::EmptyPartId => write!(f, "声部标识不能为空"),
            Self::EmptyLabel => write!(f, "名称或标签不能为空"),
            Self::PartNotFound(id) => write!(f, "未找到目标声部: {id}"),
            Self::DuplicatePartId(id) => write!(f, "声部标识重复: {id}"),
            Self::DuplicateNoteId(id) => write!(f, "音符标识重复: {id}"),
            Self::EnharmonicLimitExceeded(lim, act) => {
                write!(f, "等音拼写变音记号超出策略上限 {lim}，实际为 {act}")
            }
            Self::InvalidMeasure(m) => write!(f, "小节号无效，必须大于 0: {m}"),
            Self::InvalidTick(t) => write!(f, "拍点刻度无效: {t}"),
            Self::PolicyViolation(d) => write!(f, "违反移调或拼写策略: {d}"),
            Self::InvalidInterval(d, s) => write!(f, "移调音程无效: 音级步进 {d}，半音数 {s}"),
            Self::InvalidReferencePitch(a) => write!(f, "基准音高 A4 频率无效: {a}"),
            Self::KeySignatureMismatch(id, d) => write!(f, "声部 {id} 调号不一致: {d}"),
            Self::CueRangeInvalid(s, e) => write!(f, "提示音符小节范围无效: 起始 {s} > 结束 {e}"),
        }
    }
}

impl std::error::Error for TranspositionError {}

pub type TranspositionResult<T> = Result<T, TranspositionError>;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Letter {
    pub fn all() -> [Letter; 7] {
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

    pub fn diatonic_index(self) -> i32 {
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

    pub fn from_diatonic_index(index: i32) -> Letter {
        match index.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn natural_semitone(self) -> i32 {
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

    pub fn next(self) -> Letter {
        Self::from_diatonic_index(self.diatonic_index() + 1)
    }

    pub fn prev(self) -> Letter {
        Self::from_diatonic_index(self.diatonic_index() - 1)
    }

    pub fn parse_char(c: char) -> TranspositionResult<Letter> {
        match c.to_ascii_uppercase() {
            'C' => Ok(Self::C),
            'D' => Ok(Self::D),
            'E' => Ok(Self::E),
            'F' => Ok(Self::F),
            'G' => Ok(Self::G),
            'A' => Ok(Self::A),
            'B' => Ok(Self::B),
            _ => Err(TranspositionError::InvalidLetter(c.to_string())),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalStyle {
    Standard,
    SharpPreferred,
    FlatPreferred,
    DoubleAllowed,
    StrictNoDouble,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pitch {
    letter: Letter,
    alter: i8,
    octave: i8,
}

impl Pitch {
    pub fn new(letter: Letter, alter: i8, octave: i8) -> TranspositionResult<Self> {
        if !(-3..=3).contains(&alter) {
            return Err(TranspositionError::AlterationOutOfRange(alter));
        }
        if !(-1..=9).contains(&octave) {
            return Err(TranspositionError::OctaveOutOfRange(octave));
        }
        let p = Self {
            letter,
            alter,
            octave,
        };
        let _ = p.to_midi()?;
        Ok(p)
    }

    pub fn letter(self) -> Letter {
        self.letter
    }

    pub fn alter(self) -> i8 {
        self.alter
    }

    pub fn octave(self) -> i8 {
        self.octave
    }

    pub fn to_midi(self) -> TranspositionResult<i16> {
        let midi = i32::from(self.octave + 1) * 12
            + self.letter.natural_semitone()
            + i32::from(self.alter);
        if !(0..=127).contains(&midi) {
            return Err(TranspositionError::MidiOutOfRange(midi as i16));
        }
        Ok(midi as i16)
    }

    pub fn to_diatonic_step(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.diatonic_index()
    }

    pub fn pitch_class(self) -> u8 {
        (self.letter.natural_semitone() + i32::from(self.alter)).rem_euclid(12) as u8
    }

    pub fn is_enharmonic_with(self, other: Pitch) -> bool {
        match (self.to_midi(), other.to_midi()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }

    pub fn accidental_symbol(self) -> &'static str {
        match self.alter {
            -3 => "bbb",
            -2 => "bb",
            -1 => "b",
            0 => "",
            1 => "#",
            2 => "##",
            3 => "###",
            _ => "",
        }
    }

    pub fn accidental_zh(self) -> &'static str {
        match self.alter {
            -3 => "三降",
            -2 => "重降",
            -1 => "降",
            0 => "本位",
            1 => "升",
            2 => "重升",
            3 => "三升",
            _ => "未知",
        }
    }

    pub fn format_scientific(self) -> String {
        format!(
            "{}{}{}",
            self.letter.as_str(),
            self.accidental_symbol(),
            self.octave
        )
    }

    pub fn format_chinese(self) -> String {
        format!(
            "{}{}{}",
            self.accidental_zh(),
            self.letter.as_str(),
            self.octave
        )
    }

    pub fn transpose_by(self, interval: DiatonicInterval) -> TranspositionResult<Self> {
        let base_midi = self.to_midi()?;
        let target_midi = i32::from(base_midi) + i32::from(interval.semitones);
        if !(0..=127).contains(&target_midi) {
            return Err(TranspositionError::MidiOutOfRange(target_midi as i16));
        }
        let target_step = self.to_diatonic_step() + i32::from(interval.diatonic_steps);
        let target_octave = target_step.div_euclid(7) as i8;
        let target_letter = Letter::from_diatonic_index(target_step);
        let natural_midi = i32::from(target_octave + 1) * 12 + target_letter.natural_semitone();
        let target_alter = (target_midi - natural_midi) as i8;
        Pitch::new(target_letter, target_alter, target_octave)
    }

    pub fn from_midi_with_bias(midi: i16, prefer_flats: bool) -> TranspositionResult<Self> {
        if !(0..=127).contains(&midi) {
            return Err(TranspositionError::MidiOutOfRange(midi));
        }
        let octave = (midi / 12) as i8 - 1;
        let (letter, alter) = match ((midi % 12) as u8, prefer_flats) {
            (0, _) => (Letter::C, 0),
            (1, false) => (Letter::C, 1),
            (1, true) => (Letter::D, -1),
            (2, _) => (Letter::D, 0),
            (3, false) => (Letter::D, 1),
            (3, true) => (Letter::E, -1),
            (4, _) => (Letter::E, 0),
            (5, _) => (Letter::F, 0),
            (6, false) => (Letter::F, 1),
            (6, true) => (Letter::G, -1),
            (7, _) => (Letter::G, 0),
            (8, false) => (Letter::G, 1),
            (8, true) => (Letter::A, -1),
            (9, _) => (Letter::A, 0),
            (10, false) => (Letter::A, 1),
            (10, true) => (Letter::B, -1),
            (11, _) => (Letter::B, 0),
            _ => (Letter::C, 0),
        };
        Pitch::new(letter, alter, octave)
    }

    pub fn has_double_accidental(self) -> bool {
        self.alter.abs() == 2
    }

    pub fn has_triple_accidental(self) -> bool {
        self.alter.abs() >= 3
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiatonicInterval {
    diatonic_steps: i8,
    semitones: i8,
}

impl DiatonicInterval {
    pub fn new(diatonic_steps: i8, semitones: i8) -> TranspositionResult<Self> {
        if !(-28..=28).contains(&diatonic_steps) || !(-48..=48).contains(&semitones) {
            return Err(TranspositionError::InvalidInterval(
                diatonic_steps,
                semitones,
            ));
        }
        Ok(Self {
            diatonic_steps,
            semitones,
        })
    }

    pub fn unison() -> Self {
        Self {
            diatonic_steps: 0,
            semitones: 0,
        }
    }

    pub fn octave_up() -> Self {
        Self {
            diatonic_steps: 7,
            semitones: 12,
        }
    }

    pub fn octave_down() -> Self {
        Self {
            diatonic_steps: -7,
            semitones: -12,
        }
    }

    pub fn two_octaves_up() -> Self {
        Self {
            diatonic_steps: 14,
            semitones: 24,
        }
    }

    pub fn major_second_up() -> Self {
        Self {
            diatonic_steps: 1,
            semitones: 2,
        }
    }

    pub fn major_second_down() -> Self {
        Self {
            diatonic_steps: -1,
            semitones: -2,
        }
    }

    pub fn minor_third_up() -> Self {
        Self {
            diatonic_steps: 2,
            semitones: 3,
        }
    }

    pub fn minor_third_down() -> Self {
        Self {
            diatonic_steps: -2,
            semitones: -3,
        }
    }

    pub fn perfect_fifth_down() -> Self {
        Self {
            diatonic_steps: -4,
            semitones: -7,
        }
    }

    pub fn major_sixth_down() -> Self {
        Self {
            diatonic_steps: -5,
            semitones: -9,
        }
    }

    pub fn major_ninth_down() -> Self {
        Self {
            diatonic_steps: -8,
            semitones: -14,
        }
    }

    pub fn major_tenth_down() -> Self {
        Self {
            diatonic_steps: -9,
            semitones: -16,
        }
    }

    pub fn diatonic_steps(self) -> i8 {
        self.diatonic_steps
    }

    pub fn semitones(self) -> i8 {
        self.semitones
    }

    pub fn inverse(self) -> Self {
        Self {
            diatonic_steps: -self.diatonic_steps,
            semitones: -self.semitones,
        }
    }

    pub fn combine(self, other: Self) -> TranspositionResult<Self> {
        Self::new(
            self.diatonic_steps.saturating_add(other.diatonic_steps),
            self.semitones.saturating_add(other.semitones),
        )
    }

    pub fn is_unison(self) -> bool {
        self.diatonic_steps == 0 && self.semitones == 0
    }

    pub fn is_octave_only(self) -> bool {
        self.diatonic_steps % 7 == 0 && self.semitones % 12 == 0
    }

    pub fn fifth_circle_delta(self) -> i8 {
        let s = i32::from(self.semitones).rem_euclid(12);
        let d = i32::from(self.diatonic_steps).rem_euclid(7);
        for fifths in -6i8..=6i8 {
            if (i32::from(fifths) * 7).rem_euclid(12) == s
                && (i32::from(fifths) * 4).rem_euclid(7) == d
            {
                return fifths;
            }
        }
        0
    }

    pub fn chinese_label(self) -> String {
        if self.is_unison() {
            return String::from("纯一度（同度）");
        }
        let dir = if self.semitones >= 0 {
            "向上"
        } else {
            "向下"
        };
        format!(
            "{dir}{}度（{}半音）",
            self.diatonic_steps.abs() + 1,
            self.semitones.abs()
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> TranspositionResult<Self> {
        if !(-7..=7).contains(&fifths) {
            return Err(TranspositionError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn is_theoretical_extreme(self) -> bool {
        self.fifths.abs() >= 6
    }

    pub fn prefer_flats(self) -> bool {
        self.fifths < 0
    }

    pub fn transpose_raw_fifths(self, delta_fifths: i8) -> i8 {
        self.fifths.saturating_add(delta_fifths)
    }

    pub fn transpose_by_interval(
        self,
        interval: DiatonicInterval,
        simplify_theoretical: bool,
    ) -> TranspositionResult<(Self, bool)> {
        let mut next = i32::from(self.fifths) + i32::from(interval.fifth_circle_delta());
        let mut simplified = false;
        if next > 7 {
            next -= 12;
            simplified = true;
        } else if next < -7 {
            next += 12;
            simplified = true;
        } else if simplify_theoretical && next.abs() >= 7 {
            next = if next > 0 { next - 12 } else { next + 12 };
            simplified = true;
        }
        Ok((Self::new(next as i8, self.mode)?, simplified))
    }

    pub fn enharmonic_equivalent(self) -> Option<Self> {
        if self.fifths >= 5 {
            KeySignature::new(self.fifths - 12, self.mode).ok()
        } else if self.fifths <= -5 {
            KeySignature::new(self.fifths + 12, self.mode).ok()
        } else {
            None
        }
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let major_pc = (i32::from(self.fifths) * 7).rem_euclid(12);
        match self.mode {
            KeyMode::Major => major_pc as u8,
            KeyMode::Minor => (major_pc + 9).rem_euclid(12) as u8,
        }
    }

    pub fn alteration_map(self) -> BTreeMap<Letter, i8> {
        let mut map = BTreeMap::new();
        for l in Letter::all() {
            map.insert(l, 0);
        }
        let sharps = [
            Letter::F,
            Letter::C,
            Letter::G,
            Letter::D,
            Letter::A,
            Letter::E,
            Letter::B,
        ];
        let flats = [
            Letter::B,
            Letter::E,
            Letter::A,
            Letter::D,
            Letter::G,
            Letter::C,
            Letter::F,
        ];
        if self.fifths > 0 {
            for l in sharps.iter().take((self.fifths as usize).min(7)) {
                map.insert(*l, 1);
            }
        } else if self.fifths < 0 {
            for l in flats.iter().take(((-self.fifths) as usize).min(7)) {
                map.insert(*l, -1);
            }
        }
        map
    }

    pub fn format_label_zh(self) -> String {
        let majors = [
            "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
        ];
        let minors = [
            "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#",
        ];
        let idx = (self.fifths + 7) as usize;
        let root = match self.mode {
            KeyMode::Major => majors.get(idx).copied().unwrap_or("C"),
            KeyMode::Minor => minors.get(idx).copied().unwrap_or("A"),
        };
        format!("{root}{}", self.mode.chinese_name())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnharmonicDirection {
    PreferSharps,
    PreferFlats,
    PreferNatural,
    MatchKeySignature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellingPolicy {
    pub max_abs_alter: i8,
    pub allow_double_accidentals: bool,
    pub simplify_theoretical_keys: bool,
    pub prefer_key_side: bool,
    pub courtesy_accidental_on_bar_change: bool,
    pub style: AccidentalStyle,
}

impl Default for SpellingPolicy {
    fn default() -> Self {
        Self {
            max_abs_alter: 2,
            allow_double_accidentals: true,
            simplify_theoretical_keys: true,
            prefer_key_side: true,
            courtesy_accidental_on_bar_change: true,
            style: AccidentalStyle::Standard,
        }
    }
}

impl SpellingPolicy {
    pub fn strict_no_double() -> Self {
        Self {
            max_abs_alter: 1,
            allow_double_accidentals: false,
            style: AccidentalStyle::StrictNoDouble,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> TranspositionResult<()> {
        if !(1..=3).contains(&self.max_abs_alter) {
            return Err(TranspositionError::PolicyViolation(String::from(
                "变音记号上限必须在 1..=3 之间",
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnharmonicCandidate {
    pub pitch: Pitch,
    pub score: i32,
    pub alter_penalty: i32,
    pub key_penalty: i32,
    pub is_double: bool,
    pub is_triple: bool,
    pub reason: String,
}

pub struct EnharmonicSpellingEngine;

impl EnharmonicSpellingEngine {
    pub fn candidates_for_midi(
        midi: i16,
        key: KeySignature,
        direction: EnharmonicDirection,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Vec<EnharmonicCandidate>> {
        policy.validate()?;
        if !(0..=127).contains(&midi) {
            return Err(TranspositionError::MidiOutOfRange(midi));
        }
        let key_map = key.alteration_map();
        let mut results = Vec::new();
        for octave in -1i8..=9i8 {
            for letter in Letter::all() {
                let nat_midi = i32::from(octave + 1) * 12 + letter.natural_semitone();
                let diff = i32::from(midi) - nat_midi;
                if diff.abs() > i32::from(policy.max_abs_alter) {
                    continue;
                }
                let alter = diff as i8;
                if !policy.allow_double_accidentals && alter.abs() >= 2 {
                    continue;
                }
                let pitch = Pitch::new(letter, alter, octave)?;
                let key_alter = key_map.get(&letter).copied().unwrap_or(0);
                let alter_penalty = i32::from(alter.abs()) * 10
                    + if alter.abs() >= 3 {
                        80
                    } else if alter.abs() == 2 {
                        35
                    } else {
                        0
                    };
                let key_penalty = if alter == key_alter {
                    0
                } else if alter == 0 {
                    12
                } else if (alter > 0 && key.fifths() < 0) || (alter < 0 && key.fifths() > 0) {
                    28
                } else {
                    18
                };
                let dir_bonus = match direction {
                    EnharmonicDirection::PreferSharps => {
                        if alter > 0 {
                            -15
                        } else if alter < 0 {
                            15
                        } else {
                            0
                        }
                    }
                    EnharmonicDirection::PreferFlats => {
                        if alter < 0 {
                            -15
                        } else if alter > 0 {
                            15
                        } else {
                            0
                        }
                    }
                    EnharmonicDirection::PreferNatural => {
                        if alter == 0 {
                            -25
                        } else {
                            10
                        }
                    }
                    EnharmonicDirection::MatchKeySignature => {
                        if alter == key_alter {
                            -20
                        } else {
                            5
                        }
                    }
                };
                let style_adj = match policy.style {
                    AccidentalStyle::SharpPreferred if alter < 0 => 12,
                    AccidentalStyle::FlatPreferred if alter > 0 => 12,
                    _ => 0,
                };
                let reason = if alter == key_alter {
                    String::from("符合当前调号自然音")
                } else if alter == 0 {
                    String::from("自然音拼写")
                } else if alter.abs() >= 2 {
                    String::from("重变音候选")
                } else {
                    String::from("半音等音候选")
                };
                results.push(EnharmonicCandidate {
                    pitch,
                    score: alter_penalty + key_penalty + dir_bonus + style_adj,
                    alter_penalty,
                    key_penalty,
                    is_double: alter.abs() == 2,
                    is_triple: alter.abs() >= 3,
                    reason,
                });
            }
        }
        results.sort_by(|a, b| {
            a.score
                .cmp(&b.score)
                .then_with(|| a.pitch.alter().abs().cmp(&b.pitch.alter().abs()))
                .then_with(|| a.pitch.letter().cmp(&b.pitch.letter()))
        });
        Ok(results)
    }

    pub fn respell_pitch(
        pitch: Pitch,
        key: KeySignature,
        direction: EnharmonicDirection,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Pitch> {
        let candidates = Self::candidates_for_midi(pitch.to_midi()?, key, direction, policy)?;
        candidates
            .first()
            .map(|c| c.pitch)
            .ok_or(TranspositionError::EnharmonicLimitExceeded(
                policy.max_abs_alter,
                pitch.alter(),
            ))
    }

    pub fn respell_if_needed(
        pitch: Pitch,
        key: KeySignature,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<(Pitch, bool)> {
        let needs = pitch.alter().abs() > policy.max_abs_alter
            || (!policy.allow_double_accidentals && pitch.alter().abs() >= 2)
            || (policy.style == AccidentalStyle::SharpPreferred && pitch.alter() < 0)
            || (policy.style == AccidentalStyle::FlatPreferred && pitch.alter() > 0);
        if !needs {
            return Ok((pitch, false));
        }
        let dir = if policy.style == AccidentalStyle::SharpPreferred {
            EnharmonicDirection::PreferSharps
        } else if policy.style == AccidentalStyle::FlatPreferred {
            EnharmonicDirection::PreferFlats
        } else if policy.prefer_key_side {
            EnharmonicDirection::MatchKeySignature
        } else {
            EnharmonicDirection::PreferNatural
        };
        let next = Self::respell_pitch(pitch, key, dir, policy)?;
        Ok((next, next != pitch))
    }

    pub fn respell_for_melodic_context(
        prev: Option<Pitch>,
        current: Pitch,
        next: Option<Pitch>,
        key: KeySignature,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Pitch> {
        let cur = current.to_midi()?;
        let pm = prev.and_then(|p| p.to_midi().ok()).unwrap_or(cur);
        let nm = next.and_then(|n| n.to_midi().ok()).unwrap_or(cur);
        let dir = if nm > pm {
            EnharmonicDirection::PreferSharps
        } else if nm < pm {
            EnharmonicDirection::PreferFlats
        } else {
            EnharmonicDirection::MatchKeySignature
        };
        Self::respell_pitch(current, key, dir, policy)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentFamily {
    Woodwind,
    Brass,
    Percussion,
    Keyboard,
    Strings,
}

impl InstrumentFamily {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Woodwind => "木管组",
            Self::Brass => "铜管组",
            Self::Percussion => "打击乐组",
            Self::Keyboard => "键盘组",
            Self::Strings => "弦乐组",
        }
    }

    pub fn base_score_order(self) -> u16 {
        match self {
            Self::Woodwind => 100,
            Self::Brass => 200,
            Self::Percussion => 300,
            Self::Keyboard => 400,
            Self::Strings => 500,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    Treble8va,
    Treble15ma,
    Treble8vb,
    Alto,
    Tenor,
    Bass,
    Bass8vb,
}

impl ClefKind {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Treble8va => "高八度高音谱号",
            Self::Treble15ma => "高两个八度高音谱号",
            Self::Treble8vb => "低八度高音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Bass => "低音谱号",
            Self::Bass8vb => "低八度低音谱号",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScorePitchMode {
    Concert,
    Written,
}

impl ScorePitchMode {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Concert => "实音总谱模式",
            Self::Written => "记谱分谱模式",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Concert => Self::Written,
            Self::Written => Self::Concert,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HornNotationConvention {
    ModernSoundingBassClef,
    OldBassClefLow,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PlayableRange {
    pub concert_min_midi: u8,
    pub concert_max_midi: u8,
    pub comfortable_min_midi: u8,
    pub comfortable_max_midi: u8,
}

impl PlayableRange {
    pub fn new(min: u8, max: u8, cmin: u8, cmax: u8) -> Self {
        Self {
            concert_min_midi: min,
            concert_max_midi: max,
            comfortable_min_midi: cmin,
            comfortable_max_midi: cmax,
        }
    }

    pub fn is_playable(self, midi: i16) -> bool {
        midi >= i16::from(self.concert_min_midi) && midi <= i16::from(self.concert_max_midi)
    }

    pub fn is_comfortable(self, midi: i16) -> bool {
        midi >= i16::from(self.comfortable_min_midi) && midi <= i16::from(self.comfortable_max_midi)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransposingInstrumentSpec {
    pub id: String,
    pub name_zh: String,
    pub abbreviation: String,
    pub family: InstrumentFamily,
    pub written_to_concert: DiatonicInterval,
    pub concert_to_written: DiatonicInterval,
    pub default_clef: ClefKind,
    pub alternate_clefs: Vec<ClefKind>,
    pub key_signature_applies: bool,
    pub horn_convention: Option<HornNotationConvention>,
    pub playable_range: PlayableRange,
    pub score_order_rank: u16,
}

impl TransposingInstrumentSpec {
    pub fn is_transposing(&self) -> bool {
        !self.written_to_concert.is_unison()
    }

    pub fn supports_clef(&self, clef: ClefKind) -> bool {
        self.default_clef == clef || self.alternate_clefs.contains(&clef)
    }

    pub fn verify_inverse_consistency(&self) -> bool {
        self.written_to_concert
            .combine(self.concert_to_written)
            .map(|c| c.is_unison())
            .unwrap_or(false)
    }
}

#[derive(Clone, Debug)]
pub struct InstrumentCatalog {
    specs: BTreeMap<String, TransposingInstrumentSpec>,
}

impl Default for InstrumentCatalog {
    fn default() -> Self {
        Self::standard_orchestra()
    }
}

impl InstrumentCatalog {
    pub fn empty() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: TransposingInstrumentSpec) -> TranspositionResult<()> {
        if spec.id.trim().is_empty() {
            return Err(TranspositionError::EmptyPartId);
        }
        if !spec.verify_inverse_consistency() {
            return Err(TranspositionError::InvalidInterval(
                spec.written_to_concert.diatonic_steps(),
                spec.written_to_concert.semitones(),
            ));
        }
        if self.specs.contains_key(&spec.id) {
            return Err(TranspositionError::DuplicateInstrumentId(spec.id));
        }
        self.specs.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, id: &str) -> TranspositionResult<&TransposingInstrumentSpec> {
        self.specs
            .get(id)
            .ok_or_else(|| TranspositionError::InstrumentNotFound(id.to_string()))
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn ids_by_family(&self, family: InstrumentFamily) -> Vec<String> {
        let mut items: Vec<_> = self.specs.values().filter(|s| s.family == family).collect();
        items.sort_by_key(|s| (s.score_order_rank, s.id.clone()));
        items.into_iter().map(|s| s.id.clone()).collect()
    }

    pub fn all_sorted(&self) -> Vec<&TransposingInstrumentSpec> {
        let mut items: Vec<_> = self.specs.values().collect();
        items.sort_by_key(|s| {
            (
                s.family.base_score_order(),
                s.score_order_rank,
                s.id.clone(),
            )
        });
        items
    }

    fn add_entry(
        &mut self,
        id: &str,
        name_zh: &str,
        abbr: &str,
        family: InstrumentFamily,
        w2c: DiatonicInterval,
        clef: ClefKind,
        alt: &[ClefKind],
        key_applies: bool,
        horn: Option<HornNotationConvention>,
        range: (u8, u8, u8, u8),
        rank: u16,
    ) {
        let _ = self.register(TransposingInstrumentSpec {
            id: id.to_string(),
            name_zh: name_zh.to_string(),
            abbreviation: abbr.to_string(),
            family,
            written_to_concert: w2c,
            concert_to_written: w2c.inverse(),
            default_clef: clef,
            alternate_clefs: alt.to_vec(),
            key_signature_applies: key_applies,
            horn_convention: horn,
            playable_range: PlayableRange::new(range.0, range.1, range.2, range.3),
            score_order_rank: rank,
        });
    }

    pub fn standard_orchestra() -> Self {
        let mut c = Self::empty();
        let ww = InstrumentFamily::Woodwind;
        let br = InstrumentFamily::Brass;
        let pr = InstrumentFamily::Percussion;
        let kb = InstrumentFamily::Keyboard;
        let st = InstrumentFamily::Strings;
        let t = ClefKind::Treble;
        let b = ClefKind::Bass;
        let hc = Some(HornNotationConvention::ModernSoundingBassClef);
        c.add_entry(
            "piccolo_c",
            "短笛（C调）",
            "Picc.",
            ww,
            DiatonicInterval::octave_up(),
            t,
            &[ClefKind::Treble8va],
            true,
            None,
            (74, 108, 76, 103),
            10,
        );
        c.add_entry(
            "flute_c",
            "长笛（C调）",
            "Fl.",
            ww,
            DiatonicInterval::unison(),
            t,
            &[],
            true,
            None,
            (59, 98, 62, 93),
            20,
        );
        c.add_entry(
            "alto_flute_g",
            "中音长笛（G调）",
            "A.Fl.",
            ww,
            DiatonicInterval::perfect_fifth_down(),
            t,
            &[],
            true,
            None,
            (55, 91, 58, 86),
            25,
        );
        c.add_entry(
            "bass_flute_c",
            "低音长笛（C调）",
            "B.Fl.",
            ww,
            DiatonicInterval::octave_down(),
            t,
            &[ClefKind::Treble8vb],
            true,
            None,
            (48, 84, 52, 79),
            28,
        );
        c.add_entry(
            "oboe_c",
            "双簧管（C调）",
            "Ob.",
            ww,
            DiatonicInterval::unison(),
            t,
            &[],
            true,
            None,
            (58, 93, 60, 88),
            30,
        );
        c.add_entry(
            "english_horn_f",
            "英国管（F调）",
            "E.Hn.",
            ww,
            DiatonicInterval::perfect_fifth_down(),
            t,
            &[],
            true,
            None,
            (52, 81, 55, 77),
            35,
        );
        c.add_entry(
            "clarinet_eb",
            "降E调小单簧管",
            "EbCl.",
            ww,
            DiatonicInterval::minor_third_up(),
            t,
            &[],
            true,
            None,
            (55, 96, 58, 91),
            40,
        );
        c.add_entry(
            "clarinet_bb",
            "降B调单簧管",
            "BbCl.",
            ww,
            DiatonicInterval::major_second_down(),
            t,
            &[],
            true,
            None,
            (50, 94, 52, 88),
            42,
        );
        c.add_entry(
            "clarinet_a",
            "A调单簧管",
            "ACl.",
            ww,
            DiatonicInterval::minor_third_down(),
            t,
            &[],
            true,
            None,
            (49, 93, 51, 87),
            44,
        );
        c.add_entry(
            "bass_clarinet_bb",
            "降B调低音单簧管",
            "B.Cl.",
            ww,
            DiatonicInterval::major_ninth_down(),
            t,
            &[b],
            true,
            None,
            (34, 79, 38, 72),
            46,
        );
        c.add_entry(
            "bassoon_c",
            "大管（C调）",
            "Bsn.",
            ww,
            DiatonicInterval::unison(),
            b,
            &[ClefKind::Tenor],
            true,
            None,
            (34, 75, 36, 70),
            50,
        );
        c.add_entry(
            "contrabassoon_c",
            "低音大管（C调）",
            "C.Bsn.",
            ww,
            DiatonicInterval::octave_down(),
            b,
            &[ClefKind::Bass8vb],
            true,
            None,
            (22, 60, 26, 55),
            55,
        );
        c.add_entry(
            "alto_sax_eb",
            "降E调中音萨克斯",
            "A.Sax.",
            ww,
            DiatonicInterval::major_sixth_down(),
            t,
            &[],
            true,
            None,
            (49, 81, 51, 76),
            62,
        );
        c.add_entry(
            "tenor_sax_bb",
            "降B调次中音萨克斯",
            "T.Sax.",
            ww,
            DiatonicInterval::major_ninth_down(),
            t,
            &[],
            true,
            None,
            (44, 75, 46, 70),
            64,
        );
        c.add_entry(
            "baritone_sax_eb",
            "降E调上低音萨克斯",
            "B.Sax.",
            ww,
            DiatonicInterval::major_tenth_down(),
            t,
            &[],
            true,
            None,
            (36, 68, 39, 63),
            66,
        );
        c.add_entry(
            "horn_f",
            "F调圆号",
            "Hn.",
            br,
            DiatonicInterval::perfect_fifth_down(),
            t,
            &[b],
            false,
            hc,
            (34, 77, 41, 72),
            10,
        );
        c.add_entry(
            "horn_eb",
            "降E调圆号",
            "EbHn.",
            br,
            DiatonicInterval::major_sixth_down(),
            t,
            &[b],
            false,
            hc,
            (32, 75, 39, 70),
            15,
        );
        c.add_entry(
            "trumpet_bb",
            "降B调小号",
            "BbTpt.",
            br,
            DiatonicInterval::major_second_down(),
            t,
            &[],
            true,
            None,
            (52, 82, 55, 77),
            20,
        );
        c.add_entry(
            "trumpet_c",
            "C调小号",
            "CTpt.",
            br,
            DiatonicInterval::unison(),
            t,
            &[],
            true,
            None,
            (54, 84, 57, 79),
            22,
        );
        c.add_entry(
            "trumpet_d",
            "D调小号",
            "DTpt.",
            br,
            DiatonicInterval::major_second_up(),
            t,
            &[],
            true,
            None,
            (56, 86, 59, 81),
            24,
        );
        c.add_entry(
            "trombone_c",
            "长号（C调）",
            "Tbn.",
            br,
            DiatonicInterval::unison(),
            b,
            &[ClefKind::Tenor, ClefKind::Alto],
            true,
            None,
            (40, 72, 43, 67),
            30,
        );
        c.add_entry(
            "tuba_c",
            "大号（C调）",
            "Tba.",
            br,
            DiatonicInterval::unison(),
            b,
            &[],
            true,
            None,
            (26, 60, 29, 55),
            40,
        );
        c.add_entry(
            "glockenspiel_c",
            "钟琴（C调）",
            "Glock.",
            pr,
            DiatonicInterval::two_octaves_up(),
            t,
            &[ClefKind::Treble15ma],
            true,
            None,
            (79, 108, 81, 105),
            10,
        );
        c.add_entry(
            "xylophone_c",
            "木琴（C调）",
            "Xyl.",
            pr,
            DiatonicInterval::octave_up(),
            t,
            &[ClefKind::Treble8va],
            true,
            None,
            (65, 108, 67, 103),
            20,
        );
        c.add_entry(
            "celesta_c",
            "钢片琴（C调）",
            "Cel.",
            kb,
            DiatonicInterval::octave_up(),
            t,
            &[b],
            true,
            None,
            (48, 108, 52, 103),
            10,
        );
        c.add_entry(
            "guitar_c",
            "吉他（C调）",
            "Gtr.",
            st,
            DiatonicInterval::octave_down(),
            ClefKind::Treble8vb,
            &[t],
            true,
            None,
            (40, 88, 43, 81),
            10,
        );
        c.add_entry(
            "double_bass_c",
            "低音提琴（C调）",
            "Cb.",
            st,
            DiatonicInterval::octave_down(),
            b,
            &[ClefKind::Tenor, ClefKind::Bass8vb],
            true,
            None,
            (28, 67, 31, 60),
            50,
        );
        c
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalVisibility {
    Hidden,
    Show,
    CourtesyParenthesized,
    ForceNaturalCancel,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteRole {
    Melody,
    Harmony,
    CueNote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreNoteEvent {
    pub id: String,
    pub measure: u32,
    pub beat_tick: u32,
    pub duration_ticks: u32,
    pub pitch: Pitch,
    pub velocity: u8,
    pub tied_from_previous: bool,
    pub accidental_visibility: AccidentalVisibility,
    pub note_role: NoteRole,
}

impl ScoreNoteEvent {
    pub fn new(
        id: &str,
        measure: u32,
        beat_tick: u32,
        duration_ticks: u32,
        pitch: Pitch,
    ) -> TranspositionResult<Self> {
        if id.trim().is_empty() {
            return Err(TranspositionError::EmptyLabel);
        }
        if measure == 0 {
            return Err(TranspositionError::InvalidMeasure(measure));
        }
        if duration_ticks == 0 {
            return Err(TranspositionError::InvalidTick(duration_ticks));
        }
        Ok(Self {
            id: id.to_string(),
            measure,
            beat_tick,
            duration_ticks,
            pitch,
            velocity: 96,
            tied_from_previous: false,
            accidental_visibility: AccidentalVisibility::Hidden,
            note_role: NoteRole::Melody,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorePart {
    pub id: String,
    pub instrument_id: String,
    pub label: String,
    pub mode: ScorePitchMode,
    pub active_clef: ClefKind,
    pub concert_key: KeySignature,
    pub written_key: KeySignature,
    pub horn_convention: Option<HornNotationConvention>,
    pub notes: Vec<ScoreNoteEvent>,
}

impl ScorePart {
    pub fn new(
        id: &str,
        instrument_id: &str,
        label: &str,
        mode: ScorePitchMode,
        concert_key: KeySignature,
        spec: &TransposingInstrumentSpec,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Self> {
        if id.trim().is_empty() {
            return Err(TranspositionError::EmptyPartId);
        }
        if label.trim().is_empty() {
            return Err(TranspositionError::EmptyLabel);
        }
        let (written_key, _) = suggest_written_key_signature(concert_key, spec, policy)?;
        Ok(Self {
            id: id.to_string(),
            instrument_id: instrument_id.to_string(),
            label: label.to_string(),
            mode,
            active_clef: spec.default_clef,
            concert_key,
            written_key,
            horn_convention: spec.horn_convention,
            notes: Vec::new(),
        })
    }

    pub fn add_note(&mut self, note: ScoreNoteEvent) -> TranspositionResult<()> {
        if self.notes.iter().any(|n| n.id == note.id) {
            return Err(TranspositionError::DuplicateNoteId(note.id));
        }
        self.notes.push(note);
        Ok(())
    }

    pub fn active_key(&self) -> KeySignature {
        match self.mode {
            ScorePitchMode::Concert => self.concert_key,
            ScorePitchMode::Written => self.written_key,
        }
    }

    pub fn sort_notes(&mut self) {
        self.notes
            .sort_by_key(|n| (n.measure, n.beat_tick, n.id.clone()));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrchestralScore {
    pub title: String,
    pub global_mode: ScorePitchMode,
    pub concert_key: KeySignature,
    pub parts: BTreeMap<String, ScorePart>,
}

impl OrchestralScore {
    pub fn new(
        title: &str,
        global_mode: ScorePitchMode,
        concert_key: KeySignature,
    ) -> TranspositionResult<Self> {
        if title.trim().is_empty() {
            return Err(TranspositionError::EmptyLabel);
        }
        Ok(Self {
            title: title.to_string(),
            global_mode,
            concert_key,
            parts: BTreeMap::new(),
        })
    }

    pub fn add_part(&mut self, part: ScorePart) -> TranspositionResult<()> {
        if self.parts.contains_key(&part.id) {
            return Err(TranspositionError::DuplicatePartId(part.id));
        }
        self.parts.insert(part.id.clone(), part);
        Ok(())
    }

    pub fn get_part(&self, id: &str) -> TranspositionResult<&ScorePart> {
        self.parts
            .get(id)
            .ok_or_else(|| TranspositionError::PartNotFound(id.to_string()))
    }

    pub fn total_notes(&self) -> usize {
        self.parts.values().map(|p| p.notes.len()).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedAccidentalEvent {
    pub note_id: String,
    pub measure: u32,
    pub visibility: AccidentalVisibility,
    pub effective_alter: i8,
    pub key_default_alter: i8,
}

pub struct AccidentalResolver;

impl AccidentalResolver {
    pub fn resolve_part(part: &ScorePart, policy: &SpellingPolicy) -> Vec<ResolvedAccidentalEvent> {
        let mut sorted = part.notes.clone();
        sorted.sort_by_key(|n| (n.measure, n.beat_tick, n.id.clone()));
        let key_map = part.active_key().alteration_map();
        let mut current_measure: u32 = 0;
        let mut bar_state: BTreeMap<(Letter, i8), i8> = BTreeMap::new();
        let mut prev_bar: BTreeMap<(Letter, i8), i8> = BTreeMap::new();
        let mut resolved = Vec::with_capacity(sorted.len());
        for note in sorted {
            if note.measure != current_measure {
                prev_bar = bar_state.clone();
                bar_state.clear();
                current_measure = note.measure;
            }
            let slot = (note.pitch.letter(), note.pitch.octave());
            let key_def = key_map.get(&note.pitch.letter()).copied().unwrap_or(0);
            let actual = note.pitch.alter();
            let visibility = if note.tied_from_previous {
                AccidentalVisibility::Hidden
            } else if let Some(&prev) = bar_state.get(&slot) {
                if prev == actual {
                    AccidentalVisibility::Hidden
                } else if actual == 0 {
                    AccidentalVisibility::ForceNaturalCancel
                } else {
                    AccidentalVisibility::Show
                }
            } else if actual != key_def {
                if actual == 0 {
                    AccidentalVisibility::ForceNaturalCancel
                } else {
                    AccidentalVisibility::Show
                }
            } else if policy.courtesy_accidental_on_bar_change
                && prev_bar.get(&slot).is_some_and(|&a| a != key_def)
            {
                AccidentalVisibility::CourtesyParenthesized
            } else {
                AccidentalVisibility::Hidden
            };
            bar_state.insert(slot, actual);
            resolved.push(ResolvedAccidentalEvent {
                note_id: note.id,
                measure: note.measure,
                visibility,
                effective_alter: actual,
                key_default_alter: key_def,
            });
        }
        resolved
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartConversionReport {
    pub part_id: String,
    pub from_mode: ScorePitchMode,
    pub to_mode: ScorePitchMode,
    pub converted_notes: usize,
    pub respelled_notes: usize,
    pub out_of_range_notes: Vec<String>,
    pub uncomfortable_notes: Vec<String>,
    pub simplified_key: bool,
    pub old_key: KeySignature,
    pub new_key: KeySignature,
    pub old_clef: ClefKind,
    pub new_clef: ClefKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreConversionReport {
    pub from_mode: ScorePitchMode,
    pub to_mode: ScorePitchMode,
    pub part_reports: Vec<PartConversionReport>,
    pub total_converted: usize,
    pub total_respelled: usize,
    pub total_out_of_range: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundTripVerification {
    pub part_id: String,
    pub checked_notes: usize,
    pub midi_matches: usize,
    pub exact_spelling_matches: usize,
    pub mismatched_note_ids: Vec<String>,
    pub is_midi_lossless: bool,
}

pub struct TranspositionSwitchEngine;

impl TranspositionSwitchEngine {
    pub fn convert_note_concert_to_written(
        note: &ScoreNoteEvent,
        spec: &TransposingInstrumentSpec,
        written_key: KeySignature,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<(ScoreNoteEvent, bool)> {
        let t = note.pitch.transpose_by(spec.concert_to_written)?;
        let (final_pitch, respelled) =
            EnharmonicSpellingEngine::respell_if_needed(t, written_key, policy)?;
        let mut next = note.clone();
        next.pitch = final_pitch;
        Ok((next, respelled))
    }

    pub fn convert_note_written_to_concert(
        note: &ScoreNoteEvent,
        spec: &TransposingInstrumentSpec,
        concert_key: KeySignature,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<(ScoreNoteEvent, bool)> {
        let t = note.pitch.transpose_by(spec.written_to_concert)?;
        let (final_pitch, respelled) =
            EnharmonicSpellingEngine::respell_if_needed(t, concert_key, policy)?;
        let mut next = note.clone();
        next.pitch = final_pitch;
        Ok((next, respelled))
    }

    pub fn switch_part_mode(
        part: &ScorePart,
        spec: &TransposingInstrumentSpec,
        target_mode: ScorePitchMode,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<(ScorePart, PartConversionReport)> {
        policy.validate()?;
        let old_key = part.active_key();
        let old_clef = part.active_clef;
        if part.mode == target_mode {
            return Ok((
                part.clone(),
                PartConversionReport {
                    part_id: part.id.clone(),
                    from_mode: part.mode,
                    to_mode: target_mode,
                    converted_notes: 0,
                    respelled_notes: 0,
                    out_of_range_notes: Vec::new(),
                    uncomfortable_notes: Vec::new(),
                    simplified_key: false,
                    old_key,
                    new_key: old_key,
                    old_clef,
                    new_clef: old_clef,
                },
            ));
        }
        let (written_key, simplified_key) =
            suggest_written_key_signature(part.concert_key, spec, policy)?;
        let mut next_part = part.clone();
        next_part.mode = target_mode;
        next_part.written_key = written_key;
        let new_key = next_part.active_key();
        let mut respelled_notes = 0usize;
        let mut out_of_range_notes = Vec::new();
        let mut uncomfortable_notes = Vec::new();
        let mut next_notes = Vec::with_capacity(part.notes.len());
        for note in &part.notes {
            let (converted, respelled) = match target_mode {
                ScorePitchMode::Written => {
                    Self::convert_note_concert_to_written(note, spec, written_key, policy)?
                }
                ScorePitchMode::Concert => {
                    Self::convert_note_written_to_concert(note, spec, part.concert_key, policy)?
                }
            };
            if respelled {
                respelled_notes += 1;
            }
            let cmidi = match target_mode {
                ScorePitchMode::Concert => converted.pitch.to_midi()?,
                ScorePitchMode::Written => note.pitch.to_midi()?,
            };
            if !spec.playable_range.is_playable(cmidi) {
                out_of_range_notes.push(note.id.clone());
            } else if !spec.playable_range.is_comfortable(cmidi) {
                uncomfortable_notes.push(note.id.clone());
            }
            next_notes.push(converted);
        }
        next_part.notes = next_notes;
        next_part.active_clef = Self::auto_select_clef_for_part(&next_part, spec);
        let vis_map: BTreeMap<String, AccidentalVisibility> =
            AccidentalResolver::resolve_part(&next_part, policy)
                .into_iter()
                .map(|r| (r.note_id, r.visibility))
                .collect();
        for note in &mut next_part.notes {
            if let Some(vis) = vis_map.get(&note.id) {
                note.accidental_visibility = *vis;
            }
        }
        let report = PartConversionReport {
            part_id: next_part.id.clone(),
            from_mode: part.mode,
            to_mode: target_mode,
            converted_notes: next_part.notes.len(),
            respelled_notes,
            out_of_range_notes,
            uncomfortable_notes,
            simplified_key,
            old_key,
            new_key,
            old_clef,
            new_clef: next_part.active_clef,
        };
        Ok((next_part, report))
    }

    pub fn switch_score_mode(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        target_mode: ScorePitchMode,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<(OrchestralScore, ScoreConversionReport)> {
        policy.validate()?;
        let mut next_score = score.clone();
        next_score.global_mode = target_mode;
        let mut next_parts = BTreeMap::new();
        let mut part_reports = Vec::new();
        let mut total_converted = 0usize;
        let mut total_respelled = 0usize;
        let mut total_out_of_range = 0usize;
        let mut warnings = Vec::new();
        for (id, part) in &score.parts {
            let spec = catalog.get(&part.instrument_id)?;
            let (cp, report) = Self::switch_part_mode(part, spec, target_mode, policy)?;
            total_converted += report.converted_notes;
            total_respelled += report.respelled_notes;
            total_out_of_range += report.out_of_range_notes.len();
            if report.simplified_key {
                warnings.push(format!(
                    "声部 {} 移调后遇到理论调号，已自动等音简化为 {}",
                    report.part_id,
                    report.new_key.format_label_zh()
                ));
            }
            if !report.out_of_range_notes.is_empty() {
                warnings.push(format!(
                    "声部 {} 存在 {} 个超音域音符",
                    report.part_id,
                    report.out_of_range_notes.len()
                ));
            }
            next_parts.insert(id.clone(), cp);
            part_reports.push(report);
        }
        next_score.parts = next_parts;
        Ok((
            next_score,
            ScoreConversionReport {
                from_mode: score.global_mode,
                to_mode: target_mode,
                part_reports,
                total_converted,
                total_respelled,
                total_out_of_range,
                warnings,
            },
        ))
    }

    pub fn switch_horn_convention(
        part: &ScorePart,
        spec: &TransposingInstrumentSpec,
        target: HornNotationConvention,
    ) -> TranspositionResult<ScorePart> {
        if spec.horn_convention.is_none() {
            return Err(TranspositionError::PolicyViolation(format!(
                "乐器 {} 不是圆号，不支持切换高低音谱号记谱惯例",
                spec.id
            )));
        }
        let cur = part
            .horn_convention
            .unwrap_or(HornNotationConvention::ModernSoundingBassClef);
        if cur == target {
            return Ok(part.clone());
        }
        let mut next = part.clone();
        next.horn_convention = Some(target);
        if part.mode == ScorePitchMode::Written && part.active_clef == ClefKind::Bass {
            let interval = match (cur, target) {
                (
                    HornNotationConvention::ModernSoundingBassClef,
                    HornNotationConvention::OldBassClefLow,
                ) => DiatonicInterval::octave_down(),
                (
                    HornNotationConvention::OldBassClefLow,
                    HornNotationConvention::ModernSoundingBassClef,
                ) => DiatonicInterval::octave_up(),
                _ => DiatonicInterval::unison(),
            };
            for note in &mut next.notes {
                note.pitch = note.pitch.transpose_by(interval)?;
            }
        }
        Ok(next)
    }

    pub fn verify_round_trip_part(
        part: &ScorePart,
        spec: &TransposingInstrumentSpec,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<RoundTripVerification> {
        let (mid, _) = Self::switch_part_mode(part, spec, part.mode.opposite(), policy)?;
        let (back, _) = Self::switch_part_mode(&mid, spec, part.mode, policy)?;
        let mut midi_matches = 0usize;
        let mut exact_spelling_matches = 0usize;
        let mut mismatched_note_ids = Vec::new();
        for (orig, rev) in part.notes.iter().zip(back.notes.iter()) {
            if orig.pitch.to_midi()? == rev.pitch.to_midi()? {
                midi_matches += 1;
                if orig.pitch == rev.pitch {
                    exact_spelling_matches += 1;
                }
            } else {
                mismatched_note_ids.push(orig.id.clone());
            }
        }
        Ok(RoundTripVerification {
            part_id: part.id.clone(),
            checked_notes: part.notes.len(),
            midi_matches,
            exact_spelling_matches,
            is_midi_lossless: mismatched_note_ids.is_empty(),
            mismatched_note_ids,
        })
    }

    pub fn verify_round_trip_score(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Vec<RoundTripVerification>> {
        let mut out = Vec::with_capacity(score.parts.len());
        for part in score.parts.values() {
            let spec = catalog.get(&part.instrument_id)?;
            out.push(Self::verify_round_trip_part(part, spec, policy)?);
        }
        Ok(out)
    }

    pub fn auto_select_clef_for_part(
        part: &ScorePart,
        spec: &TransposingInstrumentSpec,
    ) -> ClefKind {
        if part.notes.is_empty() {
            return spec.default_clef;
        }
        let sum: i64 = part
            .notes
            .iter()
            .filter_map(|n| n.pitch.to_midi().ok().map(i64::from))
            .sum();
        let avg = sum / part.notes.len() as i64;
        if spec.supports_clef(ClefKind::Bass) && avg < 52 {
            ClefKind::Bass
        } else if spec.supports_clef(ClefKind::Tenor) && (52..60).contains(&avg) {
            ClefKind::Tenor
        } else if spec.supports_clef(ClefKind::Treble) && avg >= 56 {
            ClefKind::Treble
        } else {
            spec.default_clef
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartExtractionMode {
    WrittenPart,
    ConcertStudyScore,
    TransposedCueReduction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueNoteSpec {
    pub source_part_id: String,
    pub target_part_id: String,
    pub start_measure: u32,
    pub end_measure: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranspositionDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub part_id: String,
    pub measure: Option<u32>,
    pub note_id: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartExtractionResult {
    pub part: ScorePart,
    pub extraction_mode: PartExtractionMode,
    pub report: PartConversionReport,
    pub diagnostics: Vec<TranspositionDiagnostic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreAuditSummary {
    pub part_count: usize,
    pub note_count: usize,
    pub transposing_part_count: usize,
    pub out_of_range_count: usize,
    pub double_accidental_count: usize,
    pub theoretical_key_count: usize,
    pub diagnostics: Vec<TranspositionDiagnostic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranspositionBatchSnapshot {
    pub mode: ScorePitchMode,
    pub part_checksums: BTreeMap<String, u64>,
    pub note_count: usize,
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub mode_changed: bool,
    pub added_parts: Vec<String>,
    pub removed_parts: Vec<String>,
    pub changed_parts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellingDiffEntry {
    pub note_id: String,
    pub left_pitch: String,
    pub right_pitch: String,
    pub midi_equal: bool,
}

pub struct TranspositionAuditEngine;

impl TranspositionAuditEngine {
    pub fn extract_part_for_player(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        part_id: &str,
        extraction_mode: PartExtractionMode,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<PartExtractionResult> {
        let part = score.get_part(part_id)?;
        let spec = catalog.get(&part.instrument_id)?;
        let target_mode = match extraction_mode {
            PartExtractionMode::ConcertStudyScore => ScorePitchMode::Concert,
            PartExtractionMode::WrittenPart | PartExtractionMode::TransposedCueReduction => {
                ScorePitchMode::Written
            }
        };
        let (extracted, report) =
            TranspositionSwitchEngine::switch_part_mode(part, spec, target_mode, policy)?;
        let mut diagnostics = Vec::new();
        for note_id in &report.out_of_range_notes {
            diagnostics.push(TranspositionDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: String::from("RANGE_OUT"),
                part_id: part.id.clone(),
                measure: extracted
                    .notes
                    .iter()
                    .find(|n| &n.id == note_id)
                    .map(|n| n.measure),
                note_id: Some(note_id.clone()),
                message: format!("分谱音符 {note_id} 超出 {} 物理音域", spec.name_zh),
            });
        }
        if report.simplified_key {
            diagnostics.push(TranspositionDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: String::from("KEY_SIMPLIFIED"),
                part_id: part.id.clone(),
                measure: None,
                note_id: None,
                message: format!("调号已由理论调简化为 {}", report.new_key.format_label_zh()),
            });
        }
        Ok(PartExtractionResult {
            part: extracted,
            extraction_mode,
            report,
            diagnostics,
        })
    }

    pub fn render_cue_notes(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        cue: &CueNoteSpec,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<Vec<ScoreNoteEvent>> {
        if cue.start_measure == 0 || cue.start_measure > cue.end_measure {
            return Err(TranspositionError::CueRangeInvalid(
                cue.start_measure,
                cue.end_measure,
            ));
        }
        let src = score.get_part(&cue.source_part_id)?;
        let dst = score.get_part(&cue.target_part_id)?;
        let src_spec = catalog.get(&src.instrument_id)?;
        let dst_spec = catalog.get(&dst.instrument_id)?;
        let (src_concert, _) = TranspositionSwitchEngine::switch_part_mode(
            src,
            src_spec,
            ScorePitchMode::Concert,
            policy,
        )?;
        let mut out = Vec::new();
        for note in src_concert.notes {
            if note.measure < cue.start_measure || note.measure > cue.end_measure {
                continue;
            }
            let (mut c, _) = match dst.mode {
                ScorePitchMode::Concert => (note, false),
                ScorePitchMode::Written => {
                    TranspositionSwitchEngine::convert_note_concert_to_written(
                        &note,
                        dst_spec,
                        dst.active_key(),
                        policy,
                    )?
                }
            };
            c.id = format!("cue_{}_{}", cue.source_part_id, c.id);
            c.note_role = NoteRole::CueNote;
            c.velocity = (c.velocity / 2).max(32);
            out.push(c);
        }
        Ok(out)
    }

    pub fn audit_score(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<ScoreAuditSummary> {
        policy.validate()?;
        let mut transposing_part_count = 0usize;
        let mut out_of_range_count = 0usize;
        let mut double_accidental_count = 0usize;
        let mut theoretical_key_count = 0usize;
        let mut diagnostics = Vec::new();
        for part in score.parts.values() {
            let spec = catalog.get(&part.instrument_id)?;
            if spec.is_transposing() {
                transposing_part_count += 1;
            }
            if part.active_key().is_theoretical_extreme() {
                theoretical_key_count += 1;
                diagnostics.push(TranspositionDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    code: String::from("KEY_THEORETICAL"),
                    part_id: part.id.clone(),
                    measure: None,
                    note_id: None,
                    message: format!(
                        "声部 {} 调号 {} 属于极端调",
                        part.id,
                        part.active_key().format_label_zh()
                    ),
                });
            }
            if !spec.supports_clef(part.active_clef) {
                diagnostics.push(TranspositionDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: String::from("CLEF_UNCOMMON"),
                    part_id: part.id.clone(),
                    measure: None,
                    note_id: None,
                    message: format!(
                        "声部 {} 使用了非常规谱号 {}",
                        part.id,
                        part.active_clef.chinese_name()
                    ),
                });
            }
            for note in &part.notes {
                if note.pitch.has_double_accidental() || note.pitch.has_triple_accidental() {
                    double_accidental_count += 1;
                }
                let cmidi = match part.mode {
                    ScorePitchMode::Concert => note.pitch.to_midi()?,
                    ScorePitchMode::Written => note
                        .pitch
                        .transpose_by(spec.written_to_concert)?
                        .to_midi()?,
                };
                if !spec.playable_range.is_playable(cmidi) {
                    out_of_range_count += 1;
                    diagnostics.push(TranspositionDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: String::from("RANGE_VIOLATION"),
                        part_id: part.id.clone(),
                        measure: Some(note.measure),
                        note_id: Some(note.id.clone()),
                        message: format!(
                            "音符 {} 实音 MIDI {cmidi} 超出 {} 音域",
                            note.id, spec.name_zh
                        ),
                    });
                }
            }
        }
        Ok(ScoreAuditSummary {
            part_count: score.parts.len(),
            note_count: score.total_notes(),
            transposing_part_count,
            out_of_range_count,
            double_accidental_count,
            theoretical_key_count,
            diagnostics,
        })
    }

    pub fn compute_score_snapshot(
        score: &OrchestralScore,
        tag: &str,
    ) -> TranspositionBatchSnapshot {
        let mut checksums = BTreeMap::new();
        for (id, part) in &score.parts {
            let mut h: u64 = 14695981039346656037;
            for b in part.id.bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(1099511628211);
            }
            h = (h ^ match part.mode {
                ScorePitchMode::Concert => 1,
                ScorePitchMode::Written => 2,
            })
            .wrapping_mul(1099511628211);
            for note in &part.notes {
                for b in note.id.bytes() {
                    h = (h ^ u64::from(b)).wrapping_mul(1099511628211);
                }
                h = (h ^ note.pitch.letter().diatonic_index() as u64).wrapping_mul(1099511628211);
                h = (h ^ (note.pitch.alter() + 8) as u64).wrapping_mul(1099511628211);
                h = (h ^ (note.pitch.octave() + 8) as u64).wrapping_mul(1099511628211);
            }
            checksums.insert(id.clone(), h);
        }
        TranspositionBatchSnapshot {
            mode: score.global_mode,
            part_checksums: checksums,
            note_count: score.total_notes(),
            tag: tag.to_string(),
        }
    }

    pub fn compare_snapshots(
        before: &TranspositionBatchSnapshot,
        after: &TranspositionBatchSnapshot,
    ) -> SnapshotDiff {
        let bk: BTreeSet<&String> = before.part_checksums.keys().collect();
        let ak: BTreeSet<&String> = after.part_checksums.keys().collect();
        let changed_parts = bk
            .intersection(&ak)
            .filter(|k| before.part_checksums.get(**k) != after.part_checksums.get(**k))
            .map(|k| (*k).clone())
            .collect();
        SnapshotDiff {
            mode_changed: before.mode != after.mode,
            added_parts: ak.difference(&bk).map(|k| (*k).clone()).collect(),
            removed_parts: bk.difference(&ak).map(|k| (*k).clone()).collect(),
            changed_parts,
        }
    }

    pub fn diff_part_spellings(left: &ScorePart, right: &ScorePart) -> Vec<SpellingDiffEntry> {
        let rmap: BTreeMap<&str, &ScoreNoteEvent> =
            right.notes.iter().map(|n| (n.id.as_str(), n)).collect();
        left.notes
            .iter()
            .filter_map(|ln| {
                let rn = rmap.get(ln.id.as_str())?;
                if ln.pitch != rn.pitch {
                    Some(SpellingDiffEntry {
                        note_id: ln.id.clone(),
                        left_pitch: ln.pitch.format_scientific(),
                        right_pitch: rn.pitch.format_scientific(),
                        midi_equal: ln.pitch.is_enharmonic_with(rn.pitch),
                    })
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn export_summary_text(
        score: &OrchestralScore,
        catalog: &InstrumentCatalog,
        policy: &SpellingPolicy,
    ) -> TranspositionResult<String> {
        let audit = Self::audit_score(score, catalog, policy)?;
        Ok(format!(
            "总谱标题: {}\n当前模式: {}\n实音调号: {}\n声部数: {} (移调乐器: {}), 总音符数: {}, 超音域: {}, 重变音: {}",
            score.title,
            score.global_mode.chinese_name(),
            score.concert_key.format_label_zh(),
            audit.part_count,
            audit.transposing_part_count,
            audit.note_count,
            audit.out_of_range_count,
            audit.double_accidental_count
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranspositionTableRow {
    pub instrument_id: String,
    pub name_zh: String,
    pub family: InstrumentFamily,
    pub written_to_concert_label: String,
    pub concert_key_label: String,
    pub written_key_label: String,
    pub simplified: bool,
}

pub fn build_transposition_table(
    catalog: &InstrumentCatalog,
    concert_key: KeySignature,
    policy: &SpellingPolicy,
) -> TranspositionResult<Vec<TranspositionTableRow>> {
    let mut rows = Vec::new();
    for spec in catalog.all_sorted() {
        let (wk, simplified) = suggest_written_key_signature(concert_key, spec, policy)?;
        rows.push(TranspositionTableRow {
            instrument_id: spec.id.clone(),
            name_zh: spec.name_zh.clone(),
            family: spec.family,
            written_to_concert_label: spec.written_to_concert.chinese_label(),
            concert_key_label: concert_key.format_label_zh(),
            written_key_label: wk.format_label_zh(),
            simplified,
        });
    }
    Ok(rows)
}

pub fn midi_to_frequency_hz(midi: i16, a4_hz: f64) -> TranspositionResult<f64> {
    if !(0..=127).contains(&midi) {
        return Err(TranspositionError::MidiOutOfRange(midi));
    }
    if !a4_hz.is_finite() || a4_hz <= 0.0 {
        return Err(TranspositionError::InvalidReferencePitch(format!(
            "{a4_hz}"
        )));
    }
    Ok(a4_hz * 2.0_f64.powf(f64::from(midi - 69) / 12.0))
}

pub fn compute_written_midi_for_instrument(
    spec: &TransposingInstrumentSpec,
    concert_midi: i16,
) -> TranspositionResult<i16> {
    if !(0..=127).contains(&concert_midi) {
        return Err(TranspositionError::MidiOutOfRange(concert_midi));
    }
    let written = concert_midi + i16::from(spec.concert_to_written.semitones());
    if !(0..=127).contains(&written) {
        return Err(TranspositionError::MidiOutOfRange(written));
    }
    Ok(written)
}

pub fn compute_concert_midi_for_instrument(
    spec: &TransposingInstrumentSpec,
    written_midi: i16,
) -> TranspositionResult<i16> {
    if !(0..=127).contains(&written_midi) {
        return Err(TranspositionError::MidiOutOfRange(written_midi));
    }
    let concert = written_midi + i16::from(spec.written_to_concert.semitones());
    if !(0..=127).contains(&concert) {
        return Err(TranspositionError::MidiOutOfRange(concert));
    }
    Ok(concert)
}

pub fn are_parts_enharmonically_equivalent(a: &ScorePart, b: &ScorePart) -> bool {
    a.notes.len() == b.notes.len()
        && a.notes
            .iter()
            .zip(b.notes.iter())
            .all(|(na, nb)| na.id == nb.id && na.pitch.is_enharmonic_with(nb.pitch))
}

pub fn validate_score_integrity(
    score: &OrchestralScore,
    catalog: &InstrumentCatalog,
) -> TranspositionResult<()> {
    for (part_id, part) in &score.parts {
        if part_id != &part.id {
            return Err(TranspositionError::PolicyViolation(format!(
                "声部映射键 {part_id} 与内部标识 {} 不一致",
                part.id
            )));
        }
        let spec = catalog.get(&part.instrument_id)?;
        if !spec.verify_inverse_consistency() {
            return Err(TranspositionError::InvalidInterval(
                spec.written_to_concert.diatonic_steps(),
                spec.written_to_concert.semitones(),
            ));
        }
        if part.concert_key != score.concert_key {
            return Err(TranspositionError::KeySignatureMismatch(
                part.id.clone(),
                format!(
                    "期望 {}，实际 {}",
                    score.concert_key.format_label_zh(),
                    part.concert_key.format_label_zh()
                ),
            ));
        }
        let mut seen = BTreeSet::new();
        for note in &part.notes {
            if !seen.insert(note.id.as_str()) {
                return Err(TranspositionError::DuplicateNoteId(note.id.clone()));
            }
            let _ = note.pitch.to_midi()?;
        }
    }
    Ok(())
}

pub fn pitch_class_label_zh(pc: u8, prefer_flats: bool) -> &'static str {
    match (pc % 12, prefer_flats) {
        (0, _) => "C",
        (1, false) => "C#",
        (1, true) => "Db",
        (2, _) => "D",
        (3, false) => "D#",
        (3, true) => "Eb",
        (4, _) => "E",
        (5, _) => "F",
        (6, false) => "F#",
        (6, true) => "Gb",
        (7, _) => "G",
        (8, false) => "G#",
        (8, true) => "Ab",
        (9, _) => "A",
        (10, false) => "A#",
        (10, true) => "Bb",
        (11, _) => "B",
        _ => "C",
    }
}

pub fn suggest_written_key_signature(
    concert_key: KeySignature,
    spec: &TransposingInstrumentSpec,
    policy: &SpellingPolicy,
) -> TranspositionResult<(KeySignature, bool)> {
    if !spec.key_signature_applies {
        return Ok((KeySignature::c_major(), false));
    }
    concert_key.transpose_by_interval(spec.concert_to_written, policy.simplify_theoretical_keys)
}

#[cfg(test)]
mod tests;
