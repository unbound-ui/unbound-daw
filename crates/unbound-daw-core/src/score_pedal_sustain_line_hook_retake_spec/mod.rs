use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalType {
    Sustain,
    Sostenuto,
    UnaCorda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalRenderStyle {
    LineOnly,
    PedLine,
    StarAndPed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalActionKind {
    Depress,
    Retake,
    HalfPedal,
    Lift,
    ContinueFromPrevSystem,
    ContinueToNextSystem,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalValidationError {
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidRange {
        field: &'static str,
        min: f64,
        max: f64,
    },
    EmptyEvents,
    UnorderedTick {
        prev_tick: u64,
        next_tick: u64,
    },
    DuplicateTick {
        tick: u64,
    },
    InvalidStartAction {
        tick: u64,
    },
    RetakeWithoutActivePedal {
        tick: u64,
    },
    HalfPedalWithoutActivePedal {
        tick: u64,
    },
    LiftWithoutActivePedal {
        tick: u64,
    },
    NestedDepressWithoutLift {
        tick: u64,
    },
    UnclosedPedalLine {
        start_tick: u64,
    },
    EmptySystemSpans,
    InvalidSystemSpan {
        system_index: usize,
        start_tick: u64,
        end_tick: u64,
    },
    UnorderedSystemSpan {
        prev_system_index: usize,
        next_system_index: usize,
    },
    TickOutOfSystemBounds {
        tick: u64,
    },
    InvalidPedalLevel {
        tick: u64,
        level: f64,
    },
}

impl fmt::Display for PedalValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteMetric { field } => {
                write!(f, "踏板排版参数不是有限数值：{field}")
            }
            Self::InvalidRange { field, min, max } => {
                write!(f, "踏板排版参数 {field} 超出允许范围 [{min}, {max}]")
            }
            Self::EmptyEvents => write!(f, "踏板事件序列不能为空"),
            Self::UnorderedTick {
                prev_tick,
                next_tick,
            } => {
                write!(
                    f,
                    "踏板事件时间点未按升序排列：前值 {prev_tick} 大于后值 {next_tick}"
                )
            }
            Self::DuplicateTick { tick } => {
                write!(f, "存在重复的踏板事件时间点：{tick}")
            }
            Self::InvalidStartAction { tick } => {
                write!(f, "踏板线起始事件在时间点 {tick} 处必须为踩下动作")
            }
            Self::RetakeWithoutActivePedal { tick } => {
                write!(f, "时间点 {tick} 处换踏板尖角缺少已踩下的延音踏板")
            }
            Self::HalfPedalWithoutActivePedal { tick } => {
                write!(f, "时间点 {tick} 处半踏板动作缺少已踩下的延音踏板")
            }
            Self::LiftWithoutActivePedal { tick } => {
                write!(f, "时间点 {tick} 处抬起钩缺少已踩下的延音踏板")
            }
            Self::NestedDepressWithoutLift { tick } => {
                write!(f, "时间点 {tick} 处重复踩下前未抬起或换踏板")
            }
            Self::UnclosedPedalLine { start_tick } => {
                write!(f, "起始于时间点 {start_tick} 的踏板线缺少抬起钩结束")
            }
            Self::EmptySystemSpans => write!(f, "谱行区间列表不能为空"),
            Self::InvalidSystemSpan {
                system_index,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "第 {system_index} 行谱表区间无效：起始 {start_tick}，结束 {end_tick}"
                )
            }
            Self::UnorderedSystemSpan {
                prev_system_index,
                next_system_index,
            } => {
                write!(
                    f,
                    "谱行区间顺序无效：第 {prev_system_index} 行与第 {next_system_index} 行未递增或存在重叠"
                )
            }
            Self::TickOutOfSystemBounds { tick } => {
                write!(f, "踏板事件时间点 {tick} 超出所有谱行区间范围")
            }
            Self::InvalidPedalLevel { tick, level } => {
                write!(f, "时间点 {tick} 处踏板深度 {level} 超出 [0.0, 1.0]")
            }
        }
    }
}

impl Error for PedalValidationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalLineStyleConfig {
    pub line_thickness_sp: f64,
    pub hook_height_sp: f64,
    pub retake_width_sp: f64,
    pub retake_depth_ratio: f64,
    pub base_clearance_below_staff_sp: f64,
    pub collision_padding_sp: f64,
    pub ped_glyph_width_sp: f64,
    pub ped_glyph_gap_sp: f64,
    pub system_continue_pad_sp: f64,
    pub continuation_parens_width_sp: f64,
    pub half_pedal_lift_ratio: f64,
    pub min_segment_length_sp: f64,
    pub align_same_system_baseline: bool,
}

impl Default for PedalLineStyleConfig {
    fn default() -> Self {
        Self {
            line_thickness_sp: 0.15625,
            hook_height_sp: 1.25,
            retake_width_sp: 1.0,
            retake_depth_ratio: 0.9,
            base_clearance_below_staff_sp: 2.2,
            collision_padding_sp: 0.6,
            ped_glyph_width_sp: 2.4,
            ped_glyph_gap_sp: 0.45,
            system_continue_pad_sp: 0.65,
            continuation_parens_width_sp: 0.95,
            half_pedal_lift_ratio: 0.45,
            min_segment_length_sp: 0.5,
            align_same_system_baseline: true,
        }
    }
}

fn check_metric_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), PedalValidationError> {
    if !value.is_finite() {
        return Err(PedalValidationError::NonFiniteMetric { field });
    }
    if value < min || value > max {
        return Err(PedalValidationError::InvalidRange { field, min, max });
    }
    Ok(())
}

impl PedalLineStyleConfig {
    pub fn validate(&self) -> Result<(), PedalValidationError> {
        check_metric_range("line_thickness_sp", self.line_thickness_sp, 0.08, 0.4)?;
        check_metric_range("hook_height_sp", self.hook_height_sp, 0.6, 2.5)?;
        check_metric_range("retake_width_sp", self.retake_width_sp, 0.4, 2.4)?;
        check_metric_range("retake_depth_ratio", self.retake_depth_ratio, 0.3, 1.0)?;
        check_metric_range(
            "base_clearance_below_staff_sp",
            self.base_clearance_below_staff_sp,
            1.0,
            6.0,
        )?;
        check_metric_range("collision_padding_sp", self.collision_padding_sp, 0.2, 2.5)?;
        check_metric_range("ped_glyph_width_sp", self.ped_glyph_width_sp, 1.2, 4.0)?;
        check_metric_range("ped_glyph_gap_sp", self.ped_glyph_gap_sp, 0.15, 1.2)?;
        check_metric_range(
            "system_continue_pad_sp",
            self.system_continue_pad_sp,
            0.0,
            2.0,
        )?;
        check_metric_range(
            "continuation_parens_width_sp",
            self.continuation_parens_width_sp,
            0.3,
            2.0,
        )?;
        check_metric_range(
            "half_pedal_lift_ratio",
            self.half_pedal_lift_ratio,
            0.15,
            0.8,
        )?;
        check_metric_range(
            "min_segment_length_sp",
            self.min_segment_length_sp,
            0.1,
            3.0,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalEvent {
    pub tick: u64,
    pub measure_index: u32,
    pub x_sp: f64,
    pub action: PedalActionKind,
    pub pedal_level: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalSystemSpan {
    pub system_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub left_x_sp: f64,
    pub right_x_sp: f64,
    pub bottom_staff_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub system_index: usize,
    pub left_sp: f64,
    pub right_sp: f64,
    pub top_sp: f64,
    pub bottom_sp: f64,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalPoint {
    pub x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalPolyline {
    pub points: Vec<PedalPoint>,
    pub thickness_sp: f64,
    pub dashed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalGlyphAnchor {
    pub text: &'static str,
    pub x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalRetakeNotch {
    pub tick: u64,
    pub left_x_sp: f64,
    pub apex_x_sp: f64,
    pub right_x_sp: f64,
    pub base_y_sp: f64,
    pub apex_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSystemLayout {
    pub system_index: usize,
    pub baseline_y_sp: f64,
    pub continued_from_prev: bool,
    pub continued_to_next: bool,
    pub polylines: Vec<PedalPolyline>,
    pub glyphs: Vec<PedalGlyphAnchor>,
    pub retakes: Vec<PedalRetakeNotch>,
    pub measures_covered: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutResult {
    pub pedal_type: PedalType,
    pub render_style: PedalRenderStyle,
    pub systems: BTreeMap<usize, PedalSystemLayout>,
    pub event_index_by_tick: BTreeMap<u64, PedalActionKind>,
    pub retake_count: usize,
    pub system_break_count: usize,
    pub total_polyline_count: usize,
}

pub fn pedal_label_text(pedal_type: PedalType) -> &'static str {
    match pedal_type {
        PedalType::Sustain => "Ped.",
        PedalType::Sostenuto => "Sost.",
        PedalType::UnaCorda => "una corda",
    }
}

pub fn pedal_continuation_label_text(pedal_type: PedalType) -> &'static str {
    match pedal_type {
        PedalType::Sustain => "(Ped.)",
        PedalType::Sostenuto => "(Sost.)",
        PedalType::UnaCorda => "(una corda)",
    }
}

pub fn validate_pedal_events(events: &[PedalEvent]) -> Result<(), PedalValidationError> {
    if events.is_empty() {
        return Err(PedalValidationError::EmptyEvents);
    }

    let mut active_start: Option<u64> = None;
    let mut prev_tick: Option<u64> = None;

    for event in events {
        if !event.x_sp.is_finite() {
            return Err(PedalValidationError::NonFiniteMetric { field: "x_sp" });
        }
        if !event.pedal_level.is_finite() || event.pedal_level < 0.0 || event.pedal_level > 1.0 {
            return Err(PedalValidationError::InvalidPedalLevel {
                tick: event.tick,
                level: event.pedal_level,
            });
        }
        if let Some(prev) = prev_tick {
            if event.tick < prev {
                return Err(PedalValidationError::UnorderedTick {
                    prev_tick: prev,
                    next_tick: event.tick,
                });
            }
            if event.tick == prev {
                return Err(PedalValidationError::DuplicateTick { tick: event.tick });
            }
        }
        prev_tick = Some(event.tick);

        match event.action {
            PedalActionKind::Depress => {
                if active_start.is_some() {
                    return Err(PedalValidationError::NestedDepressWithoutLift {
                        tick: event.tick,
                    });
                }
                active_start = Some(event.tick);
            }
            PedalActionKind::Retake => {
                if active_start.is_none() {
                    return Err(PedalValidationError::RetakeWithoutActivePedal {
                        tick: event.tick,
                    });
                }
            }
            PedalActionKind::HalfPedal => {
                if active_start.is_none() {
                    return Err(PedalValidationError::HalfPedalWithoutActivePedal {
                        tick: event.tick,
                    });
                }
            }
            PedalActionKind::Lift => {
                if active_start.is_none() {
                    return Err(PedalValidationError::LiftWithoutActivePedal { tick: event.tick });
                }
                active_start = None;
            }
            PedalActionKind::ContinueFromPrevSystem | PedalActionKind::ContinueToNextSystem => {
                if active_start.is_none() {
                    return Err(PedalValidationError::InvalidStartAction { tick: event.tick });
                }
            }
        }
    }

    if let Some(start_tick) = active_start {
        return Err(PedalValidationError::UnclosedPedalLine { start_tick });
    }

    Ok(())
}

pub fn validate_system_spans(systems: &[PedalSystemSpan]) -> Result<(), PedalValidationError> {
    if systems.is_empty() {
        return Err(PedalValidationError::EmptySystemSpans);
    }

    let mut prev: Option<&PedalSystemSpan> = None;
    for span in systems {
        if !span.left_x_sp.is_finite()
            || !span.right_x_sp.is_finite()
            || !span.bottom_staff_y_sp.is_finite()
        {
            return Err(PedalValidationError::NonFiniteMetric {
                field: "system_span",
            });
        }
        if span.end_tick <= span.start_tick || span.right_x_sp <= span.left_x_sp {
            return Err(PedalValidationError::InvalidSystemSpan {
                system_index: span.system_index,
                start_tick: span.start_tick,
                end_tick: span.end_tick,
            });
        }
        if let Some(p) = prev {
            if span.system_index <= p.system_index || span.start_tick < p.end_tick {
                return Err(PedalValidationError::UnorderedSystemSpan {
                    prev_system_index: p.system_index,
                    next_system_index: span.system_index,
                });
            }
        }
        prev = Some(span);
    }

    Ok(())
}

fn find_system_for_tick<'a>(
    systems: &'a [PedalSystemSpan],
    tick: u64,
) -> Option<(usize, &'a PedalSystemSpan)> {
    for (idx, span) in systems.iter().enumerate() {
        if tick >= span.start_tick && tick <= span.end_tick {
            return Some((idx, span));
        }
    }
    None
}

pub fn compute_system_baseline_y(
    span: &PedalSystemSpan,
    obstacles: &[ObstacleBox],
    config: &PedalLineStyleConfig,
    x_left: f64,
    x_right: f64,
) -> f64 {
    let mut baseline = span.bottom_staff_y_sp + config.base_clearance_below_staff_sp;
    for obs in obstacles {
        if obs.system_index != span.system_index {
            continue;
        }
        if !obs.left_sp.is_finite() || !obs.right_sp.is_finite() || !obs.bottom_sp.is_finite() {
            continue;
        }
        let overlaps_x = obs.right_sp >= x_left && obs.left_sp <= x_right;
        if overlaps_x {
            let required_baseline =
                obs.bottom_sp + config.collision_padding_sp + config.hook_height_sp;
            if required_baseline > baseline {
                baseline = required_baseline;
            }
        }
    }
    baseline
}

pub fn clamp_retake_width(
    desired_width_sp: f64,
    prev_x_sp: f64,
    apex_x_sp: f64,
    next_x_sp: f64,
    min_gap_sp: f64,
) -> (f64, f64) {
    let half = desired_width_sp * 0.5;
    let max_left = (apex_x_sp - prev_x_sp - min_gap_sp).max(0.05);
    let max_right = (next_x_sp - apex_x_sp - min_gap_sp).max(0.05);
    let left_span = half.min(max_left);
    let right_span = half.min(max_right);
    (apex_x_sp - left_span, apex_x_sp + right_span)
}

fn level_y_offset_sp(pedal_level: f64, config: &PedalLineStyleConfig) -> f64 {
    let clamped = pedal_level.clamp(0.0, 1.0);
    -(1.0 - clamped) * config.hook_height_sp * config.half_pedal_lift_ratio
}

fn ensure_system_entry<'a>(
    map: &'a mut BTreeMap<usize, PedalSystemLayout>,
    span: &PedalSystemSpan,
    baseline_y_sp: f64,
) -> &'a mut PedalSystemLayout {
    map.entry(span.system_index)
        .or_insert_with(|| PedalSystemLayout {
            system_index: span.system_index,
            baseline_y_sp,
            continued_from_prev: false,
            continued_to_next: false,
            polylines: Vec::new(),
            glyphs: Vec::new(),
            retakes: Vec::new(),
            measures_covered: BTreeSet::new(),
        })
}

pub fn build_pedal_line_layout(
    pedal_type: PedalType,
    render_style: PedalRenderStyle,
    events: &[PedalEvent],
    systems: &[PedalSystemSpan],
    obstacles: &[ObstacleBox],
    config: &PedalLineStyleConfig,
) -> Result<PedalLayoutResult, PedalValidationError> {
    config.validate()?;
    validate_system_spans(systems)?;
    validate_pedal_events(events)?;

    let mut event_sys_positions = Vec::with_capacity(events.len());
    for event in events {
        match find_system_for_tick(systems, event.tick) {
            Some((pos, _)) => event_sys_positions.push(pos),
            None => return Err(PedalValidationError::TickOutOfSystemBounds { tick: event.tick }),
        }
    }

    let mut system_baselines: BTreeMap<usize, f64> = BTreeMap::new();
    for span in systems {
        let base_y = if config.align_same_system_baseline {
            compute_system_baseline_y(span, obstacles, config, span.left_x_sp, span.right_x_sp)
        } else {
            span.bottom_staff_y_sp + config.base_clearance_below_staff_sp
        };
        system_baselines.insert(span.system_index, base_y);
    }

    let mut result_systems: BTreeMap<usize, PedalSystemLayout> = BTreeMap::new();
    let mut event_index_by_tick: BTreeMap<u64, PedalActionKind> = BTreeMap::new();
    let mut retake_count: usize = 0;
    let mut system_break_count: usize = 0;

    let mut active_points: Vec<PedalPoint> = Vec::new();
    let mut active_sys_pos: Option<usize> = None;
    let mut active_x: f64 = 0.0;
    let mut active_y: f64 = 0.0;
    let mut active_level: f64 = 1.0;

    let flush_active_polyline = |sys_layouts: &mut BTreeMap<usize, PedalSystemLayout>,
                                 sys_index: usize,
                                 baseline_y: f64,
                                 pts: &mut Vec<PedalPoint>| {
        if pts.len() >= 2 {
            if let Some(layout) = sys_layouts.get_mut(&sys_index) {
                layout.polylines.push(PedalPolyline {
                    points: pts.clone(),
                    thickness_sp: config.line_thickness_sp,
                    dashed: false,
                });
            } else {
                sys_layouts.insert(
                    sys_index,
                    PedalSystemLayout {
                        system_index: sys_index,
                        baseline_y_sp: baseline_y,
                        continued_from_prev: false,
                        continued_to_next: false,
                        polylines: vec![PedalPolyline {
                            points: pts.clone(),
                            thickness_sp: config.line_thickness_sp,
                            dashed: false,
                        }],
                        glyphs: Vec::new(),
                        retakes: Vec::new(),
                        measures_covered: BTreeSet::new(),
                    },
                );
            }
        }
        pts.clear();
    };

    for (idx, event) in events.iter().enumerate() {
        event_index_by_tick.insert(event.tick, event.action);
        let sys_pos = event_sys_positions[idx];
        let span = &systems[sys_pos];
        let baseline_y = match system_baselines.get(&span.system_index) {
            Some(v) => *v,
            None => span.bottom_staff_y_sp + config.base_clearance_below_staff_sp,
        };

        if let Some(prev_sys_pos) = active_sys_pos {
            if sys_pos > prev_sys_pos {
                let prev_span = &systems[prev_sys_pos];
                let prev_base_y = match system_baselines.get(&prev_span.system_index) {
                    Some(v) => *v,
                    None => prev_span.bottom_staff_y_sp + config.base_clearance_below_staff_sp,
                };
                let end_x = prev_span.right_x_sp + config.system_continue_pad_sp;
                let y_line = prev_base_y + level_y_offset_sp(active_level, config);
                active_points.push(PedalPoint {
                    x_sp: end_x,
                    y_sp: y_line,
                });
                flush_active_polyline(
                    &mut result_systems,
                    prev_span.system_index,
                    prev_base_y,
                    &mut active_points,
                );
                let prev_layout = ensure_system_entry(&mut result_systems, prev_span, prev_base_y);
                prev_layout.continued_to_next = true;
                system_break_count += 1;

                for mid_pos in (prev_sys_pos + 1)..sys_pos {
                    let mid_span = &systems[mid_pos];
                    let mid_base_y = match system_baselines.get(&mid_span.system_index) {
                        Some(v) => *v,
                        None => mid_span.bottom_staff_y_sp + config.base_clearance_below_staff_sp,
                    };
                    let mid_y = mid_base_y + level_y_offset_sp(active_level, config);
                    let mid_layout = ensure_system_entry(&mut result_systems, mid_span, mid_base_y);
                    mid_layout.continued_from_prev = true;
                    mid_layout.continued_to_next = true;
                    let mut line_start_x = mid_span.left_x_sp;
                    if matches!(
                        render_style,
                        PedalRenderStyle::PedLine | PedalRenderStyle::StarAndPed
                    ) {
                        mid_layout.glyphs.push(PedalGlyphAnchor {
                            text: pedal_continuation_label_text(pedal_type),
                            x_sp: mid_span.left_x_sp,
                            baseline_y_sp: mid_base_y,
                            width_sp: config.ped_glyph_width_sp
                                + config.continuation_parens_width_sp,
                        });
                        line_start_x = mid_span.left_x_sp
                            + config.ped_glyph_width_sp
                            + config.continuation_parens_width_sp
                            + config.ped_glyph_gap_sp;
                    }
                    let mid_end_x = mid_span.right_x_sp + config.system_continue_pad_sp;
                    if render_style != PedalRenderStyle::StarAndPed {
                        mid_layout.polylines.push(PedalPolyline {
                            points: vec![
                                PedalPoint {
                                    x_sp: line_start_x,
                                    y_sp: mid_y,
                                },
                                PedalPoint {
                                    x_sp: mid_end_x,
                                    y_sp: mid_y,
                                },
                            ],
                            thickness_sp: config.line_thickness_sp,
                            dashed: false,
                        });
                    }
                    system_break_count += 1;
                }

                let cur_layout = ensure_system_entry(&mut result_systems, span, baseline_y);
                cur_layout.continued_from_prev = true;
                let mut cur_start_x = span.left_x_sp;
                if matches!(
                    render_style,
                    PedalRenderStyle::PedLine | PedalRenderStyle::StarAndPed
                ) {
                    cur_layout.glyphs.push(PedalGlyphAnchor {
                        text: pedal_continuation_label_text(pedal_type),
                        x_sp: span.left_x_sp,
                        baseline_y_sp: baseline_y,
                        width_sp: config.ped_glyph_width_sp + config.continuation_parens_width_sp,
                    });
                    cur_start_x = span.left_x_sp
                        + config.ped_glyph_width_sp
                        + config.continuation_parens_width_sp
                        + config.ped_glyph_gap_sp;
                }
                let cur_y = baseline_y + level_y_offset_sp(active_level, config);
                active_points.push(PedalPoint {
                    x_sp: cur_start_x,
                    y_sp: cur_y,
                });
                active_sys_pos = Some(sys_pos);
                active_x = cur_start_x;
                active_y = cur_y;
            }
        }

        let layout = ensure_system_entry(&mut result_systems, span, baseline_y);
        layout.measures_covered.insert(event.measure_index);

        match event.action {
            PedalActionKind::Depress => {
                let effective_level = if event.pedal_level <= 0.0 {
                    1.0
                } else {
                    event.pedal_level
                };
                let target_y = baseline_y + level_y_offset_sp(effective_level, config);
                active_level = effective_level;
                active_sys_pos = Some(sys_pos);
                active_points.clear();

                match render_style {
                    PedalRenderStyle::LineOnly => {
                        active_points.push(PedalPoint {
                            x_sp: event.x_sp,
                            y_sp: target_y - config.hook_height_sp,
                        });
                        active_points.push(PedalPoint {
                            x_sp: event.x_sp,
                            y_sp: target_y,
                        });
                        active_x = event.x_sp;
                        active_y = target_y;
                    }
                    PedalRenderStyle::PedLine => {
                        layout.glyphs.push(PedalGlyphAnchor {
                            text: pedal_label_text(pedal_type),
                            x_sp: event.x_sp,
                            baseline_y_sp: baseline_y,
                            width_sp: config.ped_glyph_width_sp,
                        });
                        let start_x =
                            event.x_sp + config.ped_glyph_width_sp + config.ped_glyph_gap_sp;
                        active_points.push(PedalPoint {
                            x_sp: start_x,
                            y_sp: target_y,
                        });
                        active_x = start_x;
                        active_y = target_y;
                    }
                    PedalRenderStyle::StarAndPed => {
                        layout.glyphs.push(PedalGlyphAnchor {
                            text: pedal_label_text(pedal_type),
                            x_sp: event.x_sp,
                            baseline_y_sp: baseline_y,
                            width_sp: config.ped_glyph_width_sp,
                        });
                        active_x = event.x_sp;
                        active_y = target_y;
                    }
                }
            }
            PedalActionKind::Retake => {
                let next_x = if idx + 1 < events.len() && event_sys_positions[idx + 1] == sys_pos {
                    events[idx + 1].x_sp
                } else {
                    span.right_x_sp
                };
                let (left_x, right_x) = clamp_retake_width(
                    config.retake_width_sp,
                    active_x,
                    event.x_sp,
                    next_x,
                    config.min_segment_length_sp * 0.25,
                );
                let effective_level = if event.pedal_level <= 0.0 {
                    1.0
                } else {
                    event.pedal_level
                };
                let target_y = baseline_y + level_y_offset_sp(effective_level, config);
                let apex_y = baseline_y - config.hook_height_sp * config.retake_depth_ratio;

                layout.retakes.push(PedalRetakeNotch {
                    tick: event.tick,
                    left_x_sp: left_x,
                    apex_x_sp: event.x_sp,
                    right_x_sp: right_x,
                    base_y_sp: target_y,
                    apex_y_sp: apex_y,
                });
                retake_count += 1;

                if render_style == PedalRenderStyle::StarAndPed {
                    layout.glyphs.push(PedalGlyphAnchor {
                        text: "*",
                        x_sp: left_x,
                        baseline_y_sp: baseline_y,
                        width_sp: 0.9,
                    });
                    layout.glyphs.push(PedalGlyphAnchor {
                        text: pedal_label_text(pedal_type),
                        x_sp: right_x,
                        baseline_y_sp: baseline_y,
                        width_sp: config.ped_glyph_width_sp,
                    });
                } else {
                    active_points.push(PedalPoint {
                        x_sp: left_x,
                        y_sp: active_y,
                    });
                    active_points.push(PedalPoint {
                        x_sp: event.x_sp,
                        y_sp: apex_y,
                    });
                    active_points.push(PedalPoint {
                        x_sp: right_x,
                        y_sp: target_y,
                    });
                }
                active_level = effective_level;
                active_x = right_x;
                active_y = target_y;
            }
            PedalActionKind::HalfPedal => {
                let target_y = baseline_y + level_y_offset_sp(event.pedal_level, config);
                if render_style != PedalRenderStyle::StarAndPed {
                    let transition_x = (event.x_sp - 0.35).max(active_x);
                    active_points.push(PedalPoint {
                        x_sp: transition_x,
                        y_sp: active_y,
                    });
                    active_points.push(PedalPoint {
                        x_sp: event.x_sp,
                        y_sp: target_y,
                    });
                }
                active_level = event.pedal_level;
                active_x = event.x_sp;
                active_y = target_y;
            }
            PedalActionKind::Lift => {
                if render_style == PedalRenderStyle::StarAndPed {
                    layout.glyphs.push(PedalGlyphAnchor {
                        text: "*",
                        x_sp: event.x_sp,
                        baseline_y_sp: baseline_y,
                        width_sp: 0.9,
                    });
                } else {
                    let lift_x = event.x_sp.max(active_x);
                    active_points.push(PedalPoint {
                        x_sp: lift_x,
                        y_sp: active_y,
                    });
                    active_points.push(PedalPoint {
                        x_sp: lift_x,
                        y_sp: baseline_y - config.hook_height_sp,
                    });
                    flush_active_polyline(
                        &mut result_systems,
                        span.system_index,
                        baseline_y,
                        &mut active_points,
                    );
                }
                active_sys_pos = None;
                active_level = 0.0;
                active_x = event.x_sp;
                active_y = baseline_y;
            }
            PedalActionKind::ContinueFromPrevSystem | PedalActionKind::ContinueToNextSystem => {}
        }
    }

    let mut total_polyline_count: usize = 0;
    for sys in result_systems.values() {
        total_polyline_count += sys.polylines.len();
    }

    Ok(PedalLayoutResult {
        pedal_type,
        render_style,
        systems: result_systems,
        event_index_by_tick,
        retake_count,
        system_break_count,
        total_polyline_count,
    })
}

#[cfg(test)]
mod tests;
