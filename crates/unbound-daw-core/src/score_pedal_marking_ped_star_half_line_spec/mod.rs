use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalKind {
    Sustain,
    Sostenuto,
    UnaCorda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalNotationStyle {
    TextPedStar,
    LineWithHooks,
    MixedPedLine,
    HalfPedalLine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PedalAction {
    Press,
    Release,
    RetakeNotch,
    HalfPedal { depth_ratio: f64 },
    QuarterPedal { depth_ratio: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalBoundaryMode {
    ClosedStart,
    OpenStartContinuation,
    ClosedEnd,
    OpenEndContinuation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleCategory {
    NoteheadOrLedger,
    DynamicMark,
    LyricLine,
    FingerNumber,
    BeamOrStem,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalPoint {
    pub tick: u64,
    pub system_index: usize,
    pub measure_index: usize,
    pub x_sp: f64,
    pub action: PedalAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSpan {
    pub id: u64,
    pub kind: PedalKind,
    pub style: PedalNotationStyle,
    pub start_tick: u64,
    pub end_tick: u64,
    pub events: Vec<PedalPoint>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSpanMetrics {
    pub system_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub content_left_x_sp: f64,
    pub content_right_x_sp: f64,
    pub bass_staff_bottom_y_sp: f64,
    pub min_clear_bottom_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvoidanceObstacle {
    pub id: u64,
    pub system_index: usize,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub category: ObstacleCategory,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalLayoutConfig {
    pub staff_space_mm: f64,
    pub base_offset_below_staff_sp: f64,
    pub obstacle_clearance_sp: f64,
    pub notch_half_width_sp: f64,
    pub notch_height_sp: f64,
    pub hook_height_sp: f64,
    pub half_pedal_circle_radius_sp: f64,
    pub continuation_left_inset_sp: f64,
    pub continuation_right_overhang_sp: f64,
    pub ped_glyph_width_sp: f64,
    pub star_glyph_width_sp: f64,
    pub min_segment_length_sp: f64,
    pub max_shift_iterations: usize,
    pub lane_vertical_step_sp: f64,
    pub align_system_baseline: bool,
}

impl Default for PedalLayoutConfig {
    fn default() -> Self {
        Self {
            staff_space_mm: 1.75,
            base_offset_below_staff_sp: 2.5,
            obstacle_clearance_sp: 0.75,
            notch_half_width_sp: 0.45,
            notch_height_sp: 0.95,
            hook_height_sp: 0.85,
            half_pedal_circle_radius_sp: 0.42,
            continuation_left_inset_sp: 0.40,
            continuation_right_overhang_sp: 0.60,
            ped_glyph_width_sp: 2.80,
            star_glyph_width_sp: 1.25,
            min_segment_length_sp: 0.50,
            max_shift_iterations: 6,
            lane_vertical_step_sp: 1.65,
            align_system_baseline: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalSegmentPrimitive {
    TextSymbol {
        text: String,
        x_sp: f64,
        y_sp: f64,
        width_sp: f64,
    },
    HorizontalLine {
        start_x_sp: f64,
        end_x_sp: f64,
        y_sp: f64,
    },
    HookVertical {
        x_sp: f64,
        top_y_sp: f64,
        bottom_y_sp: f64,
    },
    RetakeNotch {
        center_x_sp: f64,
        left_x_sp: f64,
        right_x_sp: f64,
        base_y_sp: f64,
        apex_y_sp: f64,
    },
    HalfPedalSymbol {
        x_sp: f64,
        y_sp: f64,
        depth_ratio: f64,
        radius_sp: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalBoundingBox {
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
}

impl PedalBoundingBox {
    pub fn width(&self) -> f64 {
        (self.right_x_sp - self.left_x_sp).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.bottom_y_sp - self.top_y_sp).max(0.0)
    }

    pub fn intersects(&self, other: &Self, margin_sp: f64) -> bool {
        let m = margin_sp.max(0.0);
        self.left_x_sp < other.right_x_sp + m
            && self.right_x_sp + m > other.left_x_sp
            && self.top_y_sp < other.bottom_y_sp + m
            && self.bottom_y_sp + m > other.top_y_sp
    }

    pub fn overlap_area(&self, other: &Self) -> f64 {
        let ox =
            (self.right_x_sp.min(other.right_x_sp) - self.left_x_sp.max(other.left_x_sp)).max(0.0);
        let oy =
            (self.bottom_y_sp.min(other.bottom_y_sp) - self.top_y_sp.max(other.top_y_sp)).max(0.0);
        ox * oy
    }

    fn shifted_y(self, delta_y: f64) -> Self {
        Self {
            left_x_sp: self.left_x_sp,
            right_x_sp: self.right_x_sp,
            top_y_sp: self.top_y_sp + delta_y,
            bottom_y_sp: self.bottom_y_sp + delta_y,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPedalFragment {
    pub span_id: u64,
    pub kind: PedalKind,
    pub style: PedalNotationStyle,
    pub system_index: usize,
    pub start_mode: PedalBoundaryMode,
    pub end_mode: PedalBoundaryMode,
    pub start_tick: u64,
    pub end_tick: u64,
    pub baseline_y_sp: f64,
    pub lane_index: usize,
    pub shift_iterations: usize,
    pub primitives: Vec<PedalSegmentPrimitive>,
    pub bounds: PedalBoundingBox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalCollisionReport {
    pub total_fragments: usize,
    pub system_break_splits: usize,
    pub avoided_obstacles: usize,
    pub remaining_overlaps: usize,
    pub max_lane_used: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutResult {
    pub fragments: Vec<PlacedPedalFragment>,
    pub report: PedalCollisionReport,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalSpecError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptySystemList,
    DuplicateSystemIndex {
        system_index: usize,
    },
    InvalidSystemRange {
        system_index: usize,
    },
    InvalidSystemCoordinates {
        system_index: usize,
    },
    DuplicateSpanId {
        span_id: u64,
    },
    InvalidSpanTimeRange {
        span_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    EmptySpanEvents {
        span_id: u64,
    },
    UnsortedSpanEvents {
        span_id: u64,
    },
    EventOutOfSpanRange {
        span_id: u64,
        tick: u64,
    },
    UnknownSystemIndex {
        span_id: u64,
        system_index: usize,
    },
    InvalidEventCoordinate {
        span_id: u64,
        tick: u64,
    },
    InvalidHalfPedalDepth {
        span_id: u64,
        depth_ratio: f64,
    },
    InvalidObstacle {
        obstacle_id: u64,
    },
    ObstacleSystemMissing {
        obstacle_id: u64,
        system_index: usize,
    },
}

impl fmt::Display for PedalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "踏板排版配置项 {field} 无效：{detail}")
            }
            Self::EmptySystemList => write!(f, "系统列表不能为空"),
            Self::DuplicateSystemIndex { system_index } => {
                write!(f, "系统索引重复：{system_index}")
            }
            Self::InvalidSystemRange { system_index } => {
                write!(f, "系统 {system_index} 的起止时值区间无效")
            }
            Self::InvalidSystemCoordinates { system_index } => {
                write!(f, "系统 {system_index} 的几何坐标无效或非有限值")
            }
            Self::DuplicateSpanId { span_id } => {
                write!(f, "踏板跨度标识重复：{span_id}")
            }
            Self::InvalidSpanTimeRange {
                span_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "踏板跨度 {span_id} 的时值范围无效：起 {start_tick} 止 {end_tick}"
            ),
            Self::EmptySpanEvents { span_id } => {
                write!(f, "踏板跨度 {span_id} 缺少事件点")
            }
            Self::UnsortedSpanEvents { span_id } => {
                write!(f, "踏板跨度 {span_id} 的事件点未按时值升序排列")
            }
            Self::EventOutOfSpanRange { span_id, tick } => {
                write!(f, "踏板跨度 {span_id} 的事件点时值 {tick} 超出跨度区间")
            }
            Self::UnknownSystemIndex {
                span_id,
                system_index,
            } => write!(
                f,
                "踏板跨度 {span_id} 引用了不存在的系统索引：{system_index}"
            ),
            Self::InvalidEventCoordinate { span_id, tick } => {
                write!(f, "踏板跨度 {span_id} 在时值 {tick} 的横向坐标非有限值")
            }
            Self::InvalidHalfPedalDepth {
                span_id,
                depth_ratio,
            } => write!(f, "踏板跨度 {span_id} 的半踏深度比例无效：{depth_ratio}"),
            Self::InvalidObstacle { obstacle_id } => {
                write!(f, "避让障碍物 {obstacle_id} 的包围盒无效或非有限值")
            }
            Self::ObstacleSystemMissing {
                obstacle_id,
                system_index,
            } => write!(
                f,
                "避让障碍物 {obstacle_id} 引用了不存在的系统索引：{system_index}"
            ),
        }
    }
}

impl std::error::Error for PedalSpecError {}

fn is_finite_pos(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

fn is_finite_nonneg(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}

pub fn validate_pedal_config(config: &PedalLayoutConfig) -> Result<(), PedalSpecError> {
    if !config.staff_space_mm.is_finite() || !(0.8..=3.5).contains(&config.staff_space_mm) {
        return Err(PedalSpecError::InvalidConfig {
            field: "staff_space_mm",
            detail: String::from("线距须位于 0.8 至 3.5 毫米之间"),
        });
    }
    if !is_finite_pos(config.base_offset_below_staff_sp) {
        return Err(PedalSpecError::InvalidConfig {
            field: "base_offset_below_staff_sp",
            detail: String::from("谱表下方基础偏移必须为正有限值"),
        });
    }
    if !is_finite_nonneg(config.obstacle_clearance_sp) {
        return Err(PedalSpecError::InvalidConfig {
            field: "obstacle_clearance_sp",
            detail: String::from("障碍物最小避让间距不能为负数"),
        });
    }
    if !is_finite_pos(config.notch_half_width_sp) || !is_finite_pos(config.notch_height_sp) {
        return Err(PedalSpecError::InvalidConfig {
            field: "notch_metrics",
            detail: String::from("换踏缺口半宽与高度必须为正有限值"),
        });
    }
    if !is_finite_pos(config.hook_height_sp) || !is_finite_pos(config.half_pedal_circle_radius_sp) {
        return Err(PedalSpecError::InvalidConfig {
            field: "symbol_metrics",
            detail: String::from("折线钩高与半踏圆标半径必须为正有限值"),
        });
    }
    if !is_finite_nonneg(config.continuation_left_inset_sp)
        || !is_finite_nonneg(config.continuation_right_overhang_sp)
    {
        return Err(PedalSpecError::InvalidConfig {
            field: "continuation_offsets",
            detail: String::from("跨系统续行缩进与延伸量不能为负数"),
        });
    }
    if !is_finite_pos(config.ped_glyph_width_sp) || !is_finite_pos(config.star_glyph_width_sp) {
        return Err(PedalSpecError::InvalidConfig {
            field: "glyph_widths",
            detail: String::from("踏板文字符号宽度必须为正有限值"),
        });
    }
    if !is_finite_pos(config.min_segment_length_sp) || !is_finite_pos(config.lane_vertical_step_sp)
    {
        return Err(PedalSpecError::InvalidConfig {
            field: "layout_steps",
            detail: String::from("最小线段长度与分层纵向步进必须为正有限值"),
        });
    }
    if config.max_shift_iterations == 0 || config.max_shift_iterations > 32 {
        return Err(PedalSpecError::InvalidConfig {
            field: "max_shift_iterations",
            detail: String::from("避让最大迭代次数须位于 1 至 32 之间"),
        });
    }
    Ok(())
}

pub fn validate_systems(
    systems: &[SystemSpanMetrics],
) -> Result<BTreeMap<usize, SystemSpanMetrics>, PedalSpecError> {
    if systems.is_empty() {
        return Err(PedalSpecError::EmptySystemList);
    }
    let mut map = BTreeMap::new();
    for sys in systems {
        if map.contains_key(&sys.system_index) {
            return Err(PedalSpecError::DuplicateSystemIndex {
                system_index: sys.system_index,
            });
        }
        if sys.end_tick <= sys.start_tick {
            return Err(PedalSpecError::InvalidSystemRange {
                system_index: sys.system_index,
            });
        }
        if !sys.content_left_x_sp.is_finite()
            || !sys.content_right_x_sp.is_finite()
            || !sys.bass_staff_bottom_y_sp.is_finite()
            || !sys.min_clear_bottom_y_sp.is_finite()
            || sys.content_right_x_sp <= sys.content_left_x_sp
        {
            return Err(PedalSpecError::InvalidSystemCoordinates {
                system_index: sys.system_index,
            });
        }
        map.insert(sys.system_index, sys.clone());
    }
    Ok(map)
}

pub fn validate_pedal_span(
    span: &PedalSpan,
    systems: &BTreeMap<usize, SystemSpanMetrics>,
) -> Result<(), PedalSpecError> {
    if span.end_tick <= span.start_tick {
        return Err(PedalSpecError::InvalidSpanTimeRange {
            span_id: span.id,
            start_tick: span.start_tick,
            end_tick: span.end_tick,
        });
    }
    if span.events.is_empty() {
        return Err(PedalSpecError::EmptySpanEvents { span_id: span.id });
    }
    let mut prev_tick: Option<u64> = None;
    for ev in &span.events {
        if let Some(prev) = prev_tick
            && ev.tick < prev
        {
            return Err(PedalSpecError::UnsortedSpanEvents { span_id: span.id });
        }
        prev_tick = Some(ev.tick);
        if ev.tick < span.start_tick || ev.tick > span.end_tick {
            return Err(PedalSpecError::EventOutOfSpanRange {
                span_id: span.id,
                tick: ev.tick,
            });
        }
        if !systems.contains_key(&ev.system_index) {
            return Err(PedalSpecError::UnknownSystemIndex {
                span_id: span.id,
                system_index: ev.system_index,
            });
        }
        if !ev.x_sp.is_finite() {
            return Err(PedalSpecError::InvalidEventCoordinate {
                span_id: span.id,
                tick: ev.tick,
            });
        }
        match ev.action {
            PedalAction::HalfPedal { depth_ratio } | PedalAction::QuarterPedal { depth_ratio } => {
                if !depth_ratio.is_finite() || !(0.05..=0.95).contains(&depth_ratio) {
                    return Err(PedalSpecError::InvalidHalfPedalDepth {
                        span_id: span.id,
                        depth_ratio,
                    });
                }
            }
            PedalAction::Press | PedalAction::Release | PedalAction::RetakeNotch => {}
        }
    }
    Ok(())
}

fn default_press_label(kind: PedalKind, custom: &str) -> String {
    if !custom.is_empty() {
        return String::from(custom);
    }
    match kind {
        PedalKind::Sustain => String::from("Ped."),
        PedalKind::Sostenuto => String::from("Sost."),
        PedalKind::UnaCorda => String::from("una corda"),
    }
}

fn continuation_label(kind: PedalKind, custom: &str) -> String {
    let base = default_press_label(kind, custom);
    format!("({base})")
}

fn release_symbol_text(kind: PedalKind) -> String {
    match kind {
        PedalKind::Sustain | PedalKind::Sostenuto => String::from("*"),
        PedalKind::UnaCorda => String::from("tre corde"),
    }
}

fn build_fragment_primitives(
    span: &PedalSpan,
    sys: &SystemSpanMetrics,
    start_mode: PedalBoundaryMode,
    end_mode: PedalBoundaryMode,
    events: &[PedalPoint],
    baseline_y_sp: f64,
    config: &PedalLayoutConfig,
) -> (Vec<PedalSegmentPrimitive>, PedalBoundingBox) {
    let mut primitives = Vec::new();
    let first_x = events
        .first()
        .map(|e| e.x_sp)
        .unwrap_or(sys.content_left_x_sp);
    let last_x = events
        .last()
        .map(|e| e.x_sp)
        .unwrap_or(sys.content_right_x_sp);

    let seg_start_x = match start_mode {
        PedalBoundaryMode::OpenStartContinuation => {
            (sys.content_left_x_sp + config.continuation_left_inset_sp).min(last_x)
        }
        _ => first_x,
    };
    let seg_end_x = match end_mode {
        PedalBoundaryMode::OpenEndContinuation => (sys.content_right_x_sp
            + config.continuation_right_overhang_sp)
            .max(seg_start_x + config.min_segment_length_sp),
        _ => last_x.max(seg_start_x + config.min_segment_length_sp),
    };

    let mut min_x = seg_start_x;
    let mut max_x = seg_end_x;
    let mut min_y = baseline_y_sp - config.notch_height_sp;
    let mut max_y = baseline_y_sp + config.half_pedal_circle_radius_sp;

    match span.style {
        PedalNotationStyle::TextPedStar => {
            let text = match start_mode {
                PedalBoundaryMode::OpenStartContinuation => {
                    continuation_label(span.kind, &span.label)
                }
                _ => default_press_label(span.kind, &span.label),
            };
            let w = config.ped_glyph_width_sp;
            primitives.push(PedalSegmentPrimitive::TextSymbol {
                text,
                x_sp: seg_start_x,
                y_sp: baseline_y_sp,
                width_sp: w,
            });
            min_x = min_x.min(seg_start_x);
            max_x = max_x.max(seg_start_x + w);
            if matches!(end_mode, PedalBoundaryMode::ClosedEnd) {
                let rel = release_symbol_text(span.kind);
                let rw = config.star_glyph_width_sp;
                primitives.push(PedalSegmentPrimitive::TextSymbol {
                    text: rel,
                    x_sp: seg_end_x,
                    y_sp: baseline_y_sp,
                    width_sp: rw,
                });
                max_x = max_x.max(seg_end_x + rw);
            }
            for ev in events {
                if let PedalAction::HalfPedal { depth_ratio }
                | PedalAction::QuarterPedal { depth_ratio } = ev.action
                {
                    primitives.push(PedalSegmentPrimitive::HalfPedalSymbol {
                        x_sp: ev.x_sp,
                        y_sp: baseline_y_sp,
                        depth_ratio,
                        radius_sp: config.half_pedal_circle_radius_sp,
                    });
                    min_y = min_y.min(baseline_y_sp - config.half_pedal_circle_radius_sp);
                    max_y = max_y.max(baseline_y_sp + config.half_pedal_circle_radius_sp);
                }
            }
        }
        PedalNotationStyle::LineWithHooks
        | PedalNotationStyle::MixedPedLine
        | PedalNotationStyle::HalfPedalLine => {
            let mut line_start_x = seg_start_x;
            if matches!(span.style, PedalNotationStyle::MixedPedLine) {
                let text = match start_mode {
                    PedalBoundaryMode::OpenStartContinuation => {
                        continuation_label(span.kind, &span.label)
                    }
                    _ => default_press_label(span.kind, &span.label),
                };
                primitives.push(PedalSegmentPrimitive::TextSymbol {
                    text,
                    x_sp: seg_start_x,
                    y_sp: baseline_y_sp,
                    width_sp: config.ped_glyph_width_sp,
                });
                max_x = max_x.max(seg_start_x + config.ped_glyph_width_sp);
                line_start_x = (seg_start_x + config.ped_glyph_width_sp * 0.85)
                    .min(seg_end_x - config.min_segment_length_sp * 0.5)
                    .max(seg_start_x);
            } else if !matches!(start_mode, PedalBoundaryMode::OpenStartContinuation) {
                let top_y = baseline_y_sp - config.hook_height_sp;
                primitives.push(PedalSegmentPrimitive::HookVertical {
                    x_sp: seg_start_x,
                    top_y_sp: top_y,
                    bottom_y_sp: baseline_y_sp,
                });
                min_y = min_y.min(top_y);
            }

            let mut notch_xs = Vec::new();
            for ev in events {
                if matches!(ev.action, PedalAction::RetakeNotch) {
                    let clamped_x = ev.x_sp.clamp(
                        line_start_x + config.notch_half_width_sp,
                        seg_end_x - config.notch_half_width_sp,
                    );
                    if clamped_x > line_start_x + config.notch_half_width_sp
                        && clamped_x < seg_end_x - config.notch_half_width_sp
                    {
                        notch_xs.push(clamped_x);
                    }
                }
            }

            let mut cursor_x = line_start_x;
            for nx in notch_xs {
                let left_x = (nx - config.notch_half_width_sp).max(cursor_x);
                let right_x = (nx + config.notch_half_width_sp).min(seg_end_x);
                if left_x > cursor_x {
                    primitives.push(PedalSegmentPrimitive::HorizontalLine {
                        start_x_sp: cursor_x,
                        end_x_sp: left_x,
                        y_sp: baseline_y_sp,
                    });
                }
                let apex_y = baseline_y_sp - config.notch_height_sp;
                primitives.push(PedalSegmentPrimitive::RetakeNotch {
                    center_x_sp: nx,
                    left_x_sp: left_x,
                    right_x_sp: right_x,
                    base_y_sp: baseline_y_sp,
                    apex_y_sp: apex_y,
                });
                min_y = min_y.min(apex_y);
                cursor_x = right_x;
            }
            if seg_end_x > cursor_x {
                primitives.push(PedalSegmentPrimitive::HorizontalLine {
                    start_x_sp: cursor_x,
                    end_x_sp: seg_end_x,
                    y_sp: baseline_y_sp,
                });
            }

            if matches!(end_mode, PedalBoundaryMode::ClosedEnd) {
                let top_y = baseline_y_sp - config.hook_height_sp;
                primitives.push(PedalSegmentPrimitive::HookVertical {
                    x_sp: seg_end_x,
                    top_y_sp: top_y,
                    bottom_y_sp: baseline_y_sp,
                });
                min_y = min_y.min(top_y);
            }

            for ev in events {
                if let PedalAction::HalfPedal { depth_ratio }
                | PedalAction::QuarterPedal { depth_ratio } = ev.action
                {
                    primitives.push(PedalSegmentPrimitive::HalfPedalSymbol {
                        x_sp: ev.x_sp.clamp(seg_start_x, seg_end_x),
                        y_sp: baseline_y_sp,
                        depth_ratio,
                        radius_sp: config.half_pedal_circle_radius_sp,
                    });
                    min_y = min_y.min(baseline_y_sp - config.half_pedal_circle_radius_sp);
                    max_y = max_y.max(baseline_y_sp + config.half_pedal_circle_radius_sp);
                }
            }
        }
    }

    let bounds = PedalBoundingBox {
        left_x_sp: min_x,
        right_x_sp: max_x,
        top_y_sp: min_y,
        bottom_y_sp: max_y,
    };
    (primitives, bounds)
}

fn shift_primitives_y(primitives: &mut [PedalSegmentPrimitive], delta_y: f64) {
    for prim in primitives {
        match prim {
            PedalSegmentPrimitive::TextSymbol { y_sp, .. }
            | PedalSegmentPrimitive::HorizontalLine { y_sp, .. }
            | PedalSegmentPrimitive::HalfPedalSymbol { y_sp, .. } => {
                *y_sp += delta_y;
            }
            PedalSegmentPrimitive::HookVertical {
                top_y_sp,
                bottom_y_sp,
                ..
            } => {
                *top_y_sp += delta_y;
                *bottom_y_sp += delta_y;
            }
            PedalSegmentPrimitive::RetakeNotch {
                base_y_sp,
                apex_y_sp,
                ..
            } => {
                *base_y_sp += delta_y;
                *apex_y_sp += delta_y;
            }
        }
    }
}

fn obstacle_to_box(obs: &AvoidanceObstacle) -> PedalBoundingBox {
    PedalBoundingBox {
        left_x_sp: obs.left_x_sp,
        right_x_sp: obs.right_x_sp,
        top_y_sp: obs.top_y_sp,
        bottom_y_sp: obs.bottom_y_sp,
    }
}

fn fnv1a_fragments(fragments: &[PlacedPedalFragment]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0100_0000_01b3;
    for frag in fragments {
        for byte in frag.span_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in frag.system_index.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in frag.lane_index.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in frag.baseline_y_sp.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in frag.primitives.len().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

pub fn audit_zero_collisions(
    fragments: &[PlacedPedalFragment],
    obstacles: &[AvoidanceObstacle],
    config: &PedalLayoutConfig,
) -> usize {
    let mut overlaps = 0usize;
    for (i, a) in fragments.iter().enumerate() {
        for b in fragments.iter().skip(i + 1) {
            if a.system_index == b.system_index && a.bounds.overlap_area(&b.bounds) > 0.0 {
                overlaps += 1;
            }
        }
        for obs in obstacles {
            if obs.system_index == a.system_index {
                let ob = obstacle_to_box(obs);
                if a.bounds.intersects(&ob, config.obstacle_clearance_sp * 0.1) {
                    overlaps += 1;
                }
            }
        }
    }
    overlaps
}

pub fn resolve_pedal_layout(
    spans: &[PedalSpan],
    systems: &[SystemSpanMetrics],
    obstacles: &[AvoidanceObstacle],
    config: &PedalLayoutConfig,
) -> Result<PedalLayoutResult, PedalSpecError> {
    validate_pedal_config(config)?;
    let system_map = validate_systems(systems)?;

    let mut seen_ids = BTreeSet::new();
    for span in spans {
        if !seen_ids.insert(span.id) {
            return Err(PedalSpecError::DuplicateSpanId { span_id: span.id });
        }
        validate_pedal_span(span, &system_map)?;
    }

    let mut obstacles_by_system: BTreeMap<usize, Vec<AvoidanceObstacle>> = BTreeMap::new();
    for obs in obstacles {
        if !system_map.contains_key(&obs.system_index) {
            return Err(PedalSpecError::ObstacleSystemMissing {
                obstacle_id: obs.id,
                system_index: obs.system_index,
            });
        }
        if !obs.left_x_sp.is_finite()
            || !obs.right_x_sp.is_finite()
            || !obs.top_y_sp.is_finite()
            || !obs.bottom_y_sp.is_finite()
            || obs.right_x_sp <= obs.left_x_sp
            || obs.bottom_y_sp <= obs.top_y_sp
        {
            return Err(PedalSpecError::InvalidObstacle {
                obstacle_id: obs.id,
            });
        }
        obstacles_by_system
            .entry(obs.system_index)
            .or_default()
            .push(obs.clone());
    }

    let mut ordered_spans: Vec<&PedalSpan> = spans.iter().collect();
    ordered_spans.sort_by_key(|s| (s.start_tick, s.kind, s.id));

    let mut fragments: Vec<PlacedPedalFragment> = Vec::new();
    let mut system_break_splits = 0usize;

    for span in ordered_spans {
        let mut by_sys: BTreeMap<usize, Vec<PedalPoint>> = BTreeMap::new();
        for ev in &span.events {
            by_sys.entry(ev.system_index).or_default().push(ev.clone());
        }
        let sys_keys: Vec<usize> = by_sys.keys().copied().collect();
        let count = sys_keys.len();
        if count > 1 {
            system_break_splits += count - 1;
        }

        for (idx, sys_idx) in sys_keys.iter().copied().enumerate() {
            let Some(sys) = system_map.get(&sys_idx) else {
                continue;
            };
            let Some(ev_list) = by_sys.get(&sys_idx) else {
                continue;
            };
            let start_mode = if idx == 0 {
                PedalBoundaryMode::ClosedStart
            } else {
                PedalBoundaryMode::OpenStartContinuation
            };
            let end_mode = if idx + 1 == count {
                PedalBoundaryMode::ClosedEnd
            } else {
                PedalBoundaryMode::OpenEndContinuation
            };
            let base_y = sys.bass_staff_bottom_y_sp.max(sys.min_clear_bottom_y_sp)
                + config.base_offset_below_staff_sp;
            let (primitives, bounds) =
                build_fragment_primitives(span, sys, start_mode, end_mode, ev_list, base_y, config);
            let start_tick = ev_list.first().map(|e| e.tick).unwrap_or(span.start_tick);
            let end_tick = ev_list.last().map(|e| e.tick).unwrap_or(span.end_tick);
            fragments.push(PlacedPedalFragment {
                span_id: span.id,
                kind: span.kind,
                style: span.style,
                system_index: sys_idx,
                start_mode,
                end_mode,
                start_tick,
                end_tick,
                baseline_y_sp: base_y,
                lane_index: 0,
                shift_iterations: 0,
                primitives,
                bounds,
            });
        }
    }

    let mut placed_by_system: BTreeMap<usize, Vec<(usize, PedalBoundingBox)>> = BTreeMap::new();
    let mut avoided_obstacles = 0usize;
    let mut max_lane_used = 0usize;

    for frag in &mut fragments {
        let lane_list = placed_by_system.entry(frag.system_index).or_default();
        let lane_step = config
            .lane_vertical_step_sp
            .max(frag.bounds.height() + 0.15);
        let mut chosen_lane = 0usize;
        loop {
            let candidate_box = frag.bounds.shifted_y((chosen_lane as f64) * lane_step);
            let collides = lane_list
                .iter()
                .any(|(lane, other)| *lane == chosen_lane && candidate_box.intersects(other, 0.15));
            if !collides || chosen_lane >= 8 {
                break;
            }
            chosen_lane += 1;
        }
        if chosen_lane > 0 {
            let dy = (chosen_lane as f64) * lane_step;
            frag.baseline_y_sp += dy;
            frag.bounds = frag.bounds.shifted_y(dy);
            shift_primitives_y(&mut frag.primitives, dy);
        }
        frag.lane_index = chosen_lane;
        max_lane_used = max_lane_used.max(chosen_lane);

        if let Some(sys_obs) = obstacles_by_system.get(&frag.system_index) {
            for iter in 0..config.max_shift_iterations {
                let mut target_bottom: Option<f64> = None;
                for obs in sys_obs {
                    let ob = obstacle_to_box(obs);
                    if frag.bounds.intersects(&ob, config.obstacle_clearance_sp) {
                        let need_y = ob.bottom_y_sp + config.obstacle_clearance_sp;
                        target_bottom = Some(match target_bottom {
                            Some(cur) => cur.max(need_y),
                            None => need_y,
                        });
                    }
                }
                if let Some(req_top) = target_bottom {
                    let delta = req_top - frag.bounds.top_y_sp;
                    if delta > 0.0 {
                        frag.baseline_y_sp += delta;
                        frag.bounds = frag.bounds.shifted_y(delta);
                        shift_primitives_y(&mut frag.primitives, delta);
                        frag.shift_iterations = iter + 1;
                        avoided_obstacles += 1;
                        continue;
                    }
                }
                break;
            }
        }

        lane_list.push((frag.lane_index, frag.bounds));
    }

    if config.align_system_baseline {
        let mut max_y_per_lane: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for frag in &fragments {
            let key = (frag.system_index, frag.lane_index);
            let entry = max_y_per_lane.entry(key).or_insert(frag.baseline_y_sp);
            if frag.baseline_y_sp > *entry {
                *entry = frag.baseline_y_sp;
            }
        }
        for frag in &mut fragments {
            if let Some(&aligned_y) = max_y_per_lane.get(&(frag.system_index, frag.lane_index)) {
                let delta = aligned_y - frag.baseline_y_sp;
                if delta > 0.0 {
                    frag.baseline_y_sp = aligned_y;
                    frag.bounds = frag.bounds.shifted_y(delta);
                    shift_primitives_y(&mut frag.primitives, delta);
                }
            }
        }
    }

    let remaining_overlaps = audit_zero_collisions(&fragments, obstacles, config);
    let fingerprint = fnv1a_fragments(&fragments);
    let report = PedalCollisionReport {
        total_fragments: fragments.len(),
        system_break_splits,
        avoided_obstacles,
        remaining_overlaps,
        max_lane_used,
        fingerprint,
    };

    Ok(PedalLayoutResult { fragments, report })
}

#[cfg(test)]
mod tests;
