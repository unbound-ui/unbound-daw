use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const EPSILON: f64 = 1e-12;
const MIN_TIME_SPAN_EPS: f64 = 1e-9;
const DEFAULT_DP_TOLERANCE: f64 = 0.005;
const DEFAULT_VW_AREA_THRESHOLD: f64 = 0.0005;
const DEFAULT_BEZIER_MAX_ERROR: f64 = 0.005;
const DEFAULT_EXTREMA_PROMINENCE: f64 = 0.001;
const DEFAULT_INFLECTION_CURVATURE: f64 = 0.05;
const DEFAULT_STEP_JUMP_VALUE: f64 = 0.15;
const DEFAULT_STEP_MAX_DELTA_TICKS: u64 = 2;
const DEFAULT_REPARAM_ITERATIONS: usize = 6;
const DEFAULT_AUDIT_SUBDIVISIONS: usize = 8;
const BEZIER_TIME_SOLVE_TOLERANCE: f64 = 1e-10;
const POINT_STORAGE_BYTES: usize = 24;
const BEZIER_SEGMENT_STORAGE_BYTES: usize = 56;

#[derive(Debug, Clone, PartialEq)]
pub enum ThinningError {
    EmptyInput,
    NonFiniteValue {
        index: usize,
    },
    NonMonotonicTime {
        index: usize,
        prev_tick: u64,
        current_tick: u64,
    },
    ExcessiveCoincidentPoints {
        tick: u64,
        count: usize,
    },
    InvalidTolerance {
        value: f64,
    },
    InvalidAreaThreshold {
        value: f64,
    },
    InvalidMaxOutputPoints {
        requested: usize,
        minimum_required: usize,
    },
    InvalidSelectionRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidBezierErrorBound {
        value: f64,
    },
    InvalidFeatureThreshold {
        field_zh: &'static str,
        value: f64,
    },
    InvalidAuditSubdivisions {
        value: usize,
    },
    ReversibilityMismatch {
        index: usize,
    },
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "自动化包络断点序列为空，无法执行抽稀与拟合"),
            Self::NonFiniteValue { index } => {
                write!(f, "第 {} 个断点包含非有限数值，无法参与抽稀计算", index)
            }
            Self::NonMonotonicTime {
                index,
                prev_tick,
                current_tick,
            } => write!(
                f,
                "第 {} 个断点时间倒退：前序刻点 {} 大于当前刻点 {}",
                index, prev_tick, current_tick
            ),
            Self::ExcessiveCoincidentPoints { tick, count } => write!(
                f,
                "刻点 {} 处存在 {} 个重叠断点，单刻点最多仅允许两个断点表示阶跃跳变",
                tick, count
            ),
            Self::InvalidTolerance { value } => {
                write!(f, "垂直偏差容差无效：{}，必须为非负有限实数", value)
            }
            Self::InvalidAreaThreshold { value } => {
                write!(f, "有效面积阈值无效：{}，必须为非负有限实数", value)
            }
            Self::InvalidMaxOutputPoints {
                requested,
                minimum_required,
            } => write!(
                f,
                "目标最大保留点数 {} 小于受保护关键点下限 {}",
                requested, minimum_required
            ),
            Self::InvalidSelectionRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "选区时间范围无效：起始刻点 {} 大于结束刻点 {}",
                start_tick, end_tick
            ),
            Self::InvalidBezierErrorBound { value } => {
                write!(f, "三次贝塞尔拟合误差上限无效：{}，必须为正有限实数", value)
            }
            Self::InvalidFeatureThreshold { field_zh, value } => {
                write!(
                    f,
                    "特征保护参数「{}」无效：{}，必须为非负有限实数",
                    field_zh, value
                )
            }
            Self::InvalidAuditSubdivisions { value } => {
                write!(f, "误差审计每段细分采样数无效：{}，至少需要 1", value)
            }
            Self::ReversibilityMismatch { index } => {
                write!(
                    f,
                    "可逆快照还原校验失败：第 {} 个断点与原始序列不一致",
                    index
                )
            }
        }
    }
}

impl std::error::Error for ThinningError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub locked: bool,
}

impl AutomationPoint {
    pub fn new(tick: u64, value: f64) -> Self {
        Self {
            tick,
            value,
            locked: false,
        }
    }

    pub fn locked(tick: u64, value: f64) -> Self {
        Self {
            tick,
            value,
            locked: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectedFeatureKind {
    Endpoint,
    UserLocked,
    LocalMaximum,
    LocalMinimum,
    InflectionPoint,
    StepDiscontinuity,
}

impl ProtectedFeatureKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Endpoint => "首尾端点",
            Self::UserLocked => "用户锁定点",
            Self::LocalMaximum => "局部极大值",
            Self::LocalMinimum => "局部极小值",
            Self::InflectionPoint => "曲率拐点",
            Self::StepDiscontinuity => "阶跃跳变边界",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatureProtectionPolicy {
    pub protect_endpoints: bool,
    pub protect_user_locked: bool,
    pub protect_local_extrema: bool,
    pub extrema_prominence_threshold: f64,
    pub protect_inflection_points: bool,
    pub inflection_curvature_threshold: f64,
    pub protect_step_discontinuities: bool,
    pub step_jump_value_threshold: f64,
    pub step_max_delta_ticks: u64,
}

impl Default for FeatureProtectionPolicy {
    fn default() -> Self {
        Self {
            protect_endpoints: true,
            protect_user_locked: true,
            protect_local_extrema: true,
            extrema_prominence_threshold: DEFAULT_EXTREMA_PROMINENCE,
            protect_inflection_points: true,
            inflection_curvature_threshold: DEFAULT_INFLECTION_CURVATURE,
            protect_step_discontinuities: true,
            step_jump_value_threshold: DEFAULT_STEP_JUMP_VALUE,
            step_max_delta_ticks: DEFAULT_STEP_MAX_DELTA_TICKS,
        }
    }
}

impl FeatureProtectionPolicy {
    pub fn strict() -> Self {
        Self {
            protect_endpoints: true,
            protect_user_locked: true,
            protect_local_extrema: true,
            extrema_prominence_threshold: 0.0005,
            protect_inflection_points: true,
            inflection_curvature_threshold: 0.02,
            protect_step_discontinuities: true,
            step_jump_value_threshold: 0.08,
            step_max_delta_ticks: 4,
        }
    }

    pub fn minimal() -> Self {
        Self {
            protect_endpoints: true,
            protect_user_locked: true,
            protect_local_extrema: false,
            extrema_prominence_threshold: DEFAULT_EXTREMA_PROMINENCE,
            protect_inflection_points: false,
            inflection_curvature_threshold: DEFAULT_INFLECTION_CURVATURE,
            protect_step_discontinuities: true,
            step_jump_value_threshold: DEFAULT_STEP_JUMP_VALUE,
            step_max_delta_ticks: DEFAULT_STEP_MAX_DELTA_TICKS,
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.extrema_prominence_threshold.is_finite() || self.extrema_prominence_threshold < 0.0
        {
            return Err(ThinningError::InvalidFeatureThreshold {
                field_zh: "极值显著度阈值",
                value: self.extrema_prominence_threshold,
            });
        }
        if !self.inflection_curvature_threshold.is_finite()
            || self.inflection_curvature_threshold < 0.0
        {
            return Err(ThinningError::InvalidFeatureThreshold {
                field_zh: "拐点曲率阈值",
                value: self.inflection_curvature_threshold,
            });
        }
        if !self.step_jump_value_threshold.is_finite() || self.step_jump_value_threshold < 0.0 {
            return Err(ThinningError::InvalidFeatureThreshold {
                field_zh: "阶跃跳变幅度阈值",
                value: self.step_jump_value_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMetric {
    VerticalValueDeviation,
    NormalizedPerpendicularDistance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningAlgorithm {
    DouglasPeucker,
    VisvalingamWhyatt,
    HybridDpThenVw,
}

impl ThinningAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DouglasPeucker => "道格拉斯-普克垂直偏差抽稀",
            Self::VisvalingamWhyatt => "维斯瓦林甘-怀亚特有效面积减点",
            Self::HybridDpThenVw => "双阶段混合抽稀与面积精减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl SelectionRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, ThinningError> {
        if start_tick > end_tick {
            return Err(ThinningError::InvalidSelectionRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn contains(self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinningConfig {
    pub algorithm: ThinningAlgorithm,
    pub distance_metric: DistanceMetric,
    pub dp_tolerance: f64,
    pub vw_area_threshold: f64,
    pub max_output_points: Option<usize>,
    pub selection: Option<SelectionRange>,
    pub protection: FeatureProtectionPolicy,
    pub fit_bezier: bool,
    pub bezier_max_error: f64,
    pub bezier_reparam_iterations: usize,
    pub audit_subdivisions_per_segment: usize,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            algorithm: ThinningAlgorithm::DouglasPeucker,
            distance_metric: DistanceMetric::VerticalValueDeviation,
            dp_tolerance: DEFAULT_DP_TOLERANCE,
            vw_area_threshold: DEFAULT_VW_AREA_THRESHOLD,
            max_output_points: None,
            selection: None,
            protection: FeatureProtectionPolicy::default(),
            fit_bezier: true,
            bezier_max_error: DEFAULT_BEZIER_MAX_ERROR,
            bezier_reparam_iterations: DEFAULT_REPARAM_ITERATIONS,
            audit_subdivisions_per_segment: DEFAULT_AUDIT_SUBDIVISIONS,
        }
    }
}

impl ThinningConfig {
    pub fn gentle() -> Self {
        Self {
            dp_tolerance: 0.002,
            vw_area_threshold: 0.0001,
            bezier_max_error: 0.002,
            protection: FeatureProtectionPolicy::strict(),
            ..Self::default()
        }
    }

    pub fn balanced() -> Self {
        Self {
            algorithm: ThinningAlgorithm::HybridDpThenVw,
            dp_tolerance: 0.006,
            vw_area_threshold: 0.0006,
            bezier_max_error: 0.006,
            ..Self::default()
        }
    }

    pub fn aggressive() -> Self {
        Self {
            algorithm: ThinningAlgorithm::HybridDpThenVw,
            dp_tolerance: 0.02,
            vw_area_threshold: 0.003,
            bezier_max_error: 0.015,
            protection: FeatureProtectionPolicy::minimal(),
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.dp_tolerance.is_finite() || self.dp_tolerance < 0.0 {
            return Err(ThinningError::InvalidTolerance {
                value: self.dp_tolerance,
            });
        }
        if !self.vw_area_threshold.is_finite() || self.vw_area_threshold < 0.0 {
            return Err(ThinningError::InvalidAreaThreshold {
                value: self.vw_area_threshold,
            });
        }
        if let Some(range) = self.selection {
            if range.start_tick > range.end_tick {
                return Err(ThinningError::InvalidSelectionRange {
                    start_tick: range.start_tick,
                    end_tick: range.end_tick,
                });
            }
        }
        if self.fit_bezier && (!self.bezier_max_error.is_finite() || self.bezier_max_error <= 0.0) {
            return Err(ThinningError::InvalidBezierErrorBound {
                value: self.bezier_max_error,
            });
        }
        if self.audit_subdivisions_per_segment == 0 {
            return Err(ThinningError::InvalidAuditSubdivisions { value: 0 });
        }
        self.protection.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierPoint {
    pub tick: f64,
    pub value: f64,
}

impl CubicBezierPoint {
    pub fn new(tick: f64, value: f64) -> Self {
        Self { tick, value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveSegmentKind {
    Step {
        hold_value: f64,
        next_value: f64,
    },
    Linear {
        start_value: f64,
        end_value: f64,
    },
    CubicBezier {
        p0: CubicBezierPoint,
        p1: CubicBezierPoint,
        p2: CubicBezierPoint,
        p3: CubicBezierPoint,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittedCurveSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_start_index: usize,
    pub source_end_index: usize,
    pub kind: CurveSegmentKind,
    pub max_fit_error: f64,
    pub rms_fit_error: f64,
}

impl FittedCurveSegment {
    pub fn evaluate_at_tick(&self, tick: f64) -> f64 {
        match self.kind {
            CurveSegmentKind::Step {
                hold_value,
                next_value,
            } => {
                if tick >= self.end_tick as f64 {
                    next_value
                } else {
                    hold_value
                }
            }
            CurveSegmentKind::Linear {
                start_value,
                end_value,
            } => {
                let t0 = self.start_tick as f64;
                let t1 = self.end_tick as f64;
                let span = t1 - t0;
                if span <= MIN_TIME_SPAN_EPS {
                    return end_value;
                }
                let ratio = ((tick - t0) / span).clamp(0.0, 1.0);
                start_value + (end_value - start_value) * ratio
            }
            CurveSegmentKind::CubicBezier { p0, p1, p2, p3 } => {
                let u = solve_bezier_parameter_for_tick(p0.tick, p1.tick, p2.tick, p3.tick, tick);
                eval_cubic_1d(p0.value, p1.value, p2.value, p3.value, u)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentErrorAudit {
    pub segment_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub sample_count: usize,
    pub l_inf_error: f64,
    pub rmse: f64,
    pub mae: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorAuditReport {
    pub sample_count: usize,
    pub l_inf_error: f64,
    pub rmse: f64,
    pub mae: f64,
    pub worst_error_tick: u64,
    pub worst_error_point_index: usize,
    pub tolerance_bound: f64,
    pub within_tolerance: bool,
    pub protected_features_preserved: bool,
    pub per_segment_audits: Vec<SegmentErrorAudit>,
}

impl ErrorAuditReport {
    pub fn summary_zh(&self) -> String {
        let status = if self.within_tolerance && self.protected_features_preserved {
            "合规通过"
        } else {
            "超出容差或特征受损"
        };
        format!(
            "误差审计{}：采样 {} 点，最大误差 {:.6}（刻点 {}），均方根误差 {:.6}，平均绝对误差 {:.6}，容差上限 {:.6}",
            status,
            self.sample_count,
            self.l_inf_error,
            self.worst_error_tick,
            self.rmse,
            self.mae,
            self.tolerance_bound
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompressionStats {
    pub original_point_count: usize,
    pub thinned_point_count: usize,
    pub removed_point_count: usize,
    pub protected_point_count: usize,
    pub bezier_segment_count: usize,
    pub point_reduction_ratio: f64,
    pub compression_factor: f64,
    pub estimated_original_bytes: usize,
    pub estimated_thinned_bytes: usize,
    pub estimated_bezier_bytes: usize,
    pub byte_compression_ratio: f64,
}

impl CompressionStats {
    pub fn summary_zh(&self) -> String {
        format!(
            "压缩统计：原始 {} 点 -> 保留 {} 点（减点率 {:.2}%，压缩倍数 {:.2}x，受保护 {} 点，贝塞尔段 {} 段，字节压缩率 {:.2}%）",
            self.original_point_count,
            self.thinned_point_count,
            self.point_reduction_ratio * 100.0,
            self.compression_factor,
            self.protected_point_count,
            self.bezier_segment_count,
            self.byte_compression_ratio * 100.0
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReversibleThinningSnapshot {
    pub original_count: usize,
    pub kept_indices: Vec<usize>,
    pub removed_points: BTreeMap<usize, AutomationPoint>,
    pub protected_features: BTreeMap<usize, BTreeSet<ProtectedFeatureKind>>,
}

impl ReversibleThinningSnapshot {
    pub fn restore_original(
        &self,
        thinned_points: &[AutomationPoint],
    ) -> Result<Vec<AutomationPoint>, ThinningError> {
        if thinned_points.len() != self.kept_indices.len() {
            return Err(ThinningError::ReversibilityMismatch { index: 0 });
        }
        let mut restored: Vec<Option<AutomationPoint>> = vec![None; self.original_count];
        for (slot, &orig_idx) in self.kept_indices.iter().enumerate() {
            if orig_idx >= self.original_count {
                return Err(ThinningError::ReversibilityMismatch { index: orig_idx });
            }
            restored[orig_idx] = Some(thinned_points[slot]);
        }
        for (&orig_idx, &point) in &self.removed_points {
            if orig_idx >= self.original_count || restored[orig_idx].is_some() {
                return Err(ThinningError::ReversibilityMismatch { index: orig_idx });
            }
            restored[orig_idx] = Some(point);
        }
        let mut output = Vec::with_capacity(self.original_count);
        for (idx, item) in restored.into_iter().enumerate() {
            match item {
                Some(point) => output.push(point),
                None => return Err(ThinningError::ReversibilityMismatch { index: idx }),
            }
        }
        Ok(output)
    }

    pub fn verify_reversibility(
        &self,
        original: &[AutomationPoint],
        thinned_points: &[AutomationPoint],
    ) -> Result<bool, ThinningError> {
        let restored = self.restore_original(thinned_points)?;
        if restored.len() != original.len() {
            return Ok(false);
        }
        for (a, b) in restored.iter().zip(original.iter()) {
            if a.tick != b.tick || a.locked != b.locked || a.value.to_bits() != b.value.to_bits() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningOutcome {
    pub algorithm: ThinningAlgorithm,
    pub thinned_points: Vec<AutomationPoint>,
    pub kept_indices: Vec<usize>,
    pub protected_features: BTreeMap<usize, BTreeSet<ProtectedFeatureKind>>,
    pub bezier_segments: Vec<FittedCurveSegment>,
    pub polyline_audit: ErrorAuditReport,
    pub bezier_audit: Option<ErrorAuditReport>,
    pub stats: CompressionStats,
    pub snapshot: ReversibleThinningSnapshot,
}

impl ThinningOutcome {
    pub fn evaluate_polyline_at_tick(&self, tick: f64) -> Option<f64> {
        evaluate_polyline_points(&self.thinned_points, tick)
    }

    pub fn evaluate_bezier_at_tick(&self, tick: f64) -> Option<f64> {
        evaluate_bezier_segments(&self.bezier_segments, tick)
    }

    pub fn restore_original(&self) -> Result<Vec<AutomationPoint>, ThinningError> {
        self.snapshot.restore_original(&self.thinned_points)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmComparisonRow {
    pub algorithm: ThinningAlgorithm,
    pub thinned_point_count: usize,
    pub point_reduction_ratio: f64,
    pub polyline_l_inf_error: f64,
    pub polyline_rmse: f64,
    pub bezier_segment_count: usize,
    pub bezier_l_inf_error: Option<f64>,
    pub bezier_rmse: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmComparisonReport {
    pub rows: Vec<AlgorithmComparisonRow>,
    pub recommended_algorithm: ThinningAlgorithm,
    pub recommendation_reason_zh: String,
}

pub fn validate_automation_points(points: &[AutomationPoint]) -> Result<(), ThinningError> {
    if points.is_empty() {
        return Err(ThinningError::EmptyInput);
    }
    let mut coincident_count = 1usize;
    for (idx, pt) in points.iter().enumerate() {
        if !pt.value.is_finite() {
            return Err(ThinningError::NonFiniteValue { index: idx });
        }
        if idx > 0 {
            let prev = points[idx - 1];
            if pt.tick < prev.tick {
                return Err(ThinningError::NonMonotonicTime {
                    index: idx,
                    prev_tick: prev.tick,
                    current_tick: pt.tick,
                });
            }
            if pt.tick == prev.tick {
                coincident_count += 1;
                if coincident_count > 2 {
                    return Err(ThinningError::ExcessiveCoincidentPoints {
                        tick: pt.tick,
                        count: coincident_count,
                    });
                }
            } else {
                coincident_count = 1;
            }
        }
    }
    Ok(())
}

pub fn detect_protected_features(
    points: &[AutomationPoint],
    policy: &FeatureProtectionPolicy,
) -> Result<BTreeMap<usize, BTreeSet<ProtectedFeatureKind>>, ThinningError> {
    validate_automation_points(points)?;
    policy.validate()?;

    let n = points.len();
    let mut features: BTreeMap<usize, BTreeSet<ProtectedFeatureKind>> = BTreeMap::new();

    if policy.protect_endpoints {
        features
            .entry(0)
            .or_default()
            .insert(ProtectedFeatureKind::Endpoint);
        if n > 1 {
            features
                .entry(n - 1)
                .or_default()
                .insert(ProtectedFeatureKind::Endpoint);
        }
    }

    if policy.protect_user_locked {
        for (idx, pt) in points.iter().enumerate() {
            if pt.locked {
                features
                    .entry(idx)
                    .or_default()
                    .insert(ProtectedFeatureKind::UserLocked);
            }
        }
    }

    if policy.protect_step_discontinuities && n >= 2 {
        for idx in 0..(n - 1) {
            if is_step_transition(points[idx], points[idx + 1], policy) {
                features
                    .entry(idx)
                    .or_default()
                    .insert(ProtectedFeatureKind::StepDiscontinuity);
                features
                    .entry(idx + 1)
                    .or_default()
                    .insert(ProtectedFeatureKind::StepDiscontinuity);
            }
        }
    }

    if policy.protect_local_extrema && n >= 3 {
        for idx in 1..(n - 1) {
            let prev = points[idx - 1];
            let curr = points[idx];
            let next = points[idx + 1];
            if prev.tick == curr.tick || curr.tick == next.tick {
                continue;
            }
            let left_delta = curr.value - prev.value;
            let right_delta = next.value - curr.value;
            if left_delta > EPSILON && right_delta < -EPSILON {
                let prominence = compute_peak_prominence(points, idx);
                if prominence >= policy.extrema_prominence_threshold {
                    features
                        .entry(idx)
                        .or_default()
                        .insert(ProtectedFeatureKind::LocalMaximum);
                }
            } else if left_delta < -EPSILON && right_delta > EPSILON {
                let prominence = compute_trough_prominence(points, idx);
                if prominence >= policy.extrema_prominence_threshold {
                    features
                        .entry(idx)
                        .or_default()
                        .insert(ProtectedFeatureKind::LocalMinimum);
                }
            }
        }
    }

    if policy.protect_inflection_points && n >= 4 {
        let total_span = (points[n - 1].tick.saturating_sub(points[0].tick) as f64).max(1.0);
        let mut slopes: Vec<Option<f64>> = Vec::with_capacity(n - 1);
        for idx in 0..(n - 1) {
            let dt = points[idx + 1].tick.saturating_sub(points[idx].tick) as f64;
            if dt <= MIN_TIME_SPAN_EPS {
                slopes.push(None);
            } else {
                let du = dt / total_span;
                slopes.push(Some((points[idx + 1].value - points[idx].value) / du));
            }
        }

        let mut second_diffs: Vec<Option<f64>> = vec![None; n];
        for idx in 1..(n - 1) {
            if let (Some(s_prev), Some(s_next)) = (slopes[idx - 1], slopes[idx]) {
                let avg_du = ((points[idx + 1].tick.saturating_sub(points[idx - 1].tick)) as f64)
                    / (2.0 * total_span);
                if avg_du > MIN_TIME_SPAN_EPS {
                    second_diffs[idx] = Some((s_next - s_prev) / avg_du);
                }
            }
        }

        for idx in 1..(n - 2) {
            if let (Some(c_left), Some(c_right)) = (second_diffs[idx], second_diffs[idx + 1]) {
                if c_left * c_right < 0.0 {
                    let magnitude = 0.5 * (c_left.abs() + c_right.abs());
                    if magnitude >= policy.inflection_curvature_threshold {
                        let chosen = if c_left.abs() <= c_right.abs() {
                            idx
                        } else {
                            idx + 1
                        };
                        features
                            .entry(chosen)
                            .or_default()
                            .insert(ProtectedFeatureKind::InflectionPoint);
                    }
                }
            }
        }

        for idx in 2..(n - 2) {
            if let (Some(c_prev), Some(c_curr), Some(c_next)) = (
                second_diffs[idx - 1],
                second_diffs[idx],
                second_diffs[idx + 1],
            ) {
                if c_curr.abs() <= EPSILON && c_prev * c_next < 0.0 {
                    let magnitude = 0.5 * (c_prev.abs() + c_next.abs());
                    if magnitude >= policy.inflection_curvature_threshold {
                        features
                            .entry(idx)
                            .or_default()
                            .insert(ProtectedFeatureKind::InflectionPoint);
                    }
                }
            }
        }
    }

    Ok(features)
}

pub fn thin_douglas_peucker(
    points: &[AutomationPoint],
    tolerance: f64,
    metric: DistanceMetric,
    protected: &BTreeSet<usize>,
) -> Result<Vec<usize>, ThinningError> {
    validate_automation_points(points)?;
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(ThinningError::InvalidTolerance { value: tolerance });
    }
    let n = points.len();
    if n <= 2 {
        return Ok((0..n).collect());
    }

    let mut anchors: BTreeSet<usize> = protected.iter().copied().filter(|&i| i < n).collect();
    anchors.insert(0);
    anchors.insert(n - 1);

    let anchor_list: Vec<usize> = anchors.iter().copied().collect();
    let total_time_span = (points[n - 1].tick.saturating_sub(points[0].tick) as f64).max(1.0);
    let value_span = compute_value_span(points).max(1.0);

    let mut kept = anchors;
    for pair in anchor_list.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if end <= start + 1 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, end)];
        while let Some((seg_start, seg_end)) = stack.pop() {
            if seg_end <= seg_start + 1 {
                continue;
            }
            let mut best_idx = None;
            let mut best_dist = -1.0f64;
            for idx in (seg_start + 1)..seg_end {
                let dist = point_to_segment_deviation(
                    points[idx],
                    points[seg_start],
                    points[seg_end],
                    metric,
                    total_time_span,
                    value_span,
                );
                if dist > best_dist {
                    best_dist = dist;
                    best_idx = Some(idx);
                }
            }
            if let Some(split_idx) = best_idx {
                if best_dist > tolerance {
                    kept.insert(split_idx);
                    stack.push((seg_start, split_idx));
                    stack.push((split_idx, seg_end));
                }
            }
        }
    }

    Ok(kept.into_iter().collect())
}

pub fn thin_visvalingam_whyatt(
    points: &[AutomationPoint],
    area_threshold: f64,
    max_output_points: Option<usize>,
    protected: &BTreeSet<usize>,
) -> Result<Vec<usize>, ThinningError> {
    validate_automation_points(points)?;
    if !area_threshold.is_finite() || area_threshold < 0.0 {
        return Err(ThinningError::InvalidAreaThreshold {
            value: area_threshold,
        });
    }
    let n = points.len();
    if n <= 2 {
        return Ok((0..n).collect());
    }

    let mut locked_indices: BTreeSet<usize> =
        protected.iter().copied().filter(|&i| i < n).collect();
    locked_indices.insert(0);
    locked_indices.insert(n - 1);

    if let Some(max_pts) = max_output_points {
        if max_pts < locked_indices.len() {
            return Err(ThinningError::InvalidMaxOutputPoints {
                requested: max_pts,
                minimum_required: locked_indices.len(),
            });
        }
    }

    let total_time_span = (points[n - 1].tick.saturating_sub(points[0].tick) as f64).max(1.0);
    let mut prev: Vec<Option<usize>> = (0..n)
        .map(|i| if i == 0 { None } else { Some(i - 1) })
        .collect();
    let mut next: Vec<Option<usize>> = (0..n)
        .map(|i| if i + 1 == n { None } else { Some(i + 1) })
        .collect();
    let mut removed = vec![false; n];
    let mut areas = vec![f64::INFINITY; n];
    let mut queue: BTreeSet<(u64, usize)> = BTreeSet::new();

    for idx in 1..(n - 1) {
        if locked_indices.contains(&idx) {
            continue;
        }
        let area = normalized_triangle_area(
            points[idx - 1],
            points[idx],
            points[idx + 1],
            total_time_span,
        );
        areas[idx] = area;
        queue.insert((area.to_bits(), idx));
    }

    let mut active_count = n;
    let mut max_removed_area = 0.0f64;

    while let Some(&(bits, idx)) = queue.iter().next() {
        queue.remove(&(bits, idx));
        if removed[idx] || locked_indices.contains(&idx) {
            continue;
        }
        let area = f64::from_bits(bits);
        let over_budget = max_output_points.is_some_and(|limit| active_count > limit);
        if area >= area_threshold && !over_budget {
            break;
        }
        if active_count <= locked_indices.len() {
            break;
        }

        removed[idx] = true;
        active_count -= 1;
        if area > max_removed_area {
            max_removed_area = area;
        }

        let p_opt = prev[idx];
        let n_opt = next[idx];
        if let Some(p_idx) = p_opt {
            next[p_idx] = n_opt;
        }
        if let Some(n_idx) = n_opt {
            prev[n_idx] = p_opt;
        }

        if let Some(p_idx) = p_opt {
            if !locked_indices.contains(&p_idx) && !removed[p_idx] {
                queue.remove(&(areas[p_idx].to_bits(), p_idx));
                if let (Some(pp), Some(pn)) = (prev[p_idx], next[p_idx]) {
                    let raw = normalized_triangle_area(
                        points[pp],
                        points[p_idx],
                        points[pn],
                        total_time_span,
                    );
                    let effective = raw.max(max_removed_area);
                    areas[p_idx] = effective;
                    queue.insert((effective.to_bits(), p_idx));
                }
            }
        }
        if let Some(n_idx) = n_opt {
            if !locked_indices.contains(&n_idx) && !removed[n_idx] {
                queue.remove(&(areas[n_idx].to_bits(), n_idx));
                if let (Some(np), Some(nn)) = (prev[n_idx], next[n_idx]) {
                    let raw = normalized_triangle_area(
                        points[np],
                        points[n_idx],
                        points[nn],
                        total_time_span,
                    );
                    let effective = raw.max(max_removed_area);
                    areas[n_idx] = effective;
                    queue.insert((effective.to_bits(), n_idx));
                }
            }
        }
    }

    let kept: Vec<usize> = (0..n).filter(|&i| !removed[i]).collect();
    Ok(kept)
}

pub fn fit_piecewise_cubic_bezier(
    points: &[AutomationPoint],
    max_error: f64,
    reparam_iterations: usize,
    protection: &FeatureProtectionPolicy,
) -> Result<Vec<FittedCurveSegment>, ThinningError> {
    validate_automation_points(points)?;
    if !max_error.is_finite() || max_error <= 0.0 {
        return Err(ThinningError::InvalidBezierErrorBound { value: max_error });
    }
    protection.validate()?;

    let n = points.len();
    if n == 1 {
        return Ok(vec![FittedCurveSegment {
            start_tick: points[0].tick,
            end_tick: points[0].tick,
            source_start_index: 0,
            source_end_index: 0,
            kind: CurveSegmentKind::Linear {
                start_value: points[0].value,
                end_value: points[0].value,
            },
            max_fit_error: 0.0,
            rms_fit_error: 0.0,
        }]);
    }

    let mut segments: Vec<FittedCurveSegment> = Vec::new();
    let mut chunk_start = 0usize;
    let mut idx = 0usize;

    while idx + 1 < n {
        if protection.protect_step_discontinuities
            && is_step_transition(points[idx], points[idx + 1], protection)
        {
            if idx > chunk_start {
                fit_continuous_chunk(
                    points,
                    chunk_start,
                    idx,
                    max_error,
                    reparam_iterations,
                    &mut segments,
                );
            }
            segments.push(FittedCurveSegment {
                start_tick: points[idx].tick,
                end_tick: points[idx + 1].tick,
                source_start_index: idx,
                source_end_index: idx + 1,
                kind: CurveSegmentKind::Step {
                    hold_value: points[idx].value,
                    next_value: points[idx + 1].value,
                },
                max_fit_error: 0.0,
                rms_fit_error: 0.0,
            });
            chunk_start = idx + 1;
        }
        idx += 1;
    }

    if n - 1 > chunk_start {
        fit_continuous_chunk(
            points,
            chunk_start,
            n - 1,
            max_error,
            reparam_iterations,
            &mut segments,
        );
    }

    Ok(segments)
}

pub fn audit_polyline_error(
    original: &[AutomationPoint],
    kept_indices: &[usize],
    protected_features: &BTreeMap<usize, BTreeSet<ProtectedFeatureKind>>,
    tolerance_bound: f64,
) -> ErrorAuditReport {
    let kept_set: BTreeSet<usize> = kept_indices.iter().copied().collect();
    let protected_preserved = protected_features.keys().all(|k| kept_set.contains(k));

    let mut l_inf = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut sum_abs = 0.0f64;
    let mut worst_tick = original.first().map_or(0, |p| p.tick);
    let mut worst_idx = 0usize;
    let mut per_segment_audits = Vec::new();

    if kept_indices.len() <= 1 {
        let ref_val = kept_indices
            .first()
            .and_then(|&i| original.get(i))
            .map_or(0.0, |p| p.value);
        for (idx, pt) in original.iter().enumerate() {
            let err = (pt.value - ref_val).abs();
            if err > l_inf {
                l_inf = err;
                worst_tick = pt.tick;
                worst_idx = idx;
            }
            sum_sq += err * err;
            sum_abs += err;
        }
        let count = original.len();
        let denom = (count as f64).max(1.0);
        return ErrorAuditReport {
            sample_count: count,
            l_inf_error: l_inf,
            rmse: (sum_sq / denom).sqrt(),
            mae: sum_abs / denom,
            worst_error_tick: worst_tick,
            worst_error_point_index: worst_idx,
            tolerance_bound,
            within_tolerance: l_inf <= tolerance_bound + EPSILON,
            protected_features_preserved: protected_preserved,
            per_segment_audits,
        };
    }

    let mut total_samples = 0usize;
    for (seg_idx, pair) in kept_indices.windows(2).enumerate() {
        let start_i = pair[0];
        let end_i = pair[1];
        if end_i >= original.len() || start_i > end_i {
            continue;
        }
        let p_start = original[start_i];
        let p_end = original[end_i];
        let mut seg_l_inf = 0.0f64;
        let mut seg_sq = 0.0f64;
        let mut seg_abs = 0.0f64;
        let mut seg_count = 0usize;

        let range_end = if seg_idx + 1 == kept_indices.len() - 1 {
            end_i + 1
        } else {
            end_i
        };
        for idx in start_i..range_end {
            let pt = original[idx];
            let predicted = interpolate_linear_at_tick(p_start, p_end, pt.tick as f64);
            let err = (pt.value - predicted).abs();
            if err > seg_l_inf {
                seg_l_inf = err;
            }
            if err > l_inf {
                l_inf = err;
                worst_tick = pt.tick;
                worst_idx = idx;
            }
            seg_sq += err * err;
            seg_abs += err;
            seg_count += 1;
            sum_sq += err * err;
            sum_abs += err;
            total_samples += 1;
        }

        let seg_denom = (seg_count as f64).max(1.0);
        per_segment_audits.push(SegmentErrorAudit {
            segment_index: seg_idx,
            start_tick: p_start.tick,
            end_tick: p_end.tick,
            sample_count: seg_count,
            l_inf_error: seg_l_inf,
            rmse: (seg_sq / seg_denom).sqrt(),
            mae: seg_abs / seg_denom,
        });
    }

    let denom = (total_samples as f64).max(1.0);
    ErrorAuditReport {
        sample_count: total_samples,
        l_inf_error: l_inf,
        rmse: (sum_sq / denom).sqrt(),
        mae: sum_abs / denom,
        worst_error_tick: worst_tick,
        worst_error_point_index: worst_idx,
        tolerance_bound,
        within_tolerance: l_inf <= tolerance_bound + EPSILON,
        protected_features_preserved: protected_preserved,
        per_segment_audits,
    }
}

pub fn audit_bezier_error(
    original: &[AutomationPoint],
    segments: &[FittedCurveSegment],
    protected_features: &BTreeMap<usize, BTreeSet<ProtectedFeatureKind>>,
    tolerance_bound: f64,
    subdivisions_per_segment: usize,
) -> ErrorAuditReport {
    let mut l_inf = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut sum_abs = 0.0f64;
    let mut total_samples = 0usize;
    let mut worst_tick = original.first().map_or(0, |p| p.tick);
    let mut worst_idx = 0usize;
    let mut per_segment_audits = Vec::with_capacity(segments.len());

    let subdiv = subdivisions_per_segment.max(1);

    for (seg_idx, seg) in segments.iter().enumerate() {
        let mut seg_l_inf = 0.0f64;
        let mut seg_sq = 0.0f64;
        let mut seg_abs = 0.0f64;
        let mut seg_count = 0usize;

        let start_i = seg.source_start_index.min(original.len().saturating_sub(1));
        let end_i = seg.source_end_index.min(original.len().saturating_sub(1));
        let range_end = if seg_idx + 1 == segments.len() {
            end_i + 1
        } else {
            end_i
        };

        for idx in start_i..range_end {
            let pt = original[idx];
            let predicted = if matches!(seg.kind, CurveSegmentKind::Step { .. }) {
                if idx == seg.source_start_index {
                    match seg.kind {
                        CurveSegmentKind::Step { hold_value, .. } => hold_value,
                        _ => seg.evaluate_at_tick(pt.tick as f64),
                    }
                } else {
                    match seg.kind {
                        CurveSegmentKind::Step { next_value, .. } => next_value,
                        _ => seg.evaluate_at_tick(pt.tick as f64),
                    }
                }
            } else {
                seg.evaluate_at_tick(pt.tick as f64)
            };
            let err = (pt.value - predicted).abs();
            if err > seg_l_inf {
                seg_l_inf = err;
            }
            if err > l_inf {
                l_inf = err;
                worst_tick = pt.tick;
                worst_idx = idx;
            }
            seg_sq += err * err;
            seg_abs += err;
            seg_count += 1;
            sum_sq += err * err;
            sum_abs += err;
            total_samples += 1;
        }

        if !matches!(seg.kind, CurveSegmentKind::Step { .. })
            && seg.end_tick > seg.start_tick
            && end_i > start_i
        {
            let dt = (seg.end_tick - seg.start_tick) as f64;
            for step in 1..subdiv {
                let ratio = (step as f64) / (subdiv as f64);
                let sample_tick = seg.start_tick as f64 + dt * ratio;
                if let Some(orig_val) =
                    evaluate_polyline_points(&original[start_i..=end_i], sample_tick)
                {
                    let fitted_val = seg.evaluate_at_tick(sample_tick);
                    let err = (orig_val - fitted_val).abs();
                    if err > seg_l_inf {
                        seg_l_inf = err;
                    }
                    if err > l_inf {
                        l_inf = err;
                        worst_tick = sample_tick.round() as u64;
                        worst_idx = start_i;
                    }
                    seg_sq += err * err;
                    seg_abs += err;
                    seg_count += 1;
                    sum_sq += err * err;
                    sum_abs += err;
                    total_samples += 1;
                }
            }
        }

        let seg_denom = (seg_count as f64).max(1.0);
        per_segment_audits.push(SegmentErrorAudit {
            segment_index: seg_idx,
            start_tick: seg.start_tick,
            end_tick: seg.end_tick,
            sample_count: seg_count,
            l_inf_error: seg_l_inf,
            rmse: (seg_sq / seg_denom).sqrt(),
            mae: seg_abs / seg_denom,
        });
    }

    let mut protected_preserved = true;
    for &p_idx in protected_features.keys() {
        if let Some(pt) = original.get(p_idx) {
            let mut matched = false;
            for seg in segments {
                if seg.source_start_index <= p_idx && p_idx <= seg.source_end_index {
                    let pred = if matches!(seg.kind, CurveSegmentKind::Step { .. }) {
                        if p_idx == seg.source_start_index {
                            match seg.kind {
                                CurveSegmentKind::Step { hold_value, .. } => hold_value,
                                _ => seg.evaluate_at_tick(pt.tick as f64),
                            }
                        } else {
                            match seg.kind {
                                CurveSegmentKind::Step { next_value, .. } => next_value,
                                _ => seg.evaluate_at_tick(pt.tick as f64),
                            }
                        }
                    } else {
                        seg.evaluate_at_tick(pt.tick as f64)
                    };
                    if (pt.value - pred).abs() <= tolerance_bound + 1e-6 {
                        matched = true;
                        break;
                    }
                }
            }
            if !matched {
                protected_preserved = false;
                break;
            }
        }
    }

    let denom = (total_samples as f64).max(1.0);
    ErrorAuditReport {
        sample_count: total_samples,
        l_inf_error: l_inf,
        rmse: (sum_sq / denom).sqrt(),
        mae: sum_abs / denom,
        worst_error_tick: worst_tick,
        worst_error_point_index: worst_idx,
        tolerance_bound,
        within_tolerance: l_inf <= tolerance_bound + 1e-6,
        protected_features_preserved: protected_preserved,
        per_segment_audits,
    }
}

pub fn run_thinning_pipeline(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<ThinningOutcome, ThinningError> {
    validate_automation_points(points)?;
    config.validate()?;

    let mut protected_features = detect_protected_features(points, &config.protection)?;

    if let Some(range) = config.selection {
        for (idx, pt) in points.iter().enumerate() {
            if !range.contains(pt.tick) {
                protected_features
                    .entry(idx)
                    .or_default()
                    .insert(ProtectedFeatureKind::UserLocked);
            }
        }
    }

    let protected_indices: BTreeSet<usize> = protected_features.keys().copied().collect();
    if let Some(max_pts) = config.max_output_points {
        let min_req = protected_indices.len().max(points.len().min(2));
        if max_pts < min_req {
            return Err(ThinningError::InvalidMaxOutputPoints {
                requested: max_pts,
                minimum_required: min_req,
            });
        }
    }

    let kept_indices = match config.algorithm {
        ThinningAlgorithm::DouglasPeucker => {
            let initial = thin_douglas_peucker(
                points,
                config.dp_tolerance,
                config.distance_metric,
                &protected_indices,
            )?;
            if let Some(max_pts) = config.max_output_points {
                if initial.len() > max_pts {
                    thin_dp_to_budget(
                        points,
                        config.dp_tolerance,
                        config.distance_metric,
                        &protected_indices,
                        max_pts,
                    )?
                } else {
                    initial
                }
            } else {
                initial
            }
        }
        ThinningAlgorithm::VisvalingamWhyatt => thin_visvalingam_whyatt(
            points,
            config.vw_area_threshold,
            config.max_output_points,
            &protected_indices,
        )?,
        ThinningAlgorithm::HybridDpThenVw => {
            let dp_kept = thin_douglas_peucker(
                points,
                config.dp_tolerance,
                config.distance_metric,
                &protected_indices,
            )?;
            let dp_points: Vec<AutomationPoint> = dp_kept.iter().map(|&i| points[i]).collect();
            let mut mapped_protected = BTreeSet::new();
            for (local_i, &orig_i) in dp_kept.iter().enumerate() {
                if protected_indices.contains(&orig_i) {
                    mapped_protected.insert(local_i);
                }
            }
            let vw_local = thin_visvalingam_whyatt(
                &dp_points,
                config.vw_area_threshold,
                config.max_output_points,
                &mapped_protected,
            )?;
            vw_local.into_iter().map(|li| dp_kept[li]).collect()
        }
    };

    let thinned_points: Vec<AutomationPoint> = kept_indices.iter().map(|&i| points[i]).collect();
    let kept_set: BTreeSet<usize> = kept_indices.iter().copied().collect();
    let mut removed_points: BTreeMap<usize, AutomationPoint> = BTreeMap::new();
    for (idx, &pt) in points.iter().enumerate() {
        if !kept_set.contains(&idx) {
            removed_points.insert(idx, pt);
        }
    }

    let polyline_tol_bound = match config.algorithm {
        ThinningAlgorithm::DouglasPeucker => config.dp_tolerance,
        ThinningAlgorithm::VisvalingamWhyatt => config.dp_tolerance.max(config.vw_area_threshold),
        ThinningAlgorithm::HybridDpThenVw => config.dp_tolerance.max(config.vw_area_threshold),
    };
    let polyline_audit = audit_polyline_error(
        points,
        &kept_indices,
        &protected_features,
        polyline_tol_bound,
    );

    let (bezier_segments, bezier_audit) = if config.fit_bezier {
        let segments = fit_piecewise_cubic_bezier(
            points,
            config.bezier_max_error,
            config.bezier_reparam_iterations,
            &config.protection,
        )?;
        let audit = audit_bezier_error(
            points,
            &segments,
            &protected_features,
            config.bezier_max_error,
            config.audit_subdivisions_per_segment,
        );
        (segments, Some(audit))
    } else {
        (Vec::new(), None)
    };

    let original_count = points.len();
    let thinned_count = thinned_points.len();
    let removed_count = original_count.saturating_sub(thinned_count);
    let point_reduction_ratio = if original_count == 0 {
        0.0
    } else {
        (removed_count as f64) / (original_count as f64)
    };
    let compression_factor = if thinned_count == 0 {
        1.0
    } else {
        (original_count as f64) / (thinned_count as f64)
    };
    let estimated_original_bytes = original_count * POINT_STORAGE_BYTES;
    let estimated_thinned_bytes = thinned_count * POINT_STORAGE_BYTES;
    let estimated_bezier_bytes = bezier_segments.len() * BEZIER_SEGMENT_STORAGE_BYTES;
    let byte_compression_ratio = if estimated_original_bytes == 0 {
        0.0
    } else {
        1.0 - (estimated_thinned_bytes as f64) / (estimated_original_bytes as f64)
    };

    let stats = CompressionStats {
        original_point_count: original_count,
        thinned_point_count: thinned_count,
        removed_point_count: removed_count,
        protected_point_count: protected_indices.len(),
        bezier_segment_count: bezier_segments.len(),
        point_reduction_ratio,
        compression_factor,
        estimated_original_bytes,
        estimated_thinned_bytes,
        estimated_bezier_bytes,
        byte_compression_ratio,
    };

    let snapshot = ReversibleThinningSnapshot {
        original_count,
        kept_indices: kept_indices.clone(),
        removed_points,
        protected_features: protected_features.clone(),
    };

    Ok(ThinningOutcome {
        algorithm: config.algorithm,
        thinned_points,
        kept_indices,
        protected_features,
        bezier_segments,
        polyline_audit,
        bezier_audit,
        stats,
        snapshot,
    })
}

pub fn compare_thinning_algorithms(
    points: &[AutomationPoint],
    base_config: &ThinningConfig,
) -> Result<AlgorithmComparisonReport, ThinningError> {
    let algorithms = [
        ThinningAlgorithm::DouglasPeucker,
        ThinningAlgorithm::VisvalingamWhyatt,
        ThinningAlgorithm::HybridDpThenVw,
    ];

    let mut rows = Vec::with_capacity(algorithms.len());
    let mut best_algo = ThinningAlgorithm::DouglasPeucker;
    let mut best_score = f64::NEG_INFINITY;

    for algo in algorithms {
        let mut cfg = *base_config;
        cfg.algorithm = algo;
        let outcome = run_thinning_pipeline(points, &cfg)?;
        let row = AlgorithmComparisonRow {
            algorithm: algo,
            thinned_point_count: outcome.stats.thinned_point_count,
            point_reduction_ratio: outcome.stats.point_reduction_ratio,
            polyline_l_inf_error: outcome.polyline_audit.l_inf_error,
            polyline_rmse: outcome.polyline_audit.rmse,
            bezier_segment_count: outcome.stats.bezier_segment_count,
            bezier_l_inf_error: outcome.bezier_audit.as_ref().map(|a| a.l_inf_error),
            bezier_rmse: outcome.bezier_audit.as_ref().map(|a| a.rmse),
        };
        let error_penalty = if base_config.dp_tolerance > EPSILON {
            row.polyline_l_inf_error / base_config.dp_tolerance
        } else {
            row.polyline_l_inf_error * 100.0
        };
        let score = row.point_reduction_ratio * 2.0 - error_penalty;
        if score > best_score {
            best_score = score;
            best_algo = algo;
        }
        rows.push(row);
    }

    let recommendation_reason_zh = format!(
        "综合减点率与最大误差控制，推荐使用「{}」作为当前自动化包络抽稀策略",
        best_algo.label_zh()
    );

    Ok(AlgorithmComparisonReport {
        rows,
        recommended_algorithm: best_algo,
        recommendation_reason_zh,
    })
}

fn is_step_transition(
    a: AutomationPoint,
    b: AutomationPoint,
    policy: &FeatureProtectionPolicy,
) -> bool {
    let dv = (b.value - a.value).abs();
    let dt = b.tick.saturating_sub(a.tick);
    if dt == 0 && dv > EPSILON {
        return true;
    }
    dt <= policy.step_max_delta_ticks && dv >= policy.step_jump_value_threshold
}

fn compute_peak_prominence(points: &[AutomationPoint], idx: usize) -> f64 {
    let peak_val = points[idx].value;
    let mut left_min = peak_val;
    let mut i = idx;
    while i > 0 {
        i -= 1;
        if points[i].value < left_min {
            left_min = points[i].value;
        } else if points[i].value > peak_val {
            break;
        }
    }
    let mut right_min = peak_val;
    let mut j = idx;
    while j + 1 < points.len() {
        j += 1;
        if points[j].value < right_min {
            right_min = points[j].value;
        } else if points[j].value > peak_val {
            break;
        }
    }
    (peak_val - left_min).min(peak_val - right_min)
}

fn compute_trough_prominence(points: &[AutomationPoint], idx: usize) -> f64 {
    let trough_val = points[idx].value;
    let mut left_max = trough_val;
    let mut i = idx;
    while i > 0 {
        i -= 1;
        if points[i].value > left_max {
            left_max = points[i].value;
        } else if points[i].value < trough_val {
            break;
        }
    }
    let mut right_max = trough_val;
    let mut j = idx;
    while j + 1 < points.len() {
        j += 1;
        if points[j].value > right_max {
            right_max = points[j].value;
        } else if points[j].value < trough_val {
            break;
        }
    }
    (left_max - trough_val).min(right_max - trough_val)
}

fn compute_value_span(points: &[AutomationPoint]) -> f64 {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for pt in points {
        if pt.value < min_v {
            min_v = pt.value;
        }
        if pt.value > max_v {
            max_v = pt.value;
        }
    }
    if min_v.is_finite() && max_v.is_finite() {
        (max_v - min_v).abs()
    } else {
        1.0
    }
}

fn interpolate_linear_at_tick(a: AutomationPoint, b: AutomationPoint, tick: f64) -> f64 {
    let t0 = a.tick as f64;
    let t1 = b.tick as f64;
    let span = t1 - t0;
    if span <= MIN_TIME_SPAN_EPS {
        return b.value;
    }
    let ratio = ((tick - t0) / span).clamp(0.0, 1.0);
    a.value + (b.value - a.value) * ratio
}

fn point_to_segment_deviation(
    pt: AutomationPoint,
    start: AutomationPoint,
    end: AutomationPoint,
    metric: DistanceMetric,
    total_time_span: f64,
    value_span: f64,
) -> f64 {
    match metric {
        DistanceMetric::VerticalValueDeviation => {
            let expected = interpolate_linear_at_tick(start, end, pt.tick as f64);
            (pt.value - expected).abs()
        }
        DistanceMetric::NormalizedPerpendicularDistance => {
            let x0 = (start.tick as f64) / total_time_span;
            let y0 = start.value / value_span;
            let x1 = (end.tick as f64) / total_time_span;
            let y1 = end.value / value_span;
            let xp = (pt.tick as f64) / total_time_span;
            let yp = pt.value / value_span;

            let dx = x1 - x0;
            let dy = y1 - y0;
            let len_sq = dx * dx + dy * dy;
            if len_sq <= EPSILON {
                return ((xp - x0).powi(2) + (yp - y0).powi(2)).sqrt();
            }
            let cross = ((xp - x0) * dy - (yp - y0) * dx).abs();
            cross / len_sq.sqrt()
        }
    }
}

fn normalized_triangle_area(
    a: AutomationPoint,
    b: AutomationPoint,
    c: AutomationPoint,
    total_time_span: f64,
) -> f64 {
    let xa = (a.tick as f64) / total_time_span;
    let xb = (b.tick as f64) / total_time_span;
    let xc = (c.tick as f64) / total_time_span;
    0.5 * ((xb - xa) * (c.value - a.value) - (xc - xa) * (b.value - a.value)).abs()
}

fn thin_dp_to_budget(
    points: &[AutomationPoint],
    base_tolerance: f64,
    metric: DistanceMetric,
    protected: &BTreeSet<usize>,
    max_points: usize,
) -> Result<Vec<usize>, ThinningError> {
    let mut low = base_tolerance;
    let mut high = compute_value_span(points).max(1.0) * 2.0 + base_tolerance;
    let mut best = thin_douglas_peucker(points, high, metric, protected)?;

    for _ in 0..32 {
        let mid = 0.5 * (low + high);
        let candidate = thin_douglas_peucker(points, mid, metric, protected)?;
        if candidate.len() <= max_points {
            best = candidate;
            high = mid;
        } else {
            low = mid;
        }
    }
    Ok(best)
}

fn fit_continuous_chunk(
    points: &[AutomationPoint],
    chunk_start: usize,
    chunk_end: usize,
    max_error: f64,
    reparam_iterations: usize,
    out_segments: &mut Vec<FittedCurveSegment>,
) {
    let mut stack: Vec<(usize, usize)> = vec![(chunk_start, chunk_end)];
    let mut raw_segments: Vec<FittedCurveSegment> = Vec::new();

    while let Some((s, e)) = stack.pop() {
        if e <= s {
            continue;
        }
        if e == s + 1 {
            raw_segments.push(FittedCurveSegment {
                start_tick: points[s].tick,
                end_tick: points[e].tick,
                source_start_index: s,
                source_end_index: e,
                kind: CurveSegmentKind::Linear {
                    start_value: points[s].value,
                    end_value: points[e].value,
                },
                max_fit_error: 0.0,
                rms_fit_error: 0.0,
            });
            continue;
        }

        let (linear_max, linear_rms, _) = evaluate_linear_fit_error(points, s, e);
        if linear_max <= max_error * 0.5 {
            raw_segments.push(FittedCurveSegment {
                start_tick: points[s].tick,
                end_tick: points[e].tick,
                source_start_index: s,
                source_end_index: e,
                kind: CurveSegmentKind::Linear {
                    start_value: points[s].value,
                    end_value: points[e].value,
                },
                max_fit_error: linear_max,
                rms_fit_error: linear_rms,
            });
            continue;
        }

        let candidate = fit_single_cubic_bezier(points, s, e, reparam_iterations);
        if candidate.max_err <= max_error || e <= s + 2 {
            raw_segments.push(FittedCurveSegment {
                start_tick: points[s].tick,
                end_tick: points[e].tick,
                source_start_index: s,
                source_end_index: e,
                kind: CurveSegmentKind::CubicBezier {
                    p0: candidate.p0,
                    p1: candidate.p1,
                    p2: candidate.p2,
                    p3: candidate.p3,
                },
                max_fit_error: candidate.max_err,
                rms_fit_error: candidate.rms_err,
            });
        } else {
            let split = candidate.worst_idx.clamp(s + 1, e - 1);
            stack.push((split, e));
            stack.push((s, split));
        }
    }

    raw_segments.sort_by_key(|seg| seg.source_start_index);
    out_segments.extend(raw_segments);
}

struct BezierFitCandidate {
    p0: CubicBezierPoint,
    p1: CubicBezierPoint,
    p2: CubicBezierPoint,
    p3: CubicBezierPoint,
    max_err: f64,
    rms_err: f64,
    worst_idx: usize,
}

fn evaluate_linear_fit_error(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
) -> (f64, f64, usize) {
    let a = points[start];
    let b = points[end];
    let mut max_err = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut worst_idx = start + 1;
    let count = end - start + 1;

    for idx in start..=end {
        let pred = interpolate_linear_at_tick(a, b, points[idx].tick as f64);
        let err = (points[idx].value - pred).abs();
        if err > max_err {
            max_err = err;
            worst_idx = idx;
        }
        sum_sq += err * err;
    }
    let rmse = (sum_sq / (count as f64).max(1.0)).sqrt();
    (max_err, rmse, worst_idx)
}

fn fit_single_cubic_bezier(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    reparam_iterations: usize,
) -> BezierFitCandidate {
    let p0 = CubicBezierPoint::new(points[start].tick as f64, points[start].value);
    let p3 = CubicBezierPoint::new(points[end].tick as f64, points[end].value);
    let dt = (p3.tick - p0.tick).max(MIN_TIME_SPAN_EPS);

    let uniform_candidate = fit_uniform_x_cubic(points, start, end, p0, p3, dt);
    let tangent_candidate = fit_tangent_cubic(points, start, end, p0, p3, dt, reparam_iterations);

    if tangent_candidate.max_err + EPSILON < uniform_candidate.max_err {
        tangent_candidate
    } else {
        uniform_candidate
    }
}

fn fit_uniform_x_cubic(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    p0: CubicBezierPoint,
    p3: CubicBezierPoint,
    dt: f64,
) -> BezierFitCandidate {
    let mut a11 = 0.0f64;
    let mut a12 = 0.0f64;
    let mut a22 = 0.0f64;
    let mut r1 = 0.0f64;
    let mut r2 = 0.0f64;

    for pt in &points[start..=end] {
        let u = ((pt.tick as f64 - p0.tick) / dt).clamp(0.0, 1.0);
        let om = 1.0 - u;
        let b0 = om * om * om;
        let b1 = 3.0 * om * om * u;
        let b2 = 3.0 * om * u * u;
        let b3 = u * u * u;
        let rhs = pt.value - b0 * p0.value - b3 * p3.value;

        a11 += b1 * b1;
        a12 += b1 * b2;
        a22 += b2 * b2;
        r1 += b1 * rhs;
        r2 += b2 * rhs;
    }

    let det = a11 * a22 - a12 * a12;
    let (y1, y2) = if det.abs() > EPSILON {
        ((r1 * a22 - r2 * a12) / det, (a11 * r2 - a12 * r1) / det)
    } else {
        (
            p0.value + (p3.value - p0.value) / 3.0,
            p0.value + (p3.value - p0.value) * (2.0 / 3.0),
        )
    };

    let p1 = CubicBezierPoint::new(p0.tick + dt / 3.0, y1);
    let p2 = CubicBezierPoint::new(p0.tick + dt * (2.0 / 3.0), y2);
    score_bezier_candidate(points, start, end, p0, p1, p2, p3)
}

fn fit_tangent_cubic(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    p0: CubicBezierPoint,
    p3: CubicBezierPoint,
    dt: f64,
    reparam_iterations: usize,
) -> BezierFitCandidate {
    let count = end - start + 1;
    let mut params = Vec::with_capacity(count);
    for pt in &points[start..=end] {
        params.push(((pt.tick as f64 - p0.tick) / dt).clamp(0.0, 1.0));
    }

    let left_tan = estimate_left_tangent(points, start, end, dt);
    let right_tan = estimate_right_tangent(points, start, end, dt);

    let mut best =
        solve_tangent_handles(points, start, end, p0, p3, dt, left_tan, right_tan, &params);

    for _ in 0..reparam_iterations {
        let mut improved_params = params.clone();
        for (k, pt) in points[start..=end].iter().enumerate() {
            if k == 0 {
                improved_params[k] = 0.0;
            } else if k + 1 == count {
                improved_params[k] = 1.0;
            } else {
                improved_params[k] = solve_bezier_parameter_for_tick(
                    best.p0.tick,
                    best.p1.tick,
                    best.p2.tick,
                    best.p3.tick,
                    pt.tick as f64,
                );
            }
        }
        let next = solve_tangent_handles(
            points,
            start,
            end,
            p0,
            p3,
            dt,
            left_tan,
            right_tan,
            &improved_params,
        );
        if next.max_err < best.max_err {
            best = next;
            params = improved_params;
        } else {
            break;
        }
    }

    best
}

fn estimate_left_tangent(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    dt: f64,
) -> (f64, f64) {
    let next_idx = (start + 1).min(end);
    let dx = (points[next_idx].tick as f64 - points[start].tick as f64) / dt;
    let dy = points[next_idx].value - points[start].value;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= EPSILON {
        (1.0, 0.0)
    } else {
        ((dx / len).max(0.05), dy / len)
    }
}

fn estimate_right_tangent(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    dt: f64,
) -> (f64, f64) {
    let prev_idx = end.saturating_sub(1).max(start);
    let dx = (points[prev_idx].tick as f64 - points[end].tick as f64) / dt;
    let dy = points[prev_idx].value - points[end].value;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= EPSILON {
        (-1.0, 0.0)
    } else {
        ((dx / len).min(-0.05), dy / len)
    }
}

#[allow(clippy::too_many_arguments)]
fn solve_tangent_handles(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    p0: CubicBezierPoint,
    p3: CubicBezierPoint,
    dt: f64,
    left_tan: (f64, f64),
    right_tan: (f64, f64),
    params: &[f64],
) -> BezierFitCandidate {
    let mut c00 = 0.0f64;
    let mut c01 = 0.0f64;
    let mut c11 = 0.0f64;
    let mut x0 = 0.0f64;
    let mut x1 = 0.0f64;

    for (k, pt) in points[start..=end].iter().enumerate() {
        let u = params[k];
        let om = 1.0 - u;
        let b0 = om * om * om;
        let b1 = 3.0 * om * om * u;
        let b2 = 3.0 * om * u * u;
        let b3 = u * u * u;

        let a1x = left_tan.0 * b1;
        let a1y = left_tan.1 * b1;
        let a2x = right_tan.0 * b2;
        let a2y = right_tan.1 * b2;

        c00 += a1x * a1x + a1y * a1y;
        c01 += a1x * a2x + a1y * a2y;
        c11 += a2x * a2x + a2y * a2y;

        let px = (pt.tick as f64 - p0.tick) / dt;
        let py = pt.value;
        let base_x = (b0 + b1) * 0.0 + (b2 + b3) * 1.0;
        let base_y = (b0 + b1) * p0.value + (b2 + b3) * p3.value;
        let tmp_x = px - base_x;
        let tmp_y = py - base_y;

        x0 += a1x * tmp_x + a1y * tmp_y;
        x1 += a2x * tmp_x + a2y * tmp_y;
    }

    let det = c00 * c11 - c01 * c01;
    let (mut alpha_l, mut alpha_r) = if det.abs() > EPSILON {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    } else {
        (1.0 / 3.0, 1.0 / 3.0)
    };

    let fallback = 1.0 / 3.0;
    if !alpha_l.is_finite() || alpha_l < 1e-4 {
        alpha_l = fallback;
    }
    if !alpha_r.is_finite() || alpha_r < 1e-4 {
        alpha_r = fallback;
    }

    let max_alpha_l = if left_tan.0 > EPSILON {
        0.95 / left_tan.0
    } else {
        fallback
    };
    let max_alpha_r = if right_tan.0 < -EPSILON {
        0.95 / (-right_tan.0)
    } else {
        fallback
    };
    alpha_l = alpha_l.min(max_alpha_l);
    alpha_r = alpha_r.min(max_alpha_r);

    let t1 = (p0.tick + left_tan.0 * alpha_l * dt).clamp(p0.tick, p3.tick);
    let t2 = (p3.tick + right_tan.0 * alpha_r * dt).clamp(t1, p3.tick);
    let y1 = p0.value + left_tan.1 * alpha_l;
    let y2 = p3.value + right_tan.1 * alpha_r;

    let p1 = CubicBezierPoint::new(t1, y1);
    let p2 = CubicBezierPoint::new(t2, y2);
    score_bezier_candidate(points, start, end, p0, p1, p2, p3)
}

fn score_bezier_candidate(
    points: &[AutomationPoint],
    start: usize,
    end: usize,
    p0: CubicBezierPoint,
    p1: CubicBezierPoint,
    p2: CubicBezierPoint,
    p3: CubicBezierPoint,
) -> BezierFitCandidate {
    let mut max_err = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut worst_idx = start + 1;
    let count = end - start + 1;

    for idx in start..=end {
        let u = solve_bezier_parameter_for_tick(
            p0.tick,
            p1.tick,
            p2.tick,
            p3.tick,
            points[idx].tick as f64,
        );
        let pred = eval_cubic_1d(p0.value, p1.value, p2.value, p3.value, u);
        let err = (points[idx].value - pred).abs();
        if err > max_err {
            max_err = err;
            worst_idx = idx;
        }
        sum_sq += err * err;
    }

    let rms_err = (sum_sq / (count as f64).max(1.0)).sqrt();
    BezierFitCandidate {
        p0,
        p1,
        p2,
        p3,
        max_err,
        rms_err,
        worst_idx,
    }
}

fn eval_cubic_1d(v0: f64, v1: f64, v2: f64, v3: f64, u: f64) -> f64 {
    let om = 1.0 - u;
    om * om * om * v0 + 3.0 * om * om * u * v1 + 3.0 * om * u * u * v2 + u * u * u * v3
}

fn eval_cubic_derivative_1d(v0: f64, v1: f64, v2: f64, v3: f64, u: f64) -> f64 {
    let om = 1.0 - u;
    3.0 * om * om * (v1 - v0) + 6.0 * om * u * (v2 - v1) + 3.0 * u * u * (v3 - v2)
}

fn solve_bezier_parameter_for_tick(t0: f64, t1: f64, t2: f64, t3: f64, target_tick: f64) -> f64 {
    if target_tick <= t0 {
        return 0.0;
    }
    if target_tick >= t3 {
        return 1.0;
    }
    let span = t3 - t0;
    if span <= MIN_TIME_SPAN_EPS {
        return 0.0;
    }

    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    let mut u = ((target_tick - t0) / span).clamp(0.0, 1.0);

    for _ in 0..8 {
        let f = eval_cubic_1d(t0, t1, t2, t3, u) - target_tick;
        if f.abs() <= BEZIER_TIME_SOLVE_TOLERANCE {
            return u;
        }
        if f < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let df = eval_cubic_derivative_1d(t0, t1, t2, t3, u);
        if df.abs() > EPSILON {
            let candidate = u - f / df;
            if candidate > lo && candidate < hi {
                u = candidate;
                continue;
            }
        }
        u = 0.5 * (lo + hi);
    }

    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        let f = eval_cubic_1d(t0, t1, t2, t3, mid) - target_tick;
        if f.abs() <= BEZIER_TIME_SOLVE_TOLERANCE || (hi - lo) <= BEZIER_TIME_SOLVE_TOLERANCE {
            return mid;
        }
        if f < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn evaluate_polyline_points(points: &[AutomationPoint], tick: f64) -> Option<f64> {
    if points.is_empty() {
        return None;
    }
    if tick <= points[0].tick as f64 {
        return Some(points[0].value);
    }
    let last = points[points.len() - 1];
    if tick >= last.tick as f64 {
        return Some(last.value);
    }
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if tick >= a.tick as f64 && tick <= b.tick as f64 {
            return Some(interpolate_linear_at_tick(a, b, tick));
        }
    }
    Some(last.value)
}

fn evaluate_bezier_segments(segments: &[FittedCurveSegment], tick: f64) -> Option<f64> {
    if segments.is_empty() {
        return None;
    }
    if tick <= segments[0].start_tick as f64 {
        return Some(segments[0].evaluate_at_tick(segments[0].start_tick as f64));
    }
    for seg in segments {
        if tick >= seg.start_tick as f64 && tick <= seg.end_tick as f64 {
            return Some(seg.evaluate_at_tick(tick));
        }
    }
    segments
        .last()
        .map(|s| s.evaluate_at_tick(s.end_tick as f64))
}

#[cfg(test)]
mod tests;
