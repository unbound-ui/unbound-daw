use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_STAFF_HEIGHT_SP: f64 = 4.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAJOR_SCALE_OFFSETS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_OFFSETS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const SHARP_ORDER_PC: [u8; 7] = [5, 0, 7, 2, 9, 4, 11];
const FLAT_ORDER_PC: [u8; 7] = [11, 4, 9, 2, 7, 0, 5];

#[derive(Debug, Clone, PartialEq)]
pub enum FiguredBassError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateStackId {
        stack_id: String,
    },
    InvalidInterval {
        value: u8,
    },
    InvalidStackDepth {
        count: usize,
        max: usize,
    },
    InvalidMetric {
        field: &'static str,
        value: f64,
    },
    InvalidTimeSpan {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidExtenderSpan {
        stack_id: String,
        x_start_sp: f64,
        x_end_sp: f64,
    },
    OverlappingExtender {
        stack_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    IncompatibleSlashAndAlteration {
        interval: u8,
    },
    EmptyStack {
        stack_id: String,
    },
    InvalidTickOrder {
        prev_tick: u64,
        curr_tick: u64,
    },
    UnresolvedObstacleCollision {
        stack_id: String,
        shift_sp: f64,
        budget_sp: f64,
    },
    DuplicatePitchInRealization {
        pitch: u8,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidKeySignature {
        fifths: i8,
    },
    InvalidRowOverrideHeight {
        value: f64,
    },
    MismatchedStaffId {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for FiguredBassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识符字段 {field} 不能为空"),
            Self::DuplicateStackId { stack_id } => {
                write!(f, "存在重复的数字低音堆叠编号：{stack_id}")
            }
            Self::InvalidInterval { value } => {
                write!(f, "数字低音音程 {value} 超出有效范围 1..=15")
            }
            Self::InvalidStackDepth { count, max } => {
                write!(f, "数字低音纵向层数 {count} 超过上限 {max}")
            }
            Self::InvalidMetric { field, value } => {
                write!(f, "排版度量参数 {field} 数值非法：{value}")
            }
            Self::InvalidTimeSpan {
                start_tick,
                end_tick,
            } => write!(
                f,
                "延长线时间区间非法：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::InvalidExtenderSpan {
                stack_id,
                x_start_sp,
                x_end_sp,
            } => write!(
                f,
                "堆叠 {stack_id} 延长线水平坐标非法：起点 {x_start_sp} 大于终点 {x_end_sp}"
            ),
            Self::OverlappingExtender {
                stack_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "堆叠 {stack_id} 的延长线时间区间 [{start_tick}, {end_tick}) 与前序堆叠重叠"
            ),
            Self::IncompatibleSlashAndAlteration { interval } => {
                write!(
                    f,
                    "音程 {interval} 同时指定了斜线变音记号与显式升降号，语义冲突"
                )
            }
            Self::EmptyStack { stack_id } => {
                write!(f, "数字低音堆叠 {stack_id} 既无音程行也未标记为 tasto solo")
            }
            Self::InvalidTickOrder {
                prev_tick,
                curr_tick,
            } => write!(
                f,
                "数字低音事件时值未按非递减排列：{prev_tick} -> {curr_tick}"
            ),
            Self::UnresolvedObstacleCollision {
                stack_id,
                shift_sp,
                budget_sp,
            } => write!(
                f,
                "堆叠 {stack_id} 避让障碍物所需垂直位移 {shift_sp} 超出预算 {budget_sp}"
            ),
            Self::DuplicatePitchInRealization { pitch } => {
                write!(f, "数字低音实现结果中出现重复 MIDI 音高：{pitch}")
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "MIDI 音高 {pitch} 超出有效范围 0..=127")
            }
            Self::InvalidKeySignature { fifths } => {
                write!(f, "调号五度圈索引 {fifths} 超出有效范围 -7..=7")
            }
            Self::InvalidRowOverrideHeight { value } => {
                write!(f, "行覆盖高度非法：{value}")
            }
            Self::MismatchedStaffId { expected, actual } => {
                write!(f, "谱表编号不一致：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for FiguredBassError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FigureAccidental {
    None,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
}

impl FigureAccidental {
    pub fn glyph_label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::Flat => "♭",
            Self::DoubleSharp => "𝄪",
            Self::DoubleFlat => "𝄫",
        }
    }

    pub fn semitone_delta(self) -> i8 {
        match self {
            Self::None | Self::Natural => 0,
            Self::Sharp => 1,
            Self::Flat => -1,
            Self::DoubleSharp => 2,
            Self::DoubleFlat => -2,
        }
    }

    pub fn width_sp(self, metrics: &FiguredBassMetrics) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Natural | Self::Sharp | Self::Flat => metrics.accidental_width_sp,
            Self::DoubleSharp | Self::DoubleFlat => metrics.accidental_width_sp * 1.45,
        }
    }

    pub fn is_present(self) -> bool {
        !matches!(self, Self::None)
    }

    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Natural => 1,
            Self::Sharp => 2,
            Self::Flat => 3,
            Self::DoubleSharp => 4,
            Self::DoubleFlat => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlashDirection {
    None,
    ForwardSlash,
    BackSlash,
    PlusSign,
}

impl SlashDirection {
    pub fn glyph_suffix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::ForwardSlash => "/",
            Self::BackSlash => "\\",
            Self::PlusSign => "+",
        }
    }

    pub fn semitone_hint(self) -> i8 {
        match self {
            Self::None => 0,
            Self::ForwardSlash | Self::PlusSign => 1,
            Self::BackSlash => -1,
        }
    }

    pub fn is_present(self) -> bool {
        !matches!(self, Self::None)
    }

    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::ForwardSlash => 1,
            Self::BackSlash => 2,
            Self::PlusSign => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FigureModifier {
    None,
    Parenthesized,
    Bracketed,
}

impl FigureModifier {
    fn extra_width_sp(self, metrics: &FiguredBassMetrics) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Parenthesized | Self::Bracketed => metrics.modifier_extra_width_sp * 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalPosition {
    BeforeNumber,
    AfterNumber,
    StackedAbove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StackVerticalAlignment {
    TopToBass,
    BottomToBass,
    AlignFirstRowBelowStaff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSide {
    BelowStaff,
    AboveStaff,
}

impl PlacementSide {
    fn code(self) -> u8 {
        match self {
            Self::BelowStaff => 0,
            Self::AboveStaff => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StackOrderPolicy {
    DescendingInterval,
    ExplicitPreserve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtenderLineStyle {
    Solid,
    Dashed,
    Dotted,
}

impl ExtenderLineStyle {
    fn code(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::Dashed => 1,
            Self::Dotted => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonicalChordPattern {
    RootPosition53,
    FirstInversion6,
    SecondInversion64,
    Seventh7,
    FirstInversion65,
    SecondInversion43,
    ThirdInversion42,
    Suspension43,
    Suspension76,
    Suspension98,
    Suspension23,
    TastoSolo,
    Custom,
}

impl CanonicalChordPattern {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::RootPosition53 => "原位三和弦（5/3）",
            Self::FirstInversion6 => "第一转位六和弦（6）",
            Self::SecondInversion64 => "第二转位四六和弦（6/4）",
            Self::Seventh7 => "原位七和弦（7）",
            Self::FirstInversion65 => "第一转位五六和弦（6/5）",
            Self::SecondInversion43 => "第二转位三四和弦（4/3）",
            Self::ThirdInversion42 => "第三转位二四和弦（4/2）",
            Self::Suspension43 => "四三延留音（4-3）",
            Self::Suspension76 => "七六延留音（7-6）",
            Self::Suspension98 => "九八延留音（9-8）",
            Self::Suspension23 => "二三延留音（2-3）",
            Self::TastoSolo => "仅奏低音（tasto solo）",
            Self::Custom => "自定义数字低音",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FigureRow {
    pub interval: Option<u8>,
    pub accidental: FigureAccidental,
    pub slash: SlashDirection,
    pub modifier: FigureModifier,
    pub accidental_position: AccidentalPosition,
    pub is_extender_origin: bool,
    pub override_height_sp: Option<f64>,
}

impl FigureRow {
    pub fn interval_only(interval: u8) -> Self {
        Self {
            interval: Some(interval),
            accidental: FigureAccidental::None,
            slash: SlashDirection::None,
            modifier: FigureModifier::None,
            accidental_position: AccidentalPosition::BeforeNumber,
            is_extender_origin: false,
            override_height_sp: None,
        }
    }

    pub fn standalone_accidental(accidental: FigureAccidental) -> Self {
        Self {
            interval: None,
            accidental,
            slash: SlashDirection::None,
            modifier: FigureModifier::None,
            accidental_position: AccidentalPosition::BeforeNumber,
            is_extender_origin: false,
            override_height_sp: None,
        }
    }

    pub fn with_accidental(mut self, accidental: FigureAccidental) -> Self {
        self.accidental = accidental;
        self
    }

    pub fn with_slash(mut self, slash: SlashDirection) -> Self {
        self.slash = slash;
        self
    }

    pub fn with_modifier(mut self, modifier: FigureModifier) -> Self {
        self.modifier = modifier;
        self
    }

    pub fn with_accidental_position(mut self, position: AccidentalPosition) -> Self {
        self.accidental_position = position;
        self
    }

    pub fn with_extender(mut self) -> Self {
        self.is_extender_origin = true;
        self
    }

    pub fn with_override_height(mut self, height_sp: f64) -> Self {
        self.override_height_sp = Some(height_sp);
        self
    }

    pub fn effective_interval(&self) -> u8 {
        self.interval.unwrap_or(3)
    }

    pub fn validate(&self) -> Result<(), FiguredBassError> {
        if let Some(value) = self.interval
            && !(1..=15).contains(&value)
        {
            return Err(FiguredBassError::InvalidInterval { value });
        }
        if self.slash.is_present() && self.accidental.is_present() {
            return Err(FiguredBassError::IncompatibleSlashAndAlteration {
                interval: self.effective_interval(),
            });
        }
        if let Some(h) = self.override_height_sp
            && (!h.is_finite() || h <= 0.0)
        {
            return Err(FiguredBassError::InvalidRowOverrideHeight { value: h });
        }
        Ok(())
    }

    pub fn formatted_token(&self) -> String {
        let mut core = String::new();
        let num_text = match self.interval {
            Some(v) => v.to_string(),
            None => String::new(),
        };
        let acc = self.accidental.glyph_label();
        let slash = self.slash.glyph_suffix();
        match self.accidental_position {
            AccidentalPosition::BeforeNumber | AccidentalPosition::StackedAbove => {
                core.push_str(acc);
                core.push_str(&num_text);
                core.push_str(slash);
            }
            AccidentalPosition::AfterNumber => {
                core.push_str(&num_text);
                core.push_str(slash);
                core.push_str(acc);
            }
        }
        match self.modifier {
            FigureModifier::None => core,
            FigureModifier::Parenthesized => format!("({core})"),
            FigureModifier::Bracketed => format!("[{core}]"),
        }
    }

    pub fn row_height_sp(&self, metrics: &FiguredBassMetrics) -> f64 {
        let base = self.override_height_sp.unwrap_or(metrics.row_height_sp);
        if matches!(self.accidental_position, AccidentalPosition::StackedAbove)
            && self.accidental.is_present()
            && self.interval.is_some()
        {
            base * 1.45
        } else {
            base
        }
    }

    pub fn row_width_sp(&self, metrics: &FiguredBassMetrics) -> f64 {
        let digit_count = match self.interval {
            Some(v) if v >= 10 => 2,
            Some(_) => 1,
            None => 0,
        };
        let num_w = f64::from(digit_count) * metrics.digit_width_sp;
        let acc_w = self.accidental.width_sp(metrics);
        let slash_w = if self.slash.is_present() {
            metrics.slash_extra_width_sp
        } else {
            0.0
        };
        let inner = match self.accidental_position {
            AccidentalPosition::StackedAbove if self.interval.is_some() => {
                (num_w + slash_w).max(acc_w)
            }
            AccidentalPosition::BeforeNumber
            | AccidentalPosition::AfterNumber
            | AccidentalPosition::StackedAbove => {
                let gap = if self.accidental.is_present() && self.interval.is_some() {
                    metrics.accidental_gap_sp
                } else {
                    0.0
                };
                num_w + slash_w + acc_w + gap
            }
        };
        inner + self.modifier.extra_width_sp(metrics)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassMetrics {
    pub row_height_sp: f64,
    pub row_gap_sp: f64,
    pub digit_width_sp: f64,
    pub accidental_width_sp: f64,
    pub accidental_gap_sp: f64,
    pub slash_extra_width_sp: f64,
    pub modifier_extra_width_sp: f64,
    pub staff_clearance_sp: f64,
    pub obstacle_clearance_sp: f64,
    pub max_shift_budget_sp: f64,
    pub extender_thickness_sp: f64,
    pub extender_min_length_sp: f64,
    pub extender_start_gap_sp: f64,
    pub extender_end_gap_sp: f64,
    pub horizontal_column_gap_sp: f64,
    pub max_stack_rows: usize,
    pub alignment: StackVerticalAlignment,
    pub order_policy: StackOrderPolicy,
}

impl FiguredBassMetrics {
    pub fn baroque_standard() -> Self {
        Self {
            row_height_sp: 1.65,
            row_gap_sp: 0.35,
            digit_width_sp: 1.05,
            accidental_width_sp: 0.78,
            accidental_gap_sp: 0.22,
            slash_extra_width_sp: 0.28,
            modifier_extra_width_sp: 0.45,
            staff_clearance_sp: 1.20,
            obstacle_clearance_sp: 0.45,
            max_shift_budget_sp: 8.0,
            extender_thickness_sp: 0.12,
            extender_min_length_sp: 1.0,
            extender_start_gap_sp: 0.25,
            extender_end_gap_sp: 0.30,
            horizontal_column_gap_sp: 0.60,
            max_stack_rows: 6,
            alignment: StackVerticalAlignment::AlignFirstRowBelowStaff,
            order_policy: StackOrderPolicy::DescendingInterval,
        }
    }

    pub fn modern_scholarly() -> Self {
        Self {
            row_height_sp: 1.75,
            row_gap_sp: 0.40,
            digit_width_sp: 1.10,
            accidental_width_sp: 0.85,
            accidental_gap_sp: 0.25,
            slash_extra_width_sp: 0.30,
            modifier_extra_width_sp: 0.50,
            staff_clearance_sp: 1.35,
            obstacle_clearance_sp: 0.55,
            max_shift_budget_sp: 10.0,
            extender_thickness_sp: 0.14,
            extender_min_length_sp: 1.2,
            extender_start_gap_sp: 0.30,
            extender_end_gap_sp: 0.35,
            horizontal_column_gap_sp: 0.75,
            max_stack_rows: 6,
            alignment: StackVerticalAlignment::AlignFirstRowBelowStaff,
            order_policy: StackOrderPolicy::DescendingInterval,
        }
    }

    pub fn compact_score() -> Self {
        Self {
            row_height_sp: 1.40,
            row_gap_sp: 0.25,
            digit_width_sp: 0.92,
            accidental_width_sp: 0.68,
            accidental_gap_sp: 0.18,
            slash_extra_width_sp: 0.22,
            modifier_extra_width_sp: 0.36,
            staff_clearance_sp: 0.95,
            obstacle_clearance_sp: 0.35,
            max_shift_budget_sp: 6.0,
            extender_thickness_sp: 0.10,
            extender_min_length_sp: 0.8,
            extender_start_gap_sp: 0.20,
            extender_end_gap_sp: 0.22,
            horizontal_column_gap_sp: 0.45,
            max_stack_rows: 5,
            alignment: StackVerticalAlignment::TopToBass,
            order_policy: StackOrderPolicy::DescendingInterval,
        }
    }

    pub fn validate(&self) -> Result<(), FiguredBassError> {
        let checks = [
            ("row_height_sp", self.row_height_sp, true),
            ("row_gap_sp", self.row_gap_sp, false),
            ("digit_width_sp", self.digit_width_sp, true),
            ("accidental_width_sp", self.accidental_width_sp, true),
            ("accidental_gap_sp", self.accidental_gap_sp, false),
            ("slash_extra_width_sp", self.slash_extra_width_sp, false),
            (
                "modifier_extra_width_sp",
                self.modifier_extra_width_sp,
                false,
            ),
            ("staff_clearance_sp", self.staff_clearance_sp, false),
            ("obstacle_clearance_sp", self.obstacle_clearance_sp, false),
            ("max_shift_budget_sp", self.max_shift_budget_sp, false),
            ("extender_thickness_sp", self.extender_thickness_sp, true),
            ("extender_min_length_sp", self.extender_min_length_sp, false),
            ("extender_start_gap_sp", self.extender_start_gap_sp, false),
            ("extender_end_gap_sp", self.extender_end_gap_sp, false),
            (
                "horizontal_column_gap_sp",
                self.horizontal_column_gap_sp,
                false,
            ),
        ];
        for (field, value, strictly_positive) in checks {
            let invalid = if strictly_positive {
                !value.is_finite() || value <= 0.0
            } else {
                !value.is_finite() || value < 0.0
            };
            if invalid {
                return Err(FiguredBassError::InvalidMetric { field, value });
            }
        }
        if self.max_stack_rows == 0 {
            return Err(FiguredBassError::InvalidMetric {
                field: "max_stack_rows",
                value: 0.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    NoteHead,
    LedgerLine,
    Stem,
    Slur,
    Dynamic,
    Lyric,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffObstacle {
    pub obstacle_id: String,
    pub kind: ObstacleKind,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_min_sp: f64,
    pub y_max_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassStack {
    pub stack_id: String,
    pub staff_id: String,
    pub tick: u64,
    pub end_tick: Option<u64>,
    pub x_sp: f64,
    pub end_x_sp: Option<f64>,
    pub bass_midi_pitch: u8,
    pub bass_diatonic_step: i32,
    pub rows: Vec<FigureRow>,
    pub is_tasto_solo: bool,
    pub is_cautionary: bool,
    pub extender_style: ExtenderLineStyle,
    pub placement: PlacementSide,
}

impl FiguredBassStack {
    pub fn validate(&self, metrics: &FiguredBassMetrics) -> Result<(), FiguredBassError> {
        if self.stack_id.trim().is_empty() {
            return Err(FiguredBassError::EmptyIdentifier { field: "stack_id" });
        }
        if self.staff_id.trim().is_empty() {
            return Err(FiguredBassError::EmptyIdentifier { field: "staff_id" });
        }
        if self.bass_midi_pitch > 127 {
            return Err(FiguredBassError::InvalidMidiPitch {
                pitch: self.bass_midi_pitch,
            });
        }
        if !self.x_sp.is_finite() {
            return Err(FiguredBassError::InvalidMetric {
                field: "x_sp",
                value: self.x_sp,
            });
        }
        if self.rows.is_empty() && !self.is_tasto_solo {
            return Err(FiguredBassError::EmptyStack {
                stack_id: self.stack_id.clone(),
            });
        }
        if self.rows.len() > metrics.max_stack_rows {
            return Err(FiguredBassError::InvalidStackDepth {
                count: self.rows.len(),
                max: metrics.max_stack_rows,
            });
        }
        if let Some(end_tick) = self.end_tick
            && end_tick <= self.tick
        {
            return Err(FiguredBassError::InvalidTimeSpan {
                start_tick: self.tick,
                end_tick,
            });
        }
        if let Some(end_x_sp) = self.end_x_sp
            && (!end_x_sp.is_finite() || end_x_sp < self.x_sp)
        {
            return Err(FiguredBassError::InvalidExtenderSpan {
                stack_id: self.stack_id.clone(),
                x_start_sp: self.x_sp,
                x_end_sp: end_x_sp,
            });
        }
        for row in &self.rows {
            row.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedRow {
    pub row_index: usize,
    pub token: String,
    pub interval: Option<u8>,
    pub accidental: FigureAccidental,
    pub slash: SlashDirection,
    pub x_center_sp: f64,
    pub x_min_sp: f64,
    pub x_max_sp: f64,
    pub y_top_sp: f64,
    pub y_bottom_sp: f64,
    pub accidental_x_sp: Option<f64>,
    pub has_extender: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtenderSegment {
    pub stack_id: String,
    pub row_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_sp: f64,
    pub thickness_sp: f64,
    pub style: ExtenderLineStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedStack {
    pub stack_id: String,
    pub staff_id: String,
    pub tick: u64,
    pub pattern: CanonicalChordPattern,
    pub placement: PlacementSide,
    pub is_tasto_solo: bool,
    pub is_cautionary: bool,
    pub rows: Vec<PositionedRow>,
    pub extenders: Vec<ExtenderSegment>,
    pub bbox_x_min_sp: f64,
    pub bbox_x_max_sp: f64,
    pub bbox_y_min_sp: f64,
    pub bbox_y_max_sp: f64,
    pub baseline_shift_sp: f64,
    pub avoided_obstacles: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemLayoutPlan {
    pub staff_id: String,
    pub system_index: usize,
    pub stacks: Vec<PositionedStack>,
    pub shared_below_top_y_sp: f64,
    pub shared_above_bottom_y_sp: f64,
    pub max_stack_depth: usize,
    pub collision_resolutions: usize,
    pub horizontal_adjustments: usize,
    pub total_extenders: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub fifths: i8,
    pub is_minor: bool,
}

impl KeySignature {
    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            is_minor: false,
        }
    }

    pub fn validate(&self) -> Result<(), FiguredBassError> {
        if !(-7..=7).contains(&self.fifths) {
            return Err(FiguredBassError::InvalidKeySignature {
                fifths: self.fifths,
            });
        }
        Ok(())
    }

    fn tonic_pitch_class(&self) -> u8 {
        let major_tonic = (i16::from(self.fifths) * 7).rem_euclid(12) as u8;
        if self.is_minor {
            (major_tonic + 9) % 12
        } else {
            major_tonic
        }
    }

    fn accidental_delta_for_natural_pc(&self, natural_pc: u8) -> i8 {
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if SHARP_ORDER_PC
                .iter()
                .take(count)
                .any(|&pc| pc == natural_pc)
            {
                return 1;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if FLAT_ORDER_PC.iter().take(count).any(|&pc| pc == natural_pc) {
                return -1;
            }
        }
        0
    }

    fn diatonic_pitch_classes(&self) -> [u8; 7] {
        let tonic = self.tonic_pitch_class();
        let offsets = if self.is_minor {
            NATURAL_MINOR_OFFSETS
        } else {
            MAJOR_SCALE_OFFSETS
        };
        let mut out = [0u8; 7];
        for (i, offset) in offsets.iter().enumerate() {
            out[i] = (tonic + *offset) % 12;
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedChord {
    pub bass_midi: u8,
    pub upper_pitches: Vec<u8>,
    pub pattern: CanonicalChordPattern,
}

pub fn normalize_rows(
    rows: &[FigureRow],
    order_policy: StackOrderPolicy,
) -> Result<Vec<FigureRow>, FiguredBassError> {
    let mut normalized = Vec::with_capacity(rows.len());
    for row in rows {
        row.validate()?;
        normalized.push(row.clone());
    }
    if matches!(order_policy, StackOrderPolicy::DescendingInterval) {
        normalized.sort_by(|a, b| {
            b.effective_interval()
                .cmp(&a.effective_interval())
                .then_with(|| a.interval.is_some().cmp(&b.interval.is_some()).reverse())
                .then_with(|| a.accidental.code().cmp(&b.accidental.code()))
                .then_with(|| a.slash.code().cmp(&b.slash.code()))
        });
    }
    Ok(normalized)
}

pub fn classify_stack(rows: &[FigureRow], is_tasto_solo: bool) -> CanonicalChordPattern {
    if is_tasto_solo {
        return CanonicalChordPattern::TastoSolo;
    }
    let mut intervals: Vec<u8> = rows.iter().map(FigureRow::effective_interval).collect();
    intervals.sort_unstable_by(|a, b| b.cmp(a));
    intervals.dedup();
    match intervals.as_slice() {
        [5, 3] | [5] | [3] => CanonicalChordPattern::RootPosition53,
        [6] | [6, 3] => CanonicalChordPattern::FirstInversion6,
        [6, 4] => CanonicalChordPattern::SecondInversion64,
        [7] | [7, 5, 3] | [7, 3] => CanonicalChordPattern::Seventh7,
        [6, 5] | [6, 5, 3] => CanonicalChordPattern::FirstInversion65,
        [6, 4, 3] | [4, 3] => CanonicalChordPattern::SecondInversion43,
        [6, 4, 2] | [4, 2] | [2] => CanonicalChordPattern::ThirdInversion42,
        [4] => CanonicalChordPattern::Suspension43,
        [7, 6] => CanonicalChordPattern::Suspension76,
        [9, 8] => CanonicalChordPattern::Suspension98,
        [3, 2] => CanonicalChordPattern::Suspension23,
        _ => CanonicalChordPattern::Custom,
    }
}

fn horizontal_overlap(a_min: f64, a_max: f64, b_min: f64, b_max: f64) -> bool {
    a_min < b_max && b_min < a_max
}

fn vertical_overlap(a_min: f64, a_max: f64, b_min: f64, b_max: f64) -> bool {
    a_min < b_max && b_min < a_max
}

fn shift_positioned_stack(stack: &mut PositionedStack, dy_sp: f64) {
    for row in &mut stack.rows {
        row.y_top_sp += dy_sp;
        row.y_bottom_sp += dy_sp;
    }
    for ext in &mut stack.extenders {
        ext.y_sp += dy_sp;
    }
    stack.bbox_y_min_sp += dy_sp;
    stack.bbox_y_max_sp += dy_sp;
    stack.baseline_shift_sp += dy_sp;
}

fn shift_positioned_stack_x(stack: &mut PositionedStack, dx_sp: f64) {
    for row in &mut stack.rows {
        row.x_center_sp += dx_sp;
        row.x_min_sp += dx_sp;
        row.x_max_sp += dx_sp;
        if let Some(ax) = &mut row.accidental_x_sp {
            *ax += dx_sp;
        }
    }
    for ext in &mut stack.extenders {
        ext.x_start_sp += dx_sp;
    }
    stack.bbox_x_min_sp += dx_sp;
    stack.bbox_x_max_sp += dx_sp;
}

fn resolve_stack_collisions(
    stack: &mut PositionedStack,
    obstacles: &[StaffObstacle],
    metrics: &FiguredBassMetrics,
) -> Result<(), FiguredBassError> {
    let mut cumulative_shift: f64 = 0.0;
    for _ in 0..=obstacles.len() {
        let mut required_shift: f64 = 0.0;
        let mut hit_ids: Vec<String> = Vec::new();
        for obs in obstacles {
            if !horizontal_overlap(
                stack.bbox_x_min_sp,
                stack.bbox_x_max_sp,
                obs.x_start_sp,
                obs.x_end_sp,
            ) {
                continue;
            }
            let obs_min = obs.y_min_sp - metrics.obstacle_clearance_sp;
            let obs_max = obs.y_max_sp + metrics.obstacle_clearance_sp;
            if vertical_overlap(stack.bbox_y_min_sp, stack.bbox_y_max_sp, obs_min, obs_max) {
                let delta = match stack.placement {
                    PlacementSide::BelowStaff => obs_min - stack.bbox_y_max_sp,
                    PlacementSide::AboveStaff => obs_max - stack.bbox_y_min_sp,
                };
                if delta.abs() > required_shift.abs() {
                    required_shift = delta;
                }
                hit_ids.push(obs.obstacle_id.clone());
            }
        }
        if hit_ids.is_empty() || required_shift.abs() <= 1e-9 {
            return Ok(());
        }
        let next_cumulative = cumulative_shift + required_shift;
        if next_cumulative.abs() > metrics.max_shift_budget_sp + 1e-9 {
            return Err(FiguredBassError::UnresolvedObstacleCollision {
                stack_id: stack.stack_id.clone(),
                shift_sp: next_cumulative.abs(),
                budget_sp: metrics.max_shift_budget_sp,
            });
        }
        shift_positioned_stack(stack, required_shift);
        cumulative_shift = next_cumulative;
        for id in hit_ids {
            stack.avoided_obstacles.insert(id);
        }
    }
    Ok(())
}

pub fn layout_stack(
    stack: &FiguredBassStack,
    metrics: &FiguredBassMetrics,
    obstacles: &[StaffObstacle],
) -> Result<PositionedStack, FiguredBassError> {
    metrics.validate()?;
    stack.validate(metrics)?;
    let ordered_rows = normalize_rows(&stack.rows, metrics.order_policy)?;
    let pattern = classify_stack(&ordered_rows, stack.is_tasto_solo);

    let mut row_heights = Vec::with_capacity(ordered_rows.len());
    let mut row_widths = Vec::with_capacity(ordered_rows.len());
    let mut max_width = if stack.is_tasto_solo {
        metrics.digit_width_sp * 2.2
    } else {
        0.0
    };
    let mut total_height = if stack.is_tasto_solo {
        metrics.row_height_sp
    } else {
        0.0
    };

    for (idx, row) in ordered_rows.iter().enumerate() {
        let h = row.row_height_sp(metrics);
        let w = row.row_width_sp(metrics);
        row_heights.push(h);
        row_widths.push(w);
        if w > max_width {
            max_width = w;
        }
        total_height += h;
        if idx > 0 {
            total_height += metrics.row_gap_sp;
        }
    }

    let anchor_top_y = match stack.placement {
        PlacementSide::BelowStaff => -metrics.staff_clearance_sp,
        PlacementSide::AboveStaff => {
            DEFAULT_STAFF_HEIGHT_SP + metrics.staff_clearance_sp + total_height
        }
    };

    let mut positioned_rows = Vec::with_capacity(ordered_rows.len());
    let mut extenders = Vec::new();

    if stack.is_tasto_solo && ordered_rows.is_empty() {
        let y_top = anchor_top_y;
        let y_bottom = y_top - metrics.row_height_sp;
        let half_w = max_width * 0.5;
        positioned_rows.push(PositionedRow {
            row_index: 0,
            token: "t.s.".to_string(),
            interval: None,
            accidental: FigureAccidental::None,
            slash: SlashDirection::None,
            x_center_sp: stack.x_sp,
            x_min_sp: stack.x_sp - half_w,
            x_max_sp: stack.x_sp + half_w,
            y_top_sp: y_top,
            y_bottom_sp: y_bottom,
            accidental_x_sp: None,
            has_extender: false,
        });
    } else {
        let mut cursor_y = anchor_top_y;
        for (idx, row) in ordered_rows.iter().enumerate() {
            let h = row_heights[idx];
            let w = row_widths[idx];
            let half_w = w * 0.5;
            let x_min = stack.x_sp - half_w;
            let x_max = stack.x_sp + half_w;
            let y_top = cursor_y;
            let y_bottom = cursor_y - h;
            let accidental_x_sp = if row.accidental.is_present() {
                let acc_w = row.accidental.width_sp(metrics);
                match row.accidental_position {
                    AccidentalPosition::BeforeNumber => Some(x_min + acc_w * 0.5),
                    AccidentalPosition::AfterNumber => Some(x_max - acc_w * 0.5),
                    AccidentalPosition::StackedAbove => Some(stack.x_sp),
                }
            } else {
                None
            };

            let mut has_extender = false;
            if row.is_extender_origin
                && let (Some(end_tick), Some(end_x)) = (stack.end_tick, stack.end_x_sp)
            {
                let ext_start = x_max + metrics.extender_start_gap_sp;
                let ext_end = end_x - metrics.extender_end_gap_sp;
                if ext_end - ext_start >= metrics.extender_min_length_sp {
                    has_extender = true;
                    extenders.push(ExtenderSegment {
                        stack_id: stack.stack_id.clone(),
                        row_index: idx,
                        start_tick: stack.tick,
                        end_tick,
                        x_start_sp: ext_start,
                        x_end_sp: ext_end,
                        y_sp: y_bottom + metrics.extender_thickness_sp * 0.5,
                        thickness_sp: metrics.extender_thickness_sp,
                        style: stack.extender_style,
                    });
                }
            }

            positioned_rows.push(PositionedRow {
                row_index: idx,
                token: row.formatted_token(),
                interval: row.interval,
                accidental: row.accidental,
                slash: row.slash,
                x_center_sp: stack.x_sp,
                x_min_sp: x_min,
                x_max_sp: x_max,
                y_top_sp: y_top,
                y_bottom_sp: y_bottom,
                accidental_x_sp,
                has_extender,
            });
            cursor_y = y_bottom - metrics.row_gap_sp;
        }
    }

    let half_max_w = max_width * 0.5;
    let bbox_x_min_sp = stack.x_sp - half_max_w;
    let bbox_x_max_sp = stack.x_sp + half_max_w;
    let bbox_y_max_sp = positioned_rows
        .iter()
        .map(|r| r.y_top_sp)
        .fold(f64::NEG_INFINITY, f64::max);
    let bbox_y_min_sp = positioned_rows
        .iter()
        .map(|r| r.y_bottom_sp)
        .fold(f64::INFINITY, f64::min);

    let mut positioned = PositionedStack {
        stack_id: stack.stack_id.clone(),
        staff_id: stack.staff_id.clone(),
        tick: stack.tick,
        pattern,
        placement: stack.placement,
        is_tasto_solo: stack.is_tasto_solo,
        is_cautionary: stack.is_cautionary,
        rows: positioned_rows,
        extenders,
        bbox_x_min_sp,
        bbox_x_max_sp,
        bbox_y_min_sp,
        bbox_y_max_sp,
        baseline_shift_sp: 0.0,
        avoided_obstacles: BTreeSet::new(),
    };

    resolve_stack_collisions(&mut positioned, obstacles, metrics)?;
    Ok(positioned)
}

pub fn layout_system(
    staff_id: &str,
    system_index: usize,
    stacks: &[FiguredBassStack],
    metrics: &FiguredBassMetrics,
    obstacles: &[StaffObstacle],
    align_baselines: bool,
) -> Result<SystemLayoutPlan, FiguredBassError> {
    if staff_id.trim().is_empty() {
        return Err(FiguredBassError::EmptyIdentifier { field: "staff_id" });
    }
    metrics.validate()?;

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut prev_tick_by_side: BTreeMap<PlacementSide, u64> = BTreeMap::new();
    let mut last_extender_end_by_side: BTreeMap<PlacementSide, u64> = BTreeMap::new();

    for stack in stacks {
        stack.validate(metrics)?;
        if stack.staff_id != staff_id {
            return Err(FiguredBassError::MismatchedStaffId {
                expected: staff_id.to_string(),
                actual: stack.staff_id.clone(),
            });
        }
        if !seen_ids.insert(stack.stack_id.clone()) {
            return Err(FiguredBassError::DuplicateStackId {
                stack_id: stack.stack_id.clone(),
            });
        }
        if let Some(&prev_tick) = prev_tick_by_side.get(&stack.placement)
            && stack.tick < prev_tick
        {
            return Err(FiguredBassError::InvalidTickOrder {
                prev_tick,
                curr_tick: stack.tick,
            });
        }
        if let Some(&ext_end) = last_extender_end_by_side.get(&stack.placement)
            && stack.tick < ext_end
        {
            return Err(FiguredBassError::OverlappingExtender {
                stack_id: stack.stack_id.clone(),
                start_tick: stack.tick,
                end_tick: ext_end,
            });
        }
        prev_tick_by_side.insert(stack.placement, stack.tick);
        if let Some(end_tick) = stack.end_tick {
            last_extender_end_by_side.insert(stack.placement, end_tick);
        }
    }

    let mut positioned_stacks = Vec::with_capacity(stacks.len());
    for stack in stacks {
        positioned_stacks.push(layout_stack(stack, metrics, obstacles)?);
    }

    let mut shared_below_top_y_sp = -metrics.staff_clearance_sp;
    let mut shared_above_bottom_y_sp = DEFAULT_STAFF_HEIGHT_SP + metrics.staff_clearance_sp;

    let mut has_below = false;
    let mut has_above = false;
    for ps in &positioned_stacks {
        match ps.placement {
            PlacementSide::BelowStaff => {
                if !has_below || ps.bbox_y_max_sp < shared_below_top_y_sp {
                    shared_below_top_y_sp = ps.bbox_y_max_sp;
                    has_below = true;
                }
            }
            PlacementSide::AboveStaff => {
                if !has_above || ps.bbox_y_min_sp > shared_above_bottom_y_sp {
                    shared_above_bottom_y_sp = ps.bbox_y_min_sp;
                    has_above = true;
                }
            }
        }
    }

    let mut collision_resolutions = 0usize;
    if align_baselines
        && matches!(
            metrics.alignment,
            StackVerticalAlignment::AlignFirstRowBelowStaff
        )
    {
        for ps in &mut positioned_stacks {
            match ps.placement {
                PlacementSide::BelowStaff => {
                    let dy = shared_below_top_y_sp - ps.bbox_y_max_sp;
                    if dy.abs() > 1e-9 {
                        shift_positioned_stack(ps, dy);
                    }
                }
                PlacementSide::AboveStaff => {
                    let dy = shared_above_bottom_y_sp - ps.bbox_y_min_sp;
                    if dy.abs() > 1e-9 {
                        shift_positioned_stack(ps, dy);
                    }
                }
            }
        }
    }

    let mut horizontal_adjustments = 0usize;
    let mut right_edge_by_side: BTreeMap<PlacementSide, f64> = BTreeMap::new();
    for ps in &mut positioned_stacks {
        if let Some(&prev_right) = right_edge_by_side.get(&ps.placement) {
            let min_allowed_left = prev_right + metrics.horizontal_column_gap_sp;
            if ps.bbox_x_min_sp < min_allowed_left {
                let dx = min_allowed_left - ps.bbox_x_min_sp;
                shift_positioned_stack_x(ps, dx);
                horizontal_adjustments += 1;
            }
        }
        right_edge_by_side.insert(ps.placement, ps.bbox_x_max_sp);
        if !ps.avoided_obstacles.is_empty() {
            collision_resolutions += 1;
        }
    }

    let max_stack_depth = positioned_stacks
        .iter()
        .map(|s| s.rows.len())
        .max()
        .unwrap_or(0);
    let total_extenders = positioned_stacks.iter().map(|s| s.extenders.len()).sum();

    let mut plan = SystemLayoutPlan {
        staff_id: staff_id.to_string(),
        system_index,
        stacks: positioned_stacks,
        shared_below_top_y_sp,
        shared_above_bottom_y_sp,
        max_stack_depth,
        collision_resolutions,
        horizontal_adjustments,
        total_extenders,
        fingerprint: String::new(),
    };
    plan.fingerprint = compute_plan_fingerprint(&plan);
    Ok(plan)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn quantize_sp(value: f64) -> i64 {
    (value * 1000.0).round() as i64
}

pub fn compute_plan_fingerprint(plan: &SystemLayoutPlan) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, plan.staff_id.as_bytes());
    hash = fnv1a_update(hash, &plan.system_index.to_le_bytes());
    hash = fnv1a_update(hash, &quantize_sp(plan.shared_below_top_y_sp).to_le_bytes());
    hash = fnv1a_update(
        hash,
        &quantize_sp(plan.shared_above_bottom_y_sp).to_le_bytes(),
    );
    hash = fnv1a_update(hash, &plan.stacks.len().to_le_bytes());
    for stack in &plan.stacks {
        hash = fnv1a_update(hash, stack.stack_id.as_bytes());
        hash = fnv1a_update(hash, &stack.tick.to_le_bytes());
        hash = fnv1a_update(hash, &[stack.placement.code()]);
        hash = fnv1a_update(hash, &quantize_sp(stack.bbox_x_min_sp).to_le_bytes());
        hash = fnv1a_update(hash, &quantize_sp(stack.bbox_y_min_sp).to_le_bytes());
        hash = fnv1a_update(hash, &quantize_sp(stack.bbox_y_max_sp).to_le_bytes());
        for row in &stack.rows {
            hash = fnv1a_update(hash, row.token.as_bytes());
            hash = fnv1a_update(hash, &[row.accidental.code(), row.slash.code()]);
            hash = fnv1a_update(hash, &quantize_sp(row.y_top_sp).to_le_bytes());
            hash = fnv1a_update(hash, &quantize_sp(row.y_bottom_sp).to_le_bytes());
        }
        for ext in &stack.extenders {
            hash = fnv1a_update(hash, &ext.start_tick.to_le_bytes());
            hash = fnv1a_update(hash, &ext.end_tick.to_le_bytes());
            hash = fnv1a_update(hash, &[ext.style.code()]);
            hash = fnv1a_update(hash, &quantize_sp(ext.x_start_sp).to_le_bytes());
            hash = fnv1a_update(hash, &quantize_sp(ext.x_end_sp).to_le_bytes());
        }
        for obs_id in &stack.avoided_obstacles {
            hash = fnv1a_update(hash, obs_id.as_bytes());
        }
    }
    format!("fbstack-v1:{hash:016x}")
}

fn find_scale_degree_index(bass_pc: u8, scale_pcs: &[u8; 7]) -> usize {
    if let Some((idx, _)) = scale_pcs.iter().enumerate().find(|&(_, &pc)| pc == bass_pc) {
        return idx;
    }
    for (idx, &pc) in scale_pcs.iter().enumerate() {
        let diff = (i16::from(bass_pc) - i16::from(pc)).rem_euclid(12);
        if diff == 1 {
            return idx;
        }
    }
    0
}

pub fn resolve_diatonic_interval_midi(
    bass_midi: u8,
    interval: u8,
    accidental: FigureAccidental,
    slash: SlashDirection,
    key: &KeySignature,
) -> Result<u8, FiguredBassError> {
    if bass_midi > 127 {
        return Err(FiguredBassError::InvalidMidiPitch { pitch: bass_midi });
    }
    if !(1..=15).contains(&interval) {
        return Err(FiguredBassError::InvalidInterval { value: interval });
    }
    key.validate()?;
    if slash.is_present() && accidental.is_present() {
        return Err(FiguredBassError::IncompatibleSlashAndAlteration { interval });
    }

    let scale_pcs = key.diatonic_pitch_classes();
    let bass_pc = bass_midi % 12;
    let bass_deg = find_scale_degree_index(bass_pc, &scale_pcs);
    let target_deg = (bass_deg + usize::from(interval - 1)) % 7;
    let octave_span = (interval - 1) / 7;
    let raw_target_pc = scale_pcs[target_deg];

    let natural_offset_from_bass = (i16::from(raw_target_pc) - i16::from(bass_pc)).rem_euclid(12);
    let base_midi = i16::from(bass_midi) + i16::from(octave_span) * 12 + natural_offset_from_bass;

    let alteration = if slash.is_present() {
        i16::from(slash.semitone_hint())
    } else if accidental.is_present() {
        let key_delta = i16::from(key.accidental_delta_for_natural_pc(raw_target_pc));
        i16::from(accidental.semitone_delta()) - key_delta
    } else {
        0
    };

    let final_midi = base_midi + alteration;
    if !(0..=127).contains(&final_midi) {
        return Err(FiguredBassError::InvalidMidiPitch {
            pitch: final_midi.clamp(0, 255) as u8,
        });
    }
    Ok(final_midi as u8)
}

pub fn realize_stack(
    stack: &FiguredBassStack,
    key: &KeySignature,
) -> Result<RealizedChord, FiguredBassError> {
    let metrics = FiguredBassMetrics::baroque_standard();
    stack.validate(&metrics)?;
    key.validate()?;

    let pattern = classify_stack(&stack.rows, stack.is_tasto_solo);
    if stack.is_tasto_solo {
        return Ok(RealizedChord {
            bass_midi: stack.bass_midi_pitch,
            upper_pitches: Vec::new(),
            pattern,
        });
    }

    let mut upper_set = BTreeSet::new();
    for row in &stack.rows {
        let interval = row.effective_interval();
        let midi = resolve_diatonic_interval_midi(
            stack.bass_midi_pitch,
            interval,
            row.accidental,
            row.slash,
            key,
        )?;
        if !upper_set.insert(midi) {
            return Err(FiguredBassError::DuplicatePitchInRealization { pitch: midi });
        }
    }

    Ok(RealizedChord {
        bass_midi: stack.bass_midi_pitch,
        upper_pitches: upper_set.into_iter().collect(),
        pattern,
    })
}

#[cfg(test)]
mod tests;
