use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_init() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(0x100000001b3)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_le_bytes())
}

fn fnv1a_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_u64(hash, text.len() as u64);
    fnv1a_bytes(h, text.as_bytes())
}

fn clean_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn is_valid_finite_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn is_valid_finite_non_negative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FretboardSpecError {
    EmptyChordSymbol,
    EmptyTuningName,
    InvalidStringCount {
        count: usize,
    },
    InvalidMidiPitch {
        string_index: usize,
        pitch: u8,
    },
    DuplicateStringNumber {
        string_number: u8,
    },
    StringMarkLengthMismatch {
        expected: usize,
        actual: usize,
    },
    FretOutOfRange {
        fret: u8,
        max_fret: u8,
    },
    InvalidBarreRange {
        from_string: u8,
        to_string: u8,
        string_count: usize,
    },
    InvalidBarreFret {
        fret: u8,
    },
    BarreBlockedByOpenString {
        fret: u8,
        string_index: usize,
    },
    BarreBlockedByLowerFret {
        barre_fret: u8,
        actual_fret: u8,
        string_index: usize,
    },
    BarreBlockedByMutedString {
        fret: u8,
        string_index: usize,
    },
    BarreFingerConflict {
        fret: u8,
        first: FingerNumber,
        second: FingerNumber,
    },
    FretSpanExceedsWindow {
        min_fret: u8,
        max_fret: u8,
        window_frets: u8,
    },
    InvalidWindowFretCount {
        count: u8,
    },
    InvalidCapoFret {
        capo_fret: u8,
        max_fret: u8,
    },
    InvalidLayoutMetric {
        field: &'static str,
        value_desc: String,
    },
    TooManyFingers {
        used: usize,
        max_allowed: usize,
    },
    DuplicateVoicingKey {
        key: String,
    },
    VoicingNotFound {
        key: String,
    },
    TransposeOutOfRange {
        delta: i16,
        resulting_fret: i16,
        max_fret: u8,
    },
    LayoutOverlapDetected {
        first_label: String,
        second_label: String,
    },
    InvalidPitchClass {
        value: u8,
    },
}

impl fmt::Display for FretboardSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordSymbol => write!(f, "和弦记号不能为空"),
            Self::EmptyTuningName => write!(f, "定弦方案名称不能为空"),
            Self::InvalidStringCount { count } => {
                write!(f, "琴弦数量越界：{count}，合法范围为 1 至 12 弦")
            }
            Self::InvalidMidiPitch {
                string_index,
                pitch,
            } => write!(
                f,
                "第 {} 弦的空弦 MIDI 音高 {pitch} 超出合法范围（0 至 127）",
                string_index + 1
            ),
            Self::DuplicateStringNumber { string_number } => {
                write!(f, "存在重复的弦编号：{string_number}")
            }
            Self::StringMarkLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "指法标记数量不匹配：预期 {expected} 弦，实际 {actual} 弦"
                )
            }
            Self::FretOutOfRange { fret, max_fret } => {
                write!(f, "品位 {fret} 超出当前乐器上限 {max_fret}")
            }
            Self::InvalidBarreRange {
                from_string,
                to_string,
                string_count,
            } => write!(
                f,
                "横按弦范围非法：从 {from_string} 到 {to_string}（有效弦索引 0 至 {}）",
                string_count.saturating_sub(1)
            ),
            Self::InvalidBarreFret { fret } => {
                write!(f, "横按品位必须大于 0，当前为 {fret}")
            }
            Self::BarreBlockedByOpenString { fret, string_index } => {
                write!(
                    f,
                    "第 {fret} 品横按被第 {} 弦的空弦标记阻塞",
                    string_index + 1
                )
            }
            Self::BarreBlockedByLowerFret {
                barre_fret,
                actual_fret,
                string_index,
            } => write!(
                f,
                "第 {barre_fret} 品横按与第 {} 弦上更低的 {actual_fret} 品冲突",
                string_index + 1
            ),
            Self::BarreBlockedByMutedString { fret, string_index } => {
                write!(
                    f,
                    "第 {fret} 品横按覆盖了第 {} 弦的制音标记，当前配置不允许",
                    string_index + 1
                )
            }
            Self::BarreFingerConflict {
                fret,
                first,
                second,
            } => write!(
                f,
                "第 {fret} 品横按存在手指冲突：{} 与 {}",
                first.label_zh(),
                second.label_zh()
            ),
            Self::FretSpanExceedsWindow {
                min_fret,
                max_fret,
                window_frets,
            } => write!(
                f,
                "按弦品位跨度（{min_fret} 至 {max_fret}）超出指板图可见品数 {window_frets}"
            ),
            Self::InvalidWindowFretCount { count } => {
                write!(f, "指板图可见品数 {count} 非法，合法范围为 3 至 12")
            }
            Self::InvalidCapoFret {
                capo_fret,
                max_fret,
            } => write!(f, "变调夹品位 {capo_fret} 超出上限 {max_fret}"),
            Self::InvalidLayoutMetric { field, value_desc } => {
                write!(f, "排版几何参数 {field} 非法：{value_desc}")
            }
            Self::TooManyFingers { used, max_allowed } => {
                write!(f, "所需手指数量 {used} 超出允许上限 {max_allowed}")
            }
            Self::DuplicateVoicingKey { key } => {
                write!(f, "指法库中已存在相同键名：{key}")
            }
            Self::VoicingNotFound { key } => {
                write!(f, "指法库中未找到键名：{key}")
            }
            Self::TransposeOutOfRange {
                delta,
                resulting_fret,
                max_fret,
            } => write!(
                f,
                "移调 {delta} 品后产生非法品位 {resulting_fret}（范围 0 至 {max_fret}）"
            ),
            Self::LayoutOverlapDetected {
                first_label,
                second_label,
            } => write!(f, "排版元素发生重叠：{first_label} 与 {second_label}"),
            Self::InvalidPitchClass { value } => {
                write!(f, "音级编号 {value} 超出合法范围（0 至 11）")
            }
        }
    }
}

impl Error for FretboardSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentKind {
    Guitar6,
    Guitar7,
    Guitar8,
    Bass4,
    Bass5,
    Bass6,
    Ukulele4,
    Custom,
}

impl InstrumentKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Guitar6 => "六弦吉他",
            Self::Guitar7 => "七弦吉他",
            Self::Guitar8 => "八弦吉他",
            Self::Bass4 => "四弦贝斯",
            Self::Bass5 => "五弦贝斯",
            Self::Bass6 => "六弦贝斯",
            Self::Ukulele4 => "四弦尤克里里",
            Self::Custom => "自定义弦乐器",
        }
    }

    pub fn is_bass(self) -> bool {
        matches!(self, Self::Bass4 | Self::Bass5 | Self::Bass6)
    }

    pub fn default_max_fret(self) -> u8 {
        match self {
            Self::Guitar6 | Self::Guitar7 | Self::Guitar8 => 24,
            Self::Bass4 | Self::Bass5 | Self::Bass6 => 24,
            Self::Ukulele4 => 18,
            Self::Custom => 24,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Guitar6 => 1,
            Self::Guitar7 => 2,
            Self::Guitar8 => 3,
            Self::Bass4 => 4,
            Self::Bass5 => 5,
            Self::Bass6 => 6,
            Self::Ukulele4 => 7,
            Self::Custom => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TuningPreset {
    GuitarStandardE,
    GuitarDropD,
    GuitarEbStandard,
    GuitarDadgad,
    GuitarOpenG,
    GuitarOpenD,
    Guitar7StandardB,
    Guitar8StandardFSharp,
    Bass4StandardE,
    Bass4DropD,
    Bass5StandardB,
    Bass6StandardB,
    UkuleleStandardGcea,
}

impl TuningPreset {
    pub fn to_profile(self) -> TuningProfile {
        match self {
            Self::GuitarStandardE => build_preset(
                "标准六弦吉他 EADGBE",
                InstrumentKind::Guitar6,
                &[40, 45, 50, 55, 59, 64],
                &[true, true, true, true, false, false],
            ),
            Self::GuitarDropD => build_preset(
                "六弦吉他 Drop D",
                InstrumentKind::Guitar6,
                &[38, 45, 50, 55, 59, 64],
                &[true, true, true, true, false, false],
            ),
            Self::GuitarEbStandard => build_preset(
                "六弦吉他 降半音 Eb",
                InstrumentKind::Guitar6,
                &[39, 44, 49, 54, 58, 63],
                &[true, true, true, true, false, false],
            ),
            Self::GuitarDadgad => build_preset(
                "六弦吉他 DADGAD",
                InstrumentKind::Guitar6,
                &[38, 45, 50, 55, 57, 62],
                &[true, true, true, true, false, false],
            ),
            Self::GuitarOpenG => build_preset(
                "六弦吉他 Open G",
                InstrumentKind::Guitar6,
                &[38, 43, 50, 55, 59, 62],
                &[true, true, true, true, false, false],
            ),
            Self::GuitarOpenD => build_preset(
                "六弦吉他 Open D",
                InstrumentKind::Guitar6,
                &[38, 45, 50, 54, 57, 62],
                &[true, true, true, true, false, false],
            ),
            Self::Guitar7StandardB => build_preset(
                "标准七弦吉他 BEADGBE",
                InstrumentKind::Guitar7,
                &[35, 40, 45, 50, 55, 59, 64],
                &[true, true, true, true, true, false, false],
            ),
            Self::Guitar8StandardFSharp => build_preset(
                "标准八弦吉他 F#BEADGBE",
                InstrumentKind::Guitar8,
                &[30, 35, 40, 45, 50, 55, 59, 64],
                &[true, true, true, true, true, true, false, false],
            ),
            Self::Bass4StandardE => build_preset(
                "标准四弦贝斯 EADG",
                InstrumentKind::Bass4,
                &[28, 33, 38, 43],
                &[true, true, true, true],
            ),
            Self::Bass4DropD => build_preset(
                "四弦贝斯 Drop D",
                InstrumentKind::Bass4,
                &[26, 33, 38, 43],
                &[true, true, true, true],
            ),
            Self::Bass5StandardB => build_preset(
                "标准五弦贝斯 BEADG",
                InstrumentKind::Bass5,
                &[23, 28, 33, 38, 43],
                &[true, true, true, true, true],
            ),
            Self::Bass6StandardB => build_preset(
                "标准六弦贝斯 BEADGC",
                InstrumentKind::Bass6,
                &[23, 28, 33, 38, 43, 48],
                &[true, true, true, true, true, true],
            ),
            Self::UkuleleStandardGcea => build_preset(
                "标准尤克里里 GCEA",
                InstrumentKind::Ukulele4,
                &[67, 60, 64, 69],
                &[false, false, false, false],
            ),
        }
    }
}

fn build_preset(
    name: &str,
    instrument: InstrumentKind,
    pitches: &[u8],
    wound_flags: &[bool],
) -> TuningProfile {
    let total = pitches.len();
    let mut strings = Vec::with_capacity(total);
    for (idx, &pitch) in pitches.iter().enumerate() {
        let string_number = (total - idx) as u8;
        let wound = wound_flags.get(idx).copied().unwrap_or(false);
        strings.push(StringSpec {
            string_number,
            open_midi_pitch: pitch,
            wound,
        });
    }
    TuningProfile {
        name: name.to_string(),
        instrument,
        strings,
        max_fret: instrument.default_max_fret(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringSpec {
    pub string_number: u8,
    pub open_midi_pitch: u8,
    pub wound: bool,
}

impl StringSpec {
    pub fn pitch_class(self) -> u8 {
        self.open_midi_pitch % 12
    }

    pub fn note_name(self) -> &'static str {
        pitch_class_name(self.pitch_class())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuningProfile {
    pub name: String,
    pub instrument: InstrumentKind,
    pub strings: Vec<StringSpec>,
    pub max_fret: u8,
}

impl TuningProfile {
    pub fn validate(&self) -> Result<(), FretboardSpecError> {
        if self.name.trim().is_empty() {
            return Err(FretboardSpecError::EmptyTuningName);
        }
        let count = self.strings.len();
        if count == 0 || count > 12 {
            return Err(FretboardSpecError::InvalidStringCount { count });
        }
        let mut seen = BTreeSet::new();
        for (idx, spec) in self.strings.iter().enumerate() {
            if spec.open_midi_pitch > 127 {
                return Err(FretboardSpecError::InvalidMidiPitch {
                    string_index: idx,
                    pitch: spec.open_midi_pitch,
                });
            }
            if !seen.insert(spec.string_number) {
                return Err(FretboardSpecError::DuplicateStringNumber {
                    string_number: spec.string_number,
                });
            }
        }
        Ok(())
    }

    pub fn string_count(&self) -> usize {
        self.strings.len()
    }

    pub fn index_from_string_number(&self, string_number: u8) -> Option<usize> {
        self.strings
            .iter()
            .position(|s| s.string_number == string_number)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_str(h, &self.name);
        h = fnv1a_byte(h, self.instrument.code());
        h = fnv1a_byte(h, self.max_fret);
        h = fnv1a_u64(h, self.strings.len() as u64);
        for spec in &self.strings {
            h = fnv1a_byte(h, spec.string_number);
            h = fnv1a_byte(h, spec.open_midi_pitch);
            h = fnv1a_byte(h, u8::from(spec.wound));
        }
        h
    }
}

pub fn pitch_class_name(pitch_class: u8) -> &'static str {
    match pitch_class % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

pub fn interval_short_name(semitones: u8) -> &'static str {
    match semitones % 12 {
        0 => "R",
        1 => "b2",
        2 => "2",
        3 => "b3",
        4 => "3",
        5 => "4",
        6 => "b5",
        7 => "5",
        8 => "#5",
        9 => "6",
        10 => "b7",
        _ => "7",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FingerNumber {
    Unassigned,
    Thumb,
    Index,
    Middle,
    Ring,
    Pinky,
}

impl FingerNumber {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Unassigned => "",
            Self::Thumb => "T",
            Self::Index => "1",
            Self::Middle => "2",
            Self::Ring => "3",
            Self::Pinky => "4",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unassigned => "未指定",
            Self::Thumb => "拇指",
            Self::Index => "食指",
            Self::Middle => "中指",
            Self::Ring => "无名指",
            Self::Pinky => "小指",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Unassigned => 0,
            Self::Thumb => 1,
            Self::Index => 2,
            Self::Middle => 3,
            Self::Ring => 4,
            Self::Pinky => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteEmphasis {
    Normal,
    Root,
    Optional,
    Ghost,
}

impl NoteEmphasis {
    fn code(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Root => 1,
            Self::Optional => 2,
            Self::Ghost => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StringMark {
    Muted,
    Open,
    Fretted {
        fret: u8,
        finger: FingerNumber,
        emphasis: NoteEmphasis,
    },
}

impl StringMark {
    pub fn fretted(fret: u8, finger: FingerNumber) -> Self {
        Self::Fretted {
            fret,
            finger,
            emphasis: NoteEmphasis::Normal,
        }
    }

    pub fn fretted_root(fret: u8, finger: FingerNumber) -> Self {
        Self::Fretted {
            fret,
            finger,
            emphasis: NoteEmphasis::Root,
        }
    }

    pub fn fret_value(self) -> Option<u8> {
        match self {
            Self::Muted => None,
            Self::Open => Some(0),
            Self::Fretted { fret, .. } => Some(fret),
        }
    }

    pub fn finger_value(self) -> FingerNumber {
        match self {
            Self::Muted | Self::Open => FingerNumber::Unassigned,
            Self::Fretted { finger, .. } => finger,
        }
    }

    pub fn emphasis_value(self) -> NoteEmphasis {
        match self {
            Self::Muted | Self::Open => NoteEmphasis::Normal,
            Self::Fretted { emphasis, .. } => emphasis,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarreKind {
    Full,
    Partial,
    Mini,
}

impl BarreKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Full => "全横按",
            Self::Partial => "部分横按",
            Self::Mini => "小横按",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Full => 1,
            Self::Partial => 2,
            Self::Mini => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarreSpan {
    pub fret: u8,
    pub from_string: u8,
    pub to_string: u8,
    pub finger: FingerNumber,
    pub kind: BarreKind,
}

impl BarreSpan {
    pub fn span_len(self) -> u8 {
        self.to_string
            .saturating_sub(self.from_string)
            .saturating_add(1)
    }

    pub fn classify(from_string: u8, to_string: u8, total_strings: usize) -> BarreKind {
        let len = usize::from(to_string.saturating_sub(from_string).saturating_add(1));
        if len >= total_strings {
            BarreKind::Full
        } else if len <= 2 {
            BarreKind::Mini
        } else {
            BarreKind::Partial
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Handedness {
    RightHanded,
    LeftHanded,
}

impl Handedness {
    fn code(self) -> u8 {
        match self {
            Self::RightHanded => 0,
            Self::LeftHanded => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagramOrientation {
    Vertical,
    Horizontal,
}

impl DiagramOrientation {
    fn code(self) -> u8 {
        match self {
            Self::Vertical => 0,
            Self::Horizontal => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PositionLabelStyle {
    ArabicFr,
    RomanNumeral,
    ChineseFret,
}

impl PositionLabelStyle {
    pub fn format_fret(self, fret: u8) -> String {
        match self {
            Self::ArabicFr => format!("{fret}fr"),
            Self::RomanNumeral => to_roman_numeral(fret),
            Self::ChineseFret => format!("{fret}品"),
        }
    }
}

pub fn to_roman_numeral(value: u8) -> String {
    let table: &[(u8, &str)] = &[(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    if value == 0 {
        return "0".to_string();
    }
    let mut remaining = value;
    let mut out = String::new();
    for &(num, sym) in table {
        while remaining >= num {
            out.push_str(sym);
            remaining -= num;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoicingRules {
    pub allow_muted_under_barre: bool,
    pub max_fingers: usize,
    pub auto_infer_barres: bool,
    pub default_visible_frets: u8,
    pub comfortable_span_limit: u8,
}

impl Default for VoicingRules {
    fn default() -> Self {
        Self {
            allow_muted_under_barre: true,
            max_fingers: 4,
            auto_infer_barres: true,
            default_visible_frets: 4,
            comfortable_span_limit: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub symbol: String,
    pub root_pitch_class: u8,
    pub bass_pitch_class: Option<u8>,
    pub tuning: TuningProfile,
    pub marks: Vec<StringMark>,
    pub barres: Vec<BarreSpan>,
    pub capo_fret: Option<u8>,
    pub start_fret_override: Option<u8>,
    pub visible_fret_count: u8,
    pub handedness: Handedness,
}

impl ChordVoicing {
    pub fn new(
        symbol: impl Into<String>,
        root_pitch_class: u8,
        tuning: TuningProfile,
        marks: Vec<StringMark>,
    ) -> Self {
        Self {
            symbol: symbol.into(),
            root_pitch_class,
            bass_pitch_class: None,
            tuning,
            marks,
            barres: Vec::new(),
            capo_fret: None,
            start_fret_override: None,
            visible_fret_count: 4,
            handedness: Handedness::RightHanded,
        }
    }

    pub fn validate(&self, rules: &VoicingRules) -> Result<(), FretboardSpecError> {
        if self.symbol.trim().is_empty() {
            return Err(FretboardSpecError::EmptyChordSymbol);
        }
        if self.root_pitch_class > 11 {
            return Err(FretboardSpecError::InvalidPitchClass {
                value: self.root_pitch_class,
            });
        }
        if let Some(bass) = self.bass_pitch_class
            && bass > 11
        {
            return Err(FretboardSpecError::InvalidPitchClass { value: bass });
        }
        self.tuning.validate()?;
        let count = self.tuning.string_count();
        if self.marks.len() != count {
            return Err(FretboardSpecError::StringMarkLengthMismatch {
                expected: count,
                actual: self.marks.len(),
            });
        }
        if self.visible_fret_count < 3 || self.visible_fret_count > 12 {
            return Err(FretboardSpecError::InvalidWindowFretCount {
                count: self.visible_fret_count,
            });
        }
        if let Some(capo) = self.capo_fret
            && capo > self.tuning.max_fret
        {
            return Err(FretboardSpecError::InvalidCapoFret {
                capo_fret: capo,
                max_fret: self.tuning.max_fret,
            });
        }
        for &mark in &self.marks {
            if let StringMark::Fretted { fret, .. } = mark
                && fret > self.tuning.max_fret
            {
                return Err(FretboardSpecError::FretOutOfRange {
                    fret,
                    max_fret: self.tuning.max_fret,
                });
            }
        }
        let mut barre_finger_by_fret: BTreeMap<u8, FingerNumber> = BTreeMap::new();
        for barre in &self.barres {
            if barre.fret == 0 {
                return Err(FretboardSpecError::InvalidBarreFret { fret: barre.fret });
            }
            if barre.fret > self.tuning.max_fret {
                return Err(FretboardSpecError::FretOutOfRange {
                    fret: barre.fret,
                    max_fret: self.tuning.max_fret,
                });
            }
            let from = usize::from(barre.from_string);
            let to = usize::from(barre.to_string);
            if from > to || to >= count {
                return Err(FretboardSpecError::InvalidBarreRange {
                    from_string: barre.from_string,
                    to_string: barre.to_string,
                    string_count: count,
                });
            }
            if let Some(&prev) = barre_finger_by_fret.get(&barre.fret)
                && prev != barre.finger
                && prev != FingerNumber::Unassigned
                && barre.finger != FingerNumber::Unassigned
            {
                return Err(FretboardSpecError::BarreFingerConflict {
                    fret: barre.fret,
                    first: prev,
                    second: barre.finger,
                });
            }
            barre_finger_by_fret.insert(barre.fret, barre.finger);
            for string_idx in from..=to {
                match self.marks[string_idx] {
                    StringMark::Open => {
                        return Err(FretboardSpecError::BarreBlockedByOpenString {
                            fret: barre.fret,
                            string_index: string_idx,
                        });
                    }
                    StringMark::Muted if !rules.allow_muted_under_barre => {
                        return Err(FretboardSpecError::BarreBlockedByMutedString {
                            fret: barre.fret,
                            string_index: string_idx,
                        });
                    }
                    StringMark::Fretted { fret, .. } if fret < barre.fret => {
                        return Err(FretboardSpecError::BarreBlockedByLowerFret {
                            barre_fret: barre.fret,
                            actual_fret: fret,
                            string_index: string_idx,
                        });
                    }
                    _ => {}
                }
            }
        }

        let used_fingers = self.distinct_fingers_used();
        if used_fingers > rules.max_fingers {
            return Err(FretboardSpecError::TooManyFingers {
                used: used_fingers,
                max_allowed: rules.max_fingers,
            });
        }
        let _ = self.compute_window(PositionLabelStyle::ArabicFr)?;
        Ok(())
    }

    pub fn distinct_fingers_used(&self) -> usize {
        let mut fingers = BTreeSet::new();
        for &mark in &self.marks {
            let f = mark.finger_value();
            if f != FingerNumber::Unassigned {
                fingers.insert(f);
            }
        }
        for barre in &self.barres {
            if barre.finger != FingerNumber::Unassigned {
                fingers.insert(barre.finger);
            }
        }
        fingers.len()
    }

    pub fn effective_barres(&self, rules: &VoicingRules) -> Vec<BarreSpan> {
        if !self.barres.is_empty() || !rules.auto_infer_barres {
            return self.barres.clone();
        }
        infer_barres(&self.marks, rules.allow_muted_under_barre)
    }

    pub fn fretted_min_max(&self) -> Option<(u8, u8)> {
        let mut min_f = u8::MAX;
        let mut max_f = 0u8;
        let mut found = false;
        for &mark in &self.marks {
            if let StringMark::Fretted { fret, .. } = mark
                && fret > 0
            {
                if fret < min_f {
                    min_f = fret;
                }
                if fret > max_f {
                    max_f = fret;
                }
                found = true;
            }
        }
        if found { Some((min_f, max_f)) } else { None }
    }

    pub fn compute_window(
        &self,
        label_style: PositionLabelStyle,
    ) -> Result<FretWindow, FretboardSpecError> {
        let window_frets = self.visible_fret_count;
        if window_frets < 3 || window_frets > 12 {
            return Err(FretboardSpecError::InvalidWindowFretCount {
                count: window_frets,
            });
        }
        let capo = self.capo_fret.unwrap_or(0);
        let Some((min_fret, max_fret)) = self.fretted_min_max() else {
            let start = self
                .start_fret_override
                .unwrap_or(if capo > 0 { capo } else { 1 });
            let show_nut = start <= 1 && capo == 0;
            return Ok(FretWindow {
                start_fret: start,
                fret_count: window_frets,
                show_nut,
                position_label: if show_nut {
                    None
                } else {
                    Some(label_style.format_fret(start))
                },
                capo_fret: self.capo_fret,
            });
        };

        let span = max_fret.saturating_sub(min_fret).saturating_add(1);
        if span > window_frets {
            return Err(FretboardSpecError::FretSpanExceedsWindow {
                min_fret,
                max_fret,
                window_frets,
            });
        }

        let start_fret = if let Some(forced) = self.start_fret_override {
            let forced_end = forced.saturating_add(window_frets).saturating_sub(1);
            if min_fret < forced || max_fret > forced_end {
                return Err(FretboardSpecError::FretSpanExceedsWindow {
                    min_fret,
                    max_fret,
                    window_frets,
                });
            }
            forced
        } else if max_fret <= window_frets && capo == 0 {
            1
        } else {
            min_fret.max(1)
        };

        let show_nut = start_fret <= 1 && capo == 0;
        let position_label = if show_nut {
            None
        } else {
            Some(label_style.format_fret(start_fret))
        };

        Ok(FretWindow {
            start_fret,
            fret_count: window_frets,
            show_nut,
            position_label,
            capo_fret: self.capo_fret,
        })
    }

    pub fn sounding_notes(&self) -> Vec<u8> {
        let capo = self.capo_fret.unwrap_or(0);
        let mut notes = Vec::new();
        for (idx, &mark) in self.marks.iter().enumerate() {
            let Some(spec) = self.tuning.strings.get(idx) else {
                continue;
            };
            let midi = match mark {
                StringMark::Muted => continue,
                StringMark::Open => spec.open_midi_pitch.saturating_add(capo),
                StringMark::Fretted { fret, .. } => spec.open_midi_pitch.saturating_add(fret),
            };
            if midi <= 127 {
                notes.push(midi);
            }
        }
        notes
    }

    pub fn sounding_pitch_classes(&self) -> BTreeSet<u8> {
        let mut pcs = BTreeSet::new();
        for n in self.sounding_notes() {
            pcs.insert(n % 12);
        }
        pcs
    }

    pub fn lowest_sounding_note(&self) -> Option<u8> {
        self.sounding_notes().into_iter().min()
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_str(h, &self.symbol);
        h = fnv1a_byte(h, self.root_pitch_class);
        h = fnv1a_byte(h, self.bass_pitch_class.unwrap_or(255));
        h = fnv1a_u64(h, self.tuning.fingerprint());
        h = fnv1a_byte(h, self.capo_fret.unwrap_or(255));
        h = fnv1a_byte(h, self.start_fret_override.unwrap_or(255));
        h = fnv1a_byte(h, self.visible_fret_count);
        h = fnv1a_byte(h, self.handedness.code());
        h = fnv1a_u64(h, self.marks.len() as u64);
        for &mark in &self.marks {
            match mark {
                StringMark::Muted => h = fnv1a_byte(h, 0),
                StringMark::Open => h = fnv1a_byte(h, 1),
                StringMark::Fretted {
                    fret,
                    finger,
                    emphasis,
                } => {
                    h = fnv1a_byte(h, 2);
                    h = fnv1a_byte(h, fret);
                    h = fnv1a_byte(h, finger.code());
                    h = fnv1a_byte(h, emphasis.code());
                }
            }
        }
        h = fnv1a_u64(h, self.barres.len() as u64);
        for b in &self.barres {
            h = fnv1a_byte(h, b.fret);
            h = fnv1a_byte(h, b.from_string);
            h = fnv1a_byte(h, b.to_string);
            h = fnv1a_byte(h, b.finger.code());
            h = fnv1a_byte(h, b.kind.code());
        }
        h
    }
}

pub fn infer_barres(marks: &[StringMark], allow_muted_under_barre: bool) -> Vec<BarreSpan> {
    let mut by_key: BTreeMap<(u8, FingerNumber), Vec<usize>> = BTreeMap::new();
    for (idx, &mark) in marks.iter().enumerate() {
        if let StringMark::Fretted { fret, finger, .. } = mark
            && fret > 0
            && finger != FingerNumber::Unassigned
        {
            by_key.entry((fret, finger)).or_default().push(idx);
        }
    }
    let total = marks.len();
    let mut inferred = Vec::new();
    for ((fret, finger), indices) in by_key {
        if indices.len() < 2 {
            continue;
        }
        let first = indices[0];
        let last = indices[indices.len() - 1];
        let mut valid = true;
        for &mark in &marks[first..=last] {
            match mark {
                StringMark::Open => {
                    valid = false;
                    break;
                }
                StringMark::Muted if !allow_muted_under_barre => {
                    valid = false;
                    break;
                }
                StringMark::Fretted { fret: f, .. } if f < fret => {
                    valid = false;
                    break;
                }
                _ => {}
            }
        }
        if valid {
            let from_string = first as u8;
            let to_string = last as u8;
            inferred.push(BarreSpan {
                fret,
                from_string,
                to_string,
                finger,
                kind: BarreSpan::classify(from_string, to_string, total),
            });
        }
    }
    inferred
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FretWindow {
    pub start_fret: u8,
    pub fret_count: u8,
    pub show_nut: bool,
    pub position_label: Option<String>,
    pub capo_fret: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingWarning {
    WideStretch {
        span_frets: u8,
        recommended_max: u8,
    },
    MissingRootPitchClass {
        root_name: &'static str,
    },
    SlashBassMismatch {
        expected_bass: &'static str,
        actual_bass: &'static str,
    },
    TooFewSoundingStrings {
        sounding: usize,
        total: usize,
    },
    MutedInnerString {
        string_index: usize,
    },
    OpenStringHighPosition {
        start_fret: u8,
        string_index: usize,
    },
    ThumbUsedOnBarre,
}

impl VoicingWarning {
    pub fn message_zh(&self) -> String {
        match self {
            Self::WideStretch {
                span_frets,
                recommended_max,
            } => format!("按弦跨度 {span_frets} 品，超过舒适上限 {recommended_max} 品"),
            Self::MissingRootPitchClass { root_name } => {
                format!("当前指法缺少根音 {root_name}")
            }
            Self::SlashBassMismatch {
                expected_bass,
                actual_bass,
            } => format!("最低音不符：期望转位低音 {expected_bass}，实际为 {actual_bass}"),
            Self::TooFewSoundingStrings { sounding, total } => {
                format!("发声弦数偏少：{sounding}/{total}")
            }
            Self::MutedInnerString { string_index } => {
                format!("第 {} 弦存在中间制音，扫弦时需注意避让", string_index + 1)
            }
            Self::OpenStringHighPosition {
                start_fret,
                string_index,
            } => format!(
                "高把位（第 {start_fret} 品）混合第 {} 弦空弦，音色跨度较大",
                string_index + 1
            ),
            Self::ThumbUsedOnBarre => "不建议同时使用拇指标注横按".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingAuditReport {
    pub symbol: String,
    pub fret_span: u8,
    pub finger_count: usize,
    pub open_string_count: usize,
    pub muted_string_count: usize,
    pub fretted_string_count: usize,
    pub barre_count: usize,
    pub has_root: bool,
    pub pitch_classes: BTreeSet<u8>,
    pub lowest_midi: Option<u8>,
    pub playability_bps: u16,
    pub warnings: Vec<VoicingWarning>,
}

pub fn audit_voicing(
    voicing: &ChordVoicing,
    rules: &VoicingRules,
) -> Result<VoicingAuditReport, FretboardSpecError> {
    voicing.validate(rules)?;
    let barres = voicing.effective_barres(rules);
    let mut open_count = 0usize;
    let mut muted_count = 0usize;
    let mut fretted_count = 0usize;
    for &mark in &voicing.marks {
        match mark {
            StringMark::Open => open_count += 1,
            StringMark::Muted => muted_count += 1,
            StringMark::Fretted { .. } => fretted_count += 1,
        }
    }
    let sounding_count = open_count + fretted_count;
    let fret_span = match voicing.fretted_min_max() {
        Some((min_f, max_f)) => max_f.saturating_sub(min_f).saturating_add(1),
        None => 0,
    };
    let pitch_classes = voicing.sounding_pitch_classes();
    let has_root = pitch_classes.contains(&(voicing.root_pitch_class % 12));
    let lowest_midi = voicing.lowest_sounding_note();
    let mut warnings = Vec::new();
    let mut score: i32 = 10000;

    if fret_span > rules.comfortable_span_limit {
        warnings.push(VoicingWarning::WideStretch {
            span_frets: fret_span,
            recommended_max: rules.comfortable_span_limit,
        });
        score -= i32::from(fret_span - rules.comfortable_span_limit) * 1500;
    }
    if !has_root {
        warnings.push(VoicingWarning::MissingRootPitchClass {
            root_name: pitch_class_name(voicing.root_pitch_class),
        });
        score -= 1200;
    }
    if let (Some(expected_bass), Some(actual_midi)) = (voicing.bass_pitch_class, lowest_midi)
        && actual_midi % 12 != expected_bass % 12
    {
        warnings.push(VoicingWarning::SlashBassMismatch {
            expected_bass: pitch_class_name(expected_bass),
            actual_bass: pitch_class_name(actual_midi % 12),
        });
        score -= 1000;
    }
    if voicing.tuning.string_count() >= 4 && sounding_count < 3 {
        warnings.push(VoicingWarning::TooFewSoundingStrings {
            sounding: sounding_count,
            total: voicing.tuning.string_count(),
        });
        score -= 800;
    }
    let first_sounding = voicing
        .marks
        .iter()
        .position(|m| !matches!(m, StringMark::Muted));
    let last_sounding = voicing
        .marks
        .iter()
        .rposition(|m| !matches!(m, StringMark::Muted));
    if let (Some(first), Some(last)) = (first_sounding, last_sounding) {
        for (idx, &mark) in voicing.marks.iter().enumerate() {
            if idx > first && idx < last && matches!(mark, StringMark::Muted) {
                warnings.push(VoicingWarning::MutedInnerString { string_index: idx });
                score -= 400;
            }
        }
    }
    let window = voicing.compute_window(PositionLabelStyle::ArabicFr)?;
    if window.start_fret >= 5 {
        for (idx, &mark) in voicing.marks.iter().enumerate() {
            if matches!(mark, StringMark::Open) {
                warnings.push(VoicingWarning::OpenStringHighPosition {
                    start_fret: window.start_fret,
                    string_index: idx,
                });
                score -= 300;
            }
        }
    }
    for barre in &barres {
        if barre.finger == FingerNumber::Thumb {
            warnings.push(VoicingWarning::ThumbUsedOnBarre);
            score -= 600;
        }
    }
    if !barres.is_empty() {
        score -= 350;
    }
    let playability_bps = score.clamp(0, 10000) as u16;

    Ok(VoicingAuditReport {
        symbol: voicing.symbol.clone(),
        fret_span,
        finger_count: voicing.distinct_fingers_used(),
        open_string_count: open_count,
        muted_string_count: muted_count,
        fretted_string_count: fretted_count,
        barre_count: barres.len(),
        has_root,
        pitch_classes,
        lowest_midi,
        playability_bps,
        warnings,
    })
}

pub fn transpose_voicing(
    voicing: &ChordVoicing,
    semitone_delta: i16,
) -> Result<ChordVoicing, FretboardSpecError> {
    let mut updated = voicing.clone();
    let max_fret = i16::from(voicing.tuning.max_fret);
    for mark in &mut updated.marks {
        if let StringMark::Fretted { fret, .. } = mark {
            let next = i16::from(*fret) + semitone_delta;
            if next < 0 || next > max_fret {
                return Err(FretboardSpecError::TransposeOutOfRange {
                    delta: semitone_delta,
                    resulting_fret: next,
                    max_fret: voicing.tuning.max_fret,
                });
            }
            if next == 0 {
                *mark = StringMark::Open;
            } else {
                *fret = next as u8;
            }
        }
    }
    for barre in &mut updated.barres {
        let next = i16::from(barre.fret) + semitone_delta;
        if next < 0 || next > max_fret {
            return Err(FretboardSpecError::TransposeOutOfRange {
                delta: semitone_delta,
                resulting_fret: next,
                max_fret: voicing.tuning.max_fret,
            });
        }
        barre.fret = next as u8;
    }
    updated.barres.retain(|b| b.fret > 0);
    let root_i16 = (i16::from(updated.root_pitch_class) + semitone_delta).rem_euclid(12);
    updated.root_pitch_class = root_i16 as u8;
    if let Some(bass) = updated.bass_pitch_class {
        updated.bass_pitch_class = Some(((i16::from(bass) + semitone_delta).rem_euclid(12)) as u8);
    }
    updated.start_fret_override = None;
    Ok(updated)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl GridRect {
    pub fn right(self) -> f64 {
        clean_zero(self.x + self.width)
    }

    pub fn bottom(self) -> f64 {
        clean_zero(self.y + self.height)
    }

    pub fn overlaps(self, other: Self, padding: f64) -> bool {
        let ax1 = self.x - padding;
        let ay1 = self.y - padding;
        let ax2 = self.x + self.width + padding;
        let ay2 = self.y + self.height + padding;
        let bx1 = other.x;
        let by1 = other.y;
        let bx2 = other.x + other.width;
        let by2 = other.y + other.height;
        ax1 < bx2 && ax2 > bx1 && ay1 < by2 && ay2 > by1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLine {
    pub start: GridPoint,
    pub end: GridPoint,
    pub stroke_width: f64,
    pub is_nut: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridDot {
    pub string_index: usize,
    pub display_slot: usize,
    pub absolute_fret: u8,
    pub relative_fret: u8,
    pub center: GridPoint,
    pub radius: f64,
    pub finger: FingerNumber,
    pub emphasis: NoteEmphasis,
    pub label: Option<String>,
    pub bounds: GridRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridBarrePrimitive {
    pub fret: u8,
    pub relative_fret: u8,
    pub from_string: u8,
    pub to_string: u8,
    pub finger: FingerNumber,
    pub kind: BarreKind,
    pub rect: GridRect,
    pub corner_radius: f64,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringMarkerKind {
    Open,
    Muted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridStringMarker {
    pub string_index: usize,
    pub display_slot: usize,
    pub kind: StringMarkerKind,
    pub center: GridPoint,
    pub radius: f64,
    pub bounds: GridRect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelRole {
    ChordTitle,
    PositionIndicator,
    CapoIndicator,
    StringName,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridTextLabel {
    pub role: LabelRole,
    pub text: String,
    pub anchor: GridPoint,
    pub font_size: f64,
    pub bounds: GridRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridLayoutConfig {
    pub orientation: DiagramOrientation,
    pub string_spacing: f64,
    pub fret_spacing: f64,
    pub nut_thickness: f64,
    pub line_thickness: f64,
    pub dot_radius: f64,
    pub barre_thickness: f64,
    pub marker_radius: f64,
    pub marker_clearance: f64,
    pub title_height: f64,
    pub title_font_size: f64,
    pub position_label_width: f64,
    pub position_font_size: f64,
    pub string_label_height: f64,
    pub string_label_font_size: f64,
    pub margin: f64,
    pub show_string_names: bool,
    pub show_finger_numbers: bool,
    pub show_intervals: bool,
    pub position_label_style: PositionLabelStyle,
    pub rules: VoicingRules,
}

impl Default for GridLayoutConfig {
    fn default() -> Self {
        Self {
            orientation: DiagramOrientation::Vertical,
            string_spacing: 1.0,
            fret_spacing: 1.2,
            nut_thickness: 0.24,
            line_thickness: 0.06,
            dot_radius: 0.34,
            barre_thickness: 0.62,
            marker_radius: 0.24,
            marker_clearance: 0.55,
            title_height: 1.1,
            title_font_size: 0.9,
            position_label_width: 1.6,
            position_font_size: 0.58,
            string_label_height: 0.85,
            string_label_font_size: 0.52,
            margin: 0.45,
            show_string_names: true,
            show_finger_numbers: true,
            show_intervals: false,
            position_label_style: PositionLabelStyle::ArabicFr,
            rules: VoicingRules::default(),
        }
    }
}

impl GridLayoutConfig {
    pub fn validate(&self) -> Result<(), FretboardSpecError> {
        let checks = [
            ("string_spacing", self.string_spacing, true),
            ("fret_spacing", self.fret_spacing, true),
            ("nut_thickness", self.nut_thickness, true),
            ("line_thickness", self.line_thickness, true),
            ("dot_radius", self.dot_radius, true),
            ("barre_thickness", self.barre_thickness, true),
            ("marker_radius", self.marker_radius, true),
            ("marker_clearance", self.marker_clearance, false),
            ("title_height", self.title_height, false),
            ("title_font_size", self.title_font_size, true),
            ("position_label_width", self.position_label_width, false),
            ("position_font_size", self.position_font_size, true),
            ("string_label_height", self.string_label_height, false),
            ("string_label_font_size", self.string_label_font_size, true),
            ("margin", self.margin, false),
        ];
        for (field, value, must_positive) in checks {
            let ok = if must_positive {
                is_valid_finite_positive(value)
            } else {
                is_valid_finite_non_negative(value)
            };
            if !ok {
                return Err(FretboardSpecError::InvalidLayoutMetric {
                    field,
                    value_desc: format!("{value}"),
                });
            }
        }
        if self.dot_radius * 2.0 >= self.string_spacing {
            return Err(FretboardSpecError::InvalidLayoutMetric {
                field: "dot_radius",
                value_desc: "圆点直径必须小于相邻琴弦间距".to_string(),
            });
        }
        if self.dot_radius * 2.0 >= self.fret_spacing {
            return Err(FretboardSpecError::InvalidLayoutMetric {
                field: "dot_radius",
                value_desc: "圆点直径必须小于相邻品格间距".to_string(),
            });
        }
        if self.barre_thickness >= self.fret_spacing {
            return Err(FretboardSpecError::InvalidLayoutMetric {
                field: "barre_thickness",
                value_desc: "横按厚度必须小于相邻品格间距".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FretboardLayout {
    pub symbol: String,
    pub window: FretWindow,
    pub orientation: DiagramOrientation,
    pub handedness: Handedness,
    pub canvas_width: f64,
    pub canvas_height: f64,
    pub grid_bounds: GridRect,
    pub lines: Vec<GridLine>,
    pub dots: Vec<GridDot>,
    pub barres: Vec<GridBarrePrimitive>,
    pub markers: Vec<GridStringMarker>,
    pub labels: Vec<GridTextLabel>,
}

impl FretboardLayout {
    pub fn verify_no_overlaps(&self) -> Result<(), FretboardSpecError> {
        for i in 0..self.dots.len() {
            for j in (i + 1)..self.dots.len() {
                if self.dots[i].bounds.overlaps(self.dots[j].bounds, 0.0) {
                    return Err(FretboardSpecError::LayoutOverlapDetected {
                        first_label: format!(
                            "音点(弦{},品{})",
                            self.dots[i].string_index + 1,
                            self.dots[i].absolute_fret
                        ),
                        second_label: format!(
                            "音点(弦{},品{})",
                            self.dots[j].string_index + 1,
                            self.dots[j].absolute_fret
                        ),
                    });
                }
            }
        }
        for i in 0..self.markers.len() {
            for j in (i + 1)..self.markers.len() {
                if self.markers[i].bounds.overlaps(self.markers[j].bounds, 0.0) {
                    return Err(FretboardSpecError::LayoutOverlapDetected {
                        first_label: format!("空/制音(弦{})", self.markers[i].string_index + 1),
                        second_label: format!("空/制音(弦{})", self.markers[j].string_index + 1),
                    });
                }
            }
        }
        for marker in &self.markers {
            if marker.bounds.overlaps(self.grid_bounds, 0.0) {
                return Err(FretboardSpecError::LayoutOverlapDetected {
                    first_label: format!("空/制音(弦{})", marker.string_index + 1),
                    second_label: "指板网格".to_string(),
                });
            }
        }
        for label in &self.labels {
            if label.role == LabelRole::ChordTitle || label.role == LabelRole::PositionIndicator {
                if label.bounds.overlaps(self.grid_bounds, 0.0) {
                    return Err(FretboardSpecError::LayoutOverlapDetected {
                        first_label: label.text.clone(),
                        second_label: "指板网格".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_str(h, &self.symbol);
        h = fnv1a_byte(h, self.window.start_fret);
        h = fnv1a_byte(h, self.window.fret_count);
        h = fnv1a_byte(h, u8::from(self.window.show_nut));
        h = fnv1a_byte(h, self.orientation.code());
        h = fnv1a_byte(h, self.handedness.code());
        h = fnv1a_f64(h, self.canvas_width);
        h = fnv1a_f64(h, self.canvas_height);
        h = fnv1a_u64(h, self.lines.len() as u64);
        for l in &self.lines {
            h = fnv1a_f64(h, l.start.x);
            h = fnv1a_f64(h, l.start.y);
            h = fnv1a_f64(h, l.end.x);
            h = fnv1a_f64(h, l.end.y);
            h = fnv1a_byte(h, u8::from(l.is_nut));
        }
        h = fnv1a_u64(h, self.dots.len() as u64);
        for d in &self.dots {
            h = fnv1a_u64(h, d.string_index as u64);
            h = fnv1a_byte(h, d.absolute_fret);
            h = fnv1a_f64(h, d.center.x);
            h = fnv1a_f64(h, d.center.y);
        }
        h = fnv1a_u64(h, self.barres.len() as u64);
        for b in &self.barres {
            h = fnv1a_byte(h, b.fret);
            h = fnv1a_byte(h, b.from_string);
            h = fnv1a_byte(h, b.to_string);
            h = fnv1a_f64(h, b.rect.x);
            h = fnv1a_f64(h, b.rect.y);
            h = fnv1a_f64(h, b.rect.width);
            h = fnv1a_f64(h, b.rect.height);
        }
        h = fnv1a_u64(h, self.markers.len() as u64);
        for m in &self.markers {
            h = fnv1a_u64(h, m.string_index as u64);
            h = fnv1a_byte(h, u8::from(matches!(m.kind, StringMarkerKind::Open)));
            h = fnv1a_f64(h, m.center.x);
            h = fnv1a_f64(h, m.center.y);
        }
        h
    }
}

fn map_display_slot(string_index: usize, total_strings: usize, handedness: Handedness) -> usize {
    match handedness {
        Handedness::RightHanded => string_index,
        Handedness::LeftHanded => total_strings.saturating_sub(1).saturating_sub(string_index),
    }
}

pub fn build_fretboard_layout(
    voicing: &ChordVoicing,
    config: &GridLayoutConfig,
) -> Result<FretboardLayout, FretboardSpecError> {
    config.validate()?;
    voicing.validate(&config.rules)?;
    let window = voicing.compute_window(config.position_label_style)?;
    let barres = voicing.effective_barres(&config.rules);
    let string_count = voicing.tuning.string_count();
    let grid_strings_span = (string_count.saturating_sub(1)) as f64 * config.string_spacing;
    let grid_frets_span = f64::from(window.fret_count) * config.fret_spacing;

    let pos_gutter = if window.position_label.is_some() || window.capo_fret.is_some() {
        config.position_label_width
    } else {
        0.0
    };
    let marker_zone = config.marker_radius * 2.0 + config.marker_clearance;
    let string_label_zone = if config.show_string_names {
        config.string_label_height
    } else {
        0.0
    };

    let (grid_origin_x, grid_origin_y, grid_w, grid_h, canvas_w, canvas_h) =
        match config.orientation {
            DiagramOrientation::Vertical => {
                let gx = clean_zero(config.margin + pos_gutter + config.dot_radius);
                let gy = clean_zero(
                    config.margin + config.title_height + marker_zone + config.nut_thickness,
                );
                let gw = clean_zero(grid_strings_span);
                let gh = clean_zero(grid_frets_span);
                let cw = clean_zero(gx + gw + config.dot_radius + config.margin);
                let ch = clean_zero(gy + gh + string_label_zone + config.margin);
                (gx, gy, gw, gh, cw, ch)
            }
            DiagramOrientation::Horizontal => {
                let gx = clean_zero(config.margin + marker_zone + config.nut_thickness);
                let gy = clean_zero(config.margin + config.title_height + config.dot_radius);
                let gw = clean_zero(grid_frets_span);
                let gh = clean_zero(grid_strings_span);
                let cw = clean_zero(gx + gw + string_label_zone + config.margin);
                let ch = clean_zero(gy + gh + config.dot_radius + pos_gutter + config.margin);
                (gx, gy, gw, gh, cw, ch)
            }
        };

    let grid_bounds = GridRect {
        x: grid_origin_x,
        y: grid_origin_y,
        width: grid_w,
        height: grid_h,
    };

    let mut lines = Vec::new();
    match config.orientation {
        DiagramOrientation::Vertical => {
            for s in 0..string_count {
                let x = clean_zero(grid_origin_x + s as f64 * config.string_spacing);
                lines.push(GridLine {
                    start: GridPoint {
                        x,
                        y: grid_origin_y,
                    },
                    end: GridPoint {
                        x,
                        y: clean_zero(grid_origin_y + grid_h),
                    },
                    stroke_width: config.line_thickness,
                    is_nut: false,
                });
            }
            for f_idx in 0..=window.fret_count {
                let y = clean_zero(grid_origin_y + f64::from(f_idx) * config.fret_spacing);
                let is_nut = f_idx == 0 && window.show_nut;
                let width = if is_nut {
                    config.nut_thickness
                } else {
                    config.line_thickness
                };
                lines.push(GridLine {
                    start: GridPoint {
                        x: grid_origin_x,
                        y,
                    },
                    end: GridPoint {
                        x: clean_zero(grid_origin_x + grid_w),
                        y,
                    },
                    stroke_width: width,
                    is_nut,
                });
            }
        }
        DiagramOrientation::Horizontal => {
            for s in 0..string_count {
                let y = clean_zero(grid_origin_y + s as f64 * config.string_spacing);
                lines.push(GridLine {
                    start: GridPoint {
                        x: grid_origin_x,
                        y,
                    },
                    end: GridPoint {
                        x: clean_zero(grid_origin_x + grid_w),
                        y,
                    },
                    stroke_width: config.line_thickness,
                    is_nut: false,
                });
            }
            for f_idx in 0..=window.fret_count {
                let x = clean_zero(grid_origin_x + f64::from(f_idx) * config.fret_spacing);
                let is_nut = f_idx == 0 && window.show_nut;
                let width = if is_nut {
                    config.nut_thickness
                } else {
                    config.line_thickness
                };
                lines.push(GridLine {
                    start: GridPoint {
                        x,
                        y: grid_origin_y,
                    },
                    end: GridPoint {
                        x,
                        y: clean_zero(grid_origin_y + grid_h),
                    },
                    stroke_width: width,
                    is_nut,
                });
            }
        }
    }

    let mut barre_covered: BTreeSet<(usize, u8)> = BTreeSet::new();
    let mut barre_primitives = Vec::with_capacity(barres.len());
    for barre in &barres {
        let rel_fret = barre
            .fret
            .saturating_sub(window.start_fret)
            .saturating_add(1);
        let slot_a = map_display_slot(
            usize::from(barre.from_string),
            string_count,
            voicing.handedness,
        );
        let slot_b = map_display_slot(
            usize::from(barre.to_string),
            string_count,
            voicing.handedness,
        );
        let slot_min = slot_a.min(slot_b);
        let slot_max = slot_a.max(slot_b);
        let half_t = config.barre_thickness * 0.5;
        let rect = match config.orientation {
            DiagramOrientation::Vertical => {
                let x =
                    clean_zero(grid_origin_x + slot_min as f64 * config.string_spacing - half_t);
                let w = clean_zero(
                    (slot_max - slot_min) as f64 * config.string_spacing + config.barre_thickness,
                );
                let cy = grid_origin_y + (f64::from(rel_fret) - 0.5) * config.fret_spacing;
                GridRect {
                    x,
                    y: clean_zero(cy - half_t),
                    width: w,
                    height: config.barre_thickness,
                }
            }
            DiagramOrientation::Horizontal => {
                let y =
                    clean_zero(grid_origin_y + slot_min as f64 * config.string_spacing - half_t);
                let h = clean_zero(
                    (slot_max - slot_min) as f64 * config.string_spacing + config.barre_thickness,
                );
                let cx = grid_origin_x + (f64::from(rel_fret) - 0.5) * config.fret_spacing;
                GridRect {
                    x: clean_zero(cx - half_t),
                    y,
                    width: config.barre_thickness,
                    height: h,
                }
            }
        };
        let from_idx = usize::from(barre.from_string);
        let to_idx = usize::from(barre.to_string);
        for s in from_idx..=to_idx {
            if matches!(voicing.marks[s], StringMark::Fretted { fret, .. } if fret == barre.fret) {
                barre_covered.insert((s, barre.fret));
            }
        }
        let label = if config.show_finger_numbers && barre.finger != FingerNumber::Unassigned {
            Some(barre.finger.short_label().to_string())
        } else {
            None
        };
        barre_primitives.push(GridBarrePrimitive {
            fret: barre.fret,
            relative_fret: rel_fret,
            from_string: barre.from_string,
            to_string: barre.to_string,
            finger: barre.finger,
            kind: barre.kind,
            rect,
            corner_radius: half_t,
            label,
        });
    }

    let mut dots = Vec::new();
    let mut markers = Vec::new();
    for (idx, &mark) in voicing.marks.iter().enumerate() {
        let slot = map_display_slot(idx, string_count, voicing.handedness);
        match mark {
            StringMark::Muted | StringMark::Open => {
                let kind = if matches!(mark, StringMark::Open) {
                    StringMarkerKind::Open
                } else {
                    StringMarkerKind::Muted
                };
                let center = match config.orientation {
                    DiagramOrientation::Vertical => GridPoint {
                        x: clean_zero(grid_origin_x + slot as f64 * config.string_spacing),
                        y: clean_zero(
                            grid_origin_y
                                - config.nut_thickness
                                - config.marker_clearance
                                - config.marker_radius,
                        ),
                    },
                    DiagramOrientation::Horizontal => GridPoint {
                        x: clean_zero(
                            grid_origin_x
                                - config.nut_thickness
                                - config.marker_clearance
                                - config.marker_radius,
                        ),
                        y: clean_zero(grid_origin_y + slot as f64 * config.string_spacing),
                    },
                };
                let bounds = GridRect {
                    x: clean_zero(center.x - config.marker_radius),
                    y: clean_zero(center.y - config.marker_radius),
                    width: config.marker_radius * 2.0,
                    height: config.marker_radius * 2.0,
                };
                markers.push(GridStringMarker {
                    string_index: idx,
                    display_slot: slot,
                    kind,
                    center,
                    radius: config.marker_radius,
                    bounds,
                });
            }
            StringMark::Fretted {
                fret,
                finger,
                emphasis,
            } => {
                if fret == 0 {
                    continue;
                }
                if barre_covered.contains(&(idx, fret)) {
                    continue;
                }
                let rel_fret = fret.saturating_sub(window.start_fret).saturating_add(1);
                let center = match config.orientation {
                    DiagramOrientation::Vertical => GridPoint {
                        x: clean_zero(grid_origin_x + slot as f64 * config.string_spacing),
                        y: clean_zero(
                            grid_origin_y + (f64::from(rel_fret) - 0.5) * config.fret_spacing,
                        ),
                    },
                    DiagramOrientation::Horizontal => GridPoint {
                        x: clean_zero(
                            grid_origin_x + (f64::from(rel_fret) - 0.5) * config.fret_spacing,
                        ),
                        y: clean_zero(grid_origin_y + slot as f64 * config.string_spacing),
                    },
                };
                let bounds = GridRect {
                    x: clean_zero(center.x - config.dot_radius),
                    y: clean_zero(center.y - config.dot_radius),
                    width: config.dot_radius * 2.0,
                    height: config.dot_radius * 2.0,
                };
                let label = if config.show_intervals {
                    let midi = voicing.tuning.strings[idx]
                        .open_midi_pitch
                        .saturating_add(fret);
                    let interval = (midi + 12 - (voicing.root_pitch_class % 12)) % 12;
                    Some(interval_short_name(interval).to_string())
                } else if config.show_finger_numbers && finger != FingerNumber::Unassigned {
                    Some(finger.short_label().to_string())
                } else {
                    None
                };
                dots.push(GridDot {
                    string_index: idx,
                    display_slot: slot,
                    absolute_fret: fret,
                    relative_fret: rel_fret,
                    center,
                    radius: config.dot_radius,
                    finger,
                    emphasis,
                    label,
                    bounds,
                });
            }
        }
    }

    let mut labels = Vec::new();
    let title_y = clean_zero(config.margin);
    let title_width = (voicing.symbol.chars().count().max(1) as f64) * config.title_font_size * 0.6;
    let title_x = clean_zero(grid_origin_x + grid_w * 0.5 - title_width * 0.5);
    labels.push(GridTextLabel {
        role: LabelRole::ChordTitle,
        text: voicing.symbol.clone(),
        anchor: GridPoint {
            x: clean_zero(grid_origin_x + grid_w * 0.5),
            y: clean_zero(title_y + config.title_font_size * 0.8),
        },
        font_size: config.title_font_size,
        bounds: GridRect {
            x: title_x,
            y: title_y,
            width: clean_zero(title_width),
            height: config.title_font_size,
        },
    });

    if let Some(pos_text) = &window.position_label {
        let pos_rect = match config.orientation {
            DiagramOrientation::Vertical => {
                let x = clean_zero(config.margin);
                let y = clean_zero(
                    grid_origin_y + config.fret_spacing * 0.5 - config.position_font_size * 0.5,
                );
                GridRect {
                    x,
                    y,
                    width: clean_zero((pos_gutter - config.margin * 0.25).max(0.2)),
                    height: config.position_font_size,
                }
            }
            DiagramOrientation::Horizontal => {
                let x = clean_zero(grid_origin_x + config.fret_spacing * 0.1);
                let y = clean_zero(grid_origin_y + grid_h + config.dot_radius + 0.15);
                GridRect {
                    x,
                    y,
                    width: clean_zero(config.fret_spacing.max(0.6)),
                    height: config.position_font_size,
                }
            }
        };
        labels.push(GridTextLabel {
            role: LabelRole::PositionIndicator,
            text: pos_text.clone(),
            anchor: GridPoint {
                x: pos_rect.x,
                y: clean_zero(pos_rect.y + pos_rect.height * 0.8),
            },
            font_size: config.position_font_size,
            bounds: pos_rect,
        });
    }

    if let Some(capo) = window.capo_fret
        && capo > 0
    {
        let capo_text = format!("变调夹{capo}品");
        let capo_rect = match config.orientation {
            DiagramOrientation::Vertical => GridRect {
                x: clean_zero(config.margin),
                y: clean_zero(
                    grid_origin_y + config.fret_spacing * 1.5 - config.position_font_size * 0.5,
                ),
                width: clean_zero((pos_gutter - config.margin * 0.25).max(0.2)),
                height: config.position_font_size,
            },
            DiagramOrientation::Horizontal => GridRect {
                x: clean_zero(grid_origin_x + config.fret_spacing * 1.1),
                y: clean_zero(grid_origin_y + grid_h + config.dot_radius + 0.15),
                width: clean_zero(config.fret_spacing.max(0.8)),
                height: config.position_font_size,
            },
        };
        labels.push(GridTextLabel {
            role: LabelRole::CapoIndicator,
            text: capo_text,
            anchor: GridPoint {
                x: capo_rect.x,
                y: clean_zero(capo_rect.y + capo_rect.height * 0.8),
            },
            font_size: config.position_font_size,
            bounds: capo_rect,
        });
    }

    if config.show_string_names {
        for (idx, spec) in voicing.tuning.strings.iter().enumerate() {
            let slot = map_display_slot(idx, string_count, voicing.handedness);
            let name = spec.note_name().to_string();
            let rect = match config.orientation {
                DiagramOrientation::Vertical => {
                    let cx = clean_zero(grid_origin_x + slot as f64 * config.string_spacing);
                    let w = config.string_label_font_size * 1.2;
                    GridRect {
                        x: clean_zero(cx - w * 0.5),
                        y: clean_zero(grid_origin_y + grid_h + 0.2),
                        width: w,
                        height: config.string_label_font_size,
                    }
                }
                DiagramOrientation::Horizontal => {
                    let cy = clean_zero(grid_origin_y + slot as f64 * config.string_spacing);
                    GridRect {
                        x: clean_zero(grid_origin_x + grid_w + 0.2),
                        y: clean_zero(cy - config.string_label_font_size * 0.5),
                        width: config.string_label_font_size * 1.2,
                        height: config.string_label_font_size,
                    }
                }
            };
            labels.push(GridTextLabel {
                role: LabelRole::StringName,
                text: name,
                anchor: GridPoint {
                    x: clean_zero(rect.x + rect.width * 0.5),
                    y: clean_zero(rect.y + rect.height * 0.8),
                },
                font_size: config.string_label_font_size,
                bounds: rect,
            });
        }
    }

    Ok(FretboardLayout {
        symbol: voicing.symbol.clone(),
        window,
        orientation: config.orientation,
        handedness: voicing.handedness,
        canvas_width: canvas_w,
        canvas_height: canvas_h,
        grid_bounds,
        lines,
        dots,
        barres: barre_primitives,
        markers,
        labels,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutDiffSummary {
    pub symbol_changed: bool,
    pub window_changed: bool,
    pub dot_count_delta: isize,
    pub barre_count_delta: isize,
    pub marker_count_delta: isize,
    pub fingerprint_equal: bool,
}

pub fn diff_layouts(left: &FretboardLayout, right: &FretboardLayout) -> LayoutDiffSummary {
    LayoutDiffSummary {
        symbol_changed: left.symbol != right.symbol,
        window_changed: left.window != right.window,
        dot_count_delta: right.dots.len() as isize - left.dots.len() as isize,
        barre_count_delta: right.barres.len() as isize - left.barres.len() as isize,
        marker_count_delta: right.markers.len() as isize - left.markers.len() as isize,
        fingerprint_equal: left.fingerprint() == right.fingerprint(),
    }
}

pub fn export_layout_manifest_zh(layout: &FretboardLayout) -> String {
    let mut out = String::new();
    out.push_str(&format!("和弦指板图：{}\n", layout.symbol));
    out.push_str(&format!(
        "品位窗口：第 {} 品起，共 {} 品，弦枕={}\n",
        layout.window.start_fret,
        layout.window.fret_count,
        if layout.window.show_nut {
            "显示"
        } else {
            "隐藏"
        }
    ));
    if let Some(pos) = &layout.window.position_label {
        out.push_str(&format!("把位标记：{pos}\n"));
    }
    out.push_str(&format!(
        "图元统计：网格线={}，音点={}，横按={}，空/制音标记={}，文本={}\n",
        layout.lines.len(),
        layout.dots.len(),
        layout.barres.len(),
        layout.markers.len(),
        layout.labels.len()
    ));
    out.push_str(&format!(
        "画布尺寸：{:.2} x {:.2}\n",
        layout.canvas_width, layout.canvas_height
    ));
    out.push_str(&format!("确定性指纹：{:016x}\n", layout.fingerprint()));
    out
}

#[derive(Debug, Clone, Default)]
pub struct FretboardGridRegistry {
    voicings: BTreeMap<String, ChordVoicing>,
}

impl FretboardGridRegistry {
    pub fn new() -> Self {
        Self {
            voicings: BTreeMap::new(),
        }
    }

    pub fn with_standard_presets(rules: &VoicingRules) -> Result<Self, FretboardSpecError> {
        let mut reg = Self::new();
        let gtr = TuningPreset::GuitarStandardE.to_profile();
        let bass = TuningPreset::Bass4StandardE.to_profile();

        let c_major = ChordVoicing::new(
            "C",
            0,
            gtr.clone(),
            vec![
                StringMark::Muted,
                StringMark::fretted_root(3, FingerNumber::Ring),
                StringMark::fretted(2, FingerNumber::Middle),
                StringMark::Open,
                StringMark::fretted(1, FingerNumber::Index),
                StringMark::Open,
            ],
        );
        reg.insert("guitar_C_open", c_major, rules)?;

        let g_major = ChordVoicing::new(
            "G",
            7,
            gtr.clone(),
            vec![
                StringMark::fretted_root(3, FingerNumber::Middle),
                StringMark::fretted(2, FingerNumber::Index),
                StringMark::Open,
                StringMark::Open,
                StringMark::Open,
                StringMark::fretted(3, FingerNumber::Ring),
            ],
        );
        reg.insert("guitar_G_open", g_major, rules)?;

        let e_minor = ChordVoicing::new(
            "Em",
            4,
            gtr.clone(),
            vec![
                StringMark::Open,
                StringMark::fretted(2, FingerNumber::Middle),
                StringMark::fretted(2, FingerNumber::Ring),
                StringMark::Open,
                StringMark::Open,
                StringMark::Open,
            ],
        );
        reg.insert("guitar_Em_open", e_minor, rules)?;

        let mut f_major = ChordVoicing::new(
            "F",
            5,
            gtr.clone(),
            vec![
                StringMark::fretted_root(1, FingerNumber::Index),
                StringMark::fretted(3, FingerNumber::Ring),
                StringMark::fretted(3, FingerNumber::Pinky),
                StringMark::fretted(2, FingerNumber::Middle),
                StringMark::fretted(1, FingerNumber::Index),
                StringMark::fretted(1, FingerNumber::Index),
            ],
        );
        f_major.barres.push(BarreSpan {
            fret: 1,
            from_string: 0,
            to_string: 5,
            finger: FingerNumber::Index,
            kind: BarreKind::Full,
        });
        reg.insert("guitar_F_barre", f_major, rules)?;

        let mut b_minor = ChordVoicing::new(
            "Bm",
            11,
            gtr,
            vec![
                StringMark::Muted,
                StringMark::fretted_root(2, FingerNumber::Index),
                StringMark::fretted(4, FingerNumber::Ring),
                StringMark::fretted(4, FingerNumber::Pinky),
                StringMark::fretted(3, FingerNumber::Middle),
                StringMark::fretted(2, FingerNumber::Index),
            ],
        );
        b_minor.barres.push(BarreSpan {
            fret: 2,
            from_string: 1,
            to_string: 5,
            finger: FingerNumber::Index,
            kind: BarreKind::Partial,
        });
        reg.insert("guitar_Bm_barre", b_minor, rules)?;

        let bass_g = ChordVoicing::new(
            "G",
            7,
            bass,
            vec![
                StringMark::fretted_root(3, FingerNumber::Middle),
                StringMark::fretted(2, FingerNumber::Index),
                StringMark::fretted(5, FingerNumber::Pinky),
                StringMark::Open,
            ],
        );
        reg.insert("bass4_G_pos2", bass_g, rules)?;

        Ok(reg)
    }

    pub fn insert(
        &mut self,
        key: impl Into<String>,
        voicing: ChordVoicing,
        rules: &VoicingRules,
    ) -> Result<(), FretboardSpecError> {
        let k = key.into();
        if self.voicings.contains_key(&k) {
            return Err(FretboardSpecError::DuplicateVoicingKey { key: k });
        }
        voicing.validate(rules)?;
        self.voicings.insert(k, voicing);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&ChordVoicing> {
        self.voicings.get(key)
    }

    pub fn len(&self) -> usize {
        self.voicings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.voicings.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        self.voicings.keys().cloned().collect()
    }

    pub fn build_all_layouts(
        &self,
        config: &GridLayoutConfig,
    ) -> Result<BTreeMap<String, FretboardLayout>, FretboardSpecError> {
        let mut out = BTreeMap::new();
        for (key, voicing) in &self.voicings {
            let layout = build_fretboard_layout(voicing, config)?;
            out.insert(key.clone(), layout);
        }
        Ok(out)
    }

    pub fn remove(&mut self, key: &str) -> Result<ChordVoicing, FretboardSpecError> {
        self.voicings
            .remove(key)
            .ok_or_else(|| FretboardSpecError::VoicingNotFound {
                key: key.to_string(),
            })
    }

    pub fn registry_fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_u64(h, self.voicings.len() as u64);
        for (k, v) in &self.voicings {
            h = fnv1a_str(h, k);
            h = fnv1a_u64(h, v.fingerprint());
        }
        h
    }
}

#[cfg(test)]
mod tests;
