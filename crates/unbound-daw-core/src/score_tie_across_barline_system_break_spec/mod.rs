use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum TieBreakError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptySystems,
    EmptyBars,
    DuplicateSystemId(u32),
    DuplicateBarIndex(u32),
    InvalidSystemGeometry {
        system_id: u32,
        detail: String,
    },
    OverlappingBarRange {
        first_system: u32,
        second_system: u32,
    },
    NonContiguousBarRange {
        prev_end: u32,
        next_start: u32,
    },
    InvalidBarGeometry {
        bar_index: u32,
        detail: String,
    },
    UnknownSystemForBar {
        bar_index: u32,
        system_id: u32,
    },
    BarOutsideSystemRange {
        bar_index: u32,
        system_id: u32,
    },
    EmptyTieChain {
        tie_id: u64,
    },
    InsufficientTieNotes {
        tie_id: u64,
        count: usize,
    },
    DuplicateTieId(u64),
    DuplicateNoteId(u64),
    InvalidPitchMidi(u8),
    PitchMismatch {
        tie_id: u64,
        expected: u8,
        actual: u8,
        note_id: u64,
    },
    StaffMismatch {
        tie_id: u64,
        expected: u32,
        actual: u32,
        note_id: u64,
    },
    VoiceMismatch {
        tie_id: u64,
        expected: u32,
        actual: u32,
        note_id: u64,
    },
    InvalidNoteDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    InvalidNoteCoordinate {
        note_id: u64,
        detail: String,
    },
    UnknownBar {
        note_id: u64,
        bar_index: u32,
    },
    NoteSystemMismatch {
        note_id: u64,
        expected_system: u32,
        actual_system: u32,
    },
    NonMonotonicNoteTick {
        tie_id: u64,
        prev_note: u64,
        next_note: u64,
    },
    NonMonotonicBarOrder {
        tie_id: u64,
        prev_bar: u32,
        next_bar: u32,
    },
    DiscontinuousTieTick {
        tie_id: u64,
        prev_end: u64,
        next_start: u64,
    },
    NonFiniteGeometry {
        context: &'static str,
    },
    ContinuityViolation {
        tie_id: u64,
        detail: String,
    },
}

impl fmt::Display for TieBreakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "延音线配置字段“{field}”无效：{detail}")
            }
            Self::EmptySystems => write!(f, "谱表系统布局不能为空"),
            Self::EmptyBars => write!(f, "小节几何布局不能为空"),
            Self::DuplicateSystemId(id) => write!(f, "谱表系统编号重复：{id}"),
            Self::DuplicateBarIndex(idx) => write!(f, "小节编号重复：{idx}"),
            Self::InvalidSystemGeometry { system_id, detail } => {
                write!(f, "谱表系统 {system_id} 几何参数无效：{detail}")
            }
            Self::OverlappingBarRange {
                first_system,
                second_system,
            } => {
                write!(
                    f,
                    "谱表系统 {first_system} 与 {second_system} 的小节范围存在重叠"
                )
            }
            Self::NonContiguousBarRange {
                prev_end,
                next_start,
            } => {
                write!(
                    f,
                    "谱表系统小节范围不连续：前一系统止于 {prev_end}，下一系统始于 {next_start}"
                )
            }
            Self::InvalidBarGeometry { bar_index, detail } => {
                write!(f, "小节 {bar_index} 几何参数无效：{detail}")
            }
            Self::UnknownSystemForBar {
                bar_index,
                system_id,
            } => {
                write!(f, "小节 {bar_index} 引用的谱表系统 {system_id} 不存在")
            }
            Self::BarOutsideSystemRange {
                bar_index,
                system_id,
            } => {
                write!(
                    f,
                    "小节 {bar_index} 超出谱表系统 {system_id} 声明的小节范围"
                )
            }
            Self::EmptyTieChain { tie_id } => write!(f, "延音线链 {tie_id} 不包含任何音符"),
            Self::InsufficientTieNotes { tie_id, count } => {
                write!(f, "延音线链 {tie_id} 至少需要 2 个音符，当前为 {count} 个")
            }
            Self::DuplicateTieId(id) => write!(f, "延音线编号重复：{id}"),
            Self::DuplicateNoteId(id) => write!(f, "音符编号重复：{id}"),
            Self::InvalidPitchMidi(pitch) => {
                write!(f, "MIDI 音高 {pitch} 超出有效范围 0..=127")
            }
            Self::PitchMismatch {
                tie_id,
                expected,
                actual,
                note_id,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 音高不一致：期望 {expected}，音符 {note_id} 为 {actual}"
                )
            }
            Self::StaffMismatch {
                tie_id,
                expected,
                actual,
                note_id,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 谱表不一致：期望 {expected}，音符 {note_id} 为 {actual}"
                )
            }
            Self::VoiceMismatch {
                tie_id,
                expected,
                actual,
                note_id,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 声部不一致：期望 {expected}，音符 {note_id} 为 {actual}"
                )
            }
            Self::InvalidNoteDuration {
                note_id,
                duration_ticks,
            } => {
                write!(f, "音符 {note_id} 时值无效：{duration_ticks}")
            }
            Self::InvalidNoteCoordinate { note_id, detail } => {
                write!(f, "音符 {note_id} 坐标无效：{detail}")
            }
            Self::UnknownBar { note_id, bar_index } => {
                write!(f, "音符 {note_id} 所在小节 {bar_index} 未在布局中定义")
            }
            Self::NoteSystemMismatch {
                note_id,
                expected_system,
                actual_system,
            } => {
                write!(
                    f,
                    "音符 {note_id} 所属谱表系统不一致：小节映射为 {expected_system}，音符声明为 {actual_system}"
                )
            }
            Self::NonMonotonicNoteTick {
                tie_id,
                prev_note,
                next_note,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 时间顺序无效：音符 {prev_note} 之后出现更早的音符 {next_note}"
                )
            }
            Self::NonMonotonicBarOrder {
                tie_id,
                prev_bar,
                next_bar,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 小节顺序倒置：{prev_bar} 之后出现 {next_bar}"
                )
            }
            Self::DiscontinuousTieTick {
                tie_id,
                prev_end,
                next_start,
            } => {
                write!(
                    f,
                    "延音线链 {tie_id} 存在时间断口或重叠：前一音符结束于 {prev_end}，后一音符开始于 {next_start}"
                )
            }
            Self::NonFiniteGeometry { context } => {
                write!(f, "几何计算出现非有限浮点数值：{context}")
            }
            Self::ContinuityViolation { tie_id, detail } => {
                write!(f, "延音线链 {tie_id} 分段连续性校验失败：{detail}")
            }
        }
    }
}

impl Error for TieBreakError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieDirection {
    Up,
    Down,
    Auto,
}

impl TieDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Up => -1.0,
            Self::Down => 1.0,
            Self::Auto => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieSpanKind {
    IntraBar,
    AcrossBarline,
    AcrossSystemBreak,
    AcrossPageBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieSegmentRole {
    Complete,
    OutgoingStart,
    ContinuationMiddle,
    IncomingEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TieEndpointAnchor {
    NoteheadEdge,
    BarlineEdge,
    SystemRightMargin,
    SystemLeftMargin,
    ClefKeyTimeGutter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarRange {
    pub start_bar: u32,
    pub end_bar: u32,
}

impl BarRange {
    pub fn new(start_bar: u32, end_bar: u32) -> Result<Self, TieBreakError> {
        if start_bar > end_bar {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: 0,
                detail: String::from("起始小节编号大于结束小节编号"),
            });
        }
        Ok(Self { start_bar, end_bar })
    }

    pub fn contains(self, bar_index: u32) -> bool {
        bar_index >= self.start_bar && bar_index <= self.end_bar
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemGeometry {
    pub system_id: u32,
    pub page_index: u32,
    pub bar_range: BarRange,
    pub left_margin_x: f64,
    pub content_start_x: f64,
    pub right_margin_x: f64,
    pub baseline_y: f64,
    pub staff_spacing: f64,
}

impl SystemGeometry {
    pub fn validate(&self) -> Result<(), TieBreakError> {
        if self.bar_range.start_bar > self.bar_range.end_bar {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: self.system_id,
                detail: String::from("起始小节不能大于结束小节"),
            });
        }
        if !self.left_margin_x.is_finite()
            || !self.content_start_x.is_finite()
            || !self.right_margin_x.is_finite()
            || !self.baseline_y.is_finite()
            || !self.staff_spacing.is_finite()
        {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: self.system_id,
                detail: String::from("包含非有限坐标或谱线间距"),
            });
        }
        if self.staff_spacing <= 0.0 {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: self.system_id,
                detail: String::from("谱线间距必须大于 0"),
            });
        }
        if self.content_start_x < self.left_margin_x {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: self.system_id,
                detail: String::from("内容起始横坐标不能小于左边界"),
            });
        }
        if self.right_margin_x <= self.content_start_x {
            return Err(TieBreakError::InvalidSystemGeometry {
                system_id: self.system_id,
                detail: String::from("右边界必须大于内容起始横坐标"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarGeometry {
    pub bar_index: u32,
    pub system_id: u32,
    pub left_x: f64,
    pub right_x: f64,
    pub has_trailing_barline: bool,
    pub barline_clearance: f64,
}

impl BarGeometry {
    pub fn validate(&self) -> Result<(), TieBreakError> {
        if !self.left_x.is_finite()
            || !self.right_x.is_finite()
            || !self.barline_clearance.is_finite()
        {
            return Err(TieBreakError::InvalidBarGeometry {
                bar_index: self.bar_index,
                detail: String::from("包含非有限坐标或小节线避让量"),
            });
        }
        if self.right_x <= self.left_x {
            return Err(TieBreakError::InvalidBarGeometry {
                bar_index: self.bar_index,
                detail: String::from("小节右边界必须大于左边界"),
            });
        }
        if self.barline_clearance < 0.0 {
            return Err(TieBreakError::InvalidBarGeometry {
                bar_index: self.bar_index,
                detail: String::from("小节线避让量不能为负数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreLayout {
    pub systems: BTreeMap<u32, SystemGeometry>,
    pub bars: BTreeMap<u32, BarGeometry>,
}

impl ScoreLayout {
    pub fn new(
        system_list: Vec<SystemGeometry>,
        bar_list: Vec<BarGeometry>,
    ) -> Result<Self, TieBreakError> {
        if system_list.is_empty() {
            return Err(TieBreakError::EmptySystems);
        }
        if bar_list.is_empty() {
            return Err(TieBreakError::EmptyBars);
        }

        let mut systems = BTreeMap::new();
        let mut sorted_ranges: Vec<(u32, u32, u32)> = Vec::with_capacity(system_list.len());
        for sys in system_list {
            sys.validate()?;
            if systems.contains_key(&sys.system_id) {
                return Err(TieBreakError::DuplicateSystemId(sys.system_id));
            }
            sorted_ranges.push((
                sys.bar_range.start_bar,
                sys.bar_range.end_bar,
                sys.system_id,
            ));
            systems.insert(sys.system_id, sys);
        }

        sorted_ranges.sort_by_key(|item| (item.0, item.1, item.2));
        for pair in sorted_ranges.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            if next.0 <= prev.1 {
                return Err(TieBreakError::OverlappingBarRange {
                    first_system: prev.2,
                    second_system: next.2,
                });
            }
            if next.0 != prev.1.saturating_add(1) {
                return Err(TieBreakError::NonContiguousBarRange {
                    prev_end: prev.1,
                    next_start: next.0,
                });
            }
        }

        let mut bars = BTreeMap::new();
        for bar in bar_list {
            bar.validate()?;
            if bars.contains_key(&bar.bar_index) {
                return Err(TieBreakError::DuplicateBarIndex(bar.bar_index));
            }
            let Some(sys) = systems.get(&bar.system_id) else {
                return Err(TieBreakError::UnknownSystemForBar {
                    bar_index: bar.bar_index,
                    system_id: bar.system_id,
                });
            };
            if !sys.bar_range.contains(bar.bar_index) {
                return Err(TieBreakError::BarOutsideSystemRange {
                    bar_index: bar.bar_index,
                    system_id: bar.system_id,
                });
            }
            bars.insert(bar.bar_index, bar);
        }

        Ok(Self { systems, bars })
    }

    pub fn systems_ordered_between(
        &self,
        start_system: u32,
        end_system: u32,
    ) -> Vec<&SystemGeometry> {
        let mut all: Vec<&SystemGeometry> = self.systems.values().collect();
        all.sort_by_key(|s| (s.page_index, s.bar_range.start_bar, s.system_id));
        let start_pos = all.iter().position(|s| s.system_id == start_system);
        let end_pos = all.iter().position(|s| s.system_id == end_system);
        match (start_pos, end_pos) {
            (Some(i), Some(j)) if i <= j => all[i..=j].to_vec(),
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TiedNoteNode {
    pub note_id: u64,
    pub staff_id: u32,
    pub voice_id: u32,
    pub pitch_midi: u8,
    pub bar_index: u32,
    pub system_id: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub head_x: f64,
    pub head_y: f64,
    pub stem_direction: StemDirection,
    pub has_accidental: bool,
    pub has_dot: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieChain {
    pub tie_id: u64,
    pub staff_id: u32,
    pub voice_id: u32,
    pub pitch_midi: u8,
    pub preferred_direction: TieDirection,
    pub notes: Vec<TiedNoteNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieArcConfig {
    pub notehead_x_gap: f64,
    pub notehead_y_offset: f64,
    pub dot_clearance_x: f64,
    pub accidental_clearance_x: f64,
    pub barline_clearance_x: f64,
    pub outgoing_overhang: f64,
    pub incoming_overhang: f64,
    pub min_stub_length: f64,
    pub base_arc_height: f64,
    pub arc_height_ratio: f64,
    pub max_arc_height: f64,
    pub control_x_ratio: f64,
    pub thickness_mid: f64,
    pub thickness_tip: f64,
}

impl Default for TieArcConfig {
    fn default() -> Self {
        Self {
            notehead_x_gap: 0.45,
            notehead_y_offset: 0.65,
            dot_clearance_x: 0.75,
            accidental_clearance_x: 0.90,
            barline_clearance_x: 0.35,
            outgoing_overhang: 0.55,
            incoming_overhang: 0.45,
            min_stub_length: 1.80,
            base_arc_height: 0.90,
            arc_height_ratio: 0.08,
            max_arc_height: 2.60,
            control_x_ratio: 0.25,
            thickness_mid: 0.22,
            thickness_tip: 0.06,
        }
    }
}

impl TieArcConfig {
    pub fn validate(&self) -> Result<(), TieBreakError> {
        let checks: [(&'static str, f64, bool); 14] = [
            ("notehead_x_gap", self.notehead_x_gap, false),
            ("notehead_y_offset", self.notehead_y_offset, false),
            ("dot_clearance_x", self.dot_clearance_x, false),
            ("accidental_clearance_x", self.accidental_clearance_x, false),
            ("barline_clearance_x", self.barline_clearance_x, false),
            ("outgoing_overhang", self.outgoing_overhang, false),
            ("incoming_overhang", self.incoming_overhang, false),
            ("min_stub_length", self.min_stub_length, true),
            ("base_arc_height", self.base_arc_height, true),
            ("arc_height_ratio", self.arc_height_ratio, false),
            ("max_arc_height", self.max_arc_height, true),
            ("control_x_ratio", self.control_x_ratio, true),
            ("thickness_mid", self.thickness_mid, true),
            ("thickness_tip", self.thickness_tip, true),
        ];
        for (field, value, strictly_positive) in checks {
            if !value.is_finite() {
                return Err(TieBreakError::InvalidConfig {
                    field,
                    detail: String::from("必须为有限浮点数"),
                });
            }
            if strictly_positive && value <= 0.0 {
                return Err(TieBreakError::InvalidConfig {
                    field,
                    detail: String::from("必须大于 0"),
                });
            }
            if !strictly_positive && value < 0.0 {
                return Err(TieBreakError::InvalidConfig {
                    field,
                    detail: String::from("不能为负数"),
                });
            }
        }
        if self.max_arc_height < self.base_arc_height {
            return Err(TieBreakError::InvalidConfig {
                field: "max_arc_height",
                detail: String::from("最大弧高不能小于基础弧高"),
            });
        }
        if self.control_x_ratio >= 0.5 {
            return Err(TieBreakError::InvalidConfig {
                field: "control_x_ratio",
                detail: String::from("控制点横向比例必须小于 0.5"),
            });
        }
        if self.thickness_mid < self.thickness_tip {
            return Err(TieBreakError::InvalidConfig {
                field: "thickness_mid",
                detail: String::from("弧中厚度不能小于端点厚度"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcBoundingBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierArc {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
    pub outer_p1: Point2D,
    pub outer_p2: Point2D,
    pub inner_p1: Point2D,
    pub inner_p2: Point2D,
    pub thickness_mid: f64,
    pub thickness_tip: f64,
}

impl CubicBezierArc {
    pub fn evaluate(&self, t: f64) -> Point2D {
        let clamped = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped;
        let b0 = u * u * u;
        let b1 = 3.0 * u * u * clamped;
        let b2 = 3.0 * u * clamped * clamped;
        let b3 = clamped * clamped * clamped;
        Point2D {
            x: b0 * self.p0.x + b1 * self.p1.x + b2 * self.p2.x + b3 * self.p3.x,
            y: b0 * self.p0.y + b1 * self.p1.y + b2 * self.p2.y + b3 * self.p3.y,
        }
    }

    pub fn arc_span_x(&self) -> f64 {
        (self.p3.x - self.p0.x).abs()
    }

    pub fn peak_offset_y(&self) -> f64 {
        let mid = self.evaluate(0.5);
        let chord_mid_y = (self.p0.y + self.p3.y) * 0.5;
        mid.y - chord_mid_y
    }

    pub fn is_finite(&self) -> bool {
        self.p0.is_finite()
            && self.p1.is_finite()
            && self.p2.is_finite()
            && self.p3.is_finite()
            && self.outer_p1.is_finite()
            && self.outer_p2.is_finite()
            && self.inner_p1.is_finite()
            && self.inner_p2.is_finite()
            && self.thickness_mid.is_finite()
            && self.thickness_tip.is_finite()
    }

    pub fn bounding_box(&self) -> ArcBoundingBox {
        let points = [
            self.p0,
            self.p1,
            self.p2,
            self.p3,
            self.outer_p1,
            self.outer_p2,
            self.inner_p1,
            self.inner_p2,
        ];
        let mut min_x = points[0].x;
        let mut min_y = points[0].y;
        let mut max_x = points[0].x;
        let mut max_y = points[0].y;
        for pt in points.iter().skip(1) {
            if pt.x < min_x {
                min_x = pt.x;
            }
            if pt.y < min_y {
                min_y = pt.y;
            }
            if pt.x > max_x {
                max_x = pt.x;
            }
            if pt.y > max_y {
                max_y = pt.y;
            }
        }
        ArcBoundingBox {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieSegmentPlan {
    pub tie_id: u64,
    pub segment_index: usize,
    pub total_segments: usize,
    pub staff_id: u32,
    pub voice_id: u32,
    pub pitch_midi: u8,
    pub system_id: u32,
    pub page_index: u32,
    pub role: TieSegmentRole,
    pub span_kind: TieSpanKind,
    pub direction: TieDirection,
    pub start_anchor: TieEndpointAnchor,
    pub end_anchor: TieEndpointAnchor,
    pub source_note_id: u64,
    pub target_note_id: u64,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub arc: CubicBezierArc,
    pub clipped_at_break: bool,
    pub stub_extended: bool,
    pub accidental_clearance_applied: bool,
    pub dot_clearance_applied: bool,
    pub barline_clearance_applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieBreakPlanReport {
    pub tie_id: u64,
    pub resolved_direction: TieDirection,
    pub segments: Vec<TieSegmentPlan>,
    pub total_bars_spanned: u32,
    pub intra_bar_count: usize,
    pub across_barline_count: usize,
    pub system_break_count: usize,
    pub page_break_count: usize,
    pub stub_extension_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TieBatchSummary {
    pub total_ties: usize,
    pub total_segments: usize,
    pub complete_segments: usize,
    pub outgoing_segments: usize,
    pub continuation_segments: usize,
    pub incoming_segments: usize,
    pub system_breaks: usize,
    pub page_breaks: usize,
    pub by_system: BTreeMap<u32, usize>,
    pub by_staff: BTreeMap<u32, usize>,
}

pub fn resolve_tie_direction(preferred: TieDirection, notes: &[TiedNoteNode]) -> TieDirection {
    match preferred {
        TieDirection::Up => TieDirection::Up,
        TieDirection::Down => TieDirection::Down,
        TieDirection::Auto => {
            let mut up_stems = 0usize;
            let mut down_stems = 0usize;
            for note in notes {
                match note.stem_direction {
                    StemDirection::Up => up_stems += 1,
                    StemDirection::Down => down_stems += 1,
                    StemDirection::None => {}
                }
            }
            if up_stems > 0 && down_stems == 0 {
                TieDirection::Down
            } else if down_stems > 0 && up_stems == 0 {
                TieDirection::Up
            } else if up_stems > down_stems {
                TieDirection::Down
            } else if down_stems > up_stems {
                TieDirection::Up
            } else {
                TieDirection::Up
            }
        }
    }
}

pub fn classify_span_kind(
    start_note: &TiedNoteNode,
    end_note: &TiedNoteNode,
    layout: &ScoreLayout,
) -> Result<TieSpanKind, TieBreakError> {
    let start_sys =
        layout
            .systems
            .get(&start_note.system_id)
            .ok_or(TieBreakError::UnknownSystemForBar {
                bar_index: start_note.bar_index,
                system_id: start_note.system_id,
            })?;
    let end_sys =
        layout
            .systems
            .get(&end_note.system_id)
            .ok_or(TieBreakError::UnknownSystemForBar {
                bar_index: end_note.bar_index,
                system_id: end_note.system_id,
            })?;
    if start_sys.page_index != end_sys.page_index {
        Ok(TieSpanKind::AcrossPageBreak)
    } else if start_note.system_id != end_note.system_id {
        Ok(TieSpanKind::AcrossSystemBreak)
    } else if start_note.bar_index != end_note.bar_index {
        Ok(TieSpanKind::AcrossBarline)
    } else {
        Ok(TieSpanKind::IntraBar)
    }
}

pub fn build_cubic_tie_arc(
    start: Point2D,
    end: Point2D,
    direction: TieDirection,
    config: &TieArcConfig,
) -> Result<CubicBezierArc, TieBreakError> {
    config.validate()?;
    if !start.is_finite() || !end.is_finite() {
        return Err(TieBreakError::NonFiniteGeometry {
            context: "弧线端点坐标",
        });
    }
    let span = (end.x - start.x).abs();
    let raw_height = config.base_arc_height + span * config.arc_height_ratio;
    let height = raw_height.min(config.max_arc_height);
    let sign = direction.sign();
    let dx = (end.x - start.x) * config.control_x_ratio;

    let p1 = Point2D {
        x: start.x + dx,
        y: start.y + sign * height,
    };
    let p2 = Point2D {
        x: end.x - dx,
        y: end.y + sign * height,
    };
    let half_mid = config.thickness_mid * 0.5;
    let outer_p1 = Point2D {
        x: p1.x,
        y: p1.y + sign * half_mid,
    };
    let outer_p2 = Point2D {
        x: p2.x,
        y: p2.y + sign * half_mid,
    };
    let inner_p1 = Point2D {
        x: p1.x,
        y: p1.y - sign * half_mid,
    };
    let inner_p2 = Point2D {
        x: p2.x,
        y: p2.y - sign * half_mid,
    };

    let arc = CubicBezierArc {
        p0: start,
        p1,
        p2,
        p3: end,
        outer_p1,
        outer_p2,
        inner_p1,
        inner_p2,
        thickness_mid: config.thickness_mid,
        thickness_tip: config.thickness_tip,
    };
    if !arc.is_finite() {
        return Err(TieBreakError::NonFiniteGeometry {
            context: "三次贝塞尔弧线控制点",
        });
    }
    Ok(arc)
}

fn validate_tie_chain(chain: &TieChain, layout: &ScoreLayout) -> Result<(), TieBreakError> {
    if chain.pitch_midi > 127 {
        return Err(TieBreakError::InvalidPitchMidi(chain.pitch_midi));
    }
    if chain.notes.is_empty() {
        return Err(TieBreakError::EmptyTieChain {
            tie_id: chain.tie_id,
        });
    }
    if chain.notes.len() < 2 {
        return Err(TieBreakError::InsufficientTieNotes {
            tie_id: chain.tie_id,
            count: chain.notes.len(),
        });
    }

    let mut seen_notes = BTreeSet::new();
    for (idx, note) in chain.notes.iter().enumerate() {
        if !seen_notes.insert(note.note_id) {
            return Err(TieBreakError::DuplicateNoteId(note.note_id));
        }
        if note.pitch_midi > 127 {
            return Err(TieBreakError::InvalidPitchMidi(note.pitch_midi));
        }
        if note.pitch_midi != chain.pitch_midi {
            return Err(TieBreakError::PitchMismatch {
                tie_id: chain.tie_id,
                expected: chain.pitch_midi,
                actual: note.pitch_midi,
                note_id: note.note_id,
            });
        }
        if note.staff_id != chain.staff_id {
            return Err(TieBreakError::StaffMismatch {
                tie_id: chain.tie_id,
                expected: chain.staff_id,
                actual: note.staff_id,
                note_id: note.note_id,
            });
        }
        if note.voice_id != chain.voice_id {
            return Err(TieBreakError::VoiceMismatch {
                tie_id: chain.tie_id,
                expected: chain.voice_id,
                actual: note.voice_id,
                note_id: note.note_id,
            });
        }
        if note.duration_ticks == 0 {
            return Err(TieBreakError::InvalidNoteDuration {
                note_id: note.note_id,
                duration_ticks: note.duration_ticks,
            });
        }
        if !note.head_x.is_finite() || !note.head_y.is_finite() {
            return Err(TieBreakError::InvalidNoteCoordinate {
                note_id: note.note_id,
                detail: String::from("音符头坐标必须为有限浮点数"),
            });
        }
        let Some(bar_geo) = layout.bars.get(&note.bar_index) else {
            return Err(TieBreakError::UnknownBar {
                note_id: note.note_id,
                bar_index: note.bar_index,
            });
        };
        if bar_geo.system_id != note.system_id {
            return Err(TieBreakError::NoteSystemMismatch {
                note_id: note.note_id,
                expected_system: bar_geo.system_id,
                actual_system: note.system_id,
            });
        }

        if idx > 0 {
            let prev = &chain.notes[idx - 1];
            if note.start_tick < prev.start_tick {
                return Err(TieBreakError::NonMonotonicNoteTick {
                    tie_id: chain.tie_id,
                    prev_note: prev.note_id,
                    next_note: note.note_id,
                });
            }
            if note.bar_index < prev.bar_index {
                return Err(TieBreakError::NonMonotonicBarOrder {
                    tie_id: chain.tie_id,
                    prev_bar: prev.bar_index,
                    next_bar: note.bar_index,
                });
            }
            let prev_end = prev.start_tick.saturating_add(prev.duration_ticks);
            if prev_end != note.start_tick {
                return Err(TieBreakError::DiscontinuousTieTick {
                    tie_id: chain.tie_id,
                    prev_end,
                    next_start: note.start_tick,
                });
            }
        }
    }
    Ok(())
}

fn note_start_point(
    note: &TiedNoteNode,
    direction: TieDirection,
    config: &TieArcConfig,
) -> (Point2D, bool) {
    let sign = direction.sign();
    let dot_applied = note.has_dot;
    let extra_x = if dot_applied {
        config.dot_clearance_x
    } else {
        0.0
    };
    let pt = Point2D {
        x: note.head_x + config.notehead_x_gap + extra_x,
        y: note.head_y + sign * config.notehead_y_offset,
    };
    (pt, dot_applied)
}

fn note_end_point(
    note: &TiedNoteNode,
    direction: TieDirection,
    config: &TieArcConfig,
) -> (Point2D, bool) {
    let sign = direction.sign();
    let acc_applied = note.has_accidental;
    let extra_x = if acc_applied {
        config.accidental_clearance_x
    } else {
        0.0
    };
    let pt = Point2D {
        x: note.head_x - config.notehead_x_gap - extra_x,
        y: note.head_y + sign * config.notehead_y_offset,
    };
    (pt, acc_applied)
}

pub fn plan_tie_chain(
    chain: &TieChain,
    layout: &ScoreLayout,
    config: &TieArcConfig,
) -> Result<TieBreakPlanReport, TieBreakError> {
    config.validate()?;
    validate_tie_chain(chain, layout)?;

    let direction = resolve_tie_direction(chain.preferred_direction, &chain.notes);
    let mut segments = Vec::new();
    let mut intra_bar_count = 0usize;
    let mut across_barline_count = 0usize;
    let mut system_break_count = 0usize;
    let mut page_break_count = 0usize;
    let mut stub_extension_count = 0usize;

    for pair in chain.notes.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        let span_kind = classify_span_kind(a, b, layout)?;

        match span_kind {
            TieSpanKind::IntraBar | TieSpanKind::AcrossBarline => {
                let (start_pt, dot_applied) = note_start_point(a, direction, config);
                let (mut end_pt, acc_applied) = note_end_point(b, direction, config);
                let barline_applied = span_kind == TieSpanKind::AcrossBarline;
                if barline_applied {
                    let bar_a_geo = layout.bars.get(&a.bar_index);
                    let extra_clearance = bar_a_geo.map_or(config.barline_clearance_x, |g| {
                        g.barline_clearance.max(config.barline_clearance_x)
                    });
                    if end_pt.x - start_pt.x > extra_clearance + config.min_stub_length {
                        end_pt.x -= extra_clearance * 0.25;
                    }
                    across_barline_count += 1;
                } else {
                    intra_bar_count += 1;
                }
                let arc = build_cubic_tie_arc(start_pt, end_pt, direction, config)?;
                segments.push(TieSegmentPlan {
                    tie_id: chain.tie_id,
                    segment_index: 0,
                    total_segments: 0,
                    staff_id: chain.staff_id,
                    voice_id: chain.voice_id,
                    pitch_midi: chain.pitch_midi,
                    system_id: a.system_id,
                    page_index: layout.systems[&a.system_id].page_index,
                    role: TieSegmentRole::Complete,
                    span_kind,
                    direction,
                    start_anchor: TieEndpointAnchor::NoteheadEdge,
                    end_anchor: TieEndpointAnchor::NoteheadEdge,
                    source_note_id: a.note_id,
                    target_note_id: b.note_id,
                    start_bar: a.bar_index,
                    end_bar: b.bar_index,
                    start_point: start_pt,
                    end_point: end_pt,
                    arc,
                    clipped_at_break: false,
                    stub_extended: false,
                    accidental_clearance_applied: acc_applied,
                    dot_clearance_applied: dot_applied,
                    barline_clearance_applied: barline_applied,
                });
            }
            TieSpanKind::AcrossSystemBreak | TieSpanKind::AcrossPageBreak => {
                if span_kind == TieSpanKind::AcrossPageBreak {
                    page_break_count += 1;
                } else {
                    system_break_count += 1;
                }
                let ordered_systems = layout.systems_ordered_between(a.system_id, b.system_id);
                if ordered_systems.len() < 2 {
                    return Err(TieBreakError::ContinuityViolation {
                        tie_id: chain.tie_id,
                        detail: String::from("跨谱表系统延音线无法解析有序系统序列"),
                    });
                }

                let first_sys = ordered_systems[0];
                let (mut out_start, dot_applied) = note_start_point(a, direction, config);
                let out_end = Point2D {
                    x: first_sys.right_margin_x + config.outgoing_overhang,
                    y: out_start.y,
                };
                let mut out_stub_extended = false;
                if out_end.x - out_start.x < config.min_stub_length {
                    out_start.x = out_end.x - config.min_stub_length;
                    out_stub_extended = true;
                    stub_extension_count += 1;
                }
                let out_arc = build_cubic_tie_arc(out_start, out_end, direction, config)?;
                segments.push(TieSegmentPlan {
                    tie_id: chain.tie_id,
                    segment_index: 0,
                    total_segments: 0,
                    staff_id: chain.staff_id,
                    voice_id: chain.voice_id,
                    pitch_midi: chain.pitch_midi,
                    system_id: first_sys.system_id,
                    page_index: first_sys.page_index,
                    role: TieSegmentRole::OutgoingStart,
                    span_kind,
                    direction,
                    start_anchor: TieEndpointAnchor::NoteheadEdge,
                    end_anchor: TieEndpointAnchor::SystemRightMargin,
                    source_note_id: a.note_id,
                    target_note_id: b.note_id,
                    start_bar: a.bar_index,
                    end_bar: first_sys.bar_range.end_bar,
                    start_point: out_start,
                    end_point: out_end,
                    arc: out_arc,
                    clipped_at_break: true,
                    stub_extended: out_stub_extended,
                    accidental_clearance_applied: false,
                    dot_clearance_applied: dot_applied,
                    barline_clearance_applied: false,
                });

                for mid_sys in ordered_systems
                    .iter()
                    .skip(1)
                    .take(ordered_systems.len() - 2)
                {
                    let mid_y = mid_sys.baseline_y + direction.sign() * config.notehead_y_offset;
                    let mid_start = Point2D {
                        x: mid_sys.content_start_x - config.incoming_overhang,
                        y: mid_y,
                    };
                    let mid_end = Point2D {
                        x: mid_sys.right_margin_x + config.outgoing_overhang,
                        y: mid_y,
                    };
                    let mid_arc = build_cubic_tie_arc(mid_start, mid_end, direction, config)?;
                    segments.push(TieSegmentPlan {
                        tie_id: chain.tie_id,
                        segment_index: 0,
                        total_segments: 0,
                        staff_id: chain.staff_id,
                        voice_id: chain.voice_id,
                        pitch_midi: chain.pitch_midi,
                        system_id: mid_sys.system_id,
                        page_index: mid_sys.page_index,
                        role: TieSegmentRole::ContinuationMiddle,
                        span_kind,
                        direction,
                        start_anchor: TieEndpointAnchor::ClefKeyTimeGutter,
                        end_anchor: TieEndpointAnchor::SystemRightMargin,
                        source_note_id: a.note_id,
                        target_note_id: b.note_id,
                        start_bar: mid_sys.bar_range.start_bar,
                        end_bar: mid_sys.bar_range.end_bar,
                        start_point: mid_start,
                        end_point: mid_end,
                        arc: mid_arc,
                        clipped_at_break: true,
                        stub_extended: false,
                        accidental_clearance_applied: false,
                        dot_clearance_applied: false,
                        barline_clearance_applied: false,
                    });
                }

                let last_sys = ordered_systems[ordered_systems.len() - 1];
                let (mut in_end, acc_applied) = note_end_point(b, direction, config);
                let in_start = Point2D {
                    x: last_sys.content_start_x - config.incoming_overhang,
                    y: in_end.y,
                };
                let mut in_stub_extended = false;
                if in_end.x - in_start.x < config.min_stub_length {
                    in_end.x = in_start.x + config.min_stub_length;
                    in_stub_extended = true;
                    stub_extension_count += 1;
                }
                let in_arc = build_cubic_tie_arc(in_start, in_end, direction, config)?;
                segments.push(TieSegmentPlan {
                    tie_id: chain.tie_id,
                    segment_index: 0,
                    total_segments: 0,
                    staff_id: chain.staff_id,
                    voice_id: chain.voice_id,
                    pitch_midi: chain.pitch_midi,
                    system_id: last_sys.system_id,
                    page_index: last_sys.page_index,
                    role: TieSegmentRole::IncomingEnd,
                    span_kind,
                    direction,
                    start_anchor: TieEndpointAnchor::ClefKeyTimeGutter,
                    end_anchor: TieEndpointAnchor::NoteheadEdge,
                    source_note_id: a.note_id,
                    target_note_id: b.note_id,
                    start_bar: last_sys.bar_range.start_bar,
                    end_bar: b.bar_index,
                    start_point: in_start,
                    end_point: in_end,
                    arc: in_arc,
                    clipped_at_break: true,
                    stub_extended: in_stub_extended,
                    accidental_clearance_applied: acc_applied,
                    dot_clearance_applied: false,
                    barline_clearance_applied: false,
                });
            }
        }
    }

    let total_segments = segments.len();
    for (idx, seg) in segments.iter_mut().enumerate() {
        seg.segment_index = idx;
        seg.total_segments = total_segments;
    }

    let first_bar = chain.notes[0].bar_index;
    let last_bar = chain.notes[chain.notes.len() - 1].bar_index;
    let total_bars_spanned = last_bar.saturating_sub(first_bar).saturating_add(1);

    let report = TieBreakPlanReport {
        tie_id: chain.tie_id,
        resolved_direction: direction,
        segments,
        total_bars_spanned,
        intra_bar_count,
        across_barline_count,
        system_break_count,
        page_break_count,
        stub_extension_count,
    };
    verify_segment_continuity(&report, layout)?;
    Ok(report)
}

pub fn verify_segment_continuity(
    report: &TieBreakPlanReport,
    layout: &ScoreLayout,
) -> Result<(), TieBreakError> {
    if report.segments.is_empty() {
        return Err(TieBreakError::ContinuityViolation {
            tie_id: report.tie_id,
            detail: String::from("规划结果不包含任何延音线分段"),
        });
    }
    let total = report.segments.len();
    for (idx, seg) in report.segments.iter().enumerate() {
        if seg.segment_index != idx || seg.total_segments != total {
            return Err(TieBreakError::ContinuityViolation {
                tie_id: report.tie_id,
                detail: String::from("分段索引或总数与实际序列不一致"),
            });
        }
        if !seg.arc.is_finite() {
            return Err(TieBreakError::NonFiniteGeometry {
                context: "分段弧线",
            });
        }
        if !layout.systems.contains_key(&seg.system_id) {
            return Err(TieBreakError::ContinuityViolation {
                tie_id: report.tie_id,
                detail: String::from("分段引用了不存在的谱表系统"),
            });
        }
        if seg.direction != report.resolved_direction {
            return Err(TieBreakError::ContinuityViolation {
                tie_id: report.tie_id,
                detail: String::from("分段弧线方向与延音线解析方向不一致"),
            });
        }
        if seg.role == TieSegmentRole::OutgoingStart && idx + 1 >= total {
            return Err(TieBreakError::ContinuityViolation {
                tie_id: report.tie_id,
                detail: String::from("出向分段缺少对应的续接或入向分段"),
            });
        }
        if seg.role == TieSegmentRole::OutgoingStart {
            let next = &report.segments[idx + 1];
            if !matches!(
                next.role,
                TieSegmentRole::ContinuationMiddle | TieSegmentRole::IncomingEnd
            ) {
                return Err(TieBreakError::ContinuityViolation {
                    tie_id: report.tie_id,
                    detail: String::from("出向分段后必须紧跟续接或入向分段"),
                });
            }
        }
    }
    Ok(())
}

pub fn plan_tie_batch(
    chains: &[TieChain],
    layout: &ScoreLayout,
    config: &TieArcConfig,
) -> Result<(Vec<TieBreakPlanReport>, TieBatchSummary), TieBreakError> {
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut sorted_chains: Vec<&TieChain> = Vec::with_capacity(chains.len());
    for chain in chains {
        if !seen_ids.insert(chain.tie_id) {
            return Err(TieBreakError::DuplicateTieId(chain.tie_id));
        }
        sorted_chains.push(chain);
    }
    sorted_chains.sort_by_key(|c| c.tie_id);

    let mut reports = Vec::with_capacity(sorted_chains.len());
    let mut total_segments = 0usize;
    let mut complete_segments = 0usize;
    let mut outgoing_segments = 0usize;
    let mut continuation_segments = 0usize;
    let mut incoming_segments = 0usize;
    let mut system_breaks = 0usize;
    let mut page_breaks = 0usize;
    let mut by_system: BTreeMap<u32, usize> = BTreeMap::new();
    let mut by_staff: BTreeMap<u32, usize> = BTreeMap::new();

    for chain in sorted_chains {
        let report = plan_tie_chain(chain, layout, config)?;
        system_breaks += report.system_break_count;
        page_breaks += report.page_break_count;
        for seg in &report.segments {
            total_segments += 1;
            match seg.role {
                TieSegmentRole::Complete => complete_segments += 1,
                TieSegmentRole::OutgoingStart => outgoing_segments += 1,
                TieSegmentRole::ContinuationMiddle => continuation_segments += 1,
                TieSegmentRole::IncomingEnd => incoming_segments += 1,
            }
            *by_system.entry(seg.system_id).or_insert(0) += 1;
            *by_staff.entry(seg.staff_id).or_insert(0) += 1;
        }
        reports.push(report);
    }

    let summary = TieBatchSummary {
        total_ties: reports.len(),
        total_segments,
        complete_segments,
        outgoing_segments,
        continuation_segments,
        incoming_segments,
        system_breaks,
        page_breaks,
        by_system,
        by_staff,
    };
    Ok((reports, summary))
}

#[cfg(test)]
mod tests;
