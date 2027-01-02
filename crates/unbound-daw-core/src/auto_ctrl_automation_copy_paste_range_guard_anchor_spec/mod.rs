use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardInterpolation {
    Linear,
    Hold,
    Exponential,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardAnchorRole {
    CopyStart,
    CopyEnd,
    PrePasteStart,
    PasteStart,
    PasteEnd,
    PostPasteEnd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub curve: GuardInterpolation,
    pub is_guard: bool,
    pub role: Option<GuardAnchorRole>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl AutomationRange {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_inclusive(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuardInsertionPolicy {
    pub guard_offset_ticks: u64,
    pub value_epsilon: f64,
    pub deduplicate_existing_within_offset: bool,
    pub preserve_boundary_step: bool,
    pub clamp_min: f64,
    pub clamp_max: f64,
    pub max_guard_points_per_paste: usize,
}

impl Default for GuardInsertionPolicy {
    fn default() -> Self {
        Self {
            guard_offset_ticks: 1,
            value_epsilon: 1.0e-6,
            deduplicate_existing_within_offset: true,
            preserve_boundary_step: true,
            clamp_min: 0.0,
            clamp_max: 1.0,
            max_guard_points_per_paste: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelativeAutomationPoint {
    pub offset_tick: u64,
    pub value: f64,
    pub curve: GuardInterpolation,
    pub is_guard: bool,
    pub role: Option<GuardAnchorRole>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopyRangePayload {
    pub source_lane_id: u64,
    pub source_range: AutomationRange,
    pub start_boundary_value: f64,
    pub end_boundary_value: f64,
    pub start_curve: GuardInterpolation,
    pub end_curve: GuardInterpolation,
    pub relative_points: Vec<RelativeAutomationPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardAnchorPlan {
    pub paste_range: AutomationRange,
    pub pre_paste_guard: Option<AutomationPoint>,
    pub start_edge_guard: Option<AutomationPoint>,
    pub end_edge_guard: Option<AutomationPoint>,
    pub post_paste_guard: Option<AutomationPoint>,
    pub skipped_redundant_count: usize,
}

impl GuardAnchorPlan {
    pub fn planned_points(&self) -> Vec<AutomationPoint> {
        let mut out = Vec::new();
        if let Some(p) = self.pre_paste_guard {
            out.push(p);
        }
        if let Some(p) = self.start_edge_guard {
            out.push(p);
        }
        if let Some(p) = self.end_edge_guard {
            out.push(p);
        }
        if let Some(p) = self.post_paste_guard {
            out.push(p);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangePasteOutcome {
    pub lane_id: u64,
    pub paste_range: AutomationRange,
    pub points: Vec<AutomationPoint>,
    pub inserted_guards: Vec<AutomationPoint>,
    pub skipped_redundant_guards: usize,
    pub overwritten_points: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RangeGuardSpecError {
    InvalidRange { start_tick: u64, end_tick: u64 },
    InvalidPolicy(String),
    NonFiniteValue,
    ValueOutOfBounds { value: f64, min: f64, max: f64 },
    EmptySourcePoints,
    GuardOffsetOverflow,
    TargetTickOverflow,
    PayloadRangeMismatch,
    GuardLimitExceeded { planned: usize, limit: usize },
    LaneMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for RangeGuardSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "自动化区间无效：起点 {start_tick} 必须严格小于终点 {end_tick}"
                )
            }
            Self::InvalidPolicy(msg) => write!(f, "护栏插入策略无效：{msg}"),
            Self::NonFiniteValue => write!(f, "自动化控制点数值必须为有限实数"),
            Self::ValueOutOfBounds { value, min, max } => {
                write!(f, "自动化控制点数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::EmptySourcePoints => write!(f, "源自动化通道为空，无法采样边界护栏值"),
            Self::GuardOffsetOverflow => write!(f, "护栏锚点偏移时刻计算发生整数溢出"),
            Self::TargetTickOverflow => write!(f, "粘贴目标区间时刻计算发生整数溢出"),
            Self::PayloadRangeMismatch => write!(f, "复制载荷中的相对偏移超出源区间长度"),
            Self::GuardLimitExceeded { planned, limit } => {
                write!(f, "计划插入护栏锚点数量 {planned} 超过单次粘贴上限 {limit}")
            }
            Self::LaneMismatch { expected, actual } => {
                write!(f, "自动化通道编号不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for RangeGuardSpecError {}

pub fn validate_range(range: AutomationRange) -> Result<(), RangeGuardSpecError> {
    if range.start_tick >= range.end_tick {
        return Err(RangeGuardSpecError::InvalidRange {
            start_tick: range.start_tick,
            end_tick: range.end_tick,
        });
    }
    Ok(())
}

pub fn validate_policy(policy: &GuardInsertionPolicy) -> Result<(), RangeGuardSpecError> {
    if policy.guard_offset_ticks == 0 {
        return Err(RangeGuardSpecError::InvalidPolicy(String::from(
            "护栏偏移量必须大于零",
        )));
    }
    if !policy.value_epsilon.is_finite() || policy.value_epsilon < 0.0 {
        return Err(RangeGuardSpecError::InvalidPolicy(String::from(
            "数值容差必须为非负有限实数",
        )));
    }
    if !policy.clamp_min.is_finite() || !policy.clamp_max.is_finite() {
        return Err(RangeGuardSpecError::InvalidPolicy(String::from(
            "数值上下界必须为有限实数",
        )));
    }
    if policy.clamp_min >= policy.clamp_max {
        return Err(RangeGuardSpecError::InvalidPolicy(String::from(
            "数值下界必须严格小于上界",
        )));
    }
    if policy.max_guard_points_per_paste < 4 {
        return Err(RangeGuardSpecError::InvalidPolicy(String::from(
            "单次粘贴护栏上限至少为四个锚点",
        )));
    }
    Ok(())
}

fn validate_point_value(
    value: f64,
    policy: &GuardInsertionPolicy,
) -> Result<f64, RangeGuardSpecError> {
    if !value.is_finite() {
        return Err(RangeGuardSpecError::NonFiniteValue);
    }
    if value < policy.clamp_min || value > policy.clamp_max {
        return Err(RangeGuardSpecError::ValueOutOfBounds {
            value,
            min: policy.clamp_min,
            max: policy.clamp_max,
        });
    }
    Ok(value)
}

fn normalize_and_validate_points(
    points: &[AutomationPoint],
    policy: &GuardInsertionPolicy,
) -> Result<Vec<AutomationPoint>, RangeGuardSpecError> {
    let mut normalized = Vec::with_capacity(points.len());
    for pt in points {
        let _ = validate_point_value(pt.value, policy)?;
        normalized.push(*pt);
    }
    normalized.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.is_guard.cmp(&b.is_guard))
    });
    Ok(normalized)
}

fn interpolate_value(left: AutomationPoint, right: AutomationPoint, tick: u64) -> f64 {
    if right.tick <= left.tick || tick <= left.tick {
        return left.value;
    }
    if tick >= right.tick {
        return right.value;
    }
    let span = (right.tick - left.tick) as f64;
    let t = (tick - left.tick) as f64 / span;
    match left.curve {
        GuardInterpolation::Hold => left.value,
        GuardInterpolation::Linear => left.value + (right.value - left.value) * t,
        GuardInterpolation::SmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            left.value + (right.value - left.value) * s
        }
        GuardInterpolation::Exponential => {
            let shaped = t * t;
            left.value + (right.value - left.value) * shaped
        }
    }
}

pub fn sample_lane_value_at(
    points: &[AutomationPoint],
    tick: u64,
    policy: &GuardInsertionPolicy,
) -> Result<(f64, GuardInterpolation), RangeGuardSpecError> {
    validate_policy(policy)?;
    let sorted = normalize_and_validate_points(points, policy)?;
    let Some(first) = sorted.first().copied() else {
        return Err(RangeGuardSpecError::EmptySourcePoints);
    };
    if tick <= first.tick {
        return Ok((first.value, first.curve));
    }
    let Some(last) = sorted.last().copied() else {
        return Err(RangeGuardSpecError::EmptySourcePoints);
    };
    if tick >= last.tick {
        return Ok((last.value, last.curve));
    }

    let mut exact: Option<AutomationPoint> = None;
    for pt in &sorted {
        if pt.tick == tick {
            exact = Some(*pt);
        }
    }
    if let Some(pt) = exact {
        return Ok((pt.value, pt.curve));
    }

    let mut left = first;
    let mut right = last;
    for pt in &sorted {
        if pt.tick < tick {
            left = *pt;
        } else if pt.tick > tick {
            right = *pt;
            break;
        }
    }
    let value = interpolate_value(left, right, tick).clamp(policy.clamp_min, policy.clamp_max);
    Ok((value, left.curve))
}

pub fn copy_automation_range(
    source_lane_id: u64,
    points: &[AutomationPoint],
    source_range: AutomationRange,
    policy: &GuardInsertionPolicy,
) -> Result<CopyRangePayload, RangeGuardSpecError> {
    validate_policy(policy)?;
    validate_range(source_range)?;
    let sorted = normalize_and_validate_points(points, policy)?;
    if sorted.is_empty() {
        return Err(RangeGuardSpecError::EmptySourcePoints);
    }

    let (start_boundary_value, start_curve) =
        sample_lane_value_at(&sorted, source_range.start_tick, policy)?;
    let (end_boundary_value, end_curve) =
        sample_lane_value_at(&sorted, source_range.end_tick, policy)?;

    let mut relative_points = Vec::new();
    let mut has_start_anchor = false;
    let mut has_end_anchor = false;

    for pt in sorted {
        if source_range.contains_inclusive(pt.tick) {
            let offset_tick = pt.tick - source_range.start_tick;
            if offset_tick == 0 {
                has_start_anchor = true;
            }
            if pt.tick == source_range.end_tick {
                has_end_anchor = true;
            }
            relative_points.push(RelativeAutomationPoint {
                offset_tick,
                value: pt.value,
                curve: pt.curve,
                is_guard: pt.is_guard,
                role: pt.role,
            });
        }
    }

    if !has_start_anchor {
        relative_points.push(RelativeAutomationPoint {
            offset_tick: 0,
            value: start_boundary_value,
            curve: start_curve,
            is_guard: true,
            role: Some(GuardAnchorRole::CopyStart),
        });
    }
    if !has_end_anchor {
        relative_points.push(RelativeAutomationPoint {
            offset_tick: source_range.duration_ticks(),
            value: end_boundary_value,
            curve: end_curve,
            is_guard: true,
            role: Some(GuardAnchorRole::CopyEnd),
        });
    }

    relative_points.sort_by(|a, b| {
        a.offset_tick
            .cmp(&b.offset_tick)
            .then_with(|| a.is_guard.cmp(&b.is_guard))
    });

    Ok(CopyRangePayload {
        source_lane_id,
        source_range,
        start_boundary_value,
        end_boundary_value,
        start_curve,
        end_curve,
        relative_points,
    })
}

fn validate_payload(
    payload: &CopyRangePayload,
    policy: &GuardInsertionPolicy,
) -> Result<(), RangeGuardSpecError> {
    validate_range(payload.source_range)?;
    let _ = validate_point_value(payload.start_boundary_value, policy)?;
    let _ = validate_point_value(payload.end_boundary_value, policy)?;
    let duration = payload.source_range.duration_ticks();
    for pt in &payload.relative_points {
        let _ = validate_point_value(pt.value, policy)?;
        if pt.offset_tick > duration {
            return Err(RangeGuardSpecError::PayloadRangeMismatch);
        }
    }
    Ok(())
}

fn has_equivalent_point(
    points: &[AutomationPoint],
    tick: u64,
    value: f64,
    policy: &GuardInsertionPolicy,
) -> bool {
    points
        .iter()
        .any(|pt| pt.tick == tick && (pt.value - value).abs() <= policy.value_epsilon)
}

pub fn plan_paste_guard_anchors(
    target_lane_id: u64,
    target_points: &[AutomationPoint],
    target_start_tick: u64,
    payload: &CopyRangePayload,
    policy: &GuardInsertionPolicy,
    require_same_lane: bool,
) -> Result<GuardAnchorPlan, RangeGuardSpecError> {
    validate_policy(policy)?;
    validate_payload(payload, policy)?;
    if require_same_lane && target_lane_id != payload.source_lane_id {
        return Err(RangeGuardSpecError::LaneMismatch {
            expected: payload.source_lane_id,
            actual: target_lane_id,
        });
    }

    let sorted = normalize_and_validate_points(target_points, policy)?;
    let duration = payload.source_range.duration_ticks();
    let target_end_tick = target_start_tick
        .checked_add(duration)
        .ok_or(RangeGuardSpecError::TargetTickOverflow)?;
    let paste_range = AutomationRange {
        start_tick: target_start_tick,
        end_tick: target_end_tick,
    };

    let mut skipped_redundant_count = 0usize;

    let pre_paste_guard = if target_start_tick >= policy.guard_offset_ticks && !sorted.is_empty() {
        let pre_tick = target_start_tick - policy.guard_offset_ticks;
        let (pre_val, pre_curve) = sample_lane_value_at(&sorted, pre_tick, policy)?;
        let need_guard = policy.preserve_boundary_step
            || (pre_val - payload.start_boundary_value).abs() > policy.value_epsilon;
        if !need_guard
            || (policy.deduplicate_existing_within_offset
                && has_equivalent_point(&sorted, pre_tick, pre_val, policy))
        {
            skipped_redundant_count += 1;
            None
        } else {
            Some(AutomationPoint {
                tick: pre_tick,
                value: pre_val,
                curve: pre_curve,
                is_guard: true,
                role: Some(GuardAnchorRole::PrePasteStart),
            })
        }
    } else {
        skipped_redundant_count += 1;
        None
    };

    let start_edge_guard = Some(AutomationPoint {
        tick: target_start_tick,
        value: payload.start_boundary_value,
        curve: payload.start_curve,
        is_guard: true,
        role: Some(GuardAnchorRole::PasteStart),
    });

    let end_edge_guard = Some(AutomationPoint {
        tick: target_end_tick,
        value: payload.end_boundary_value,
        curve: payload.end_curve,
        is_guard: true,
        role: Some(GuardAnchorRole::PasteEnd),
    });

    let post_paste_guard = if !sorted.is_empty() {
        let post_tick = target_end_tick
            .checked_add(policy.guard_offset_ticks)
            .ok_or(RangeGuardSpecError::GuardOffsetOverflow)?;
        let (post_val, post_curve) = sample_lane_value_at(&sorted, post_tick, policy)?;
        let need_guard = policy.preserve_boundary_step
            || (post_val - payload.end_boundary_value).abs() > policy.value_epsilon;
        if !need_guard
            || (policy.deduplicate_existing_within_offset
                && has_equivalent_point(&sorted, post_tick, post_val, policy))
        {
            skipped_redundant_count += 1;
            None
        } else {
            Some(AutomationPoint {
                tick: post_tick,
                value: post_val,
                curve: post_curve,
                is_guard: true,
                role: Some(GuardAnchorRole::PostPasteEnd),
            })
        }
    } else {
        skipped_redundant_count += 1;
        None
    };

    let plan = GuardAnchorPlan {
        paste_range,
        pre_paste_guard,
        start_edge_guard,
        end_edge_guard,
        post_paste_guard,
        skipped_redundant_count,
    };

    let planned = plan.planned_points().len();
    if planned > policy.max_guard_points_per_paste {
        return Err(RangeGuardSpecError::GuardLimitExceeded {
            planned,
            limit: policy.max_guard_points_per_paste,
        });
    }

    Ok(plan)
}

pub fn paste_automation_range_with_guards(
    target_lane_id: u64,
    target_points: &[AutomationPoint],
    target_start_tick: u64,
    payload: &CopyRangePayload,
    policy: &GuardInsertionPolicy,
    require_same_lane: bool,
) -> Result<RangePasteOutcome, RangeGuardSpecError> {
    let plan = plan_paste_guard_anchors(
        target_lane_id,
        target_points,
        target_start_tick,
        payload,
        policy,
        require_same_lane,
    )?;

    let sorted = normalize_and_validate_points(target_points, policy)?;
    let mut merged = Vec::new();
    let mut overwritten_points = 0usize;

    for pt in sorted {
        if plan.paste_range.contains_inclusive(pt.tick) {
            overwritten_points += 1;
        } else {
            merged.push(pt);
        }
    }

    let mut inserted_guards = Vec::new();
    if let Some(g) = plan.pre_paste_guard {
        merged.push(g);
        inserted_guards.push(g);
    }
    if let Some(g) = plan.post_paste_guard {
        merged.push(g);
        inserted_guards.push(g);
    }

    let mut has_start = false;
    let mut has_end = false;
    for rel in &payload.relative_points {
        let abs_tick = target_start_tick
            .checked_add(rel.offset_tick)
            .ok_or(RangeGuardSpecError::TargetTickOverflow)?;
        if abs_tick == plan.paste_range.start_tick {
            has_start = true;
        }
        if abs_tick == plan.paste_range.end_tick {
            has_end = true;
        }
        merged.push(AutomationPoint {
            tick: abs_tick,
            value: rel.value,
            curve: rel.curve,
            is_guard: rel.is_guard,
            role: rel.role,
        });
    }

    if !has_start && let Some(g) = plan.start_edge_guard {
        merged.push(g);
        inserted_guards.push(g);
    }
    if !has_end && let Some(g) = plan.end_edge_guard {
        merged.push(g);
        inserted_guards.push(g);
    }

    merged.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.is_guard.cmp(&b.is_guard))
    });

    Ok(RangePasteOutcome {
        lane_id: target_lane_id,
        paste_range: plan.paste_range,
        points: merged,
        inserted_guards,
        skipped_redundant_guards: plan.skipped_redundant_count,
        overwritten_points,
    })
}

pub fn build_lane_guard_index(
    points: &[AutomationPoint],
) -> BTreeMap<u64, BTreeSet<GuardAnchorRole>> {
    let mut index: BTreeMap<u64, BTreeSet<GuardAnchorRole>> = BTreeMap::new();
    for pt in points {
        if pt.is_guard
            && let Some(role) = pt.role
        {
            index.entry(pt.tick).or_default().insert(role);
        }
    }
    index
}

pub fn verify_outer_lane_preservation(
    before: &[AutomationPoint],
    after: &[AutomationPoint],
    paste_range: AutomationRange,
    policy: &GuardInsertionPolicy,
) -> Result<bool, RangeGuardSpecError> {
    validate_policy(policy)?;
    validate_range(paste_range)?;
    if before.is_empty() || after.is_empty() {
        return Err(RangeGuardSpecError::EmptySourcePoints);
    }

    let check_ticks = [
        paste_range
            .start_tick
            .saturating_sub(policy.guard_offset_ticks),
        paste_range
            .end_tick
            .saturating_add(policy.guard_offset_ticks),
    ];

    for tick in check_ticks {
        if tick == paste_range.start_tick || tick == paste_range.end_tick {
            continue;
        }
        let (v_before, _) = sample_lane_value_at(before, tick, policy)?;
        let (v_after, _) = sample_lane_value_at(after, tick, policy)?;
        if (v_before - v_after).abs() > policy.value_epsilon {
            return Ok(false);
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests;
