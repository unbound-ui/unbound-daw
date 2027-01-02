use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_CLEF_SCALE_RATIO: f64 = 0.66;
const MAX_CLEF_SCALE_RATIO: f64 = 0.75;
const DEFAULT_MID_MEASURE_SCALE: f64 = 0.70;
const DEFAULT_CAUTIONARY_SCALE: f64 = 0.72;
const NORMAL_CLEF_SCALE: f64 = 1.0;
const DEFAULT_STAFF_LINE_COUNT: u8 = 5;
const DEFAULT_STAFF_LINE_SPACING_SP: f64 = 1.0;
const DEFAULT_BASE_CLEF_WIDTH_SP: f64 = 2.6;
const DEFAULT_BASE_CLEF_HEIGHT_SP: f64 = 4.0;
const DEFAULT_PRE_CLEF_PADDING_SP: f64 = 0.75;
const DEFAULT_POST_CLEF_PADDING_SP: f64 = 0.85;
const DEFAULT_BARLINE_AVOIDANCE_SP: f64 = 0.60;
const DEFAULT_CAUTIONARY_BARLINE_GAP_SP: f64 = 0.50;
const DEFAULT_NOTEHEAD_WIDTH_SP: f64 = 1.30;
const DEFAULT_LEDGER_OVERHANG_SP: f64 = 0.35;
const MAX_REASONABLE_LEDGER_LINES: u32 = 8;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_KEY_FIFTHS: i8 = -7;
const MAX_KEY_FIFTHS: i8 = 7;

#[derive(Debug, Clone, PartialEq)]
pub enum ClefChangeError {
    InvalidScaleRatio { value: f64, label: String },
    InvalidSpacingValue { value: f64, label: String },
    InvalidMeasureIndex { measure: u32 },
    InvalidSystemIndex { system: u32 },
    InvalidTickPosition { tick: u64, measure_length: u64 },
    InvalidMidiPitch { midi: u8 },
    InvalidKeySignatureFifths { fifths: i8 },
    InvalidOctaveValue { octave: i8 },
    DuplicateClefChangeId { id: u64 },
    DuplicateNoteId { id: u64 },
    MissingMeasureDefinition { measure: u32 },
    MissingSystemDefinition { system: u32 },
    InvalidClefBounds { width: f64, height: f64 },
    EmptyNoteList,
    InvalidBarlineCoordinate { x: f64 },
    InconsistentSystemOrder { previous: u32, current: u32 },
    InvalidStaffLineSpacing { value: f64 },
    InvalidNoteheadWidth { value: f64 },
    InvalidLedgerOverhang { value: f64 },
    InvalidDiatonicInput { value: i32 },
    UnsupportedAccidentalTransition { detail: String },
}

impl fmt::Display for ClefChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleRatio { value, label } => {
                write!(
                    f,
                    "{} 缩放比例无效：当前值 {:.4}，允许范围为 {:.2} 至 {:.2}",
                    label, value, MIN_CLEF_SCALE_RATIO, MAX_CLEF_SCALE_RATIO
                )
            }
            Self::InvalidSpacingValue { value, label } => {
                write!(f, "{} 间距值无效：{}（必须为有限非负数）", label, value)
            }
            Self::InvalidMeasureIndex { measure } => {
                write!(f, "小节编号无效：{}（小节编号必须从 1 开始）", measure)
            }
            Self::InvalidSystemIndex { system } => {
                write!(f, "谱表行编号无效：{}（行编号必须从 1 开始）", system)
            }
            Self::InvalidTickPosition {
                tick,
                measure_length,
            } => {
                write!(
                    f,
                    "节拍位置超出小节范围：当前 tick={}，小节总长度={}",
                    tick, measure_length
                )
            }
            Self::InvalidMidiPitch { midi } => {
                write!(f, "MIDI 音高无效：{}（允许范围为 0 至 127）", midi)
            }
            Self::InvalidKeySignatureFifths { fifths } => {
                write!(f, "调号升降号数量无效：{}（允许范围为 -7 至 +7）", fifths)
            }
            Self::InvalidOctaveValue { octave } => {
                write!(f, "八度值无效：{}（允许范围为 -1 至 9）", octave)
            }
            Self::DuplicateClefChangeId { id } => {
                write!(f, "谱号切换事件标识重复：{}", id)
            }
            Self::DuplicateNoteId { id } => {
                write!(f, "音符标识重复：{}", id)
            }
            Self::MissingMeasureDefinition { measure } => {
                write!(f, "未找到小节 {} 的定义信息", measure)
            }
            Self::MissingSystemDefinition { system } => {
                write!(f, "未找到谱表行 {} 的定义信息", system)
            }
            Self::InvalidClefBounds { width, height } => {
                write!(
                    f,
                    "谱号基准尺寸无效：宽度={}，高度={}（必须为有限正数）",
                    width, height
                )
            }
            Self::EmptyNoteList => write!(f, "音符列表为空，无法执行重算"),
            Self::InvalidBarlineCoordinate { x } => {
                write!(f, "小节线横坐标无效：{}（必须为有限值）", x)
            }
            Self::InconsistentSystemOrder { previous, current } => {
                write!(
                    f,
                    "谱表行顺序不一致：前序小节位于行 {}，当前小节位于行 {}",
                    previous, current
                )
            }
            Self::InvalidStaffLineSpacing { value } => {
                write!(f, "五线谱线距无效：{}（必须为有限正数）", value)
            }
            Self::InvalidNoteheadWidth { value } => {
                write!(f, "符头宽度无效：{}（必须为有限正数）", value)
            }
            Self::InvalidLedgerOverhang { value } => {
                write!(f, "加线外延长度无效：{}（必须为有限非负数）", value)
            }
            Self::InvalidDiatonicInput { value } => {
                write!(f, "自然音级索引无效：{}", value)
            }
            Self::UnsupportedAccidentalTransition { detail } => {
                write!(f, "不支持的变音记号转换：{}", detail)
            }
        }
    }
}

impl Error for ClefChangeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl ClefKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
        }
    }

    pub fn symbol_code(self) -> &'static str {
        match self {
            Self::Treble => "G2",
            Self::Bass => "F4",
            Self::Alto => "C3",
            Self::Tenor => "C4",
        }
    }

    pub fn reference_line_index(self) -> i32 {
        match self {
            Self::Treble => 2,
            Self::Bass => 4,
            Self::Alto => 3,
            Self::Tenor => 4,
        }
    }

    pub fn reference_staff_step(self) -> i32 {
        (self.reference_line_index() - 1) * 2
    }

    pub fn reference_diatonic_index(self) -> i32 {
        match self {
            Self::Treble => 32,
            Self::Bass => 24,
            Self::Alto => 28,
            Self::Tenor => 28,
        }
    }

    pub fn bottom_line_diatonic_index(self) -> i32 {
        self.reference_diatonic_index() - self.reference_staff_step()
    }

    pub fn top_line_diatonic_index(self) -> i32 {
        self.bottom_line_diatonic_index() + 8
    }

    pub fn middle_line_diatonic_index(self) -> i32 {
        self.bottom_line_diatonic_index() + 4
    }

    pub fn middle_c_staff_step(self) -> i32 {
        28 - self.bottom_line_diatonic_index()
    }

    pub fn base_width_sp(self) -> f64 {
        match self {
            Self::Treble => 2.65,
            Self::Bass => 2.45,
            Self::Alto => 2.55,
            Self::Tenor => 2.55,
        }
    }

    pub fn base_height_sp(self) -> f64 {
        match self {
            Self::Treble => 6.40,
            Self::Bass => 3.20,
            Self::Alto => 4.00,
            Self::Tenor => 4.00,
        }
    }

    pub fn key_signature_sharp_steps(self) -> [i32; 7] {
        match self {
            Self::Treble => [8, 5, 9, 6, 3, 7, 4],
            Self::Bass => [6, 3, 7, 4, 1, 5, 2],
            Self::Alto => [7, 4, 8, 5, 2, 6, 3],
            Self::Tenor => [2, 6, 3, 7, 4, 8, 5],
        }
    }

    pub fn key_signature_flat_steps(self) -> [i32; 7] {
        match self {
            Self::Treble => [4, 7, 3, 6, 2, 5, 1],
            Self::Bass => [2, 5, 1, 4, 0, 3, -1],
            Self::Alto => [3, 6, 2, 5, 1, 4, 0],
            Self::Tenor => [5, 8, 4, 7, 3, 6, 2],
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Treble, Self::Bass, Self::Alto, Self::Tenor]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveShift {
    None,
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
}

impl OctaveShift {
    pub fn diatonic_offset(self) -> i32 {
        match self {
            Self::None => 0,
            Self::OttavaAlta => 7,
            Self::OttavaBassa => -7,
            Self::QuindicesimaAlta => 14,
            Self::QuindicesimaBassa => -14,
        }
    }

    pub fn semitone_offset(self) -> i32 {
        match self {
            Self::None => 0,
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无八度移位",
            Self::OttavaAlta => "高八度 (8va)",
            Self::OttavaBassa => "低八度 (8vb)",
            Self::QuindicesimaAlta => "高十五度 (15ma)",
            Self::QuindicesimaBassa => "低十五度 (15mb)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefSpec {
    pub kind: ClefKind,
    pub octave_shift: OctaveShift,
}

impl ClefSpec {
    pub fn new(kind: ClefKind) -> Self {
        Self {
            kind,
            octave_shift: OctaveShift::None,
        }
    }

    pub fn with_octave_shift(kind: ClefKind, octave_shift: OctaveShift) -> Self {
        Self { kind, octave_shift }
    }

    pub fn effective_bottom_line_diatonic(self) -> i32 {
        self.kind.bottom_line_diatonic_index() + self.octave_shift.diatonic_offset()
    }

    pub fn effective_top_line_diatonic(self) -> i32 {
        self.kind.top_line_diatonic_index() + self.octave_shift.diatonic_offset()
    }

    pub fn effective_reference_diatonic(self) -> i32 {
        self.kind.reference_diatonic_index() + self.octave_shift.diatonic_offset()
    }

    pub fn staff_step_for_diatonic(self, diatonic_index: i32) -> i32 {
        diatonic_index - self.effective_bottom_line_diatonic()
    }

    pub fn diatonic_for_staff_step(self, staff_step: i32) -> i32 {
        self.effective_bottom_line_diatonic() + staff_step
    }

    pub fn is_same_visual_clef(self, other: Self) -> bool {
        self.kind == other.kind && self.octave_shift == other.octave_shift
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    pub fn diatonic_offset(self) -> i32 {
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

    pub fn semitone_offset(self) -> i32 {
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

    pub fn from_diatonic_offset(offset: i32) -> Result<Self, ClefChangeError> {
        let normalized = offset.rem_euclid(7);
        match normalized {
            0 => Ok(Self::C),
            1 => Ok(Self::D),
            2 => Ok(Self::E),
            3 => Ok(Self::F),
            4 => Ok(Self::G),
            5 => Ok(Self::A),
            6 => Ok(Self::B),
            other => Err(ClefChangeError::InvalidDiatonicInput { value: other }),
        }
    }

    pub fn symbol(self) -> &'static str {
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
pub enum AccidentalKind {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalKind {
    pub fn semitone_delta(self) -> i32 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn glyph_symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "n",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降号",
            Self::Flat => "降号",
            Self::Natural => "还原号",
            Self::Sharp => "升号",
            Self::DoubleSharp => "重升号",
        }
    }

    pub fn width_sp(self) -> f64 {
        match self {
            Self::DoubleFlat => 1.55,
            Self::Flat => 0.90,
            Self::Natural => 0.72,
            Self::Sharp => 0.95,
            Self::DoubleSharp => 1.00,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub letter: PitchLetter,
    pub octave: i8,
    pub accidental: AccidentalKind,
}

impl DiatonicPitch {
    pub fn new(
        letter: PitchLetter,
        octave: i8,
        accidental: AccidentalKind,
    ) -> Result<Self, ClefChangeError> {
        if !(-1..=9).contains(&octave) {
            return Err(ClefChangeError::InvalidOctaveValue { octave });
        }
        Ok(Self {
            letter,
            octave,
            accidental,
        })
    }

    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.diatonic_offset()
    }

    pub fn to_midi(self) -> Result<u8, ClefChangeError> {
        let raw = (i32::from(self.octave) + 1) * 12
            + self.letter.semitone_offset()
            + self.accidental.semitone_delta();
        if !(0..=i32::from(MAX_MIDI_PITCH)).contains(&raw) {
            return Err(ClefChangeError::InvalidMidiPitch {
                midi: raw.clamp(0, 255) as u8,
            });
        }
        Ok(raw as u8)
    }

    pub fn from_midi_with_preference(
        midi: u8,
        prefer_flats: bool,
    ) -> Result<Self, ClefChangeError> {
        if midi > MAX_MIDI_PITCH {
            return Err(ClefChangeError::InvalidMidiPitch { midi });
        }
        let octave = (i32::from(midi) / 12 - 1) as i8;
        let pc = midi % 12;
        let (letter, accidental) = match (pc, prefer_flats) {
            (0, _) => (PitchLetter::C, AccidentalKind::Natural),
            (1, false) => (PitchLetter::C, AccidentalKind::Sharp),
            (1, true) => (PitchLetter::D, AccidentalKind::Flat),
            (2, _) => (PitchLetter::D, AccidentalKind::Natural),
            (3, false) => (PitchLetter::D, AccidentalKind::Sharp),
            (3, true) => (PitchLetter::E, AccidentalKind::Flat),
            (4, _) => (PitchLetter::E, AccidentalKind::Natural),
            (5, _) => (PitchLetter::F, AccidentalKind::Natural),
            (6, false) => (PitchLetter::F, AccidentalKind::Sharp),
            (6, true) => (PitchLetter::G, AccidentalKind::Flat),
            (7, _) => (PitchLetter::G, AccidentalKind::Natural),
            (8, false) => (PitchLetter::G, AccidentalKind::Sharp),
            (8, true) => (PitchLetter::A, AccidentalKind::Flat),
            (9, _) => (PitchLetter::A, AccidentalKind::Natural),
            (10, false) => (PitchLetter::A, AccidentalKind::Sharp),
            (10, true) => (PitchLetter::B, AccidentalKind::Flat),
            (11, _) => (PitchLetter::B, AccidentalKind::Natural),
            _ => (PitchLetter::C, AccidentalKind::Natural),
        };
        Self::new(letter, octave, accidental)
    }

    pub fn label(self) -> String {
        format!(
            "{}{}{}",
            self.letter.symbol(),
            match self.accidental {
                AccidentalKind::Natural => "",
                other => other.glyph_symbol(),
            },
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, ClefChangeError> {
        if !(MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&fifths) {
            return Err(ClefChangeError::InvalidKeySignatureFifths { fifths });
        }
        Ok(Self { fifths })
    }

    pub fn c_major() -> Self {
        Self { fifths: 0 }
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn prefers_flats(self) -> bool {
        self.fifths < 0
    }

    pub fn default_accidental_for_letter(self, letter: PitchLetter) -> AccidentalKind {
        let sharp_order = [
            PitchLetter::F,
            PitchLetter::C,
            PitchLetter::G,
            PitchLetter::D,
            PitchLetter::A,
            PitchLetter::E,
            PitchLetter::B,
        ];
        let flat_order = [
            PitchLetter::B,
            PitchLetter::E,
            PitchLetter::A,
            PitchLetter::D,
            PitchLetter::G,
            PitchLetter::C,
            PitchLetter::F,
        ];
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order.iter().take(count).any(|&item| item == letter) {
                return AccidentalKind::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if flat_order.iter().take(count).any(|&item| item == letter) {
                return AccidentalKind::Flat;
            }
        }
        AccidentalKind::Natural
    }

    pub fn glyph_positions_for_clef(self, clef: ClefKind) -> Vec<KeySigGlyphPos> {
        let sharp_order = [
            PitchLetter::F,
            PitchLetter::C,
            PitchLetter::G,
            PitchLetter::D,
            PitchLetter::A,
            PitchLetter::E,
            PitchLetter::B,
        ];
        let flat_order = [
            PitchLetter::B,
            PitchLetter::E,
            PitchLetter::A,
            PitchLetter::D,
            PitchLetter::G,
            PitchLetter::C,
            PitchLetter::F,
        ];
        let mut out = Vec::new();
        if self.fifths > 0 {
            let steps = clef.key_signature_sharp_steps();
            let count = self.fifths as usize;
            for idx in 0..count {
                out.push(KeySigGlyphPos {
                    letter: sharp_order[idx],
                    accidental: AccidentalKind::Sharp,
                    staff_step: steps[idx],
                });
            }
        } else if self.fifths < 0 {
            let steps = clef.key_signature_flat_steps();
            let count = (-self.fifths) as usize;
            for idx in 0..count {
                out.push(KeySigGlyphPos {
                    letter: flat_order[idx],
                    accidental: AccidentalKind::Flat,
                    staff_step: steps[idx],
                });
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySigGlyphPos {
    pub letter: PitchLetter,
    pub accidental: AccidentalKind,
    pub staff_step: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefPlacementRole {
    SystemStart,
    MidMeasure,
    CautionaryEndOfLine,
}

impl ClefPlacementRole {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::SystemStart => "行首主谱号",
            Self::MidMeasure => "小节内临时谱号",
            Self::CautionaryEndOfLine => "行尾预警谱号",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeScaleConfig {
    pub mid_measure_scale: f64,
    pub cautionary_scale: f64,
    pub staff_line_spacing_sp: f64,
    pub base_clef_width_sp: f64,
    pub base_clef_height_sp: f64,
    pub pre_clef_padding_sp: f64,
    pub post_clef_padding_sp: f64,
    pub barline_avoidance_sp: f64,
    pub cautionary_barline_gap_sp: f64,
    pub notehead_width_sp: f64,
    pub ledger_overhang_sp: f64,
    pub emit_courtesy_accidentals_after_clef: bool,
    pub restate_key_signature_on_cautionary: bool,
}

impl Default for ClefChangeScaleConfig {
    fn default() -> Self {
        Self {
            mid_measure_scale: DEFAULT_MID_MEASURE_SCALE,
            cautionary_scale: DEFAULT_CAUTIONARY_SCALE,
            staff_line_spacing_sp: DEFAULT_STAFF_LINE_SPACING_SP,
            base_clef_width_sp: DEFAULT_BASE_CLEF_WIDTH_SP,
            base_clef_height_sp: DEFAULT_BASE_CLEF_HEIGHT_SP,
            pre_clef_padding_sp: DEFAULT_PRE_CLEF_PADDING_SP,
            post_clef_padding_sp: DEFAULT_POST_CLEF_PADDING_SP,
            barline_avoidance_sp: DEFAULT_BARLINE_AVOIDANCE_SP,
            cautionary_barline_gap_sp: DEFAULT_CAUTIONARY_BARLINE_GAP_SP,
            notehead_width_sp: DEFAULT_NOTEHEAD_WIDTH_SP,
            ledger_overhang_sp: DEFAULT_LEDGER_OVERHANG_SP,
            emit_courtesy_accidentals_after_clef: true,
            restate_key_signature_on_cautionary: false,
        }
    }
}

impl ClefChangeScaleConfig {
    pub fn validate(&self) -> Result<(), ClefChangeError> {
        validate_scale(self.mid_measure_scale, "小节内临时谱号")?;
        validate_scale(self.cautionary_scale, "行尾预警谱号")?;
        if !self.staff_line_spacing_sp.is_finite() || self.staff_line_spacing_sp <= 0.0 {
            return Err(ClefChangeError::InvalidStaffLineSpacing {
                value: self.staff_line_spacing_sp,
            });
        }
        if !self.base_clef_width_sp.is_finite()
            || self.base_clef_width_sp <= 0.0
            || !self.base_clef_height_sp.is_finite()
            || self.base_clef_height_sp <= 0.0
        {
            return Err(ClefChangeError::InvalidClefBounds {
                width: self.base_clef_width_sp,
                height: self.base_clef_height_sp,
            });
        }
        validate_non_negative(self.pre_clef_padding_sp, "谱号前置留白")?;
        validate_non_negative(self.post_clef_padding_sp, "谱号后置留白")?;
        validate_non_negative(self.barline_avoidance_sp, "前置小节线避让间距")?;
        validate_non_negative(self.cautionary_barline_gap_sp, "行尾预警小节线间距")?;
        if !self.notehead_width_sp.is_finite() || self.notehead_width_sp <= 0.0 {
            return Err(ClefChangeError::InvalidNoteheadWidth {
                value: self.notehead_width_sp,
            });
        }
        if !self.ledger_overhang_sp.is_finite() || self.ledger_overhang_sp < 0.0 {
            return Err(ClefChangeError::InvalidLedgerOverhang {
                value: self.ledger_overhang_sp,
            });
        }
        Ok(())
    }

    pub fn scale_for_role(&self, role: ClefPlacementRole) -> f64 {
        match role {
            ClefPlacementRole::SystemStart => NORMAL_CLEF_SCALE,
            ClefPlacementRole::MidMeasure => self.mid_measure_scale,
            ClefPlacementRole::CautionaryEndOfLine => self.cautionary_scale,
        }
    }

    pub fn scaled_clef_dimensions(&self, clef: ClefKind, role: ClefPlacementRole) -> (f64, f64) {
        let scale = self.scale_for_role(role);
        (clef.base_width_sp() * scale, clef.base_height_sp() * scale)
    }

    pub fn total_mid_measure_footprint_sp(&self, clef: ClefKind) -> f64 {
        let (width, _) = self.scaled_clef_dimensions(clef, ClefPlacementRole::MidMeasure);
        self.pre_clef_padding_sp + self.barline_avoidance_sp + width + self.post_clef_padding_sp
    }

    pub fn total_cautionary_footprint_sp(&self, clef: ClefKind) -> f64 {
        let (width, _) = self.scaled_clef_dimensions(clef, ClefPlacementRole::CautionaryEndOfLine);
        self.pre_clef_padding_sp + width + self.cautionary_barline_gap_sp
    }

    pub fn ledger_line_total_width_sp(&self) -> f64 {
        self.notehead_width_sp + self.ledger_overhang_sp * 2.0
    }
}

fn validate_scale(value: f64, label: &str) -> Result<(), ClefChangeError> {
    if !value.is_finite() || value < MIN_CLEF_SCALE_RATIO || value > MAX_CLEF_SCALE_RATIO {
        return Err(ClefChangeError::InvalidScaleRatio {
            value,
            label: label.to_string(),
        });
    }
    Ok(())
}

fn validate_non_negative(value: f64, label: &str) -> Result<(), ClefChangeError> {
    if !value.is_finite() || value < 0.0 {
        return Err(ClefChangeError::InvalidSpacingValue {
            value,
            label: label.to_string(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn from_staff_step(staff_step: i32) -> Self {
        if staff_step < 4 { Self::Up } else { Self::Down }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Up => "符干向上",
            Self::Down => "符干向下",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LedgerLineSpec {
    pub staff_step: i32,
    pub y_offset_sp: f64,
    pub width_sp: f64,
    pub is_above: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteStaffCoord {
    pub clef: ClefSpec,
    pub staff_step: i32,
    pub y_offset_sp: f64,
    pub center_offset_sp: f64,
    pub ledger_lines_above: u32,
    pub ledger_lines_below: u32,
    pub ledger_lines: Vec<LedgerLineSpec>,
    pub stem_direction: StemDirection,
    pub is_on_line: bool,
    pub exceeds_ledger_comfort: bool,
}

pub fn compute_note_staff_coord(
    pitch: DiatonicPitch,
    clef: ClefSpec,
    config: &ClefChangeScaleConfig,
) -> NoteStaffCoord {
    let diatonic = pitch.diatonic_index();
    let staff_step = clef.staff_step_for_diatonic(diatonic);
    let spacing = config.staff_line_spacing_sp;
    let y_offset_sp = f64::from(staff_step) * 0.5 * spacing;
    let center_offset_sp = f64::from(staff_step - 4) * 0.5 * spacing;
    let ledger_width = config.ledger_line_total_width_sp();
    let mut ledger_lines = Vec::new();
    let mut above = 0_u32;
    let mut below = 0_u32;

    if staff_step >= 10 {
        let mut step = 10;
        while step <= staff_step {
            ledger_lines.push(LedgerLineSpec {
                staff_step: step,
                y_offset_sp: f64::from(step) * 0.5 * spacing,
                width_sp: ledger_width,
                is_above: true,
            });
            above += 1;
            step += 2;
        }
    } else if staff_step <= -2 {
        let mut step = -2;
        while step >= staff_step {
            ledger_lines.push(LedgerLineSpec {
                staff_step: step,
                y_offset_sp: f64::from(step) * 0.5 * spacing,
                width_sp: ledger_width,
                is_above: false,
            });
            below += 1;
            step -= 2;
        }
    }

    let stem_direction = StemDirection::from_staff_step(staff_step);
    let is_on_line = staff_step.rem_euclid(2) == 0;
    let exceeds_ledger_comfort =
        above > MAX_REASONABLE_LEDGER_LINES || below > MAX_REASONABLE_LEDGER_LINES;

    NoteStaffCoord {
        clef,
        staff_step,
        y_offset_sp,
        center_offset_sp,
        ledger_lines_above: above,
        ledger_lines_below: below,
        ledger_lines,
        stem_direction,
        is_on_line,
        exceeds_ledger_comfort,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteClefTransitionResult {
    pub note_id: u64,
    pub pitch: DiatonicPitch,
    pub before: NoteStaffCoord,
    pub after: NoteStaffCoord,
    pub step_delta: i32,
    pub vertical_delta_sp: f64,
    pub stem_flipped: bool,
    pub ledger_count_delta: i32,
}

pub fn recalculate_note_across_clef_change(
    note_id: u64,
    pitch: DiatonicPitch,
    from_clef: ClefSpec,
    to_clef: ClefSpec,
    config: &ClefChangeScaleConfig,
) -> NoteClefTransitionResult {
    let before = compute_note_staff_coord(pitch, from_clef, config);
    let after = compute_note_staff_coord(pitch, to_clef, config);
    let step_delta = after.staff_step - before.staff_step;
    let vertical_delta_sp = after.y_offset_sp - before.y_offset_sp;
    let stem_flipped = before.stem_direction != after.stem_direction;
    let before_total = (before.ledger_lines_above + before.ledger_lines_below) as i32;
    let after_total = (after.ledger_lines_above + after.ledger_lines_below) as i32;
    NoteClefTransitionResult {
        note_id,
        pitch,
        before,
        after,
        step_delta,
        vertical_delta_sp,
        stem_flipped,
        ledger_count_delta: after_total - before_total,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureAccidentalTracker {
    key_signature: KeySignature,
    active_overrides: BTreeMap<(PitchLetter, i8), AccidentalKind>,
    clef_changed_in_measure: bool,
}

impl MeasureAccidentalTracker {
    pub fn new(key_signature: KeySignature) -> Self {
        Self {
            key_signature,
            active_overrides: BTreeMap::new(),
            clef_changed_in_measure: false,
        }
    }

    pub fn reset_for_new_measure(&mut self, key_signature: KeySignature) {
        self.key_signature = key_signature;
        self.active_overrides.clear();
        self.clef_changed_in_measure = false;
    }

    pub fn mark_clef_changed(&mut self) {
        self.clef_changed_in_measure = true;
    }

    pub fn active_accidental_for(&self, letter: PitchLetter, octave: i8) -> AccidentalKind {
        if let Some(&acc) = self.active_overrides.get(&(letter, octave)) {
            acc
        } else {
            self.key_signature.default_accidental_for_letter(letter)
        }
    }

    pub fn process_note(
        &mut self,
        pitch: DiatonicPitch,
        emit_courtesy_after_clef: bool,
    ) -> AccidentalResolution {
        let key_default = self
            .key_signature
            .default_accidental_for_letter(pitch.letter);
        let prior_active = self.active_accidental_for(pitch.letter, pitch.octave);
        let has_override = self
            .active_overrides
            .contains_key(&(pitch.letter, pitch.octave));

        let resolution = if pitch.accidental != prior_active {
            self.active_overrides
                .insert((pitch.letter, pitch.octave), pitch.accidental);
            AccidentalResolution {
                sounding_accidental: pitch.accidental,
                displayed_accidental: Some(pitch.accidental),
                is_courtesy: false,
                reason: AccidentalReason::ExplicitChange,
                key_default,
                prior_active,
            }
        } else if self.clef_changed_in_measure
            && emit_courtesy_after_clef
            && (has_override || pitch.accidental != key_default)
        {
            AccidentalResolution {
                sounding_accidental: pitch.accidental,
                displayed_accidental: Some(pitch.accidental),
                is_courtesy: true,
                reason: AccidentalReason::PostClefCourtesy,
                key_default,
                prior_active,
            }
        } else {
            AccidentalResolution {
                sounding_accidental: pitch.accidental,
                displayed_accidental: None,
                is_courtesy: false,
                reason: AccidentalReason::InheritedFromContext,
                key_default,
                prior_active,
            }
        };
        resolution
    }

    pub fn override_count(&self) -> usize {
        self.active_overrides.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalReason {
    ExplicitChange,
    PostClefCourtesy,
    InheritedFromContext,
}

impl AccidentalReason {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ExplicitChange => "显式变音变更",
            Self::PostClefCourtesy => "跨谱号提示性变音记号",
            Self::InheritedFromContext => "继承调号或小节内状态",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccidentalResolution {
    pub sounding_accidental: AccidentalKind,
    pub displayed_accidental: Option<AccidentalKind>,
    pub is_courtesy: bool,
    pub reason: AccidentalReason,
    pub key_default: AccidentalKind,
    pub prior_active: AccidentalKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineClearanceResult {
    pub barline_x_sp: f64,
    pub clef_left_x_sp: f64,
    pub clef_right_x_sp: f64,
    pub actual_gap_to_barline_sp: f64,
    pub required_gap_sp: f64,
    pub applied_shift_sp: f64,
    pub had_collision: bool,
    pub is_before_barline: bool,
}

pub fn resolve_barline_avoidance(
    barline_x_sp: f64,
    proposed_clef_left_x_sp: f64,
    clef_width_sp: f64,
    required_clearance_sp: f64,
    is_before_barline: bool,
) -> Result<BarlineClearanceResult, ClefChangeError> {
    if !barline_x_sp.is_finite() || !proposed_clef_left_x_sp.is_finite() {
        return Err(ClefChangeError::InvalidBarlineCoordinate { x: barline_x_sp });
    }
    if !clef_width_sp.is_finite() || clef_width_sp <= 0.0 {
        return Err(ClefChangeError::InvalidClefBounds {
            width: clef_width_sp,
            height: DEFAULT_BASE_CLEF_HEIGHT_SP,
        });
    }
    validate_non_negative(required_clearance_sp, "小节线避让间距")?;

    if is_before_barline {
        let proposed_right = proposed_clef_left_x_sp + clef_width_sp;
        let actual_gap = barline_x_sp - proposed_right;
        if actual_gap < required_clearance_sp {
            let shift = actual_gap - required_clearance_sp;
            let adjusted_left = proposed_clef_left_x_sp + shift;
            let adjusted_right = adjusted_left + clef_width_sp;
            Ok(BarlineClearanceResult {
                barline_x_sp,
                clef_left_x_sp: adjusted_left,
                clef_right_x_sp: adjusted_right,
                actual_gap_to_barline_sp: barline_x_sp - adjusted_right,
                required_gap_sp: required_clearance_sp,
                applied_shift_sp: shift,
                had_collision: true,
                is_before_barline: true,
            })
        } else {
            Ok(BarlineClearanceResult {
                barline_x_sp,
                clef_left_x_sp: proposed_clef_left_x_sp,
                clef_right_x_sp: proposed_right,
                actual_gap_to_barline_sp: actual_gap,
                required_gap_sp: required_clearance_sp,
                applied_shift_sp: 0.0,
                had_collision: false,
                is_before_barline: true,
            })
        }
    } else {
        let actual_gap = proposed_clef_left_x_sp - barline_x_sp;
        if actual_gap < required_clearance_sp {
            let shift = required_clearance_sp - actual_gap;
            let adjusted_left = proposed_clef_left_x_sp + shift;
            let adjusted_right = adjusted_left + clef_width_sp;
            Ok(BarlineClearanceResult {
                barline_x_sp,
                clef_left_x_sp: adjusted_left,
                clef_right_x_sp: adjusted_right,
                actual_gap_to_barline_sp: adjusted_left - barline_x_sp,
                required_gap_sp: required_clearance_sp,
                applied_shift_sp: shift,
                had_collision: true,
                is_before_barline: false,
            })
        } else {
            Ok(BarlineClearanceResult {
                barline_x_sp,
                clef_left_x_sp: proposed_clef_left_x_sp,
                clef_right_x_sp: proposed_clef_left_x_sp + clef_width_sp,
                actual_gap_to_barline_sp: actual_gap,
                required_gap_sp: required_clearance_sp,
                applied_shift_sp: 0.0,
                had_collision: false,
                is_before_barline: false,
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureLayoutInfo {
    pub measure_number: u32,
    pub system_number: u32,
    pub length_ticks: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub key_signature: KeySignature,
    pub is_first_in_system: bool,
    pub is_last_in_system: bool,
}

impl MeasureLayoutInfo {
    pub fn width_sp(&self) -> f64 {
        self.end_x_sp - self.start_x_sp
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeEvent {
    pub id: u64,
    pub measure_number: u32,
    pub tick_in_measure: u64,
    pub target_clef: ClefSpec,
    pub preferred_barline_offset_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreNoteEvent {
    pub id: u64,
    pub measure_number: u32,
    pub tick_in_measure: u64,
    pub pitch: DiatonicPitch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedClefLayout {
    pub source_event_id: u64,
    pub measure_number: u32,
    pub system_number: u32,
    pub tick_in_measure: u64,
    pub previous_clef: ClefSpec,
    pub new_clef: ClefSpec,
    pub role: ClefPlacementRole,
    pub scale_ratio: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub clearance: BarlineClearanceResult,
    pub key_sig_positions: Vec<KeySigGlyphPos>,
    pub is_redundant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CautionaryClefWarning {
    pub source_event_id: u64,
    pub target_measure_number: u32,
    pub target_system_number: u32,
    pub host_measure_number: u32,
    pub host_system_number: u32,
    pub warning_clef: ClefSpec,
    pub scale_ratio: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub clearance: BarlineClearanceResult,
    pub restate_key_signature: bool,
    pub key_sig_positions: Vec<KeySigGlyphPos>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessedNoteResult {
    pub note_id: u64,
    pub measure_number: u32,
    pub tick_in_measure: u64,
    pub pitch: DiatonicPitch,
    pub active_clef: ClefSpec,
    pub coord: NoteStaffCoord,
    pub accidental: AccidentalResolution,
    pub transition_from_previous_clef: Option<NoteClefTransitionResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
}

impl AuditSeverity {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeAuditIssue {
    pub severity: AuditSeverity,
    pub measure_number: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeSpecReport {
    pub initial_clef: ClefSpec,
    pub final_clef: ClefSpec,
    pub placed_clefs: Vec<PlacedClefLayout>,
    pub cautionary_warnings: Vec<CautionaryClefWarning>,
    pub processed_notes: Vec<ProcessedNoteResult>,
    pub audit_issues: Vec<ClefChangeAuditIssue>,
    pub clef_usage_counts: BTreeMap<ClefKind, usize>,
    pub affected_measures: BTreeSet<u32>,
    pub affected_systems: BTreeSet<u32>,
    pub collision_adjusted_count: usize,
    pub courtesy_accidental_count: usize,
    pub redundant_change_count: usize,
}

impl ClefChangeSpecReport {
    pub fn total_mid_measure_changes(&self) -> usize {
        self.placed_clefs
            .iter()
            .filter(|item| item.role == ClefPlacementRole::MidMeasure)
            .count()
    }

    pub fn total_system_start_changes(&self) -> usize {
        self.placed_clefs
            .iter()
            .filter(|item| item.role == ClefPlacementRole::SystemStart)
            .count()
    }

    pub fn total_cautionary_warnings(&self) -> usize {
        self.cautionary_warnings.len()
    }
}

#[derive(Debug, Clone)]
pub struct ClefChangeWarningEngine {
    config: ClefChangeScaleConfig,
    initial_clef: ClefSpec,
    measures: BTreeMap<u32, MeasureLayoutInfo>,
    clef_changes: BTreeMap<u64, ClefChangeEvent>,
    notes: BTreeMap<u64, ScoreNoteEvent>,
}

impl ClefChangeWarningEngine {
    pub fn new(
        initial_clef: ClefSpec,
        config: ClefChangeScaleConfig,
    ) -> Result<Self, ClefChangeError> {
        config.validate()?;
        Ok(Self {
            config,
            initial_clef,
            measures: BTreeMap::new(),
            clef_changes: BTreeMap::new(),
            notes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &ClefChangeScaleConfig {
        &self.config
    }

    pub fn add_measure(&mut self, info: MeasureLayoutInfo) -> Result<(), ClefChangeError> {
        if info.measure_number == 0 {
            return Err(ClefChangeError::InvalidMeasureIndex { measure: 0 });
        }
        if info.system_number == 0 {
            return Err(ClefChangeError::InvalidSystemIndex { system: 0 });
        }
        if !info.start_x_sp.is_finite() || !info.end_x_sp.is_finite() {
            return Err(ClefChangeError::InvalidBarlineCoordinate { x: info.start_x_sp });
        }
        self.measures.insert(info.measure_number, info);
        Ok(())
    }

    pub fn add_clef_change(&mut self, event: ClefChangeEvent) -> Result<(), ClefChangeError> {
        if event.measure_number == 0 {
            return Err(ClefChangeError::InvalidMeasureIndex { measure: 0 });
        }
        if self.clef_changes.contains_key(&event.id) {
            return Err(ClefChangeError::DuplicateClefChangeId { id: event.id });
        }
        let measure = self.measures.get(&event.measure_number).ok_or(
            ClefChangeError::MissingMeasureDefinition {
                measure: event.measure_number,
            },
        )?;
        if event.tick_in_measure > measure.length_ticks {
            return Err(ClefChangeError::InvalidTickPosition {
                tick: event.tick_in_measure,
                measure_length: measure.length_ticks,
            });
        }
        self.clef_changes.insert(event.id, event);
        Ok(())
    }

    pub fn add_note(&mut self, note: ScoreNoteEvent) -> Result<(), ClefChangeError> {
        if note.measure_number == 0 {
            return Err(ClefChangeError::InvalidMeasureIndex { measure: 0 });
        }
        if self.notes.contains_key(&note.id) {
            return Err(ClefChangeError::DuplicateNoteId { id: note.id });
        }
        let measure = self.measures.get(&note.measure_number).ok_or(
            ClefChangeError::MissingMeasureDefinition {
                measure: note.measure_number,
            },
        )?;
        if note.tick_in_measure > measure.length_ticks {
            return Err(ClefChangeError::InvalidTickPosition {
                tick: note.tick_in_measure,
                measure_length: measure.length_ticks,
            });
        }
        self.notes.insert(note.id, note);
        Ok(())
    }

    pub fn staff_line_count(&self) -> u8 {
        DEFAULT_STAFF_LINE_COUNT
    }

    pub fn evaluate(&self) -> Result<ClefChangeSpecReport, ClefChangeError> {
        self.config.validate()?;

        let mut last_system = 0_u32;
        for measure in self.measures.values() {
            if last_system > 0 && measure.system_number < last_system {
                return Err(ClefChangeError::InconsistentSystemOrder {
                    previous: last_system,
                    current: measure.system_number,
                });
            }
            last_system = measure.system_number;
        }

        let mut changes_by_measure: BTreeMap<u32, Vec<&ClefChangeEvent>> = BTreeMap::new();
        for ev in self.clef_changes.values() {
            changes_by_measure
                .entry(ev.measure_number)
                .or_default()
                .push(ev);
        }
        for list in changes_by_measure.values_mut() {
            list.sort_by_key(|ev| (ev.tick_in_measure, ev.id));
        }

        let mut notes_by_measure: BTreeMap<u32, Vec<&ScoreNoteEvent>> = BTreeMap::new();
        for note in self.notes.values() {
            notes_by_measure
                .entry(note.measure_number)
                .or_default()
                .push(note);
        }
        for list in notes_by_measure.values_mut() {
            list.sort_by_key(|n| (n.tick_in_measure, n.id));
        }

        let mut active_clef = self.initial_clef;
        let mut placed_clefs = Vec::new();
        let mut cautionary_warnings = Vec::new();
        let mut processed_notes = Vec::new();
        let mut audit_issues = Vec::new();
        let mut clef_usage_counts: BTreeMap<ClefKind, usize> = BTreeMap::new();
        let mut affected_measures = BTreeSet::new();
        let mut affected_systems = BTreeSet::new();
        let mut collision_adjusted_count = 0_usize;
        let mut courtesy_accidental_count = 0_usize;
        let mut redundant_change_count = 0_usize;

        *clef_usage_counts.entry(active_clef.kind).or_insert(0) += 1;

        let measure_numbers: Vec<u32> = self.measures.keys().copied().collect();
        let mut tracker = MeasureAccidentalTracker::new(KeySignature::c_major());

        for (idx, &measure_num) in measure_numbers.iter().enumerate() {
            let measure = match self.measures.get(&measure_num) {
                Some(m) => m,
                None => {
                    return Err(ClefChangeError::MissingMeasureDefinition {
                        measure: measure_num,
                    });
                }
            };
            tracker.reset_for_new_measure(measure.key_signature);

            let prev_measure = if idx > 0 {
                self.measures.get(&measure_numbers[idx - 1])
            } else {
                None
            };

            let measure_changes = changes_by_measure
                .get(&measure_num)
                .cloned()
                .unwrap_or_default();
            let measure_notes = notes_by_measure
                .get(&measure_num)
                .cloned()
                .unwrap_or_default();

            let mut prior_clef_for_notes: Option<ClefSpec> = None;
            let mut note_cursor = 0_usize;

            for ev in measure_changes {
                while note_cursor < measure_notes.len()
                    && measure_notes[note_cursor].tick_in_measure < ev.tick_in_measure
                {
                    let note = measure_notes[note_cursor];
                    let coord = compute_note_staff_coord(note.pitch, active_clef, &self.config);
                    if coord.exceeds_ledger_comfort {
                        audit_issues.push(ClefChangeAuditIssue {
                            severity: AuditSeverity::Warning,
                            measure_number: measure_num,
                            message: format!(
                                "小节 {} 音符 {} 加线数量过多（上 {} 条，下 {} 条），建议评估是否切换谱号",
                                measure_num,
                                note.id,
                                coord.ledger_lines_above,
                                coord.ledger_lines_below
                            ),
                        });
                    }
                    let acc = tracker
                        .process_note(note.pitch, self.config.emit_courtesy_accidentals_after_clef);
                    if acc.is_courtesy {
                        courtesy_accidental_count += 1;
                    }
                    let transition = prior_clef_for_notes.map(|prev| {
                        recalculate_note_across_clef_change(
                            note.id,
                            note.pitch,
                            prev,
                            active_clef,
                            &self.config,
                        )
                    });
                    processed_notes.push(ProcessedNoteResult {
                        note_id: note.id,
                        measure_number: measure_num,
                        tick_in_measure: note.tick_in_measure,
                        pitch: note.pitch,
                        active_clef,
                        coord,
                        accidental: acc,
                        transition_from_previous_clef: transition,
                    });
                    note_cursor += 1;
                }

                let is_redundant = active_clef.is_same_visual_clef(ev.target_clef);
                if is_redundant {
                    redundant_change_count += 1;
                    audit_issues.push(ClefChangeAuditIssue {
                        severity: AuditSeverity::Info,
                        measure_number: measure_num,
                        message: format!(
                            "小节 {} 的谱号切换 {} 目标与当前谱号相同（{}），已标记为冗余",
                            measure_num,
                            ev.id,
                            ev.target_clef.kind.display_name()
                        ),
                    });
                }

                let is_system_start_change = ev.tick_in_measure == 0 && measure.is_first_in_system;
                let role = if is_system_start_change {
                    ClefPlacementRole::SystemStart
                } else {
                    ClefPlacementRole::MidMeasure
                };
                let scale_ratio = self.config.scale_for_role(role);
                let (width_sp, height_sp) = self
                    .config
                    .scaled_clef_dimensions(ev.target_clef.kind, role);

                let (barline_x, proposed_left, required_gap, is_before_barline) =
                    if role == ClefPlacementRole::SystemStart {
                        let left = measure.start_x_sp + ev.preferred_barline_offset_sp;
                        (
                            measure.start_x_sp,
                            left,
                            self.config.pre_clef_padding_sp,
                            false,
                        )
                    } else if ev.tick_in_measure == 0 {
                        let left = measure.start_x_sp - width_sp - ev.preferred_barline_offset_sp;
                        (
                            measure.start_x_sp,
                            left,
                            self.config.barline_avoidance_sp,
                            true,
                        )
                    } else {
                        let fraction = if measure.length_ticks > 0 {
                            ev.tick_in_measure as f64 / measure.length_ticks as f64
                        } else {
                            0.5
                        };
                        let approx_x = measure.start_x_sp + measure.width_sp() * fraction;
                        (
                            measure.end_x_sp,
                            approx_x - width_sp,
                            self.config.barline_avoidance_sp,
                            true,
                        )
                    };

                let clearance = resolve_barline_avoidance(
                    barline_x,
                    proposed_left,
                    width_sp,
                    required_gap,
                    is_before_barline,
                )?;
                if clearance.had_collision {
                    collision_adjusted_count += 1;
                    audit_issues.push(ClefChangeAuditIssue {
                        severity: AuditSeverity::Info,
                        measure_number: measure_num,
                        message: format!(
                            "小节 {} 谱号切换 {} 触发小节线避让修正，水平位移 {:.2} sp",
                            measure_num, ev.id, clearance.applied_shift_sp
                        ),
                    });
                }

                let key_sig_positions = measure
                    .key_signature
                    .glyph_positions_for_clef(ev.target_clef.kind);

                placed_clefs.push(PlacedClefLayout {
                    source_event_id: ev.id,
                    measure_number: measure_num,
                    system_number: measure.system_number,
                    tick_in_measure: ev.tick_in_measure,
                    previous_clef: active_clef,
                    new_clef: ev.target_clef,
                    role,
                    scale_ratio,
                    width_sp,
                    height_sp,
                    clearance,
                    key_sig_positions: key_sig_positions.clone(),
                    is_redundant,
                });

                affected_measures.insert(measure_num);
                affected_systems.insert(measure.system_number);

                if is_system_start_change && !is_redundant {
                    if let Some(host) = prev_measure {
                        if host.system_number < measure.system_number {
                            let (warn_w, warn_h) = self.config.scaled_clef_dimensions(
                                ev.target_clef.kind,
                                ClefPlacementRole::CautionaryEndOfLine,
                            );
                            let proposed_warn_left =
                                host.end_x_sp - warn_w - self.config.cautionary_barline_gap_sp;
                            let warn_clearance = resolve_barline_avoidance(
                                host.end_x_sp,
                                proposed_warn_left,
                                warn_w,
                                self.config.cautionary_barline_gap_sp,
                                true,
                            )?;
                            cautionary_warnings.push(CautionaryClefWarning {
                                source_event_id: ev.id,
                                target_measure_number: measure_num,
                                target_system_number: measure.system_number,
                                host_measure_number: host.measure_number,
                                host_system_number: host.system_number,
                                warning_clef: ev.target_clef,
                                scale_ratio: self.config.cautionary_scale,
                                width_sp: warn_w,
                                height_sp: warn_h,
                                clearance: warn_clearance,
                                restate_key_signature: self
                                    .config
                                    .restate_key_signature_on_cautionary,
                                key_sig_positions: if self
                                    .config
                                    .restate_key_signature_on_cautionary
                                {
                                    measure
                                        .key_signature
                                        .glyph_positions_for_clef(ev.target_clef.kind)
                                } else {
                                    Vec::new()
                                },
                            });
                            affected_measures.insert(host.measure_number);
                            affected_systems.insert(host.system_number);
                        }
                    }
                }

                prior_clef_for_notes = Some(active_clef);
                active_clef = ev.target_clef;
                *clef_usage_counts.entry(active_clef.kind).or_insert(0) += 1;
                tracker.mark_clef_changed();
            }

            while note_cursor < measure_notes.len() {
                let note = measure_notes[note_cursor];
                let coord = compute_note_staff_coord(note.pitch, active_clef, &self.config);
                if coord.exceeds_ledger_comfort {
                    audit_issues.push(ClefChangeAuditIssue {
                        severity: AuditSeverity::Warning,
                        measure_number: measure_num,
                        message: format!(
                            "小节 {} 音符 {} 加线数量过多（上 {} 条，下 {} 条），建议评估是否切换谱号",
                            measure_num,
                            note.id,
                            coord.ledger_lines_above,
                            coord.ledger_lines_below
                        ),
                    });
                }
                let acc = tracker
                    .process_note(note.pitch, self.config.emit_courtesy_accidentals_after_clef);
                if acc.is_courtesy {
                    courtesy_accidental_count += 1;
                }
                let transition = prior_clef_for_notes.map(|prev| {
                    recalculate_note_across_clef_change(
                        note.id,
                        note.pitch,
                        prev,
                        active_clef,
                        &self.config,
                    )
                });
                processed_notes.push(ProcessedNoteResult {
                    note_id: note.id,
                    measure_number: measure_num,
                    tick_in_measure: note.tick_in_measure,
                    pitch: note.pitch,
                    active_clef,
                    coord,
                    accidental: acc,
                    transition_from_previous_clef: transition,
                });
                note_cursor += 1;
            }
        }

        Ok(ClefChangeSpecReport {
            initial_clef: self.initial_clef,
            final_clef: active_clef,
            placed_clefs,
            cautionary_warnings,
            processed_notes,
            audit_issues,
            clef_usage_counts,
            affected_measures,
            affected_systems,
            collision_adjusted_count,
            courtesy_accidental_count,
            redundant_change_count,
        })
    }
}

pub fn recommend_clef_for_pitches(
    pitches: &[DiatonicPitch],
    config: &ClefChangeScaleConfig,
) -> Result<(ClefKind, u32), ClefChangeError> {
    if pitches.is_empty() {
        return Err(ClefChangeError::EmptyNoteList);
    }
    config.validate()?;
    let mut best_clef = ClefKind::Treble;
    let mut best_ledger_total = u32::MAX;
    for clef in ClefKind::all() {
        let spec = ClefSpec::new(clef);
        let mut total = 0_u32;
        for &pitch in pitches {
            let coord = compute_note_staff_coord(pitch, spec, config);
            total = total.saturating_add(coord.ledger_lines_above + coord.ledger_lines_below);
        }
        if total < best_ledger_total {
            best_ledger_total = total;
            best_clef = clef;
        }
    }
    Ok((best_clef, best_ledger_total))
}

pub fn build_default_measure_sequence(
    measure_count: u32,
    measures_per_system: u32,
    measure_length_ticks: u64,
    measure_width_sp: f64,
    key_signature: KeySignature,
) -> Result<Vec<MeasureLayoutInfo>, ClefChangeError> {
    if measure_count == 0 {
        return Err(ClefChangeError::InvalidMeasureIndex { measure: 0 });
    }
    if measures_per_system == 0 {
        return Err(ClefChangeError::InvalidSystemIndex { system: 0 });
    }
    if !measure_width_sp.is_finite() || measure_width_sp <= 0.0 {
        return Err(ClefChangeError::InvalidSpacingValue {
            value: measure_width_sp,
            label: "小节宽度".to_string(),
        });
    }
    let mut out = Vec::with_capacity(measure_count as usize);
    for idx in 0..measure_count {
        let measure_number = idx + 1;
        let system_number = idx / measures_per_system + 1;
        let pos_in_system = idx % measures_per_system;
        let is_first_in_system = pos_in_system == 0;
        let is_last_in_system =
            pos_in_system == measures_per_system - 1 || measure_number == measure_count;
        let start_x_sp = f64::from(pos_in_system) * measure_width_sp;
        let end_x_sp = start_x_sp + measure_width_sp;
        out.push(MeasureLayoutInfo {
            measure_number,
            system_number,
            length_ticks: measure_length_ticks,
            start_x_sp,
            end_x_sp,
            key_signature,
            is_first_in_system,
            is_last_in_system,
        });
    }
    Ok(out)
}

pub fn compare_all_clefs_for_pitch(
    pitch: DiatonicPitch,
    config: &ClefChangeScaleConfig,
) -> BTreeMap<ClefKind, NoteStaffCoord> {
    let mut map = BTreeMap::new();
    for clef in ClefKind::all() {
        map.insert(
            clef,
            compute_note_staff_coord(pitch, ClefSpec::new(clef), config),
        );
    }
    map
}

pub fn normalize_clef_scale_ratio(raw: f64) -> f64 {
    if !raw.is_finite() {
        return DEFAULT_MID_MEASURE_SCALE;
    }
    raw.clamp(MIN_CLEF_SCALE_RATIO, MAX_CLEF_SCALE_RATIO)
}

pub fn compute_cautionary_clearance_budget(
    clef: ClefKind,
    key_signature: KeySignature,
    config: &ClefChangeScaleConfig,
) -> Result<f64, ClefChangeError> {
    config.validate()?;
    let mut total = config.total_cautionary_footprint_sp(clef);
    if config.restate_key_signature_on_cautionary {
        let glyphs = key_signature.glyph_positions_for_clef(clef);
        for g in glyphs {
            total += g.accidental.width_sp() + 0.25;
        }
    }
    Ok(total)
}

pub fn summarize_report_zh(report: &ClefChangeSpecReport) -> String {
    format!(
        "初始谱号：{}，结束谱号：{}，行首切换：{}，小节内切换：{}，行尾预警：{}，小节线避让修正：{}，提示性变音记号：{}，冗余切换：{}",
        report.initial_clef.kind.display_name(),
        report.final_clef.kind.display_name(),
        report.total_system_start_changes(),
        report.total_mid_measure_changes(),
        report.total_cautionary_warnings(),
        report.collision_adjusted_count,
        report.courtesy_accidental_count,
        report.redundant_change_count
    )
}
