use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FootSide {
    Left,
    Right,
}

impl FootSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左脚",
            Self::Right => "右脚",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalLetter {
    D,
    C,
    B,
    E,
    F,
    G,
    A,
}

impl PedalLetter {
    pub fn all_diagram_order() -> [Self; 7] {
        [
            Self::D,
            Self::C,
            Self::B,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
        ]
    }

    pub fn left_foot_letters() -> [Self; 3] {
        [Self::D, Self::C, Self::B]
    }

    pub fn right_foot_letters() -> [Self; 4] {
        [Self::E, Self::F, Self::G, Self::A]
    }

    pub fn diagram_index(self) -> usize {
        match self {
            Self::D => 0,
            Self::C => 1,
            Self::B => 2,
            Self::E => 3,
            Self::F => 4,
            Self::G => 5,
            Self::A => 6,
        }
    }

    pub fn foot_side(self) -> FootSide {
        match self {
            Self::D | Self::C | Self::B => FootSide::Left,
            Self::E | Self::F | Self::G | Self::A => FootSide::Right,
        }
    }

    pub fn natural_pitch_class(self) -> u8 {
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

    pub fn ascii_char(self) -> char {
        match self {
            Self::D => 'D',
            Self::C => 'C',
            Self::B => 'B',
            Self::E => 'E',
            Self::F => 'F',
            Self::G => 'G',
            Self::A => 'A',
        }
    }

    pub fn from_char(ch: char) -> Option<Self> {
        match ch.to_ascii_uppercase() {
            'D' => Some(Self::D),
            'C' => Some(Self::C),
            'B' => Some(Self::B),
            'E' => Some(Self::E),
            'F' => Some(Self::F),
            'G' => Some(Self::G),
            'A' => Some(Self::A),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::D => "D",
            Self::C => "C",
            Self::B => "B",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
        }
    }

    pub fn solfege_zh(self) -> &'static str {
        match self {
            Self::C => "C（Do）",
            Self::D => "D（Re）",
            Self::E => "E（Mi）",
            Self::F => "F（Fa）",
            Self::G => "G（Sol）",
            Self::A => "A（La）",
            Self::B => "B（Si）",
        }
    }
}

impl fmt::Display for PedalLetter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalPosition {
    Flat,
    Natural,
    Sharp,
}

impl PedalPosition {
    pub fn all_positions() -> [Self; 3] {
        [Self::Flat, Self::Natural, Self::Sharp]
    }

    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
        }
    }

    pub fn from_semitone_offset(offset: i8) -> Option<Self> {
        match offset {
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            _ => None,
        }
    }

    pub fn notch_level(self) -> u8 {
        match self {
            Self::Flat => 0,
            Self::Natural => 1,
            Self::Sharp => 2,
        }
    }

    pub fn ascii_glyph(self) -> char {
        match self {
            Self::Flat => 'b',
            Self::Natural => 'n',
            Self::Sharp => '#',
        }
    }

    pub fn unicode_glyph(self) -> char {
        match self {
            Self::Flat => '♭',
            Self::Natural => '♮',
            Self::Sharp => '♯',
        }
    }

    pub fn diagram_char(self) -> char {
        match self {
            Self::Flat => '^',
            Self::Natural => '-',
            Self::Sharp => 'v',
        }
    }

    pub fn from_token_char(ch: char) -> Option<Self> {
        match ch {
            'b' | '♭' | '^' => Some(Self::Flat),
            'n' | '♮' | '-' => Some(Self::Natural),
            '#' | '♯' | 'v' | 'V' => Some(Self::Sharp),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Flat => "降位（高槽）",
            Self::Natural => "本位（中槽）",
            Self::Sharp => "升位（低槽）",
        }
    }

    pub fn step_distance(self, other: Self) -> u8 {
        (self.notch_level() as i8 - other.notch_level() as i8).unsigned_abs()
    }

    pub fn step_delta(self, target: Self) -> i8 {
        target.notch_level() as i8 - self.notch_level() as i8
    }
}

impl fmt::Display for PedalPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.unicode_glyph())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalDiagramStyle {
    BoxDiagram,
    InlineLetters,
    TwoRowText,
    UnicodeCompact,
}

impl PedalDiagramStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BoxDiagram => "七槽踏板状态图",
            Self::InlineLetters => "行内字母变音标记",
            Self::TwoRowText => "双行文本踏板框",
            Self::UnicodeCompact => "紧凑符号串",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalChangeTiming {
    Ample,
    Comfortable,
    Quick,
    Tight,
    Impossible,
}

impl PedalChangeTiming {
    pub fn is_playable(self) -> bool {
        !matches!(self, Self::Impossible)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ample => "充裕",
            Self::Comfortable => "舒适",
            Self::Quick => "较快",
            Self::Tight => "极紧",
            Self::Impossible => "不可行",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnnotationKind {
    InitialDiagram,
    ChangeDiagram,
    InlineLetterChange,
    EnharmonicRespellHint,
    CourtesyReminder,
    GlissandoLabel,
    WarningMarker,
}

impl AnnotationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InitialDiagram => "初始踏板图",
            Self::ChangeDiagram => "踏板变更图",
            Self::InlineLetterChange => "行内踏板标记",
            Self::EnharmonicRespellHint => "等音重写提示",
            Self::CourtesyReminder => "提醒性踏板标记",
            Self::GlissandoLabel => "刮奏音阶标记",
            Self::WarningMarker => "可演奏性警告",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HarpSpecError {
    InvalidMeasure(u32),
    InvalidTempoBpm(f32),
    InvalidTicksPerQuarter(u32),
    InvalidOctaveRange {
        min_midi: u8,
        max_midi: u8,
    },
    EmptyPitchSequence,
    OutOfHarpRange {
        midi: u8,
        min: u8,
        max: u8,
    },
    InvalidPedalSequence(String),
    InvalidLetterOrder(String),
    DoubleAccidentalNotSupported {
        letter: PedalLetter,
        alter: i8,
    },
    InvalidNoteSpelling {
        letter: PedalLetter,
        alter: i8,
        midi: u8,
    },
    InvalidDiagramLayout {
        width: f32,
        height: f32,
    },
    CapacityExceeded {
        kind: &'static str,
        limit: usize,
        actual: usize,
    },
}

impl fmt::Display for HarpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeasure(m) => write!(f, "小节编号无效：{}，必须大于等于 1", m),
            Self::InvalidTempoBpm(bpm) => {
                write!(f, "速度值无效：{} BPM，必须为有限正数且处于合理范围", bpm)
            }
            Self::InvalidTicksPerQuarter(tpq) => {
                write!(f, "四分音符精度无效：{} tick，必须大于 0", tpq)
            }
            Self::InvalidOctaveRange { min_midi, max_midi } => write!(
                f,
                "竖琴音域范围无效：最低 MIDI {}，最高 MIDI {}",
                min_midi, max_midi
            ),
            Self::EmptyPitchSequence => write!(f, "音高事件序列为空，无法规划踏板状态"),
            Self::OutOfHarpRange { midi, min, max } => {
                write!(f, "音高 MIDI {} 超出竖琴有效音域 {}..={}", midi, min, max)
            }
            Self::InvalidPedalSequence(raw) => write!(f, "踏板状态字符串无效：{}", raw),
            Self::InvalidLetterOrder(raw) => {
                write!(f, "踏板字母顺序无效：{}，应为 D C B | E F G A", raw)
            }
            Self::DoubleAccidentalNotSupported { letter, alter } => write!(
                f,
                "竖琴踏板不支持重升或重降：音名 {} 变音量 {}",
                letter, alter
            ),
            Self::InvalidNoteSpelling {
                letter,
                alter,
                midi,
            } => write!(
                f,
                "音名拼写与 MIDI 音高不匹配：{}（变音 {}）无法表示 MIDI {}",
                letter, alter, midi
            ),
            Self::InvalidDiagramLayout { width, height } => write!(
                f,
                "踏板图布局尺寸无效：宽 {}，高 {}，必须为有限正数",
                width, height
            ),
            Self::CapacityExceeded {
                kind,
                limit,
                actual,
            } => write!(
                f,
                "{}数量超出上限：实际 {}，最大允许 {}",
                kind, actual, limit
            ),
        }
    }
}

impl std::error::Error for HarpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteSpelling {
    pub letter: PedalLetter,
    pub alter: i8,
    pub octave: i8,
}

impl NoteSpelling {
    pub fn new(letter: PedalLetter, alter: i8, octave: i8) -> Result<Self, HarpSpecError> {
        if !(-1..=1).contains(&alter) {
            return Err(HarpSpecError::DoubleAccidentalNotSupported { letter, alter });
        }
        Ok(Self {
            letter,
            alter,
            octave,
        })
    }

    pub fn midi_note(self) -> Result<u8, HarpSpecError> {
        let raw = (self.octave as i16 + 1) * 12
            + self.letter.natural_pitch_class() as i16
            + self.alter as i16;
        if !(0..=127).contains(&raw) {
            return Err(HarpSpecError::InvalidNoteSpelling {
                letter: self.letter,
                alter: self.alter,
                midi: raw.clamp(0, 127) as u8,
            });
        }
        Ok(raw as u8)
    }

    pub fn pitch_class(self) -> u8 {
        (self.letter.natural_pitch_class() as i16 + self.alter as i16).rem_euclid(12) as u8
    }

    pub fn matches_state(self, state: &PedalState) -> bool {
        PedalPosition::from_semitone_offset(self.alter)
            .map(|pos| state.position_of(self.letter) == pos)
            .unwrap_or(false)
    }

    pub fn format_ascii(self) -> String {
        let acc = match self.alter {
            -1 => "b",
            0 => "",
            1 => "#",
            _ => "?",
        };
        format!("{}{}{}", self.letter.as_str(), acc, self.octave)
    }

    pub fn format_unicode(self) -> String {
        let acc = match self.alter {
            -1 => "♭",
            0 => "",
            1 => "♯",
            _ => "?",
        };
        format!("{}{}{}", self.letter.as_str(), acc, self.octave)
    }

    pub fn from_midi_with_letter(midi: u8, letter: PedalLetter) -> Option<Self> {
        let target_pc = midi % 12;
        for alter in [-1_i8, 0, 1] {
            let spelled_pc =
                (letter.natural_pitch_class() as i16 + alter as i16).rem_euclid(12) as u8;
            if spelled_pc == target_pc {
                let octave =
                    (midi as i16 - letter.natural_pitch_class() as i16 - alter as i16) / 12 - 1;
                if (-1..=10).contains(&octave) {
                    return Some(Self {
                        letter,
                        alter,
                        octave: octave as i8,
                    });
                }
            }
        }
        None
    }
}

pub fn enharmonic_spellings_for_midi(midi: u8) -> Vec<NoteSpelling> {
    PedalLetter::all_diagram_order()
        .into_iter()
        .filter_map(|letter| NoteSpelling::from_midi_with_letter(midi, letter))
        .collect()
}

pub fn enharmonic_spellings_for_pitch_class(pitch_class: u8) -> Vec<(PedalLetter, PedalPosition)> {
    let target = pitch_class % 12;
    let mut out = Vec::new();
    for letter in PedalLetter::all_diagram_order() {
        for pos in PedalPosition::all_positions() {
            if (letter.natural_pitch_class() as i16 + pos.semitone_offset() as i16).rem_euclid(12)
                as u8
                == target
            {
                out.push((letter, pos));
            }
        }
    }
    out
}

pub fn pitch_class_label_zh(pitch_class: u8) -> &'static str {
    match pitch_class % 12 {
        0 => "C/B♯",
        1 => "C♯/D♭",
        2 => "D",
        3 => "D♯/E♭",
        4 => "E/F♭",
        5 => "F/E♯",
        6 => "F♯/G♭",
        7 => "G",
        8 => "G♯/A♭",
        9 => "A",
        10 => "A♯/B♭",
        11 => "B/C♭",
        _ => "?",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PedalState {
    positions: [PedalPosition; 7],
}

impl Default for PedalState {
    fn default() -> Self {
        Self::c_major()
    }
}

impl PedalState {
    pub fn c_major() -> Self {
        Self {
            positions: [PedalPosition::Natural; 7],
        }
    }

    pub fn all_flat() -> Self {
        Self {
            positions: [PedalPosition::Flat; 7],
        }
    }

    pub fn all_sharp() -> Self {
        Self {
            positions: [PedalPosition::Sharp; 7],
        }
    }

    pub fn position_of(&self, letter: PedalLetter) -> PedalPosition {
        self.positions[letter.diagram_index()]
    }

    pub fn set_position(&mut self, letter: PedalLetter, position: PedalPosition) {
        self.positions[letter.diagram_index()] = position;
    }

    pub fn with_position(mut self, letter: PedalLetter, position: PedalPosition) -> Self {
        self.set_position(letter, position);
        self
    }

    pub fn pitch_class_of(&self, letter: PedalLetter) -> u8 {
        (letter.natural_pitch_class() as i16 + self.position_of(letter).semitone_offset() as i16)
            .rem_euclid(12) as u8
    }

    pub fn active_pitch_classes(&self) -> BTreeSet<u8> {
        PedalLetter::all_diagram_order()
            .into_iter()
            .map(|l| self.pitch_class_of(l))
            .collect()
    }

    pub fn letters_for_pitch_class(&self, pitch_class: u8) -> Vec<PedalLetter> {
        let target = pitch_class % 12;
        PedalLetter::all_diagram_order()
            .into_iter()
            .filter(|&l| self.pitch_class_of(l) == target)
            .collect()
    }

    pub fn is_pitch_class_available(&self, pitch_class: u8) -> bool {
        let target = pitch_class % 12;
        PedalLetter::all_diagram_order()
            .into_iter()
            .any(|l| self.pitch_class_of(l) == target)
    }

    pub fn homophone_groups(&self) -> Vec<(u8, Vec<PedalLetter>)> {
        let mut map: BTreeMap<u8, Vec<PedalLetter>> = BTreeMap::new();
        for l in PedalLetter::all_diagram_order() {
            map.entry(self.pitch_class_of(l)).or_default().push(l);
        }
        map.into_iter().filter(|(_, ls)| ls.len() > 1).collect()
    }

    pub fn changed_letters_to(&self, target: &Self) -> Vec<PedalLetter> {
        PedalLetter::all_diagram_order()
            .into_iter()
            .filter(|&l| self.position_of(l) != target.position_of(l))
            .collect()
    }

    pub fn diff_entries(&self, target: &Self) -> Vec<PedalDiffEntry> {
        let mut diffs = Vec::new();
        for letter in PedalLetter::all_diagram_order() {
            let from = self.position_of(letter);
            let to = target.position_of(letter);
            if from != to {
                let notch_delta = from.step_delta(to);
                diffs.push(PedalDiffEntry {
                    letter,
                    foot: letter.foot_side(),
                    from,
                    to,
                    notch_delta,
                    requires_double_step: notch_delta.unsigned_abs() == 2,
                });
            }
        }
        diffs
    }

    pub fn total_notch_distance(&self, target: &Self) -> u32 {
        PedalLetter::all_diagram_order()
            .into_iter()
            .map(|l| self.position_of(l).step_distance(target.position_of(l)) as u32)
            .sum()
    }

    pub fn foot_change_counts(&self, target: &Self) -> (usize, usize) {
        let (mut left, mut right) = (0usize, 0usize);
        for l in self.changed_letters_to(target) {
            match l.foot_side() {
                FootSide::Left => left += 1,
                FootSide::Right => right += 1,
            }
        }
        (left, right)
    }

    pub fn from_diagram_string(raw: &str) -> Result<Self, HarpSpecError> {
        let cleaned: Vec<char> = raw
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '|')
            .collect();
        if cleaned.len() != 7 {
            return Err(HarpSpecError::InvalidPedalSequence(raw.to_string()));
        }
        let mut positions = [PedalPosition::Natural; 7];
        for (idx, ch) in cleaned.into_iter().enumerate() {
            positions[idx] = PedalPosition::from_token_char(ch)
                .ok_or_else(|| HarpSpecError::InvalidPedalSequence(raw.to_string()))?;
        }
        Ok(Self { positions })
    }

    pub fn parse_named_tokens(raw: &str) -> Result<Self, HarpSpecError> {
        let mut state = Self::c_major();
        let mut seen = BTreeSet::new();
        for token in raw.split(|c: char| c.is_whitespace() || c == ',' || c == '|' || c == ';') {
            if token.is_empty() {
                continue;
            }
            let mut chars = token.chars();
            let first = chars
                .next()
                .ok_or_else(|| HarpSpecError::InvalidPedalSequence(raw.to_string()))?;
            let letter = PedalLetter::from_char(first)
                .ok_or_else(|| HarpSpecError::InvalidPedalSequence(raw.to_string()))?;
            let rest: String = chars.collect();
            let pos = match rest.as_str() {
                "b" | "♭" => PedalPosition::Flat,
                "" | "n" | "♮" => PedalPosition::Natural,
                "#" | "♯" => PedalPosition::Sharp,
                _ => return Err(HarpSpecError::InvalidPedalSequence(raw.to_string())),
            };
            if !seen.insert(letter) {
                return Err(HarpSpecError::InvalidLetterOrder(raw.to_string()));
            }
            state.set_position(letter, pos);
        }
        if seen.len() != 7 {
            return Err(HarpSpecError::InvalidPedalSequence(raw.to_string()));
        }
        Ok(state)
    }

    pub fn to_diagram_string(&self) -> String {
        let mut s = String::with_capacity(9);
        for (idx, l) in PedalLetter::all_diagram_order().into_iter().enumerate() {
            if idx == 3 {
                s.push('|');
            }
            s.push(self.position_of(l).diagram_char());
        }
        s
    }

    pub fn to_ascii_compact(&self) -> String {
        let mut s = String::with_capacity(17);
        for (idx, l) in PedalLetter::all_diagram_order().into_iter().enumerate() {
            if idx == 3 {
                s.push('|');
            } else if idx > 0 {
                s.push(' ');
            }
            s.push(l.ascii_char());
            s.push(self.position_of(l).ascii_glyph());
        }
        s
    }

    pub fn to_unicode_compact(&self) -> String {
        let mut s = String::with_capacity(28);
        for (idx, l) in PedalLetter::all_diagram_order().into_iter().enumerate() {
            if idx == 3 {
                s.push('|');
            }
            s.push(l.ascii_char());
            s.push(self.position_of(l).unicode_glyph());
        }
        s
    }

    pub fn to_two_row_text(&self) -> String {
        let (mut top, mut bottom) = (String::new(), String::new());
        for (idx, l) in PedalLetter::all_diagram_order().into_iter().enumerate() {
            if idx == 3 {
                top.push_str(" | ");
                bottom.push_str(" | ");
            } else if idx > 0 {
                top.push(' ');
                bottom.push(' ');
            }
            top.push(l.ascii_char());
            bottom.push(self.position_of(l).unicode_glyph());
        }
        format!("{}\n{}", top, bottom)
    }

    pub fn format_with_style(&self, style: PedalDiagramStyle) -> String {
        match style {
            PedalDiagramStyle::BoxDiagram => self.to_diagram_string(),
            PedalDiagramStyle::InlineLetters => self.to_ascii_compact(),
            PedalDiagramStyle::TwoRowText => self.to_two_row_text(),
            PedalDiagramStyle::UnicodeCompact => self.to_unicode_compact(),
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for l in PedalLetter::all_diagram_order() {
            hash ^= self.position_of(l).notch_level() as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }
}

impl fmt::Display for PedalState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_unicode_compact())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySignaturePreset {
    CFlatMajor,
    GFlatMajor,
    DFlatMajor,
    AFlatMajor,
    EFlatMajor,
    BFlatMajor,
    FMajor,
    CMajor,
    GMajor,
    DMajor,
    AMajor,
    EMajor,
    BMajor,
    FSharpMajor,
    CSharpMajor,
}

impl KeySignaturePreset {
    pub fn fifths(self) -> i8 {
        match self {
            Self::CFlatMajor => -7,
            Self::GFlatMajor => -6,
            Self::DFlatMajor => -5,
            Self::AFlatMajor => -4,
            Self::EFlatMajor => -3,
            Self::BFlatMajor => -2,
            Self::FMajor => -1,
            Self::CMajor => 0,
            Self::GMajor => 1,
            Self::DMajor => 2,
            Self::AMajor => 3,
            Self::EMajor => 4,
            Self::BMajor => 5,
            Self::FSharpMajor => 6,
            Self::CSharpMajor => 7,
        }
    }

    pub fn from_fifths(fifths: i8) -> Option<Self> {
        match fifths {
            -7 => Some(Self::CFlatMajor),
            -6 => Some(Self::GFlatMajor),
            -5 => Some(Self::DFlatMajor),
            -4 => Some(Self::AFlatMajor),
            -3 => Some(Self::EFlatMajor),
            -2 => Some(Self::BFlatMajor),
            -1 => Some(Self::FMajor),
            0 => Some(Self::CMajor),
            1 => Some(Self::GMajor),
            2 => Some(Self::DMajor),
            3 => Some(Self::AMajor),
            4 => Some(Self::EMajor),
            5 => Some(Self::BMajor),
            6 => Some(Self::FSharpMajor),
            7 => Some(Self::CSharpMajor),
            _ => None,
        }
    }

    pub fn to_pedal_state(self) -> PedalState {
        let mut state = PedalState::c_major();
        let flat_order = [
            PedalLetter::B,
            PedalLetter::E,
            PedalLetter::A,
            PedalLetter::D,
            PedalLetter::G,
            PedalLetter::C,
            PedalLetter::F,
        ];
        let sharp_order = [
            PedalLetter::F,
            PedalLetter::C,
            PedalLetter::G,
            PedalLetter::D,
            PedalLetter::A,
            PedalLetter::E,
            PedalLetter::B,
        ];
        let fifths = self.fifths();
        if fifths < 0 {
            for l in flat_order.into_iter().take((-fifths) as usize) {
                state.set_position(l, PedalPosition::Flat);
            }
        } else if fifths > 0 {
            for l in sharp_order.into_iter().take(fifths as usize) {
                state.set_position(l, PedalPosition::Sharp);
            }
        }
        state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalDiffEntry {
    pub letter: PedalLetter,
    pub foot: FootSide,
    pub from: PedalPosition,
    pub to: PedalPosition,
    pub notch_delta: i8,
    pub requires_double_step: bool,
}

impl PedalDiffEntry {
    pub fn format_change_token(&self) -> String {
        format!("{}{}", self.letter.as_str(), self.to.unicode_glyph())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalDiagramConfig {
    pub slot_spacing: f32,
    pub notch_height: f32,
    pub divider_gap: f32,
    pub divider_height: f32,
    pub marker_radius: f32,
    pub font_size: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub show_letter_labels: bool,
    pub show_divider: bool,
    pub show_change_highlights: bool,
}

impl Default for PedalDiagramConfig {
    fn default() -> Self {
        Self {
            slot_spacing: 12.0,
            notch_height: 8.0,
            divider_gap: 10.0,
            divider_height: 24.0,
            marker_radius: 2.5,
            font_size: 9.0,
            padding_x: 6.0,
            padding_y: 6.0,
            show_letter_labels: true,
            show_divider: true,
            show_change_highlights: true,
        }
    }
}

impl PedalDiagramConfig {
    pub fn validate(&self) -> Result<(), HarpSpecError> {
        let vals = [
            self.slot_spacing,
            self.notch_height,
            self.divider_gap,
            self.divider_height,
            self.marker_radius,
            self.font_size,
            self.padding_x,
            self.padding_y,
        ];
        if vals.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(HarpSpecError::InvalidDiagramLayout {
                width: self.slot_spacing,
                height: self.notch_height,
            });
        }
        Ok(())
    }

    pub fn compact() -> Self {
        Self {
            slot_spacing: 8.0,
            notch_height: 5.5,
            divider_gap: 7.0,
            divider_height: 16.0,
            marker_radius: 1.8,
            font_size: 7.5,
            padding_x: 4.0,
            padding_y: 4.0,
            show_letter_labels: false,
            show_divider: true,
            show_change_highlights: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalNotchPoint {
    pub letter: PedalLetter,
    pub foot: FootSide,
    pub position: PedalPosition,
    pub x: f32,
    pub y: f32,
    pub highlighted: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalDividerLine {
    pub x: f32,
    pub y_top: f32,
    pub y_bottom: f32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PedalLabelPlacement {
    pub letter: PedalLetter,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub foot: FootSide,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PedalDiagramGeometry {
    pub width: f32,
    pub height: f32,
    pub baseline_y: f32,
    pub divider: Option<PedalDividerLine>,
    pub notches: Vec<PedalNotchPoint>,
    pub labels: Vec<PedalLabelPlacement>,
    pub style: PedalDiagramStyle,
    pub accessible_summary: String,
}

pub fn build_pedal_diagram_geometry(
    state: &PedalState,
    changed: &BTreeSet<PedalLetter>,
    config: &PedalDiagramConfig,
    style: PedalDiagramStyle,
) -> Result<PedalDiagramGeometry, HarpSpecError> {
    config.validate()?;
    let baseline_y = config.padding_y + config.notch_height;
    let mut notches = Vec::with_capacity(7);
    let mut labels = Vec::new();
    let mut current_x = config.padding_x + config.slot_spacing * 0.5;
    let mut divider_x = 0.0_f32;
    for (idx, letter) in PedalLetter::all_diagram_order().into_iter().enumerate() {
        if idx == 3 {
            divider_x = current_x - config.slot_spacing * 0.5 + config.divider_gap * 0.5;
            current_x += config.divider_gap;
        }
        let pos = state.position_of(letter);
        let y_offset = match pos {
            PedalPosition::Flat => -config.notch_height,
            PedalPosition::Natural => 0.0,
            PedalPosition::Sharp => config.notch_height,
        };
        notches.push(PedalNotchPoint {
            letter,
            foot: letter.foot_side(),
            position: pos,
            x: current_x,
            y: baseline_y + y_offset,
            highlighted: config.show_change_highlights && changed.contains(&letter),
        });
        if config.show_letter_labels {
            labels.push(PedalLabelPlacement {
                letter,
                text: format!("{}{}", letter.as_str(), pos.unicode_glyph()),
                x: current_x,
                y: baseline_y + config.notch_height + config.font_size + 2.0,
                foot: letter.foot_side(),
            });
        }
        current_x += config.slot_spacing;
    }
    let width = current_x - config.slot_spacing * 0.5 + config.padding_x;
    let label_extra = if config.show_letter_labels {
        config.font_size + 4.0
    } else {
        0.0
    };
    let height = config.padding_y * 2.0 + config.notch_height * 2.0 + label_extra;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(HarpSpecError::InvalidDiagramLayout { width, height });
    }
    let divider = if config.show_divider {
        Some(PedalDividerLine {
            x: divider_x,
            y_top: baseline_y - config.divider_height * 0.5,
            y_bottom: baseline_y + config.divider_height * 0.5,
        })
    } else {
        None
    };
    let accessible_summary = format!(
        "竖琴七踏板状态：{}（{}）",
        style.label_zh(),
        state.to_unicode_compact()
    );
    Ok(PedalDiagramGeometry {
        width,
        height,
        baseline_y,
        divider,
        notches,
        labels,
        style,
        accessible_summary,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarpRangeSpec {
    pub name_zh: &'static str,
    pub min_midi: u8,
    pub max_midi: u8,
    pub string_count: u8,
}
impl Default for HarpRangeSpec {
    fn default() -> Self {
        Self::concert_47_string()
    }
}
impl HarpRangeSpec {
    pub fn concert_47_string() -> Self {
        Self {
            name_zh: "47弦音乐会踏板竖琴",
            min_midi: 24,
            max_midi: 103,
            string_count: 47,
        }
    }
    pub fn semi_grand_46_string() -> Self {
        Self {
            name_zh: "46弦半音乐会踏板竖琴",
            min_midi: 26,
            max_midi: 103,
            string_count: 46,
        }
    }
    pub fn studio_44_string() -> Self {
        Self {
            name_zh: "44弦练习踏板竖琴",
            min_midi: 28,
            max_midi: 100,
            string_count: 44,
        }
    }
    pub fn validate(&self) -> Result<(), HarpSpecError> {
        if self.min_midi >= self.max_midi || self.max_midi > 127 {
            return Err(HarpSpecError::InvalidOctaveRange {
                min_midi: self.min_midi,
                max_midi: self.max_midi,
            });
        }
        Ok(())
    }
    pub fn contains_midi(&self, midi: u8) -> bool {
        midi >= self.min_midi && midi <= self.max_midi
    }
    pub fn nearest_playable_midi(&self, midi: u8) -> u8 {
        midi.clamp(self.min_midi, self.max_midi)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarpTimingConfig {
    pub tempo_bpm: f32,
    pub ticks_per_quarter: u32,
    pub min_single_change_ms: u32,
    pub min_double_notch_ms: u32,
    pub min_same_foot_ms: u32,
    pub comfortable_prep_ms: u32,
    pub ample_prep_ms: u32,
}
impl Default for HarpTimingConfig {
    fn default() -> Self {
        Self {
            tempo_bpm: 96.0,
            ticks_per_quarter: 480,
            min_single_change_ms: 250,
            min_double_notch_ms: 420,
            min_same_foot_ms: 350,
            comfortable_prep_ms: 750,
            ample_prep_ms: 1500,
        }
    }
}
impl HarpTimingConfig {
    pub fn validate(&self) -> Result<(), HarpSpecError> {
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 || self.tempo_bpm > 400.0 {
            return Err(HarpSpecError::InvalidTempoBpm(self.tempo_bpm));
        }
        if self.ticks_per_quarter == 0 {
            return Err(HarpSpecError::InvalidTicksPerQuarter(
                self.ticks_per_quarter,
            ));
        }
        Ok(())
    }
    pub fn ticks_to_ms(&self, ticks: u32) -> Result<u32, HarpSpecError> {
        self.validate()?;
        Ok(
            ((ticks as f64 / self.ticks_per_quarter as f64) * (60_000.0 / self.tempo_bpm as f64))
                .round()
                .max(0.0) as u32,
        )
    }
    pub fn classify_gap(
        &self,
        gap_ms: u32,
        same_foot: bool,
        double_notch: bool,
    ) -> PedalChangeTiming {
        let min_req = if double_notch {
            self.min_double_notch_ms
        } else if same_foot {
            self.min_same_foot_ms
        } else {
            self.min_single_change_ms
        };
        if gap_ms < min_req {
            PedalChangeTiming::Impossible
        } else if gap_ms < min_req + 160 {
            PedalChangeTiming::Tight
        } else if gap_ms < self.comfortable_prep_ms {
            PedalChangeTiming::Quick
        } else if gap_ms < self.ample_prep_ms {
            PedalChangeTiming::Comfortable
        } else {
            PedalChangeTiming::Ample
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchEvent {
    pub measure: u32,
    pub beat_tick: u32,
    pub duration_ticks: u32,
    pub midi: u8,
    pub preferred_spelling: Option<NoteSpelling>,
    pub is_glissando: bool,
}
impl PitchEvent {
    pub fn new(measure: u32, beat_tick: u32, duration_ticks: u32, midi: u8) -> Self {
        Self {
            measure,
            beat_tick,
            duration_ticks,
            midi,
            preferred_spelling: None,
            is_glissando: false,
        }
    }
    pub fn with_spelling(mut self, spelling: NoteSpelling) -> Self {
        self.preferred_spelling = Some(spelling);
        self
    }
    pub fn with_glissando(mut self, is_glissando: bool) -> Self {
        self.is_glissando = is_glissando;
        self
    }
    pub fn pitch_class(&self) -> u8 {
        self.midi % 12
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnharmonicResolution {
    pub event_index: usize,
    pub midi: u8,
    pub chosen: NoteSpelling,
    pub required_position: PedalPosition,
    pub is_respelt: bool,
    pub alternatives: Vec<NoteSpelling>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootScheduleEntry {
    pub foot: FootSide,
    pub letter: PedalLetter,
    pub measure: u32,
    pub beat_tick: u32,
    pub abs_tick: u32,
    pub from: PedalPosition,
    pub to: PedalPosition,
    pub notch_steps: u8,
    pub gap_from_prev_ms: Option<u32>,
    pub timing: PedalChangeTiming,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayabilityDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub measure: u32,
    pub beat_tick: u32,
    pub message: String,
    pub suggested_fix: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalChangeEvent {
    pub measure: u32,
    pub beat_tick: u32,
    pub changes: Vec<PedalDiffEntry>,
    pub resulting_state: PedalState,
    pub style: PedalDiagramStyle,
    pub annotation_text: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AutoPedalAnnotation {
    pub measure: u32,
    pub beat_tick: u32,
    pub kind: AnnotationKind,
    pub primary_text: String,
    pub secondary_text: Option<String>,
    pub diagram: Option<PedalDiagramGeometry>,
    pub affected_letters: Vec<PedalLetter>,
    pub is_courtesy: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlissandoChordCheck {
    pub target_pitch_classes: BTreeSet<u8>,
    pub actual_pitch_classes: BTreeSet<u8>,
    pub missing_pitch_classes: Vec<u8>,
    pub extra_pitch_classes: Vec<u8>,
    pub doubled_pitch_classes: Vec<(u8, Vec<PedalLetter>)>,
    pub is_exact_match: bool,
    pub is_subset_playable: bool,
    pub recommended_state: Option<PedalState>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalWindow {
    pub measure: u32,
    pub beat_tick: u32,
    pub pitch_classes: BTreeSet<u8>,
    pub event_indices: Vec<usize>,
    pub has_glissando: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannerConfig {
    pub initial_state: PedalState,
    pub range: HarpRangeSpec,
    pub timing: HarpTimingConfig,
    pub diagram_config: PedalDiagramConfig,
    pub diagram_style: PedalDiagramStyle,
    pub measure_ticks: u32,
    pub allow_enharmonic_respelling: bool,
    pub emit_courtesy_reminders: bool,
    pub courtesy_measure_interval: u32,
    pub max_events: usize,
}
impl Default for PlannerConfig {
    fn default() -> Self {
        Self {
            initial_state: PedalState::c_major(),
            range: HarpRangeSpec::concert_47_string(),
            timing: HarpTimingConfig::default(),
            diagram_config: PedalDiagramConfig::default(),
            diagram_style: PedalDiagramStyle::BoxDiagram,
            measure_ticks: 1920,
            allow_enharmonic_respelling: true,
            emit_courtesy_reminders: true,
            courtesy_measure_interval: 8,
            max_events: 4096,
        }
    }
}
impl PlannerConfig {
    pub fn validate(&self) -> Result<(), HarpSpecError> {
        self.range.validate()?;
        self.timing.validate()?;
        self.diagram_config.validate()?;
        if self.measure_ticks == 0 {
            return Err(HarpSpecError::InvalidTicksPerQuarter(self.measure_ticks));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPlan {
    pub measure: u32,
    pub beat_tick: u32,
    pub state: PedalState,
    pub changes: Vec<PedalDiffEntry>,
    pub resolutions: Vec<EnharmonicResolution>,
    pub homophone_pitch_classes: Vec<u8>,
    pub is_feasible: bool,
    pub cost_score: u32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AutoPedalPlan {
    pub initial_state: PedalState,
    pub window_plans: Vec<WindowPlan>,
    pub change_events: Vec<PedalChangeEvent>,
    pub foot_schedule: Vec<FootScheduleEntry>,
    pub diagnostics: Vec<PlayabilityDiagnostic>,
    pub annotations: Vec<AutoPedalAnnotation>,
    pub total_pedal_changes: usize,
    pub total_double_steps: usize,
    pub total_respellings: usize,
    pub max_changes_in_single_step: usize,
    pub is_fully_playable: bool,
    pub digest: u64,
    pub summary_text: String,
}

pub struct HarpScoreAnalyzer;

impl HarpScoreAnalyzer {
    pub fn validate_events(
        events: &[PitchEvent],
        config: &PlannerConfig,
    ) -> Result<Vec<PlayabilityDiagnostic>, HarpSpecError> {
        config.validate()?;
        if events.is_empty() {
            return Err(HarpSpecError::EmptyPitchSequence);
        }
        if events.len() > config.max_events {
            return Err(HarpSpecError::CapacityExceeded {
                kind: "音高事件",
                limit: config.max_events,
                actual: events.len(),
            });
        }
        let mut diagnostics = Vec::new();
        for ev in events {
            if ev.measure == 0 {
                return Err(HarpSpecError::InvalidMeasure(ev.measure));
            }
            if !config.range.contains_midi(ev.midi) {
                diagnostics.push(PlayabilityDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    code: "HARP_OUT_OF_RANGE",
                    measure: ev.measure,
                    beat_tick: ev.beat_tick,
                    message: format!(
                        "第 {} 小节 {} tick 的音高 MIDI {} 超出{}音域",
                        ev.measure, ev.beat_tick, ev.midi, config.range.name_zh
                    ),
                    suggested_fix: Some(format!(
                        "建议移调至 MIDI {}",
                        config.range.nearest_playable_midi(ev.midi)
                    )),
                });
            }
            if let Some(spelling) = ev.preferred_spelling {
                if spelling.midi_note()? != ev.midi {
                    return Err(HarpSpecError::InvalidNoteSpelling {
                        letter: spelling.letter,
                        alter: spelling.alter,
                        midi: ev.midi,
                    });
                }
            }
        }
        Ok(diagnostics)
    }

    pub fn group_into_windows(events: &[PitchEvent]) -> Vec<PedalWindow> {
        let mut grouped: BTreeMap<(u32, u32), PedalWindow> = BTreeMap::new();
        for (idx, ev) in events.iter().enumerate() {
            let w = grouped
                .entry((ev.measure, ev.beat_tick))
                .or_insert_with(|| PedalWindow {
                    measure: ev.measure,
                    beat_tick: ev.beat_tick,
                    pitch_classes: BTreeSet::new(),
                    event_indices: Vec::new(),
                    has_glissando: false,
                });
            w.pitch_classes.insert(ev.pitch_class());
            w.event_indices.push(idx);
            w.has_glissando |= ev.is_glissando;
        }
        grouped.into_values().collect()
    }

    pub fn check_pitch_classes_in_state(state: &PedalState, required: &BTreeSet<u8>) -> Vec<u8> {
        required
            .iter()
            .copied()
            .filter(|pc| !state.is_pitch_class_available(*pc))
            .collect()
    }

    pub fn solve_window_state(
        current: &PedalState,
        required_pcs: &BTreeSet<u8>,
        preferred_letters: &BTreeMap<u8, PedalLetter>,
        allow_enharmonic: bool,
    ) -> Option<(PedalState, u32)> {
        let missing = Self::check_pitch_classes_in_state(current, required_pcs);
        if missing.is_empty() {
            return Some((*current, 0));
        }
        let mut items = Vec::new();
        for &pc in &missing {
            let mut options = enharmonic_spellings_for_pitch_class(pc);
            if !allow_enharmonic {
                if let Some(&pref) = preferred_letters.get(&pc) {
                    options.retain(|(l, _)| *l == pref);
                }
            }
            if options.is_empty() {
                return None;
            }
            options.sort_by_key(|&(l, p)| {
                let pen = match preferred_letters.get(&pc) {
                    Some(&pref) if pref == l => 0,
                    Some(_) => 2,
                    None => 0,
                };
                (
                    current.position_of(l).step_distance(p) + pen,
                    l.diagram_index(),
                )
            });
            items.push((pc, options));
        }
        let (mut best, mut working, mut locked) = (None, *current, BTreeSet::new());
        for &pc in required_pcs {
            if !missing.contains(&pc) {
                for l in current.letters_for_pitch_class(pc) {
                    locked.insert(l);
                }
            }
        }
        Self::backtrack_solve(
            0,
            &items,
            current,
            &mut working,
            &mut locked,
            required_pcs,
            preferred_letters,
            &mut best,
        );
        best
    }

    #[allow(clippy::too_many_arguments)]
    fn backtrack_solve(
        depth: usize,
        items: &[(u8, Vec<(PedalLetter, PedalPosition)>)],
        origin: &PedalState,
        working: &mut PedalState,
        locked: &mut BTreeSet<PedalLetter>,
        required_pcs: &BTreeSet<u8>,
        preferred_letters: &BTreeMap<u8, PedalLetter>,
        best: &mut Option<(PedalState, u32)>,
    ) {
        if depth == items.len() {
            if !Self::check_pitch_classes_in_state(working, required_pcs).is_empty() {
                return;
            }
            let cost = Self::score_transition(origin, working, required_pcs, preferred_letters);
            match best {
                None => *best = Some((*working, cost)),
                Some((_, b)) if cost < *b => *best = Some((*working, cost)),
                _ => {}
            }
            return;
        }
        for &(letter, pos) in &items[depth].1 {
            if locked.contains(&letter) && working.position_of(letter) != pos {
                continue;
            }
            let (prev, was_locked) = (working.position_of(letter), locked.contains(&letter));
            working.set_position(letter, pos);
            locked.insert(letter);
            Self::backtrack_solve(
                depth + 1,
                items,
                origin,
                working,
                locked,
                required_pcs,
                preferred_letters,
                best,
            );
            working.set_position(letter, prev);
            if !was_locked {
                locked.remove(&letter);
            }
        }
    }

    fn score_transition(
        origin: &PedalState,
        candidate: &PedalState,
        required_pcs: &BTreeSet<u8>,
        preferred_letters: &BTreeMap<u8, PedalLetter>,
    ) -> u32 {
        let (left, right) = origin.foot_change_counts(candidate);
        let mut cost: u32 = origin
            .diff_entries(candidate)
            .iter()
            .map(|d| if d.requires_double_step { 18 } else { 10 })
            .sum();
        if left > 1 {
            cost += (left as u32 - 1) * 14;
        }
        if right > 1 {
            cost += (right as u32 - 1) * 14;
        }
        for (&pc, &pref) in preferred_letters {
            if required_pcs.contains(&pc) && candidate.pitch_class_of(pref) != pc {
                cost += 4;
            }
        }
        cost
    }

    pub fn resolve_events_in_state(
        events: &[PitchEvent],
        indices: &[usize],
        state: &PedalState,
    ) -> (Vec<EnharmonicResolution>, usize) {
        let (mut res, mut respells) = (Vec::with_capacity(indices.len()), 0usize);
        for &idx in indices {
            let ev = &events[idx];
            let alternatives: Vec<NoteSpelling> = enharmonic_spellings_for_midi(ev.midi)
                .into_iter()
                .filter(|sp| sp.matches_state(state))
                .collect();
            let chosen = if let Some(pref) = ev.preferred_spelling {
                if pref.matches_state(state) {
                    pref
                } else if let Some(&alt) = alternatives.first() {
                    respells += 1;
                    alt
                } else {
                    pref
                }
            } else if let Some(&alt) = alternatives.first() {
                alt
            } else {
                NoteSpelling {
                    letter: PedalLetter::C,
                    alter: 0,
                    octave: (ev.midi as i16 / 12 - 1) as i8,
                }
            };
            let is_respelt = ev
                .preferred_spelling
                .map(|p| p.letter != chosen.letter || p.alter != chosen.alter)
                .unwrap_or(false);
            res.push(EnharmonicResolution {
                event_index: idx,
                midi: ev.midi,
                chosen,
                required_position: state.position_of(chosen.letter),
                is_respelt,
                alternatives,
            });
        }
        (res, respells)
    }

    pub fn plan_sequence(
        events: &[PitchEvent],
        config: &PlannerConfig,
    ) -> Result<AutoPedalPlan, HarpSpecError> {
        let mut diagnostics = Self::validate_events(events, config)?;
        let windows = Self::group_into_windows(events);
        let (
            mut current_state,
            mut window_plans,
            mut change_events,
            mut foot_schedule,
            mut annotations,
        ) = (
            config.initial_state,
            Vec::with_capacity(windows.len()),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        let mut last_foot_tick: BTreeMap<FootSide, u32> = BTreeMap::new();
        let (
            mut total_pedal_changes,
            mut total_double_steps,
            mut total_respellings,
            mut max_changes_in_single_step,
            mut last_courtesy_measure,
        ) = (0usize, 0usize, 0usize, 0usize, 0u32);
        let init_diagram = build_pedal_diagram_geometry(
            &config.initial_state,
            &BTreeSet::new(),
            &config.diagram_config,
            config.diagram_style,
        )?;
        annotations.push(AutoPedalAnnotation {
            measure: windows.first().map(|w| w.measure).unwrap_or(1),
            beat_tick: 0,
            kind: AnnotationKind::InitialDiagram,
            primary_text: config.initial_state.format_with_style(config.diagram_style),
            secondary_text: Some(config.initial_state.to_unicode_compact()),
            diagram: Some(init_diagram),
            affected_letters: Vec::new(),
            is_courtesy: false,
        });

        for window in &windows {
            let mut preferred_letters = BTreeMap::new();
            for &idx in &window.event_indices {
                if let Some(pref) = events[idx].preferred_spelling {
                    preferred_letters.insert(events[idx].pitch_class(), pref.letter);
                }
            }
            let abs_tick = window
                .measure
                .saturating_sub(1)
                .saturating_mul(config.measure_ticks)
                .saturating_add(window.beat_tick);
            let (next_state, cost_score, is_feasible) = match Self::solve_window_state(
                &current_state,
                &window.pitch_classes,
                &preferred_letters,
                config.allow_enharmonic_respelling,
            ) {
                Some((st, cost)) => (st, cost, true),
                None => {
                    diagnostics.push(PlayabilityDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: "UNSOLVABLE_PEDAL_WINDOW",
                        measure: window.measure,
                        beat_tick: window.beat_tick,
                        message: format!(
                            "第 {} 小节 {} tick 处无法在七踏板约束内同时奏出全部目标音级",
                            window.measure, window.beat_tick
                        ),
                        suggested_fix: Some("请检查半音密集和弦或拆分为异拍织体".to_string()),
                    });
                    (current_state, u32::MAX, false)
                }
            };
            let diffs = current_state.diff_entries(&next_state);
            let (left_count, right_count) = current_state.foot_change_counts(&next_state);
            if left_count > 1 {
                diagnostics.push(PlayabilityDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "SIMULTANEOUS_LEFT_FOOT",
                    measure: window.measure,
                    beat_tick: window.beat_tick,
                    message: format!(
                        "第 {} 小节 {} tick 处左脚需同时调整 {} 个踏板",
                        window.measure, window.beat_tick, left_count
                    ),
                    suggested_fix: Some("建议提前预备其中一个左脚踏板".to_string()),
                });
            }
            if right_count > 1 {
                diagnostics.push(PlayabilityDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "SIMULTANEOUS_RIGHT_FOOT",
                    measure: window.measure,
                    beat_tick: window.beat_tick,
                    message: format!(
                        "第 {} 小节 {} tick 处右脚需同时调整 {} 个踏板",
                        window.measure, window.beat_tick, right_count
                    ),
                    suggested_fix: Some("建议提前预备其中一个右脚踏板".to_string()),
                });
            }

            if !diffs.is_empty() {
                total_pedal_changes += diffs.len();
                max_changes_in_single_step = max_changes_in_single_step.max(diffs.len());
                let (mut changed_set, mut tokens) =
                    (BTreeSet::new(), Vec::with_capacity(diffs.len()));
                for diff in &diffs {
                    if diff.requires_double_step {
                        total_double_steps += 1;
                    }
                    changed_set.insert(diff.letter);
                    tokens.push(diff.format_change_token());
                    let prev_tick = last_foot_tick.get(&diff.foot).copied();
                    let gap_ms = match prev_tick {
                        Some(pt) => Some(config.timing.ticks_to_ms(abs_tick.saturating_sub(pt))?),
                        None => None,
                    };
                    let timing = match gap_ms {
                        Some(ms) => config.timing.classify_gap(
                            ms,
                            prev_tick.is_some(),
                            diff.requires_double_step,
                        ),
                        None => PedalChangeTiming::Ample,
                    };
                    if timing == PedalChangeTiming::Impossible {
                        diagnostics.push(PlayabilityDiagnostic {
                            severity: DiagnosticSeverity::Error,
                            code: "PEDAL_CHANGE_TOO_FAST",
                            measure: window.measure,
                            beat_tick: window.beat_tick,
                            message: format!(
                                "第 {} 小节 {} tick 处{}切换 {} 过快（间隔 {} 毫秒）",
                                window.measure,
                                window.beat_tick,
                                diff.foot.label_zh(),
                                diff.letter,
                                gap_ms.unwrap_or(0)
                            ),
                            suggested_fix: Some("建议适当放宽速度或提前换踏板".to_string()),
                        });
                    }
                    last_foot_tick.insert(diff.foot, abs_tick);
                    foot_schedule.push(FootScheduleEntry {
                        foot: diff.foot,
                        letter: diff.letter,
                        measure: window.measure,
                        beat_tick: window.beat_tick,
                        abs_tick,
                        from: diff.from,
                        to: diff.to,
                        notch_steps: diff.from.step_distance(diff.to),
                        gap_from_prev_ms: gap_ms,
                        timing,
                    });
                }
                let annotation_text = tokens.join(" ");
                let diagram = build_pedal_diagram_geometry(
                    &next_state,
                    &changed_set,
                    &config.diagram_config,
                    config.diagram_style,
                )?;
                let kind = if diffs.len() >= 3 || window.has_glissando {
                    AnnotationKind::ChangeDiagram
                } else {
                    AnnotationKind::InlineLetterChange
                };
                annotations.push(AutoPedalAnnotation {
                    measure: window.measure,
                    beat_tick: window.beat_tick,
                    kind,
                    primary_text: annotation_text.clone(),
                    secondary_text: Some(next_state.format_with_style(config.diagram_style)),
                    diagram: Some(diagram),
                    affected_letters: diffs.iter().map(|d| d.letter).collect(),
                    is_courtesy: false,
                });
                change_events.push(PedalChangeEvent {
                    measure: window.measure,
                    beat_tick: window.beat_tick,
                    changes: diffs.clone(),
                    resulting_state: next_state,
                    style: config.diagram_style,
                    annotation_text,
                });
                last_courtesy_measure = window.measure;
            } else if config.emit_courtesy_reminders
                && config.courtesy_measure_interval > 0
                && window.measure.saturating_sub(last_courtesy_measure)
                    >= config.courtesy_measure_interval
            {
                let diagram = build_pedal_diagram_geometry(
                    &next_state,
                    &BTreeSet::new(),
                    &config.diagram_config,
                    config.diagram_style,
                )?;
                annotations.push(AutoPedalAnnotation {
                    measure: window.measure,
                    beat_tick: window.beat_tick,
                    kind: AnnotationKind::CourtesyReminder,
                    primary_text: format!("（提醒）{}", next_state.to_unicode_compact()),
                    secondary_text: Some(next_state.to_diagram_string()),
                    diagram: Some(diagram),
                    affected_letters: Vec::new(),
                    is_courtesy: true,
                });
                last_courtesy_measure = window.measure;
            }

            let (resolutions, respells) =
                Self::resolve_events_in_state(events, &window.event_indices, &next_state);
            total_respellings += respells;
            if respells > 0 {
                let labels: Vec<String> = resolutions
                    .iter()
                    .filter(|r| r.is_respelt)
                    .map(|r| r.chosen.format_unicode())
                    .collect();
                if !labels.is_empty() {
                    annotations.push(AutoPedalAnnotation {
                        measure: window.measure,
                        beat_tick: window.beat_tick,
                        kind: AnnotationKind::EnharmonicRespellHint,
                        primary_text: format!("等音拼写：{}", labels.join(" / ")),
                        secondary_text: None,
                        diagram: None,
                        affected_letters: resolutions
                            .iter()
                            .filter(|r| r.is_respelt)
                            .map(|r| r.chosen.letter)
                            .collect(),
                        is_courtesy: false,
                    });
                }
            }
            let homophone_pitch_classes = next_state
                .homophone_groups()
                .into_iter()
                .map(|(pc, _)| pc)
                .collect();
            window_plans.push(WindowPlan {
                measure: window.measure,
                beat_tick: window.beat_tick,
                state: next_state,
                changes: diffs,
                resolutions,
                homophone_pitch_classes,
                is_feasible,
                cost_score,
            });
            current_state = next_state;
        }

        let is_fully_playable = !diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
            && window_plans.iter().all(|w| w.is_feasible);
        let digest = compute_plan_digest(&config.initial_state, &window_plans);
        let summary_text = format!(
            "共分析 {} 个窗口，踏板变更 {} 次（双格跨跳 {} 次，等音重写 {} 次，单步最大 {} 枚），可演奏状态：{}",
            window_plans.len(),
            total_pedal_changes,
            total_double_steps,
            total_respellings,
            max_changes_in_single_step,
            if is_fully_playable {
                "通过"
            } else {
                "存在问题"
            }
        );
        Ok(AutoPedalPlan {
            initial_state: config.initial_state,
            window_plans,
            change_events,
            foot_schedule,
            diagnostics,
            annotations,
            total_pedal_changes,
            total_double_steps,
            total_respellings,
            max_changes_in_single_step,
            is_fully_playable,
            digest,
            summary_text,
        })
    }

    pub fn check_glissando(
        state: &PedalState,
        target_pitch_classes: &BTreeSet<u8>,
    ) -> GlissandoChordCheck {
        let actual_pitch_classes = state.active_pitch_classes();
        let missing_pitch_classes: Vec<u8> = target_pitch_classes
            .difference(&actual_pitch_classes)
            .copied()
            .collect();
        let extra_pitch_classes: Vec<u8> = actual_pitch_classes
            .difference(target_pitch_classes)
            .copied()
            .collect();
        let doubled_pitch_classes = state.homophone_groups();
        let is_exact_match = missing_pitch_classes.is_empty() && extra_pitch_classes.is_empty();
        let is_subset_playable = missing_pitch_classes.is_empty();
        let recommended_state = if is_subset_playable {
            None
        } else {
            Self::solve_window_state(state, target_pitch_classes, &BTreeMap::new(), true)
                .map(|(st, _)| st)
        };
        GlissandoChordCheck {
            target_pitch_classes: target_pitch_classes.clone(),
            actual_pitch_classes,
            missing_pitch_classes,
            extra_pitch_classes,
            doubled_pitch_classes,
            is_exact_match,
            is_subset_playable,
            recommended_state,
        }
    }

    pub fn audit_pedal_transitions(
        states: &[(u32, u32, PedalState)],
        timing: &HarpTimingConfig,
        measure_ticks: u32,
    ) -> Result<Vec<PlayabilityDiagnostic>, HarpSpecError> {
        timing.validate()?;
        if measure_ticks == 0 {
            return Err(HarpSpecError::InvalidTicksPerQuarter(measure_ticks));
        }
        let mut diagnostics = Vec::new();
        let mut last_foot_tick: BTreeMap<FootSide, u32> = BTreeMap::new();
        for pair in states.windows(2) {
            let (m1, t1, s1) = pair[1];
            let abs_tick = m1
                .saturating_sub(1)
                .saturating_mul(measure_ticks)
                .saturating_add(t1);
            for diff in pair[0].2.diff_entries(&s1) {
                if let Some(pt) = last_foot_tick.get(&diff.foot).copied() {
                    let gap_ms = timing.ticks_to_ms(abs_tick.saturating_sub(pt))?;
                    if !timing
                        .classify_gap(gap_ms, true, diff.requires_double_step)
                        .is_playable()
                    {
                        diagnostics.push(PlayabilityDiagnostic {
                            severity: DiagnosticSeverity::Error,
                            code: "AUDIT_PEDAL_TOO_FAST",
                            measure: m1,
                            beat_tick: t1,
                            message: format!(
                                "第 {} 小节 {} tick 处{}切换 {} 间隔仅 {} 毫秒",
                                m1,
                                t1,
                                diff.foot.label_zh(),
                                diff.letter,
                                gap_ms
                            ),
                            suggested_fix: Some("建议增加换踏板预留时间".to_string()),
                        });
                    }
                }
                last_foot_tick.insert(diff.foot, abs_tick);
            }
        }
        Ok(diagnostics)
    }

    pub fn export_report_lines(plan: &AutoPedalPlan) -> Vec<String> {
        let mut lines = vec![
            format!("初始状态：{}", plan.initial_state.to_unicode_compact()),
            plan.summary_text.clone(),
        ];
        for ev in &plan.change_events {
            lines.push(format!(
                "第 {} 小节 {} tick：{} -> {}",
                ev.measure,
                ev.beat_tick,
                ev.annotation_text,
                ev.resulting_state.to_diagram_string()
            ));
        }
        for diag in &plan.diagnostics {
            lines.push(format!(
                "[{}][{}] 第 {} 小节 {} tick：{}",
                diag.severity.label_zh(),
                diag.code,
                diag.measure,
                diag.beat_tick,
                diag.message
            ));
        }
        lines
    }
}

pub fn compute_plan_digest(initial: &PedalState, windows: &[WindowPlan]) -> u64 {
    let mut hash = initial.fingerprint();
    for w in windows {
        hash ^= (w.measure as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        hash ^= w.state.fingerprint();
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn glissando_preset_dominant_seventh(root_pc: u8) -> PedalState {
    let root = root_pc % 12;
    let target: BTreeSet<u8> = [root, (root + 4) % 12, (root + 7) % 12, (root + 10) % 12]
        .into_iter()
        .collect();
    HarpScoreAnalyzer::solve_window_state(&PedalState::c_major(), &target, &BTreeMap::new(), true)
        .map(|(st, _)| st)
        .unwrap_or_else(PedalState::c_major)
}

pub fn glissando_preset_diminished_seventh(root_pc: u8) -> PedalState {
    let root = root_pc % 12;
    let target: BTreeSet<u8> = [root, (root + 3) % 12, (root + 6) % 12, (root + 9) % 12]
        .into_iter()
        .collect();
    HarpScoreAnalyzer::solve_window_state(&PedalState::c_major(), &target, &BTreeMap::new(), true)
        .map(|(st, _)| st)
        .unwrap_or_else(PedalState::c_major)
}

pub fn glissando_preset_pentatonic(root_pc: u8) -> PedalState {
    let root = root_pc % 12;
    let target: BTreeSet<u8> = [
        root,
        (root + 2) % 12,
        (root + 4) % 12,
        (root + 7) % 12,
        (root + 9) % 12,
    ]
    .into_iter()
    .collect();
    HarpScoreAnalyzer::solve_window_state(&PedalState::c_major(), &target, &BTreeMap::new(), true)
        .map(|(st, _)| st)
        .unwrap_or_else(PedalState::c_major)
}

#[cfg(test)]
mod tests;
