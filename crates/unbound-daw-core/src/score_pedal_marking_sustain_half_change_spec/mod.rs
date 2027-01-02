use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_LINE_THICKNESS_SP: f64 = 0.125;
const DEFAULT_START_HOOK_HEIGHT_SP: f64 = 0.85;
const DEFAULT_END_HOOK_HEIGHT_SP: f64 = 0.85;
const DEFAULT_CHANGE_NOTCH_HALF_WIDTH_SP: f64 = 0.42;
const DEFAULT_CHANGE_NOTCH_HEIGHT_SP: f64 = 0.78;
const DEFAULT_HALF_PEDAL_NOTCH_RATIO: f64 = 0.55;
const DEFAULT_HALF_PEDAL_DASH_SP: f64 = 0.65;
const DEFAULT_HALF_PEDAL_GAP_SP: f64 = 0.35;
const DEFAULT_FLUTTER_TOOTH_WIDTH_SP: f64 = 0.50;
const DEFAULT_FLUTTER_TOOTH_HEIGHT_SP: f64 = 0.40;
const DEFAULT_MIN_CLEARANCE_BELOW_STAFF_SP: f64 = 2.50;
const DEFAULT_MIN_CLEARANCE_BELOW_CONTENT_SP: f64 = 0.85;
const DEFAULT_LANE_VERTICAL_SPACING_SP: f64 = 1.65;
const DEFAULT_BASELINE_SNAP_TOLERANCE_SP: f64 = 0.60;
const DEFAULT_SYSTEM_BREAK_OVERHANG_SP: f64 = 0.60;
const DEFAULT_SYSTEM_RESUME_INSET_SP: f64 = 0.50;
const DEFAULT_PED_GLYPH_WIDTH_SP: f64 = 2.10;
const DEFAULT_STAR_GLYPH_WIDTH_SP: f64 = 1.10;
const DEFAULT_GLYPH_TEXT_GAP_SP: f64 = 0.35;
const DEFAULT_HALF_PEDAL_LOW_BPS: u16 = 2500;
const DEFAULT_HALF_PEDAL_HIGH_BPS: u16 = 7500;
const DEFAULT_CHANGE_MERGE_WINDOW_TICKS: u64 = 240;
const DEFAULT_RELEASE_HYSTERESIS_BPS: u16 = 600;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PedalSpecError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptyIdentifier {
        entity: &'static str,
    },
    DuplicateSpanId {
        span_id: String,
    },
    DuplicateSystemIndex {
        system_index: usize,
    },
    EmptySystemFrames,
    InvalidSystemFrame {
        system_index: usize,
        detail: String,
    },
    InvalidTickRange {
        span_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidDepthBps {
        value: u16,
    },
    InvalidMidiValue {
        value: u8,
    },
    InvalidCcChannel {
        channel: u8,
    },
    InvalidTickMapping {
        detail: String,
    },
    InvalidObstacleBox {
        system_index: usize,
        detail: String,
    },
    SystemNotFoundForTick {
        tick: u64,
    },
    UnorderedIntermediatePoint {
        span_id: String,
        prev_tick: u64,
        curr_tick: u64,
    },
    IntermediatePointOutOfRange {
        span_id: String,
        tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    OverlappingExclusiveSpan {
        kind: PedalKind,
        first_id: String,
        second_id: String,
        overlap_tick: u64,
    },
    TooManyEntities {
        entity: &'static str,
        count: usize,
        limit: usize,
    },
    InvalidNonFiniteValue {
        field: &'static str,
    },
    MissingLaneKind {
        kind: PedalKind,
    },
    DuplicateLaneKind {
        kind: PedalKind,
    },
}

impl PedalSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig { field, detail } => {
                format!("踏板排版配置项「{field}」无效：{detail}")
            }
            Self::EmptyIdentifier { entity } => {
                format!("{entity}标识不能为空字符串")
            }
            Self::DuplicateSpanId { span_id } => {
                format!("踏板区间标识重复：{span_id}")
            }
            Self::DuplicateSystemIndex { system_index } => {
                format!("谱行索引重复：{system_index}")
            }
            Self::EmptySystemFrames => String::from("谱行布局帧列表不能为空"),
            Self::InvalidSystemFrame {
                system_index,
                detail,
            } => {
                format!("谱行 {system_index} 布局帧无效：{detail}")
            }
            Self::InvalidTickRange {
                span_id,
                start_tick,
                end_tick,
            } => {
                format!(
                    "踏板区间「{span_id}」起止时值无效：起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::InvalidDepthBps { value } => {
                format!("踏板深度基点值超出范围：{value}（允许 0..=10000）")
            }
            Self::InvalidMidiValue { value } => {
                format!("踏板 MIDI 控制值超出范围：{value}（允许 0..=127）")
            }
            Self::InvalidCcChannel { channel } => {
                format!("MIDI 通道号超出范围：{channel}（允许 0..=15）")
            }
            Self::InvalidTickMapping { detail } => {
                format!("时值与横坐标映射表无效：{detail}")
            }
            Self::InvalidObstacleBox {
                system_index,
                detail,
            } => {
                format!("谱行 {system_index} 避让包围盒无效：{detail}")
            }
            Self::SystemNotFoundForTick { tick } => {
                format!("未找到覆盖时值 {tick} 的谱行布局帧")
            }
            Self::UnorderedIntermediatePoint {
                span_id,
                prev_tick,
                curr_tick,
            } => {
                format!(
                    "踏板区间「{span_id}」中间动作点未按时值递增：前一点 {prev_tick}，当前点 {curr_tick}"
                )
            }
            Self::IntermediatePointOutOfRange {
                span_id,
                tick,
                start_tick,
                end_tick,
            } => {
                format!(
                    "踏板区间「{span_id}」中间动作点时值 {tick} 超出区间 [{start_tick}, {end_tick}]"
                )
            }
            Self::OverlappingExclusiveSpan {
                kind,
                first_id,
                second_id,
                overlap_tick,
            } => {
                format!(
                    "同类型{}踏板区间存在重叠：「{first_id}」与「{second_id}」在时值 {overlap_tick} 处冲突",
                    kind.label_zh()
                )
            }
            Self::TooManyEntities {
                entity,
                count,
                limit,
            } => {
                format!("{entity}数量超出上限：当前 {count}，上限 {limit}")
            }
            Self::InvalidNonFiniteValue { field } => {
                format!("字段「{field}」包含非有限浮点值")
            }
            Self::MissingLaneKind { kind } => {
                format!("轨道排序配置缺少踏板类型：{}", kind.label_zh())
            }
            Self::DuplicateLaneKind { kind } => {
                format!("轨道排序配置中存在重复的踏板类型：{}", kind.label_zh())
            }
        }
    }
}

impl fmt::Display for PedalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for PedalSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalKind {
    UnaCorda,
    Sostenuto,
    Sustain,
}

impl PedalKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sustain => "延音",
            Self::Sostenuto => "选择性延音",
            Self::UnaCorda => "弱音",
        }
    }

    pub fn midi_cc_number(self) -> u8 {
        match self {
            Self::Sustain => 64,
            Self::Sostenuto => 66,
            Self::UnaCorda => 67,
        }
    }

    pub fn from_midi_cc(cc_number: u8) -> Option<Self> {
        match cc_number {
            64 => Some(Self::Sustain),
            66 => Some(Self::Sostenuto),
            67 => Some(Self::UnaCorda),
            _ => None,
        }
    }

    pub fn default_lane_order() -> [Self; 3] {
        [Self::UnaCorda, Self::Sostenuto, Self::Sustain]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalNotationStyle {
    Bracket,
    PedStar,
    PedWithBracket,
    TextInstruction,
}

impl PedalNotationStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bracket => "纯折线方括号",
            Self::PedStar => "传统记号起止",
            Self::PedWithBracket => "混合记号折线",
            Self::TextInstruction => "文字表情指示",
        }
    }

    pub fn uses_bracket_line(self) -> bool {
        matches!(self, Self::Bracket | Self::PedWithBracket)
    }

    pub fn uses_ped_sign(self) -> bool {
        matches!(self, Self::PedStar | Self::PedWithBracket)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalDepthLevel {
    Up,
    Quarter,
    Half,
    ThreeQuarter,
    Full,
    Custom(u16),
}

impl PedalDepthLevel {
    pub fn from_bps(bps: u16) -> Result<Self, PedalSpecError> {
        if bps > 10000 {
            return Err(PedalSpecError::InvalidDepthBps { value: bps });
        }
        let level = match bps {
            0 => Self::Up,
            2500 => Self::Quarter,
            5000 => Self::Half,
            7500 => Self::ThreeQuarter,
            10000 => Self::Full,
            other => Self::Custom(other),
        };
        Ok(level)
    }

    pub fn bps(self) -> u16 {
        match self {
            Self::Up => 0,
            Self::Quarter => 2500,
            Self::Half => 5000,
            Self::ThreeQuarter => 7500,
            Self::Full => 10000,
            Self::Custom(v) => v,
        }
    }

    pub fn ratio(self) -> f64 {
        f64::from(self.bps()) / 10000.0
    }

    pub fn validate(self) -> Result<(), PedalSpecError> {
        if self.bps() > 10000 {
            return Err(PedalSpecError::InvalidDepthBps { value: self.bps() });
        }
        Ok(())
    }

    pub fn is_half_band(self, low_bps: u16, high_bps: u16) -> bool {
        let value = self.bps();
        value >= low_bps && value <= high_bps
    }

    pub fn from_midi_cc_value(value: u8) -> Result<Self, PedalSpecError> {
        if value > 127 {
            return Err(PedalSpecError::InvalidMidiValue { value });
        }
        let bps = ((u32::from(value) * 10000 + 63) / 127) as u16;
        Self::from_bps(bps.min(10000))
    }

    pub fn to_midi_cc_value(self) -> u8 {
        let clamped = self.bps().min(10000);
        ((u32::from(clamped) * 127 + 5000) / 10000).min(127) as u8
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "全抬",
            Self::Quarter => "四分之一踏",
            Self::Half => "半踏",
            Self::ThreeQuarter => "四分之三踏",
            Self::Full => "全踏",
            Self::Custom(_) => "自定义深度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalActionKind {
    Press,
    Release,
    Change,
    HalfChange,
    Flutter,
    GradualPress,
    GradualRelease,
    Simile,
}

impl PedalActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Press => "踩下",
            Self::Release => "抬起",
            Self::Change => "换踏",
            Self::HalfChange => "半换踏",
            Self::Flutter => "颤踏",
            Self::GradualPress => "渐踩",
            Self::GradualRelease => "渐抬",
            Self::Simile => "同法延续",
        }
    }

    pub fn musicxml_type(self) -> &'static str {
        match self {
            Self::Press => "start",
            Self::Release => "stop",
            Self::Change => "change",
            Self::HalfChange => "change",
            Self::Flutter => "continue",
            Self::GradualPress => "start",
            Self::GradualRelease => "continue",
            Self::Simile => "continue",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalPoint {
    pub tick: u64,
    pub depth: PedalDepthLevel,
    pub action: PedalActionKind,
}

impl PedalPoint {
    pub fn new(
        tick: u64,
        depth: PedalDepthLevel,
        action: PedalActionKind,
    ) -> Result<Self, PedalSpecError> {
        depth.validate()?;
        Ok(Self {
            tick,
            depth,
            action,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalSpanSpec {
    pub id: String,
    pub kind: PedalKind,
    pub style: PedalNotationStyle,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_depth: PedalDepthLevel,
    pub end_depth: PedalDepthLevel,
    pub intermediate_points: Vec<PedalPoint>,
    pub staff_index: u8,
    pub label: Option<String>,
}

impl PedalSpanSpec {
    pub fn new(
        id: String,
        kind: PedalKind,
        style: PedalNotationStyle,
        start_tick: u64,
        end_tick: u64,
        start_depth: PedalDepthLevel,
        end_depth: PedalDepthLevel,
        staff_index: u8,
    ) -> Result<Self, PedalSpecError> {
        let span = Self {
            id,
            kind,
            style,
            start_tick,
            end_tick,
            start_depth,
            end_depth,
            intermediate_points: Vec::new(),
            staff_index,
            label: None,
        };
        span.validate()?;
        Ok(span)
    }

    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if self.id.trim().is_empty() {
            return Err(PedalSpecError::EmptyIdentifier {
                entity: "踏板区间"
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(PedalSpecError::InvalidTickRange {
                span_id: self.id.clone(),
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        self.start_depth.validate()?;
        self.end_depth.validate()?;
        let mut prev_tick: Option<u64> = None;
        for pt in &self.intermediate_points {
            pt.depth.validate()?;
            if pt.tick <= self.start_tick || pt.tick >= self.end_tick {
                return Err(PedalSpecError::IntermediatePointOutOfRange {
                    span_id: self.id.clone(),
                    tick: pt.tick,
                    start_tick: self.start_tick,
                    end_tick: self.end_tick,
                });
            }
            if let Some(prev) = prev_tick
                && pt.tick <= prev
            {
                return Err(PedalSpecError::UnorderedIntermediatePoint {
                    span_id: self.id.clone(),
                    prev_tick: prev,
                    curr_tick: pt.tick,
                });
            }
            prev_tick = Some(pt.tick);
        }
        Ok(())
    }

    pub fn has_half_pedal(&self, low_bps: u16, high_bps: u16) -> bool {
        if self.start_depth.is_half_band(low_bps, high_bps)
            || self.end_depth.is_half_band(low_bps, high_bps)
        {
            return true;
        }
        self.intermediate_points.iter().any(|pt| {
            pt.action == PedalActionKind::HalfChange || pt.depth.is_half_band(low_bps, high_bps)
        })
    }

    pub fn change_count(&self) -> usize {
        self.intermediate_points
            .iter()
            .filter(|pt| pt.action == PedalActionKind::Change)
            .count()
    }

    pub fn half_change_count(&self) -> usize {
        self.intermediate_points
            .iter()
            .filter(|pt| pt.action == PedalActionKind::HalfChange)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalCcEvent {
    pub tick: u64,
    pub channel: u8,
    pub kind: PedalKind,
    pub value: u8,
}

impl PedalCcEvent {
    pub fn new(tick: u64, channel: u8, kind: PedalKind, value: u8) -> Result<Self, PedalSpecError> {
        if channel > 15 {
            return Err(PedalSpecError::InvalidCcChannel { channel });
        }
        if value > 127 {
            return Err(PedalSpecError::InvalidMidiValue { value });
        }
        Ok(Self {
            tick,
            channel,
            kind,
            value,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalEngravingConfig {
    pub line_thickness_sp: f64,
    pub start_hook_height_sp: f64,
    pub end_hook_height_sp: f64,
    pub change_notch_half_width_sp: f64,
    pub change_notch_height_sp: f64,
    pub half_pedal_notch_ratio: f64,
    pub half_pedal_dash_sp: f64,
    pub half_pedal_gap_sp: f64,
    pub flutter_tooth_width_sp: f64,
    pub flutter_tooth_height_sp: f64,
    pub min_clearance_below_staff_sp: f64,
    pub min_clearance_below_content_sp: f64,
    pub lane_vertical_spacing_sp: f64,
    pub baseline_snap_tolerance_sp: f64,
    pub system_break_overhang_sp: f64,
    pub system_resume_inset_sp: f64,
    pub ped_glyph_width_sp: f64,
    pub star_glyph_width_sp: f64,
    pub glyph_text_gap_sp: f64,
    pub half_pedal_low_bps: u16,
    pub half_pedal_high_bps: u16,
    pub change_merge_window_ticks: u64,
    pub release_hysteresis_bps: u16,
    pub lane_order: [PedalKind; 3],
    pub max_spans: usize,
    pub max_obstacles: usize,
}

impl Default for PedalEngravingConfig {
    fn default() -> Self {
        Self::classical_grand_staff()
    }
}

impl PedalEngravingConfig {
    pub fn classical_grand_staff() -> Self {
        Self {
            line_thickness_sp: DEFAULT_LINE_THICKNESS_SP,
            start_hook_height_sp: DEFAULT_START_HOOK_HEIGHT_SP,
            end_hook_height_sp: DEFAULT_END_HOOK_HEIGHT_SP,
            change_notch_half_width_sp: DEFAULT_CHANGE_NOTCH_HALF_WIDTH_SP,
            change_notch_height_sp: DEFAULT_CHANGE_NOTCH_HEIGHT_SP,
            half_pedal_notch_ratio: DEFAULT_HALF_PEDAL_NOTCH_RATIO,
            half_pedal_dash_sp: DEFAULT_HALF_PEDAL_DASH_SP,
            half_pedal_gap_sp: DEFAULT_HALF_PEDAL_GAP_SP,
            flutter_tooth_width_sp: DEFAULT_FLUTTER_TOOTH_WIDTH_SP,
            flutter_tooth_height_sp: DEFAULT_FLUTTER_TOOTH_HEIGHT_SP,
            min_clearance_below_staff_sp: DEFAULT_MIN_CLEARANCE_BELOW_STAFF_SP,
            min_clearance_below_content_sp: DEFAULT_MIN_CLEARANCE_BELOW_CONTENT_SP,
            lane_vertical_spacing_sp: DEFAULT_LANE_VERTICAL_SPACING_SP,
            baseline_snap_tolerance_sp: DEFAULT_BASELINE_SNAP_TOLERANCE_SP,
            system_break_overhang_sp: DEFAULT_SYSTEM_BREAK_OVERHANG_SP,
            system_resume_inset_sp: DEFAULT_SYSTEM_RESUME_INSET_SP,
            ped_glyph_width_sp: DEFAULT_PED_GLYPH_WIDTH_SP,
            star_glyph_width_sp: DEFAULT_STAR_GLYPH_WIDTH_SP,
            glyph_text_gap_sp: DEFAULT_GLYPH_TEXT_GAP_SP,
            half_pedal_low_bps: DEFAULT_HALF_PEDAL_LOW_BPS,
            half_pedal_high_bps: DEFAULT_HALF_PEDAL_HIGH_BPS,
            change_merge_window_ticks: DEFAULT_CHANGE_MERGE_WINDOW_TICKS,
            release_hysteresis_bps: DEFAULT_RELEASE_HYSTERESIS_BPS,
            lane_order: PedalKind::default_lane_order(),
            max_spans: 2048,
            max_obstacles: 8192,
        }
    }

    pub fn modern_bracket_only() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.change_notch_half_width_sp = 0.38;
        cfg.change_notch_height_sp = 0.72;
        cfg.start_hook_height_sp = 0.90;
        cfg.end_hook_height_sp = 0.90;
        cfg
    }

    pub fn romantic_expressive() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.min_clearance_below_staff_sp = 2.85;
        cfg.lane_vertical_spacing_sp = 1.85;
        cfg.half_pedal_notch_ratio = 0.60;
        cfg.change_merge_window_ticks = 360;
        cfg
    }

    pub fn compact_lead_sheet() -> Self {
        let mut cfg = Self::classical_grand_staff();
        cfg.min_clearance_below_staff_sp = 2.00;
        cfg.min_clearance_below_content_sp = 0.65;
        cfg.lane_vertical_spacing_sp = 1.35;
        cfg.start_hook_height_sp = 0.70;
        cfg.end_hook_height_sp = 0.70;
        cfg.change_notch_height_sp = 0.62;
        cfg
    }

    pub fn validate(&self) -> Result<(), PedalSpecError> {
        check_finite_range("line_thickness_sp", self.line_thickness_sp, 0.05, 0.50)?;
        check_finite_range(
            "start_hook_height_sp",
            self.start_hook_height_sp,
            0.20,
            2.50,
        )?;
        check_finite_range("end_hook_height_sp", self.end_hook_height_sp, 0.20, 2.50)?;
        check_finite_range(
            "change_notch_half_width_sp",
            self.change_notch_half_width_sp,
            0.10,
            1.50,
        )?;
        check_finite_range(
            "change_notch_height_sp",
            self.change_notch_height_sp,
            0.20,
            2.50,
        )?;
        check_finite_range(
            "half_pedal_notch_ratio",
            self.half_pedal_notch_ratio,
            0.20,
            0.90,
        )?;
        check_finite_range("half_pedal_dash_sp", self.half_pedal_dash_sp, 0.15, 3.00)?;
        check_finite_range("half_pedal_gap_sp", self.half_pedal_gap_sp, 0.10, 2.00)?;
        check_finite_range(
            "flutter_tooth_width_sp",
            self.flutter_tooth_width_sp,
            0.15,
            2.00,
        )?;
        check_finite_range(
            "flutter_tooth_height_sp",
            self.flutter_tooth_height_sp,
            0.10,
            1.50,
        )?;
        check_finite_range(
            "min_clearance_below_staff_sp",
            self.min_clearance_below_staff_sp,
            0.50,
            10.0,
        )?;
        check_finite_range(
            "min_clearance_below_content_sp",
            self.min_clearance_below_content_sp,
            0.20,
            5.0,
        )?;
        check_finite_range(
            "lane_vertical_spacing_sp",
            self.lane_vertical_spacing_sp,
            0.80,
            5.0,
        )?;
        check_finite_range(
            "baseline_snap_tolerance_sp",
            self.baseline_snap_tolerance_sp,
            0.0,
            3.0,
        )?;
        check_finite_range(
            "system_break_overhang_sp",
            self.system_break_overhang_sp,
            0.0,
            3.0,
        )?;
        check_finite_range(
            "system_resume_inset_sp",
            self.system_resume_inset_sp,
            0.0,
            4.0,
        )?;
        check_finite_range("ped_glyph_width_sp", self.ped_glyph_width_sp, 0.50, 6.0)?;
        check_finite_range("star_glyph_width_sp", self.star_glyph_width_sp, 0.30, 4.0)?;
        check_finite_range("glyph_text_gap_sp", self.glyph_text_gap_sp, 0.05, 2.0)?;
        if self.half_pedal_low_bps == 0
            || self.half_pedal_high_bps >= 10000
            || self.half_pedal_low_bps >= self.half_pedal_high_bps
        {
            return Err(PedalSpecError::InvalidConfig {
                field: "half_pedal_low_bps/half_pedal_high_bps",
                detail: String::from("半踏阈值必须满足 0 < 下限 < 上限 < 10000"),
            });
        }
        if self.release_hysteresis_bps >= self.half_pedal_low_bps {
            return Err(PedalSpecError::InvalidConfig {
                field: "release_hysteresis_bps",
                detail: String::from("释放迟滞值必须小于半踏下限阈值"),
            });
        }
        if self.max_spans == 0 || self.max_obstacles == 0 {
            return Err(PedalSpecError::InvalidConfig {
                field: "max_spans/max_obstacles",
                detail: String::from("数量上限必须大于 0"),
            });
        }
        let mut seen = BTreeSet::new();
        for kind in self.lane_order {
            if !seen.insert(kind) {
                return Err(PedalSpecError::DuplicateLaneKind { kind });
            }
        }
        for required in PedalKind::default_lane_order() {
            if !seen.contains(&required) {
                return Err(PedalSpecError::MissingLaneKind { kind: required });
            }
        }
        Ok(())
    }

    pub fn lane_rank(&self, kind: PedalKind) -> usize {
        self.lane_order
            .iter()
            .position(|k| *k == kind)
            .unwrap_or(self.lane_order.len())
    }
}

fn check_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), PedalSpecError> {
    if !value.is_finite() {
        return Err(PedalSpecError::InvalidNonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(PedalSpecError::InvalidConfig {
            field,
            detail: format!("当前值 {value:.3} 超出允许范围 [{min:.3}, {max:.3}]"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2d {
    pub x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

impl BoundingBoxSp {
    pub fn intersects(&self, other: &Self) -> bool {
        self.left_x_sp < other.right_x_sp
            && self.right_x_sp > other.left_x_sp
            && self.top_y_sp < other.bottom_y_sp
            && self.bottom_y_sp > other.top_y_sp
    }

    pub fn overlap_area(&self, other: &Self) -> f64 {
        let dx =
            (self.right_x_sp.min(other.right_x_sp) - self.left_x_sp.max(other.left_x_sp)).max(0.0);
        let dy =
            (self.bottom_y_sp.min(other.bottom_y_sp) - self.top_y_sp.max(other.top_y_sp)).max(0.0);
        dx * dy
    }

    pub fn horizontal_overlaps(&self, left_x: f64, right_x: f64) -> bool {
        self.left_x_sp < right_x && self.right_x_sp > left_x
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObstacleKind {
    Notehead,
    LedgerLine,
    Slur,
    Dynamic,
    Lyric,
    Ottava,
    Fingering,
}

impl ObstacleKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Notehead => "符头",
            Self::LedgerLine => "加线",
            Self::Slur => "圆滑线",
            Self::Dynamic => "力度记号",
            Self::Lyric => "歌词",
            Self::Ottava => "八度线",
            Self::Fingering => "指法",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalObstacleBox {
    pub system_index: usize,
    pub kind: ObstacleKind,
    pub bounds: BoundingBoxSp,
}

impl PedalObstacleBox {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if !self.bounds.left_x_sp.is_finite()
            || !self.bounds.right_x_sp.is_finite()
            || !self.bounds.top_y_sp.is_finite()
            || !self.bounds.bottom_y_sp.is_finite()
        {
            return Err(PedalSpecError::InvalidObstacleBox {
                system_index: self.system_index,
                detail: String::from("包围盒坐标包含非有限浮点值"),
            });
        }
        if self.bounds.left_x_sp > self.bounds.right_x_sp
            || self.bounds.top_y_sp > self.bounds.bottom_y_sp
        {
            return Err(PedalSpecError::InvalidObstacleBox {
                system_index: self.system_index,
                detail: String::from("包围盒左/上边界不能大于右/下边界"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemFrame {
    pub system_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub bottom_staff_y_sp: f64,
    pub content_bottom_y_sp: f64,
    pub left_margin_x_sp: f64,
    pub resume_x_sp: f64,
    pub right_edge_x_sp: f64,
}

impl SystemFrame {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(PedalSpecError::InvalidSystemFrame {
                system_index: self.system_index,
                detail: format!(
                    "起始时值 {} 必须小于结束时值 {}",
                    self.start_tick, self.end_tick
                ),
            });
        }
        if !self.bottom_staff_y_sp.is_finite()
            || !self.content_bottom_y_sp.is_finite()
            || !self.left_margin_x_sp.is_finite()
            || !self.resume_x_sp.is_finite()
            || !self.right_edge_x_sp.is_finite()
        {
            return Err(PedalSpecError::InvalidSystemFrame {
                system_index: self.system_index,
                detail: String::from("坐标字段包含非有限浮点值"),
            });
        }
        if self.left_margin_x_sp > self.resume_x_sp || self.resume_x_sp >= self.right_edge_x_sp {
            return Err(PedalSpecError::InvalidSystemFrame {
                system_index: self.system_index,
                detail: String::from("横向坐标必须满足 left_margin <= resume < right_edge"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickXAnchor {
    pub tick: u64,
    pub x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TickXMapping {
    anchors: Vec<TickXAnchor>,
}

impl TickXMapping {
    pub fn new(mut anchors: Vec<TickXAnchor>) -> Result<Self, PedalSpecError> {
        if anchors.len() < 2 {
            return Err(PedalSpecError::InvalidTickMapping {
                detail: String::from("至少需要 2 个时值横坐标锚点"),
            });
        }
        for anchor in &anchors {
            if !anchor.x_sp.is_finite() {
                return Err(PedalSpecError::InvalidTickMapping {
                    detail: String::from("锚点横坐标包含非有限浮点值"),
                });
            }
        }
        anchors.sort_by_key(|a| a.tick);
        for pair in anchors.windows(2) {
            if pair[0].tick >= pair[1].tick {
                return Err(PedalSpecError::InvalidTickMapping {
                    detail: format!("锚点时值重复：{}", pair[0].tick),
                });
            }
            if pair[0].x_sp > pair[1].x_sp {
                return Err(PedalSpecError::InvalidTickMapping {
                    detail: String::from("锚点横坐标必须随时间单调不减"),
                });
            }
        }
        Ok(Self { anchors })
    }

    pub fn linear_uniform(
        start_tick: u64,
        end_tick: u64,
        left_x_sp: f64,
        right_x_sp: f64,
    ) -> Result<Self, PedalSpecError> {
        Self::new(vec![
            TickXAnchor {
                tick: start_tick,
                x_sp: left_x_sp,
            },
            TickXAnchor {
                tick: end_tick,
                x_sp: right_x_sp,
            },
        ])
    }

    pub fn tick_to_x(&self, tick: u64) -> f64 {
        if tick <= self.anchors[0].tick {
            return self.anchors[0].x_sp;
        }
        let last = self.anchors[self.anchors.len() - 1];
        if tick >= last.tick {
            return last.x_sp;
        }
        for pair in self.anchors.windows(2) {
            if tick >= pair[0].tick && tick <= pair[1].tick {
                let dt = (pair[1].tick - pair[0].tick) as f64;
                if dt <= 0.0 {
                    return pair[0].x_sp;
                }
                let t = (tick - pair[0].tick) as f64 / dt;
                return pair[0].x_sp + (pair[1].x_sp - pair[0].x_sp) * t;
            }
        }
        last.x_sp
    }

    pub fn anchors(&self) -> &[TickXAnchor] {
        &self.anchors
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LineStrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SegmentRole {
    StartHook,
    HorizontalRun,
    ChangeNotchLeft,
    ChangeNotchRight,
    HalfStepRise,
    HalfStepFall,
    EndHook,
    FlutterTooth,
    ContinuationLine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalSegment {
    pub start: Point2d,
    pub end: Point2d,
    pub thickness_sp: f64,
    pub stroke_style: LineStrokeStyle,
    pub role: SegmentRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalGlyphKind {
    PedSign,
    StarRelease,
    HalfPedalSign,
    SostenutoText,
    UnaCordaText,
    TreCordeText,
    SimileText,
    CustomText,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalGlyphPlacement {
    pub kind: PedalGlyphKind,
    pub x_sp: f64,
    pub y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemPedalSlice {
    pub span_id: String,
    pub kind: PedalKind,
    pub style: PedalNotationStyle,
    pub system_index: usize,
    pub slice_index: usize,
    pub total_slices: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub baseline_y_sp: f64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub open_left: bool,
    pub open_right: bool,
    pub is_continuation: bool,
    pub contains_half_pedal: bool,
    pub segments: Vec<PedalSegment>,
    pub glyphs: Vec<PedalGlyphPlacement>,
    pub bounds: BoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutWarning {
    pub span_id: String,
    pub system_index: usize,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutSummary {
    pub span_count: usize,
    pub slice_count: usize,
    pub system_break_count: usize,
    pub total_change_notches: usize,
    pub total_half_changes: usize,
    pub flutter_segment_count: usize,
    pub warning_count: usize,
    pub counts_by_kind: BTreeMap<PedalKind, usize>,
    pub counts_by_style: BTreeMap<PedalNotationStyle, usize>,
    pub baseline_snapped_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutPlan {
    pub slices: Vec<SystemPedalSlice>,
    pub system_baselines: BTreeMap<(usize, PedalKind), f64>,
    pub lane_order: [PedalKind; 3],
    pub warnings: Vec<PedalLayoutWarning>,
    pub summary: PedalLayoutSummary,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionAuditReport {
    pub obstacle_collisions: usize,
    pub inter_lane_collisions: usize,
    pub max_overlap_area_sp2: f64,
    pub details_zh: Vec<String>,
}

impl CollisionAuditReport {
    pub fn is_clean(&self) -> bool {
        self.obstacle_collisions == 0 && self.inter_lane_collisions == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlPedalToken {
    pub tick: u64,
    pub kind: PedalKind,
    pub pedal_type: &'static str,
    pub line: bool,
    pub sign: bool,
    pub relative_y_tenths: i32,
}

pub fn convert_cc_events_to_spans(
    events: &[PedalCcEvent],
    config: &PedalEngravingConfig,
    style: PedalNotationStyle,
    staff_index: u8,
) -> Result<Vec<PedalSpanSpec>, PedalSpecError> {
    config.validate()?;
    let mut grouped: BTreeMap<(u8, PedalKind), Vec<PedalCcEvent>> = BTreeMap::new();
    for event in events {
        if event.channel > 15 {
            return Err(PedalSpecError::InvalidCcChannel {
                channel: event.channel,
            });
        }
        if event.value > 127 {
            return Err(PedalSpecError::InvalidMidiValue { value: event.value });
        }
        grouped
            .entry((event.channel, event.kind))
            .or_default()
            .push(*event);
    }

    let mut spans = Vec::new();
    let mut next_id: u64 = 1;
    let release_threshold = config
        .half_pedal_low_bps
        .saturating_sub(config.release_hysteresis_bps);

    for ((_channel, kind), mut evs) in grouped {
        evs.sort_by_key(|e| (e.tick, e.value));
        let mut active_start_tick: Option<u64> = None;
        let mut active_start_depth = PedalDepthLevel::Up;
        let mut active_last_depth = PedalDepthLevel::Up;
        let mut active_points: Vec<PedalPoint> = Vec::new();
        let mut pending_release_tick: Option<u64> = None;

        for ev in evs {
            let depth = PedalDepthLevel::from_midi_cc_value(ev.value)?;
            let bps = depth.bps();

            match active_start_tick {
                None => {
                    if bps >= config.half_pedal_low_bps {
                        active_start_tick = Some(ev.tick);
                        active_start_depth = depth;
                        active_last_depth = depth;
                        active_points.clear();
                        pending_release_tick = None;
                    }
                }
                Some(start_tick) => {
                    if let Some(rel_tick) = pending_release_tick {
                        if bps >= config.half_pedal_low_bps {
                            if ev.tick.saturating_sub(rel_tick) <= config.change_merge_window_ticks
                                && rel_tick > start_tick
                            {
                                let action = if depth.is_half_band(
                                    config.half_pedal_low_bps,
                                    config.half_pedal_high_bps,
                                ) {
                                    PedalActionKind::HalfChange
                                } else {
                                    PedalActionKind::Change
                                };
                                push_or_replace_point(
                                    &mut active_points,
                                    PedalPoint {
                                        tick: rel_tick,
                                        depth,
                                        action,
                                    },
                                );
                                active_last_depth = depth;
                                pending_release_tick = None;
                                continue;
                            } else {
                                if rel_tick > start_tick {
                                    let mut span = PedalSpanSpec::new(
                                        format!("pedal_{next_id}"),
                                        kind,
                                        style,
                                        start_tick,
                                        rel_tick,
                                        active_start_depth,
                                        active_last_depth,
                                        staff_index,
                                    )?;
                                    span.intermediate_points = std::mem::take(&mut active_points);
                                    spans.push(span);
                                    next_id += 1;
                                }
                                active_start_tick = Some(ev.tick);
                                active_start_depth = depth;
                                active_last_depth = depth;
                                active_points.clear();
                                pending_release_tick = None;
                                continue;
                            }
                        }
                    }

                    if bps <= release_threshold {
                        pending_release_tick = Some(ev.tick);
                    } else {
                        let prev_half = active_last_depth
                            .is_half_band(config.half_pedal_low_bps, config.half_pedal_high_bps);
                        let curr_half = depth
                            .is_half_band(config.half_pedal_low_bps, config.half_pedal_high_bps);
                        let diff = bps.abs_diff(active_last_depth.bps());
                        if ev.tick > start_tick
                            && (prev_half != curr_half || (curr_half && diff >= 1200))
                        {
                            push_or_replace_point(
                                &mut active_points,
                                PedalPoint {
                                    tick: ev.tick,
                                    depth,
                                    action: PedalActionKind::HalfChange,
                                },
                            );
                        }
                        active_last_depth = depth;
                        pending_release_tick = None;
                    }
                }
            }
        }

        if let (Some(start_tick), Some(rel_tick)) = (active_start_tick, pending_release_tick)
            && rel_tick > start_tick
        {
            let mut span = PedalSpanSpec::new(
                format!("pedal_{next_id}"),
                kind,
                style,
                start_tick,
                rel_tick,
                active_start_depth,
                active_last_depth,
                staff_index,
            )?;
            active_points.retain(|p| p.tick > start_tick && p.tick < rel_tick);
            span.intermediate_points = active_points;
            spans.push(span);
            next_id += 1;
        }
    }

    spans.sort_by_key(|s| (s.start_tick, s.kind, s.id.clone()));
    Ok(spans)
}

fn push_or_replace_point(points: &mut Vec<PedalPoint>, candidate: PedalPoint) {
    if let Some(last) = points.last_mut()
        && last.tick == candidate.tick
    {
        *last = candidate;
        return;
    }
    points.push(candidate);
}

pub fn export_spans_to_cc_events(
    spans: &[PedalSpanSpec],
    channel: u8,
) -> Result<Vec<PedalCcEvent>, PedalSpecError> {
    if channel > 15 {
        return Err(PedalSpecError::InvalidCcChannel { channel });
    }
    let mut events = Vec::new();
    for span in spans {
        span.validate()?;
        events.push(PedalCcEvent::new(
            span.start_tick,
            channel,
            span.kind,
            span.start_depth.to_midi_cc_value(),
        )?);
        for pt in &span.intermediate_points {
            match pt.action {
                PedalActionKind::Change => {
                    let release_tick = pt.tick.saturating_sub(1).max(span.start_tick);
                    if release_tick > span.start_tick {
                        events.push(PedalCcEvent::new(release_tick, channel, span.kind, 0)?);
                    }
                    events.push(PedalCcEvent::new(
                        pt.tick,
                        channel,
                        span.kind,
                        pt.depth.to_midi_cc_value(),
                    )?);
                }
                PedalActionKind::HalfChange
                | PedalActionKind::GradualPress
                | PedalActionKind::GradualRelease
                | PedalActionKind::Flutter => {
                    events.push(PedalCcEvent::new(
                        pt.tick,
                        channel,
                        span.kind,
                        pt.depth.to_midi_cc_value(),
                    )?);
                }
                PedalActionKind::Press | PedalActionKind::Release | PedalActionKind::Simile => {}
            }
        }
        events.push(PedalCcEvent::new(span.end_tick, channel, span.kind, 0)?);
    }
    events.sort_by_key(|e| (e.tick, e.kind, e.value));
    Ok(events)
}

pub fn layout_pedal_markings(
    spans: &[PedalSpanSpec],
    systems: &[SystemFrame],
    tick_map: &TickXMapping,
    obstacles: &[PedalObstacleBox],
    config: &PedalEngravingConfig,
) -> Result<PedalLayoutPlan, PedalSpecError> {
    config.validate()?;
    if spans.len() > config.max_spans {
        return Err(PedalSpecError::TooManyEntities {
            entity: "踏板区间",
            count: spans.len(),
            limit: config.max_spans,
        });
    }
    if obstacles.len() > config.max_obstacles {
        return Err(PedalSpecError::TooManyEntities {
            entity: "避让包围盒",
            count: obstacles.len(),
            limit: config.max_obstacles,
        });
    }
    if systems.is_empty() {
        return Err(PedalSpecError::EmptySystemFrames);
    }

    let mut sys_map: BTreeMap<usize, SystemFrame> = BTreeMap::new();
    for frame in systems {
        frame.validate()?;
        if sys_map.insert(frame.system_index, *frame).is_some() {
            return Err(PedalSpecError::DuplicateSystemIndex {
                system_index: frame.system_index,
            });
        }
    }

    let mut sorted_systems: Vec<SystemFrame> = sys_map.values().copied().collect();
    sorted_systems.sort_by_key(|s| s.start_tick);

    for obs in obstacles {
        obs.validate()?;
    }

    let mut seen_ids = BTreeSet::new();
    let mut sorted_spans: Vec<&PedalSpanSpec> = Vec::with_capacity(spans.len());
    for span in spans {
        span.validate()?;
        if !seen_ids.insert(span.id.clone()) {
            return Err(PedalSpecError::DuplicateSpanId {
                span_id: span.id.clone(),
            });
        }
        sorted_spans.push(span);
    }
    sorted_spans.sort_by_key(|s| (s.kind, s.start_tick, s.end_tick, s.id.clone()));

    let mut by_kind: BTreeMap<PedalKind, Vec<&PedalSpanSpec>> = BTreeMap::new();
    for span in &sorted_spans {
        by_kind.entry(span.kind).or_default().push(*span);
    }
    for (kind, group) in &by_kind {
        for pair in group.windows(2) {
            if pair[1].start_tick < pair[0].end_tick {
                return Err(PedalSpecError::OverlappingExclusiveSpan {
                    kind: *kind,
                    first_id: pair[0].id.clone(),
                    second_id: pair[1].id.clone(),
                    overlap_tick: pair[1].start_tick,
                });
            }
        }
    }

    let mut warnings = Vec::new();
    let mut raw_slices: Vec<RawSlice> = Vec::new();
    let mut system_break_count: usize = 0;

    for span in &sorted_spans {
        let covered: Vec<SystemFrame> = sorted_systems
            .iter()
            .copied()
            .filter(|f| f.start_tick < span.end_tick && f.end_tick > span.start_tick)
            .collect();
        if covered.is_empty() {
            return Err(PedalSpecError::SystemNotFoundForTick {
                tick: span.start_tick,
            });
        }
        let total_slices = covered.len();
        if total_slices > 1 {
            system_break_count += total_slices - 1;
        }
        for (idx, frame) in covered.iter().enumerate() {
            let slice_start = span.start_tick.max(frame.start_tick);
            let slice_end = span.end_tick.min(frame.end_tick);
            let open_left = idx > 0;
            let open_right = idx + 1 < total_slices;
            let left_x = if open_left {
                (frame.resume_x_sp - config.system_resume_inset_sp).max(frame.left_margin_x_sp)
            } else {
                tick_map
                    .tick_to_x(slice_start)
                    .clamp(frame.left_margin_x_sp, frame.right_edge_x_sp)
            };
            let right_x = if open_right {
                frame.right_edge_x_sp + config.system_break_overhang_sp
            } else {
                tick_map
                    .tick_to_x(slice_end)
                    .clamp(left_x, frame.right_edge_x_sp)
            };

            let slice_points: Vec<PedalPoint> = span
                .intermediate_points
                .iter()
                .copied()
                .filter(|pt| pt.tick > slice_start && pt.tick < slice_end)
                .collect();

            raw_slices.push(RawSlice {
                span: (*span).clone(),
                frame: *frame,
                slice_index: idx,
                total_slices,
                start_tick: slice_start,
                end_tick: slice_end,
                left_x_sp: left_x,
                right_x_sp: right_x,
                open_left,
                open_right,
                points: slice_points,
                baseline_y_sp: 0.0,
            });
        }
    }

    let mut obs_by_system: BTreeMap<usize, Vec<&PedalObstacleBox>> = BTreeMap::new();
    for obs in obstacles {
        obs_by_system.entry(obs.system_index).or_default().push(obs);
    }

    let mut system_baselines: BTreeMap<(usize, PedalKind), f64> = BTreeMap::new();
    let mut baseline_snapped_count: usize = 0;

    for frame in &sorted_systems {
        let sys_obs = obs_by_system.get(&frame.system_index);
        let mut prev_lane_bottom = frame.bottom_staff_y_sp + config.min_clearance_below_staff_sp;
        let content_floor = frame.content_bottom_y_sp + config.min_clearance_below_content_sp;
        if content_floor > prev_lane_bottom {
            prev_lane_bottom = content_floor;
        }

        let present_kinds: Vec<PedalKind> = config
            .lane_order
            .iter()
            .copied()
            .filter(|k| {
                raw_slices
                    .iter()
                    .any(|s| s.frame.system_index == frame.system_index && s.span.kind == *k)
            })
            .collect();

        let mut lane_floor = prev_lane_bottom;
        for kind in present_kinds {
            let mut desired_baselines: Vec<f64> = Vec::new();
            for slice in raw_slices
                .iter()
                .filter(|s| s.frame.system_index == frame.system_index && s.span.kind == kind)
            {
                let mut local_y = lane_floor;
                if let Some(obs_list) = sys_obs {
                    for obs in obs_list {
                        if obs
                            .bounds
                            .horizontal_overlaps(slice.left_x_sp, slice.right_x_sp)
                        {
                            let needed = obs.bounds.bottom_y_sp
                                + config.min_clearance_below_content_sp
                                + config.start_hook_height_sp;
                            if needed > local_y {
                                local_y = needed;
                            }
                        }
                    }
                }
                desired_baselines.push(local_y);
            }

            let min_y = desired_baselines
                .iter()
                .copied()
                .fold(f64::INFINITY, f64::min);
            let max_y = desired_baselines
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            let snapped = if desired_baselines.len() > 1
                && (max_y - min_y) <= config.baseline_snap_tolerance_sp
            {
                baseline_snapped_count += desired_baselines.len();
                true
            } else {
                false
            };

            let unified_y = max_y;
            system_baselines.insert((frame.system_index, kind), unified_y);

            let mut idx_in_kind = 0usize;
            for slice in raw_slices
                .iter_mut()
                .filter(|s| s.frame.system_index == frame.system_index && s.span.kind == kind)
            {
                let y = if snapped {
                    unified_y
                } else {
                    desired_baselines[idx_in_kind]
                };
                slice.baseline_y_sp = y;
                idx_in_kind += 1;
            }

            lane_floor = unified_y + config.lane_vertical_spacing_sp;
        }
    }

    let mut slices = Vec::with_capacity(raw_slices.len());
    let mut total_change_notches: usize = 0;
    let mut total_half_changes: usize = 0;
    let mut flutter_segment_count: usize = 0;
    let mut counts_by_kind: BTreeMap<PedalKind, usize> = BTreeMap::new();
    let mut counts_by_style: BTreeMap<PedalNotationStyle, usize> = BTreeMap::new();

    for span in &sorted_spans {
        *counts_by_kind.entry(span.kind).or_insert(0) += 1;
        *counts_by_style.entry(span.style).or_insert(0) += 1;
    }

    raw_slices.sort_by_key(|s| {
        (
            s.frame.system_index,
            config.lane_rank(s.span.kind),
            s.start_tick,
            s.span.id.clone(),
        )
    });

    for raw in raw_slices {
        let built = build_slice_geometry(&raw, tick_map, config, &mut warnings);
        total_change_notches += built
            .segments
            .iter()
            .filter(|seg| seg.role == SegmentRole::ChangeNotchLeft)
            .count();
        total_half_changes += built
            .segments
            .iter()
            .filter(|seg| seg.role == SegmentRole::HalfStepRise)
            .count();
        flutter_segment_count += built
            .segments
            .iter()
            .filter(|seg| seg.role == SegmentRole::FlutterTooth)
            .count();
        slices.push(built);
    }

    let summary = PedalLayoutSummary {
        span_count: sorted_spans.len(),
        slice_count: slices.len(),
        system_break_count,
        total_change_notches,
        total_half_changes,
        flutter_segment_count,
        warning_count: warnings.len(),
        counts_by_kind,
        counts_by_style,
        baseline_snapped_count,
    };

    let checksum_fnv1a64 = compute_plan_checksum(&slices, &warnings);

    Ok(PedalLayoutPlan {
        slices,
        system_baselines,
        lane_order: config.lane_order,
        warnings,
        summary,
        checksum_fnv1a64,
    })
}

struct RawSlice {
    span: PedalSpanSpec,
    frame: SystemFrame,
    slice_index: usize,
    total_slices: usize,
    start_tick: u64,
    end_tick: u64,
    left_x_sp: f64,
    right_x_sp: f64,
    open_left: bool,
    open_right: bool,
    points: Vec<PedalPoint>,
    baseline_y_sp: f64,
}

fn build_slice_geometry(
    raw: &RawSlice,
    tick_map: &TickXMapping,
    config: &PedalEngravingConfig,
    warnings: &mut Vec<PedalLayoutWarning>,
) -> SystemPedalSlice {
    let baseline_y = raw.baseline_y_sp;
    let thickness = config.line_thickness_sp;
    let mut segments = Vec::new();
    let mut glyphs = Vec::new();

    let mut line_start_x = raw.left_x_sp;
    let mut line_end_x = raw.right_x_sp;

    if !raw.open_left {
        match raw.span.style {
            PedalNotationStyle::PedStar | PedalNotationStyle::PedWithBracket => {
                let text = match raw.span.kind {
                    PedalKind::Sustain => String::from("Ped."),
                    PedalKind::Sostenuto => String::from("Sost."),
                    PedalKind::UnaCorda => String::from("una corda"),
                };
                let glyph_kind = match raw.span.kind {
                    PedalKind::Sustain => PedalGlyphKind::PedSign,
                    PedalKind::Sostenuto => PedalGlyphKind::SostenutoText,
                    PedalKind::UnaCorda => PedalGlyphKind::UnaCordaText,
                };
                let width = config.ped_glyph_width_sp;
                glyphs.push(PedalGlyphPlacement {
                    kind: glyph_kind,
                    x_sp: raw.left_x_sp,
                    y_sp: baseline_y,
                    width_sp: width,
                    height_sp: config.start_hook_height_sp,
                    text,
                });
                if raw.span.style == PedalNotationStyle::PedWithBracket {
                    line_start_x =
                        (raw.left_x_sp + width + config.glyph_text_gap_sp).min(line_end_x);
                }
            }
            PedalNotationStyle::TextInstruction => {
                let label = raw
                    .span
                    .label
                    .clone()
                    .unwrap_or_else(|| match raw.span.kind {
                        PedalKind::Sustain => String::from("con pedale"),
                        PedalKind::Sostenuto => String::from("sostenuto"),
                        PedalKind::UnaCorda => String::from("una corda"),
                    });
                glyphs.push(PedalGlyphPlacement {
                    kind: PedalGlyphKind::CustomText,
                    x_sp: raw.left_x_sp,
                    y_sp: baseline_y,
                    width_sp: config.ped_glyph_width_sp,
                    height_sp: config.start_hook_height_sp,
                    text: label,
                });
            }
            PedalNotationStyle::Bracket => {
                segments.push(PedalSegment {
                    start: Point2d {
                        x_sp: raw.left_x_sp,
                        y_sp: baseline_y - config.start_hook_height_sp,
                    },
                    end: Point2d {
                        x_sp: raw.left_x_sp,
                        y_sp: baseline_y,
                    },
                    thickness_sp: thickness,
                    stroke_style: LineStrokeStyle::Solid,
                    role: SegmentRole::StartHook,
                });
            }
        }
    }

    if !raw.open_right && raw.span.style == PedalNotationStyle::PedStar {
        let star_x = (raw.right_x_sp - config.star_glyph_width_sp).max(raw.left_x_sp);
        glyphs.push(PedalGlyphPlacement {
            kind: PedalGlyphKind::StarRelease,
            x_sp: star_x,
            y_sp: baseline_y,
            width_sp: config.star_glyph_width_sp,
            height_sp: config.end_hook_height_sp,
            text: String::from("*"),
        });
    } else if !raw.open_right && raw.span.style == PedalNotationStyle::TextInstruction {
        let end_text = match raw.span.kind {
            PedalKind::UnaCorda => String::from("tre corde"),
            PedalKind::Sustain => String::from("senza pedale"),
            PedalKind::Sostenuto => String::from("fine sost."),
        };
        let glyph_kind = if raw.span.kind == PedalKind::UnaCorda {
            PedalGlyphKind::TreCordeText
        } else {
            PedalGlyphKind::CustomText
        };
        glyphs.push(PedalGlyphPlacement {
            kind: glyph_kind,
            x_sp: raw.right_x_sp,
            y_sp: baseline_y,
            width_sp: config.ped_glyph_width_sp,
            height_sp: config.end_hook_height_sp,
            text: end_text,
        });
    }

    let contains_half_pedal = raw
        .span
        .has_half_pedal(config.half_pedal_low_bps, config.half_pedal_high_bps);

    if raw.span.style.uses_bracket_line() {
        if raw.open_right && raw.span.style == PedalNotationStyle::PedWithBracket {
            line_end_x = raw.right_x_sp;
        }
        let mut cursor_x = line_start_x;
        let mut current_stroke = if contains_half_pedal
            && raw
                .span
                .start_depth
                .is_half_band(config.half_pedal_low_bps, config.half_pedal_high_bps)
        {
            LineStrokeStyle::Dashed
        } else {
            LineStrokeStyle::Solid
        };

        for pt in &raw.points {
            let pt_x = tick_map.tick_to_x(pt.tick).clamp(line_start_x, line_end_x);
            match pt.action {
                PedalActionKind::Change => {
                    let available_left = (pt_x - cursor_x).max(0.0);
                    let available_right = (line_end_x - pt_x).max(0.0);
                    let half_w = config
                        .change_notch_half_width_sp
                        .min(available_left)
                        .min(available_right);
                    if half_w < config.change_notch_half_width_sp * 0.5 {
                        warnings.push(PedalLayoutWarning {
                            span_id: raw.span.id.clone(),
                            system_index: raw.frame.system_index,
                            message_zh: format!(
                                "踏板区间「{}」在时值 {} 处空间过窄，换踏折角已自适应收缩",
                                raw.span.id, pt.tick
                            ),
                        });
                    }
                    let notch_left = pt_x - half_w;
                    let notch_right = pt_x + half_w;
                    if notch_left > cursor_x {
                        segments.push(PedalSegment {
                            start: Point2d {
                                x_sp: cursor_x,
                                y_sp: baseline_y,
                            },
                            end: Point2d {
                                x_sp: notch_left,
                                y_sp: baseline_y,
                            },
                            thickness_sp: thickness,
                            stroke_style: current_stroke,
                            role: SegmentRole::HorizontalRun,
                        });
                    }
                    let apex_y = baseline_y - config.change_notch_height_sp;
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: notch_left,
                            y_sp: baseline_y,
                        },
                        end: Point2d {
                            x_sp: pt_x,
                            y_sp: apex_y,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Solid,
                        role: SegmentRole::ChangeNotchLeft,
                    });
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: pt_x,
                            y_sp: apex_y,
                        },
                        end: Point2d {
                            x_sp: notch_right,
                            y_sp: baseline_y,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Solid,
                        role: SegmentRole::ChangeNotchRight,
                    });
                    cursor_x = notch_right;
                    current_stroke = LineStrokeStyle::Solid;
                }
                PedalActionKind::HalfChange => {
                    let available_left = (pt_x - cursor_x).max(0.0);
                    let available_right = (line_end_x - pt_x).max(0.0);
                    let half_w = (config.change_notch_half_width_sp * 0.85)
                        .min(available_left)
                        .min(available_right);
                    let step_h = config.change_notch_height_sp * config.half_pedal_notch_ratio;
                    let left_x = pt_x - half_w;
                    let right_x = pt_x + half_w;
                    if left_x > cursor_x {
                        segments.push(PedalSegment {
                            start: Point2d {
                                x_sp: cursor_x,
                                y_sp: baseline_y,
                            },
                            end: Point2d {
                                x_sp: left_x,
                                y_sp: baseline_y,
                            },
                            thickness_sp: thickness,
                            stroke_style: current_stroke,
                            role: SegmentRole::HorizontalRun,
                        });
                    }
                    let step_y = baseline_y - step_h;
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: left_x,
                            y_sp: baseline_y,
                        },
                        end: Point2d {
                            x_sp: pt_x,
                            y_sp: step_y,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Solid,
                        role: SegmentRole::HalfStepRise,
                    });
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: pt_x,
                            y_sp: step_y,
                        },
                        end: Point2d {
                            x_sp: right_x,
                            y_sp: baseline_y,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Dashed,
                        role: SegmentRole::HalfStepFall,
                    });
                    glyphs.push(PedalGlyphPlacement {
                        kind: PedalGlyphKind::HalfPedalSign,
                        x_sp: pt_x - config.change_notch_half_width_sp * 0.5,
                        y_sp: step_y - 0.35,
                        width_sp: 0.70,
                        height_sp: 0.55,
                        text: String::from("1/2"),
                    });
                    cursor_x = right_x;
                    current_stroke = LineStrokeStyle::Dashed;
                }
                PedalActionKind::Flutter => {
                    if pt_x > cursor_x {
                        segments.push(PedalSegment {
                            start: Point2d {
                                x_sp: cursor_x,
                                y_sp: baseline_y,
                            },
                            end: Point2d {
                                x_sp: pt_x,
                                y_sp: baseline_y,
                            },
                            thickness_sp: thickness,
                            stroke_style: current_stroke,
                            role: SegmentRole::HorizontalRun,
                        });
                    }
                    let tooth_end = (pt_x + config.flutter_tooth_width_sp).min(line_end_x);
                    let mid_x = (pt_x + tooth_end) * 0.5;
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: pt_x,
                            y_sp: baseline_y,
                        },
                        end: Point2d {
                            x_sp: mid_x,
                            y_sp: baseline_y - config.flutter_tooth_height_sp,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Solid,
                        role: SegmentRole::FlutterTooth,
                    });
                    segments.push(PedalSegment {
                        start: Point2d {
                            x_sp: mid_x,
                            y_sp: baseline_y - config.flutter_tooth_height_sp,
                        },
                        end: Point2d {
                            x_sp: tooth_end,
                            y_sp: baseline_y,
                        },
                        thickness_sp: thickness,
                        stroke_style: LineStrokeStyle::Solid,
                        role: SegmentRole::FlutterTooth,
                    });
                    cursor_x = tooth_end;
                }
                PedalActionKind::GradualPress => {
                    if pt_x > cursor_x {
                        segments.push(PedalSegment {
                            start: Point2d {
                                x_sp: cursor_x,
                                y_sp: baseline_y,
                            },
                            end: Point2d {
                                x_sp: pt_x,
                                y_sp: baseline_y,
                            },
                            thickness_sp: thickness,
                            stroke_style: LineStrokeStyle::Dotted,
                            role: SegmentRole::HorizontalRun,
                        });
                    }
                    cursor_x = pt_x;
                    current_stroke = LineStrokeStyle::Solid;
                }
                PedalActionKind::GradualRelease => {
                    if pt_x > cursor_x {
                        segments.push(PedalSegment {
                            start: Point2d {
                                x_sp: cursor_x,
                                y_sp: baseline_y,
                            },
                            end: Point2d {
                                x_sp: pt_x,
                                y_sp: baseline_y,
                            },
                            thickness_sp: thickness,
                            stroke_style: current_stroke,
                            role: SegmentRole::HorizontalRun,
                        });
                    }
                    cursor_x = pt_x;
                    current_stroke = LineStrokeStyle::Dashed;
                }
                PedalActionKind::Simile => {
                    glyphs.push(PedalGlyphPlacement {
                        kind: PedalGlyphKind::SimileText,
                        x_sp: pt_x,
                        y_sp: baseline_y,
                        width_sp: config.ped_glyph_width_sp,
                        height_sp: config.start_hook_height_sp,
                        text: String::from("sim."),
                    });
                }
                PedalActionKind::Press | PedalActionKind::Release => {}
            }
        }

        if line_end_x > cursor_x {
            let role = if raw.open_left || raw.open_right {
                SegmentRole::ContinuationLine
            } else {
                SegmentRole::HorizontalRun
            };
            segments.push(PedalSegment {
                start: Point2d {
                    x_sp: cursor_x,
                    y_sp: baseline_y,
                },
                end: Point2d {
                    x_sp: line_end_x,
                    y_sp: baseline_y,
                },
                thickness_sp: thickness,
                stroke_style: current_stroke,
                role,
            });
        }

        if !raw.open_right {
            segments.push(PedalSegment {
                start: Point2d {
                    x_sp: line_end_x,
                    y_sp: baseline_y,
                },
                end: Point2d {
                    x_sp: line_end_x,
                    y_sp: baseline_y - config.end_hook_height_sp,
                },
                thickness_sp: thickness,
                stroke_style: LineStrokeStyle::Solid,
                role: SegmentRole::EndHook,
            });
        }
    }

    let mut top_y = baseline_y - config.start_hook_height_sp.max(config.end_hook_height_sp);
    let mut bottom_y = baseline_y + thickness * 0.5;
    let mut left_x = raw.left_x_sp;
    let mut right_x = raw.right_x_sp;

    for seg in &segments {
        left_x = left_x.min(seg.start.x_sp).min(seg.end.x_sp);
        right_x = right_x.max(seg.start.x_sp).max(seg.end.x_sp);
        top_y = top_y.min(seg.start.y_sp).min(seg.end.y_sp) - thickness * 0.5;
        bottom_y = bottom_y.max(seg.start.y_sp).max(seg.end.y_sp) + thickness * 0.5;
    }
    for glyph in &glyphs {
        left_x = left_x.min(glyph.x_sp);
        right_x = right_x.max(glyph.x_sp + glyph.width_sp);
        top_y = top_y.min(glyph.y_sp - glyph.height_sp);
        bottom_y = bottom_y.max(glyph.y_sp);
    }

    SystemPedalSlice {
        span_id: raw.span.id.clone(),
        kind: raw.span.kind,
        style: raw.span.style,
        system_index: raw.frame.system_index,
        slice_index: raw.slice_index,
        total_slices: raw.total_slices,
        start_tick: raw.start_tick,
        end_tick: raw.end_tick,
        baseline_y_sp: baseline_y,
        left_x_sp: raw.left_x_sp,
        right_x_sp: raw.right_x_sp,
        open_left: raw.open_left,
        open_right: raw.open_right,
        is_continuation: raw.open_left,
        contains_half_pedal,
        segments,
        glyphs,
        bounds: BoundingBoxSp {
            left_x_sp: left_x,
            right_x_sp: right_x,
            top_y_sp: top_y,
            bottom_y_sp: bottom_y,
        },
    }
}

pub fn audit_layout_collisions(
    plan: &PedalLayoutPlan,
    obstacles: &[PedalObstacleBox],
) -> CollisionAuditReport {
    let mut obstacle_collisions = 0usize;
    let mut inter_lane_collisions = 0usize;
    let mut max_overlap_area_sp2 = 0.0f64;
    let mut details_zh = Vec::new();

    for slice in &plan.slices {
        for obs in obstacles {
            if obs.system_index == slice.system_index && slice.bounds.intersects(&obs.bounds) {
                let area = slice.bounds.overlap_area(&obs.bounds);
                if area > 1e-6 {
                    obstacle_collisions += 1;
                    if area > max_overlap_area_sp2 {
                        max_overlap_area_sp2 = area;
                    }
                    details_zh.push(format!(
                        "谱行 {} 踏板「{}」与{}包围盒发生重叠，面积 {:.3} sp²",
                        slice.system_index,
                        slice.span_id,
                        obs.kind.label_zh(),
                        area
                    ));
                }
            }
        }
    }

    for i in 0..plan.slices.len() {
        for j in (i + 1)..plan.slices.len() {
            let a = &plan.slices[i];
            let b = &plan.slices[j];
            if a.system_index == b.system_index
                && a.kind != b.kind
                && a.bounds.intersects(&b.bounds)
            {
                let area = a.bounds.overlap_area(&b.bounds);
                if area > 1e-6 {
                    inter_lane_collisions += 1;
                    if area > max_overlap_area_sp2 {
                        max_overlap_area_sp2 = area;
                    }
                    details_zh.push(format!(
                        "谱行 {} 跨踏板轨道重叠：{}「{}」与{}「{}」，面积 {:.3} sp²",
                        a.system_index,
                        a.kind.label_zh(),
                        a.span_id,
                        b.kind.label_zh(),
                        b.span_id,
                        area
                    ));
                }
            }
        }
    }

    CollisionAuditReport {
        obstacle_collisions,
        inter_lane_collisions,
        max_overlap_area_sp2,
        details_zh,
    }
}

pub fn describe_musicxml_pedal_tokens(plan: &PedalLayoutPlan) -> Vec<MusicXmlPedalToken> {
    let mut tokens = Vec::new();
    for slice in &plan.slices {
        let rel_y = (-slice.baseline_y_sp * 10.0).round() as i32;
        let line = slice.style.uses_bracket_line();
        let sign = slice.style.uses_ped_sign();
        let start_type = if slice.is_continuation {
            "continue"
        } else if slice.kind == PedalKind::Sostenuto {
            "sostenuto"
        } else {
            "start"
        };
        tokens.push(MusicXmlPedalToken {
            tick: slice.start_tick,
            kind: slice.kind,
            pedal_type: start_type,
            line,
            sign,
            relative_y_tenths: rel_y,
        });
        for seg in &slice.segments {
            if seg.role == SegmentRole::ChangeNotchLeft || seg.role == SegmentRole::HalfStepRise {
                tokens.push(MusicXmlPedalToken {
                    tick: slice.start_tick,
                    kind: slice.kind,
                    pedal_type: "change",
                    line,
                    sign,
                    relative_y_tenths: rel_y,
                });
            }
        }
        if !slice.open_right {
            tokens.push(MusicXmlPedalToken {
                tick: slice.end_tick,
                kind: slice.kind,
                pedal_type: "stop",
                line,
                sign,
                relative_y_tenths: rel_y,
            });
        }
    }
    tokens.sort_by_key(|t| (t.tick, t.kind, t.pedal_type));
    tokens
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_plan_checksum(slices: &[SystemPedalSlice], warnings: &[PedalLayoutWarning]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, &(slices.len() as u64).to_le_bytes());
    for slice in slices {
        hash = fnv1a_update(hash, slice.span_id.as_bytes());
        hash = fnv1a_update(hash, &[slice.kind.midi_cc_number()]);
        hash = fnv1a_update(hash, &(slice.system_index as u64).to_le_bytes());
        hash = fnv1a_update(hash, &slice.start_tick.to_le_bytes());
        hash = fnv1a_update(hash, &slice.end_tick.to_le_bytes());
        hash = fnv1a_update(hash, &slice.baseline_y_sp.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &(slice.segments.len() as u64).to_le_bytes());
        hash = fnv1a_update(hash, &(slice.glyphs.len() as u64).to_le_bytes());
    }
    hash = fnv1a_update(hash, &(warnings.len() as u64).to_le_bytes());
    hash
}

#[cfg(test)]
mod tests;
