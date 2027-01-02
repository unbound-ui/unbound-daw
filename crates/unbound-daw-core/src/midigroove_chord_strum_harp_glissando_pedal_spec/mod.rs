use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const CONCERT_LOWEST_DIATONIC_ID: u16 = 7;
const CONCERT_HIGHEST_DIATONIC_ID: u16 = 53;
const MIN_CURVATURE_MILLI: u16 = 1001;
const MAX_CURVATURE_MILLI: u16 = 4000;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalFoot {
    Left,
    Right,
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
    pub fn diagram_order() -> [Self; 7] {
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

    pub fn diatonic_order() -> [Self; 7] {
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

    pub fn from_diatonic_index(index: u8) -> Option<Self> {
        match index % 7 {
            0 => Some(Self::C),
            1 => Some(Self::D),
            2 => Some(Self::E),
            3 => Some(Self::F),
            4 => Some(Self::G),
            5 => Some(Self::A),
            6 => Some(Self::B),
            _ => None,
        }
    }

    pub fn from_char(ch: char) -> Option<Self> {
        match ch.to_ascii_uppercase() {
            'C' => Some(Self::C),
            'D' => Some(Self::D),
            'E' => Some(Self::E),
            'F' => Some(Self::F),
            'G' => Some(Self::G),
            'A' => Some(Self::A),
            'B' => Some(Self::B),
            _ => None,
        }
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

    pub fn base_pitch_class(self) -> u8 {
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

    pub fn foot(self) -> PedalFoot {
        match self {
            Self::D | Self::C | Self::B => PedalFoot::Left,
            Self::E | Self::F | Self::G | Self::A => PedalFoot::Right,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalPosition {
    Flat,
    Natural,
    Sharp,
}

impl PedalPosition {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
        }
    }

    pub fn notch_char(self) -> char {
        match self {
            Self::Flat => '^',
            Self::Natural => '-',
            Self::Sharp => 'v',
        }
    }

    pub fn accidental_symbol(self) -> &'static str {
        match self {
            Self::Flat => "♭",
            Self::Natural => "♮",
            Self::Sharp => "♯",
        }
    }

    pub fn from_symbol(ch: char) -> Option<Self> {
        match ch {
            '^' | 'b' | 'B' | '♭' => Some(Self::Flat),
            '-' | 'n' | 'N' | '♮' => Some(Self::Natural),
            'v' | 'V' | '#' | '♯' => Some(Self::Sharp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarpGlissandoError {
    MissingDiagramDivider,
    MultipleDiagramDividers,
    InvalidFootSlotCount {
        foot: PedalFoot,
        actual: usize,
        required: usize,
    },
    InvalidPedalSymbol {
        symbol: char,
    },
    InvalidLabeledToken {
        token: String,
    },
    WrongPedalOrder {
        slot_index: usize,
        required: PedalLetter,
        actual: PedalLetter,
    },
    MissingPedalLetter {
        letter: PedalLetter,
    },
    InvalidHarpRange {
        lowest_id: u16,
        highest_id: u16,
    },
    TooManyStrings {
        count: usize,
        limit: usize,
    },
    MidiPitchOutOfRange {
        string_index: u8,
        raw_pitch: i16,
    },
    StringRangeOutOfBounds {
        start_string: u8,
        end_string: u8,
        string_count: usize,
    },
    InvertedStringRange {
        start_string: u8,
        end_string: u8,
    },
    ZeroDurationForMultiNoteGlissando,
    InvalidVelocity {
        velocity: u8,
    },
    InvalidCurvatureMilli {
        curvature_milli: u16,
    },
    InvalidDampingSpec {
        reason: &'static str,
    },
}

impl fmt::Display for HarpGlissandoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDiagramDivider => {
                write!(f, "踏板图缺少左右脚分隔符“|”")
            }
            Self::MultipleDiagramDividers => {
                write!(f, "踏板图包含多个左右脚分隔符“|”，规范仅允许一个")
            }
            Self::InvalidFootSlotCount {
                foot,
                actual,
                required,
            } => {
                let foot_name = match foot {
                    PedalFoot::Left => "左脚（D-C-B）",
                    PedalFoot::Right => "右脚（E-F-G-A）",
                };
                write!(
                    f,
                    "{}踏板数量无效：实际为 {} 个，要求精确为 {} 个",
                    foot_name, actual, required
                )
            }
            Self::InvalidPedalSymbol { symbol } => {
                write!(
                    f,
                    "踏板档位符号“{}”无效，仅支持降音（^/b/♭）、还原（-/n/♮）与升音（v/#/♯）",
                    symbol
                )
            }
            Self::InvalidLabeledToken { token } => {
                write!(f, "带音名踏板图标记“{}”格式无效", token)
            }
            Self::WrongPedalOrder {
                slot_index,
                required,
                actual,
            } => {
                write!(
                    f,
                    "踏板图第 {} 位音名顺序错误：应为 {}，实际为 {}",
                    slot_index + 1,
                    required.label(),
                    actual.label()
                )
            }
            Self::MissingPedalLetter { letter } => {
                write!(f, "踏板映射缺少音名 {} 的档位配置", letter.label())
            }
            Self::InvalidHarpRange {
                lowest_id,
                highest_id,
            } => {
                write!(
                    f,
                    "竖琴音域配置无效：最低弦编号 {} 大于最高弦编号 {}",
                    lowest_id, highest_id
                )
            }
            Self::TooManyStrings { count, limit } => {
                write!(f, "竖琴弦数 {} 超出上限 {}", count, limit)
            }
            Self::MidiPitchOutOfRange {
                string_index,
                raw_pitch,
            } => {
                write!(
                    f,
                    "第 {} 弦调音后的 MIDI 音高 {} 超出 0..=127 合法范围",
                    string_index, raw_pitch
                )
            }
            Self::StringRangeOutOfBounds {
                start_string,
                end_string,
                string_count,
            } => {
                write!(
                    f,
                    "滑奏弦范围 {}..={} 超出当前竖琴总弦数 {}",
                    start_string, end_string, string_count
                )
            }
            Self::InvertedStringRange {
                start_string,
                end_string,
            } => {
                write!(
                    f,
                    "滑奏起始弦索引 {} 大于结束弦索引 {}，请使用滑奏方向字段控制上下行",
                    start_string, end_string
                )
            }
            Self::ZeroDurationForMultiNoteGlissando => {
                write!(f, "多音滑奏的总时长必须大于 0 tick")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值 {} 无效，必须在 1..=127 范围内", velocity)
            }
            Self::InvalidCurvatureMilli { curvature_milli } => {
                write!(
                    f,
                    "时间曲线曲率千分比 {} 无效，必须在 {}..={} 范围内",
                    curvature_milli, MIN_CURVATURE_MILLI, MAX_CURVATURE_MILLI
                )
            }
            Self::InvalidDampingSpec { reason } => {
                write!(f, "同弦余震阻尼配置无效：{}", reason)
            }
        }
    }
}

impl Error for HarpGlissandoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalChange {
    pub letter: PedalLetter,
    pub foot: PedalFoot,
    pub from: PedalPosition,
    pub to: PedalPosition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalTransitionReport {
    pub left_changes: Vec<PedalChange>,
    pub right_changes: Vec<PedalChange>,
    pub simultaneous_playable: bool,
    pub minimum_steps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarpPedalConfig {
    positions: [PedalPosition; 7],
}

impl HarpPedalConfig {
    pub fn all_natural() -> Self {
        Self {
            positions: [PedalPosition::Natural; 7],
        }
    }

    pub fn from_diagram_order(positions: [PedalPosition; 7]) -> Self {
        Self { positions }
    }

    pub fn from_letter_map(
        map: &BTreeMap<PedalLetter, PedalPosition>,
    ) -> Result<Self, HarpGlissandoError> {
        let mut positions = [PedalPosition::Natural; 7];
        for (idx, letter) in PedalLetter::diagram_order().iter().copied().enumerate() {
            match map.get(&letter) {
                Some(&pos) => positions[idx] = pos,
                None => return Err(HarpGlissandoError::MissingPedalLetter { letter }),
            }
        }
        Ok(Self { positions })
    }

    pub fn position(self, letter: PedalLetter) -> PedalPosition {
        self.positions[letter.diagram_index()]
    }

    pub fn with_pedal(mut self, letter: PedalLetter, position: PedalPosition) -> Self {
        self.positions[letter.diagram_index()] = position;
        self
    }

    pub fn as_diagram_array(self) -> [PedalPosition; 7] {
        self.positions
    }

    pub fn b7_dominant_enharmonic() -> Self {
        Self::from_diagram_order([
            PedalPosition::Sharp,
            PedalPosition::Flat,
            PedalPosition::Natural,
            PedalPosition::Flat,
            PedalPosition::Sharp,
            PedalPosition::Flat,
            PedalPosition::Natural,
        ])
    }

    pub fn b_diminished_seventh_enharmonic() -> Self {
        Self::from_diagram_order([
            PedalPosition::Natural,
            PedalPosition::Flat,
            PedalPosition::Natural,
            PedalPosition::Sharp,
            PedalPosition::Natural,
            PedalPosition::Sharp,
            PedalPosition::Flat,
        ])
    }

    pub fn c_major_pentatonic_enharmonic() -> Self {
        Self::from_diagram_order([
            PedalPosition::Natural,
            PedalPosition::Natural,
            PedalPosition::Sharp,
            PedalPosition::Natural,
            PedalPosition::Flat,
            PedalPosition::Natural,
            PedalPosition::Natural,
        ])
    }

    pub fn parse_pedal_diagram(diagram: &str) -> Result<Self, HarpGlissandoError> {
        let parts: Vec<&str> = diagram.split('|').collect();
        if parts.len() == 1 {
            return Err(HarpGlissandoError::MissingDiagramDivider);
        }
        if parts.len() > 2 {
            return Err(HarpGlissandoError::MultipleDiagramDividers);
        }
        let left_raw = parts[0].trim();
        let right_raw = parts[1].trim();
        let is_labeled = left_raw
            .chars()
            .chain(right_raw.chars())
            .any(|ch| matches!(ch.to_ascii_uppercase(), 'C' | 'D' | 'E' | 'F' | 'G' | 'A'));
        if is_labeled {
            Self::parse_labeled_diagram(left_raw, right_raw)
        } else {
            Self::parse_compact_diagram(left_raw, right_raw)
        }
    }

    fn parse_compact_diagram(left_raw: &str, right_raw: &str) -> Result<Self, HarpGlissandoError> {
        let left_chars: Vec<char> = left_raw.chars().filter(|ch| !ch.is_whitespace()).collect();
        let right_chars: Vec<char> = right_raw.chars().filter(|ch| !ch.is_whitespace()).collect();
        if left_chars.len() != 3 {
            return Err(HarpGlissandoError::InvalidFootSlotCount {
                foot: PedalFoot::Left,
                actual: left_chars.len(),
                required: 3,
            });
        }
        if right_chars.len() != 4 {
            return Err(HarpGlissandoError::InvalidFootSlotCount {
                foot: PedalFoot::Right,
                actual: right_chars.len(),
                required: 4,
            });
        }
        let mut positions = [PedalPosition::Natural; 7];
        for (idx, ch) in left_chars
            .into_iter()
            .chain(right_chars.into_iter())
            .enumerate()
        {
            match PedalPosition::from_symbol(ch) {
                Some(pos) => positions[idx] = pos,
                None => return Err(HarpGlissandoError::InvalidPedalSymbol { symbol: ch }),
            }
        }
        Ok(Self { positions })
    }

    fn parse_labeled_diagram(left_raw: &str, right_raw: &str) -> Result<Self, HarpGlissandoError> {
        let left_tokens: Vec<&str> = left_raw.split_whitespace().collect();
        let right_tokens: Vec<&str> = right_raw.split_whitespace().collect();
        if left_tokens.len() != 3 {
            return Err(HarpGlissandoError::InvalidFootSlotCount {
                foot: PedalFoot::Left,
                actual: left_tokens.len(),
                required: 3,
            });
        }
        if right_tokens.len() != 4 {
            return Err(HarpGlissandoError::InvalidFootSlotCount {
                foot: PedalFoot::Right,
                actual: right_tokens.len(),
                required: 4,
            });
        }
        let order = PedalLetter::diagram_order();
        let mut positions = [PedalPosition::Natural; 7];
        for (idx, token) in left_tokens
            .into_iter()
            .chain(right_tokens.into_iter())
            .enumerate()
        {
            let mut chars = token.chars();
            let first = match chars.next() {
                Some(ch) => ch,
                None => {
                    return Err(HarpGlissandoError::InvalidLabeledToken {
                        token: token.to_string(),
                    });
                }
            };
            let second = match chars.next() {
                Some(ch) => ch,
                None => {
                    return Err(HarpGlissandoError::InvalidLabeledToken {
                        token: token.to_string(),
                    });
                }
            };
            if chars.next().is_some() {
                return Err(HarpGlissandoError::InvalidLabeledToken {
                    token: token.to_string(),
                });
            }
            let letter = match PedalLetter::from_char(first) {
                Some(letter) => letter,
                None => {
                    return Err(HarpGlissandoError::InvalidLabeledToken {
                        token: token.to_string(),
                    });
                }
            };
            if letter != order[idx] {
                return Err(HarpGlissandoError::WrongPedalOrder {
                    slot_index: idx,
                    required: order[idx],
                    actual: letter,
                });
            }
            let pos = match PedalPosition::from_symbol(second) {
                Some(pos) => pos,
                None => return Err(HarpGlissandoError::InvalidPedalSymbol { symbol: second }),
            };
            positions[idx] = pos;
        }
        Ok(Self { positions })
    }

    pub fn format_pedal_diagram(self) -> String {
        let mut out = String::with_capacity(8);
        for idx in 0..3 {
            out.push(self.positions[idx].notch_char());
        }
        out.push('|');
        for idx in 3..7 {
            out.push(self.positions[idx].notch_char());
        }
        out
    }

    pub fn format_labeled_diagram(self) -> String {
        let order = PedalLetter::diagram_order();
        let mut left = Vec::with_capacity(3);
        for idx in 0..3 {
            left.push(format!(
                "{}{}",
                order[idx].label(),
                self.positions[idx].accidental_symbol()
            ));
        }
        let mut right = Vec::with_capacity(4);
        for idx in 3..7 {
            right.push(format!(
                "{}{}",
                order[idx].label(),
                self.positions[idx].accidental_symbol()
            ));
        }
        format!("{} | {}", left.join(" "), right.join(" "))
    }

    pub fn validate_transition(self, target: Self) -> PedalTransitionReport {
        let mut left_changes = Vec::new();
        let mut right_changes = Vec::new();
        for letter in PedalLetter::diagram_order() {
            let from = self.position(letter);
            let to = target.position(letter);
            if from != to {
                let change = PedalChange {
                    letter,
                    foot: letter.foot(),
                    from,
                    to,
                };
                match letter.foot() {
                    PedalFoot::Left => left_changes.push(change),
                    PedalFoot::Right => right_changes.push(change),
                }
            }
        }
        let simultaneous_playable = left_changes.len() <= 1 && right_changes.len() <= 1;
        let minimum_steps = left_changes.len().max(right_changes.len());
        PedalTransitionReport {
            left_changes,
            right_changes,
            simultaneous_playable,
            minimum_steps,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarpRangeConfig {
    pub lowest_diatonic_id: u16,
    pub highest_diatonic_id: u16,
    pub unpedaled_lowest_strings: u8,
}

impl HarpRangeConfig {
    pub fn concert_grand_47() -> Self {
        Self {
            lowest_diatonic_id: CONCERT_LOWEST_DIATONIC_ID,
            highest_diatonic_id: CONCERT_HIGHEST_DIATONIC_ID,
            unpedaled_lowest_strings: 0,
        }
    }

    pub fn concert_grand_47_with_fixed_bass() -> Self {
        Self {
            lowest_diatonic_id: CONCERT_LOWEST_DIATONIC_ID,
            highest_diatonic_id: CONCERT_HIGHEST_DIATONIC_ID,
            unpedaled_lowest_strings: 2,
        }
    }

    pub fn diatonic_id(letter: PedalLetter, octave: u8) -> u16 {
        u16::from(octave) * 7 + u16::from(letter.diatonic_index())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarpStringSpec {
    pub string_index: u8,
    pub letter: PedalLetter,
    pub octave: i8,
    pub position: PedalPosition,
    pub midi_note: u8,
    pub pedal_coupled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnharmonicDoublePair {
    pub lower_string_index: u8,
    pub upper_string_index: u8,
    pub lower_letter: PedalLetter,
    pub lower_position: PedalPosition,
    pub lower_octave: i8,
    pub upper_letter: PedalLetter,
    pub upper_position: PedalPosition,
    pub upper_octave: i8,
    pub midi_note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchOrderInversion {
    pub lower_string_index: u8,
    pub upper_string_index: u8,
    pub lower_midi_note: u8,
    pub upper_midi_note: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarpTuningTable {
    pub pedals: HarpPedalConfig,
    pub range: HarpRangeConfig,
    pub strings: Vec<HarpStringSpec>,
    pub enharmonic_pairs: Vec<EnharmonicDoublePair>,
    pub pitch_inversions: Vec<PitchOrderInversion>,
    pub pitch_class_histogram: BTreeMap<u8, usize>,
    pub active_pitch_classes: BTreeSet<u8>,
}

pub fn build_tuning_table(
    pedals: HarpPedalConfig,
    range: HarpRangeConfig,
) -> Result<HarpTuningTable, HarpGlissandoError> {
    if range.lowest_diatonic_id > range.highest_diatonic_id {
        return Err(HarpGlissandoError::InvalidHarpRange {
            lowest_id: range.lowest_diatonic_id,
            highest_id: range.highest_diatonic_id,
        });
    }
    let count = usize::from(range.highest_diatonic_id - range.lowest_diatonic_id) + 1;
    if count > usize::from(u8::MAX) {
        return Err(HarpGlissandoError::TooManyStrings {
            count,
            limit: usize::from(u8::MAX),
        });
    }
    let mut strings = Vec::with_capacity(count);
    let mut pitch_class_histogram = BTreeMap::new();
    let mut active_pitch_classes = BTreeSet::new();

    for offset in 0..count {
        let string_index = offset as u8;
        let diatonic_id = range.lowest_diatonic_id + offset as u16;
        let octave_u16 = diatonic_id / 7;
        let letter_idx = (diatonic_id % 7) as u8;
        let letter = match PedalLetter::from_diatonic_index(letter_idx) {
            Some(letter) => letter,
            None => {
                return Err(HarpGlissandoError::InvalidHarpRange {
                    lowest_id: range.lowest_diatonic_id,
                    highest_id: range.highest_diatonic_id,
                });
            }
        };
        let pedal_coupled = string_index >= range.unpedaled_lowest_strings;
        let position = if pedal_coupled {
            pedals.position(letter)
        } else {
            PedalPosition::Natural
        };
        let base_midi = (octave_u16 as i16 + 1) * 12 + i16::from(letter.base_pitch_class());
        let raw_pitch = base_midi + i16::from(position.semitone_offset());
        if !(0..=127).contains(&raw_pitch) {
            return Err(HarpGlissandoError::MidiPitchOutOfRange {
                string_index,
                raw_pitch,
            });
        }
        let midi_note = raw_pitch as u8;
        let pc = midi_note % 12;
        active_pitch_classes.insert(pc);
        let entry = pitch_class_histogram.entry(pc).or_insert(0);
        *entry += 1;

        strings.push(HarpStringSpec {
            string_index,
            letter,
            octave: octave_u16 as i8,
            position,
            midi_note,
            pedal_coupled,
        });
    }

    let mut enharmonic_pairs = Vec::new();
    let mut pitch_inversions = Vec::new();
    for pair in strings.windows(2) {
        let lower = pair[0];
        let upper = pair[1];
        if lower.midi_note == upper.midi_note {
            enharmonic_pairs.push(EnharmonicDoublePair {
                lower_string_index: lower.string_index,
                upper_string_index: upper.string_index,
                lower_letter: lower.letter,
                lower_position: lower.position,
                lower_octave: lower.octave,
                upper_letter: upper.letter,
                upper_position: upper.position,
                upper_octave: upper.octave,
                midi_note: lower.midi_note,
            });
        } else if lower.midi_note > upper.midi_note {
            pitch_inversions.push(PitchOrderInversion {
                lower_string_index: lower.string_index,
                upper_string_index: upper.string_index,
                lower_midi_note: lower.midi_note,
                upper_midi_note: upper.midi_note,
            });
        }
    }

    Ok(HarpTuningTable {
        pedals,
        range,
        strings,
        enharmonic_pairs,
        pitch_inversions,
        pitch_class_histogram,
        active_pitch_classes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlissandoDirection {
    Ascending,
    Descending,
    AscendingThenDescending,
    DescendingThenAscending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlissandoTimingCurve {
    Uniform,
    Accelerando { curvature_milli: u16 },
    Decelerando { curvature_milli: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DampingSpec {
    pub bass_natural_ring_ticks: u64,
    pub treble_natural_ring_ticks: u64,
    pub damp_lead_ticks: u64,
    pub min_sounded_ticks: u64,
    pub buzz_risk_threshold_ticks: u64,
}

impl DampingSpec {
    pub fn concert_default() -> Self {
        Self {
            bass_natural_ring_ticks: DEFAULT_PPQ * 4,
            treble_natural_ring_ticks: DEFAULT_PPQ,
            damp_lead_ticks: 15,
            min_sounded_ticks: 10,
            buzz_risk_threshold_ticks: 90,
        }
    }

    pub fn validate(self) -> Result<(), HarpGlissandoError> {
        if self.bass_natural_ring_ticks == 0 || self.treble_natural_ring_ticks == 0 {
            return Err(HarpGlissandoError::InvalidDampingSpec {
                reason: "低音与高音自然余震时长均必须大于 0 tick",
            });
        }
        if self.min_sounded_ticks == 0 {
            return Err(HarpGlissandoError::InvalidDampingSpec {
                reason: "最短发声时长必须大于 0 tick",
            });
        }
        if self.bass_natural_ring_ticks < self.treble_natural_ring_ticks {
            return Err(HarpGlissandoError::InvalidDampingSpec {
                reason: "低音弦自然余震时长不应短于高音弦",
            });
        }
        Ok(())
    }

    pub fn natural_ring_ticks_for_string(self, string_index: u8, total_strings: usize) -> u64 {
        if total_strings <= 1 {
            return self.bass_natural_ring_ticks;
        }
        let max_idx = (total_strings - 1) as u128;
        let idx = u128::from(string_index).min(max_idx);
        let span = u128::from(self.bass_natural_ring_ticks - self.treble_natural_ring_ticks);
        let reduction = (span * idx + max_idx / 2) / max_idx;
        self.bass_natural_ring_ticks - reduction as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlissandoRequest {
    pub pedals: HarpPedalConfig,
    pub range: HarpRangeConfig,
    pub start_string_index: u8,
    pub end_string_index: u8,
    pub direction: GlissandoDirection,
    pub repeat_turnaround_string: bool,
    pub start_tick: u64,
    pub total_duration_ticks: u64,
    pub timing_curve: GlissandoTimingCurve,
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub damping: DampingSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlissandoNoteEvent {
    pub event_index: usize,
    pub sweep_pass: u8,
    pub string_index: u8,
    pub letter: PedalLetter,
    pub octave: i8,
    pub position: PedalPosition,
    pub midi_note: u8,
    pub start_tick: u64,
    pub natural_duration_ticks: u64,
    pub effective_duration_ticks: u64,
    pub velocity: u8,
    pub is_enharmonic_double: bool,
    pub enharmonic_partner_event: Option<usize>,
    pub damped_by_event: Option<usize>,
    pub residual_energy_at_strike_permille: u16,
    pub buzz_risk: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameStringDampingRecord {
    pub string_index: u8,
    pub midi_note: u8,
    pub previous_event_index: usize,
    pub next_event_index: usize,
    pub natural_end_tick: u64,
    pub damped_end_tick: u64,
    pub damp_lead_ticks: u64,
    pub residual_energy_permille: u16,
    pub buzz_risk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlissandoExpansionResult {
    pub tuning_table: HarpTuningTable,
    pub events: Vec<GlissandoNoteEvent>,
    pub damping_records: Vec<SameStringDampingRecord>,
    pub enharmonic_double_count: usize,
    pub same_string_retrigger_count: usize,
    pub max_polyphony: usize,
}

fn validate_curve(curve: GlissandoTimingCurve) -> Result<(), HarpGlissandoError> {
    match curve {
        GlissandoTimingCurve::Uniform => Ok(()),
        GlissandoTimingCurve::Accelerando { curvature_milli }
        | GlissandoTimingCurve::Decelerando { curvature_milli } => {
            if !(MIN_CURVATURE_MILLI..=MAX_CURVATURE_MILLI).contains(&curvature_milli) {
                return Err(HarpGlissandoError::InvalidCurvatureMilli { curvature_milli });
            }
            Ok(())
        }
    }
}

fn evaluate_normalized_curve(progress: f64, curve: GlissandoTimingCurve) -> f64 {
    let clamped = progress.clamp(0.0, 1.0);
    match curve {
        GlissandoTimingCurve::Uniform => clamped,
        GlissandoTimingCurve::Accelerando { curvature_milli } => {
            let p = f64::from(curvature_milli) / 1000.0;
            1.0 - (1.0 - clamped).powf(p)
        }
        GlissandoTimingCurve::Decelerando { curvature_milli } => {
            let p = f64::from(curvature_milli) / 1000.0;
            clamped.powf(p)
        }
    }
}

fn build_sweep_sequence(
    start_string: u8,
    end_string: u8,
    direction: GlissandoDirection,
    repeat_turnaround: bool,
) -> Vec<(u8, u8)> {
    let mut seq = Vec::new();
    match direction {
        GlissandoDirection::Ascending => {
            for s in start_string..=end_string {
                seq.push((0, s));
            }
        }
        GlissandoDirection::Descending => {
            for s in (start_string..=end_string).rev() {
                seq.push((0, s));
            }
        }
        GlissandoDirection::AscendingThenDescending => {
            for s in start_string..=end_string {
                seq.push((0, s));
            }
            if repeat_turnaround {
                for s in (start_string..=end_string).rev() {
                    seq.push((1, s));
                }
            } else if end_string > start_string {
                for s in (start_string..end_string).rev() {
                    seq.push((1, s));
                }
            }
        }
        GlissandoDirection::DescendingThenAscending => {
            for s in (start_string..=end_string).rev() {
                seq.push((0, s));
            }
            if repeat_turnaround {
                for s in start_string..=end_string {
                    seq.push((1, s));
                }
            } else if end_string > start_string {
                for s in (start_string + 1)..=end_string {
                    seq.push((1, s));
                }
            }
        }
    }
    seq
}

fn interpolate_velocity(start_vel: u8, end_vel: u8, step: usize, last_step: usize) -> u8 {
    if last_step == 0 {
        return start_vel;
    }
    let start_i = i64::from(start_vel);
    let end_i = i64::from(end_vel);
    let diff = end_i - start_i;
    let num = diff * (step as i64);
    let denom = last_step as i64;
    let delta = if num >= 0 {
        (num + denom / 2) / denom
    } else {
        (num - denom / 2) / denom
    };
    (start_i + delta).clamp(1, 127) as u8
}

fn compute_max_polyphony(events: &[GlissandoNoteEvent]) -> usize {
    let mut deltas: BTreeMap<u64, i64> = BTreeMap::new();
    for ev in events {
        if ev.effective_duration_ticks == 0 {
            continue;
        }
        let on_entry = deltas.entry(ev.start_tick).or_insert(0);
        *on_entry += 1;
        let off_tick = ev.start_tick.saturating_add(ev.effective_duration_ticks);
        let off_entry = deltas.entry(off_tick).or_insert(0);
        *off_entry -= 1;
    }
    let mut current: i64 = 0;
    let mut peak: i64 = 0;
    for (_, delta) in deltas {
        current += delta;
        if current > peak {
            peak = current;
        }
    }
    if peak < 0 { 0 } else { peak as usize }
}

pub fn expand_harp_glissando(
    request: &GlissandoRequest,
) -> Result<GlissandoExpansionResult, HarpGlissandoError> {
    validate_curve(request.timing_curve)?;
    request.damping.validate()?;
    if request.start_velocity == 0 || request.start_velocity > 127 {
        return Err(HarpGlissandoError::InvalidVelocity {
            velocity: request.start_velocity,
        });
    }
    if request.end_velocity == 0 || request.end_velocity > 127 {
        return Err(HarpGlissandoError::InvalidVelocity {
            velocity: request.end_velocity,
        });
    }
    if request.start_string_index > request.end_string_index {
        return Err(HarpGlissandoError::InvertedStringRange {
            start_string: request.start_string_index,
            end_string: request.end_string_index,
        });
    }

    let tuning_table = build_tuning_table(request.pedals, request.range)?;
    let string_count = tuning_table.strings.len();
    if usize::from(request.end_string_index) >= string_count {
        return Err(HarpGlissandoError::StringRangeOutOfBounds {
            start_string: request.start_string_index,
            end_string: request.end_string_index,
            string_count,
        });
    }

    let sweep = build_sweep_sequence(
        request.start_string_index,
        request.end_string_index,
        request.direction,
        request.repeat_turnaround_string,
    );
    if sweep.len() > 1 && request.total_duration_ticks == 0 {
        return Err(HarpGlissandoError::ZeroDurationForMultiNoteGlissando);
    }

    let last_step = sweep.len().saturating_sub(1);
    let mut events = Vec::with_capacity(sweep.len());
    let mut prev_tick = request.start_tick;

    for (idx, &(sweep_pass, string_index)) in sweep.iter().enumerate() {
        let string_spec = tuning_table.strings[usize::from(string_index)];
        let offset_ticks = if last_step == 0 {
            0
        } else {
            let progress = (idx as f64) / (last_step as f64);
            let warped = evaluate_normalized_curve(progress, request.timing_curve);
            (warped * (request.total_duration_ticks as f64)).round() as u64
        };
        let mut onset_tick = request.start_tick.saturating_add(offset_ticks);
        if idx > 0 && onset_tick < prev_tick {
            onset_tick = prev_tick;
        }
        prev_tick = onset_tick;

        let natural_ring = request
            .damping
            .natural_ring_ticks_for_string(string_index, string_count);
        let velocity =
            interpolate_velocity(request.start_velocity, request.end_velocity, idx, last_step);

        events.push(GlissandoNoteEvent {
            event_index: idx,
            sweep_pass,
            string_index,
            letter: string_spec.letter,
            octave: string_spec.octave,
            position: string_spec.position,
            midi_note: string_spec.midi_note,
            start_tick: onset_tick,
            natural_duration_ticks: natural_ring,
            effective_duration_ticks: natural_ring,
            velocity,
            is_enharmonic_double: false,
            enharmonic_partner_event: None,
            damped_by_event: None,
            residual_energy_at_strike_permille: 0,
            buzz_risk: false,
        });
    }

    let mut enharmonic_double_count = 0usize;
    for idx in 0..events.len().saturating_sub(1) {
        let same_pass = events[idx].sweep_pass == events[idx + 1].sweep_pass;
        let same_pitch = events[idx].midi_note == events[idx + 1].midi_note;
        let distinct_string = events[idx].string_index != events[idx + 1].string_index;
        if same_pass && same_pitch && distinct_string {
            events[idx].is_enharmonic_double = true;
            events[idx + 1].is_enharmonic_double = true;
            events[idx].enharmonic_partner_event = Some(idx + 1);
            events[idx + 1].enharmonic_partner_event = Some(idx);
            enharmonic_double_count += 1;
        }
    }

    let mut last_event_by_string: BTreeMap<u8, usize> = BTreeMap::new();
    let mut damping_records = Vec::new();
    let mut same_string_retrigger_count = 0usize;

    for idx in 0..events.len() {
        let string_index = events[idx].string_index;
        let current_start = events[idx].start_tick;
        let current_midi = events[idx].midi_note;

        if let Some(&prev_idx) = last_event_by_string.get(&string_index) {
            same_string_retrigger_count += 1;
            let prev_start = events[prev_idx].start_tick;
            let prev_natural = events[prev_idx].natural_duration_ticks;
            let natural_end = prev_start.saturating_add(prev_natural);

            if natural_end > current_start {
                let remaining = natural_end - current_start;
                let residual =
                    ((u128::from(remaining) * 1000) / u128::from(prev_natural)).min(1000) as u16;
                let min_end = prev_start
                    .saturating_add(request.damping.min_sounded_ticks)
                    .min(current_start);
                let damped_end = current_start
                    .saturating_sub(request.damping.damp_lead_ticks)
                    .max(min_end);
                let new_duration = damped_end.saturating_sub(prev_start);
                let interval = current_start.saturating_sub(prev_start);
                let buzz_risk = interval < request.damping.buzz_risk_threshold_ticks;

                events[prev_idx].effective_duration_ticks = new_duration;
                events[prev_idx].damped_by_event = Some(idx);
                events[idx].residual_energy_at_strike_permille = residual;
                events[idx].buzz_risk = buzz_risk;

                damping_records.push(SameStringDampingRecord {
                    string_index,
                    midi_note: current_midi,
                    previous_event_index: prev_idx,
                    next_event_index: idx,
                    natural_end_tick: natural_end,
                    damped_end_tick: damped_end,
                    damp_lead_ticks: current_start.saturating_sub(damped_end),
                    residual_energy_permille: residual,
                    buzz_risk,
                });
            }
        }
        last_event_by_string.insert(string_index, idx);
    }

    let max_polyphony = compute_max_polyphony(&events);

    Ok(GlissandoExpansionResult {
        tuning_table,
        events,
        damping_records,
        enharmonic_double_count,
        same_string_retrigger_count,
        max_polyphony,
    })
}

#[cfg(test)]
mod tests;
