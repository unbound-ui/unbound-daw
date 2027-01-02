use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SMUF_PUA_START: u32 = 0xE000;
const SMUF_PUA_END: u32 = 0xF8FF;
const DEFAULT_MIDI_PPQ: u64 = 960;
const MAX_XML_DEPTH: usize = 64;
const MAX_XML_BYTES: usize = 8 * 1024 * 1024;
const MAX_MEASURE_DIVISIONS: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSmuflCodepoint(u32),
    UnknownSmuflGlyphName(String),
    InvalidPitch(String),
    InvalidDuration(String),
    InvalidTimeSignature(String),
    InvalidDivisions(u64),
    MeasureDurationMismatch {
        part_id: String,
        measure_number: u32,
        voice: u8,
        expected: u64,
        actual: u64,
    },
    XmlSyntaxError(String),
    XmlDepthExceeded(usize),
    XmlSizeExceeded(usize),
    MissingRequiredElement(String),
    InvalidNumericValue(String),
    DuplicatePartId(String),
    RoundtripInvariantFailed(String),
    FontProfileUnsupported(String),
    DivisionOverflow,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSmuflCodepoint(cp) => {
                write!(f, "非法的 SMuFL 私用区码点: U+{cp:04X}")
            }
            Self::UnknownSmuflGlyphName(name) => {
                write!(f, "未知的 SMuFL 字形名称: {name}")
            }
            Self::InvalidPitch(msg) => write!(f, "非法音高定义: {msg}"),
            Self::InvalidDuration(msg) => write!(f, "非法时值定义: {msg}"),
            Self::InvalidTimeSignature(msg) => write!(f, "非法拍号定义: {msg}"),
            Self::InvalidDivisions(d) => {
                write!(f, "非法 MusicXML 分度值 divisions: {d}")
            }
            Self::MeasureDurationMismatch {
                part_id,
                measure_number,
                voice,
                expected,
                actual,
            } => write!(
                f,
                "小节时值不守恒: 分部 {part_id} 第 {measure_number} 小节 声部 {voice} 期望 {expected} 实际 {actual}"
            ),
            Self::XmlSyntaxError(msg) => write!(f, "MusicXML 语法错误: {msg}"),
            Self::XmlDepthExceeded(depth) => {
                write!(f, "MusicXML 嵌套深度超出上限: {depth}")
            }
            Self::XmlSizeExceeded(size) => {
                write!(f, "MusicXML 文本字节数超出上限: {size}")
            }
            Self::MissingRequiredElement(el) => {
                write!(f, "缺少必需的 MusicXML 元素: {el}")
            }
            Self::InvalidNumericValue(val) => {
                write!(f, "无法解析数值字段: {val}")
            }
            Self::DuplicatePartId(id) => write!(f, "重复的分部标识: {id}"),
            Self::RoundtripInvariantFailed(msg) => {
                write!(f, "往返不变量校验失败: {msg}")
            }
            Self::FontProfileUnsupported(msg) => {
                write!(f, "当前字库配置不支持该字形: {msg}")
            }
            Self::DivisionOverflow => write!(f, "时值分度换算发生整数溢出"),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuflFontProfile {
    Bravura,
    Petaluma,
    Leland,
    MinimalFallback,
}

impl SmuflFontProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bravura => "Bravura",
            Self::Petaluma => "Petaluma",
            Self::Leland => "Leland",
            Self::MinimalFallback => "MinimalFallback",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Bravura => "Bravura 标准出版字库",
            Self::Petaluma => "Petaluma 手写爵士字库",
            Self::Leland => "Leland 现代制谱字库",
            Self::MinimalFallback => "最小兼容性回退字库",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuflCategory {
    Clef,
    Notehead,
    Flag,
    Rest,
    Accidental,
    DotAndTie,
    Articulation,
    Ornament,
    Fermata,
    Dynamic,
    Barline,
    RepeatAndNavigation,
    TimeSignature,
    TupletDigit,
    BreathAndCaesura,
}

impl SmuflCategory {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Clef => "谱号",
            Self::Notehead => "符头",
            Self::Flag => "符尾",
            Self::Rest => "休止符",
            Self::Accidental => "临时升降号",
            Self::DotAndTie => "附点与连音线",
            Self::Articulation => "奏法记号",
            Self::Ornament => "装饰音",
            Self::Fermata => "延长记号",
            Self::Dynamic => "力度记号",
            Self::Barline => "小节线",
            Self::RepeatAndNavigation => "反复与跳转",
            Self::TimeSignature => "拍号数字",
            Self::TupletDigit => "连音数字",
            Self::BreathAndCaesura => "换气与顿挫",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuflGlyphId {
    GClef,
    GClef8vb,
    GClef8va,
    FClef,
    FClef8vb,
    FClef8va,
    CClef,
    PercussionClef,
    TabClef6,
    NoteheadDoubleWhole,
    NoteheadWhole,
    NoteheadHalf,
    NoteheadBlack,
    NoteheadXBlack,
    NoteheadXHalf,
    NoteheadXOrnate,
    NoteheadDiamondWhole,
    NoteheadDiamondHalf,
    NoteheadDiamondBlack,
    NoteheadTriangleUpBlack,
    NoteheadSquareBlack,
    Flag8thUp,
    Flag8thDown,
    Flag16thUp,
    Flag16thDown,
    Flag32ndUp,
    Flag32ndDown,
    Flag64thUp,
    Flag64thDown,
    Flag128thUp,
    Flag128thDown,
    RestMaxima,
    RestLonga,
    RestDoubleWhole,
    RestWhole,
    RestHalf,
    RestQuarter,
    Rest8th,
    Rest16th,
    Rest32nd,
    Rest64th,
    Rest128th,
    AccidentalFlat,
    AccidentalNatural,
    AccidentalSharp,
    AccidentalDoubleSharp,
    AccidentalDoubleFlat,
    AccidentalNaturalFlat,
    AccidentalNaturalSharp,
    AccidentalParensLeft,
    AccidentalParensRight,
    AccidentalQuarterFlat,
    AccidentalQuarterSharp,
    AccidentalThreeQuarterFlat,
    AccidentalThreeQuarterSharp,
    AugmentationDot,
    ArticAccentAbove,
    ArticAccentBelow,
    ArticStaccatoAbove,
    ArticStaccatoBelow,
    ArticTenutoAbove,
    ArticTenutoBelow,
    ArticStaccatissimoAbove,
    ArticStaccatissimoBelow,
    ArticMarcatoAbove,
    ArticMarcatoBelow,
    FermataAbove,
    FermataBelow,
    FermataVeryShortAbove,
    FermataShortAbove,
    FermataLongAbove,
    FermataVeryLongAbove,
    OrnamentTrill,
    OrnamentTurn,
    OrnamentTurnInverted,
    OrnamentShortTrill,
    OrnamentMordent,
    DynamicPiano,
    DynamicMezzo,
    DynamicForte,
    DynamicRinforzando,
    DynamicSforzando,
    DynamicNiente,
    DynamicPppp,
    DynamicPpp,
    DynamicPp,
    DynamicMp,
    DynamicMf,
    DynamicFf,
    DynamicFff,
    DynamicFfff,
    DynamicFp,
    DynamicFz,
    DynamicSf,
    DynamicSfp,
    DynamicSfz,
    DynamicSffz,
    DynamicRf,
    DynamicRfz,
    BarlineSingle,
    BarlineDouble,
    BarlineFinal,
    BarlineReverseFinal,
    BarlineDashed,
    BarlineDotted,
    RepeatLeft,
    RepeatRight,
    RepeatRightLeft,
    DalSegno,
    DaCapo,
    Segno,
    Coda,
    BreathMarkComma,
    Caesura,
    TimeSig0,
    TimeSig1,
    TimeSig2,
    TimeSig3,
    TimeSig4,
    TimeSig5,
    TimeSig6,
    TimeSig7,
    TimeSig8,
    TimeSig9,
    TimeSigCommon,
    TimeSigCutCommon,
    Tuplet0,
    Tuplet1,
    Tuplet2,
    Tuplet3,
    Tuplet4,
    Tuplet5,
    Tuplet6,
    Tuplet7,
    Tuplet8,
    Tuplet9,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmuflGlyphRecord {
    pub id: SmuflGlyphId,
    pub codepoint: u32,
    pub canonical_name: &'static str,
    pub category: SmuflCategory,
    pub advance_sp: f32,
    pub ascent_sp: f32,
    pub descent_sp: f32,
    pub fallback: Option<SmuflGlyphId>,
    pub minimal_supported: bool,
}

impl SmuflGlyphRecord {
    pub fn as_char(&self) -> Option<char> {
        char::from_u32(self.codepoint)
    }

    pub fn codepoint_hex(&self) -> String {
        format!("U+{:04X}", self.codepoint)
    }

    pub fn supports_profile(&self, profile: SmuflFontProfile) -> bool {
        match profile {
            SmuflFontProfile::Bravura | SmuflFontProfile::Leland => true,
            SmuflFontProfile::Petaluma => !matches!(
                self.id,
                SmuflGlyphId::RestMaxima
                    | SmuflGlyphId::AccidentalThreeQuarterFlat
                    | SmuflGlyphId::AccidentalThreeQuarterSharp
            ),
            SmuflFontProfile::MinimalFallback => self.minimal_supported,
        }
    }
}

pub fn validate_pua_codepoint(codepoint: u32) -> Result<char, SpecError> {
    if !(SMUF_PUA_START..=SMUF_PUA_END).contains(&codepoint) {
        return Err(SpecError::InvalidSmuflCodepoint(codepoint));
    }
    char::from_u32(codepoint).ok_or(SpecError::InvalidSmuflCodepoint(codepoint))
}

fn g(
    id: SmuflGlyphId,
    codepoint: u32,
    canonical_name: &'static str,
    category: SmuflCategory,
    advance_sp: f32,
    ascent_sp: f32,
    descent_sp: f32,
    fallback: Option<SmuflGlyphId>,
    minimal_supported: bool,
) -> SmuflGlyphRecord {
    SmuflGlyphRecord {
        id,
        codepoint,
        canonical_name,
        category,
        advance_sp,
        ascent_sp,
        descent_sp,
        fallback,
        minimal_supported,
    }
}

fn glyph_table_entries() -> Vec<SmuflGlyphRecord> {
    vec![
        g(
            SmuflGlyphId::GClef,
            0xE050,
            "gClef",
            SmuflCategory::Clef,
            2.68,
            4.30,
            2.40,
            None,
            true,
        ),
        g(
            SmuflGlyphId::GClef8vb,
            0xE052,
            "gClef8vb",
            SmuflCategory::Clef,
            2.68,
            4.30,
            3.60,
            Some(SmuflGlyphId::GClef),
            false,
        ),
        g(
            SmuflGlyphId::GClef8va,
            0xE053,
            "gClef8va",
            SmuflCategory::Clef,
            2.68,
            5.50,
            2.40,
            Some(SmuflGlyphId::GClef),
            false,
        ),
        g(
            SmuflGlyphId::FClef,
            0xE062,
            "fClef",
            SmuflCategory::Clef,
            2.74,
            1.05,
            2.60,
            None,
            true,
        ),
        g(
            SmuflGlyphId::FClef8vb,
            0xE064,
            "fClef8vb",
            SmuflCategory::Clef,
            2.74,
            1.05,
            3.80,
            Some(SmuflGlyphId::FClef),
            false,
        ),
        g(
            SmuflGlyphId::FClef8va,
            0xE065,
            "fClef8va",
            SmuflCategory::Clef,
            2.74,
            2.25,
            2.60,
            Some(SmuflGlyphId::FClef),
            false,
        ),
        g(
            SmuflGlyphId::CClef,
            0xE05C,
            "cClef",
            SmuflCategory::Clef,
            2.80,
            2.00,
            2.00,
            Some(SmuflGlyphId::GClef),
            true,
        ),
        g(
            SmuflGlyphId::PercussionClef,
            0xE069,
            "unpitchedPercussionClef1",
            SmuflCategory::Clef,
            1.50,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TabClef6,
            0xE06D,
            "6stringTabClef",
            SmuflCategory::Clef,
            1.90,
            2.50,
            2.50,
            Some(SmuflGlyphId::PercussionClef),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadDoubleWhole,
            0xE0A0,
            "noteheadDoubleWhole",
            SmuflCategory::Notehead,
            2.15,
            0.55,
            0.55,
            Some(SmuflGlyphId::NoteheadWhole),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadWhole,
            0xE0A2,
            "noteheadWhole",
            SmuflCategory::Notehead,
            1.69,
            0.50,
            0.50,
            None,
            true,
        ),
        g(
            SmuflGlyphId::NoteheadHalf,
            0xE0A3,
            "noteheadHalf",
            SmuflCategory::Notehead,
            1.18,
            0.50,
            0.50,
            None,
            true,
        ),
        g(
            SmuflGlyphId::NoteheadBlack,
            0xE0A4,
            "noteheadBlack",
            SmuflCategory::Notehead,
            1.18,
            0.50,
            0.50,
            None,
            true,
        ),
        g(
            SmuflGlyphId::NoteheadXBlack,
            0xE0A9,
            "noteheadXBlack",
            SmuflCategory::Notehead,
            1.07,
            0.50,
            0.50,
            Some(SmuflGlyphId::NoteheadBlack),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadXHalf,
            0xE0AF,
            "noteheadXHalf",
            SmuflCategory::Notehead,
            1.18,
            0.50,
            0.50,
            Some(SmuflGlyphId::NoteheadHalf),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadXOrnate,
            0xE0B3,
            "noteheadXOrnate",
            SmuflCategory::Notehead,
            1.38,
            0.56,
            0.56,
            Some(SmuflGlyphId::NoteheadXBlack),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadDiamondWhole,
            0xE0DB,
            "noteheadDiamondWhole",
            SmuflCategory::Notehead,
            1.30,
            0.55,
            0.55,
            Some(SmuflGlyphId::NoteheadWhole),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadDiamondHalf,
            0xE0DC,
            "noteheadDiamondHalf",
            SmuflCategory::Notehead,
            1.24,
            0.55,
            0.55,
            Some(SmuflGlyphId::NoteheadHalf),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadDiamondBlack,
            0xE0DD,
            "noteheadDiamondBlack",
            SmuflCategory::Notehead,
            1.20,
            0.55,
            0.55,
            Some(SmuflGlyphId::NoteheadBlack),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadTriangleUpBlack,
            0xE0BE,
            "noteheadTriangleUpBlack",
            SmuflCategory::Notehead,
            1.18,
            0.52,
            0.52,
            Some(SmuflGlyphId::NoteheadBlack),
            false,
        ),
        g(
            SmuflGlyphId::NoteheadSquareBlack,
            0xE0C6,
            "noteheadSquareBlack",
            SmuflCategory::Notehead,
            1.18,
            0.50,
            0.50,
            Some(SmuflGlyphId::NoteheadBlack),
            false,
        ),
        g(
            SmuflGlyphId::Flag8thUp,
            0xE240,
            "flag8thUp",
            SmuflCategory::Flag,
            1.00,
            0.00,
            2.95,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Flag8thDown,
            0xE241,
            "flag8thDown",
            SmuflCategory::Flag,
            1.00,
            2.95,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Flag16thUp,
            0xE242,
            "flag16thUp",
            SmuflCategory::Flag,
            1.00,
            0.00,
            3.25,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Flag16thDown,
            0xE243,
            "flag16thDown",
            SmuflCategory::Flag,
            1.00,
            3.25,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Flag32ndUp,
            0xE244,
            "flag32ndUp",
            SmuflCategory::Flag,
            1.05,
            0.00,
            3.90,
            Some(SmuflGlyphId::Flag16thUp),
            true,
        ),
        g(
            SmuflGlyphId::Flag32ndDown,
            0xE245,
            "flag32ndDown",
            SmuflCategory::Flag,
            1.05,
            3.90,
            0.00,
            Some(SmuflGlyphId::Flag16thDown),
            true,
        ),
        g(
            SmuflGlyphId::Flag64thUp,
            0xE246,
            "flag64thUp",
            SmuflCategory::Flag,
            1.05,
            0.00,
            4.50,
            Some(SmuflGlyphId::Flag32ndUp),
            false,
        ),
        g(
            SmuflGlyphId::Flag64thDown,
            0xE247,
            "flag64thDown",
            SmuflCategory::Flag,
            1.05,
            4.50,
            0.00,
            Some(SmuflGlyphId::Flag32ndDown),
            false,
        ),
        g(
            SmuflGlyphId::Flag128thUp,
            0xE248,
            "flag128thUp",
            SmuflCategory::Flag,
            1.05,
            0.00,
            5.15,
            Some(SmuflGlyphId::Flag64thUp),
            false,
        ),
        g(
            SmuflGlyphId::Flag128thDown,
            0xE249,
            "flag128thDown",
            SmuflCategory::Flag,
            1.05,
            5.15,
            0.00,
            Some(SmuflGlyphId::Flag64thDown),
            false,
        ),
        g(
            SmuflGlyphId::RestMaxima,
            0xE4E1,
            "restMaxima",
            SmuflCategory::Rest,
            1.60,
            1.00,
            1.00,
            Some(SmuflGlyphId::RestLonga),
            false,
        ),
        g(
            SmuflGlyphId::RestLonga,
            0xE4E2,
            "restLonga",
            SmuflCategory::Rest,
            0.80,
            1.00,
            1.00,
            Some(SmuflGlyphId::RestDoubleWhole),
            false,
        ),
        g(
            SmuflGlyphId::RestDoubleWhole,
            0xE4E3,
            "restDoubleWhole",
            SmuflCategory::Rest,
            0.50,
            1.00,
            0.00,
            Some(SmuflGlyphId::RestWhole),
            false,
        ),
        g(
            SmuflGlyphId::RestWhole,
            0xE4E4,
            "restWhole",
            SmuflCategory::Rest,
            1.18,
            0.00,
            0.50,
            None,
            true,
        ),
        g(
            SmuflGlyphId::RestHalf,
            0xE4E5,
            "restHalf",
            SmuflCategory::Rest,
            1.18,
            0.50,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::RestQuarter,
            0xE4E6,
            "restQuarter",
            SmuflCategory::Rest,
            1.06,
            1.50,
            1.50,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Rest8th,
            0xE4E7,
            "rest8th",
            SmuflCategory::Rest,
            1.03,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Rest16th,
            0xE4E8,
            "rest16th",
            SmuflCategory::Rest,
            1.25,
            1.00,
            2.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Rest32nd,
            0xE4E9,
            "rest32nd",
            SmuflCategory::Rest,
            1.48,
            2.00,
            2.00,
            Some(SmuflGlyphId::Rest16th),
            true,
        ),
        g(
            SmuflGlyphId::Rest64th,
            0xE4EA,
            "rest64th",
            SmuflCategory::Rest,
            1.72,
            2.00,
            3.00,
            Some(SmuflGlyphId::Rest32nd),
            false,
        ),
        g(
            SmuflGlyphId::Rest128th,
            0xE4EB,
            "rest128th",
            SmuflCategory::Rest,
            1.94,
            3.00,
            3.00,
            Some(SmuflGlyphId::Rest64th),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalFlat,
            0xE260,
            "accidentalFlat",
            SmuflCategory::Accidental,
            0.90,
            1.75,
            0.70,
            None,
            true,
        ),
        g(
            SmuflGlyphId::AccidentalNatural,
            0xE261,
            "accidentalNatural",
            SmuflCategory::Accidental,
            0.67,
            1.35,
            1.35,
            None,
            true,
        ),
        g(
            SmuflGlyphId::AccidentalSharp,
            0xE262,
            "accidentalSharp",
            SmuflCategory::Accidental,
            0.99,
            1.40,
            1.40,
            None,
            true,
        ),
        g(
            SmuflGlyphId::AccidentalDoubleSharp,
            0xE263,
            "accidentalDoubleSharp",
            SmuflCategory::Accidental,
            1.00,
            0.50,
            0.50,
            Some(SmuflGlyphId::AccidentalSharp),
            true,
        ),
        g(
            SmuflGlyphId::AccidentalDoubleFlat,
            0xE264,
            "accidentalDoubleFlat",
            SmuflCategory::Accidental,
            1.65,
            1.75,
            0.70,
            Some(SmuflGlyphId::AccidentalFlat),
            true,
        ),
        g(
            SmuflGlyphId::AccidentalNaturalFlat,
            0xE265,
            "accidentalNaturalFlat",
            SmuflCategory::Accidental,
            1.56,
            1.75,
            1.35,
            Some(SmuflGlyphId::AccidentalFlat),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalNaturalSharp,
            0xE266,
            "accidentalNaturalSharp",
            SmuflCategory::Accidental,
            1.64,
            1.40,
            1.40,
            Some(SmuflGlyphId::AccidentalSharp),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalParensLeft,
            0xE267,
            "accidentalParensLeft",
            SmuflCategory::Accidental,
            0.45,
            1.25,
            1.25,
            None,
            false,
        ),
        g(
            SmuflGlyphId::AccidentalParensRight,
            0xE268,
            "accidentalParensRight",
            SmuflCategory::Accidental,
            0.45,
            1.25,
            1.25,
            None,
            false,
        ),
        g(
            SmuflGlyphId::AccidentalQuarterFlat,
            0xE280,
            "accidentalQuarterToneFlatArrowDown",
            SmuflCategory::Accidental,
            0.90,
            1.75,
            1.20,
            Some(SmuflGlyphId::AccidentalFlat),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalQuarterSharp,
            0xE282,
            "accidentalQuarterToneSharpArrowUp",
            SmuflCategory::Accidental,
            0.99,
            1.90,
            1.40,
            Some(SmuflGlyphId::AccidentalSharp),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalThreeQuarterFlat,
            0xE284,
            "accidentalThreeQuarterTonesFlatZimmermann",
            SmuflCategory::Accidental,
            1.45,
            1.75,
            0.70,
            Some(SmuflGlyphId::AccidentalFlat),
            false,
        ),
        g(
            SmuflGlyphId::AccidentalThreeQuarterSharp,
            0xE285,
            "accidentalThreeQuarterTonesSharpStein",
            SmuflCategory::Accidental,
            1.48,
            1.40,
            1.40,
            Some(SmuflGlyphId::AccidentalSharp),
            false,
        ),
        g(
            SmuflGlyphId::AugmentationDot,
            0xE1E7,
            "augmentationDot",
            SmuflCategory::DotAndTie,
            0.44,
            0.22,
            0.22,
            None,
            true,
        ),
        g(
            SmuflGlyphId::ArticAccentAbove,
            0xE4A0,
            "articAccentAbove",
            SmuflCategory::Articulation,
            1.42,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::ArticAccentBelow,
            0xE4A1,
            "articAccentBelow",
            SmuflCategory::Articulation,
            1.42,
            0.00,
            0.90,
            Some(SmuflGlyphId::ArticAccentAbove),
            true,
        ),
        g(
            SmuflGlyphId::ArticStaccatoAbove,
            0xE4A2,
            "articStaccatoAbove",
            SmuflCategory::Articulation,
            0.46,
            0.46,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::ArticStaccatoBelow,
            0xE4A3,
            "articStaccatoBelow",
            SmuflCategory::Articulation,
            0.46,
            0.00,
            0.46,
            Some(SmuflGlyphId::ArticStaccatoAbove),
            true,
        ),
        g(
            SmuflGlyphId::ArticTenutoAbove,
            0xE4A4,
            "articTenutoAbove",
            SmuflCategory::Articulation,
            1.24,
            0.25,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::ArticTenutoBelow,
            0xE4A5,
            "articTenutoBelow",
            SmuflCategory::Articulation,
            1.24,
            0.00,
            0.25,
            Some(SmuflGlyphId::ArticTenutoAbove),
            true,
        ),
        g(
            SmuflGlyphId::ArticStaccatissimoAbove,
            0xE4A6,
            "articStaccatissimoAbove",
            SmuflCategory::Articulation,
            0.56,
            1.00,
            0.00,
            Some(SmuflGlyphId::ArticStaccatoAbove),
            false,
        ),
        g(
            SmuflGlyphId::ArticStaccatissimoBelow,
            0xE4A7,
            "articStaccatissimoBelow",
            SmuflCategory::Articulation,
            0.56,
            0.00,
            1.00,
            Some(SmuflGlyphId::ArticStaccatoBelow),
            false,
        ),
        g(
            SmuflGlyphId::ArticMarcatoAbove,
            0xE4AC,
            "articMarcatoAbove",
            SmuflCategory::Articulation,
            1.02,
            1.15,
            0.00,
            Some(SmuflGlyphId::ArticAccentAbove),
            false,
        ),
        g(
            SmuflGlyphId::ArticMarcatoBelow,
            0xE4AD,
            "articMarcatoBelow",
            SmuflCategory::Articulation,
            1.02,
            0.00,
            1.15,
            Some(SmuflGlyphId::ArticAccentBelow),
            false,
        ),
        g(
            SmuflGlyphId::FermataAbove,
            0xE4C0,
            "fermataAbove",
            SmuflCategory::Fermata,
            2.38,
            1.25,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::FermataBelow,
            0xE4C1,
            "fermataBelow",
            SmuflCategory::Fermata,
            2.38,
            0.00,
            1.25,
            Some(SmuflGlyphId::FermataAbove),
            true,
        ),
        g(
            SmuflGlyphId::FermataVeryShortAbove,
            0xE4C2,
            "fermataVeryShortAbove",
            SmuflCategory::Fermata,
            2.20,
            1.20,
            0.00,
            Some(SmuflGlyphId::FermataAbove),
            false,
        ),
        g(
            SmuflGlyphId::FermataShortAbove,
            0xE4C4,
            "fermataShortAbove",
            SmuflCategory::Fermata,
            2.28,
            1.30,
            0.00,
            Some(SmuflGlyphId::FermataAbove),
            false,
        ),
        g(
            SmuflGlyphId::FermataLongAbove,
            0xE4C6,
            "fermataLongAbove",
            SmuflCategory::Fermata,
            2.50,
            1.20,
            0.00,
            Some(SmuflGlyphId::FermataAbove),
            false,
        ),
        g(
            SmuflGlyphId::FermataVeryLongAbove,
            0xE4C8,
            "fermataVeryLongAbove",
            SmuflCategory::Fermata,
            2.80,
            1.20,
            0.00,
            Some(SmuflGlyphId::FermataAbove),
            false,
        ),
        g(
            SmuflGlyphId::OrnamentTrill,
            0xE566,
            "ornamentTrill",
            SmuflCategory::Ornament,
            2.04,
            1.75,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::OrnamentTurn,
            0xE567,
            "ornamentTurn",
            SmuflCategory::Ornament,
            1.80,
            0.90,
            0.00,
            Some(SmuflGlyphId::OrnamentTrill),
            false,
        ),
        g(
            SmuflGlyphId::OrnamentTurnInverted,
            0xE569,
            "ornamentTurnInverted",
            SmuflCategory::Ornament,
            1.80,
            0.90,
            0.00,
            Some(SmuflGlyphId::OrnamentTurn),
            false,
        ),
        g(
            SmuflGlyphId::OrnamentShortTrill,
            0xE56C,
            "ornamentShortTrill",
            SmuflCategory::Ornament,
            2.15,
            0.85,
            0.00,
            Some(SmuflGlyphId::OrnamentTrill),
            false,
        ),
        g(
            SmuflGlyphId::OrnamentMordent,
            0xE56D,
            "ornamentMordent",
            SmuflCategory::Ornament,
            2.15,
            1.15,
            0.00,
            Some(SmuflGlyphId::OrnamentShortTrill),
            false,
        ),
        g(
            SmuflGlyphId::DynamicPiano,
            0xE520,
            "dynamicPiano",
            SmuflCategory::Dynamic,
            1.12,
            1.00,
            0.60,
            None,
            true,
        ),
        g(
            SmuflGlyphId::DynamicMezzo,
            0xE521,
            "dynamicMezzo",
            SmuflCategory::Dynamic,
            1.65,
            1.00,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::DynamicForte,
            0xE522,
            "dynamicForte",
            SmuflCategory::Dynamic,
            1.38,
            1.85,
            0.65,
            None,
            true,
        ),
        g(
            SmuflGlyphId::DynamicRinforzando,
            0xE523,
            "dynamicRinforzando",
            SmuflCategory::Dynamic,
            1.05,
            1.00,
            0.00,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicSforzando,
            0xE524,
            "dynamicSforzando",
            SmuflCategory::Dynamic,
            1.00,
            1.00,
            0.00,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicNiente,
            0xE526,
            "dynamicNiente",
            SmuflCategory::Dynamic,
            1.05,
            1.00,
            0.00,
            Some(SmuflGlyphId::DynamicPiano),
            false,
        ),
        g(
            SmuflGlyphId::DynamicPppp,
            0xE52A,
            "dynamicPPPP",
            SmuflCategory::Dynamic,
            4.10,
            1.00,
            0.60,
            Some(SmuflGlyphId::DynamicPp),
            false,
        ),
        g(
            SmuflGlyphId::DynamicPpp,
            0xE52B,
            "dynamicPPP",
            SmuflCategory::Dynamic,
            3.12,
            1.00,
            0.60,
            Some(SmuflGlyphId::DynamicPp),
            false,
        ),
        g(
            SmuflGlyphId::DynamicPp,
            0xE52C,
            "dynamicPP",
            SmuflCategory::Dynamic,
            2.15,
            1.00,
            0.60,
            Some(SmuflGlyphId::DynamicPiano),
            true,
        ),
        g(
            SmuflGlyphId::DynamicMp,
            0xE52D,
            "dynamicMP",
            SmuflCategory::Dynamic,
            2.65,
            1.00,
            0.60,
            Some(SmuflGlyphId::DynamicPiano),
            true,
        ),
        g(
            SmuflGlyphId::DynamicMf,
            0xE52E,
            "dynamicMF",
            SmuflCategory::Dynamic,
            2.75,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            true,
        ),
        g(
            SmuflGlyphId::DynamicFf,
            0xE52F,
            "dynamicFF",
            SmuflCategory::Dynamic,
            2.40,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            true,
        ),
        g(
            SmuflGlyphId::DynamicFff,
            0xE530,
            "dynamicFFF",
            SmuflCategory::Dynamic,
            3.45,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicFf),
            false,
        ),
        g(
            SmuflGlyphId::DynamicFfff,
            0xE531,
            "dynamicFFFF",
            SmuflCategory::Dynamic,
            4.50,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicFf),
            false,
        ),
        g(
            SmuflGlyphId::DynamicFp,
            0xE534,
            "dynamicFP",
            SmuflCategory::Dynamic,
            2.35,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicFz,
            0xE535,
            "dynamicFZ",
            SmuflCategory::Dynamic,
            2.25,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicSf,
            0xE536,
            "dynamicSF",
            SmuflCategory::Dynamic,
            2.20,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicSfp,
            0xE537,
            "dynamicSFP",
            SmuflCategory::Dynamic,
            3.15,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicSf),
            false,
        ),
        g(
            SmuflGlyphId::DynamicSfz,
            0xE539,
            "dynamicSFZ",
            SmuflCategory::Dynamic,
            3.10,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            true,
        ),
        g(
            SmuflGlyphId::DynamicSffz,
            0xE53B,
            "dynamicSFFZ",
            SmuflCategory::Dynamic,
            4.10,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicSfz),
            false,
        ),
        g(
            SmuflGlyphId::DynamicRf,
            0xE53C,
            "dynamicRF",
            SmuflCategory::Dynamic,
            2.25,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicForte),
            false,
        ),
        g(
            SmuflGlyphId::DynamicRfz,
            0xE53D,
            "dynamicRFZ",
            SmuflCategory::Dynamic,
            3.15,
            1.85,
            0.65,
            Some(SmuflGlyphId::DynamicSfz),
            false,
        ),
        g(
            SmuflGlyphId::BarlineSingle,
            0xE030,
            "barlineSingle",
            SmuflCategory::Barline,
            0.16,
            4.00,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::BarlineDouble,
            0xE031,
            "barlineDouble",
            SmuflCategory::Barline,
            0.62,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineSingle),
            true,
        ),
        g(
            SmuflGlyphId::BarlineFinal,
            0xE032,
            "barlineFinal",
            SmuflCategory::Barline,
            0.96,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineDouble),
            true,
        ),
        g(
            SmuflGlyphId::BarlineReverseFinal,
            0xE033,
            "barlineReverseFinal",
            SmuflCategory::Barline,
            0.96,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineFinal),
            false,
        ),
        g(
            SmuflGlyphId::BarlineDashed,
            0xE036,
            "barlineDashed",
            SmuflCategory::Barline,
            0.16,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineSingle),
            false,
        ),
        g(
            SmuflGlyphId::BarlineDotted,
            0xE037,
            "barlineDotted",
            SmuflCategory::Barline,
            0.25,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineSingle),
            false,
        ),
        g(
            SmuflGlyphId::RepeatLeft,
            0xE040,
            "repeatLeft",
            SmuflCategory::RepeatAndNavigation,
            1.56,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineDouble),
            true,
        ),
        g(
            SmuflGlyphId::RepeatRight,
            0xE041,
            "repeatRight",
            SmuflCategory::RepeatAndNavigation,
            1.56,
            4.00,
            0.00,
            Some(SmuflGlyphId::BarlineFinal),
            true,
        ),
        g(
            SmuflGlyphId::RepeatRightLeft,
            0xE042,
            "repeatRightLeft",
            SmuflCategory::RepeatAndNavigation,
            2.30,
            4.00,
            0.00,
            Some(SmuflGlyphId::RepeatRight),
            false,
        ),
        g(
            SmuflGlyphId::DalSegno,
            0xE045,
            "dalSegno",
            SmuflCategory::RepeatAndNavigation,
            2.40,
            2.00,
            0.00,
            None,
            false,
        ),
        g(
            SmuflGlyphId::DaCapo,
            0xE046,
            "daCapo",
            SmuflCategory::RepeatAndNavigation,
            2.60,
            2.00,
            0.00,
            None,
            false,
        ),
        g(
            SmuflGlyphId::Segno,
            0xE047,
            "segno",
            SmuflCategory::RepeatAndNavigation,
            2.08,
            3.10,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Coda,
            0xE048,
            "coda",
            SmuflCategory::RepeatAndNavigation,
            2.75,
            3.10,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::BreathMarkComma,
            0xE4CE,
            "breathMarkComma",
            SmuflCategory::BreathAndCaesura,
            0.65,
            0.90,
            0.40,
            None,
            false,
        ),
        g(
            SmuflGlyphId::Caesura,
            0xE4D1,
            "caesura",
            SmuflCategory::BreathAndCaesura,
            1.40,
            1.50,
            0.50,
            None,
            false,
        ),
        g(
            SmuflGlyphId::TimeSig0,
            0xE080,
            "timeSig0",
            SmuflCategory::TimeSignature,
            1.80,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig1,
            0xE081,
            "timeSig1",
            SmuflCategory::TimeSignature,
            1.25,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig2,
            0xE082,
            "timeSig2",
            SmuflCategory::TimeSignature,
            1.72,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig3,
            0xE083,
            "timeSig3",
            SmuflCategory::TimeSignature,
            1.72,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig4,
            0xE084,
            "timeSig4",
            SmuflCategory::TimeSignature,
            1.84,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig5,
            0xE085,
            "timeSig5",
            SmuflCategory::TimeSignature,
            1.68,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig6,
            0xE086,
            "timeSig6",
            SmuflCategory::TimeSignature,
            1.76,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig7,
            0xE087,
            "timeSig7",
            SmuflCategory::TimeSignature,
            1.66,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig8,
            0xE088,
            "timeSig8",
            SmuflCategory::TimeSignature,
            1.76,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSig9,
            0xE089,
            "timeSig9",
            SmuflCategory::TimeSignature,
            1.76,
            1.00,
            1.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::TimeSigCommon,
            0xE08A,
            "timeSigCommon",
            SmuflCategory::TimeSignature,
            1.72,
            1.00,
            1.00,
            Some(SmuflGlyphId::TimeSig4),
            true,
        ),
        g(
            SmuflGlyphId::TimeSigCutCommon,
            0xE08B,
            "timeSigCutCommon",
            SmuflCategory::TimeSignature,
            1.72,
            1.50,
            1.50,
            Some(SmuflGlyphId::TimeSig2),
            true,
        ),
        g(
            SmuflGlyphId::Tuplet0,
            0xE880,
            "tuplet0",
            SmuflCategory::TupletDigit,
            0.96,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet1,
            0xE881,
            "tuplet1",
            SmuflCategory::TupletDigit,
            0.65,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet2,
            0xE882,
            "tuplet2",
            SmuflCategory::TupletDigit,
            0.92,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet3,
            0xE883,
            "tuplet3",
            SmuflCategory::TupletDigit,
            0.92,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet4,
            0xE884,
            "tuplet4",
            SmuflCategory::TupletDigit,
            0.98,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet5,
            0xE885,
            "tuplet5",
            SmuflCategory::TupletDigit,
            0.90,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet6,
            0xE886,
            "tuplet6",
            SmuflCategory::TupletDigit,
            0.96,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet7,
            0xE887,
            "tuplet7",
            SmuflCategory::TupletDigit,
            0.90,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet8,
            0xE888,
            "tuplet8",
            SmuflCategory::TupletDigit,
            0.96,
            0.90,
            0.00,
            None,
            true,
        ),
        g(
            SmuflGlyphId::Tuplet9,
            0xE889,
            "tuplet9",
            SmuflCategory::TupletDigit,
            0.96,
            0.90,
            0.00,
            None,
            true,
        ),
    ]
}

#[derive(Debug, Clone)]
pub struct SmuflGlyphRegistry {
    by_id: BTreeMap<SmuflGlyphId, SmuflGlyphRecord>,
    by_codepoint: BTreeMap<u32, SmuflGlyphId>,
    by_name: BTreeMap<String, SmuflGlyphId>,
}

impl Default for SmuflGlyphRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SmuflGlyphRegistry {
    pub fn new() -> Self {
        let mut by_id = BTreeMap::new();
        let mut by_codepoint = BTreeMap::new();
        let mut by_name = BTreeMap::new();
        for entry in glyph_table_entries() {
            by_codepoint.insert(entry.codepoint, entry.id);
            by_name.insert(entry.canonical_name.to_string(), entry.id);
            by_id.insert(entry.id, entry);
        }
        Self {
            by_id,
            by_codepoint,
            by_name,
        }
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn get(&self, id: SmuflGlyphId) -> Option<&SmuflGlyphRecord> {
        self.by_id.get(&id)
    }

    pub fn lookup_codepoint(&self, codepoint: u32) -> Result<&SmuflGlyphRecord, SpecError> {
        validate_pua_codepoint(codepoint)?;
        let id = self
            .by_codepoint
            .get(&codepoint)
            .ok_or(SpecError::InvalidSmuflCodepoint(codepoint))?;
        self.by_id
            .get(id)
            .ok_or(SpecError::InvalidSmuflCodepoint(codepoint))
    }

    pub fn lookup_name(&self, name: &str) -> Result<&SmuflGlyphRecord, SpecError> {
        let id = self
            .by_name
            .get(name)
            .ok_or_else(|| SpecError::UnknownSmuflGlyphName(name.to_string()))?;
        self.by_id
            .get(id)
            .ok_or_else(|| SpecError::UnknownSmuflGlyphName(name.to_string()))
    }

    pub fn resolve_for_profile(
        &self,
        id: SmuflGlyphId,
        profile: SmuflFontProfile,
    ) -> Result<(SmuflGlyphId, bool), SpecError> {
        let mut current = id;
        let mut degraded = false;
        let mut visited = BTreeSet::new();
        while visited.insert(current) {
            let record = self.by_id.get(&current).ok_or_else(|| {
                SpecError::FontProfileUnsupported(format!("未知字形标识: {:?}", current))
            })?;
            if record.supports_profile(profile) {
                return Ok((current, degraded));
            }
            if let Some(fb) = record.fallback {
                current = fb;
                degraded = true;
            } else {
                return Err(SpecError::FontProfileUnsupported(format!(
                    "字库 {} 不支持 {} 且无可用回退字形",
                    profile.as_str(),
                    record.canonical_name
                )));
            }
        }
        Err(SpecError::FontProfileUnsupported(
            "回退链存在环路".to_string(),
        ))
    }

    pub fn encode_tuplet_number(&self, number: u32) -> String {
        let mut out = String::new();
        for ch in number.to_string().chars() {
            let digit_id = match ch {
                '0' => SmuflGlyphId::Tuplet0,
                '1' => SmuflGlyphId::Tuplet1,
                '2' => SmuflGlyphId::Tuplet2,
                '3' => SmuflGlyphId::Tuplet3,
                '4' => SmuflGlyphId::Tuplet4,
                '5' => SmuflGlyphId::Tuplet5,
                '6' => SmuflGlyphId::Tuplet6,
                '7' => SmuflGlyphId::Tuplet7,
                '8' => SmuflGlyphId::Tuplet8,
                '9' => SmuflGlyphId::Tuplet9,
                _ => continue,
            };
            if let Some(rec) = self.get(digit_id)
                && let Some(glyph_ch) = rec.as_char()
            {
                out.push(glyph_ch);
            }
        }
        out
    }

    pub fn encode_time_sig_number(&self, number: u8) -> String {
        let mut out = String::new();
        for ch in number.to_string().chars() {
            let digit_id = match ch {
                '0' => SmuflGlyphId::TimeSig0,
                '1' => SmuflGlyphId::TimeSig1,
                '2' => SmuflGlyphId::TimeSig2,
                '3' => SmuflGlyphId::TimeSig3,
                '4' => SmuflGlyphId::TimeSig4,
                '5' => SmuflGlyphId::TimeSig5,
                '6' => SmuflGlyphId::TimeSig6,
                '7' => SmuflGlyphId::TimeSig7,
                '8' => SmuflGlyphId::TimeSig8,
                '9' => SmuflGlyphId::TimeSig9,
                _ => continue,
            };
            if let Some(rec) = self.get(digit_id)
                && let Some(glyph_ch) = rec.as_char()
            {
                out.push(glyph_ch);
            }
        }
        out
    }

    pub fn records_in_category(&self, category: SmuflCategory) -> Vec<&SmuflGlyphRecord> {
        self.by_id
            .values()
            .filter(|rec| rec.category == category)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl PitchStep {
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

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "C" => Ok(Self::C),
            "D" => Ok(Self::D),
            "E" => Ok(Self::E),
            "F" => Ok(Self::F),
            "G" => Ok(Self::G),
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            other => Err(SpecError::InvalidPitch(format!("不支持的音名: {other}"))),
        }
    }

    pub fn semitone_offset(self) -> i8 {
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

    pub fn from_diatonic_index(idx: i32) -> Self {
        match idx.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicXmlPitch {
    pub step: PitchStep,
    pub alter: i8,
    pub octave: i8,
}

impl MusicXmlPitch {
    pub fn new(step: PitchStep, alter: i8, octave: i8) -> Result<Self, SpecError> {
        if !(-2..=2).contains(&alter) {
            return Err(SpecError::InvalidPitch(format!(
                "变音记号偏移超出范围 -2..=2: {alter}"
            )));
        }
        if !(-1..=10).contains(&octave) {
            return Err(SpecError::InvalidPitch(format!(
                "八度超出范围 -1..=10: {octave}"
            )));
        }
        Ok(Self {
            step,
            alter,
            octave,
        })
    }

    pub fn to_midi_note(self) -> Result<u8, SpecError> {
        let value = i32::from(self.octave + 1) * 12
            + i32::from(self.step.semitone_offset())
            + i32::from(self.alter);
        if !(0..=127).contains(&value) {
            return Err(SpecError::InvalidPitch(format!(
                "MIDI 音高超出 0..=127: {value}"
            )));
        }
        Ok(value as u8)
    }

    pub fn from_midi_note(midi: u8, prefer_flats: bool) -> Result<Self, SpecError> {
        if midi > 127 {
            return Err(SpecError::InvalidPitch(format!(
                "MIDI 音高超出 0..=127: {midi}"
            )));
        }
        let octave = (midi / 12) as i8 - 1;
        let pc = midi % 12;
        let (step, alter) = match (pc, prefer_flats) {
            (0, _) => (PitchStep::C, 0),
            (1, false) => (PitchStep::C, 1),
            (1, true) => (PitchStep::D, -1),
            (2, _) => (PitchStep::D, 0),
            (3, false) => (PitchStep::D, 1),
            (3, true) => (PitchStep::E, -1),
            (4, _) => (PitchStep::E, 0),
            (5, _) => (PitchStep::F, 0),
            (6, false) => (PitchStep::F, 1),
            (6, true) => (PitchStep::G, -1),
            (7, _) => (PitchStep::G, 0),
            (8, false) => (PitchStep::G, 1),
            (8, true) => (PitchStep::A, -1),
            (9, _) => (PitchStep::A, 0),
            (10, false) => (PitchStep::A, 1),
            (10, true) => (PitchStep::B, -1),
            _ => (PitchStep::B, 0),
        };
        Self::new(step, alter, octave)
    }

    pub fn transpose(self, diatonic: i8, chromatic: i8) -> Result<Self, SpecError> {
        let abs_diatonic =
            i32::from(self.octave) * 7 + self.step.diatonic_index() + i32::from(diatonic);
        let new_octave = abs_diatonic.div_euclid(7) as i8;
        let new_step = PitchStep::from_diatonic_index(abs_diatonic);
        let target_midi = i32::from(self.to_midi_note()?) + i32::from(chromatic);
        let natural_midi = i32::from(new_octave + 1) * 12 + i32::from(new_step.semitone_offset());
        let new_alter = target_midi - natural_midi;
        if !(-2..=2).contains(&new_alter) {
            return Err(SpecError::InvalidPitch(format!(
                "移调后变音记号超出范围: {new_alter}"
            )));
        }
        Self::new(new_step, new_alter as i8, new_octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlNoteType {
    Maxima,
    Longa,
    Breve,
    Whole,
    Half,
    Quarter,
    Eighth,
    N16th,
    N32nd,
    N64th,
    N128th,
}

impl MusicXmlNoteType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Maxima => "maxima",
            Self::Longa => "long",
            Self::Breve => "breve",
            Self::Whole => "whole",
            Self::Half => "half",
            Self::Quarter => "quarter",
            Self::Eighth => "eighth",
            Self::N16th => "16th",
            Self::N32nd => "32nd",
            Self::N64th => "64th",
            Self::N128th => "128th",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "maxima" => Ok(Self::Maxima),
            "long" => Ok(Self::Longa),
            "breve" => Ok(Self::Breve),
            "whole" => Ok(Self::Whole),
            "half" => Ok(Self::Half),
            "quarter" => Ok(Self::Quarter),
            "eighth" => Ok(Self::Eighth),
            "16th" => Ok(Self::N16th),
            "32nd" => Ok(Self::N32nd),
            "64th" => Ok(Self::N64th),
            "128th" => Ok(Self::N128th),
            other => Err(SpecError::InvalidDuration(format!("未知音符类型: {other}"))),
        }
    }

    pub fn quarter_ratio(self) -> (u64, u64) {
        match self {
            Self::Maxima => (32, 1),
            Self::Longa => (16, 1),
            Self::Breve => (8, 1),
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::N16th => (1, 4),
            Self::N32nd => (1, 8),
            Self::N64th => (1, 16),
            Self::N128th => (1, 32),
        }
    }

    pub fn notehead_glyph(self) -> SmuflGlyphId {
        match self {
            Self::Maxima | Self::Longa | Self::Breve => SmuflGlyphId::NoteheadDoubleWhole,
            Self::Whole => SmuflGlyphId::NoteheadWhole,
            Self::Half => SmuflGlyphId::NoteheadHalf,
            Self::Quarter
            | Self::Eighth
            | Self::N16th
            | Self::N32nd
            | Self::N64th
            | Self::N128th => SmuflGlyphId::NoteheadBlack,
        }
    }

    pub fn rest_glyph(self) -> SmuflGlyphId {
        match self {
            Self::Maxima => SmuflGlyphId::RestMaxima,
            Self::Longa => SmuflGlyphId::RestLonga,
            Self::Breve => SmuflGlyphId::RestDoubleWhole,
            Self::Whole => SmuflGlyphId::RestWhole,
            Self::Half => SmuflGlyphId::RestHalf,
            Self::Quarter => SmuflGlyphId::RestQuarter,
            Self::Eighth => SmuflGlyphId::Rest8th,
            Self::N16th => SmuflGlyphId::Rest16th,
            Self::N32nd => SmuflGlyphId::Rest32nd,
            Self::N64th => SmuflGlyphId::Rest64th,
            Self::N128th => SmuflGlyphId::Rest128th,
        }
    }

    pub fn flag_glyph(self, stem_up: bool) -> Option<SmuflGlyphId> {
        match (self, stem_up) {
            (Self::Eighth, true) => Some(SmuflGlyphId::Flag8thUp),
            (Self::Eighth, false) => Some(SmuflGlyphId::Flag8thDown),
            (Self::N16th, true) => Some(SmuflGlyphId::Flag16thUp),
            (Self::N16th, false) => Some(SmuflGlyphId::Flag16thDown),
            (Self::N32nd, true) => Some(SmuflGlyphId::Flag32ndUp),
            (Self::N32nd, false) => Some(SmuflGlyphId::Flag32ndDown),
            (Self::N64th, true) => Some(SmuflGlyphId::Flag64thUp),
            (Self::N64th, false) => Some(SmuflGlyphId::Flag64thDown),
            (Self::N128th, true) => Some(SmuflGlyphId::Flag128thUp),
            (Self::N128th, false) => Some(SmuflGlyphId::Flag128thDown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlAccidental {
    DoubleFlat,
    ThreeQuarterFlat,
    Flat,
    QuarterFlat,
    Natural,
    QuarterSharp,
    Sharp,
    ThreeQuarterSharp,
    DoubleSharp,
    NaturalFlat,
    NaturalSharp,
}

impl MusicXmlAccidental {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DoubleFlat => "flat-flat",
            Self::ThreeQuarterFlat => "three-quarters-flat",
            Self::Flat => "flat",
            Self::QuarterFlat => "quarter-flat",
            Self::Natural => "natural",
            Self::QuarterSharp => "quarter-sharp",
            Self::Sharp => "sharp",
            Self::ThreeQuarterSharp => "three-quarters-sharp",
            Self::DoubleSharp => "double-sharp",
            Self::NaturalFlat => "natural-flat",
            Self::NaturalSharp => "natural-sharp",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "flat-flat" | "double-flat" => Ok(Self::DoubleFlat),
            "three-quarters-flat" => Ok(Self::ThreeQuarterFlat),
            "flat" => Ok(Self::Flat),
            "quarter-flat" => Ok(Self::QuarterFlat),
            "natural" => Ok(Self::Natural),
            "quarter-sharp" => Ok(Self::QuarterSharp),
            "sharp" => Ok(Self::Sharp),
            "three-quarters-sharp" => Ok(Self::ThreeQuarterSharp),
            "double-sharp" | "sharp-sharp" => Ok(Self::DoubleSharp),
            "natural-flat" => Ok(Self::NaturalFlat),
            "natural-sharp" => Ok(Self::NaturalSharp),
            other => Err(SpecError::InvalidPitch(format!("未知临时升降号: {other}"))),
        }
    }

    pub fn smufl_glyph(self) -> SmuflGlyphId {
        match self {
            Self::DoubleFlat => SmuflGlyphId::AccidentalDoubleFlat,
            Self::ThreeQuarterFlat => SmuflGlyphId::AccidentalThreeQuarterFlat,
            Self::Flat => SmuflGlyphId::AccidentalFlat,
            Self::QuarterFlat => SmuflGlyphId::AccidentalQuarterFlat,
            Self::Natural => SmuflGlyphId::AccidentalNatural,
            Self::QuarterSharp => SmuflGlyphId::AccidentalQuarterSharp,
            Self::Sharp => SmuflGlyphId::AccidentalSharp,
            Self::ThreeQuarterSharp => SmuflGlyphId::AccidentalThreeQuarterSharp,
            Self::DoubleSharp => SmuflGlyphId::AccidentalDoubleSharp,
            Self::NaturalFlat => SmuflGlyphId::AccidentalNaturalFlat,
            Self::NaturalSharp => SmuflGlyphId::AccidentalNaturalSharp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicXmlTimeModification {
    pub actual_notes: u16,
    pub normal_notes: u16,
}

impl MusicXmlTimeModification {
    pub fn new(actual_notes: u16, normal_notes: u16) -> Result<Self, SpecError> {
        if actual_notes == 0 || normal_notes == 0 {
            return Err(SpecError::InvalidDuration(
                "连音比例分子与分母必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            actual_notes,
            normal_notes,
        })
    }

    pub fn reduced(self) -> Self {
        let g = greatest_common_divisor(u64::from(self.actual_notes), u64::from(self.normal_notes));
        if g <= 1 {
            self
        } else {
            Self {
                actual_notes: (u64::from(self.actual_notes) / g) as u16,
                normal_notes: (u64::from(self.normal_notes) / g) as u16,
            }
        }
    }
}

pub fn greatest_common_divisor(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

pub fn least_common_multiple(a: u64, b: u64) -> Result<u64, SpecError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = greatest_common_divisor(a, b);
    (a / g).checked_mul(b).ok_or(SpecError::DivisionOverflow)
}

pub fn exact_quarter_fraction(
    note_type: MusicXmlNoteType,
    dots: u8,
    time_mod: Option<MusicXmlTimeModification>,
) -> Result<(u64, u64), SpecError> {
    if dots > 4 {
        return Err(SpecError::InvalidDuration(format!(
            "附点数量超出上限: {dots}"
        )));
    }
    let (base_num, base_den) = note_type.quarter_ratio();
    let dot_scale_den = 1u64
        .checked_shl(u32::from(dots))
        .ok_or(SpecError::DivisionOverflow)?;
    let dot_scale_num = dot_scale_den
        .checked_mul(2)
        .and_then(|v| v.checked_sub(1))
        .ok_or(SpecError::DivisionOverflow)?;
    let mut num = base_num
        .checked_mul(dot_scale_num)
        .ok_or(SpecError::DivisionOverflow)?;
    let mut den = base_den
        .checked_mul(dot_scale_den)
        .ok_or(SpecError::DivisionOverflow)?;
    if let Some(tm) = time_mod {
        let tm_checked = MusicXmlTimeModification::new(tm.actual_notes, tm.normal_notes)?;
        num = num
            .checked_mul(u64::from(tm_checked.normal_notes))
            .ok_or(SpecError::DivisionOverflow)?;
        den = den
            .checked_mul(u64::from(tm_checked.actual_notes))
            .ok_or(SpecError::DivisionOverflow)?;
    }
    let g = greatest_common_divisor(num, den);
    if g > 1 {
        num /= g;
        den /= g;
    }
    Ok((num, den))
}

pub fn compute_optimal_divisions(
    notes: &[MusicXmlNote],
    min_divisions: u64,
) -> Result<u64, SpecError> {
    let mut acc = min_divisions.max(1);
    for note in notes {
        if note.is_grace {
            continue;
        }
        let (_, den) = exact_quarter_fraction(note.note_type, note.dots, note.time_modification)?;
        acc = least_common_multiple(acc, den)?;
        if acc > MAX_MEASURE_DIVISIONS {
            return Err(SpecError::InvalidDivisions(acc));
        }
    }
    Ok(acc)
}

pub fn note_duration_in_divisions(
    note_type: MusicXmlNoteType,
    dots: u8,
    time_mod: Option<MusicXmlTimeModification>,
    divisions: u64,
) -> Result<(u64, bool), SpecError> {
    if divisions == 0 || divisions > MAX_MEASURE_DIVISIONS {
        return Err(SpecError::InvalidDivisions(divisions));
    }
    let (num, den) = exact_quarter_fraction(note_type, dots, time_mod)?;
    let scaled = num
        .checked_mul(divisions)
        .ok_or(SpecError::DivisionOverflow)?;
    let exact = scaled % den == 0;
    let rounded = if exact {
        scaled / den
    } else {
        scaled
            .checked_add(den / 2)
            .ok_or(SpecError::DivisionOverflow)?
            / den
    };
    Ok((rounded.max(1), exact))
}

pub fn divisions_to_midi_ticks(
    duration_divisions: u64,
    divisions: u64,
    ppq: u64,
) -> Result<(u64, bool), SpecError> {
    if divisions == 0 {
        return Err(SpecError::InvalidDivisions(0));
    }
    if ppq == 0 {
        return Err(SpecError::InvalidDuration("PPQ 必须大于 0".to_string()));
    }
    let scaled = duration_divisions
        .checked_mul(ppq)
        .ok_or(SpecError::DivisionOverflow)?;
    let exact = scaled % divisions == 0;
    let ticks = if exact {
        scaled / divisions
    } else {
        scaled
            .checked_add(divisions / 2)
            .ok_or(SpecError::DivisionOverflow)?
            / divisions
    };
    Ok((ticks, exact))
}

pub fn midi_ticks_to_divisions(
    ticks: u64,
    ppq: u64,
    divisions: u64,
) -> Result<(u64, bool), SpecError> {
    if ppq == 0 {
        return Err(SpecError::InvalidDuration("PPQ 必须大于 0".to_string()));
    }
    if divisions == 0 {
        return Err(SpecError::InvalidDivisions(0));
    }
    let scaled = ticks
        .checked_mul(divisions)
        .ok_or(SpecError::DivisionOverflow)?;
    let exact = scaled % ppq == 0;
    let result = if exact {
        scaled / ppq
    } else {
        scaled
            .checked_add(ppq / 2)
            .ok_or(SpecError::DivisionOverflow)?
            / ppq
    };
    Ok((result, exact))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlClefSign {
    G,
    F,
    C,
    Percussion,
    Tab,
}

impl MusicXmlClefSign {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::G => "G",
            Self::F => "F",
            Self::C => "C",
            Self::Percussion => "percussion",
            Self::Tab => "TAB",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "G" => Ok(Self::G),
            "F" => Ok(Self::F),
            "C" => Ok(Self::C),
            "percussion" => Ok(Self::Percussion),
            "TAB" => Ok(Self::Tab),
            other => Err(SpecError::InvalidPitch(format!("未知谱号符号: {other}"))),
        }
    }

    pub fn smufl_glyph(self, octave_change: i8) -> SmuflGlyphId {
        match (self, octave_change) {
            (Self::G, -1) => SmuflGlyphId::GClef8vb,
            (Self::G, 1) => SmuflGlyphId::GClef8va,
            (Self::G, _) => SmuflGlyphId::GClef,
            (Self::F, -1) => SmuflGlyphId::FClef8vb,
            (Self::F, 1) => SmuflGlyphId::FClef8va,
            (Self::F, _) => SmuflGlyphId::FClef,
            (Self::C, _) => SmuflGlyphId::CClef,
            (Self::Percussion, _) => SmuflGlyphId::PercussionClef,
            (Self::Tab, _) => SmuflGlyphId::TabClef6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlClef {
    pub staff_number: u8,
    pub sign: MusicXmlClefSign,
    pub line: u8,
    pub octave_change: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlKeySignature {
    pub fifths: i8,
    pub is_minor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlTimeSignature {
    pub beats: u8,
    pub beat_type: u8,
    pub symbol_common: bool,
    pub symbol_cut: bool,
}

impl MusicXmlTimeSignature {
    pub fn new(beats: u8, beat_type: u8) -> Result<Self, SpecError> {
        if beats == 0 || !matches!(beat_type, 1 | 2 | 4 | 8 | 16 | 32 | 64) {
            return Err(SpecError::InvalidTimeSignature(format!(
                "{beats}/{beat_type}"
            )));
        }
        Ok(Self {
            beats,
            beat_type,
            symbol_common: false,
            symbol_cut: false,
        })
    }

    pub fn expected_divisions(self, divisions: u64) -> Result<u64, SpecError> {
        if divisions == 0 {
            return Err(SpecError::InvalidDivisions(0));
        }
        let num = u64::from(self.beats)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(divisions))
            .ok_or(SpecError::DivisionOverflow)?;
        let den = u64::from(self.beat_type);
        if num % den != 0 {
            return Err(SpecError::InvalidTimeSignature(format!(
                "分度 {divisions} 无法整除拍号 {}/{}",
                self.beats, self.beat_type
            )));
        }
        Ok(num / den)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicXmlTranspose {
    pub diatonic: i8,
    pub chromatic: i8,
    pub octave_change: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MusicXmlAttributes {
    pub divisions: Option<u64>,
    pub key: Option<MusicXmlKeySignature>,
    pub time: Option<MusicXmlTimeSignature>,
    pub staves: Option<u8>,
    pub clefs: Vec<MusicXmlClef>,
    pub transpose: Option<MusicXmlTranspose>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlTieKind {
    Start,
    Stop,
    Continue,
}

impl MusicXmlTieKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Continue => "continue",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "start" => Ok(Self::Start),
            "stop" => Ok(Self::Stop),
            "continue" => Ok(Self::Continue),
            other => Err(SpecError::XmlSyntaxError(format!(
                "未知连音线类型: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlBeamValue {
    Begin,
    Continue,
    End,
    ForwardHook,
    BackwardHook,
}

impl MusicXmlBeamValue {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Begin => "begin",
            Self::Continue => "continue",
            Self::End => "end",
            Self::ForwardHook => "forward hook",
            Self::BackwardHook => "backward hook",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "begin" => Ok(Self::Begin),
            "continue" => Ok(Self::Continue),
            "end" => Ok(Self::End),
            "forward hook" => Ok(Self::ForwardHook),
            "backward hook" => Ok(Self::BackwardHook),
            other => Err(SpecError::XmlSyntaxError(format!("未知符杠类型: {other}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlBeam {
    pub number: u8,
    pub value: MusicXmlBeamValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlSlur {
    pub number: u8,
    pub kind: MusicXmlTieKind,
    pub above: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlTuplet {
    pub number: u8,
    pub kind: MusicXmlTieKind,
    pub show_bracket: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlArticulation {
    Accent,
    Staccato,
    Tenuto,
    Staccatissimo,
    Marcato,
    BreathMark,
    Caesura,
}

impl MusicXmlArticulation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accent => "accent",
            Self::Staccato => "staccato",
            Self::Tenuto => "tenuto",
            Self::Staccatissimo => "staccatissimo",
            Self::Marcato => "strong-accent",
            Self::BreathMark => "breath-mark",
            Self::Caesura => "caesura",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "accent" => Ok(Self::Accent),
            "staccato" => Ok(Self::Staccato),
            "tenuto" => Ok(Self::Tenuto),
            "staccatissimo" => Ok(Self::Staccatissimo),
            "strong-accent" => Ok(Self::Marcato),
            "breath-mark" => Ok(Self::BreathMark),
            "caesura" => Ok(Self::Caesura),
            other => Err(SpecError::XmlSyntaxError(format!("未知奏法记号: {other}"))),
        }
    }

    pub fn smufl_glyph(self, above: bool) -> SmuflGlyphId {
        match (self, above) {
            (Self::Accent, true) => SmuflGlyphId::ArticAccentAbove,
            (Self::Accent, false) => SmuflGlyphId::ArticAccentBelow,
            (Self::Staccato, true) => SmuflGlyphId::ArticStaccatoAbove,
            (Self::Staccato, false) => SmuflGlyphId::ArticStaccatoBelow,
            (Self::Tenuto, true) => SmuflGlyphId::ArticTenutoAbove,
            (Self::Tenuto, false) => SmuflGlyphId::ArticTenutoBelow,
            (Self::Staccatissimo, true) => SmuflGlyphId::ArticStaccatissimoAbove,
            (Self::Staccatissimo, false) => SmuflGlyphId::ArticStaccatissimoBelow,
            (Self::Marcato, true) => SmuflGlyphId::ArticMarcatoAbove,
            (Self::Marcato, false) => SmuflGlyphId::ArticMarcatoBelow,
            (Self::BreathMark, _) => SmuflGlyphId::BreathMarkComma,
            (Self::Caesura, _) => SmuflGlyphId::Caesura,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlOrnament {
    Trill,
    Turn,
    InvertedTurn,
    ShortTrill,
    Mordent,
}

impl MusicXmlOrnament {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trill => "trill-mark",
            Self::Turn => "turn",
            Self::InvertedTurn => "inverted-turn",
            Self::ShortTrill => "inverted-mordent",
            Self::Mordent => "mordent",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "trill-mark" => Ok(Self::Trill),
            "turn" => Ok(Self::Turn),
            "inverted-turn" => Ok(Self::InvertedTurn),
            "inverted-mordent" => Ok(Self::ShortTrill),
            "mordent" => Ok(Self::Mordent),
            other => Err(SpecError::XmlSyntaxError(format!(
                "未知装饰音记号: {other}"
            ))),
        }
    }

    pub fn smufl_glyph(self) -> SmuflGlyphId {
        match self {
            Self::Trill => SmuflGlyphId::OrnamentTrill,
            Self::Turn => SmuflGlyphId::OrnamentTurn,
            Self::InvertedTurn => SmuflGlyphId::OrnamentTurnInverted,
            Self::ShortTrill => SmuflGlyphId::OrnamentShortTrill,
            Self::Mordent => SmuflGlyphId::OrnamentMordent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlDynamic {
    Pppp,
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Ffff,
    Fp,
    Fz,
    Sf,
    Sfp,
    Sfz,
    Sffz,
    Rf,
    Rfz,
    Niente,
}

impl MusicXmlDynamic {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pppp => "pppp",
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Ffff => "ffff",
            Self::Fp => "fp",
            Self::Fz => "fz",
            Self::Sf => "sf",
            Self::Sfp => "sfp",
            Self::Sfz => "sfz",
            Self::Sffz => "sffz",
            Self::Rf => "rf",
            Self::Rfz => "rfz",
            Self::Niente => "n",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "pppp" => Ok(Self::Pppp),
            "ppp" => Ok(Self::Ppp),
            "pp" => Ok(Self::Pp),
            "p" => Ok(Self::P),
            "mp" => Ok(Self::Mp),
            "mf" => Ok(Self::Mf),
            "f" => Ok(Self::F),
            "ff" => Ok(Self::Ff),
            "fff" => Ok(Self::Fff),
            "ffff" => Ok(Self::Ffff),
            "fp" => Ok(Self::Fp),
            "fz" => Ok(Self::Fz),
            "sf" => Ok(Self::Sf),
            "sfp" => Ok(Self::Sfp),
            "sfz" => Ok(Self::Sfz),
            "sffz" => Ok(Self::Sffz),
            "rf" => Ok(Self::Rf),
            "rfz" => Ok(Self::Rfz),
            "n" => Ok(Self::Niente),
            other => Err(SpecError::XmlSyntaxError(format!("未知力度记号: {other}"))),
        }
    }

    pub fn smufl_glyph(self) -> SmuflGlyphId {
        match self {
            Self::Pppp => SmuflGlyphId::DynamicPppp,
            Self::Ppp => SmuflGlyphId::DynamicPpp,
            Self::Pp => SmuflGlyphId::DynamicPp,
            Self::P => SmuflGlyphId::DynamicPiano,
            Self::Mp => SmuflGlyphId::DynamicMp,
            Self::Mf => SmuflGlyphId::DynamicMf,
            Self::F => SmuflGlyphId::DynamicForte,
            Self::Ff => SmuflGlyphId::DynamicFf,
            Self::Fff => SmuflGlyphId::DynamicFff,
            Self::Ffff => SmuflGlyphId::DynamicFfff,
            Self::Fp => SmuflGlyphId::DynamicFp,
            Self::Fz => SmuflGlyphId::DynamicFz,
            Self::Sf => SmuflGlyphId::DynamicSf,
            Self::Sfp => SmuflGlyphId::DynamicSfp,
            Self::Sfz => SmuflGlyphId::DynamicSfz,
            Self::Sffz => SmuflGlyphId::DynamicSffz,
            Self::Rf => SmuflGlyphId::DynamicRf,
            Self::Rfz => SmuflGlyphId::DynamicRfz,
            Self::Niente => SmuflGlyphId::DynamicNiente,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlWedgeKind {
    Crescendo,
    Diminuendo,
    Stop,
}

impl MusicXmlWedgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Crescendo => "crescendo",
            Self::Diminuendo => "diminuendo",
            Self::Stop => "stop",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "crescendo" => Ok(Self::Crescendo),
            "diminuendo" => Ok(Self::Diminuendo),
            "stop" => Ok(Self::Stop),
            other => Err(SpecError::XmlSyntaxError(format!(
                "未知渐强渐弱记号: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlFermataShape {
    Normal,
    Angled,
    Square,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlFermata {
    pub inverted: bool,
    pub shape: MusicXmlFermataShape,
}

impl MusicXmlFermata {
    pub fn smufl_glyph(&self) -> SmuflGlyphId {
        if self.inverted {
            SmuflGlyphId::FermataBelow
        } else {
            match self.shape {
                MusicXmlFermataShape::Normal => SmuflGlyphId::FermataAbove,
                MusicXmlFermataShape::Angled => SmuflGlyphId::FermataShortAbove,
                MusicXmlFermataShape::Square => SmuflGlyphId::FermataLongAbove,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlLyric {
    pub number: u8,
    pub text: String,
    pub syllabic: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlNote {
    pub pitch: Option<MusicXmlPitch>,
    pub is_chord: bool,
    pub is_grace: bool,
    pub duration_divisions: u64,
    pub note_type: MusicXmlNoteType,
    pub dots: u8,
    pub voice: u8,
    pub staff: u8,
    pub stem_up: Option<bool>,
    pub accidental: Option<MusicXmlAccidental>,
    pub time_modification: Option<MusicXmlTimeModification>,
    pub ties: Vec<MusicXmlTieKind>,
    pub beams: Vec<MusicXmlBeam>,
    pub slurs: Vec<MusicXmlSlur>,
    pub tuplets: Vec<MusicXmlTuplet>,
    pub articulations: Vec<MusicXmlArticulation>,
    pub ornaments: Vec<MusicXmlOrnament>,
    pub fermata: Option<MusicXmlFermata>,
    pub lyrics: Vec<MusicXmlLyric>,
    pub smufl_override_codepoint: Option<u32>,
}

impl MusicXmlNote {
    pub fn resolved_smufl_glyph(&self) -> SmuflGlyphId {
        if self.pitch.is_none() {
            self.note_type.rest_glyph()
        } else {
            self.note_type.notehead_glyph()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlDirectionKind {
    Dynamic(MusicXmlDynamic),
    Wedge { kind: MusicXmlWedgeKind, number: u8 },
    Words(String),
    TempoBpm(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlDirection {
    pub kind: MusicXmlDirectionKind,
    pub staff: u8,
    pub offset_divisions: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicXmlBarStyle {
    Regular,
    LightLight,
    LightHeavy,
    HeavyLight,
    Dashed,
    Dotted,
}

impl MusicXmlBarStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::LightLight => "light-light",
            Self::LightHeavy => "light-heavy",
            Self::HeavyLight => "heavy-light",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        match raw.trim() {
            "regular" => Ok(Self::Regular),
            "light-light" => Ok(Self::LightLight),
            "light-heavy" => Ok(Self::LightHeavy),
            "heavy-light" => Ok(Self::HeavyLight),
            "dashed" => Ok(Self::Dashed),
            "dotted" => Ok(Self::Dotted),
            other => Err(SpecError::XmlSyntaxError(format!(
                "未知小节线样式: {other}"
            ))),
        }
    }

    pub fn smufl_glyph(self) -> SmuflGlyphId {
        match self {
            Self::Regular => SmuflGlyphId::BarlineSingle,
            Self::LightLight => SmuflGlyphId::BarlineDouble,
            Self::LightHeavy => SmuflGlyphId::BarlineFinal,
            Self::HeavyLight => SmuflGlyphId::BarlineReverseFinal,
            Self::Dashed => SmuflGlyphId::BarlineDashed,
            Self::Dotted => SmuflGlyphId::BarlineDotted,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlBarline {
    pub is_left: bool,
    pub style: MusicXmlBarStyle,
    pub repeat_forward: bool,
    pub repeat_backward: bool,
    pub ending_number: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlHarmony {
    pub root_step: PitchStep,
    pub root_alter: i8,
    pub kind: String,
    pub bass_step: Option<PitchStep>,
    pub bass_alter: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicXmlMeasureItem {
    Attributes(MusicXmlAttributes),
    Direction(MusicXmlDirection),
    Harmony(MusicXmlHarmony),
    Note(MusicXmlNote),
    Backup(u64),
    Forward(u64),
    Barline(MusicXmlBarline),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlMeasure {
    pub number: u32,
    pub implicit: bool,
    pub items: Vec<MusicXmlMeasureItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlPartMeta {
    pub id: String,
    pub name: String,
    pub abbreviation: String,
    pub midi_channel: Option<u8>,
    pub midi_program: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlPart {
    pub meta: MusicXmlPartMeta,
    pub measures: Vec<MusicXmlMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlScore {
    pub title: String,
    pub composer: String,
    pub software: String,
    pub smufl_font_profile: SmuflFontProfile,
    pub parts: Vec<MusicXmlPart>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundtripSeverity {
    Info,
    Warning,
    Degraded,
    Error,
}

impl RoundtripSeverity {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Degraded => "降级",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundtripWarningCode {
    GlyphProfileFallback,
    DivisionQuantized,
    DanglingTieStart,
    DanglingTieStop,
    DanglingSlur,
    DanglingTuplet,
    MeasureDurationImbalance,
    ExpressionDropped,
    ExpressionMismatch,
    NoteCountMismatch,
    PitchMismatch,
    DurationMismatch,
    MetadataDropped,
    BarlineMismatch,
    SmuflCodepointMismatch,
}

impl RoundtripWarningCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GlyphProfileFallback => "GLYPH_PROFILE_FALLBACK",
            Self::DivisionQuantized => "DIVISION_QUANTIZED",
            Self::DanglingTieStart => "DANGLING_TIE_START",
            Self::DanglingTieStop => "DANGLING_TIE_STOP",
            Self::DanglingSlur => "DANGLING_SLUR",
            Self::DanglingTuplet => "DANGLING_TUPLET",
            Self::MeasureDurationImbalance => "MEASURE_DURATION_IMBALANCE",
            Self::ExpressionDropped => "EXPRESSION_DROPPED",
            Self::ExpressionMismatch => "EXPRESSION_MISMATCH",
            Self::NoteCountMismatch => "NOTE_COUNT_MISMATCH",
            Self::PitchMismatch => "PITCH_MISMATCH",
            Self::DurationMismatch => "DURATION_MISMATCH",
            Self::MetadataDropped => "METADATA_DROPPED",
            Self::BarlineMismatch => "BARLINE_MISMATCH",
            Self::SmuflCodepointMismatch => "SMUFL_CODEPOINT_MISMATCH",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundtripWarning {
    pub code: RoundtripWarningCode,
    pub severity: RoundtripSeverity,
    pub part_id: Option<String>,
    pub measure_number: Option<u32>,
    pub voice: Option<u8>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DegradationLog {
    entries: Vec<RoundtripWarning>,
}

impl DegradationLog {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, warning: RoundtripWarning) {
        self.entries.push(warning);
    }

    pub fn extend(&mut self, other: &Self) {
        self.entries.extend(other.entries.iter().cloned());
    }

    pub fn entries(&self) -> &[RoundtripWarning] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn count_by_severity(&self, severity: RoundtripSeverity) -> usize {
        self.entries
            .iter()
            .filter(|w| w.severity == severity)
            .count()
    }

    pub fn has_errors(&self) -> bool {
        self.count_by_severity(RoundtripSeverity::Error) > 0
    }

    pub fn is_lossless(&self) -> bool {
        self.count_by_severity(RoundtripSeverity::Error) == 0
            && self.count_by_severity(RoundtripSeverity::Degraded) == 0
    }

    pub fn filter_by_part(&self, part_id: &str) -> Vec<&RoundtripWarning> {
        self.entries
            .iter()
            .filter(|w| w.part_id.as_deref() == Some(part_id))
            .collect()
    }

    pub fn filter_by_code(&self, code: RoundtripWarningCode) -> Vec<&RoundtripWarning> {
        self.entries.iter().filter(|w| w.code == code).collect()
    }

    pub fn format_zh(&self) -> String {
        if self.entries.is_empty() {
            return "无降级或警告记录。".to_string();
        }
        let mut lines = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            let loc_part = entry.part_id.as_deref().unwrap_or("全局");
            let loc_measure = entry
                .measure_number
                .map(|m| format!("第{m}小节"))
                .unwrap_or_else(|| "全曲".to_string());
            lines.push(format!(
                "[{}][{}] {} {} - {}",
                entry.severity.display_name(),
                entry.code.as_str(),
                loc_part,
                loc_measure,
                entry.detail_zh
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOptions {
    pub font_profile: SmuflFontProfile,
    pub emit_smufl_other_notation: bool,
    pub strict_measure_balance: bool,
    pub min_divisions: u64,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            font_profile: SmuflFontProfile::Bravura,
            emit_smufl_other_notation: true,
            strict_measure_balance: true,
            min_divisions: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOptions {
    pub target_font_profile: SmuflFontProfile,
    pub strict_measure_balance: bool,
    pub midi_ppq: u64,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            target_font_profile: SmuflFontProfile::Bravura,
            strict_measure_balance: false,
            midi_ppq: DEFAULT_MIDI_PPQ,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MusicXmlExportOutput {
    pub xml: String,
    pub exported_parts: usize,
    pub exported_measures: usize,
    pub exported_notes: usize,
    pub smufl_glyphs_emitted: usize,
    pub degradation_log: DegradationLog,
}

#[derive(Debug, Clone)]
pub struct MusicXmlImportOutput {
    pub score: MusicXmlScore,
    pub imported_parts: usize,
    pub imported_measures: usize,
    pub imported_notes: usize,
    pub degradation_log: DegradationLog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundtripAuditReport {
    pub is_lossless: bool,
    pub checked_parts: usize,
    pub checked_measures: usize,
    pub checked_notes: usize,
    pub checked_ties: usize,
    pub checked_slurs: usize,
    pub checked_tuplets: usize,
    pub checked_expressions: usize,
    pub warning_count: usize,
    pub degraded_count: usize,
    pub error_count: usize,
    pub degradation_log: DegradationLog,
}

pub fn escape_xml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_xml_attr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn unescape_xml_entities(input: &str) -> Result<String, SpecError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            let mut entity = String::new();
            let mut terminated = false;
            for ec in chars.by_ref() {
                if ec == ';' {
                    terminated = true;
                    break;
                }
                entity.push(ec);
                if entity.len() > 16 {
                    return Err(SpecError::XmlSyntaxError("XML 实体过长".to_string()));
                }
            }
            if !terminated {
                return Err(SpecError::XmlSyntaxError(
                    "XML 实体缺少结束分号".to_string(),
                ));
            }
            match entity.as_str() {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                num if num.starts_with("#x") || num.starts_with("#X") => {
                    let cp = u32::from_str_radix(&num[2..], 16).map_err(|_| {
                        SpecError::XmlSyntaxError(format!("非法十六进制字符实体: &{num};"))
                    })?;
                    let decoded = char::from_u32(cp).ok_or_else(|| {
                        SpecError::XmlSyntaxError(format!("非法 Unicode 码点: U+{cp:04X}"))
                    })?;
                    out.push(decoded);
                }
                num if num.starts_with('#') => {
                    let cp = num[1..].parse::<u32>().map_err(|_| {
                        SpecError::XmlSyntaxError(format!("非法十进制字符实体: &{num};"))
                    })?;
                    let decoded = char::from_u32(cp).ok_or_else(|| {
                        SpecError::XmlSyntaxError(format!("非法 Unicode 码点: U+{cp:04X}"))
                    })?;
                    out.push(decoded);
                }
                other => {
                    return Err(SpecError::XmlSyntaxError(format!(
                        "未知 XML 实体: &{other};"
                    )));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

pub fn validate_measure_duration_balance(
    part_id: &str,
    measure: &MusicXmlMeasure,
    divisions: u64,
    time_sig: MusicXmlTimeSignature,
    strict: bool,
    log: &mut DegradationLog,
) -> Result<(), SpecError> {
    let expected = time_sig.expected_divisions(divisions)?;
    let mut voice_cursors: BTreeMap<u8, u64> = BTreeMap::new();
    let mut voice_max: BTreeMap<u8, u64> = BTreeMap::new();
    let mut global_cursor: u64 = 0;
    let mut last_note_duration: u64 = 0;

    for item in &measure.items {
        match item {
            MusicXmlMeasureItem::Note(note) => {
                if note.is_grace {
                    continue;
                }
                if note.is_chord {
                    let voice_end = voice_cursors.entry(note.voice).or_insert(global_cursor);
                    let target = voice_end.max(&mut global_cursor);
                    let _ = target;
                    let _ = last_note_duration;
                    continue;
                }
                let start = *voice_cursors.get(&note.voice).unwrap_or(&global_cursor);
                let end = start
                    .checked_add(note.duration_divisions)
                    .ok_or(SpecError::DivisionOverflow)?;
                voice_cursors.insert(note.voice, end);
                let max_entry = voice_max.entry(note.voice).or_insert(0);
                if end > *max_entry {
                    *max_entry = end;
                }
                global_cursor = end;
                last_note_duration = note.duration_divisions;
            }
            MusicXmlMeasureItem::Backup(amount) => {
                global_cursor = global_cursor.saturating_sub(*amount);
                for cursor in voice_cursors.values_mut() {
                    *cursor = cursor.saturating_sub(*amount);
                }
            }
            MusicXmlMeasureItem::Forward(amount) => {
                global_cursor = global_cursor
                    .checked_add(*amount)
                    .ok_or(SpecError::DivisionOverflow)?;
                for cursor in voice_cursors.values_mut() {
                    *cursor = cursor
                        .checked_add(*amount)
                        .ok_or(SpecError::DivisionOverflow)?;
                }
            }
            _ => {}
        }
    }

    for (voice, actual) in voice_max {
        if actual != expected {
            if strict {
                return Err(SpecError::MeasureDurationMismatch {
                    part_id: part_id.to_string(),
                    measure_number: measure.number,
                    voice,
                    expected,
                    actual,
                });
            }
            log.push(RoundtripWarning {
                code: RoundtripWarningCode::MeasureDurationImbalance,
                severity: RoundtripSeverity::Warning,
                part_id: Some(part_id.to_string()),
                measure_number: Some(measure.number),
                voice: Some(voice),
                detail_zh: format!(
                    "声部 {voice} 时值总和为 {actual}，与拍号期望值 {expected} 不一致"
                ),
            });
        }
    }
    Ok(())
}

fn check_smufl_and_log(
    registry: &SmuflGlyphRegistry,
    glyph_id: SmuflGlyphId,
    profile: SmuflFontProfile,
    part_id: &str,
    measure_number: u32,
    voice: Option<u8>,
    log: &mut DegradationLog,
) -> Result<(u32, String), SpecError> {
    let (resolved_id, degraded) = registry.resolve_for_profile(glyph_id, profile)?;
    let orig_rec = registry
        .get(glyph_id)
        .ok_or_else(|| SpecError::UnknownSmuflGlyphName(format!("{:?}", glyph_id)))?;
    let res_rec = registry
        .get(resolved_id)
        .ok_or_else(|| SpecError::UnknownSmuflGlyphName(format!("{:?}", resolved_id)))?;
    if degraded {
        log.push(RoundtripWarning {
            code: RoundtripWarningCode::GlyphProfileFallback,
            severity: RoundtripSeverity::Degraded,
            part_id: Some(part_id.to_string()),
            measure_number: Some(measure_number),
            voice,
            detail_zh: format!(
                "字库 {} 不支持 {} ({})，已降级映射至 {} ({})",
                profile.as_str(),
                orig_rec.canonical_name,
                orig_rec.codepoint_hex(),
                res_rec.canonical_name,
                res_rec.codepoint_hex()
            ),
        });
    }
    Ok((res_rec.codepoint, res_rec.canonical_name.to_string()))
}

pub fn export_musicxml_40(
    score: &MusicXmlScore,
    options: &ExportOptions,
) -> Result<MusicXmlExportOutput, SpecError> {
    let registry = SmuflGlyphRegistry::new();
    let mut log = DegradationLog::new();
    let mut seen_part_ids = BTreeSet::new();
    for part in &score.parts {
        if !seen_part_ids.insert(part.meta.id.clone()) {
            return Err(SpecError::DuplicatePartId(part.meta.id.clone()));
        }
    }

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<score-partwise version=\"4.0\">\n");
    xml.push_str("  <work>\n");
    xml.push_str(&format!(
        "    <work-title>{}</work-title>\n",
        escape_xml_text(&score.title)
    ));
    xml.push_str("  </work>\n");
    xml.push_str("  <identification>\n");
    xml.push_str(&format!(
        "    <creator type=\"composer\">{}</creator>\n",
        escape_xml_text(&score.composer)
    ));
    xml.push_str("    <encoding>\n");
    xml.push_str(&format!(
        "      <software>{}</software>\n",
        escape_xml_text(&score.software)
    ));
    xml.push_str(&format!(
        "      <supports element=\"smufl\" type=\"yes\" attribute=\"font\" value=\"{}\"/>\n",
        escape_xml_attr(options.font_profile.as_str())
    ));
    xml.push_str("    </encoding>\n");
    xml.push_str("  </identification>\n");
    xml.push_str("  <part-list>\n");
    for part in &score.parts {
        xml.push_str(&format!(
            "    <score-part id=\"{}\">\n",
            escape_xml_attr(&part.meta.id)
        ));
        xml.push_str(&format!(
            "      <part-name>{}</part-name>\n",
            escape_xml_text(&part.meta.name)
        ));
        if !part.meta.abbreviation.is_empty() {
            xml.push_str(&format!(
                "      <part-abbreviation>{}</part-abbreviation>\n",
                escape_xml_text(&part.meta.abbreviation)
            ));
        }
        if part.meta.midi_channel.is_some() || part.meta.midi_program.is_some() {
            xml.push_str("      <midi-instrument id=\"");
            xml.push_str(&escape_xml_attr(&part.meta.id));
            xml.push_str("-I1\">\n");
            if let Some(ch) = part.meta.midi_channel {
                xml.push_str(&format!("        <midi-channel>{ch}</midi-channel>\n"));
            }
            if let Some(prog) = part.meta.midi_program {
                xml.push_str(&format!("        <midi-program>{prog}</midi-program>\n"));
            }
            xml.push_str("      </midi-instrument>\n");
        }
        xml.push_str("    </score-part>\n");
    }
    xml.push_str("  </part-list>\n");

    let mut exported_measures = 0usize;
    let mut exported_notes = 0usize;
    let mut smufl_glyphs_emitted = 0usize;

    for part in &score.parts {
        xml.push_str(&format!(
            "  <part id=\"{}\">\n",
            escape_xml_attr(&part.meta.id)
        ));
        let mut active_divisions = options.min_divisions.max(1);
        let mut active_time = MusicXmlTimeSignature::new(4, 4)?;

        for measure in &part.measures {
            exported_measures += 1;
            for item in &measure.items {
                if let MusicXmlMeasureItem::Attributes(attrs) = item {
                    if let Some(d) = attrs.divisions {
                        active_divisions = d;
                    }
                    if let Some(t) = attrs.time {
                        active_time = t;
                    }
                }
            }
            validate_measure_duration_balance(
                &part.meta.id,
                measure,
                active_divisions,
                active_time,
                options.strict_measure_balance,
                &mut log,
            )?;

            if measure.implicit {
                xml.push_str(&format!(
                    "    <measure number=\"{}\" implicit=\"yes\">\n",
                    measure.number
                ));
            } else {
                xml.push_str(&format!("    <measure number=\"{}\">\n", measure.number));
            }

            for item in &measure.items {
                match item {
                    MusicXmlMeasureItem::Attributes(attrs) => {
                        xml.push_str("      <attributes>\n");
                        if let Some(div) = attrs.divisions {
                            xml.push_str(&format!("        <divisions>{div}</divisions>\n"));
                        }
                        if let Some(key) = attrs.key {
                            xml.push_str("        <key>\n");
                            xml.push_str(&format!("          <fifths>{}</fifths>\n", key.fifths));
                            let mode = if key.is_minor { "minor" } else { "major" };
                            xml.push_str(&format!("          <mode>{mode}</mode>\n"));
                            xml.push_str("        </key>\n");
                        }
                        if let Some(time) = attrs.time {
                            if time.symbol_common {
                                xml.push_str("        <time symbol=\"common\">\n");
                            } else if time.symbol_cut {
                                xml.push_str("        <time symbol=\"cut\">\n");
                            } else {
                                xml.push_str("        <time>\n");
                            }
                            xml.push_str(&format!("          <beats>{}</beats>\n", time.beats));
                            xml.push_str(&format!(
                                "          <beat-type>{}</beat-type>\n",
                                time.beat_type
                            ));
                            xml.push_str("        </time>\n");
                        }
                        if let Some(staves) = attrs.staves {
                            xml.push_str(&format!("        <staves>{staves}</staves>\n"));
                        }
                        for clef in &attrs.clefs {
                            let _ = check_smufl_and_log(
                                &registry,
                                clef.sign.smufl_glyph(clef.octave_change),
                                options.font_profile,
                                &part.meta.id,
                                measure.number,
                                None,
                                &mut log,
                            )?;
                            xml.push_str(&format!(
                                "        <clef number=\"{}\">\n",
                                clef.staff_number
                            ));
                            xml.push_str(&format!(
                                "          <sign>{}</sign>\n",
                                clef.sign.as_str()
                            ));
                            xml.push_str(&format!("          <line>{}</line>\n", clef.line));
                            if clef.octave_change != 0 {
                                xml.push_str(&format!(
                                    "          <clef-octave-change>{}</clef-octave-change>\n",
                                    clef.octave_change
                                ));
                            }
                            xml.push_str("        </clef>\n");
                        }
                        if let Some(tr) = attrs.transpose {
                            xml.push_str("        <transpose>\n");
                            xml.push_str(&format!(
                                "          <diatonic>{}</diatonic>\n",
                                tr.diatonic
                            ));
                            xml.push_str(&format!(
                                "          <chromatic>{}</chromatic>\n",
                                tr.chromatic
                            ));
                            if tr.octave_change != 0 {
                                xml.push_str(&format!(
                                    "          <octave-change>{}</octave-change>\n",
                                    tr.octave_change
                                ));
                            }
                            xml.push_str("        </transpose>\n");
                        }
                        xml.push_str("      </attributes>\n");
                    }
                    MusicXmlMeasureItem::Direction(dir) => {
                        xml.push_str("      <direction>\n");
                        xml.push_str("        <direction-type>\n");
                        match &dir.kind {
                            MusicXmlDirectionKind::Dynamic(dyn_kind) => {
                                let _ = check_smufl_and_log(
                                    &registry,
                                    dyn_kind.smufl_glyph(),
                                    options.font_profile,
                                    &part.meta.id,
                                    measure.number,
                                    None,
                                    &mut log,
                                )?;
                                xml.push_str("          <dynamics>\n");
                                xml.push_str(&format!("            <{}/>\n", dyn_kind.as_str()));
                                xml.push_str("          </dynamics>\n");
                            }
                            MusicXmlDirectionKind::Wedge { kind, number } => {
                                xml.push_str(&format!(
                                    "          <wedge type=\"{}\" number=\"{}\"/>\n",
                                    kind.as_str(),
                                    number
                                ));
                            }
                            MusicXmlDirectionKind::Words(text) => {
                                xml.push_str(&format!(
                                    "          <words>{}</words>\n",
                                    escape_xml_text(text)
                                ));
                            }
                            MusicXmlDirectionKind::TempoBpm(bpm) => {
                                xml.push_str(&format!("          <words>Tempo={bpm}</words>\n"));
                            }
                        }
                        xml.push_str("        </direction-type>\n");
                        if dir.offset_divisions != 0 {
                            xml.push_str(&format!(
                                "        <offset>{}</offset>\n",
                                dir.offset_divisions
                            ));
                        }
                        xml.push_str(&format!("        <staff>{}</staff>\n", dir.staff));
                        xml.push_str("      </direction>\n");
                    }
                    MusicXmlMeasureItem::Harmony(harm) => {
                        xml.push_str("      <harmony>\n");
                        xml.push_str("        <root>\n");
                        xml.push_str(&format!(
                            "          <root-step>{}</root-step>\n",
                            harm.root_step.as_str()
                        ));
                        if harm.root_alter != 0 {
                            xml.push_str(&format!(
                                "          <root-alter>{}</root-alter>\n",
                                harm.root_alter
                            ));
                        }
                        xml.push_str("        </root>\n");
                        xml.push_str(&format!(
                            "        <kind>{}</kind>\n",
                            escape_xml_text(&harm.kind)
                        ));
                        if let Some(bass_step) = harm.bass_step {
                            xml.push_str("        <bass>\n");
                            xml.push_str(&format!(
                                "          <bass-step>{}</bass-step>\n",
                                bass_step.as_str()
                            ));
                            if harm.bass_alter != 0 {
                                xml.push_str(&format!(
                                    "          <bass-alter>{}</bass-alter>\n",
                                    harm.bass_alter
                                ));
                            }
                            xml.push_str("        </bass>\n");
                        }
                        xml.push_str("      </harmony>\n");
                    }
                    MusicXmlMeasureItem::Note(note) => {
                        exported_notes += 1;
                        xml.push_str("      <note>\n");
                        if note.is_grace {
                            xml.push_str("        <grace/>\n");
                        }
                        if note.is_chord {
                            xml.push_str("        <chord/>\n");
                        }
                        if let Some(pitch) = note.pitch {
                            xml.push_str("        <pitch>\n");
                            xml.push_str(&format!(
                                "          <step>{}</step>\n",
                                pitch.step.as_str()
                            ));
                            if pitch.alter != 0 {
                                xml.push_str(&format!(
                                    "          <alter>{}</alter>\n",
                                    pitch.alter
                                ));
                            }
                            xml.push_str(&format!("          <octave>{}</octave>\n", pitch.octave));
                            xml.push_str("        </pitch>\n");
                        } else {
                            xml.push_str("        <rest/>\n");
                        }
                        if !note.is_grace {
                            xml.push_str(&format!(
                                "        <duration>{}</duration>\n",
                                note.duration_divisions
                            ));
                        }
                        for tie in &note.ties {
                            xml.push_str(&format!("        <tie type=\"{}\"/>\n", tie.as_str()));
                        }
                        xml.push_str(&format!("        <voice>{}</voice>\n", note.voice));
                        xml.push_str(&format!(
                            "        <type>{}</type>\n",
                            note.note_type.as_str()
                        ));
                        for _ in 0..note.dots {
                            xml.push_str("        <dot/>\n");
                        }
                        if let Some(acc) = note.accidental {
                            let _ = check_smufl_and_log(
                                &registry,
                                acc.smufl_glyph(),
                                options.font_profile,
                                &part.meta.id,
                                measure.number,
                                Some(note.voice),
                                &mut log,
                            )?;
                            xml.push_str(&format!(
                                "        <accidental>{}</accidental>\n",
                                acc.as_str()
                            ));
                        }
                        if let Some(tm) = note.time_modification {
                            xml.push_str("        <time-modification>\n");
                            xml.push_str(&format!(
                                "          <actual-notes>{}</actual-notes>\n",
                                tm.actual_notes
                            ));
                            xml.push_str(&format!(
                                "          <normal-notes>{}</normal-notes>\n",
                                tm.normal_notes
                            ));
                            xml.push_str("        </time-modification>\n");
                        }
                        if let Some(stem_up) = note.stem_up {
                            let dir = if stem_up { "up" } else { "down" };
                            xml.push_str(&format!("        <stem>{dir}</stem>\n"));
                        }
                        xml.push_str(&format!("        <staff>{}</staff>\n", note.staff));
                        for beam in &note.beams {
                            xml.push_str(&format!(
                                "        <beam number=\"{}\">{}</beam>\n",
                                beam.number,
                                beam.value.as_str()
                            ));
                        }
                        let glyph_cp = if let Some(override_cp) = note.smufl_override_codepoint {
                            validate_pua_codepoint(override_cp)?;
                            let rec = registry.lookup_codepoint(override_cp)?;
                            check_smufl_and_log(
                                &registry,
                                rec.id,
                                options.font_profile,
                                &part.meta.id,
                                measure.number,
                                Some(note.voice),
                                &mut log,
                            )?
                        } else {
                            check_smufl_and_log(
                                &registry,
                                note.resolved_smufl_glyph(),
                                options.font_profile,
                                &part.meta.id,
                                measure.number,
                                Some(note.voice),
                                &mut log,
                            )?
                        };
                        let has_notations = !note.ties.is_empty()
                            || !note.slurs.is_empty()
                            || !note.tuplets.is_empty()
                            || !note.articulations.is_empty()
                            || !note.ornaments.is_empty()
                            || note.fermata.is_some()
                            || options.emit_smufl_other_notation;
                        if has_notations {
                            xml.push_str("        <notations>\n");
                            for tie in &note.ties {
                                xml.push_str(&format!(
                                    "          <tied type=\"{}\"/>\n",
                                    tie.as_str()
                                ));
                            }
                            for slur in &note.slurs {
                                if let Some(above) = slur.above {
                                    let placement = if above { "above" } else { "below" };
                                    xml.push_str(&format!(
                                        "          <slur type=\"{}\" number=\"{}\" placement=\"{placement}\"/>\n",
                                        slur.kind.as_str(),
                                        slur.number
                                    ));
                                } else {
                                    xml.push_str(&format!(
                                        "          <slur type=\"{}\" number=\"{}\"/>\n",
                                        slur.kind.as_str(),
                                        slur.number
                                    ));
                                }
                            }
                            for tup in &note.tuplets {
                                if let Some(br) = tup.show_bracket {
                                    let flag = if br { "yes" } else { "no" };
                                    xml.push_str(&format!(
                                        "          <tuplet type=\"{}\" number=\"{}\" bracket=\"{flag}\"/>\n",
                                        tup.kind.as_str(),
                                        tup.number
                                    ));
                                } else {
                                    xml.push_str(&format!(
                                        "          <tuplet type=\"{}\" number=\"{}\"/>\n",
                                        tup.kind.as_str(),
                                        tup.number
                                    ));
                                }
                            }
                            if !note.articulations.is_empty() {
                                xml.push_str("          <articulations>\n");
                                for art in &note.articulations {
                                    let _ = check_smufl_and_log(
                                        &registry,
                                        art.smufl_glyph(note.stem_up.unwrap_or(true)),
                                        options.font_profile,
                                        &part.meta.id,
                                        measure.number,
                                        Some(note.voice),
                                        &mut log,
                                    )?;
                                    xml.push_str(&format!("            <{}/>\n", art.as_str()));
                                }
                                xml.push_str("          </articulations>\n");
                            }
                            if !note.ornaments.is_empty() {
                                xml.push_str("          <ornaments>\n");
                                for orn in &note.ornaments {
                                    let _ = check_smufl_and_log(
                                        &registry,
                                        orn.smufl_glyph(),
                                        options.font_profile,
                                        &part.meta.id,
                                        measure.number,
                                        Some(note.voice),
                                        &mut log,
                                    )?;
                                    xml.push_str(&format!("            <{}/>\n", orn.as_str()));
                                }
                                xml.push_str("          </ornaments>\n");
                            }
                            if let Some(fermata) = &note.fermata {
                                let _ = check_smufl_and_log(
                                    &registry,
                                    fermata.smufl_glyph(),
                                    options.font_profile,
                                    &part.meta.id,
                                    measure.number,
                                    Some(note.voice),
                                    &mut log,
                                )?;
                                let kind_str = if fermata.inverted {
                                    "inverted"
                                } else {
                                    "upright"
                                };
                                let shape_str = match fermata.shape {
                                    MusicXmlFermataShape::Normal => "normal",
                                    MusicXmlFermataShape::Angled => "angled",
                                    MusicXmlFermataShape::Square => "square",
                                };
                                xml.push_str(&format!(
                                    "          <fermata type=\"{kind_str}\">{shape_str}</fermata>\n"
                                ));
                            }
                            if options.emit_smufl_other_notation {
                                smufl_glyphs_emitted += 1;
                                xml.push_str(&format!(
                                    "          <other-notation smufl=\"{}\">U+{:04X}</other-notation>\n",
                                    escape_xml_attr(&glyph_cp.1),
                                    glyph_cp.0
                                ));
                            }
                            xml.push_str("        </notations>\n");
                        }
                        for lyric in &note.lyrics {
                            xml.push_str(&format!("        <lyric number=\"{}\">\n", lyric.number));
                            if !lyric.syllabic.is_empty() {
                                xml.push_str(&format!(
                                    "          <syllabic>{}</syllabic>\n",
                                    escape_xml_text(&lyric.syllabic)
                                ));
                            }
                            xml.push_str(&format!(
                                "          <text>{}</text>\n",
                                escape_xml_text(&lyric.text)
                            ));
                            xml.push_str("        </lyric>\n");
                        }
                        xml.push_str("      </note>\n");
                    }
                    MusicXmlMeasureItem::Backup(amount) => {
                        xml.push_str(&format!(
                            "      <backup><duration>{amount}</duration></backup>\n"
                        ));
                    }
                    MusicXmlMeasureItem::Forward(amount) => {
                        xml.push_str(&format!(
                            "      <forward><duration>{amount}</duration></forward>\n"
                        ));
                    }
                    MusicXmlMeasureItem::Barline(bar) => {
                        let _ = check_smufl_and_log(
                            &registry,
                            bar.style.smufl_glyph(),
                            options.font_profile,
                            &part.meta.id,
                            measure.number,
                            None,
                            &mut log,
                        )?;
                        let loc = if bar.is_left { "left" } else { "right" };
                        xml.push_str(&format!("      <barline location=\"{loc}\">\n"));
                        xml.push_str(&format!(
                            "        <bar-style>{}</bar-style>\n",
                            bar.style.as_str()
                        ));
                        if let Some(end_num) = bar.ending_number {
                            xml.push_str(&format!(
                                "        <ending number=\"{end_num}\" type=\"start\"/>\n"
                            ));
                        }
                        if bar.repeat_forward {
                            xml.push_str("        <repeat direction=\"forward\"/>\n");
                        }
                        if bar.repeat_backward {
                            xml.push_str("        <repeat direction=\"backward\"/>\n");
                        }
                        xml.push_str("      </barline>\n");
                    }
                }
            }

            xml.push_str("    </measure>\n");
        }
        xml.push_str("  </part>\n");
    }

    xml.push_str("</score-partwise>\n");

    Ok(MusicXmlExportOutput {
        exported_parts: score.parts.len(),
        exported_measures,
        exported_notes,
        smufl_glyphs_emitted,
        xml,
        degradation_log: log,
    })
}

#[derive(Debug, Clone)]
struct XmlElement {
    name: String,
    attrs: BTreeMap<String, String>,
    text: String,
    children: Vec<XmlElement>,
}

impl XmlElement {
    fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.name == name)
    }

    fn children_named(&self, name: &str) -> Vec<&Self> {
        self.children.iter().filter(|c| c.name == name).collect()
    }

    fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.as_str())
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(|s| s.as_str())
    }
}

fn parse_xml_attributes(raw: &str) -> Result<BTreeMap<String, String>, SpecError> {
    let mut attrs = BTreeMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name = raw[name_start..i].to_string();
        if name.is_empty() {
            return Err(SpecError::XmlSyntaxError("空属性名".to_string()));
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            return Err(SpecError::XmlSyntaxError(format!("属性 {name} 缺少等号")));
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return Err(SpecError::XmlSyntaxError(format!("属性 {name} 缺少引号")));
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            return Err(SpecError::XmlSyntaxError(format!("属性 {name} 引号未闭合")));
        }
        let val = unescape_xml_entities(&raw[val_start..i])?;
        i += 1;
        attrs.insert(name, val);
    }
    Ok(attrs)
}

fn parse_xml_document(xml: &str) -> Result<XmlElement, SpecError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(SpecError::XmlSizeExceeded(xml.len()));
    }
    let mut stack: Vec<XmlElement> = Vec::new();
    let mut root: Option<XmlElement> = None;
    let bytes = xml.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if xml[i..].starts_with("<?") {
                let end = xml[i + 2..]
                    .find("?>")
                    .ok_or_else(|| SpecError::XmlSyntaxError("XML 声明未闭合".to_string()))?;
                i += 2 + end + 2;
                continue;
            }
            if xml[i..].starts_with("<!") {
                let end = xml[i + 2..]
                    .find('>')
                    .ok_or_else(|| SpecError::XmlSyntaxError("XML 声明未闭合".to_string()))?;
                i += 2 + end + 1;
                continue;
            }
            let gt = xml[i + 1..]
                .find('>')
                .ok_or_else(|| SpecError::XmlSyntaxError("XML 标签未闭合".to_string()))?;
            let inside = xml[i + 1..i + 1 + gt].trim();
            i += gt + 2;

            if let Some(closing_name) = inside.strip_prefix('/') {
                let el = stack
                    .pop()
                    .ok_or_else(|| SpecError::XmlSyntaxError("多余的闭合标签".to_string()))?;
                if el.name != closing_name.trim() {
                    return Err(SpecError::XmlSyntaxError(format!(
                        "标签不匹配: 开启 <{}> 闭合 </{}>",
                        el.name,
                        closing_name.trim()
                    )));
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(el);
                } else {
                    root = Some(el);
                }
            } else {
                let self_closing = inside.ends_with('/');
                let body = if self_closing {
                    inside[..inside.len() - 1].trim()
                } else {
                    inside
                };
                let (tag_name, attr_str) = match body.find(|c: char| c.is_ascii_whitespace()) {
                    Some(pos) => (&body[..pos], &body[pos..]),
                    None => (body, ""),
                };
                if tag_name.is_empty() {
                    return Err(SpecError::XmlSyntaxError("空标签名".to_string()));
                }
                let attrs = parse_xml_attributes(attr_str)?;
                let el = XmlElement {
                    name: tag_name.to_string(),
                    attrs,
                    text: String::new(),
                    children: Vec::new(),
                };
                if self_closing {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(el);
                    } else {
                        root = Some(el);
                    }
                } else {
                    stack.push(el);
                    if stack.len() > MAX_XML_DEPTH {
                        return Err(SpecError::XmlDepthExceeded(stack.len()));
                    }
                }
            }
        } else {
            let next_lt = xml[i..].find('<').map(|p| i + p).unwrap_or(xml.len());
            let raw_text = &xml[i..next_lt];
            i = next_lt;
            if let Some(current) = stack.last_mut() {
                let trimmed = raw_text.trim();
                if !trimmed.is_empty() {
                    let unescaped = unescape_xml_entities(trimmed)?;
                    current.text.push_str(&unescaped);
                }
            }
        }
    }

    if !stack.is_empty() {
        return Err(SpecError::XmlSyntaxError(
            "存在未闭合的 XML 标签".to_string(),
        ));
    }
    root.ok_or_else(|| SpecError::MissingRequiredElement("score-partwise".to_string()))
}

fn parse_u64_field(val: &str) -> Result<u64, SpecError> {
    val.trim()
        .parse::<u64>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_i64_field(val: &str) -> Result<i64, SpecError> {
    val.trim()
        .parse::<i64>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_u8_field(val: &str) -> Result<u8, SpecError> {
    val.trim()
        .parse::<u8>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_u16_field(val: &str) -> Result<u16, SpecError> {
    val.trim()
        .parse::<u16>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_u32_field(val: &str) -> Result<u32, SpecError> {
    val.trim()
        .parse::<u32>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_i8_field(val: &str) -> Result<i8, SpecError> {
    val.trim()
        .parse::<i8>()
        .map_err(|_| SpecError::InvalidNumericValue(val.to_string()))
}

fn parse_font_profile(raw: &str) -> SmuflFontProfile {
    match raw.trim() {
        "Petaluma" => SmuflFontProfile::Petaluma,
        "Leland" => SmuflFontProfile::Leland,
        "MinimalFallback" => SmuflFontProfile::MinimalFallback,
        _ => SmuflFontProfile::Bravura,
    }
}

pub fn import_musicxml_40(
    xml: &str,
    options: &ImportOptions,
) -> Result<MusicXmlImportOutput, SpecError> {
    let root = parse_xml_document(xml)?;
    if root.name != "score-partwise" {
        return Err(SpecError::MissingRequiredElement(
            "score-partwise".to_string(),
        ));
    }

    let mut log = DegradationLog::new();
    let title = root
        .child("work")
        .and_then(|w| w.child_text("work-title"))
        .unwrap_or("")
        .to_string();
    let composer = root
        .child("identification")
        .and_then(|id| id.child_text("creator"))
        .unwrap_or("")
        .to_string();
    let software = root
        .child("identification")
        .and_then(|id| id.child("encoding"))
        .and_then(|enc| enc.child_text("software"))
        .unwrap_or("")
        .to_string();
    let font_profile = root
        .child("identification")
        .and_then(|id| id.child("encoding"))
        .and_then(|enc| enc.child("supports"))
        .and_then(|sup| sup.attr("value"))
        .map(parse_font_profile)
        .unwrap_or(options.target_font_profile);

    let part_list = root
        .child("part-list")
        .ok_or_else(|| SpecError::MissingRequiredElement("part-list".to_string()))?;
    let mut part_metas: BTreeMap<String, MusicXmlPartMeta> = BTreeMap::new();
    for sp in part_list.children_named("score-part") {
        let id = sp
            .attr("id")
            .ok_or_else(|| SpecError::MissingRequiredElement("score-part@id".to_string()))?
            .to_string();
        let name = sp.child_text("part-name").unwrap_or("").to_string();
        let abbreviation = sp.child_text("part-abbreviation").unwrap_or("").to_string();
        let midi_inst = sp.child("midi-instrument");
        let midi_channel = midi_inst
            .and_then(|m| m.child_text("midi-channel"))
            .map(parse_u8_field)
            .transpose()?;
        let midi_program = midi_inst
            .and_then(|m| m.child_text("midi-program"))
            .map(parse_u8_field)
            .transpose()?;
        part_metas.insert(
            id.clone(),
            MusicXmlPartMeta {
                id,
                name,
                abbreviation,
                midi_channel,
                midi_program,
            },
        );
    }

    let mut parts = Vec::new();
    let mut imported_measures = 0usize;
    let mut imported_notes = 0usize;

    for part_el in root.children_named("part") {
        let part_id = part_el
            .attr("id")
            .ok_or_else(|| SpecError::MissingRequiredElement("part@id".to_string()))?
            .to_string();
        let meta = part_metas
            .remove(&part_id)
            .unwrap_or_else(|| MusicXmlPartMeta {
                id: part_id.clone(),
                name: part_id.clone(),
                abbreviation: String::new(),
                midi_channel: None,
                midi_program: None,
            });
        let mut measures = Vec::new();
        let mut active_divisions = 1u64;
        let mut active_time = MusicXmlTimeSignature::new(4, 4)?;

        for m_el in part_el.children_named("measure") {
            imported_measures += 1;
            let number = m_el
                .attr("number")
                .map(parse_u32_field)
                .transpose()?
                .unwrap_or(measures.len() as u32 + 1);
            let implicit = m_el.attr("implicit") == Some("yes");
            let mut items = Vec::new();

            for child in &m_el.children {
                match child.name.as_str() {
                    "attributes" => {
                        let divisions = child
                            .child_text("divisions")
                            .map(parse_u64_field)
                            .transpose()?;
                        if let Some(d) = divisions {
                            active_divisions = d;
                        }
                        let key = if let Some(k_el) = child.child("key") {
                            let fifths = k_el
                                .child_text("fifths")
                                .map(parse_i8_field)
                                .transpose()?
                                .unwrap_or(0);
                            let is_minor = k_el.child_text("mode") == Some("minor");
                            Some(MusicXmlKeySignature { fifths, is_minor })
                        } else {
                            None
                        };
                        let time = if let Some(t_el) = child.child("time") {
                            let beats = t_el
                                .child_text("beats")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(4);
                            let beat_type = t_el
                                .child_text("beat-type")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(4);
                            let mut ts = MusicXmlTimeSignature::new(beats, beat_type)?;
                            match t_el.attr("symbol") {
                                Some("common") => ts.symbol_common = true,
                                Some("cut") => ts.symbol_cut = true,
                                _ => {}
                            }
                            active_time = ts;
                            Some(ts)
                        } else {
                            None
                        };
                        let staves = child.child_text("staves").map(parse_u8_field).transpose()?;
                        let mut clefs = Vec::new();
                        for c_el in child.children_named("clef") {
                            let staff_number = c_el
                                .attr("number")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(1);
                            let sign =
                                MusicXmlClefSign::parse(c_el.child_text("sign").unwrap_or("G"))?;
                            let line = c_el
                                .child_text("line")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(2);
                            let octave_change = c_el
                                .child_text("clef-octave-change")
                                .map(parse_i8_field)
                                .transpose()?
                                .unwrap_or(0);
                            clefs.push(MusicXmlClef {
                                staff_number,
                                sign,
                                line,
                                octave_change,
                            });
                        }
                        let transpose = if let Some(tr_el) = child.child("transpose") {
                            Some(MusicXmlTranspose {
                                diatonic: tr_el
                                    .child_text("diatonic")
                                    .map(parse_i8_field)
                                    .transpose()?
                                    .unwrap_or(0),
                                chromatic: tr_el
                                    .child_text("chromatic")
                                    .map(parse_i8_field)
                                    .transpose()?
                                    .unwrap_or(0),
                                octave_change: tr_el
                                    .child_text("octave-change")
                                    .map(parse_i8_field)
                                    .transpose()?
                                    .unwrap_or(0),
                            })
                        } else {
                            None
                        };
                        items.push(MusicXmlMeasureItem::Attributes(MusicXmlAttributes {
                            divisions,
                            key,
                            time,
                            staves,
                            clefs,
                            transpose,
                        }));
                    }
                    "direction" => {
                        let staff = child
                            .child_text("staff")
                            .map(parse_u8_field)
                            .transpose()?
                            .unwrap_or(1);
                        let offset_divisions = child
                            .child_text("offset")
                            .map(parse_i64_field)
                            .transpose()?
                            .unwrap_or(0);
                        if let Some(dt) = child.child("direction-type") {
                            if let Some(dyn_el) = dt.child("dynamics") {
                                if let Some(first_dyn) = dyn_el.children.first() {
                                    let kind = MusicXmlDynamic::parse(&first_dyn.name)?;
                                    items.push(MusicXmlMeasureItem::Direction(MusicXmlDirection {
                                        kind: MusicXmlDirectionKind::Dynamic(kind),
                                        staff,
                                        offset_divisions,
                                    }));
                                }
                            } else if let Some(w_el) = dt.child("wedge") {
                                let kind = MusicXmlWedgeKind::parse(
                                    w_el.attr("type").unwrap_or("crescendo"),
                                )?;
                                let num = w_el
                                    .attr("number")
                                    .map(parse_u8_field)
                                    .transpose()?
                                    .unwrap_or(1);
                                items.push(MusicXmlMeasureItem::Direction(MusicXmlDirection {
                                    kind: MusicXmlDirectionKind::Wedge { kind, number: num },
                                    staff,
                                    offset_divisions,
                                }));
                            } else if let Some(words) = dt.child_text("words") {
                                let kind = if let Some(rest) = words.strip_prefix("Tempo=") {
                                    MusicXmlDirectionKind::TempoBpm(parse_u16_field(rest)?)
                                } else {
                                    MusicXmlDirectionKind::Words(words.to_string())
                                };
                                items.push(MusicXmlMeasureItem::Direction(MusicXmlDirection {
                                    kind,
                                    staff,
                                    offset_divisions,
                                }));
                            }
                        }
                    }
                    "harmony" => {
                        if let Some(root_el) = child.child("root") {
                            let root_step =
                                PitchStep::parse(root_el.child_text("root-step").unwrap_or("C"))?;
                            let root_alter = root_el
                                .child_text("root-alter")
                                .map(parse_i8_field)
                                .transpose()?
                                .unwrap_or(0);
                            let kind = child.child_text("kind").unwrap_or("major").to_string();
                            let (bass_step, bass_alter) = if let Some(b_el) = child.child("bass") {
                                (
                                    Some(PitchStep::parse(
                                        b_el.child_text("bass-step").unwrap_or("C"),
                                    )?),
                                    b_el.child_text("bass-alter")
                                        .map(parse_i8_field)
                                        .transpose()?
                                        .unwrap_or(0),
                                )
                            } else {
                                (None, 0)
                            };
                            items.push(MusicXmlMeasureItem::Harmony(MusicXmlHarmony {
                                root_step,
                                root_alter,
                                kind,
                                bass_step,
                                bass_alter,
                            }));
                        }
                    }
                    "note" => {
                        imported_notes += 1;
                        let is_chord = child.child("chord").is_some();
                        let is_grace = child.child("grace").is_some();
                        let pitch = if let Some(p_el) = child.child("pitch") {
                            let step = PitchStep::parse(p_el.child_text("step").unwrap_or("C"))?;
                            let alter = p_el
                                .child_text("alter")
                                .map(parse_i8_field)
                                .transpose()?
                                .unwrap_or(0);
                            let octave = p_el
                                .child_text("octave")
                                .map(parse_i8_field)
                                .transpose()?
                                .unwrap_or(4);
                            Some(MusicXmlPitch::new(step, alter, octave)?)
                        } else {
                            None
                        };
                        let duration_divisions = if is_grace {
                            0
                        } else {
                            child
                                .child_text("duration")
                                .map(parse_u64_field)
                                .transpose()?
                                .unwrap_or(active_divisions)
                        };
                        let note_type =
                            MusicXmlNoteType::parse(child.child_text("type").unwrap_or("quarter"))?;
                        let dots = child.children_named("dot").len() as u8;
                        let voice = child
                            .child_text("voice")
                            .map(parse_u8_field)
                            .transpose()?
                            .unwrap_or(1);
                        let staff = child
                            .child_text("staff")
                            .map(parse_u8_field)
                            .transpose()?
                            .unwrap_or(1);
                        let stem_up = child.child_text("stem").map(|s| s == "up");
                        let accidental = child
                            .child_text("accidental")
                            .map(MusicXmlAccidental::parse)
                            .transpose()?;
                        let time_modification =
                            if let Some(tm_el) = child.child("time-modification") {
                                let actual = tm_el
                                    .child_text("actual-notes")
                                    .map(parse_u16_field)
                                    .transpose()?
                                    .unwrap_or(3);
                                let normal = tm_el
                                    .child_text("normal-notes")
                                    .map(parse_u16_field)
                                    .transpose()?
                                    .unwrap_or(2);
                                Some(MusicXmlTimeModification::new(actual, normal)?)
                            } else {
                                None
                            };
                        let mut ties = Vec::new();
                        for tie_el in child.children_named("tie") {
                            ties.push(MusicXmlTieKind::parse(
                                tie_el.attr("type").unwrap_or("start"),
                            )?);
                        }
                        let mut beams = Vec::new();
                        for b_el in child.children_named("beam") {
                            let num = b_el
                                .attr("number")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(1);
                            beams.push(MusicXmlBeam {
                                number: num,
                                value: MusicXmlBeamValue::parse(&b_el.text)?,
                            });
                        }
                        let mut slurs = Vec::new();
                        let mut tuplets = Vec::new();
                        let mut articulations = Vec::new();
                        let mut ornaments = Vec::new();
                        let mut fermata = None;
                        let mut smufl_override_codepoint = None;

                        if let Some(not_el) = child.child("notations") {
                            for s_el in not_el.children_named("slur") {
                                let num = s_el
                                    .attr("number")
                                    .map(parse_u8_field)
                                    .transpose()?
                                    .unwrap_or(1);
                                let kind =
                                    MusicXmlTieKind::parse(s_el.attr("type").unwrap_or("start"))?;
                                let above = s_el.attr("placement").map(|p| p == "above");
                                slurs.push(MusicXmlSlur {
                                    number: num,
                                    kind,
                                    above,
                                });
                            }
                            for tup_el in not_el.children_named("tuplet") {
                                let num = tup_el
                                    .attr("number")
                                    .map(parse_u8_field)
                                    .transpose()?
                                    .unwrap_or(1);
                                let kind =
                                    MusicXmlTieKind::parse(tup_el.attr("type").unwrap_or("start"))?;
                                let show_bracket = tup_el.attr("bracket").map(|b| b == "yes");
                                tuplets.push(MusicXmlTuplet {
                                    number: num,
                                    kind,
                                    show_bracket,
                                });
                            }
                            if let Some(art_el) = not_el.child("articulations") {
                                for a in &art_el.children {
                                    articulations.push(MusicXmlArticulation::parse(&a.name)?);
                                }
                            }
                            if let Some(orn_el) = not_el.child("ornaments") {
                                for o in &orn_el.children {
                                    ornaments.push(MusicXmlOrnament::parse(&o.name)?);
                                }
                            }
                            if let Some(f_el) = not_el.child("fermata") {
                                let inverted = f_el.attr("type") == Some("inverted");
                                let shape = match f_el.text.trim() {
                                    "angled" => MusicXmlFermataShape::Angled,
                                    "square" => MusicXmlFermataShape::Square,
                                    _ => MusicXmlFermataShape::Normal,
                                };
                                fermata = Some(MusicXmlFermata { inverted, shape });
                            }
                            if let Some(other_el) = not_el.child("other-notation")
                                && let Some(hex_str) = other_el.text.trim().strip_prefix("U+")
                            {
                                let cp = u32::from_str_radix(hex_str, 16).map_err(|_| {
                                    SpecError::InvalidNumericValue(other_el.text.clone())
                                })?;
                                validate_pua_codepoint(cp)?;
                                smufl_override_codepoint = Some(cp);
                            }
                        }

                        let mut lyrics = Vec::new();
                        for l_el in child.children_named("lyric") {
                            let num = l_el
                                .attr("number")
                                .map(parse_u8_field)
                                .transpose()?
                                .unwrap_or(1);
                            let syllabic = l_el.child_text("syllabic").unwrap_or("").to_string();
                            let text = l_el.child_text("text").unwrap_or("").to_string();
                            lyrics.push(MusicXmlLyric {
                                number: num,
                                text,
                                syllabic,
                            });
                        }

                        items.push(MusicXmlMeasureItem::Note(MusicXmlNote {
                            pitch,
                            is_chord,
                            is_grace,
                            duration_divisions,
                            note_type,
                            dots,
                            voice,
                            staff,
                            stem_up,
                            accidental,
                            time_modification,
                            ties,
                            beams,
                            slurs,
                            tuplets,
                            articulations,
                            ornaments,
                            fermata,
                            lyrics,
                            smufl_override_codepoint,
                        }));
                    }
                    "backup" => {
                        let dur = child
                            .child_text("duration")
                            .map(parse_u64_field)
                            .transpose()?
                            .unwrap_or(0);
                        items.push(MusicXmlMeasureItem::Backup(dur));
                    }
                    "forward" => {
                        let dur = child
                            .child_text("duration")
                            .map(parse_u64_field)
                            .transpose()?
                            .unwrap_or(0);
                        items.push(MusicXmlMeasureItem::Forward(dur));
                    }
                    "barline" => {
                        let is_left = child.attr("location") == Some("left");
                        let style = MusicXmlBarStyle::parse(
                            child.child_text("bar-style").unwrap_or("regular"),
                        )?;
                        let mut repeat_forward = false;
                        let mut repeat_backward = false;
                        for r_el in child.children_named("repeat") {
                            match r_el.attr("direction") {
                                Some("forward") => repeat_forward = true,
                                Some("backward") => repeat_backward = true,
                                _ => {}
                            }
                        }
                        let ending_number = child
                            .child("ending")
                            .and_then(|e| e.attr("number"))
                            .map(parse_u8_field)
                            .transpose()?;
                        items.push(MusicXmlMeasureItem::Barline(MusicXmlBarline {
                            is_left,
                            style,
                            repeat_forward,
                            repeat_backward,
                            ending_number,
                        }));
                    }
                    _ => {}
                }
            }

            validate_measure_duration_balance(
                &meta.id,
                &MusicXmlMeasure {
                    number,
                    implicit,
                    items: items.clone(),
                },
                active_divisions,
                active_time,
                options.strict_measure_balance,
                &mut log,
            )?;

            measures.push(MusicXmlMeasure {
                number,
                implicit,
                items,
            });
        }

        parts.push(MusicXmlPart { meta, measures });
    }

    Ok(MusicXmlImportOutput {
        imported_parts: parts.len(),
        imported_measures,
        imported_notes,
        score: MusicXmlScore {
            title,
            composer,
            software,
            smufl_font_profile: font_profile,
            parts,
        },
        degradation_log: log,
    })
}

pub fn validate_span_integrity(score: &MusicXmlScore) -> DegradationLog {
    let mut log = DegradationLog::new();
    for part in &score.parts {
        let mut open_ties: BTreeMap<(u8, MusicXmlPitch), u32> = BTreeMap::new();
        let mut open_slurs: BTreeMap<(u8, u8), u32> = BTreeMap::new();
        let mut open_tuplets: BTreeMap<(u8, u8), u32> = BTreeMap::new();

        for measure in &part.measures {
            for item in &measure.items {
                if let MusicXmlMeasureItem::Note(note) = item {
                    if let Some(pitch) = note.pitch {
                        for tie in &note.ties {
                            match tie {
                                MusicXmlTieKind::Start => {
                                    open_ties.insert((note.voice, pitch), measure.number);
                                }
                                MusicXmlTieKind::Stop => {
                                    if open_ties.remove(&(note.voice, pitch)).is_none() {
                                        log.push(RoundtripWarning {
                                            code: RoundtripWarningCode::DanglingTieStop,
                                            severity: RoundtripSeverity::Warning,
                                            part_id: Some(part.meta.id.clone()),
                                            measure_number: Some(measure.number),
                                            voice: Some(note.voice),
                                            detail_zh: "检测到缺少起始点的延音线结束标记"
                                                .to_string(),
                                        });
                                    }
                                }
                                MusicXmlTieKind::Continue => {
                                    if !open_ties.contains_key(&(note.voice, pitch)) {
                                        log.push(RoundtripWarning {
                                            code: RoundtripWarningCode::DanglingTieStop,
                                            severity: RoundtripSeverity::Warning,
                                            part_id: Some(part.meta.id.clone()),
                                            measure_number: Some(measure.number),
                                            voice: Some(note.voice),
                                            detail_zh: "检测到缺少起始点的延音线延续标记"
                                                .to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }

                    for slur in &note.slurs {
                        match slur.kind {
                            MusicXmlTieKind::Start => {
                                open_slurs.insert((note.voice, slur.number), measure.number);
                            }
                            MusicXmlTieKind::Stop => {
                                if open_slurs.remove(&(note.voice, slur.number)).is_none() {
                                    log.push(RoundtripWarning {
                                        code: RoundtripWarningCode::DanglingSlur,
                                        severity: RoundtripSeverity::Warning,
                                        part_id: Some(part.meta.id.clone()),
                                        measure_number: Some(measure.number),
                                        voice: Some(note.voice),
                                        detail_zh: format!(
                                            "圆滑线编号 {} 缺少起始标记",
                                            slur.number
                                        ),
                                    });
                                }
                            }
                            MusicXmlTieKind::Continue => {}
                        }
                    }

                    for tup in &note.tuplets {
                        match tup.kind {
                            MusicXmlTieKind::Start => {
                                open_tuplets.insert((note.voice, tup.number), measure.number);
                            }
                            MusicXmlTieKind::Stop => {
                                if open_tuplets.remove(&(note.voice, tup.number)).is_none() {
                                    log.push(RoundtripWarning {
                                        code: RoundtripWarningCode::DanglingTuplet,
                                        severity: RoundtripSeverity::Warning,
                                        part_id: Some(part.meta.id.clone()),
                                        measure_number: Some(measure.number),
                                        voice: Some(note.voice),
                                        detail_zh: format!(
                                            "连音括号编号 {} 缺少起始标记",
                                            tup.number
                                        ),
                                    });
                                }
                            }
                            MusicXmlTieKind::Continue => {}
                        }
                    }
                }
            }
        }

        for ((voice, _), m_num) in open_ties {
            log.push(RoundtripWarning {
                code: RoundtripWarningCode::DanglingTieStart,
                severity: RoundtripSeverity::Warning,
                part_id: Some(part.meta.id.clone()),
                measure_number: Some(m_num),
                voice: Some(voice),
                detail_zh: "存在未闭合的延音线起始标记".to_string(),
            });
        }
        for ((voice, num), m_num) in open_slurs {
            log.push(RoundtripWarning {
                code: RoundtripWarningCode::DanglingSlur,
                severity: RoundtripSeverity::Warning,
                part_id: Some(part.meta.id.clone()),
                measure_number: Some(m_num),
                voice: Some(voice),
                detail_zh: format!("圆滑线编号 {num} 未闭合"),
            });
        }
        for ((voice, num), m_num) in open_tuplets {
            log.push(RoundtripWarning {
                code: RoundtripWarningCode::DanglingTuplet,
                severity: RoundtripSeverity::Warning,
                part_id: Some(part.meta.id.clone()),
                measure_number: Some(m_num),
                voice: Some(voice),
                detail_zh: format!("连音括号编号 {num} 未闭合"),
            });
        }
    }
    log
}

pub fn verify_score_roundtrip(
    original: &MusicXmlScore,
    reimported: &MusicXmlScore,
    initial_log: Option<&DegradationLog>,
) -> RoundtripAuditReport {
    let mut log = DegradationLog::new();
    if let Some(prev) = initial_log {
        log.extend(prev);
    }

    if original.title != reimported.title || original.composer != reimported.composer {
        log.push(RoundtripWarning {
            code: RoundtripWarningCode::MetadataDropped,
            severity: RoundtripSeverity::Warning,
            part_id: None,
            measure_number: None,
            voice: None,
            detail_zh: "乐谱标题或作曲者元数据在往返后不一致".to_string(),
        });
    }

    let mut checked_parts = 0usize;
    let mut checked_measures = 0usize;
    let mut checked_notes = 0usize;
    let mut checked_ties = 0usize;
    let mut checked_slurs = 0usize;
    let mut checked_tuplets = 0usize;
    let mut checked_expressions = 0usize;

    if original.parts.len() != reimported.parts.len() {
        log.push(RoundtripWarning {
            code: RoundtripWarningCode::NoteCountMismatch,
            severity: RoundtripSeverity::Error,
            part_id: None,
            measure_number: None,
            voice: None,
            detail_zh: format!(
                "分部数量不一致: 原始 {} 往返后 {}",
                original.parts.len(),
                reimported.parts.len()
            ),
        });
    }

    for (orig_part, re_part) in original.parts.iter().zip(reimported.parts.iter()) {
        checked_parts += 1;
        if orig_part.measures.len() != re_part.measures.len() {
            log.push(RoundtripWarning {
                code: RoundtripWarningCode::NoteCountMismatch,
                severity: RoundtripSeverity::Error,
                part_id: Some(orig_part.meta.id.clone()),
                measure_number: None,
                voice: None,
                detail_zh: format!(
                    "小节数量不一致: 原始 {} 往返后 {}",
                    orig_part.measures.len(),
                    re_part.measures.len()
                ),
            });
        }

        for (orig_m, re_m) in orig_part.measures.iter().zip(re_part.measures.iter()) {
            checked_measures += 1;
            let orig_notes: Vec<&MusicXmlNote> = orig_m
                .items
                .iter()
                .filter_map(|i| match i {
                    MusicXmlMeasureItem::Note(n) => Some(n),
                    _ => None,
                })
                .collect();
            let re_notes: Vec<&MusicXmlNote> = re_m
                .items
                .iter()
                .filter_map(|i| match i {
                    MusicXmlMeasureItem::Note(n) => Some(n),
                    _ => None,
                })
                .collect();

            if orig_notes.len() != re_notes.len() {
                log.push(RoundtripWarning {
                    code: RoundtripWarningCode::NoteCountMismatch,
                    severity: RoundtripSeverity::Error,
                    part_id: Some(orig_part.meta.id.clone()),
                    measure_number: Some(orig_m.number),
                    voice: None,
                    detail_zh: format!(
                        "音符数量不一致: 原始 {} 往返后 {}",
                        orig_notes.len(),
                        re_notes.len()
                    ),
                });
            }

            for (on, rn) in orig_notes.iter().zip(re_notes.iter()) {
                checked_notes += 1;
                checked_ties += on.ties.len();
                checked_slurs += on.slurs.len();
                checked_tuplets += on.tuplets.len();
                checked_expressions += on.articulations.len() + on.ornaments.len();
                if on.fermata.is_some() {
                    checked_expressions += 1;
                }

                if on.pitch != rn.pitch {
                    log.push(RoundtripWarning {
                        code: RoundtripWarningCode::PitchMismatch,
                        severity: RoundtripSeverity::Error,
                        part_id: Some(orig_part.meta.id.clone()),
                        measure_number: Some(orig_m.number),
                        voice: Some(on.voice),
                        detail_zh: "音符音高在往返后发生偏移".to_string(),
                    });
                }
                if on.duration_divisions != rn.duration_divisions
                    || on.note_type != rn.note_type
                    || on.dots != rn.dots
                    || on.time_modification != rn.time_modification
                {
                    log.push(RoundtripWarning {
                        code: RoundtripWarningCode::DurationMismatch,
                        severity: RoundtripSeverity::Error,
                        part_id: Some(orig_part.meta.id.clone()),
                        measure_number: Some(orig_m.number),
                        voice: Some(on.voice),
                        detail_zh: "音符时值或连音比例在往返后不一致".to_string(),
                    });
                }
                if on.ties != rn.ties
                    || on.slurs != rn.slurs
                    || on.tuplets != rn.tuplets
                    || on.articulations != rn.articulations
                    || on.ornaments != rn.ornaments
                    || on.fermata != rn.fermata
                {
                    log.push(RoundtripWarning {
                        code: RoundtripWarningCode::ExpressionMismatch,
                        severity: RoundtripSeverity::Error,
                        part_id: Some(orig_part.meta.id.clone()),
                        measure_number: Some(orig_m.number),
                        voice: Some(on.voice),
                        detail_zh: "连音线、圆滑线或表情记号在往返后不一致".to_string(),
                    });
                }
                if let Some(orig_cp) = on.smufl_override_codepoint
                    && rn.smufl_override_codepoint != Some(orig_cp)
                {
                    log.push(RoundtripWarning {
                        code: RoundtripWarningCode::SmuflCodepointMismatch,
                        severity: RoundtripSeverity::Degraded,
                        part_id: Some(orig_part.meta.id.clone()),
                        measure_number: Some(orig_m.number),
                        voice: Some(on.voice),
                        detail_zh: format!("SMuFL 覆写码点 U+{orig_cp:04X} 在往返后变更或被回退"),
                    });
                }
            }

            let orig_bars: Vec<&MusicXmlBarline> = orig_m
                .items
                .iter()
                .filter_map(|i| match i {
                    MusicXmlMeasureItem::Barline(b) => Some(b),
                    _ => None,
                })
                .collect();
            let re_bars: Vec<&MusicXmlBarline> = re_m
                .items
                .iter()
                .filter_map(|i| match i {
                    MusicXmlMeasureItem::Barline(b) => Some(b),
                    _ => None,
                })
                .collect();
            if orig_bars != re_bars {
                log.push(RoundtripWarning {
                    code: RoundtripWarningCode::BarlineMismatch,
                    severity: RoundtripSeverity::Warning,
                    part_id: Some(orig_part.meta.id.clone()),
                    measure_number: Some(orig_m.number),
                    voice: None,
                    detail_zh: "小节线或反复记号在往返后不一致".to_string(),
                });
            }
        }
    }

    let span_log = validate_span_integrity(reimported);
    log.extend(&span_log);

    let warning_count = log.count_by_severity(RoundtripSeverity::Warning);
    let degraded_count = log.count_by_severity(RoundtripSeverity::Degraded);
    let error_count = log.count_by_severity(RoundtripSeverity::Error);
    let is_lossless = error_count == 0 && degraded_count == 0;

    RoundtripAuditReport {
        is_lossless,
        checked_parts,
        checked_measures,
        checked_notes,
        checked_ties,
        checked_slurs,
        checked_tuplets,
        checked_expressions,
        warning_count,
        degraded_count,
        error_count,
        degradation_log: log,
    }
}

pub fn run_musicxml_smufl_roundtrip(
    score: &MusicXmlScore,
    export_opts: &ExportOptions,
    import_opts: &ImportOptions,
) -> Result<
    (
        MusicXmlExportOutput,
        MusicXmlImportOutput,
        RoundtripAuditReport,
    ),
    SpecError,
> {
    let exported = export_musicxml_40(score, export_opts)?;
    let imported = import_musicxml_40(&exported.xml, import_opts)?;
    let mut combined_log = DegradationLog::new();
    combined_log.extend(&exported.degradation_log);
    combined_log.extend(&imported.degradation_log);
    let audit = verify_score_roundtrip(score, &imported.score, Some(&combined_log));
    Ok((exported, imported, audit))
}

#[cfg(test)]
mod tests;
