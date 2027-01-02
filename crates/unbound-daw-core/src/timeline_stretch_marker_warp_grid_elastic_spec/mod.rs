use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const DEFAULT_MIN_LOCAL_RATIO: f64 = 0.25;
const DEFAULT_MAX_LOCAL_RATIO: f64 = 4.0;
const DEFAULT_MAX_SLOPE_MAGNITUDE: f64 = 0.85;
const DEFAULT_MAX_SMOOTH_TENSION: f64 = 0.75;
const DEFAULT_MIN_SOURCE_GAP_SAMPLES: u64 = 64;
const DEFAULT_MIN_TIMELINE_GAP_SAMPLES: u64 = 64;
const DEFAULT_TRANSIENT_RATIO_TOLERANCE: f64 = 1e-4;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_NUMERIC_EPSILON: f64 = 1e-9;
const MIN_ALLOWED_RATIO_FLOOR: f64 = 0.05;
const MAX_ALLOWED_RATIO_CEIL: f64 = 16.0;
const SLOPE_LINEAR_ZERO_EPS: f64 = 1e-12;
const NEWTON_MAX_ITERATIONS: usize = 48;
const NEWTON_CONVERGENCE_EPS: f64 = 1e-12;
const MAX_WARP_TABLE_POINTS: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StretchMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientGuardId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioClampMode {
    StrictReject,
    ClampToBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticRatioBounds {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_slope_magnitude: f64,
    pub max_smooth_tension: f64,
    pub clamp_mode: RatioClampMode,
}

impl ElasticRatioBounds {
    pub fn default_bounds() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_LOCAL_RATIO,
            max_ratio: DEFAULT_MAX_LOCAL_RATIO,
            max_slope_magnitude: DEFAULT_MAX_SLOPE_MAGNITUDE,
            max_smooth_tension: DEFAULT_MAX_SMOOTH_TENSION,
            clamp_mode: RatioClampMode::StrictReject,
        }
    }

    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if !self.min_ratio.is_finite() || !self.max_ratio.is_finite() {
            return Err(ElasticWarpError::InvalidPolicy(
                "局部拉伸比上下界必须为有限数值".to_string(),
            ));
        }
        if self.min_ratio < MIN_ALLOWED_RATIO_FLOOR || self.max_ratio > MAX_ALLOWED_RATIO_CEIL {
            return Err(ElasticWarpError::InvalidPolicy(format!(
                "局部拉伸比 [{:.4}, {:.4}] 超出系统安全范围 [{:.4}, {:.4}]",
                self.min_ratio, self.max_ratio, MIN_ALLOWED_RATIO_FLOOR, MAX_ALLOWED_RATIO_CEIL
            )));
        }
        if self.min_ratio > 1.0 || self.max_ratio < 1.0 || self.min_ratio >= self.max_ratio {
            return Err(ElasticWarpError::InvalidPolicy(
                "局部拉伸比区间必须严格递增且包含 1.0 原始速率".to_string(),
            ));
        }
        if !self.max_slope_magnitude.is_finite()
            || self.max_slope_magnitude < 0.0
            || self.max_slope_magnitude >= 1.0
        {
            return Err(ElasticWarpError::InvalidPolicy(
                "斜坡变速幅值上限必须位于 [0.0, 1.0) 区间内".to_string(),
            ));
        }
        if !self.max_smooth_tension.is_finite()
            || self.max_smooth_tension < 0.0
            || self.max_smooth_tension >= 0.95
        {
            return Err(ElasticWarpError::InvalidPolicy(
                "平滑过渡张力上限必须位于 [0.0, 0.95) 区间内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticStretchPolicy {
    pub sample_rate_hz: u32,
    pub source_length_samples: u64,
    pub ratio_bounds: ElasticRatioBounds,
    pub min_source_gap_samples: u64,
    pub min_timeline_gap_samples: u64,
    pub transient_boundary_margin_samples: u64,
    pub transient_unity_tolerance: f64,
    pub forbid_marker_inside_transient: bool,
    pub forbid_non_constant_curve_in_transient: bool,
    pub numeric_epsilon: f64,
}

impl ElasticStretchPolicy {
    pub fn default_for_length(source_length_samples: u64) -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            source_length_samples,
            ratio_bounds: ElasticRatioBounds::default_bounds(),
            min_source_gap_samples: DEFAULT_MIN_SOURCE_GAP_SAMPLES,
            min_timeline_gap_samples: DEFAULT_MIN_TIMELINE_GAP_SAMPLES,
            transient_boundary_margin_samples: 0,
            transient_unity_tolerance: DEFAULT_TRANSIENT_RATIO_TOLERANCE,
            forbid_marker_inside_transient: true,
            forbid_non_constant_curve_in_transient: true,
            numeric_epsilon: DEFAULT_NUMERIC_EPSILON,
        }
    }

    pub fn validate(&self) -> Result<(), ElasticWarpError> {
        if self.sample_rate_hz == 0 {
            return Err(ElasticWarpError::InvalidPolicy(
                "音频采样率必须大于 0".to_string(),
            ));
        }
        if self.source_length_samples == 0 {
            return Err(ElasticWarpError::InvalidPolicy(
                "音频源采样长度必须大于 0".to_string(),
            ));
        }
        if self.min_source_gap_samples == 0 || self.min_timeline_gap_samples == 0 {
            return Err(ElasticWarpError::InvalidPolicy(
                "相邻锚点最小源间距与最小时间轴间距均必须大于 0".to_string(),
            ));
        }
        if self.source_length_samples < self.min_source_gap_samples {
            return Err(ElasticWarpError::InvalidPolicy(
                "音频源长度小于相邻锚点最小源间距约束".to_string(),
            ));
        }
        if !self.transient_unity_tolerance.is_finite()
            || self.transient_unity_tolerance < 0.0
            || self.transient_unity_tolerance > 0.05
        {
            return Err(ElasticWarpError::InvalidPolicy(
                "瞬态保护区等速容差必须位于 [0.0, 0.05] 区间内".to_string(),
            ));
        }
        if !self.numeric_epsilon.is_finite()
            || self.numeric_epsilon <= 0.0
            || self.numeric_epsilon > 1e-3
        {
            return Err(ElasticWarpError::InvalidPolicy(
                "数值容差必须位于 (0.0, 0.001] 区间内".to_string(),
            ));
        }
        self.ratio_bounds.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StretchSlopeCurve {
    Constant,
    LinearSlope { slope: f64 },
    SmoothSCurve { tension: f64 },
}

impl StretchSlopeCurve {
    pub fn validate(&self, bounds: &ElasticRatioBounds) -> Result<(), ElasticWarpError> {
        match *self {
            Self::Constant => Ok(()),
            Self::LinearSlope { slope } => {
                if !slope.is_finite() || slope.abs() > bounds.max_slope_magnitude {
                    return Err(ElasticWarpError::SlopeCurveInvalid(format!(
                        "线性斜坡参数 {:.6} 超出允许范围 [-{:.4}, {:.4}]",
                        slope, bounds.max_slope_magnitude, bounds.max_slope_magnitude
                    )));
                }
                Ok(())
            }
            Self::SmoothSCurve { tension } => {
                if !tension.is_finite() || tension.abs() > bounds.max_smooth_tension {
                    return Err(ElasticWarpError::SlopeCurveInvalid(format!(
                        "平滑过渡张力 {:.6} 超出允许范围 [-{:.4}, {:.4}]",
                        tension, bounds.max_smooth_tension, bounds.max_smooth_tension
                    )));
                }
                Ok(())
            }
        }
    }

    pub fn eval_normalized_position(&self, u: f64) -> f64 {
        let cu = u.clamp(0.0, 1.0);
        match *self {
            Self::Constant => cu,
            Self::LinearSlope { slope } => (cu + slope * cu * (cu - 1.0)).clamp(0.0, 1.0),
            Self::SmoothSCurve { tension } => {
                (cu + tension * cu * (1.0 - cu) * (1.0 - 2.0 * cu)).clamp(0.0, 1.0)
            }
        }
    }

    pub fn eval_normalized_derivative(&self, u: f64) -> f64 {
        let cu = u.clamp(0.0, 1.0);
        match *self {
            Self::Constant => 1.0,
            Self::LinearSlope { slope } => 1.0 + slope * (2.0 * cu - 1.0),
            Self::SmoothSCurve { tension } => 1.0 + tension * (1.0 - 6.0 * cu + 6.0 * cu * cu),
        }
    }

    pub fn derivative_extrema(&self) -> (f64, f64) {
        match *self {
            Self::Constant => (1.0, 1.0),
            Self::LinearSlope { slope } => {
                let abs_s = slope.abs();
                (1.0 - abs_s, 1.0 + abs_s)
            }
            Self::SmoothSCurve { tension } => {
                let edge_val = 1.0 + tension;
                let mid_val = 1.0 - 0.5 * tension;
                if edge_val <= mid_val {
                    (edge_val, mid_val)
                } else {
                    (mid_val, edge_val)
                }
            }
        }
    }

    pub fn invert_normalized_position(&self, v: f64) -> f64 {
        let target = v.clamp(0.0, 1.0);
        if target <= 0.0 {
            return 0.0;
        }
        if target >= 1.0 {
            return 1.0;
        }
        match *self {
            Self::Constant => target,
            Self::LinearSlope { slope } => {
                if slope.abs() <= SLOPE_LINEAR_ZERO_EPS {
                    return target;
                }
                let one_minus_s = 1.0 - slope;
                let disc = (one_minus_s * one_minus_s + 4.0 * slope * target).max(0.0);
                let denom = one_minus_s + disc.sqrt();
                if denom.abs() <= SLOPE_LINEAR_ZERO_EPS {
                    return target;
                }
                (2.0 * target / denom).clamp(0.0, 1.0)
            }
            Self::SmoothSCurve { tension } => {
                if tension.abs() <= SLOPE_LINEAR_ZERO_EPS {
                    return target;
                }
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
                let mut u = target;
                for _ in 0..NEWTON_MAX_ITERATIONS {
                    let f = self.eval_normalized_position(u) - target;
                    if f.abs() <= NEWTON_CONVERGENCE_EPS {
                        return u.clamp(0.0, 1.0);
                    }
                    if f < 0.0 {
                        lo = u;
                    } else {
                        hi = u;
                    }
                    let df = self.eval_normalized_derivative(u);
                    let candidate = if df > 1e-9 {
                        u - f / df
                    } else {
                        0.5 * (lo + hi)
                    };
                    u = if candidate > lo && candidate < hi {
                        candidate
                    } else {
                        0.5 * (lo + hi)
                    };
                }
                u.clamp(0.0, 1.0)
            }
        }
    }

    pub fn is_constant(&self) -> bool {
        match *self {
            Self::Constant => true,
            Self::LinearSlope { slope } => slope.abs() <= SLOPE_LINEAR_ZERO_EPS,
            Self::SmoothSCurve { tension } => tension.abs() <= SLOPE_LINEAR_ZERO_EPS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchMarker {
    pub id: StretchMarkerId,
    pub source_sample: u64,
    pub timeline_sample: u64,
    pub outgoing_curve: StretchSlopeCurve,
    pub locked: bool,
    pub label: String,
}

impl StretchMarker {
    pub fn new(id: StretchMarkerId, source_sample: u64, timeline_sample: u64) -> Self {
        Self {
            id,
            source_sample,
            timeline_sample,
            outgoing_curve: StretchSlopeCurve::Constant,
            locked: false,
            label: String::new(),
        }
    }

    pub fn with_curve(mut self, curve: StretchSlopeCurve) -> Self {
        self.outgoing_curve = curve;
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientGuardWindow {
    pub id: TransientGuardId,
    pub source_start: u64,
    pub source_end: u64,
    pub peak_sample: u64,
    pub strength_db: f64,
    pub strict_unity_lock: bool,
}

impl TransientGuardWindow {
    pub fn new(
        id: TransientGuardId,
        source_start: u64,
        source_end: u64,
        peak_sample: u64,
        strength_db: f64,
    ) -> Self {
        Self {
            id,
            source_start,
            source_end,
            peak_sample,
            strength_db,
            strict_unity_lock: true,
        }
    }

    pub fn length_samples(&self) -> u64 {
        self.source_end.saturating_sub(self.source_start)
    }

    pub fn contains_strictly_interior(&self, source_sample: u64) -> bool {
        source_sample > self.source_start && source_sample < self.source_end
    }

    pub fn overlaps_source_interval(&self, start: u64, end: u64) -> bool {
        start < self.source_end && end > self.source_start
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSegment {
    pub index: usize,
    pub start_marker_id: StretchMarkerId,
    pub end_marker_id: StretchMarkerId,
    pub source_start: u64,
    pub source_end: u64,
    pub timeline_start: u64,
    pub timeline_end: u64,
    pub curve: StretchSlopeCurve,
    pub average_ratio: f64,
    pub min_instant_ratio: f64,
    pub max_instant_ratio: f64,
    pub overlapping_transient_ids: Vec<TransientGuardId>,
}

impl WarpSegment {
    pub fn source_span(&self) -> u64 {
        self.source_end.saturating_sub(self.source_start)
    }

    pub fn timeline_span(&self) -> u64 {
        self.timeline_end.saturating_sub(self.timeline_start)
    }

    pub fn map_timeline_to_source(&self, timeline_pos: f64) -> (f64, f64) {
        let dt = self.timeline_span() as f64;
        let ds = self.source_span() as f64;
        if dt <= 0.0 {
            return (self.source_start as f64, self.average_ratio);
        }
        let u = ((timeline_pos - self.timeline_start as f64) / dt).clamp(0.0, 1.0);
        let source_pos = self.source_start as f64 + ds * self.curve.eval_normalized_position(u);
        let instant_ratio = self.average_ratio * self.curve.eval_normalized_derivative(u);
        (source_pos, instant_ratio)
    }

    pub fn map_source_to_timeline(&self, source_pos: f64) -> (f64, f64) {
        let dt = self.timeline_span() as f64;
        let ds = self.source_span() as f64;
        if ds <= 0.0 {
            return (self.timeline_start as f64, self.average_ratio);
        }
        let v = ((source_pos - self.source_start as f64) / ds).clamp(0.0, 1.0);
        let u = self.curve.invert_normalized_position(v);
        let timeline_pos = self.timeline_start as f64 + dt * u;
        let instant_ratio = self.average_ratio * self.curve.eval_normalized_derivative(u);
        (timeline_pos, instant_ratio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSampleQuery {
    pub source_pos: f64,
    pub timeline_pos: f64,
    pub instant_ratio: f64,
    pub segment_index: usize,
    pub inside_transient_guard: Option<TransientGuardId>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSamplePoint {
    pub timeline_sample: u64,
    pub source_pos: f64,
    pub instant_ratio: f64,
    pub segment_index: usize,
    pub inside_transient_guard: Option<TransientGuardId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeDragRange {
    pub marker_id: StretchMarkerId,
    pub current_timeline_sample: u64,
    pub min_timeline_sample: u64,
    pub max_timeline_sample: u64,
    pub constrained_by_transient: bool,
}

impl SafeDragRange {
    pub fn contains(&self, candidate: u64) -> bool {
        candidate >= self.min_timeline_sample && candidate <= self.max_timeline_sample
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarpGridViolation {
    SourceOrderFolded(StretchMarkerId, StretchMarkerId, u64, u64),
    TimelineOrderFolded(StretchMarkerId, StretchMarkerId, u64, u64),
    SourceGapTooSmall(StretchMarkerId, StretchMarkerId, u64, u64),
    TimelineGapTooSmall(StretchMarkerId, StretchMarkerId, u64, u64),
    LocalRatioBelowMin(usize, f64, f64),
    LocalRatioAboveMax(usize, f64, f64),
    SlopeOutOfRange(StretchMarkerId, String),
    MarkerInsideTransientGuard(StretchMarkerId, TransientGuardId, u64),
    TransientWindowStretched(usize, TransientGuardId, f64, f64),
    MarkerOutOfSourceBounds(StretchMarkerId, u64, u64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpGridValidationReport {
    pub is_valid: bool,
    pub marker_count: usize,
    pub segment_count: usize,
    pub transient_guard_count: usize,
    pub global_min_ratio: f64,
    pub global_max_ratio: f64,
    pub violations: Vec<WarpGridViolation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticWarpError {
    InvalidPolicy(String),
    DuplicateMarkerId(u64),
    MarkerNotFound(u64),
    DuplicateTransientGuardId(u64),
    TransientGuardNotFound(u64),
    InvalidTransientWindow(u64, u64, u64, u64),
    OverlappingTransientWindow(u64, u64),
    NegativeFoldDetected(&'static str, u64, u64),
    MinimumSpacingViolated(&'static str, u64, u64),
    LocalRatioOutOfBounds(usize, f64, f64, f64, f64),
    TransientProtectionViolated(u64, String),
    SlopeCurveInvalid(String),
    LockedMarkerImmutable(u64),
    InsufficientMarkers(usize),
    PositionOutOfRange(&'static str, f64, f64, f64),
    InvalidSamplingStep(u64),
    WarpTableTooLarge(usize, usize),
}

impl fmt::Display for ElasticWarpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "弹性拉伸策略无效：{}", msg),
            Self::DuplicateMarkerId(id) => write!(f, "拉伸锚点编号 {} 已存在", id),
            Self::MarkerNotFound(id) => write!(f, "未找到编号为 {} 的拉伸锚点", id),
            Self::DuplicateTransientGuardId(id) => write!(f, "瞬态保护区编号 {} 已存在", id),
            Self::TransientGuardNotFound(id) => write!(f, "未找到编号为 {} 的瞬态保护区", id),
            Self::InvalidTransientWindow(id, start, end, peak) => write!(
                f,
                "瞬态保护区 {} 区间无效：起点 {}、终点 {}、峰值 {}",
                id, start, end, peak
            ),
            Self::OverlappingTransientWindow(new_id, existing_id) => write!(
                f,
                "瞬态保护区 {} 与既有瞬态保护区 {} 存在重叠",
                new_id, existing_id
            ),
            Self::NegativeFoldDetected(axis, prev_val, next_val) => write!(
                f,
                "检测到{}负向折叠：后继位置 {} 不大于前驱位置 {}",
                axis, next_val, prev_val
            ),
            Self::MinimumSpacingViolated(axis, actual_gap, min_gap) => write!(
                f,
                "相邻锚点{}间距 {} 小于最小保护间距 {}",
                axis, actual_gap, min_gap
            ),
            Self::LocalRatioOutOfBounds(seg_idx, min_r, max_r, lo, hi) => write!(
                f,
                "第 {} 段局部瞬时拉伸比 [{:.4}, {:.4}] 超出允许范围 [{:.4}, {:.4}]",
                seg_idx, min_r, max_r, lo, hi
            ),
            Self::TransientProtectionViolated(id, detail) => {
                write!(f, "违反瞬态保护区 {} 约束：{}", id, detail)
            }
            Self::SlopeCurveInvalid(detail) => write!(f, "变速斜坡曲线配置无效：{}", detail),
            Self::LockedMarkerImmutable(id) => write!(f, "拉伸锚点 {} 已锁定，禁止修改或删除", id),
            Self::InsufficientMarkers(count) => write!(
                f,
                "有效拉伸锚点数量为 {}，至少需要 2 个锚点以构成映射段",
                count
            ),
            Self::PositionOutOfRange(axis, pos, start, end) => write!(
                f,
                "{}位置 {:.3} 超出映射表有效范围 [{:.3}, {:.3}]",
                axis, pos, start, end
            ),
            Self::InvalidSamplingStep(step) => {
                write!(f, "映射表采样步长 {} 无效，必须大于 0", step)
            }
            Self::WarpTableTooLarge(req, max) => {
                write!(f, "映射表采样点数 {} 超出上限 {}", req, max)
            }
        }
    }
}

impl Error for ElasticWarpError {}

#[derive(Debug, Clone)]
pub struct ElasticWarpGridSpec {
    clip_id: ClipId,
    policy: ElasticStretchPolicy,
    markers: BTreeMap<StretchMarkerId, StretchMarker>,
    transient_guards: BTreeMap<TransientGuardId, TransientGuardWindow>,
}

impl ElasticWarpGridSpec {
    pub fn new(clip_id: ClipId, policy: ElasticStretchPolicy) -> Result<Self, ElasticWarpError> {
        policy.validate()?;
        Ok(Self {
            clip_id,
            policy,
            markers: BTreeMap::new(),
            transient_guards: BTreeMap::new(),
        })
    }

    pub fn new_with_boundary_markers(
        clip_id: ClipId,
        policy: ElasticStretchPolicy,
        start_id: StretchMarkerId,
        end_id: StretchMarkerId,
    ) -> Result<Self, ElasticWarpError> {
        if start_id == end_id {
            return Err(ElasticWarpError::DuplicateMarkerId(start_id.0));
        }
        let mut spec = Self::new(clip_id, policy)?;
        spec.markers.insert(
            start_id,
            StretchMarker::new(start_id, 0, 0)
                .with_locked(true)
                .with_label("片段起点"),
        );
        spec.markers.insert(
            end_id,
            StretchMarker::new(
                end_id,
                policy.source_length_samples,
                policy.source_length_samples,
            )
            .with_locked(true)
            .with_label("片段终点"),
        );
        Ok(spec)
    }

    pub fn clip_id(&self) -> ClipId {
        self.clip_id
    }

    pub fn policy(&self) -> ElasticStretchPolicy {
        self.policy
    }

    pub fn set_policy(
        &mut self,
        next_policy: ElasticStretchPolicy,
    ) -> Result<(), ElasticWarpError> {
        next_policy.validate()?;
        let prev_policy = self.policy;
        self.policy = next_policy;
        let report = self.validate_grid();
        if !report.is_valid {
            self.policy = prev_policy;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &next_policy,
            ));
        }
        Ok(())
    }

    pub fn add_transient_guard(
        &mut self,
        guard: TransientGuardWindow,
    ) -> Result<(), ElasticWarpError> {
        if self.transient_guards.contains_key(&guard.id) {
            return Err(ElasticWarpError::DuplicateTransientGuardId(guard.id.0));
        }
        if guard.source_start >= guard.source_end
            || guard.source_end > self.policy.source_length_samples
            || guard.peak_sample < guard.source_start
            || guard.peak_sample > guard.source_end
            || !guard.strength_db.is_finite()
        {
            return Err(ElasticWarpError::InvalidTransientWindow(
                guard.id.0,
                guard.source_start,
                guard.source_end,
                guard.peak_sample,
            ));
        }
        for existing in self.transient_guards.values() {
            if guard.overlaps_source_interval(existing.source_start, existing.source_end) {
                return Err(ElasticWarpError::OverlappingTransientWindow(
                    guard.id.0,
                    existing.id.0,
                ));
            }
        }
        self.transient_guards.insert(guard.id, guard);
        let report = self.validate_grid();
        if !report.is_valid {
            self.transient_guards.remove(&guard.id);
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok(())
    }

    pub fn protect_transient_with_boundary_markers(
        &mut self,
        guard_id: TransientGuardId,
        start_marker_id: StretchMarkerId,
        end_marker_id: StretchMarkerId,
    ) -> Result<(StretchMarkerId, StretchMarkerId), ElasticWarpError> {
        if start_marker_id == end_marker_id {
            return Err(ElasticWarpError::DuplicateMarkerId(start_marker_id.0));
        }
        let guard = self
            .transient_guards
            .get(&guard_id)
            .copied()
            .ok_or(ElasticWarpError::TransientGuardNotFound(guard_id.0))?;
        if self.markers.contains_key(&start_marker_id) {
            return Err(ElasticWarpError::DuplicateMarkerId(start_marker_id.0));
        }
        if self.markers.contains_key(&end_marker_id) {
            return Err(ElasticWarpError::DuplicateMarkerId(end_marker_id.0));
        }
        let mapped_start = self.map_source_to_timeline(guard.source_start as f64)?;
        let tl_start = mapped_start.timeline_pos.round().max(0.0) as u64;
        let tl_end = tl_start.saturating_add(guard.length_samples());
        let snapshot = self.markers.clone();
        self.markers.insert(
            start_marker_id,
            StretchMarker::new(start_marker_id, guard.source_start, tl_start)
                .with_curve(StretchSlopeCurve::Constant)
                .with_locked(true)
                .with_label(format!("瞬态保护起点-{}", guard_id.0)),
        );
        self.markers.insert(
            end_marker_id,
            StretchMarker::new(end_marker_id, guard.source_end, tl_end)
                .with_curve(StretchSlopeCurve::Constant)
                .with_locked(true)
                .with_label(format!("瞬态保护终点-{}", guard_id.0)),
        );
        let report = self.validate_grid();
        if !report.is_valid {
            self.markers = snapshot;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok((start_marker_id, end_marker_id))
    }

    pub fn insert_marker(&mut self, marker: StretchMarker) -> Result<(), ElasticWarpError> {
        if self.markers.contains_key(&marker.id) {
            return Err(ElasticWarpError::DuplicateMarkerId(marker.id.0));
        }
        if marker.source_sample > self.policy.source_length_samples {
            return Err(ElasticWarpError::PositionOutOfRange(
                "源采样",
                marker.source_sample as f64,
                0.0,
                self.policy.source_length_samples as f64,
            ));
        }
        marker.outgoing_curve.validate(&self.policy.ratio_bounds)?;
        self.check_marker_against_transient_interior(marker.id, marker.source_sample)?;

        let mut candidate = marker;
        let snapshot = self.markers.clone();
        if self.policy.ratio_bounds.clamp_mode == RatioClampMode::ClampToBounds
            && !self.markers.is_empty()
            && let Some(clamped_tl) = self.compute_clamped_timeline_for_insert(
                candidate.source_sample,
                candidate.timeline_sample,
            )?
        {
            candidate.timeline_sample = clamped_tl;
        }
        self.markers.insert(candidate.id, candidate);
        let report = self.validate_grid();
        if !report.is_valid {
            self.markers = snapshot;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok(())
    }

    pub fn remove_marker(
        &mut self,
        id: StretchMarkerId,
    ) -> Result<StretchMarker, ElasticWarpError> {
        let existing = self
            .markers
            .get(&id)
            .cloned()
            .ok_or(ElasticWarpError::MarkerNotFound(id.0))?;
        if existing.locked {
            return Err(ElasticWarpError::LockedMarkerImmutable(id.0));
        }
        let snapshot = self.markers.clone();
        self.markers.remove(&id);
        let report = self.validate_grid();
        if !report.is_valid {
            self.markers = snapshot;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok(existing)
    }

    pub fn set_marker_curve(
        &mut self,
        id: StretchMarkerId,
        curve: StretchSlopeCurve,
    ) -> Result<(), ElasticWarpError> {
        curve.validate(&self.policy.ratio_bounds)?;
        let snapshot = self.markers.clone();
        let marker = self
            .markers
            .get_mut(&id)
            .ok_or(ElasticWarpError::MarkerNotFound(id.0))?;
        marker.outgoing_curve = curve;
        let report = self.validate_grid();
        if !report.is_valid {
            self.markers = snapshot;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok(())
    }

    pub fn move_marker_timeline(
        &mut self,
        id: StretchMarkerId,
        requested_timeline_sample: u64,
    ) -> Result<u64, ElasticWarpError> {
        let existing = self
            .markers
            .get(&id)
            .cloned()
            .ok_or(ElasticWarpError::MarkerNotFound(id.0))?;
        if existing.locked {
            return Err(ElasticWarpError::LockedMarkerImmutable(id.0));
        }
        let target_timeline = match self.policy.ratio_bounds.clamp_mode {
            RatioClampMode::StrictReject => requested_timeline_sample,
            RatioClampMode::ClampToBounds => {
                let safe_range = self.compute_safe_timeline_drag_range(id)?;
                requested_timeline_sample.clamp(
                    safe_range.min_timeline_sample,
                    safe_range.max_timeline_sample,
                )
            }
        };
        let snapshot = self.markers.clone();
        if let Some(m) = self.markers.get_mut(&id) {
            m.timeline_sample = target_timeline;
        }
        let report = self.validate_grid();
        if !report.is_valid {
            self.markers = snapshot;
            return Err(Self::first_violation_to_error(
                &report.violations,
                &self.policy,
            ));
        }
        Ok(target_timeline)
    }

    pub fn compute_safe_timeline_drag_range(
        &self,
        id: StretchMarkerId,
    ) -> Result<SafeDragRange, ElasticWarpError> {
        let ordered = self.ordered_markers();
        let pos = ordered
            .iter()
            .position(|m| m.id == id)
            .ok_or(ElasticWarpError::MarkerNotFound(id.0))?;
        let current = &ordered[pos];
        let mut lo = 0_u64;
        let mut hi = u64::MAX / 4;
        let mut constrained_by_transient = false;

        if pos > 0 {
            let prev = &ordered[pos - 1];
            let (seg_min_dt, seg_max_dt, has_tr) = self.segment_dt_bounds(
                prev.source_sample,
                current.source_sample,
                prev.outgoing_curve,
            );
            constrained_by_transient |= has_tr;
            lo = lo.max(prev.timeline_sample.saturating_add(seg_min_dt));
            hi = hi.min(prev.timeline_sample.saturating_add(seg_max_dt));
        }
        if pos + 1 < ordered.len() {
            let next = &ordered[pos + 1];
            let (seg_min_dt, seg_max_dt, has_tr) = self.segment_dt_bounds(
                current.source_sample,
                next.source_sample,
                current.outgoing_curve,
            );
            constrained_by_transient |= has_tr;
            lo = lo.max(next.timeline_sample.saturating_sub(seg_max_dt));
            hi = hi.min(next.timeline_sample.saturating_sub(seg_min_dt));
        }
        if lo > hi {
            return Err(ElasticWarpError::LocalRatioOutOfBounds(
                pos.saturating_sub(1),
                0.0,
                0.0,
                self.policy.ratio_bounds.min_ratio,
                self.policy.ratio_bounds.max_ratio,
            ));
        }
        Ok(SafeDragRange {
            marker_id: id,
            current_timeline_sample: current.timeline_sample,
            min_timeline_sample: lo,
            max_timeline_sample: hi,
            constrained_by_transient,
        })
    }

    pub fn ordered_markers(&self) -> Vec<StretchMarker> {
        let mut list: Vec<StretchMarker> = self.markers.values().cloned().collect();
        list.sort_by(|a, b| {
            a.source_sample
                .cmp(&b.source_sample)
                .then_with(|| a.timeline_sample.cmp(&b.timeline_sample))
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    pub fn build_segments(&self) -> Result<Vec<WarpSegment>, ElasticWarpError> {
        let ordered = self.ordered_markers();
        if ordered.len() < 2 {
            return Err(ElasticWarpError::InsufficientMarkers(ordered.len()));
        }
        let mut segments = Vec::with_capacity(ordered.len() - 1);
        for idx in 0..(ordered.len() - 1) {
            let prev = &ordered[idx];
            let next = &ordered[idx + 1];
            if next.source_sample <= prev.source_sample {
                return Err(ElasticWarpError::NegativeFoldDetected(
                    "源采样",
                    prev.source_sample,
                    next.source_sample,
                ));
            }
            if next.timeline_sample <= prev.timeline_sample {
                return Err(ElasticWarpError::NegativeFoldDetected(
                    "时间轴",
                    prev.timeline_sample,
                    next.timeline_sample,
                ));
            }
            let ds = (next.source_sample - prev.source_sample) as f64;
            let dt = (next.timeline_sample - prev.timeline_sample) as f64;
            let avg_ratio = ds / dt;
            let (d_min, d_max) = prev.outgoing_curve.derivative_extrema();
            let overlapping_transient_ids = self
                .transient_guards
                .values()
                .filter(|g| g.overlaps_source_interval(prev.source_sample, next.source_sample))
                .map(|g| g.id)
                .collect();
            segments.push(WarpSegment {
                index: idx,
                start_marker_id: prev.id,
                end_marker_id: next.id,
                source_start: prev.source_sample,
                source_end: next.source_sample,
                timeline_start: prev.timeline_sample,
                timeline_end: next.timeline_sample,
                curve: prev.outgoing_curve,
                average_ratio: avg_ratio,
                min_instant_ratio: avg_ratio * d_min,
                max_instant_ratio: avg_ratio * d_max,
                overlapping_transient_ids,
            });
        }
        Ok(segments)
    }

    pub fn validate_grid(&self) -> WarpGridValidationReport {
        let ordered = self.ordered_markers();
        let mut violations = Vec::new();
        let mut global_min_ratio = f64::INFINITY;
        let mut global_max_ratio = 0.0_f64;
        let eps = self.policy.numeric_epsilon;

        for marker in &ordered {
            if marker.source_sample > self.policy.source_length_samples {
                violations.push(WarpGridViolation::MarkerOutOfSourceBounds(
                    marker.id,
                    marker.source_sample,
                    self.policy.source_length_samples,
                ));
            }
            if let Err(ElasticWarpError::SlopeCurveInvalid(detail)) =
                marker.outgoing_curve.validate(&self.policy.ratio_bounds)
            {
                violations.push(WarpGridViolation::SlopeOutOfRange(marker.id, detail));
            }
            if self.policy.forbid_marker_inside_transient {
                for guard in self.transient_guards.values() {
                    if guard.contains_strictly_interior(marker.source_sample) {
                        violations.push(WarpGridViolation::MarkerInsideTransientGuard(
                            marker.id,
                            guard.id,
                            marker.source_sample,
                        ));
                    }
                }
            }
        }

        let segment_count = ordered.len().saturating_sub(1);
        for idx in 0..segment_count {
            let prev = &ordered[idx];
            let next = &ordered[idx + 1];
            let mut folded = false;
            if next.source_sample <= prev.source_sample {
                folded = true;
                violations.push(WarpGridViolation::SourceOrderFolded(
                    prev.id,
                    next.id,
                    prev.source_sample,
                    next.source_sample,
                ));
            }
            if next.timeline_sample <= prev.timeline_sample {
                folded = true;
                violations.push(WarpGridViolation::TimelineOrderFolded(
                    prev.id,
                    next.id,
                    prev.timeline_sample,
                    next.timeline_sample,
                ));
            }
            if folded {
                continue;
            }
            let src_gap = next.source_sample - prev.source_sample;
            let tl_gap = next.timeline_sample - prev.timeline_sample;
            if src_gap < self.policy.min_source_gap_samples {
                violations.push(WarpGridViolation::SourceGapTooSmall(
                    prev.id,
                    next.id,
                    src_gap,
                    self.policy.min_source_gap_samples,
                ));
            }
            if tl_gap < self.policy.min_timeline_gap_samples {
                violations.push(WarpGridViolation::TimelineGapTooSmall(
                    prev.id,
                    next.id,
                    tl_gap,
                    self.policy.min_timeline_gap_samples,
                ));
            }

            let avg_ratio = (src_gap as f64) / (tl_gap as f64);
            let (d_min, d_max) = prev.outgoing_curve.derivative_extrema();
            let min_instant = avg_ratio * d_min;
            let max_instant = avg_ratio * d_max;
            global_min_ratio = global_min_ratio.min(min_instant);
            global_max_ratio = global_max_ratio.max(max_instant);

            if min_instant + eps < self.policy.ratio_bounds.min_ratio {
                violations.push(WarpGridViolation::LocalRatioBelowMin(
                    idx,
                    min_instant,
                    self.policy.ratio_bounds.min_ratio,
                ));
            }
            if max_instant - eps > self.policy.ratio_bounds.max_ratio {
                violations.push(WarpGridViolation::LocalRatioAboveMax(
                    idx,
                    max_instant,
                    self.policy.ratio_bounds.max_ratio,
                ));
            }

            for guard in self.transient_guards.values() {
                if !guard.strict_unity_lock
                    || !guard.overlaps_source_interval(prev.source_sample, next.source_sample)
                {
                    continue;
                }
                let tol = self.policy.transient_unity_tolerance;
                let curve_bad = self.policy.forbid_non_constant_curve_in_transient
                    && !prev.outgoing_curve.is_constant();
                let ratio_bad =
                    (min_instant - 1.0).abs() > tol + eps || (max_instant - 1.0).abs() > tol + eps;
                if curve_bad || ratio_bad {
                    violations.push(WarpGridViolation::TransientWindowStretched(
                        idx,
                        guard.id,
                        min_instant,
                        max_instant,
                    ));
                }
            }
        }

        WarpGridValidationReport {
            is_valid: violations.is_empty(),
            marker_count: ordered.len(),
            segment_count,
            transient_guard_count: self.transient_guards.len(),
            global_min_ratio: if global_min_ratio.is_finite() {
                global_min_ratio
            } else {
                1.0
            },
            global_max_ratio: if global_max_ratio > 0.0 {
                global_max_ratio
            } else {
                1.0
            },
            violations,
        }
    }

    pub fn map_timeline_to_source(
        &self,
        timeline_pos: f64,
    ) -> Result<WarpSampleQuery, ElasticWarpError> {
        let segments = self.build_segments()?;
        let (seg_idx, clamped_tl) =
            Self::locate_segment(&segments, timeline_pos, true, self.policy.numeric_epsilon)?;
        let (source_pos, instant_ratio) = segments[seg_idx].map_timeline_to_source(clamped_tl);
        Ok(WarpSampleQuery {
            source_pos,
            timeline_pos: clamped_tl,
            instant_ratio,
            segment_index: seg_idx,
            inside_transient_guard: self.find_transient_containing_source(source_pos),
        })
    }

    pub fn map_source_to_timeline(
        &self,
        source_pos: f64,
    ) -> Result<WarpSampleQuery, ElasticWarpError> {
        let segments = self.build_segments()?;
        let (seg_idx, clamped_src) =
            Self::locate_segment(&segments, source_pos, false, self.policy.numeric_epsilon)?;
        let (timeline_pos, instant_ratio) = segments[seg_idx].map_source_to_timeline(clamped_src);
        Ok(WarpSampleQuery {
            source_pos: clamped_src,
            timeline_pos,
            instant_ratio,
            segment_index: seg_idx,
            inside_transient_guard: self.find_transient_containing_source(clamped_src),
        })
    }

    pub fn build_warp_table(
        &self,
        step_timeline_samples: u64,
    ) -> Result<Vec<WarpSamplePoint>, ElasticWarpError> {
        if step_timeline_samples == 0 {
            return Err(ElasticWarpError::InvalidSamplingStep(step_timeline_samples));
        }
        let segments = self.build_segments()?;
        let tl_start = segments[0].timeline_start;
        let tl_end = segments[segments.len() - 1].timeline_end;
        let estimated = (tl_end.saturating_sub(tl_start) / step_timeline_samples) as usize + 2;
        if estimated > MAX_WARP_TABLE_POINTS {
            return Err(ElasticWarpError::WarpTableTooLarge(
                estimated,
                MAX_WARP_TABLE_POINTS,
            ));
        }
        let mut table = Vec::with_capacity(estimated);
        let mut cursor = tl_start;
        let mut seg_idx = 0_usize;
        loop {
            while seg_idx + 1 < segments.len() && cursor > segments[seg_idx].timeline_end {
                seg_idx += 1;
            }
            let (source_pos, instant_ratio) =
                segments[seg_idx].map_timeline_to_source(cursor as f64);
            table.push(WarpSamplePoint {
                timeline_sample: cursor,
                source_pos,
                instant_ratio,
                segment_index: seg_idx,
                inside_transient_guard: self.find_transient_containing_source(source_pos),
            });
            if cursor >= tl_end {
                break;
            }
            let next_cursor = cursor.saturating_add(step_timeline_samples);
            cursor = next_cursor.min(tl_end);
        }
        Ok(table)
    }

    fn locate_segment(
        segments: &[WarpSegment],
        pos: f64,
        by_timeline: bool,
        eps: f64,
    ) -> Result<(usize, f64), ElasticWarpError> {
        let axis = if by_timeline {
            "时间轴"
        } else {
            "源采样"
        };
        if !pos.is_finite() {
            return Err(ElasticWarpError::PositionOutOfRange(axis, pos, 0.0, 0.0));
        }
        let first = &segments[0];
        let last = &segments[segments.len() - 1];
        let (range_start, range_end) = if by_timeline {
            (first.timeline_start as f64, last.timeline_end as f64)
        } else {
            (first.source_start as f64, last.source_end as f64)
        };
        if pos < range_start - eps || pos > range_end + eps {
            return Err(ElasticWarpError::PositionOutOfRange(
                axis,
                pos,
                range_start,
                range_end,
            ));
        }
        let clamped = pos.clamp(range_start, range_end);
        let seg_idx = match segments.binary_search_by(|seg| {
            let (s, e) = if by_timeline {
                (seg.timeline_start as f64, seg.timeline_end as f64)
            } else {
                (seg.source_start as f64, seg.source_end as f64)
            };
            if clamped < s {
                Ordering::Greater
            } else if clamped > e {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        }) {
            Ok(i) => i,
            Err(i) => i.min(segments.len() - 1),
        };
        Ok((seg_idx, clamped))
    }

    fn segment_dt_bounds(
        &self,
        source_start: u64,
        source_end: u64,
        curve: StretchSlopeCurve,
    ) -> (u64, u64, bool) {
        let ds = source_end.saturating_sub(source_start) as f64;
        let (d_min, d_max) = curve.derivative_extrema();
        let has_tr = self.segment_has_strict_transient(source_start, source_end);
        let bounds = &self.policy.ratio_bounds;
        let (eff_min, eff_max) = if has_tr {
            let tol = self.policy.transient_unity_tolerance;
            (
                (1.0 - tol).max(bounds.min_ratio),
                (1.0 + tol).min(bounds.max_ratio),
            )
        } else {
            (bounds.min_ratio, bounds.max_ratio)
        };
        let min_dt = (((ds * d_max) / eff_max).ceil().max(1.0) as u64)
            .max(self.policy.min_timeline_gap_samples);
        let max_dt = ((ds * d_min) / eff_min).floor().max(1.0) as u64;
        (min_dt, max_dt, has_tr)
    }

    fn check_marker_against_transient_interior(
        &self,
        marker_id: StretchMarkerId,
        source_sample: u64,
    ) -> Result<(), ElasticWarpError> {
        if !self.policy.forbid_marker_inside_transient {
            return Ok(());
        }
        let margin = self.policy.transient_boundary_margin_samples;
        for guard in self.transient_guards.values() {
            if guard.contains_strictly_interior(source_sample) {
                return Err(ElasticWarpError::TransientProtectionViolated(
                    guard.id.0,
                    format!(
                        "锚点 {} 的源采样 {} 落入瞬态保护区 ({}, {}) 内部",
                        marker_id.0, source_sample, guard.source_start, guard.source_end
                    ),
                ));
            }
            if margin > 0
                && source_sample != guard.source_start
                && source_sample != guard.source_end
            {
                let near_start = source_sample.abs_diff(guard.source_start) < margin;
                let near_end = source_sample.abs_diff(guard.source_end) < margin;
                if near_start || near_end {
                    return Err(ElasticWarpError::TransientProtectionViolated(
                        guard.id.0,
                        format!(
                            "锚点 {} 距离瞬态保护区边界小于保护边距 {}",
                            marker_id.0, margin
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    fn segment_has_strict_transient(&self, source_start: u64, source_end: u64) -> bool {
        self.transient_guards
            .values()
            .any(|g| g.strict_unity_lock && g.overlaps_source_interval(source_start, source_end))
    }

    fn find_transient_containing_source(&self, source_pos: f64) -> Option<TransientGuardId> {
        self.transient_guards
            .values()
            .find(|g| source_pos >= g.source_start as f64 && source_pos <= g.source_end as f64)
            .map(|g| g.id)
    }

    fn compute_clamped_timeline_for_insert(
        &self,
        source_sample: u64,
        requested_timeline: u64,
    ) -> Result<Option<u64>, ElasticWarpError> {
        let ordered = self.ordered_markers();
        let mut prev_marker: Option<&StretchMarker> = None;
        let mut next_marker: Option<&StretchMarker> = None;
        for m in &ordered {
            if m.source_sample == source_sample {
                return Err(ElasticWarpError::NegativeFoldDetected(
                    "源采样",
                    m.source_sample,
                    source_sample,
                ));
            }
            if m.source_sample < source_sample {
                prev_marker = Some(m);
            } else if next_marker.is_none() {
                next_marker = Some(m);
            }
        }
        let mut lo = 0_u64;
        let mut hi = u64::MAX / 4;
        if let Some(prev) = prev_marker {
            let (min_dt, max_dt, _) =
                self.segment_dt_bounds(prev.source_sample, source_sample, prev.outgoing_curve);
            lo = lo.max(prev.timeline_sample.saturating_add(min_dt));
            hi = hi.min(prev.timeline_sample.saturating_add(max_dt));
        }
        if let Some(next) = next_marker {
            let (min_dt, max_dt, _) = self.segment_dt_bounds(
                source_sample,
                next.source_sample,
                StretchSlopeCurve::Constant,
            );
            lo = lo.max(next.timeline_sample.saturating_sub(max_dt));
            hi = hi.min(next.timeline_sample.saturating_sub(min_dt));
        }
        if lo > hi {
            return Ok(None);
        }
        Ok(Some(requested_timeline.clamp(lo, hi)))
    }

    fn first_violation_to_error(
        violations: &[WarpGridViolation],
        policy: &ElasticStretchPolicy,
    ) -> ElasticWarpError {
        let first = match violations.first() {
            Some(v) => v,
            None => return ElasticWarpError::InvalidPolicy("未知网格校验异常".to_string()),
        };
        match first {
            WarpGridViolation::SourceOrderFolded(_, _, prev_v, next_v) => {
                ElasticWarpError::NegativeFoldDetected("源采样", *prev_v, *next_v)
            }
            WarpGridViolation::TimelineOrderFolded(_, _, prev_v, next_v) => {
                ElasticWarpError::NegativeFoldDetected("时间轴", *prev_v, *next_v)
            }
            WarpGridViolation::SourceGapTooSmall(_, _, actual, min_g) => {
                ElasticWarpError::MinimumSpacingViolated("源采样", *actual, *min_g)
            }
            WarpGridViolation::TimelineGapTooSmall(_, _, actual, min_g) => {
                ElasticWarpError::MinimumSpacingViolated("时间轴", *actual, *min_g)
            }
            WarpGridViolation::LocalRatioBelowMin(seg_idx, ratio, _)
            | WarpGridViolation::LocalRatioAboveMax(seg_idx, ratio, _) => {
                ElasticWarpError::LocalRatioOutOfBounds(
                    *seg_idx,
                    *ratio,
                    *ratio,
                    policy.ratio_bounds.min_ratio,
                    policy.ratio_bounds.max_ratio,
                )
            }
            WarpGridViolation::SlopeOutOfRange(_, detail) => {
                ElasticWarpError::SlopeCurveInvalid(detail.clone())
            }
            WarpGridViolation::MarkerInsideTransientGuard(mid, gid, sample) => {
                ElasticWarpError::TransientProtectionViolated(
                    gid.0,
                    format!("锚点 {} 位于瞬态保护区内部采样 {}", mid.0, sample),
                )
            }
            WarpGridViolation::TransientWindowStretched(seg_idx, gid, min_r, max_r) => {
                ElasticWarpError::TransientProtectionViolated(
                    gid.0,
                    format!(
                        "第 {} 段覆盖瞬态保护区且瞬时速率 [{:.4}, {:.4}] 偏离 1.0 禁止拉伸约束",
                        seg_idx, min_r, max_r
                    ),
                )
            }
            WarpGridViolation::MarkerOutOfSourceBounds(_, sample, len) => {
                ElasticWarpError::PositionOutOfRange("源采样", *sample as f64, 0.0, *len as f64)
            }
        }
    }
}
