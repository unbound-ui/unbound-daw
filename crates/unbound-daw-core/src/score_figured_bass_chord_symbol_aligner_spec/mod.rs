use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPS_SP: f64 = 1e-6;
const MIN_CLEARANCE_SP: f64 = 0.05;
const MAX_SYSTEM_WIDTH_SP: f64 = 5000.0;
const MAX_STAFF_HEIGHT_SP: f64 = 24.0;
const MAX_STACK_ROWS_LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum AlignerError {
    EmptyId {
        field: &'static str,
    },
    DuplicateId {
        entity: &'static str,
        id: String,
    },
    InvalidMetric {
        field: &'static str,
        value: f64,
    },
    InvalidTickRange {
        id: String,
        start_tick: u64,
        end_tick: u64,
    },
    MissingBeatColumn {
        id: String,
        tick: u64,
    },
    StackTooTall {
        id: String,
        row_count: usize,
        limit: usize,
    },
    EmptyFigureStack {
        id: String,
    },
    InvalidFigureInterval {
        id: String,
        interval: u8,
    },
    InvalidRootPitch {
        id: String,
        root: String,
    },
    InvalidMeasureIndex {
        id: String,
    },
    CrossLayerSeparationFailed {
        staff_id: u32,
    },
    UnresolvedCollision {
        layer: &'static str,
        left_id: String,
        right_id: String,
    },
    InvalidConfig {
        reason: String,
    },
}

impl AlignerError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyId { field } => format!("字段 {field} 的标识不能为空"),
            Self::DuplicateId { entity, id } => format!("{entity} 存在重复标识：{id}"),
            Self::InvalidMetric { field, value } => {
                format!("参数 {field} 的数值无效（必须为有限且合法的 sp 值）：{value}")
            }
            Self::InvalidTickRange {
                id,
                start_tick,
                end_tick,
            } => {
                format!("事件 {id} 的时间区间无效：起始 {start_tick} 大于或等于结束 {end_tick}")
            }
            Self::MissingBeatColumn { id, tick } => {
                format!("事件 {id} 在 tick={tick} 处找不到对应的节奏列锚点")
            }
            Self::StackTooTall {
                id,
                row_count,
                limit,
            } => {
                format!("数字低音 {id} 的堆叠层数 {row_count} 超过上限 {limit}")
            }
            Self::EmptyFigureStack { id } => {
                format!("数字低音 {id} 必须至少包含一行数字或变音记号")
            }
            Self::InvalidFigureInterval { id, interval } => {
                format!("数字低音 {id} 包含无效的音程数字：{interval}")
            }
            Self::InvalidRootPitch { id, root } => {
                format!("和弦标记 {id} 的根音名称无效：{root}")
            }
            Self::InvalidMeasureIndex { id } => {
                format!("元素 {id} 的小节索引无效")
            }
            Self::CrossLayerSeparationFailed { staff_id } => {
                format!("谱表 {staff_id} 的数字低音与和弦标记同侧分层避让失败")
            }
            Self::UnresolvedCollision {
                layer,
                left_id,
                right_id,
            } => {
                format!("{layer} 层存在无法消除的水平重叠：{left_id} 与 {right_id}")
            }
            Self::InvalidConfig { reason } => format!("对齐配置无效：{reason}"),
        }
    }
}

impl fmt::Display for AlignerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for AlignerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerticalPlacement {
    AboveStaff,
    BelowStaff,
}

impl VerticalPlacement {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AboveStaff => "谱表上方",
            Self::BelowStaff => "谱表下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerticalAnchorMode {
    UnifiedSystemBaseline,
    LocalContourFollowing,
    HybridGroupBaseline,
}

impl VerticalAnchorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnifiedSystemBaseline => "整行统一基线",
            Self::LocalContourFollowing => "局部轮廓跟随",
            Self::HybridGroupBaseline => "分小节分组基线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowAlignmentPolicy {
    TopAligned,
    BottomAligned,
    FirstFigureAligned,
}

impl RowAlignmentPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TopAligned => "顶端对齐",
            Self::BottomAligned => "底端对齐",
            Self::FirstFigureAligned => "首行数字对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalPosition {
    LeftOfFigure,
    RightOfFigure,
    OverFigure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlashBassStyle {
    Inline,
    Subscript,
    StackedFraction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtenderPolicy {
    StopBeforeNextFigure,
    StopAtBarline,
    ContinueAcrossBarline,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignerConfig {
    pub staff_height_sp: f64,
    pub system_width_sp: f64,
    pub mm_per_sp: f64,
    pub chord_placement: VerticalPlacement,
    pub figured_bass_placement: VerticalPlacement,
    pub chord_anchor_mode: VerticalAnchorMode,
    pub figured_bass_anchor_mode: VerticalAnchorMode,
    pub row_alignment: RowAlignmentPolicy,
    pub accidental_position: AccidentalPosition,
    pub slash_bass_style: SlashBassStyle,
    pub extender_policy: ExtenderPolicy,
    pub sort_figures_descending: bool,
    pub strict_collision_mode: bool,
    pub chord_above_clearance_sp: f64,
    pub figured_bass_below_clearance_sp: f64,
    pub lyric_interlock_clearance_sp: f64,
    pub slur_clearance_sp: f64,
    pub cross_layer_gap_sp: f64,
    pub figure_row_pitch_sp: f64,
    pub figure_row_height_sp: f64,
    pub figure_column_gap_sp: f64,
    pub chord_horizontal_gap_sp: f64,
    pub chord_height_sp: f64,
    pub max_horizontal_nudge_sp: f64,
    pub max_stack_rows: usize,
    pub extender_thickness_sp: f64,
    pub extender_gap_after_figure_sp: f64,
    pub extender_min_length_sp: f64,
    pub barline_padding_sp: f64,
}

impl Default for AlignerConfig {
    fn default() -> Self {
        Self {
            staff_height_sp: 4.0,
            system_width_sp: 100.0,
            mm_per_sp: 1.75,
            chord_placement: VerticalPlacement::AboveStaff,
            figured_bass_placement: VerticalPlacement::BelowStaff,
            chord_anchor_mode: VerticalAnchorMode::UnifiedSystemBaseline,
            figured_bass_anchor_mode: VerticalAnchorMode::UnifiedSystemBaseline,
            row_alignment: RowAlignmentPolicy::TopAligned,
            accidental_position: AccidentalPosition::LeftOfFigure,
            slash_bass_style: SlashBassStyle::Inline,
            extender_policy: ExtenderPolicy::StopBeforeNextFigure,
            sort_figures_descending: true,
            strict_collision_mode: false,
            chord_above_clearance_sp: 1.50,
            figured_bass_below_clearance_sp: 1.20,
            lyric_interlock_clearance_sp: 0.60,
            slur_clearance_sp: 0.35,
            cross_layer_gap_sp: 0.90,
            figure_row_pitch_sp: 1.45,
            figure_row_height_sp: 1.15,
            figure_column_gap_sp: 0.25,
            chord_horizontal_gap_sp: 0.35,
            chord_height_sp: 1.65,
            max_horizontal_nudge_sp: 4.0,
            max_stack_rows: 4,
            extender_thickness_sp: 0.14,
            extender_gap_after_figure_sp: 0.25,
            extender_min_length_sp: 0.80,
            barline_padding_sp: 0.45,
        }
    }
}

impl AlignerConfig {
    pub fn validate(&self) -> Result<(), AlignerError> {
        validate_positive_range(
            "staff_height_sp",
            self.staff_height_sp,
            1.0,
            MAX_STAFF_HEIGHT_SP,
        )?;
        validate_positive_range(
            "system_width_sp",
            self.system_width_sp,
            10.0,
            MAX_SYSTEM_WIDTH_SP,
        )?;
        validate_positive_range("mm_per_sp", self.mm_per_sp, 0.5, 5.0)?;
        validate_positive_range(
            "chord_above_clearance_sp",
            self.chord_above_clearance_sp,
            MIN_CLEARANCE_SP,
            20.0,
        )?;
        validate_positive_range(
            "figured_bass_below_clearance_sp",
            self.figured_bass_below_clearance_sp,
            MIN_CLEARANCE_SP,
            20.0,
        )?;
        validate_positive_range(
            "lyric_interlock_clearance_sp",
            self.lyric_interlock_clearance_sp,
            MIN_CLEARANCE_SP,
            10.0,
        )?;
        validate_positive_range(
            "slur_clearance_sp",
            self.slur_clearance_sp,
            MIN_CLEARANCE_SP,
            10.0,
        )?;
        validate_positive_range(
            "cross_layer_gap_sp",
            self.cross_layer_gap_sp,
            MIN_CLEARANCE_SP,
            10.0,
        )?;
        validate_positive_range("figure_row_pitch_sp", self.figure_row_pitch_sp, 0.6, 5.0)?;
        validate_positive_range("figure_row_height_sp", self.figure_row_height_sp, 0.5, 4.0)?;
        validate_positive_range("figure_column_gap_sp", self.figure_column_gap_sp, 0.05, 6.0)?;
        validate_positive_range(
            "chord_horizontal_gap_sp",
            self.chord_horizontal_gap_sp,
            0.05,
            6.0,
        )?;
        validate_positive_range("chord_height_sp", self.chord_height_sp, 0.8, 6.0)?;
        validate_non_negative_range(
            "max_horizontal_nudge_sp",
            self.max_horizontal_nudge_sp,
            24.0,
        )?;
        validate_positive_range(
            "extender_thickness_sp",
            self.extender_thickness_sp,
            0.04,
            0.6,
        )?;
        validate_non_negative_range(
            "extender_gap_after_figure_sp",
            self.extender_gap_after_figure_sp,
            4.0,
        )?;
        validate_non_negative_range("extender_min_length_sp", self.extender_min_length_sp, 20.0)?;
        validate_non_negative_range("barline_padding_sp", self.barline_padding_sp, 5.0)?;
        if self.figure_row_pitch_sp + EPS_SP < self.figure_row_height_sp {
            return Err(AlignerError::InvalidConfig {
                reason: "数字低音行距 figure_row_pitch_sp 不能小于单行高度 figure_row_height_sp"
                    .to_string(),
            });
        }
        if self.max_stack_rows == 0 || self.max_stack_rows > MAX_STACK_ROWS_LIMIT {
            return Err(AlignerError::InvalidConfig {
                reason: format!("max_stack_rows 必须位于 1..={MAX_STACK_ROWS_LIMIT} 之间"),
            });
        }
        Ok(())
    }

    pub fn sp_to_mm(&self, sp: f64) -> f64 {
        sp * self.mm_per_sp
    }
}

fn validate_positive_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AlignerError> {
    if !value.is_finite() || value < min || value > max {
        return Err(AlignerError::InvalidMetric { field, value });
    }
    Ok(())
}

fn validate_non_negative_range(
    field: &'static str,
    value: f64,
    max: f64,
) -> Result<(), AlignerError> {
    if !value.is_finite() || value < 0.0 || value > max {
        return Err(AlignerError::InvalidMetric { field, value });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub x_min: f64,
    pub y_min: f64,
    pub x_max: f64,
    pub y_max: f64,
}

impl RectSp {
    pub fn new(x_min: f64, y_min: f64, x_max: f64, y_max: f64) -> Self {
        Self {
            x_min,
            y_min,
            x_max,
            y_max,
        }
    }

    pub fn width(self) -> f64 {
        (self.x_max - self.x_min).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.y_max - self.y_min).max(0.0)
    }

    pub fn center_x(self) -> f64 {
        0.5 * (self.x_min + self.x_max)
    }

    pub fn center_y(self) -> f64 {
        0.5 * (self.y_min + self.y_max)
    }

    pub fn overlaps_x(self, other: Self, gap_sp: f64) -> bool {
        self.x_max + gap_sp > other.x_min + EPS_SP && other.x_max + gap_sp > self.x_min + EPS_SP
    }

    pub fn overlaps_y(self, other: Self, gap_sp: f64) -> bool {
        self.y_max + gap_sp > other.y_min + EPS_SP && other.y_max + gap_sp > self.y_min + EPS_SP
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x_max > other.x_min + EPS_SP
            && other.x_max > self.x_min + EPS_SP
            && self.y_max > other.y_min + EPS_SP
            && other.y_max > self.y_min + EPS_SP
    }

    pub fn overlap_area(self, other: Self) -> f64 {
        let ox = (self.x_max.min(other.x_max) - self.x_min.max(other.x_min)).max(0.0);
        let oy = (self.y_max.min(other.y_max) - self.y_min.max(other.y_min)).max(0.0);
        ox * oy
    }

    pub fn translated(self, dx: f64, dy: f64) -> Self {
        Self {
            x_min: self.x_min + dx,
            y_min: self.y_min + dy,
            x_max: self.x_max + dx,
            y_max: self.y_max + dy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FigureAlteration {
    None,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
    SlashRaised,
    SlashDiminished,
}

impl FigureAlteration {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::Flat => "♭",
            Self::DoubleSharp => "𝄪",
            Self::DoubleFlat => "𝄫",
            Self::SlashRaised => "/",
            Self::SlashDiminished => "\\",
        }
    }

    pub fn width_sp(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Natural => 0.55,
            Self::Sharp => 0.65,
            Self::Flat => 0.58,
            Self::DoubleSharp => 0.80,
            Self::DoubleFlat => 0.90,
            Self::SlashRaised | Self::SlashDiminished => 0.25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureRow {
    pub interval: Option<u8>,
    pub alteration: FigureAlteration,
    pub bracketed: bool,
    pub parenthesized: bool,
}

impl FigureRow {
    pub fn numeric(interval: u8, alteration: FigureAlteration) -> Self {
        Self {
            interval: Some(interval),
            alteration,
            bracketed: false,
            parenthesized: false,
        }
    }

    pub fn accidental_only(alteration: FigureAlteration) -> Self {
        Self {
            interval: None,
            alteration,
            bracketed: false,
            parenthesized: false,
        }
    }

    pub fn sort_key(&self) -> u8 {
        match self.interval {
            Some(v) => v,
            None => 3,
        }
    }

    pub fn estimated_width_sp(&self, acc_pos: AccidentalPosition) -> f64 {
        let digit_w = match self.interval {
            Some(v) if v >= 10 => 1.38,
            Some(_) => 0.82,
            None => 0.0,
        };
        let acc_w = match (self.alteration, acc_pos) {
            (FigureAlteration::None, _) => 0.0,
            (alt, AccidentalPosition::OverFigure) => alt.width_sp().max(digit_w) - digit_w,
            (alt, AccidentalPosition::LeftOfFigure | AccidentalPosition::RightOfFigure) => {
                if digit_w > 0.0 {
                    alt.width_sp() + 0.14
                } else {
                    alt.width_sp()
                }
            }
        };
        let enclosure = if self.bracketed || self.parenthesized {
            0.52
        } else {
            0.0
        };
        (digit_w + acc_w + enclosure).max(0.70)
    }

    pub fn display_token(&self) -> String {
        let mut out = String::new();
        if self.bracketed {
            out.push('[');
        } else if self.parenthesized {
            out.push('(');
        }
        out.push_str(self.alteration.symbol());
        if let Some(interval) = self.interval {
            out.push_str(&interval.to_string());
        }
        if self.bracketed {
            out.push(']');
        } else if self.parenthesized {
            out.push(')');
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassEvent {
    pub id: String,
    pub staff_id: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub rows: Vec<FigureRow>,
    pub hold_extender_to_tick: Option<u64>,
    pub explicit_continuation_from: Option<String>,
}

impl FiguredBassEvent {
    pub fn canonical_rows(&self, sort_descending: bool) -> Vec<FigureRow> {
        let mut out = self.rows.clone();
        if sort_descending {
            out.sort_by(|a, b| b.sort_key().cmp(&a.sort_key()));
        }
        out
    }

    pub fn stack_width_sp(&self, acc_pos: AccidentalPosition) -> f64 {
        let mut max_w = 0.70_f64;
        for row in &self.rows {
            let w = row.estimated_width_sp(acc_pos);
            if w > max_w {
                max_w = w;
            }
        }
        max_w
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Suspended2,
    Suspended4,
    Add9,
    Power5,
    Custom,
}

impl ChordQuality {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::Suspended2 => "sus2",
            Self::Suspended4 => "sus4",
            Self::Add9 => "add9",
            Self::Power5 => "5",
            Self::Custom => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbolEvent {
    pub id: String,
    pub staff_id: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub root: String,
    pub quality: ChordQuality,
    pub custom_suffix: String,
    pub alterations: Vec<String>,
    pub slash_bass: Option<String>,
}

impl ChordSymbolEvent {
    pub fn formatted_text(&self) -> String {
        let mut text = self.root.clone();
        if self.quality == ChordQuality::Custom {
            text.push_str(&self.custom_suffix);
        } else {
            text.push_str(self.quality.suffix());
        }
        if !self.alterations.is_empty() {
            text.push('(');
            text.push_str(&self.alterations.join(","));
            text.push(')');
        }
        if let Some(bass) = &self.slash_bass {
            text.push('/');
            text.push_str(bass);
        }
        text
    }

    pub fn estimated_width_sp(&self, slash_style: SlashBassStyle) -> f64 {
        let root_w = text_width_sp(&self.root, 0.92);
        let qual_str = if self.quality == ChordQuality::Custom {
            self.custom_suffix.as_str()
        } else {
            self.quality.suffix()
        };
        let qual_w = text_width_sp(qual_str, 0.72);
        let alt_w = if self.alterations.is_empty() {
            0.0
        } else {
            let joined = self.alterations.join(",");
            text_width_sp(&joined, 0.58) + 0.50
        };
        let bass_w = match &self.slash_bass {
            None => 0.0,
            Some(bass) => match slash_style {
                SlashBassStyle::Inline => 0.45 + text_width_sp(bass, 0.80),
                SlashBassStyle::Subscript => 0.35 + text_width_sp(bass, 0.66),
                SlashBassStyle::StackedFraction => text_width_sp(bass, 0.68).max(0.95),
            },
        };
        (root_w + qual_w + alt_w + bass_w).max(1.20)
    }

    pub fn estimated_height_sp(&self, base_height_sp: f64, slash_style: SlashBassStyle) -> f64 {
        if self.slash_bass.is_some() && slash_style == SlashBassStyle::StackedFraction {
            base_height_sp * 1.38
        } else if self.slash_bass.is_some() && slash_style == SlashBassStyle::Subscript {
            base_height_sp * 1.15
        } else {
            base_height_sp
        }
    }
}

fn text_width_sp(text: &str, char_unit_sp: f64) -> f64 {
    let mut width = 0.0_f64;
    for ch in text.chars() {
        let factor = match ch {
            'A'..='Z' => 1.05,
            'a'..='z' => 0.82,
            '0'..='9' => 0.86,
            '♯' | '♭' | '♮' | '#' => 0.72,
            '(' | ')' | '[' | ']' | ',' | '/' => 0.48,
            _ if ch.is_ascii() => 0.75,
            _ => 1.25,
        };
        width += char_unit_sp * factor;
    }
    width
}

fn is_valid_pitch_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(letter) = chars.next() else {
        return false;
    };
    if !matches!(letter, 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G') {
        return false;
    }
    let rest: String = chars.collect();
    matches!(
        rest.as_str(),
        "" | "#" | "b" | "##" | "bb" | "♯" | "♭" | "x" | "𝄪" | "𝄫"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    Notehead,
    LedgerLine,
    Stem,
    Slur,
    Tie,
    Dynamic,
    Articulation,
    LyricLine,
    Barline,
    TempoMark,
    RehearsalMark,
}

impl ObstacleKind {
    pub fn extra_clearance_sp(self, config: &AlignerConfig) -> f64 {
        match self {
            Self::LyricLine => config.lyric_interlock_clearance_sp,
            Self::Slur | Self::Tie => config.slur_clearance_sp,
            Self::Dynamic | Self::Articulation => 0.45,
            Self::TempoMark | Self::RehearsalMark => 0.55,
            Self::Notehead | Self::LedgerLine | Self::Stem => 0.35,
            Self::Barline => config.barline_padding_sp,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravingObstacle {
    pub id: String,
    pub staff_id: u32,
    pub kind: ObstacleKind,
    pub bounds: RectSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatColumn {
    pub tick: u64,
    pub measure_index: u32,
    pub x_sp: f64,
    pub is_barline_after: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedFigureRow {
    pub interval: Option<u8>,
    pub alteration: FigureAlteration,
    pub token: String,
    pub bounds: RectSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedFigureEntry {
    pub id: String,
    pub staff_id: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub anchor_x_sp: f64,
    pub horizontal_nudge_sp: f64,
    pub baseline_y_sp: f64,
    pub stack_bounds: RectSp,
    pub rows: Vec<AlignedFigureRow>,
    pub collided_obstacles: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtenderSegment {
    pub source_figure_id: String,
    pub staff_id: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_sp: f64,
    pub thickness_sp: f64,
    pub truncated_by_barline: bool,
    pub truncated_by_next_figure: bool,
    pub truncated_by_system_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedChordEntry {
    pub id: String,
    pub staff_id: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub formatted_text: String,
    pub anchor_x_sp: f64,
    pub horizontal_nudge_sp: f64,
    pub baseline_y_sp: f64,
    pub bounds: RectSp,
    pub collided_obstacles: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    BaselineLiftedForObstacle,
    HorizontalCrowdingNudged,
    CrossLayerSeparated,
    ExtenderTruncated,
    ExtenderSkippedTooShort,
    StackRowsReordered,
    SystemBoundaryClamped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub target_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentSummary {
    pub total_figures: usize,
    pub total_chords: usize,
    pub total_extenders: usize,
    pub max_nudged_sp: f64,
    pub figure_baseline_min_y_sp: Option<f64>,
    pub figure_baseline_max_y_sp: Option<f64>,
    pub chord_baseline_min_y_sp: Option<f64>,
    pub chord_baseline_max_y_sp: Option<f64>,
    pub cross_layer_separations: usize,
    pub warning_count: usize,
    pub error_count: usize,
    pub same_layer_overlap_area_sp2: f64,
    pub cross_layer_overlap_area_sp2: f64,
    pub fingerprint_u64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemAlignmentResult {
    pub figures: Vec<AlignedFigureEntry>,
    pub chords: Vec<AlignedChordEntry>,
    pub extenders: Vec<ExtenderSegment>,
    pub diagnostics: Vec<AlignmentDiagnostic>,
    pub summary: AlignmentSummary,
}

impl SystemAlignmentResult {
    pub fn render_report_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "对齐摘要：数字低音 {} 条，和弦标记 {} 条，延展线 {} 条，告警 {} 项，错误 {} 项",
            self.summary.total_figures,
            self.summary.total_chords,
            self.summary.total_extenders,
            self.summary.warning_count,
            self.summary.error_count
        ));
        lines.push(format!(
            "碰撞核验：同层重叠面积 {:.4} sp2，跨层重叠面积 {:.4} sp2，最大水平避让 {:.2} sp",
            self.summary.same_layer_overlap_area_sp2,
            self.summary.cross_layer_overlap_area_sp2,
            self.summary.max_nudged_sp
        ));
        lines.push(format!(
            "确定性指纹：0x{:016x}",
            self.summary.fingerprint_u64
        ));
        for diag in &self.diagnostics {
            let sev = match diag.severity {
                DiagnosticSeverity::Info => "提示",
                DiagnosticSeverity::Warning => "告警",
                DiagnosticSeverity::Error => "错误",
            };
            lines.push(format!("[{sev}] {}: {}", diag.target_id, diag.message_zh));
        }
        lines.join("\n")
    }
}

pub fn align_system(
    config: &AlignerConfig,
    columns: &[BeatColumn],
    obstacles: &[EngravingObstacle],
    figures: &[FiguredBassEvent],
    chords: &[ChordSymbolEvent],
) -> Result<SystemAlignmentResult, AlignerError> {
    config.validate()?;
    let column_map = validate_and_index_columns(config, columns)?;
    validate_obstacles(obstacles)?;
    validate_figures(config, figures, &column_map)?;
    validate_chords(chords, &column_map)?;

    let mut diagnostics = Vec::new();
    let mut aligned_figures =
        build_initial_figures(config, &column_map, obstacles, figures, &mut diagnostics);
    let mut aligned_chords =
        build_initial_chords(config, &column_map, obstacles, chords, &mut diagnostics);

    apply_figure_anchor_mode(config, &mut aligned_figures);
    apply_chord_anchor_mode(config, &mut aligned_chords);

    let cross_separations = enforce_cross_layer_separation(
        config,
        &mut aligned_figures,
        &mut aligned_chords,
        &mut diagnostics,
    )?;

    resolve_figure_horizontal_collisions(config, &mut aligned_figures, &mut diagnostics)?;
    resolve_chord_horizontal_collisions(config, &mut aligned_chords, &mut diagnostics)?;

    let extenders = build_extender_segments(
        config,
        figures,
        &aligned_figures,
        &column_map,
        &mut diagnostics,
    );

    let same_layer_overlap = compute_same_layer_overlap(&aligned_figures, &aligned_chords);
    let cross_layer_overlap = compute_cross_layer_overlap(&aligned_figures, &aligned_chords);

    let mut max_nudged_sp = 0.0_f64;
    for f in &aligned_figures {
        let abs_nudge = f.horizontal_nudge_sp.abs();
        if abs_nudge > max_nudged_sp {
            max_nudged_sp = abs_nudge;
        }
    }
    for c in &aligned_chords {
        let abs_nudge = c.horizontal_nudge_sp.abs();
        if abs_nudge > max_nudged_sp {
            max_nudged_sp = abs_nudge;
        }
    }

    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let error_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();

    let (fig_min, fig_max) = baseline_span_figures(&aligned_figures);
    let (chd_min, chd_max) = baseline_span_chords(&aligned_chords);

    let fingerprint_u64 =
        compute_fingerprint(config, &aligned_figures, &aligned_chords, &extenders);

    let summary = AlignmentSummary {
        total_figures: aligned_figures.len(),
        total_chords: aligned_chords.len(),
        total_extenders: extenders.len(),
        max_nudged_sp,
        figure_baseline_min_y_sp: fig_min,
        figure_baseline_max_y_sp: fig_max,
        chord_baseline_min_y_sp: chd_min,
        chord_baseline_max_y_sp: chd_max,
        cross_layer_separations: cross_separations,
        warning_count,
        error_count,
        same_layer_overlap_area_sp2: same_layer_overlap,
        cross_layer_overlap_area_sp2: cross_layer_overlap,
        fingerprint_u64,
    };

    Ok(SystemAlignmentResult {
        figures: aligned_figures,
        chords: aligned_chords,
        extenders,
        diagnostics,
        summary,
    })
}

fn validate_and_index_columns(
    config: &AlignerConfig,
    columns: &[BeatColumn],
) -> Result<BTreeMap<u64, BeatColumn>, AlignerError> {
    let mut map = BTreeMap::new();
    for col in columns {
        if !col.x_sp.is_finite() || col.x_sp < 0.0 || col.x_sp > config.system_width_sp {
            return Err(AlignerError::InvalidMetric {
                field: "BeatColumn.x_sp",
                value: col.x_sp,
            });
        }
        if map.contains_key(&col.tick) {
            return Err(AlignerError::DuplicateId {
                entity: "节奏列",
                id: format!("tick={}", col.tick),
            });
        }
        map.insert(col.tick, col.clone());
    }
    Ok(map)
}

fn validate_obstacles(obstacles: &[EngravingObstacle]) -> Result<(), AlignerError> {
    let mut seen = BTreeSet::new();
    for obs in obstacles {
        if obs.id.trim().is_empty() {
            return Err(AlignerError::EmptyId {
                field: "EngravingObstacle.id",
            });
        }
        if !seen.insert(obs.id.clone()) {
            return Err(AlignerError::DuplicateId {
                entity: "谱面障碍物",
                id: obs.id.clone(),
            });
        }
        if !obs.bounds.x_min.is_finite()
            || !obs.bounds.x_max.is_finite()
            || !obs.bounds.y_min.is_finite()
            || !obs.bounds.y_max.is_finite()
            || obs.bounds.x_max < obs.bounds.x_min
            || obs.bounds.y_max < obs.bounds.y_min
        {
            return Err(AlignerError::InvalidMetric {
                field: "EngravingObstacle.bounds",
                value: obs.bounds.width(),
            });
        }
    }
    Ok(())
}

fn validate_figures(
    config: &AlignerConfig,
    figures: &[FiguredBassEvent],
    column_map: &BTreeMap<u64, BeatColumn>,
) -> Result<(), AlignerError> {
    let mut seen = BTreeSet::new();
    for ev in figures {
        if ev.id.trim().is_empty() {
            return Err(AlignerError::EmptyId {
                field: "FiguredBassEvent.id",
            });
        }
        if !seen.insert(ev.id.clone()) {
            return Err(AlignerError::DuplicateId {
                entity: "数字低音事件",
                id: ev.id.clone(),
            });
        }
        if ev.rows.is_empty() {
            return Err(AlignerError::EmptyFigureStack { id: ev.id.clone() });
        }
        if ev.rows.len() > config.max_stack_rows {
            return Err(AlignerError::StackTooTall {
                id: ev.id.clone(),
                row_count: ev.rows.len(),
                limit: config.max_stack_rows,
            });
        }
        for row in &ev.rows {
            if let Some(interval) = row.interval
                && (interval == 0 || interval > 15)
            {
                return Err(AlignerError::InvalidFigureInterval {
                    id: ev.id.clone(),
                    interval,
                });
            }
        }
        if !column_map.contains_key(&ev.tick) {
            return Err(AlignerError::MissingBeatColumn {
                id: ev.id.clone(),
                tick: ev.tick,
            });
        }
        if let Some(end_tick) = ev.hold_extender_to_tick
            && end_tick <= ev.tick
        {
            return Err(AlignerError::InvalidTickRange {
                id: ev.id.clone(),
                start_tick: ev.tick,
                end_tick,
            });
        }
    }
    Ok(())
}

fn validate_chords(
    chords: &[ChordSymbolEvent],
    column_map: &BTreeMap<u64, BeatColumn>,
) -> Result<(), AlignerError> {
    let mut seen = BTreeSet::new();
    for ev in chords {
        if ev.id.trim().is_empty() {
            return Err(AlignerError::EmptyId {
                field: "ChordSymbolEvent.id",
            });
        }
        if !seen.insert(ev.id.clone()) {
            return Err(AlignerError::DuplicateId {
                entity: "和弦标记事件",
                id: ev.id.clone(),
            });
        }
        if !is_valid_pitch_name(&ev.root) {
            return Err(AlignerError::InvalidRootPitch {
                id: ev.id.clone(),
                root: ev.root.clone(),
            });
        }
        if let Some(bass) = &ev.slash_bass
            && !is_valid_pitch_name(bass)
        {
            return Err(AlignerError::InvalidRootPitch {
                id: ev.id.clone(),
                root: bass.clone(),
            });
        }
        if !column_map.contains_key(&ev.tick) {
            return Err(AlignerError::MissingBeatColumn {
                id: ev.id.clone(),
                tick: ev.tick,
            });
        }
    }
    Ok(())
}

fn build_initial_figures(
    config: &AlignerConfig,
    column_map: &BTreeMap<u64, BeatColumn>,
    obstacles: &[EngravingObstacle],
    figures: &[FiguredBassEvent],
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Vec<AlignedFigureEntry> {
    let mut sorted_refs: Vec<&FiguredBassEvent> = figures.iter().collect();
    sorted_refs.sort_by(|a, b| {
        a.staff_id
            .cmp(&b.staff_id)
            .then_with(|| a.tick.cmp(&b.tick))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut out = Vec::with_capacity(sorted_refs.len());
    for ev in sorted_refs {
        let Some(col) = column_map.get(&ev.tick) else {
            continue;
        };
        let ordered_rows = ev.canonical_rows(config.sort_figures_descending);
        if config.sort_figures_descending && ordered_rows != ev.rows {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::StackRowsReordered,
                target_id: ev.id.clone(),
                message_zh: "数字低音堆叠已按降序规范重排".to_string(),
            });
        }

        let stack_w = ev.stack_width_sp(config.accidental_position);
        let row_count = ordered_rows.len();
        let stack_h = if row_count == 1 {
            config.figure_row_height_sp
        } else {
            (row_count.saturating_sub(1) as f64) * config.figure_row_pitch_sp
                + config.figure_row_height_sp
        };

        let x_min = (col.x_sp - 0.5 * stack_w).max(0.0);
        let x_max = (x_min + stack_w).min(config.system_width_sp);
        let clamped_x_min = (x_max - stack_w).max(0.0);
        if (clamped_x_min - (col.x_sp - 0.5 * stack_w)).abs() > EPS_SP {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::SystemBoundaryClamped,
                target_id: ev.id.clone(),
                message_zh: "数字低音水平位置已钳位至谱行有效宽度内".to_string(),
            });
        }

        let probe_x = RectSp::new(clamped_x_min, 0.0, x_max, 0.0);
        let mut collided = BTreeSet::new();

        let (y_min, y_max, baseline_y) = match config.figured_bass_placement {
            VerticalPlacement::BelowStaff => {
                let mut top_y = config.staff_height_sp + config.figured_bass_below_clearance_sp;
                for obs in obstacles {
                    if obs.staff_id != ev.staff_id || obs.kind == ObstacleKind::Barline {
                        continue;
                    }
                    if obs.bounds.overlaps_x(probe_x, 0.15) {
                        let candidate = obs.bounds.y_max + obs.kind.extra_clearance_sp(config);
                        if candidate > top_y + EPS_SP {
                            top_y = candidate;
                            collided.insert(obs.id.clone());
                        }
                    }
                }
                let base_y = match config.row_alignment {
                    RowAlignmentPolicy::TopAligned | RowAlignmentPolicy::FirstFigureAligned => {
                        top_y
                    }
                    RowAlignmentPolicy::BottomAligned => top_y + stack_h,
                };
                (top_y, top_y + stack_h, base_y)
            }
            VerticalPlacement::AboveStaff => {
                let mut bottom_y = -config.figured_bass_below_clearance_sp;
                for obs in obstacles {
                    if obs.staff_id != ev.staff_id || obs.kind == ObstacleKind::Barline {
                        continue;
                    }
                    if obs.bounds.overlaps_x(probe_x, 0.15) {
                        let candidate = obs.bounds.y_min - obs.kind.extra_clearance_sp(config);
                        if candidate < bottom_y - EPS_SP {
                            bottom_y = candidate;
                            collided.insert(obs.id.clone());
                        }
                    }
                }
                let top_y = bottom_y - stack_h;
                let base_y = match config.row_alignment {
                    RowAlignmentPolicy::TopAligned | RowAlignmentPolicy::FirstFigureAligned => {
                        top_y
                    }
                    RowAlignmentPolicy::BottomAligned => bottom_y,
                };
                (top_y, bottom_y, base_y)
            }
        };

        if !collided.is_empty() {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::BaselineLiftedForObstacle,
                target_id: ev.id.clone(),
                message_zh: format!("数字低音基线已避让 {} 个谱面障碍物", collided.len()),
            });
        }

        let aligned_rows = layout_figure_rows(config, &ordered_rows, clamped_x_min, x_max, y_min);
        out.push(AlignedFigureEntry {
            id: ev.id.clone(),
            staff_id: ev.staff_id,
            measure_index: ev.measure_index,
            tick: ev.tick,
            anchor_x_sp: col.x_sp,
            horizontal_nudge_sp: 0.0,
            baseline_y_sp: baseline_y,
            stack_bounds: RectSp::new(clamped_x_min, y_min, x_max, y_max),
            rows: aligned_rows,
            collided_obstacles: collided,
        });
    }
    out
}

fn layout_figure_rows(
    config: &AlignerConfig,
    rows: &[FigureRow],
    stack_x_min: f64,
    stack_x_max: f64,
    stack_y_min: f64,
) -> Vec<AlignedFigureRow> {
    let center_x = 0.5 * (stack_x_min + stack_x_max);
    let mut aligned = Vec::with_capacity(rows.len());
    for (idx, row) in rows.iter().enumerate() {
        let w = row.estimated_width_sp(config.accidental_position);
        let y_min = stack_y_min + (idx as f64) * config.figure_row_pitch_sp;
        let y_max = y_min + config.figure_row_height_sp;
        let x_min = (center_x - 0.5 * w).max(stack_x_min);
        let x_max = (x_min + w).min(stack_x_max);
        aligned.push(AlignedFigureRow {
            interval: row.interval,
            alteration: row.alteration,
            token: row.display_token(),
            bounds: RectSp::new(x_min, y_min, x_max, y_max),
        });
    }
    aligned
}

fn build_initial_chords(
    config: &AlignerConfig,
    column_map: &BTreeMap<u64, BeatColumn>,
    obstacles: &[EngravingObstacle],
    chords: &[ChordSymbolEvent],
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Vec<AlignedChordEntry> {
    let mut sorted_refs: Vec<&ChordSymbolEvent> = chords.iter().collect();
    sorted_refs.sort_by(|a, b| {
        a.staff_id
            .cmp(&b.staff_id)
            .then_with(|| a.tick.cmp(&b.tick))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut out = Vec::with_capacity(sorted_refs.len());
    for ev in sorted_refs {
        let Some(col) = column_map.get(&ev.tick) else {
            continue;
        };
        let w = ev.estimated_width_sp(config.slash_bass_style);
        let h = ev.estimated_height_sp(config.chord_height_sp, config.slash_bass_style);
        let raw_x_min = col.x_sp - 0.35 * w;
        let x_min = raw_x_min.max(0.0);
        let x_max = (x_min + w).min(config.system_width_sp);
        let clamped_x_min = (x_max - w).max(0.0);
        if (clamped_x_min - raw_x_min).abs() > EPS_SP {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::SystemBoundaryClamped,
                target_id: ev.id.clone(),
                message_zh: "和弦标记水平位置已钳位至谱行有效宽度内".to_string(),
            });
        }

        let probe_x = RectSp::new(clamped_x_min, 0.0, x_max, 0.0);
        let mut collided = BTreeSet::new();
        let (y_min, y_max, baseline_y) = match config.chord_placement {
            VerticalPlacement::AboveStaff => {
                let mut bottom_y = -config.chord_above_clearance_sp;
                for obs in obstacles {
                    if obs.staff_id != ev.staff_id || obs.kind == ObstacleKind::Barline {
                        continue;
                    }
                    if obs.bounds.overlaps_x(probe_x, 0.20) {
                        let candidate = obs.bounds.y_min - obs.kind.extra_clearance_sp(config);
                        if candidate < bottom_y - EPS_SP {
                            bottom_y = candidate;
                            collided.insert(obs.id.clone());
                        }
                    }
                }
                (bottom_y - h, bottom_y, bottom_y)
            }
            VerticalPlacement::BelowStaff => {
                let mut top_y = config.staff_height_sp + config.chord_above_clearance_sp;
                for obs in obstacles {
                    if obs.staff_id != ev.staff_id || obs.kind == ObstacleKind::Barline {
                        continue;
                    }
                    if obs.bounds.overlaps_x(probe_x, 0.20) {
                        let candidate = obs.bounds.y_max + obs.kind.extra_clearance_sp(config);
                        if candidate > top_y + EPS_SP {
                            top_y = candidate;
                            collided.insert(obs.id.clone());
                        }
                    }
                }
                (top_y, top_y + h, top_y + h)
            }
        };

        if !collided.is_empty() {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::BaselineLiftedForObstacle,
                target_id: ev.id.clone(),
                message_zh: format!("和弦标记基线已避让 {} 个谱面障碍物", collided.len()),
            });
        }

        out.push(AlignedChordEntry {
            id: ev.id.clone(),
            staff_id: ev.staff_id,
            measure_index: ev.measure_index,
            tick: ev.tick,
            formatted_text: ev.formatted_text(),
            anchor_x_sp: col.x_sp,
            horizontal_nudge_sp: 0.0,
            baseline_y_sp: baseline_y,
            bounds: RectSp::new(clamped_x_min, y_min, x_max, y_max),
            collided_obstacles: collided,
        });
    }
    out
}

fn shift_figure_y(entry: &mut AlignedFigureEntry, dy: f64) {
    if dy.abs() <= EPS_SP {
        return;
    }
    entry.baseline_y_sp += dy;
    entry.stack_bounds = entry.stack_bounds.translated(0.0, dy);
    for row in &mut entry.rows {
        row.bounds = row.bounds.translated(0.0, dy);
    }
}

fn shift_figure_x(entry: &mut AlignedFigureEntry, dx: f64) {
    if dx.abs() <= EPS_SP {
        return;
    }
    entry.horizontal_nudge_sp += dx;
    entry.stack_bounds = entry.stack_bounds.translated(dx, 0.0);
    for row in &mut entry.rows {
        row.bounds = row.bounds.translated(dx, 0.0);
    }
}

fn apply_figure_anchor_mode(config: &AlignerConfig, figures: &mut [AlignedFigureEntry]) {
    if figures.is_empty()
        || config.figured_bass_anchor_mode == VerticalAnchorMode::LocalContourFollowing
    {
        return;
    }
    let mut group_targets: BTreeMap<(u32, u32), f64> = BTreeMap::new();
    for entry in figures.iter() {
        let key = match config.figured_bass_anchor_mode {
            VerticalAnchorMode::UnifiedSystemBaseline => (entry.staff_id, 0),
            VerticalAnchorMode::HybridGroupBaseline => (entry.staff_id, entry.measure_index),
            VerticalAnchorMode::LocalContourFollowing => (entry.staff_id, entry.measure_index),
        };
        let metric = match (config.figured_bass_placement, config.row_alignment) {
            (VerticalPlacement::BelowStaff, RowAlignmentPolicy::BottomAligned) => {
                entry.stack_bounds.y_max
            }
            (VerticalPlacement::BelowStaff, _) => entry.stack_bounds.y_min,
            (VerticalPlacement::AboveStaff, RowAlignmentPolicy::BottomAligned) => {
                entry.stack_bounds.y_max
            }
            (VerticalPlacement::AboveStaff, _) => entry.stack_bounds.y_min,
        };
        group_targets
            .entry(key)
            .and_modify(|cur| match config.figured_bass_placement {
                VerticalPlacement::BelowStaff => {
                    if metric > *cur {
                        *cur = metric;
                    }
                }
                VerticalPlacement::AboveStaff => {
                    if metric < *cur {
                        *cur = metric;
                    }
                }
            })
            .or_insert(metric);
    }

    for entry in figures.iter_mut() {
        let key = match config.figured_bass_anchor_mode {
            VerticalAnchorMode::UnifiedSystemBaseline => (entry.staff_id, 0),
            VerticalAnchorMode::HybridGroupBaseline => (entry.staff_id, entry.measure_index),
            VerticalAnchorMode::LocalContourFollowing => (entry.staff_id, entry.measure_index),
        };
        let Some(&target) = group_targets.get(&key) else {
            continue;
        };
        let current = match config.row_alignment {
            RowAlignmentPolicy::BottomAligned => entry.stack_bounds.y_max,
            _ => entry.stack_bounds.y_min,
        };
        shift_figure_y(entry, target - current);
    }
}

fn apply_chord_anchor_mode(config: &AlignerConfig, chords: &mut [AlignedChordEntry]) {
    if chords.is_empty() || config.chord_anchor_mode == VerticalAnchorMode::LocalContourFollowing {
        return;
    }
    let mut group_targets: BTreeMap<(u32, u32), f64> = BTreeMap::new();
    for entry in chords.iter() {
        let key = match config.chord_anchor_mode {
            VerticalAnchorMode::UnifiedSystemBaseline => (entry.staff_id, 0),
            VerticalAnchorMode::HybridGroupBaseline => (entry.staff_id, entry.measure_index),
            VerticalAnchorMode::LocalContourFollowing => (entry.staff_id, entry.measure_index),
        };
        let metric = match config.chord_placement {
            VerticalPlacement::AboveStaff => entry.bounds.y_max,
            VerticalPlacement::BelowStaff => entry.bounds.y_min,
        };
        group_targets
            .entry(key)
            .and_modify(|cur| match config.chord_placement {
                VerticalPlacement::AboveStaff => {
                    if metric < *cur {
                        *cur = metric;
                    }
                }
                VerticalPlacement::BelowStaff => {
                    if metric > *cur {
                        *cur = metric;
                    }
                }
            })
            .or_insert(metric);
    }

    for entry in chords.iter_mut() {
        let key = match config.chord_anchor_mode {
            VerticalAnchorMode::UnifiedSystemBaseline => (entry.staff_id, 0),
            VerticalAnchorMode::HybridGroupBaseline => (entry.staff_id, entry.measure_index),
            VerticalAnchorMode::LocalContourFollowing => (entry.staff_id, entry.measure_index),
        };
        let Some(&target) = group_targets.get(&key) else {
            continue;
        };
        let dy = match config.chord_placement {
            VerticalPlacement::AboveStaff => target - entry.bounds.y_max,
            VerticalPlacement::BelowStaff => target - entry.bounds.y_min,
        };
        if dy.abs() > EPS_SP {
            entry.baseline_y_sp += dy;
            entry.bounds = entry.bounds.translated(0.0, dy);
        }
    }
}

fn enforce_cross_layer_separation(
    config: &AlignerConfig,
    figures: &mut [AlignedFigureEntry],
    chords: &mut [AlignedChordEntry],
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Result<usize, AlignerError> {
    if config.chord_placement != config.figured_bass_placement {
        return Ok(0);
    }

    let mut staff_ids = BTreeSet::new();
    for f in figures.iter() {
        staff_ids.insert(f.staff_id);
    }
    for c in chords.iter() {
        staff_ids.insert(c.staff_id);
    }

    let mut separations = 0usize;
    for staff_id in staff_ids {
        let has_fig = figures.iter().any(|f| f.staff_id == staff_id);
        let has_chd = chords.iter().any(|c| c.staff_id == staff_id);
        if !has_fig || !has_chd {
            continue;
        }

        match config.chord_placement {
            VerticalPlacement::AboveStaff => {
                let mut fig_top = f64::INFINITY;
                for f in figures.iter().filter(|f| f.staff_id == staff_id) {
                    if f.stack_bounds.y_min < fig_top {
                        fig_top = f.stack_bounds.y_min;
                    }
                }
                let mut chd_bottom = f64::NEG_INFINITY;
                for c in chords.iter().filter(|c| c.staff_id == staff_id) {
                    if c.bounds.y_max > chd_bottom {
                        chd_bottom = c.bounds.y_max;
                    }
                }
                let required_chd_bottom = fig_top - config.cross_layer_gap_sp;
                if chd_bottom > required_chd_bottom - EPS_SP {
                    let dy = required_chd_bottom - chd_bottom;
                    for c in chords.iter_mut().filter(|c| c.staff_id == staff_id) {
                        c.baseline_y_sp += dy;
                        c.bounds = c.bounds.translated(0.0, dy);
                    }
                    separations += 1;
                    diagnostics.push(AlignmentDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::CrossLayerSeparated,
                        target_id: format!("staff-{staff_id}"),
                        message_zh: "同侧和弦标记已整体上移以避让数字低音层".to_string(),
                    });
                }
            }
            VerticalPlacement::BelowStaff => {
                let mut chd_bottom = f64::NEG_INFINITY;
                for c in chords.iter().filter(|c| c.staff_id == staff_id) {
                    if c.bounds.y_max > chd_bottom {
                        chd_bottom = c.bounds.y_max;
                    }
                }
                let mut fig_top = f64::INFINITY;
                for f in figures.iter().filter(|f| f.staff_id == staff_id) {
                    if f.stack_bounds.y_min < fig_top {
                        fig_top = f.stack_bounds.y_min;
                    }
                }
                let required_fig_top = chd_bottom + config.cross_layer_gap_sp;
                if fig_top < required_fig_top + EPS_SP {
                    let dy = required_fig_top - fig_top;
                    for f in figures.iter_mut().filter(|f| f.staff_id == staff_id) {
                        shift_figure_y(f, dy);
                    }
                    separations += 1;
                    diagnostics.push(AlignmentDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::CrossLayerSeparated,
                        target_id: format!("staff-{staff_id}"),
                        message_zh: "同侧数字低音已整体下移以避让和弦标记层".to_string(),
                    });
                }
            }
        }

        let still_overlapping = figures.iter().filter(|f| f.staff_id == staff_id).any(|f| {
            chords
                .iter()
                .filter(|c| c.staff_id == staff_id)
                .any(|c| f.stack_bounds.intersects(c.bounds))
        });
        if still_overlapping {
            return Err(AlignerError::CrossLayerSeparationFailed { staff_id });
        }
    }

    Ok(separations)
}

fn resolve_figure_horizontal_collisions(
    config: &AlignerConfig,
    figures: &mut [AlignedFigureEntry],
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Result<(), AlignerError> {
    for i in 1..figures.len() {
        let prev = figures[i - 1].clone();
        if prev.staff_id != figures[i].staff_id {
            continue;
        }
        let min_x = prev.stack_bounds.x_max + config.figure_column_gap_sp;
        if figures[i].stack_bounds.x_min < min_x - EPS_SP {
            let needed = min_x - figures[i].stack_bounds.x_min;
            let allowed = needed.min(config.max_horizontal_nudge_sp);
            let target_x_max = figures[i].stack_bounds.x_max + allowed;
            let actual_dx = if target_x_max > config.system_width_sp {
                (config.system_width_sp - figures[i].stack_bounds.x_max).max(0.0)
            } else {
                allowed
            };
            shift_figure_x(&mut figures[i], actual_dx);

            if figures[i].stack_bounds.x_min < prev.stack_bounds.x_max - EPS_SP {
                if config.strict_collision_mode {
                    return Err(AlignerError::UnresolvedCollision {
                        layer: "数字低音",
                        left_id: prev.id,
                        right_id: figures[i].id.clone(),
                    });
                }
                diagnostics.push(AlignmentDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::HorizontalCrowdingNudged,
                    target_id: figures[i].id.clone(),
                    message_zh: "数字低音水平空间过窄，建议增大弹性列间距".to_string(),
                });
            } else {
                diagnostics.push(AlignmentDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    code: DiagnosticCode::HorizontalCrowdingNudged,
                    target_id: figures[i].id.clone(),
                    message_zh: format!("数字低音已右移 {:.2} sp 以避免水平碰撞", actual_dx),
                });
            }
        }
    }
    Ok(())
}

fn resolve_chord_horizontal_collisions(
    config: &AlignerConfig,
    chords: &mut [AlignedChordEntry],
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Result<(), AlignerError> {
    for i in 1..chords.len() {
        let prev = chords[i - 1].clone();
        if prev.staff_id != chords[i].staff_id {
            continue;
        }
        let min_x = prev.bounds.x_max + config.chord_horizontal_gap_sp;
        if chords[i].bounds.x_min < min_x - EPS_SP {
            let needed = min_x - chords[i].bounds.x_min;
            let allowed = needed.min(config.max_horizontal_nudge_sp);
            let target_x_max = chords[i].bounds.x_max + allowed;
            let actual_dx = if target_x_max > config.system_width_sp {
                (config.system_width_sp - chords[i].bounds.x_max).max(0.0)
            } else {
                allowed
            };
            if actual_dx > EPS_SP {
                chords[i].horizontal_nudge_sp += actual_dx;
                chords[i].bounds = chords[i].bounds.translated(actual_dx, 0.0);
            }

            if chords[i].bounds.x_min < prev.bounds.x_max - EPS_SP {
                if config.strict_collision_mode {
                    return Err(AlignerError::UnresolvedCollision {
                        layer: "和弦标记",
                        left_id: prev.id,
                        right_id: chords[i].id.clone(),
                    });
                }
                diagnostics.push(AlignmentDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::HorizontalCrowdingNudged,
                    target_id: chords[i].id.clone(),
                    message_zh: "和弦标记水平空间过窄，建议增大弹性列间距或缩短后缀".to_string(),
                });
            } else {
                diagnostics.push(AlignmentDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    code: DiagnosticCode::HorizontalCrowdingNudged,
                    target_id: chords[i].id.clone(),
                    message_zh: format!("和弦标记已右移 {:.2} sp 以避免水平碰撞", actual_dx),
                });
            }
        }
    }
    Ok(())
}

fn build_extender_segments(
    config: &AlignerConfig,
    raw_figures: &[FiguredBassEvent],
    aligned_figures: &[AlignedFigureEntry],
    column_map: &BTreeMap<u64, BeatColumn>,
    diagnostics: &mut Vec<AlignmentDiagnostic>,
) -> Vec<ExtenderSegment> {
    if config.extender_policy == ExtenderPolicy::Disabled {
        return Vec::new();
    }

    let mut raw_map: BTreeMap<&str, &FiguredBassEvent> = BTreeMap::new();
    for ev in raw_figures {
        raw_map.insert(ev.id.as_str(), ev);
    }

    let barline_xs: Vec<(u64, f64)> = column_map
        .values()
        .filter(|c| c.is_barline_after)
        .map(|c| (c.tick, c.x_sp))
        .collect();

    let mut segments = Vec::new();
    for (idx, aligned) in aligned_figures.iter().enumerate() {
        let Some(raw) = raw_map.get(aligned.id.as_str()) else {
            continue;
        };
        let Some(requested_end_tick) = raw.hold_extender_to_tick else {
            continue;
        };

        let x_start = aligned.stack_bounds.x_max + config.extender_gap_after_figure_sp;
        let mut x_end = column_map
            .get(&requested_end_tick)
            .map(|c| c.x_sp)
            .unwrap_or(config.system_width_sp);
        let mut end_tick = requested_end_tick;
        let mut truncated_by_next_figure = false;
        let mut truncated_by_barline = false;
        let mut truncated_by_system_end = !column_map.contains_key(&requested_end_tick);

        if config.extender_policy == ExtenderPolicy::StopBeforeNextFigure
            && let Some(next_fig) = aligned_figures
                .iter()
                .skip(idx + 1)
                .find(|f| f.staff_id == aligned.staff_id)
            && next_fig.tick <= end_tick
        {
            let next_limit = next_fig.stack_bounds.x_min - config.figure_column_gap_sp;
            if next_limit < x_end {
                x_end = next_limit;
                end_tick = next_fig.tick;
                truncated_by_next_figure = true;
            }
        }

        if config.extender_policy == ExtenderPolicy::StopAtBarline
            && let Some(&(bar_tick, bar_x)) = barline_xs
                .iter()
                .find(|&&(t, _)| t >= aligned.tick && t < end_tick)
        {
            let limit = bar_x - config.barline_padding_sp;
            if limit < x_end {
                x_end = limit;
                end_tick = bar_tick;
                truncated_by_barline = true;
            }
        }

        if x_end > config.system_width_sp {
            x_end = config.system_width_sp;
            truncated_by_system_end = true;
        }

        let length = x_end - x_start;
        if length < config.extender_min_length_sp {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::ExtenderSkippedTooShort,
                target_id: aligned.id.clone(),
                message_zh: format!(
                    "延展线可用长度 {:.2} sp 小于最小阈值，已自动省略",
                    length.max(0.0)
                ),
            });
            continue;
        }

        if truncated_by_next_figure || truncated_by_barline || truncated_by_system_end {
            diagnostics.push(AlignmentDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::ExtenderTruncated,
                target_id: aligned.id.clone(),
                message_zh: "数字低音延展线已在边界或下一标记前安全截断".to_string(),
            });
        }

        let y_sp = match aligned.rows.last() {
            Some(row) => row.bounds.y_max - 0.15 * config.figure_row_height_sp,
            None => aligned.stack_bounds.y_max,
        };

        segments.push(ExtenderSegment {
            source_figure_id: aligned.id.clone(),
            staff_id: aligned.staff_id,
            start_tick: aligned.tick,
            end_tick,
            x_start_sp: x_start,
            x_end_sp: x_end,
            y_sp,
            thickness_sp: config.extender_thickness_sp,
            truncated_by_barline,
            truncated_by_next_figure,
            truncated_by_system_end,
        });
    }
    segments
}

fn compute_same_layer_overlap(figures: &[AlignedFigureEntry], chords: &[AlignedChordEntry]) -> f64 {
    let mut area = 0.0_f64;
    for i in 0..figures.len() {
        for j in (i + 1)..figures.len() {
            if figures[i].staff_id == figures[j].staff_id {
                area += figures[i]
                    .stack_bounds
                    .overlap_area(figures[j].stack_bounds);
            }
        }
    }
    for i in 0..chords.len() {
        for j in (i + 1)..chords.len() {
            if chords[i].staff_id == chords[j].staff_id {
                area += chords[i].bounds.overlap_area(chords[j].bounds);
            }
        }
    }
    area
}

fn compute_cross_layer_overlap(
    figures: &[AlignedFigureEntry],
    chords: &[AlignedChordEntry],
) -> f64 {
    let mut area = 0.0_f64;
    for f in figures {
        for c in chords {
            if f.staff_id == c.staff_id {
                area += f.stack_bounds.overlap_area(c.bounds);
            }
        }
    }
    area
}

fn baseline_span_figures(figures: &[AlignedFigureEntry]) -> (Option<f64>, Option<f64>) {
    if figures.is_empty() {
        return (None, None);
    }
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for f in figures {
        if f.baseline_y_sp < min_y {
            min_y = f.baseline_y_sp;
        }
        if f.baseline_y_sp > max_y {
            max_y = f.baseline_y_sp;
        }
    }
    (Some(min_y), Some(max_y))
}

fn baseline_span_chords(chords: &[AlignedChordEntry]) -> (Option<f64>, Option<f64>) {
    if chords.is_empty() {
        return (None, None);
    }
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for c in chords {
        if c.baseline_y_sp < min_y {
            min_y = c.baseline_y_sp;
        }
        if c.baseline_y_sp > max_y {
            max_y = c.baseline_y_sp;
        }
    }
    (Some(min_y), Some(max_y))
}

fn fnv_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_f64(hash: u64, value: f64) -> u64 {
    let quantized = (value * 1000.0).round() as i64;
    fnv_mix_bytes(hash, &quantized.to_le_bytes())
}

fn compute_fingerprint(
    config: &AlignerConfig,
    figures: &[AlignedFigureEntry],
    chords: &[AlignedChordEntry],
    extenders: &[ExtenderSegment],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_f64(h, config.staff_height_sp);
    h = fnv_mix_f64(h, config.system_width_sp);
    for f in figures {
        h = fnv_mix_bytes(h, f.id.as_bytes());
        h = fnv_mix_bytes(h, &f.tick.to_le_bytes());
        h = fnv_mix_f64(h, f.baseline_y_sp);
        h = fnv_mix_f64(h, f.stack_bounds.x_min);
        h = fnv_mix_f64(h, f.stack_bounds.x_max);
    }
    for c in chords {
        h = fnv_mix_bytes(h, c.id.as_bytes());
        h = fnv_mix_bytes(h, &c.tick.to_le_bytes());
        h = fnv_mix_f64(h, c.baseline_y_sp);
        h = fnv_mix_f64(h, c.bounds.x_min);
        h = fnv_mix_f64(h, c.bounds.x_max);
    }
    for e in extenders {
        h = fnv_mix_bytes(h, e.source_figure_id.as_bytes());
        h = fnv_mix_f64(h, e.x_start_sp);
        h = fnv_mix_f64(h, e.x_end_sp);
        h = fnv_mix_f64(h, e.y_sp);
    }
    h
}

#[cfg(test)]
mod tests;
