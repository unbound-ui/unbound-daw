use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_NOTE: u8 = 0;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_STAFF_POSITION_STEP: i8 = -10;
const MAX_STAFF_POSITION_STEP: i8 = 14;
const MIN_NOTEHEAD_SCALE: f64 = 0.5;
const MAX_NOTEHEAD_SCALE: f64 = 2.0;
const MIN_LEGEND_SPACING_SP: f64 = 0.5;
const MIN_LEGEND_COLUMNS: u8 = 1;
const MAX_LEGEND_COLUMNS: u8 = 6;
const MIN_STROKE_WIDTH_SP: f64 = 0.04;
const MAX_STROKE_WIDTH_SP: f64 = 0.5;
const MIN_LABEL_OFFSET_SP: f64 = 0.2;
const STAFF_HALF_EXTENT_STEPS: i8 = 4;
const BASE_CELL_WIDTH_SP: f64 = 8.0;
const BASE_CELL_HEIGHT_SP: f64 = 6.5;

#[derive(Debug, Clone, PartialEq)]
pub enum PercussionLegendError {
    EmptyLegendName,
    EmptyInstrumentCode,
    DuplicateInstrumentCode {
        code: String,
    },
    DuplicateMidiNote {
        midi_note: u8,
    },
    InvalidMidiNote {
        midi_note: u8,
    },
    StaffPositionOutOfRange {
        position_step: i8,
    },
    InvalidNoteheadScale {
        scale: f64,
    },
    InvalidLegendSpacing {
        spacing_sp: f64,
    },
    InvalidLegendColumns {
        columns: u8,
    },
    InvalidStrokeWidth {
        stroke_width_sp: f64,
    },
    InvalidLabelOffset {
        offset_sp: f64,
    },
    EmptyEntryList,
    InvalidStaffLineCount {
        count: u8,
    },
    ConflictingSlotMapping {
        position_step: i8,
        notehead: PercussionNoteheadShape,
        first_code: String,
        second_code: String,
    },
    UnknownMidiNote {
        midi_note: u8,
    },
    UnknownInstrumentCode {
        code: String,
    },
}

impl fmt::Display for PercussionLegendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLegendName => write!(f, "打击乐图例名称不能为空"),
            Self::EmptyInstrumentCode => write!(f, "打击乐器编码不能为空"),
            Self::DuplicateInstrumentCode { code } => {
                write!(f, "重复的打击乐器编码：{code}")
            }
            Self::DuplicateMidiNote { midi_note } => {
                write!(f, "重复的 MIDI 音符编号：{midi_note}")
            }
            Self::InvalidMidiNote { midi_note } => {
                write!(
                    f,
                    "MIDI 音符编号超出合法范围（{MIN_MIDI_NOTE}..={MAX_MIDI_NOTE}）：{midi_note}"
                )
            }
            Self::StaffPositionOutOfRange { position_step } => {
                write!(
                    f,
                    "谱线位置步长超出合法范围（{MIN_STAFF_POSITION_STEP}..={MAX_STAFF_POSITION_STEP}）：{position_step}"
                )
            }
            Self::InvalidNoteheadScale { scale } => {
                write!(
                    f,
                    "符头缩放比例超出合法范围（{MIN_NOTEHEAD_SCALE}..={MAX_NOTEHEAD_SCALE}）：{scale}"
                )
            }
            Self::InvalidLegendSpacing { spacing_sp } => {
                write!(
                    f,
                    "图例间距无效，必须为有限数值且不小于 {MIN_LEGEND_SPACING_SP} sp：{spacing_sp}"
                )
            }
            Self::InvalidLegendColumns { columns } => {
                write!(
                    f,
                    "图例列数超出合法范围（{MIN_LEGEND_COLUMNS}..={MAX_LEGEND_COLUMNS}）：{columns}"
                )
            }
            Self::InvalidStrokeWidth { stroke_width_sp } => {
                write!(
                    f,
                    "线宽参数超出合法范围（{MIN_STROKE_WIDTH_SP}..={MAX_STROKE_WIDTH_SP} sp）：{stroke_width_sp}"
                )
            }
            Self::InvalidLabelOffset { offset_sp } => {
                write!(
                    f,
                    "标签偏移量无效，必须为有限数值且不小于 {MIN_LABEL_OFFSET_SP} sp：{offset_sp}"
                )
            }
            Self::EmptyEntryList => write!(f, "打击乐图例条目列表不能为空"),
            Self::InvalidStaffLineCount { count } => {
                write!(f, "打击乐谱线数量仅支持 1、3 或 5 线：{count}")
            }
            Self::ConflictingSlotMapping {
                position_step,
                notehead,
                first_code,
                second_code,
            } => {
                write!(
                    f,
                    "谱位 {position_step} 的符头 {:?} 发生映射冲突：{first_code} 与 {second_code}",
                    notehead
                )
            }
            Self::UnknownMidiNote { midi_note } => {
                write!(f, "未找到对应的 MIDI 音符映射：{midi_note}")
            }
            Self::UnknownInstrumentCode { code } => {
                write!(f, "未找到对应的打击乐器编码：{code}")
            }
        }
    }
}

impl Error for PercussionLegendError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionClefKind {
    NeutralRectangle,
    NeutralParallelBars,
    SingleLinePercussion,
    ThreeLinePercussion,
    FiveLineDrumKit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionVoiceLane {
    HandsUpper,
    FeetLower,
    AccessoryCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionStemPolicy {
    AlwaysUp,
    AlwaysDown,
    ByVoiceLane,
    ByStaffMidline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionNoteheadShape {
    NormalOval,
    Cross,
    CircledCross,
    Triangle,
    Diamond,
    Square,
    Slash,
    XWithRing,
    CrossWithPlus,
    CrossWithCircleAbove,
    GhostParenthesizedOval,
}

impl PercussionNoteheadShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalOval => "标准椭圆符头",
            Self::Cross => "叉号符头",
            Self::CircledCross => "圆圈叉号符头",
            Self::Triangle => "三角符头",
            Self::Diamond => "菱形符头",
            Self::Square => "方形符头",
            Self::Slash => "斜线符头",
            Self::XWithRing => "止音叉环符头",
            Self::CrossWithPlus => "闭音加号叉符头",
            Self::CrossWithCircleAbove => "开音圆环叉符头",
            Self::GhostParenthesizedOval => "括号鬼音符头",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionKitCategory {
    BassAndPedal,
    SnareAndRim,
    TomTom,
    HiHat,
    Cymbal,
    CowbellAndWood,
    LatinPercussion,
    OrchestralPercussion,
}

impl PercussionKitCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BassAndPedal => "底鼓与踏板",
            Self::SnareAndRim => "军鼓与边击",
            Self::TomTom => "桶鼓",
            Self::HiHat => "踩镲",
            Self::Cymbal => "吊镲与叮叮镲",
            Self::CowbellAndWood => "牛铃与木鱼",
            Self::LatinPercussion => "拉丁打击乐",
            Self::OrchestralPercussion => "管弦打击乐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionArticulation {
    Normal,
    GhostNote,
    Accent,
    Rimshot,
    CrossStick,
    Open,
    Closed,
    Pedal,
    Choke,
    Bell,
    Flam,
    Drag,
    BuzzRoll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionMappingStandard {
    PasDrumKit,
    GeneralMidiDrumMap,
    JazzComboCompact,
    OrchestralBattery,
}

impl PercussionMappingStandard {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PasDrumKit => "PAS 国际打击乐协会鼓组标准",
            Self::GeneralMidiDrumMap => "General MIDI 鼓组映射",
            Self::JazzComboCompact => "爵士三重奏精简鼓组",
            Self::OrchestralBattery => "管弦打击乐组合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionLegendOrientation {
    HorizontalGrid,
    VerticalList,
    CompactHeaderStrip,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionInstrumentEntry {
    pub code: String,
    pub display_name_zh: String,
    pub short_label: String,
    pub category: PercussionKitCategory,
    pub midi_note: u8,
    pub staff_position_step: i8,
    pub notehead_shape: PercussionNoteheadShape,
    pub articulation: PercussionArticulation,
    pub voice_lane: PercussionVoiceLane,
    pub stem_policy: PercussionStemPolicy,
    pub notehead_scale: f64,
    pub requires_ledger_line: bool,
    pub parenthesized: bool,
    pub alternate_midi_notes: BTreeSet<u8>,
}

impl PercussionInstrumentEntry {
    pub fn validate(&self) -> Result<(), PercussionLegendError> {
        if self.code.trim().is_empty() {
            return Err(PercussionLegendError::EmptyInstrumentCode);
        }
        if self.midi_note > MAX_MIDI_NOTE {
            return Err(PercussionLegendError::InvalidMidiNote {
                midi_note: self.midi_note,
            });
        }
        for alt in &self.alternate_midi_notes {
            if *alt > MAX_MIDI_NOTE {
                return Err(PercussionLegendError::InvalidMidiNote { midi_note: *alt });
            }
        }
        if self.staff_position_step < MIN_STAFF_POSITION_STEP
            || self.staff_position_step > MAX_STAFF_POSITION_STEP
        {
            return Err(PercussionLegendError::StaffPositionOutOfRange {
                position_step: self.staff_position_step,
            });
        }
        if !self.notehead_scale.is_finite()
            || self.notehead_scale < MIN_NOTEHEAD_SCALE
            || self.notehead_scale > MAX_NOTEHEAD_SCALE
        {
            return Err(PercussionLegendError::InvalidNoteheadScale {
                scale: self.notehead_scale,
            });
        }
        Ok(())
    }

    pub fn resolved_stem_up(&self) -> bool {
        match self.stem_policy {
            PercussionStemPolicy::AlwaysUp => true,
            PercussionStemPolicy::AlwaysDown => false,
            PercussionStemPolicy::ByVoiceLane => match self.voice_lane {
                PercussionVoiceLane::HandsUpper | PercussionVoiceLane::AccessoryCue => true,
                PercussionVoiceLane::FeetLower => false,
            },
            PercussionStemPolicy::ByStaffMidline => self.staff_position_step < 0,
        }
    }

    pub fn ledger_line_count(&self) -> u8 {
        let abs_step = i16::from(self.staff_position_step).abs();
        let half_extent = i16::from(STAFF_HALF_EXTENT_STEPS);
        if abs_step <= half_extent {
            return 0;
        }
        let overflow = abs_step - half_extent;
        ((overflow) / 2) as u8
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionLegendLayoutConfig {
    pub orientation: PercussionLegendOrientation,
    pub columns: u8,
    pub entry_horizontal_spacing_sp: f64,
    pub entry_vertical_spacing_sp: f64,
    pub staff_line_stroke_sp: f64,
    pub notehead_stroke_sp: f64,
    pub label_offset_below_sp: f64,
    pub show_midi_number: bool,
    pub show_short_label: bool,
    pub group_by_category: bool,
}

impl PercussionLegendLayoutConfig {
    pub fn default_drum_kit() -> Self {
        Self {
            orientation: PercussionLegendOrientation::HorizontalGrid,
            columns: 4,
            entry_horizontal_spacing_sp: 2.0,
            entry_vertical_spacing_sp: 1.8,
            staff_line_stroke_sp: 0.12,
            notehead_stroke_sp: 0.16,
            label_offset_below_sp: 1.4,
            show_midi_number: true,
            show_short_label: true,
            group_by_category: true,
        }
    }

    pub fn compact_header() -> Self {
        Self {
            orientation: PercussionLegendOrientation::CompactHeaderStrip,
            columns: 6,
            entry_horizontal_spacing_sp: 1.0,
            entry_vertical_spacing_sp: 1.0,
            staff_line_stroke_sp: 0.1,
            notehead_stroke_sp: 0.14,
            label_offset_below_sp: 0.9,
            show_midi_number: false,
            show_short_label: true,
            group_by_category: false,
        }
    }

    pub fn validate(&self) -> Result<(), PercussionLegendError> {
        if self.columns < MIN_LEGEND_COLUMNS || self.columns > MAX_LEGEND_COLUMNS {
            return Err(PercussionLegendError::InvalidLegendColumns {
                columns: self.columns,
            });
        }
        if !self.entry_horizontal_spacing_sp.is_finite()
            || self.entry_horizontal_spacing_sp < MIN_LEGEND_SPACING_SP
        {
            return Err(PercussionLegendError::InvalidLegendSpacing {
                spacing_sp: self.entry_horizontal_spacing_sp,
            });
        }
        if !self.entry_vertical_spacing_sp.is_finite()
            || self.entry_vertical_spacing_sp < MIN_LEGEND_SPACING_SP
        {
            return Err(PercussionLegendError::InvalidLegendSpacing {
                spacing_sp: self.entry_vertical_spacing_sp,
            });
        }
        if !self.staff_line_stroke_sp.is_finite()
            || self.staff_line_stroke_sp < MIN_STROKE_WIDTH_SP
            || self.staff_line_stroke_sp > MAX_STROKE_WIDTH_SP
        {
            return Err(PercussionLegendError::InvalidStrokeWidth {
                stroke_width_sp: self.staff_line_stroke_sp,
            });
        }
        if !self.notehead_stroke_sp.is_finite()
            || self.notehead_stroke_sp < MIN_STROKE_WIDTH_SP
            || self.notehead_stroke_sp > MAX_STROKE_WIDTH_SP
        {
            return Err(PercussionLegendError::InvalidStrokeWidth {
                stroke_width_sp: self.notehead_stroke_sp,
            });
        }
        if !self.label_offset_below_sp.is_finite()
            || self.label_offset_below_sp < MIN_LABEL_OFFSET_SP
        {
            return Err(PercussionLegendError::InvalidLabelOffset {
                offset_sp: self.label_offset_below_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionLegendCellGeometry {
    pub code: String,
    pub row: usize,
    pub column: usize,
    pub origin_x_sp: f64,
    pub origin_y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub notehead_center_y_sp: f64,
    pub stem_up: bool,
    pub ledger_lines: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionLegendLayoutPlan {
    pub cells: Vec<PercussionLegendCellGeometry>,
    pub total_width_sp: f64,
    pub total_height_sp: f64,
    pub row_count: usize,
    pub column_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercussionNoteMapping {
    pub code: String,
    pub midi_note: u8,
    pub staff_position_step: i8,
    pub notehead_shape: PercussionNoteheadShape,
    pub articulation: PercussionArticulation,
    pub stem_up: bool,
    pub voice_lane: PercussionVoiceLane,
    pub ledger_lines: u8,
    pub parenthesized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercussionSlotCollision {
    pub position_step: i8,
    pub notehead_shape: PercussionNoteheadShape,
    pub instrument_codes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionDrumKitLegendSpec {
    pub legend_name: String,
    pub standard: PercussionMappingStandard,
    pub clef: PercussionClefKind,
    pub staff_line_count: u8,
    pub layout: PercussionLegendLayoutConfig,
    pub entries: BTreeMap<String, PercussionInstrumentEntry>,
    pub midi_to_code: BTreeMap<u8, String>,
    pub slot_conflicts_allowed: bool,
}

fn make_entry(
    code: &str,
    display_name_zh: &str,
    short_label: &str,
    category: PercussionKitCategory,
    midi_note: u8,
    staff_position_step: i8,
    notehead_shape: PercussionNoteheadShape,
    articulation: PercussionArticulation,
    voice_lane: PercussionVoiceLane,
    stem_policy: PercussionStemPolicy,
    parenthesized: bool,
    alternates: &[u8],
) -> PercussionInstrumentEntry {
    let mut alternate_midi_notes = BTreeSet::new();
    for alt in alternates {
        alternate_midi_notes.insert(*alt);
    }
    let requires_ledger_line =
        i16::from(staff_position_step).abs() > i16::from(STAFF_HALF_EXTENT_STEPS) + 1;
    PercussionInstrumentEntry {
        code: code.to_string(),
        display_name_zh: display_name_zh.to_string(),
        short_label: short_label.to_string(),
        category,
        midi_note,
        staff_position_step,
        notehead_shape,
        articulation,
        voice_lane,
        stem_policy,
        notehead_scale: 1.0,
        requires_ledger_line,
        parenthesized,
        alternate_midi_notes,
    }
}

impl PercussionDrumKitLegendSpec {
    pub fn empty(
        legend_name: String,
        standard: PercussionMappingStandard,
        clef: PercussionClefKind,
        staff_line_count: u8,
    ) -> Self {
        Self {
            legend_name,
            standard,
            clef,
            staff_line_count,
            layout: PercussionLegendLayoutConfig::default_drum_kit(),
            entries: BTreeMap::new(),
            midi_to_code: BTreeMap::new(),
            slot_conflicts_allowed: false,
        }
    }

    pub fn standard_pas_drum_kit() -> Self {
        let mut spec = Self::empty(
            "标准爵士鼓与打击乐图例".to_string(),
            PercussionMappingStandard::PasDrumKit,
            PercussionClefKind::NeutralParallelBars,
            5,
        );
        let presets = vec![
            make_entry(
                "kick_acoustic",
                "底鼓",
                "BD",
                PercussionKitCategory::BassAndPedal,
                36,
                -3,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::FeetLower,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[35],
            ),
            make_entry(
                "hi_hat_pedal",
                "踩镲踏板",
                "HHP",
                PercussionKitCategory::BassAndPedal,
                44,
                -5,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Pedal,
                PercussionVoiceLane::FeetLower,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[],
            ),
            make_entry(
                "snare_center",
                "军鼓",
                "SD",
                PercussionKitCategory::SnareAndRim,
                38,
                1,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[40],
            ),
            make_entry(
                "snare_cross_stick",
                "军鼓边击",
                "CS",
                PercussionKitCategory::SnareAndRim,
                37,
                1,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::CrossStick,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[],
            ),
            make_entry(
                "snare_ghost",
                "军鼓鬼音",
                "GS",
                PercussionKitCategory::SnareAndRim,
                39,
                1,
                PercussionNoteheadShape::GhostParenthesizedOval,
                PercussionArticulation::GhostNote,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                true,
                &[],
            ),
            make_entry(
                "tom_high",
                "高音桶鼓",
                "T1",
                PercussionKitCategory::TomTom,
                48,
                3,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[50],
            ),
            make_entry(
                "tom_mid",
                "中音桶鼓",
                "T2",
                PercussionKitCategory::TomTom,
                45,
                2,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[47],
            ),
            make_entry(
                "tom_floor",
                "落地桶鼓",
                "FT",
                PercussionKitCategory::TomTom,
                43,
                -1,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[41],
            ),
            make_entry(
                "hi_hat_closed",
                "闭音踩镲",
                "HH",
                PercussionKitCategory::HiHat,
                42,
                5,
                PercussionNoteheadShape::CrossWithPlus,
                PercussionArticulation::Closed,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
            make_entry(
                "hi_hat_open",
                "开音踩镲",
                "OHH",
                PercussionKitCategory::HiHat,
                46,
                5,
                PercussionNoteheadShape::CircledCross,
                PercussionArticulation::Open,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
            make_entry(
                "crash_cymbal_1",
                "吊镲",
                "CR",
                PercussionKitCategory::Cymbal,
                49,
                6,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[57],
            ),
            make_entry(
                "ride_cymbal",
                "叮叮镲",
                "RD",
                PercussionKitCategory::Cymbal,
                51,
                4,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[59],
            ),
            make_entry(
                "ride_bell",
                "叮叮镲帽",
                "RB",
                PercussionKitCategory::Cymbal,
                53,
                4,
                PercussionNoteheadShape::Diamond,
                PercussionArticulation::Bell,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
            make_entry(
                "cowbell",
                "牛铃",
                "CB",
                PercussionKitCategory::CowbellAndWood,
                56,
                4,
                PercussionNoteheadShape::Triangle,
                PercussionArticulation::Normal,
                PercussionVoiceLane::AccessoryCue,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
        ];
        for entry in presets {
            let _ = spec.register_entry(entry);
        }
        spec
    }

    pub fn jazz_combo_compact_kit() -> Self {
        let mut spec = Self::empty(
            "爵士三重奏精简鼓组图例".to_string(),
            PercussionMappingStandard::JazzComboCompact,
            PercussionClefKind::NeutralParallelBars,
            5,
        );
        spec.layout = PercussionLegendLayoutConfig::compact_header();
        let presets = vec![
            make_entry(
                "kick_acoustic",
                "底鼓",
                "BD",
                PercussionKitCategory::BassAndPedal,
                36,
                -3,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::FeetLower,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[],
            ),
            make_entry(
                "hi_hat_pedal",
                "踩镲踏板",
                "HHP",
                PercussionKitCategory::BassAndPedal,
                44,
                -5,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Pedal,
                PercussionVoiceLane::FeetLower,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[],
            ),
            make_entry(
                "snare_center",
                "军鼓",
                "SD",
                PercussionKitCategory::SnareAndRim,
                38,
                1,
                PercussionNoteheadShape::NormalOval,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::ByVoiceLane,
                false,
                &[],
            ),
            make_entry(
                "ride_cymbal",
                "叮叮镲",
                "RD",
                PercussionKitCategory::Cymbal,
                51,
                4,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
            make_entry(
                "crash_cymbal_1",
                "吊镲",
                "CR",
                PercussionKitCategory::Cymbal,
                49,
                6,
                PercussionNoteheadShape::Cross,
                PercussionArticulation::Normal,
                PercussionVoiceLane::HandsUpper,
                PercussionStemPolicy::AlwaysUp,
                false,
                &[],
            ),
        ];
        for entry in presets {
            let _ = spec.register_entry(entry);
        }
        spec
    }

    pub fn register_entry(
        &mut self,
        entry: PercussionInstrumentEntry,
    ) -> Result<(), PercussionLegendError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.code) {
            return Err(PercussionLegendError::DuplicateInstrumentCode { code: entry.code });
        }
        if self.midi_to_code.contains_key(&entry.midi_note) {
            return Err(PercussionLegendError::DuplicateMidiNote {
                midi_note: entry.midi_note,
            });
        }
        for alt in &entry.alternate_midi_notes {
            if self.midi_to_code.contains_key(alt) || *alt == entry.midi_note {
                return Err(PercussionLegendError::DuplicateMidiNote { midi_note: *alt });
            }
        }
        if !self.slot_conflicts_allowed {
            for existing in self.entries.values() {
                if existing.staff_position_step == entry.staff_position_step
                    && existing.notehead_shape == entry.notehead_shape
                {
                    return Err(PercussionLegendError::ConflictingSlotMapping {
                        position_step: entry.staff_position_step,
                        notehead: entry.notehead_shape,
                        first_code: existing.code.clone(),
                        second_code: entry.code,
                    });
                }
            }
        }
        let code = entry.code.clone();
        self.midi_to_code.insert(entry.midi_note, code.clone());
        for alt in &entry.alternate_midi_notes {
            self.midi_to_code.insert(*alt, code.clone());
        }
        self.entries.insert(code, entry);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), PercussionLegendError> {
        if self.legend_name.trim().is_empty() {
            return Err(PercussionLegendError::EmptyLegendName);
        }
        if !matches!(self.staff_line_count, 1 | 3 | 5) {
            return Err(PercussionLegendError::InvalidStaffLineCount {
                count: self.staff_line_count,
            });
        }
        self.layout.validate()?;
        if self.entries.is_empty() {
            return Err(PercussionLegendError::EmptyEntryList);
        }
        let mut seen_midi = BTreeSet::new();
        let mut seen_slots: BTreeMap<(i8, PercussionNoteheadShape), String> = BTreeMap::new();
        for (key, entry) in &self.entries {
            entry.validate()?;
            if key != &entry.code {
                return Err(PercussionLegendError::DuplicateInstrumentCode {
                    code: entry.code.clone(),
                });
            }
            if !seen_midi.insert(entry.midi_note) {
                return Err(PercussionLegendError::DuplicateMidiNote {
                    midi_note: entry.midi_note,
                });
            }
            for alt in &entry.alternate_midi_notes {
                if !seen_midi.insert(*alt) {
                    return Err(PercussionLegendError::DuplicateMidiNote { midi_note: *alt });
                }
            }
            if !self.slot_conflicts_allowed {
                let slot = (entry.staff_position_step, entry.notehead_shape);
                if let Some(first_code) = seen_slots.get(&slot) {
                    return Err(PercussionLegendError::ConflictingSlotMapping {
                        position_step: entry.staff_position_step,
                        notehead: entry.notehead_shape,
                        first_code: first_code.clone(),
                        second_code: entry.code.clone(),
                    });
                }
                seen_slots.insert(slot, entry.code.clone());
            }
        }
        Ok(())
    }

    pub fn lookup_by_midi(&self, midi_note: u8) -> Option<&PercussionInstrumentEntry> {
        let code = self.midi_to_code.get(&midi_note)?;
        self.entries.get(code)
    }

    pub fn lookup_by_code(&self, code: &str) -> Option<&PercussionInstrumentEntry> {
        self.entries.get(code)
    }

    pub fn entries_in_category(
        &self,
        category: PercussionKitCategory,
    ) -> Vec<&PercussionInstrumentEntry> {
        self.entries
            .values()
            .filter(|entry| entry.category == category)
            .collect()
    }

    pub fn entries_at_staff_position(&self, position_step: i8) -> Vec<&PercussionInstrumentEntry> {
        self.entries
            .values()
            .filter(|entry| entry.staff_position_step == position_step)
            .collect()
    }

    pub fn resolve_midi_to_notation(
        &self,
        midi_note: u8,
    ) -> Result<PercussionNoteMapping, PercussionLegendError> {
        let entry = self
            .lookup_by_midi(midi_note)
            .ok_or(PercussionLegendError::UnknownMidiNote { midi_note })?;
        Ok(PercussionNoteMapping {
            code: entry.code.clone(),
            midi_note,
            staff_position_step: entry.staff_position_step,
            notehead_shape: entry.notehead_shape,
            articulation: entry.articulation,
            stem_up: entry.resolved_stem_up(),
            voice_lane: entry.voice_lane,
            ledger_lines: entry.ledger_line_count(),
            parenthesized: entry.parenthesized,
        })
    }

    pub fn resolve_staff_slot_to_midis(
        &self,
        position_step: i8,
        shape: PercussionNoteheadShape,
    ) -> Vec<u8> {
        let mut out = BTreeSet::new();
        for entry in self.entries.values() {
            if entry.staff_position_step == position_step && entry.notehead_shape == shape {
                out.insert(entry.midi_note);
                for alt in &entry.alternate_midi_notes {
                    out.insert(*alt);
                }
            }
        }
        out.into_iter().collect()
    }

    pub fn audit_collisions(&self) -> Vec<PercussionSlotCollision> {
        let mut grouped: BTreeMap<(i8, PercussionNoteheadShape), Vec<String>> = BTreeMap::new();
        for entry in self.entries.values() {
            grouped
                .entry((entry.staff_position_step, entry.notehead_shape))
                .or_default()
                .push(entry.code.clone());
        }
        grouped
            .into_iter()
            .filter_map(|((position_step, notehead_shape), instrument_codes)| {
                if instrument_codes.len() > 1 {
                    Some(PercussionSlotCollision {
                        position_step,
                        notehead_shape,
                        instrument_codes,
                    })
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn category_counts(&self) -> BTreeMap<PercussionKitCategory, usize> {
        let mut counts = BTreeMap::new();
        for entry in self.entries.values() {
            *counts.entry(entry.category).or_insert(0) += 1;
        }
        counts
    }

    pub fn compute_legend_layout(
        &self,
    ) -> Result<PercussionLegendLayoutPlan, PercussionLegendError> {
        self.validate()?;
        let mut ordered: Vec<&PercussionInstrumentEntry> = self.entries.values().collect();
        if self.layout.group_by_category {
            ordered.sort_by(|a, b| {
                a.category
                    .cmp(&b.category)
                    .then_with(|| b.staff_position_step.cmp(&a.staff_position_step))
                    .then_with(|| a.code.cmp(&b.code))
            });
        } else {
            ordered.sort_by(|a, b| {
                b.staff_position_step
                    .cmp(&a.staff_position_step)
                    .then_with(|| a.code.cmp(&b.code))
            });
        }

        let effective_cols = match self.layout.orientation {
            PercussionLegendOrientation::VerticalList => 1usize,
            PercussionLegendOrientation::CompactHeaderStrip => ordered.len().max(1),
            PercussionLegendOrientation::HorizontalGrid => usize::from(self.layout.columns),
        };
        let row_count = ordered.len().div_ceil(effective_cols);
        let cell_h = BASE_CELL_HEIGHT_SP + self.layout.label_offset_below_sp;
        let mut cells = Vec::with_capacity(ordered.len());

        for (idx, entry) in ordered.iter().enumerate() {
            let row = idx / effective_cols;
            let column = idx % effective_cols;
            let origin_x_sp =
                column as f64 * (BASE_CELL_WIDTH_SP + self.layout.entry_horizontal_spacing_sp);
            let origin_y_sp = row as f64 * (cell_h + self.layout.entry_vertical_spacing_sp);
            let staff_mid_y = origin_y_sp + 2.5;
            let notehead_center_y_sp = staff_mid_y - f64::from(entry.staff_position_step) * 0.5;
            cells.push(PercussionLegendCellGeometry {
                code: entry.code.clone(),
                row,
                column,
                origin_x_sp,
                origin_y_sp,
                width_sp: BASE_CELL_WIDTH_SP,
                height_sp: cell_h,
                notehead_center_y_sp,
                stem_up: entry.resolved_stem_up(),
                ledger_lines: entry.ledger_line_count(),
            });
        }

        let col_count = effective_cols.min(ordered.len());
        let total_width_sp = col_count as f64 * BASE_CELL_WIDTH_SP
            + (col_count.saturating_sub(1)) as f64 * self.layout.entry_horizontal_spacing_sp;
        let total_height_sp = row_count as f64 * cell_h
            + (row_count.saturating_sub(1)) as f64 * self.layout.entry_vertical_spacing_sp;

        Ok(PercussionLegendLayoutPlan {
            cells,
            total_width_sp,
            total_height_sp,
            row_count,
            column_count: col_count,
        })
    }

    pub fn export_legend_summary(&self) -> String {
        format!(
            "{}（{}，{}线谱，{}件乐器）",
            self.legend_name,
            self.standard.label_zh(),
            self.staff_line_count,
            self.entries.len()
        )
    }
}

#[cfg(test)]
mod tests;
