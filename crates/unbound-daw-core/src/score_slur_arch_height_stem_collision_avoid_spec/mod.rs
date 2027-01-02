use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
    Stemless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurSide {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    NoteHead,
    Stem,
    Accidental,
    Articulation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurBreakRole {
    Single,
    StartHalf,
    MiddleSpan,
    EndHalf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorSpec {
    pub x_sp: f64,
    pub y_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_tip_y_sp: Option<f64>,
    pub notehead_radius_sp: f64,
    pub system_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleEnvelope {
    pub id: String,
    pub kind: ObstacleKind,
    pub x_min_sp: f64,
    pub x_max_sp: f64,
    pub y_min_sp: f64,
    pub y_max_sp: f64,
    pub system_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurArchParams {
    pub anchor_offset_sp: f64,
    pub base_height_sp: f64,
    pub min_height_sp: f64,
    pub max_height_sp: f64,
    pub span_scale_sp: f64,
    pub span_exponent: f64,
    pub clearance_sp: f64,
    pub lift_step_sp: f64,
    pub max_iterations: usize,
    pub max_total_lift_sp: f64,
    pub sample_count: usize,
    pub break_tail_extension_sp: f64,
    pub break_head_lead_sp: f64,
    pub break_min_half_span_sp: f64,
    pub break_height_ratio: f64,
}

impl Default for SlurArchParams {
    fn default() -> Self {
        Self {
            anchor_offset_sp: 0.35,
            base_height_sp: 0.6,
            min_height_sp: 0.5,
            max_height_sp: 4.5,
            span_scale_sp: 0.42,
            span_exponent: 0.58,
            clearance_sp: 0.25,
            lift_step_sp: 0.25,
            max_iterations: 24,
            max_total_lift_sp: 6.0,
            sample_count: 32,
            break_tail_extension_sp: 1.4,
            break_head_lead_sp: 1.2,
            break_min_half_span_sp: 1.6,
            break_height_ratio: 0.82,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CubicBezierSlur {
    pub side: SlurSide,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub ctrl1_x_sp: f64,
    pub ctrl1_y_sp: f64,
    pub ctrl2_x_sp: f64,
    pub ctrl2_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub arch_height_sp: f64,
    pub lift_applied_sp: f64,
    pub iterations_used: usize,
    pub break_role: SlurBreakRole,
    pub system_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollisionHit {
    pub obstacle_id: String,
    pub kind: ObstacleKind,
    pub sample_t: f64,
    pub curve_y_sp: f64,
    pub obstacle_edge_y_sp: f64,
    pub penetration_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurLayoutResult {
    pub side: SlurSide,
    pub segments: Vec<CubicBezierSlur>,
    pub collided_ids: BTreeSet<String>,
    pub kind_hit_counts: BTreeMap<ObstacleKind, usize>,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlurLayoutError {
    pub message: String,
}

impl SlurLayoutError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SlurLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SlurLayoutError {}

pub fn validate_params(params: &SlurArchParams) -> Result<(), SlurLayoutError> {
    if !params.anchor_offset_sp.is_finite() || params.anchor_offset_sp < 0.0 {
        return Err(SlurLayoutError::new("锚点偏移必须为非负有限数值"));
    }
    if !params.base_height_sp.is_finite() || params.base_height_sp < 0.0 {
        return Err(SlurLayoutError::new("基础弧高必须为非负有限数值"));
    }
    if !params.min_height_sp.is_finite() || params.min_height_sp <= 0.0 {
        return Err(SlurLayoutError::new("最小弧高必须大于零且为有限数值"));
    }
    if !params.max_height_sp.is_finite() || params.max_height_sp < params.min_height_sp {
        return Err(SlurLayoutError::new("最大弧高不得小于最小弧高"));
    }
    if !params.span_scale_sp.is_finite() || params.span_scale_sp < 0.0 {
        return Err(SlurLayoutError::new("跨度缩放系数必须为非负有限数值"));
    }
    if !params.span_exponent.is_finite()
        || params.span_exponent <= 0.0
        || params.span_exponent > 2.0
    {
        return Err(SlurLayoutError::new("跨度非线性指数必须在 0 到 2 之间"));
    }
    if !params.clearance_sp.is_finite() || params.clearance_sp < 0.0 {
        return Err(SlurLayoutError::new("避让净距必须为非负有限数值"));
    }
    if !params.lift_step_sp.is_finite() || params.lift_step_sp <= 0.0 {
        return Err(SlurLayoutError::new("弧顶抬升步长必须大于零"));
    }
    if params.max_iterations == 0 {
        return Err(SlurLayoutError::new("最大抬升迭代次数必须大于零"));
    }
    if !params.max_total_lift_sp.is_finite() || params.max_total_lift_sp < 0.0 {
        return Err(SlurLayoutError::new("最大累计抬升量必须为非负有限数值"));
    }
    if params.sample_count < 4 {
        return Err(SlurLayoutError::new("曲线采样点数不得少于 4"));
    }
    if !params.break_tail_extension_sp.is_finite() || params.break_tail_extension_sp <= 0.0 {
        return Err(SlurLayoutError::new("断行尾半弧延伸长度必须大于零"));
    }
    if !params.break_head_lead_sp.is_finite() || params.break_head_lead_sp <= 0.0 {
        return Err(SlurLayoutError::new("断行首半弧前置长度必须大于零"));
    }
    if !params.break_min_half_span_sp.is_finite() || params.break_min_half_span_sp <= 0.0 {
        return Err(SlurLayoutError::new("断行半弧最小跨度必须大于零"));
    }
    if !params.break_height_ratio.is_finite()
        || params.break_height_ratio <= 0.0
        || params.break_height_ratio > 1.5
    {
        return Err(SlurLayoutError::new("断行半弧弧高比例必须在 0 到 1.5 之间"));
    }
    Ok(())
}

pub fn validate_anchor(anchor: &AnchorSpec, label: &str) -> Result<(), SlurLayoutError> {
    if !anchor.x_sp.is_finite() || !anchor.y_sp.is_finite() {
        return Err(SlurLayoutError::new(format!("{label}坐标必须为有限数值")));
    }
    if !anchor.notehead_radius_sp.is_finite() || anchor.notehead_radius_sp < 0.0 {
        return Err(SlurLayoutError::new(format!(
            "{label}符头半径必须为非负有限数值"
        )));
    }
    if let Some(tip) = anchor.stem_tip_y_sp
        && !tip.is_finite()
    {
        return Err(SlurLayoutError::new(format!(
            "{label}符干末端坐标必须为有限数值"
        )));
    }
    Ok(())
}

pub fn validate_obstacle(obstacle: &ObstacleEnvelope) -> Result<(), SlurLayoutError> {
    if obstacle.id.trim().is_empty() {
        return Err(SlurLayoutError::new("障碍包络标识不能为空"));
    }
    if !obstacle.x_min_sp.is_finite()
        || !obstacle.x_max_sp.is_finite()
        || !obstacle.y_min_sp.is_finite()
        || !obstacle.y_max_sp.is_finite()
    {
        return Err(SlurLayoutError::new(format!(
            "障碍包络 {} 的坐标必须为有限数值",
            obstacle.id
        )));
    }
    if obstacle.x_max_sp < obstacle.x_min_sp || obstacle.y_max_sp < obstacle.y_min_sp {
        return Err(SlurLayoutError::new(format!(
            "障碍包络 {} 的边界上下界顺序无效",
            obstacle.id
        )));
    }
    Ok(())
}

pub fn select_slur_side(
    start: &AnchorSpec,
    end: &AnchorSpec,
    forced_side: Option<SlurSide>,
) -> SlurSide {
    if let Some(side) = forced_side {
        return side;
    }
    match (start.stem_direction, end.stem_direction) {
        (StemDirection::Up, StemDirection::Up) => SlurSide::Below,
        (StemDirection::Down, StemDirection::Down) => SlurSide::Above,
        (StemDirection::Stemless, StemDirection::Stemless) => {
            if (start.y_sp + end.y_sp) * 0.5 >= 0.0 {
                SlurSide::Below
            } else {
                SlurSide::Above
            }
        }
        (StemDirection::Up, StemDirection::Stemless)
        | (StemDirection::Stemless, StemDirection::Up) => SlurSide::Below,
        _ => SlurSide::Above,
    }
}

pub fn compute_anchor_point(
    anchor: &AnchorSpec,
    side: SlurSide,
    params: &SlurArchParams,
) -> (f64, f64) {
    let head_edge = match side {
        SlurSide::Above => anchor.y_sp + anchor.notehead_radius_sp,
        SlurSide::Below => anchor.y_sp - anchor.notehead_radius_sp,
    };
    let base_y = match (side, anchor.stem_direction, anchor.stem_tip_y_sp) {
        (SlurSide::Above, StemDirection::Up, Some(tip)) => head_edge.max(tip),
        (SlurSide::Below, StemDirection::Down, Some(tip)) => head_edge.min(tip),
        _ => head_edge,
    };
    let final_y = match side {
        SlurSide::Above => base_y + params.anchor_offset_sp,
        SlurSide::Below => base_y - params.anchor_offset_sp,
    };
    (anchor.x_sp, final_y)
}

pub fn map_span_to_arch_height(
    span_sp: f64,
    params: &SlurArchParams,
) -> Result<f64, SlurLayoutError> {
    validate_params(params)?;
    if !span_sp.is_finite() || span_sp < 0.0 {
        return Err(SlurLayoutError::new("连音线跨度必须为非负有限数值"));
    }
    let raw = params.base_height_sp + params.span_scale_sp * span_sp.powf(params.span_exponent);
    Ok(raw.clamp(params.min_height_sp, params.max_height_sp))
}

pub fn build_cubic_bezier(
    start_pt: (f64, f64),
    end_pt: (f64, f64),
    side: SlurSide,
    arch_height_sp: f64,
    lift_applied_sp: f64,
    iterations_used: usize,
    break_role: SlurBreakRole,
    system_index: usize,
) -> CubicBezierSlur {
    let dx = end_pt.0 - start_pt.0;
    let dy = end_pt.1 - start_pt.1;
    let sign = match side {
        SlurSide::Above => 1.0,
        SlurSide::Below => -1.0,
    };
    let ctrl_offset = (arch_height_sp + lift_applied_sp) * (4.0 / 3.0) * sign;
    let ctrl1_x_sp = start_pt.0 + dx * 0.25;
    let ctrl1_y_sp = start_pt.1 + dy * 0.25 + ctrl_offset;
    let ctrl2_x_sp = start_pt.0 + dx * 0.75;
    let ctrl2_y_sp = start_pt.1 + dy * 0.75 + ctrl_offset;
    CubicBezierSlur {
        side,
        start_x_sp: start_pt.0,
        start_y_sp: start_pt.1,
        ctrl1_x_sp,
        ctrl1_y_sp,
        ctrl2_x_sp,
        ctrl2_y_sp,
        end_x_sp: end_pt.0,
        end_y_sp: end_pt.1,
        arch_height_sp,
        lift_applied_sp,
        iterations_used,
        break_role,
        system_index,
    }
}

pub fn evaluate_bezier_x(curve: &CubicBezierSlur, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * curve.start_x_sp
        + 3.0 * u * u * t * curve.ctrl1_x_sp
        + 3.0 * u * t * t * curve.ctrl2_x_sp
        + t * t * t * curve.end_x_sp
}

pub fn evaluate_bezier_y(curve: &CubicBezierSlur, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * curve.start_y_sp
        + 3.0 * u * u * t * curve.ctrl1_y_sp
        + 3.0 * u * t * t * curve.ctrl2_y_sp
        + t * t * t * curve.end_y_sp
}

pub fn detect_collisions(
    curve: &CubicBezierSlur,
    obstacles: &[ObstacleEnvelope],
    clearance_sp: f64,
    sample_count: usize,
) -> Vec<CollisionHit> {
    let mut hits = Vec::new();
    let steps = sample_count.max(1);
    for obstacle in obstacles {
        if obstacle.system_index != curve.system_index {
            continue;
        }
        let mut worst: Option<CollisionHit> = None;
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let x = evaluate_bezier_x(curve, t);
            if x < obstacle.x_min_sp || x > obstacle.x_max_sp {
                continue;
            }
            let y = evaluate_bezier_y(curve, t);
            let (edge_y, penetration) = match curve.side {
                SlurSide::Above => {
                    let req = obstacle.y_max_sp + clearance_sp;
                    (req, req - y)
                }
                SlurSide::Below => {
                    let req = obstacle.y_min_sp - clearance_sp;
                    (req, y - req)
                }
            };
            if penetration > 0.0 {
                let replace = match &worst {
                    Some(prev) => penetration > prev.penetration_sp,
                    None => true,
                };
                if replace {
                    worst = Some(CollisionHit {
                        obstacle_id: obstacle.id.clone(),
                        kind: obstacle.kind,
                        sample_t: t,
                        curve_y_sp: y,
                        obstacle_edge_y_sp: edge_y,
                        penetration_sp: penetration,
                    });
                }
            }
        }
        if let Some(hit) = worst {
            hits.push(hit);
        }
    }
    hits
}

fn resolve_segment(
    start_pt: (f64, f64),
    end_pt: (f64, f64),
    side: SlurSide,
    base_arch_height: f64,
    obstacles: &[ObstacleEnvelope],
    params: &SlurArchParams,
    break_role: SlurBreakRole,
    system_index: usize,
    collided_ids: &mut BTreeSet<String>,
    kind_hit_counts: &mut BTreeMap<ObstacleKind, usize>,
) -> (CubicBezierSlur, bool) {
    let mut lift = 0.0_f64;
    let mut iterations = 0_usize;
    let mut curve = build_cubic_bezier(
        start_pt,
        end_pt,
        side,
        base_arch_height,
        lift,
        iterations,
        break_role,
        system_index,
    );
    loop {
        let hits = detect_collisions(&curve, obstacles, params.clearance_sp, params.sample_count);
        if hits.is_empty() {
            return (curve, true);
        }
        for hit in &hits {
            if collided_ids.insert(hit.obstacle_id.clone()) {
                let entry = kind_hit_counts.entry(hit.kind).or_insert(0);
                *entry += 1;
            }
        }
        if iterations >= params.max_iterations || lift >= params.max_total_lift_sp {
            return (curve, false);
        }
        let max_pen = hits
            .iter()
            .map(|h| h.penetration_sp)
            .fold(0.0_f64, f64::max);
        let step = (max_pen * 0.75).max(params.lift_step_sp);
        lift = (lift + step).min(params.max_total_lift_sp);
        iterations += 1;
        curve = build_cubic_bezier(
            start_pt,
            end_pt,
            side,
            base_arch_height,
            lift,
            iterations,
            break_role,
            system_index,
        );
    }
}

pub fn layout_single_system_slur(
    start: &AnchorSpec,
    end: &AnchorSpec,
    obstacles: &[ObstacleEnvelope],
    forced_side: Option<SlurSide>,
    params: &SlurArchParams,
    break_role: SlurBreakRole,
) -> Result<SlurLayoutResult, SlurLayoutError> {
    validate_params(params)?;
    validate_anchor(start, "起点锚点")?;
    validate_anchor(end, "终点锚点")?;
    if start.system_index != end.system_index {
        return Err(SlurLayoutError::new("单行布局要求起止锚点位于同一行谱表"));
    }
    if end.x_sp <= start.x_sp {
        return Err(SlurLayoutError::new("终点横向坐标必须大于起点横向坐标"));
    }
    for obstacle in obstacles {
        validate_obstacle(obstacle)?;
    }

    let side = select_slur_side(start, end, forced_side);
    let start_pt = compute_anchor_point(start, side, params);
    let end_pt = compute_anchor_point(end, side, params);
    let span = end_pt.0 - start_pt.0;
    let arch_height = map_span_to_arch_height(span, params)?;

    let mut collided_ids = BTreeSet::new();
    let mut kind_hit_counts = BTreeMap::new();
    let (curve, resolved) = resolve_segment(
        start_pt,
        end_pt,
        side,
        arch_height,
        obstacles,
        params,
        break_role,
        start.system_index,
        &mut collided_ids,
        &mut kind_hit_counts,
    );

    Ok(SlurLayoutResult {
        side,
        segments: vec![curve],
        collided_ids,
        kind_hit_counts,
        resolved,
    })
}

pub fn layout_slur_with_system_breaks(
    start: &AnchorSpec,
    end: &AnchorSpec,
    system_right_edges_sp: &BTreeMap<usize, f64>,
    system_left_edges_sp: &BTreeMap<usize, f64>,
    obstacles: &[ObstacleEnvelope],
    forced_side: Option<SlurSide>,
    params: &SlurArchParams,
) -> Result<SlurLayoutResult, SlurLayoutError> {
    validate_params(params)?;
    validate_anchor(start, "起点锚点")?;
    validate_anchor(end, "终点锚点")?;
    for obstacle in obstacles {
        validate_obstacle(obstacle)?;
    }

    if end.system_index < start.system_index {
        return Err(SlurLayoutError::new("终点行号不得小于起点行号"));
    }
    if start.system_index == end.system_index {
        return layout_single_system_slur(
            start,
            end,
            obstacles,
            forced_side,
            params,
            SlurBreakRole::Single,
        );
    }

    let side = select_slur_side(start, end, forced_side);
    let start_pt = compute_anchor_point(start, side, params);
    let end_pt = compute_anchor_point(end, side, params);

    let mut segments = Vec::new();
    let mut collided_ids = BTreeSet::new();
    let mut kind_hit_counts = BTreeMap::new();
    let mut all_resolved = true;

    for sys in start.system_index..=end.system_index {
        let (seg_start, seg_end, role) = if sys == start.system_index {
            let right_edge = *system_right_edges_sp
                .get(&sys)
                .ok_or_else(|| SlurLayoutError::new(format!("缺少第 {sys} 行右边界坐标")))?;
            if !right_edge.is_finite() {
                return Err(SlurLayoutError::new(format!("第 {sys} 行右边界坐标无效")));
            }
            let target_x = (right_edge + params.break_tail_extension_sp)
                .max(start_pt.0 + params.break_min_half_span_sp);
            (start_pt, (target_x, start_pt.1), SlurBreakRole::StartHalf)
        } else if sys == end.system_index {
            let left_edge = *system_left_edges_sp
                .get(&sys)
                .ok_or_else(|| SlurLayoutError::new(format!("缺少第 {sys} 行左边界坐标")))?;
            if !left_edge.is_finite() {
                return Err(SlurLayoutError::new(format!("第 {sys} 行左边界坐标无效")));
            }
            let origin_x = (left_edge - params.break_head_lead_sp)
                .min(end_pt.0 - params.break_min_half_span_sp);
            ((origin_x, end_pt.1), end_pt, SlurBreakRole::EndHalf)
        } else {
            let left_edge = *system_left_edges_sp
                .get(&sys)
                .ok_or_else(|| SlurLayoutError::new(format!("缺少第 {sys} 行左边界坐标")))?;
            let right_edge = *system_right_edges_sp
                .get(&sys)
                .ok_or_else(|| SlurLayoutError::new(format!("缺少第 {sys} 行右边界坐标")))?;
            if !left_edge.is_finite() || !right_edge.is_finite() || right_edge <= left_edge {
                return Err(SlurLayoutError::new(format!("第 {sys} 行左右边界坐标无效")));
            }
            let origin_x = left_edge - params.break_head_lead_sp;
            let target_x = right_edge + params.break_tail_extension_sp;
            let mid_y = (start_pt.1 + end_pt.1) * 0.5;
            (
                (origin_x, mid_y),
                (target_x, mid_y),
                SlurBreakRole::MiddleSpan,
            )
        };

        let seg_span = seg_end.0 - seg_start.0;
        let base_height = (map_span_to_arch_height(seg_span, params)? * params.break_height_ratio)
            .clamp(params.min_height_sp, params.max_height_sp);
        let (curve, ok) = resolve_segment(
            seg_start,
            seg_end,
            side,
            base_height,
            obstacles,
            params,
            role,
            sys,
            &mut collided_ids,
            &mut kind_hit_counts,
        );
        if !ok {
            all_resolved = false;
        }
        segments.push(curve);
    }

    Ok(SlurLayoutResult {
        side,
        segments,
        collided_ids,
        kind_hit_counts,
        resolved: all_resolved,
    })
}

#[cfg(test)]
mod tests;
