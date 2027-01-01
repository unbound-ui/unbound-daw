use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_TIME_SPAN: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_DERIV_EPS: f64 = 1e-10;
const DEFAULT_TIME_TOL: f64 = 1e-9;
const DEFAULT_MAX_ITERS: usize = 32;
const DEFAULT_MAX_ERROR: f64 = 1e-3;
const DEFAULT_MAX_DEPTH: u8 = 12;
const DEFAULT_MAX_SAMPLES: usize = 4096;
const DEFAULT_DEDUP_TIME_EPS: f64 = 1e-9;
const DEFAULT_SLOPE_WARN: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TensionModel {
    SymmetricalEase,
    HoldWeighted,
    LinearRelaxed,
    TangentAnchored,
    CustomClamped,
}

impl TensionModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SymmetricalEase => "对称缓动张力模型",
            Self::HoldWeighted => "保持加权张力模型",
            Self::LinearRelaxed => "线性松弛张力模型",
            Self::TangentAnchored => "切线锚定张力模型",
            Self::CustomClamped => "自定义钳位张力模型",
        }
    }
}

impl fmt::Display for TensionModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonotonicClampMode {
    ClampToSegment,
    ScaleHandles,
    RejectNonMonotonic,
}

impl MonotonicClampMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToSegment => "钳位至时间区间",
            Self::ScaleHandles => "等比缩放控制柄",
            Self::RejectNonMonotonic => "拒绝非单调控制点",
        }
    }
}

impl fmt::Display for MonotonicClampMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionStrategy {
    ChordMidpointError,
    AreaFlatnessError,
    HybridError,
}

impl SubdivisionStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ChordMidpointError => "弦中点误差细分",
            Self::AreaFlatnessError => "平坦度距离细分",
            Self::HybridError => "混合误差细分",
        }
    }
}

impl fmt::Display for SubdivisionStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InverseSolverMethod {
    NewtonRaphson,
    NewtonWithBisectionFallback,
    BisectionOnly,
}

impl InverseSolverMethod {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NewtonRaphson => "牛顿迭代法",
            Self::NewtonWithBisectionFallback => "牛顿迭代与二分回退",
            Self::BisectionOnly => "纯二分法",
        }
    }
}

impl fmt::Display for InverseSolverMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BakeDiagnosticKind {
    HandleClampedForMonotonicity,
    OutOfRangeValueClamped,
    NewtonFallbackToBisection,
    MaxDepthReached,
    MaxSamplesReached,
    DegenerateZeroSpan,
    NearVerticalSlope,
}

impl BakeDiagnosticKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HandleClampedForMonotonicity => "控制柄已为单调性钳位",
            Self::OutOfRangeValueClamped => "越界采样值已钳位",
            Self::NewtonFallbackToBisection => "牛顿迭代已回退二分法",
            Self::MaxDepthReached => "已达到最大细分深度",
            Self::MaxSamplesReached => "已达到最大采样点预算",
            Self::DegenerateZeroSpan => "检测到零跨度退化区间",
            Self::NearVerticalSlope => "检测到近垂直陡峭斜率",
        }
    }
}

impl fmt::Display for BakeDiagnosticKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BakeError {
    InvalidTimeSpan,
    NonFiniteCoordinate,
    NonFiniteTension,
    TensionOutOfRange,
    NonMonotonicControlPoints,
    InvalidBakeConfig,
    SolverDidNotConverge,
    TimeOutOfBounds,
    EmptySegmentList,
    DiscontinuousSegments,
    SampleBudgetExceeded,
    ValueOutOfBounds,
}

impl BakeError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidTimeSpan => "时间跨度无效，终点时间必须大于起点时间且不小于最小容差",
            Self::NonFiniteCoordinate => "控制点或输入参数包含非有限浮点数",
            Self::NonFiniteTension => "张力系数或偏置系数包含非有限浮点数",
            Self::TensionOutOfRange => "张力系数或偏置系数超出合法范围",
            Self::NonMonotonicControlPoints => "三次贝塞尔控制点横坐标不满足单调递增约束",
            Self::InvalidBakeConfig => "烘焙精度、细分深度、采样预算或数值边界配置无效",
            Self::SolverDidNotConverge => "时间反函数求解器在最大迭代次数内未收敛",
            Self::TimeOutOfBounds => "目标查询时间超出曲线有效时间区间",
            Self::EmptySegmentList => "待烘焙的曲线分段列表不能为空",
            Self::DiscontinuousSegments => "相邻曲线分段的端点时间或数值不连续",
            Self::SampleBudgetExceeded => "烘焙结果超出允许的最大采样点数限制",
            Self::ValueOutOfBounds => "采样数值超出允许的边界范围",
        }
    }
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BakeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlPoint2d {
    pub x: f64,
    pub y: f64,
}

impl ControlPoint2d {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn validate(self) -> Result<(), BakeError> {
        if !self.x.is_finite() || !self.y.is_finite() {
            return Err(BakeError::NonFiniteCoordinate);
        }
        Ok(())
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensionSpec {
    pub model: TensionModel,
    pub out_tension: f64,
    pub in_tension: f64,
    pub out_bias: f64,
    pub in_bias: f64,
}

impl TensionSpec {
    pub fn linear() -> Self {
        Self {
            model: TensionModel::LinearRelaxed,
            out_tension: 1.0 / 3.0,
            in_tension: 1.0 / 3.0,
            out_bias: 0.0,
            in_bias: 0.0,
        }
    }

    pub fn ease_in_out(strength: f64) -> Self {
        let clamped = strength.clamp(0.0, 1.0);
        let t = (1.0 / 3.0) + clamped * (1.0 / 3.0);
        Self {
            model: TensionModel::SymmetricalEase,
            out_tension: t,
            in_tension: t,
            out_bias: -0.5 * clamped,
            in_bias: 0.5 * clamped,
        }
    }

    pub fn fast_attack(strength: f64) -> Self {
        let clamped = strength.clamp(0.0, 1.0);
        Self {
            model: TensionModel::HoldWeighted,
            out_tension: 0.15 + 0.15 * (1.0 - clamped),
            in_tension: 0.55 + 0.35 * clamped,
            out_bias: 0.75 * clamped,
            in_bias: 0.25 * clamped,
        }
    }

    pub fn slow_release(strength: f64) -> Self {
        let clamped = strength.clamp(0.0, 1.0);
        Self {
            model: TensionModel::TangentAnchored,
            out_tension: 0.55 + 0.35 * clamped,
            in_tension: 0.15 + 0.15 * (1.0 - clamped),
            out_bias: -0.25 * clamped,
            in_bias: -0.75 * clamped,
        }
    }

    pub fn validate(&self) -> Result<(), BakeError> {
        if !self.out_tension.is_finite()
            || !self.in_tension.is_finite()
            || !self.out_bias.is_finite()
            || !self.in_bias.is_finite()
        {
            return Err(BakeError::NonFiniteTension);
        }
        if self.out_tension < 0.0
            || self.out_tension > 1.0
            || self.in_tension < 0.0
            || self.in_tension > 1.0
        {
            return Err(BakeError::TensionOutOfRange);
        }
        if self.out_bias < -1.0 || self.out_bias > 1.0 || self.in_bias < -1.0 || self.in_bias > 1.0
        {
            return Err(BakeError::TensionOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BakeDiagnostic {
    pub kind: BakeDiagnosticKind,
    pub severity: DiagnosticSeverity,
    pub time: f64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierSegment {
    pub p0: ControlPoint2d,
    pub p1: ControlPoint2d,
    pub p2: ControlPoint2d,
    pub p3: ControlPoint2d,
}

impl CubicBezierSegment {
    pub fn validate(&self) -> Result<(), BakeError> {
        self.p0.validate()?;
        self.p1.validate()?;
        self.p2.validate()?;
        self.p3.validate()?;
        if (self.p3.x - self.p0.x) < MIN_TIME_SPAN {
            return Err(BakeError::InvalidTimeSpan);
        }
        Ok(())
    }

    pub fn from_tension(
        t0: f64,
        v0: f64,
        t1: f64,
        v1: f64,
        spec: TensionSpec,
        clamp_mode: MonotonicClampMode,
    ) -> Result<(Self, Vec<BakeDiagnostic>), BakeError> {
        if !t0.is_finite() || !v0.is_finite() || !t1.is_finite() || !v1.is_finite() {
            return Err(BakeError::NonFiniteCoordinate);
        }
        let dt = t1 - t0;
        if dt < MIN_TIME_SPAN {
            return Err(BakeError::InvalidTimeSpan);
        }
        spec.validate()?;

        let dv = v1 - v0;
        let out_dx = spec.out_tension * dt;
        let in_dx = spec.in_tension * dt;

        let out_dy = match spec.model {
            TensionModel::LinearRelaxed => spec.out_tension * dv,
            TensionModel::SymmetricalEase => (0.5 + 0.5 * spec.out_bias) * spec.out_tension * dv,
            TensionModel::HoldWeighted => (0.5 + 0.5 * spec.out_bias) * dv,
            TensionModel::TangentAnchored => spec.out_tension * dv * (1.0 + spec.out_bias),
            TensionModel::CustomClamped => spec.out_tension * dv + spec.out_bias * dv * 0.5,
        };

        let in_dy = match spec.model {
            TensionModel::LinearRelaxed => spec.in_tension * dv,
            TensionModel::SymmetricalEase => (0.5 - 0.5 * spec.in_bias) * spec.in_tension * dv,
            TensionModel::HoldWeighted => (0.5 - 0.5 * spec.in_bias) * dv,
            TensionModel::TangentAnchored => spec.in_tension * dv * (1.0 - spec.in_bias),
            TensionModel::CustomClamped => spec.in_tension * dv - spec.in_bias * dv * 0.5,
        };

        let raw = Self {
            p0: ControlPoint2d::new(t0, v0),
            p1: ControlPoint2d::new(t0 + out_dx, v0 + out_dy),
            p2: ControlPoint2d::new(t1 - in_dx, v1 - in_dy),
            p3: ControlPoint2d::new(t1, v1),
        };
        raw.clamp_monotonic_x(clamp_mode)
    }

    pub fn eval_x(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        let inv2 = inv * inv;
        let u2 = u * u;
        inv2 * inv * self.p0.x
            + 3.0 * inv2 * u * self.p1.x
            + 3.0 * inv * u2 * self.p2.x
            + u2 * u * self.p3.x
    }

    pub fn eval_y(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        let inv2 = inv * inv;
        let u2 = u * u;
        inv2 * inv * self.p0.y
            + 3.0 * inv2 * u * self.p1.y
            + 3.0 * inv * u2 * self.p2.y
            + u2 * u * self.p3.y
    }

    pub fn eval(&self, u: f64) -> ControlPoint2d {
        ControlPoint2d::new(self.eval_x(u), self.eval_y(u))
    }

    pub fn deriv_x(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * (self.p1.x - self.p0.x)
            + 6.0 * inv * u * (self.p2.x - self.p1.x)
            + 3.0 * u * u * (self.p3.x - self.p2.x)
    }

    pub fn deriv_y(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        3.0 * inv * inv * (self.p1.y - self.p0.y)
            + 6.0 * inv * u * (self.p2.y - self.p1.y)
            + 3.0 * u * u * (self.p3.y - self.p2.y)
    }

    pub fn second_deriv_x(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        6.0 * inv * (self.p2.x - 2.0 * self.p1.x + self.p0.x)
            + 6.0 * u * (self.p3.x - 2.0 * self.p2.x + self.p1.x)
    }

    pub fn second_deriv_y(&self, u: f64) -> f64 {
        let inv = 1.0 - u;
        6.0 * inv * (self.p2.y - 2.0 * self.p1.y + self.p0.y)
            + 6.0 * u * (self.p3.y - 2.0 * self.p2.y + self.p1.y)
    }

    pub fn min_deriv_x(&self) -> (f64, f64) {
        let mut min_u = 0.0;
        let mut min_d = self.deriv_x(0.0);

        let d1 = self.deriv_x(1.0);
        if d1 < min_d {
            min_d = d1;
            min_u = 1.0;
        }

        let a = -self.p0.x + 3.0 * self.p1.x - 3.0 * self.p2.x + self.p3.x;
        let b = 2.0 * (self.p0.x - 2.0 * self.p1.x + self.p2.x);
        let c = self.p1.x - self.p0.x;
        let qa = 3.0 * a;
        let qb = 2.0 * b;

        if qa.abs() > 1e-18 {
            let u_crit = -qb / (2.0 * qa);
            if u_crit > 0.0 && u_crit < 1.0 {
                let d_crit = 3.0 * (qa / 3.0 * u_crit * u_crit + b * u_crit + c);
                if d_crit < min_d {
                    min_d = d_crit;
                    min_u = u_crit;
                }
            }
        }
        (min_u, min_d)
    }

    pub fn is_monotonic_x(&self) -> bool {
        let (_, min_d) = self.min_deriv_x();
        min_d >= -1e-12
            && self.p1.x >= self.p0.x - 1e-12
            && self.p1.x <= self.p3.x + 1e-12
            && self.p2.x >= self.p0.x - 1e-12
            && self.p2.x <= self.p3.x + 1e-12
    }

    pub fn clamp_monotonic_x(
        &self,
        mode: MonotonicClampMode,
    ) -> Result<(Self, Vec<BakeDiagnostic>), BakeError> {
        self.validate()?;
        let mut diagnostics = Vec::new();

        if self.is_monotonic_x() {
            return Ok((*self, diagnostics));
        }

        match mode {
            MonotonicClampMode::RejectNonMonotonic => Err(BakeError::NonMonotonicControlPoints),
            MonotonicClampMode::ClampToSegment => {
                let mut adjusted = *self;
                let x_min = self.p0.x;
                let x_max = self.p3.x;
                adjusted.p1.x = adjusted.p1.x.clamp(x_min, x_max);
                adjusted.p2.x = adjusted.p2.x.clamp(x_min, x_max);
                if adjusted.p1.x > adjusted.p2.x {
                    let mid = 0.5 * (adjusted.p1.x + adjusted.p2.x);
                    adjusted.p1.x = mid;
                    adjusted.p2.x = mid;
                }
                if !adjusted.is_monotonic_x() {
                    let dx1 = (adjusted.p1.x - x_min).max(0.0);
                    let dx2 = (x_max - adjusted.p2.x).max(0.0);
                    let sum = dx1 + dx2;
                    let span = x_max - x_min;
                    if sum > span {
                        let scale = span / sum;
                        adjusted.p1.x = x_min + dx1 * scale;
                        adjusted.p2.x = x_max - dx2 * scale;
                    }
                }
                diagnostics.push(BakeDiagnostic {
                    kind: BakeDiagnosticKind::HandleClampedForMonotonicity,
                    severity: DiagnosticSeverity::Warning,
                    time: self.p0.x,
                    detail: "已将控制柄横坐标钳位至分段区间以满足时间单调性".to_string(),
                });
                Ok((adjusted, diagnostics))
            }
            MonotonicClampMode::ScaleHandles => {
                let mut adjusted = *self;
                let mut lo = 0.0;
                let mut hi = 1.0;
                let x_min = self.p0.x;
                let x_max = self.p3.x;
                let base_d1x = self.p1.x - x_min;
                let base_d2x = self.p2.x - x_max;

                for _ in 0..24 {
                    let mid = 0.5 * (lo + hi);
                    let candidate = Self {
                        p0: self.p0,
                        p1: ControlPoint2d::new(x_min + base_d1x * mid, self.p1.y),
                        p2: ControlPoint2d::new(x_max + base_d2x * mid, self.p2.y),
                        p3: self.p3,
                    };
                    if candidate.is_monotonic_x() {
                        lo = mid;
                        adjusted = candidate;
                    } else {
                        hi = mid;
                    }
                }

                if !adjusted.is_monotonic_x() {
                    adjusted.p1.x = x_min + (x_max - x_min) * (1.0 / 3.0);
                    adjusted.p2.x = x_min + (x_max - x_min) * (2.0 / 3.0);
                }

                diagnostics.push(BakeDiagnostic {
                    kind: BakeDiagnosticKind::HandleClampedForMonotonicity,
                    severity: DiagnosticSeverity::Warning,
                    time: self.p0.x,
                    detail: "已等比缩放控制柄长度以消除时间回折".to_string(),
                });
                Ok((adjusted, diagnostics))
            }
        }
    }

    pub fn split(&self, u: f64) -> (Self, Self) {
        let p01 = self.p0.lerp(self.p1, u);
        let p12 = self.p1.lerp(self.p2, u);
        let p23 = self.p2.lerp(self.p3, u);
        let p012 = p01.lerp(p12, u);
        let p123 = p12.lerp(p23, u);
        let p0123 = p012.lerp(p123, u);

        let left = Self {
            p0: self.p0,
            p1: p01,
            p2: p012,
            p3: p0123,
        };
        let right = Self {
            p0: p0123,
            p1: p123,
            p2: p23,
            p3: self.p3,
        };
        (left, right)
    }

    pub fn estimate_chord_error(&self) -> f64 {
        let mid_u = 0.5;
        let curve_mid = self.eval(mid_u);
        let chord_mid = self.p0.lerp(self.p3, mid_u);
        let value_diff = (curve_mid.y - chord_mid.y).abs();
        let dx_chord = self.p3.x - self.p0.x;
        let interp_diff = if dx_chord.abs() >= MIN_TIME_SPAN {
            let alpha = ((curve_mid.x - self.p0.x) / dx_chord).clamp(0.0, 1.0);
            let linear_y = self.p0.y + (self.p3.y - self.p0.y) * alpha;
            (curve_mid.y - linear_y).abs()
        } else {
            value_diff
        };
        value_diff.max(interp_diff)
    }

    pub fn estimate_flatness_error(&self) -> f64 {
        let ux = 3.0 * self.p1.x - 2.0 * self.p0.x - self.p3.x;
        let uy = 3.0 * self.p1.y - 2.0 * self.p0.y - self.p3.y;
        let vx = 3.0 * self.p2.x - 2.0 * self.p3.x - self.p0.x;
        let vy = 3.0 * self.p2.y - 2.0 * self.p3.y - self.p0.y;
        let max_sq = (ux * ux).max(vx * vx) + (uy * uy).max(vy * vy);
        (max_sq / 16.0).sqrt()
    }

    pub fn estimate_error(&self, strategy: SubdivisionStrategy) -> f64 {
        match strategy {
            SubdivisionStrategy::ChordMidpointError => self.estimate_chord_error(),
            SubdivisionStrategy::AreaFlatnessError => self.estimate_flatness_error(),
            SubdivisionStrategy::HybridError => self
                .estimate_chord_error()
                .max(self.estimate_flatness_error()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InverseSolverConfig {
    pub method: InverseSolverMethod,
    pub tolerance_x: f64,
    pub max_iterations: usize,
    pub derivative_epsilon: f64,
}

impl Default for InverseSolverConfig {
    fn default() -> Self {
        Self {
            method: InverseSolverMethod::NewtonWithBisectionFallback,
            tolerance_x: DEFAULT_TIME_TOL,
            max_iterations: DEFAULT_MAX_ITERS,
            derivative_epsilon: DEFAULT_DERIV_EPS,
        }
    }
}

impl InverseSolverConfig {
    pub fn validate(&self) -> Result<(), BakeError> {
        if !self.tolerance_x.is_finite()
            || !self.derivative_epsilon.is_finite()
            || self.tolerance_x <= 0.0
            || self.derivative_epsilon <= 0.0
            || self.max_iterations == 0
        {
            return Err(BakeError::InvalidBakeConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InverseSolveResult {
    pub u: f64,
    pub residual_x: f64,
    pub iterations: usize,
    pub used_fallback: bool,
}

pub fn solve_u_for_x(
    segment: &CubicBezierSegment,
    target_x: f64,
    cfg: &InverseSolverConfig,
) -> Result<InverseSolveResult, BakeError> {
    segment.validate()?;
    cfg.validate()?;
    if !target_x.is_finite() {
        return Err(BakeError::NonFiniteCoordinate);
    }
    if target_x < segment.p0.x - cfg.tolerance_x || target_x > segment.p3.x + cfg.tolerance_x {
        return Err(BakeError::TimeOutOfBounds);
    }
    if !segment.is_monotonic_x() {
        return Err(BakeError::NonMonotonicControlPoints);
    }

    let clamped_x = target_x.clamp(segment.p0.x, segment.p3.x);
    if (clamped_x - segment.p0.x).abs() <= cfg.tolerance_x {
        return Ok(InverseSolveResult {
            u: 0.0,
            residual_x: (segment.p0.x - clamped_x).abs(),
            iterations: 0,
            used_fallback: false,
        });
    }
    if (segment.p3.x - clamped_x).abs() <= cfg.tolerance_x {
        return Ok(InverseSolveResult {
            u: 1.0,
            residual_x: (segment.p3.x - clamped_x).abs(),
            iterations: 0,
            used_fallback: false,
        });
    }

    let span = segment.p3.x - segment.p0.x;
    let mut u = ((clamped_x - segment.p0.x) / span).clamp(0.0, 1.0);
    let mut iters = 0usize;

    if cfg.method != InverseSolverMethod::BisectionOnly {
        let mut converged = false;
        while iters < cfg.max_iterations {
            let x_cur = segment.eval_x(u);
            let err = x_cur - clamped_x;
            if err.abs() <= cfg.tolerance_x {
                converged = true;
                break;
            }
            let dx = segment.deriv_x(u);
            if !dx.is_finite() || dx.abs() <= cfg.derivative_epsilon {
                break;
            }
            let next_u = u - err / dx;
            if !next_u.is_finite() || next_u < 0.0 || next_u > 1.0 {
                break;
            }
            u = next_u;
            iters += 1;
        }

        if converged {
            return Ok(InverseSolveResult {
                u,
                residual_x: (segment.eval_x(u) - clamped_x).abs(),
                iterations: iters,
                used_fallback: false,
            });
        }

        if cfg.method == InverseSolverMethod::NewtonRaphson {
            return Err(BakeError::SolverDidNotConverge);
        }
    }

    let mut lo = 0.0;
    let mut hi = 1.0;
    let mut bis_iters = 0usize;
    let max_bis = cfg.max_iterations.max(48);

    while bis_iters < max_bis {
        let mid = 0.5 * (lo + hi);
        let x_mid = segment.eval_x(mid);
        let err = x_mid - clamped_x;
        bis_iters += 1;
        if err.abs() <= cfg.tolerance_x || (hi - lo) <= 1e-14 {
            return Ok(InverseSolveResult {
                u: mid,
                residual_x: err.abs(),
                iterations: iters + bis_iters,
                used_fallback: cfg.method == InverseSolverMethod::NewtonWithBisectionFallback,
            });
        }
        if err < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    Err(BakeError::SolverDidNotConverge)
}

pub fn sample_y_at_x(
    segment: &CubicBezierSegment,
    target_x: f64,
    cfg: &InverseSolverConfig,
    value_bounds: Option<(f64, f64)>,
) -> Result<(f64, InverseSolveResult, bool), BakeError> {
    let solved = solve_u_for_x(segment, target_x, cfg)?;
    let raw_y = segment.eval_y(solved.u);
    if !raw_y.is_finite() {
        return Err(BakeError::NonFiniteCoordinate);
    }
    if let Some((v_min, v_max)) = value_bounds {
        if !v_min.is_finite() || !v_max.is_finite() || v_min > v_max {
            return Err(BakeError::InvalidBakeConfig);
        }
        let clamped_y = raw_y.clamp(v_min, v_max);
        let was_clamped = (clamped_y - raw_y).abs() > 1e-12;
        return Ok((clamped_y, solved, was_clamped));
    }
    Ok((raw_y, solved, false))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BakeConfig {
    pub max_value_error: f64,
    pub max_subdivision_depth: u8,
    pub max_samples: usize,
    pub strategy: SubdivisionStrategy,
    pub clamp_values: bool,
    pub value_min: f64,
    pub value_max: f64,
    pub dedup_time_epsilon: f64,
    pub slope_warning_threshold: f64,
}

impl Default for BakeConfig {
    fn default() -> Self {
        Self {
            max_value_error: DEFAULT_MAX_ERROR,
            max_subdivision_depth: DEFAULT_MAX_DEPTH,
            max_samples: DEFAULT_MAX_SAMPLES,
            strategy: SubdivisionStrategy::HybridError,
            clamp_values: true,
            value_min: 0.0,
            value_max: 1.0,
            dedup_time_epsilon: DEFAULT_DEDUP_TIME_EPS,
            slope_warning_threshold: DEFAULT_SLOPE_WARN,
        }
    }
}

impl BakeConfig {
    pub fn validate(&self) -> Result<(), BakeError> {
        if !self.max_value_error.is_finite() || self.max_value_error <= 0.0 {
            return Err(BakeError::InvalidBakeConfig);
        }
        if self.max_samples < 2 {
            return Err(BakeError::InvalidBakeConfig);
        }
        if !self.value_min.is_finite()
            || !self.value_max.is_finite()
            || self.value_min > self.value_max
        {
            return Err(BakeError::InvalidBakeConfig);
        }
        if !self.dedup_time_epsilon.is_finite() || self.dedup_time_epsilon < 0.0 {
            return Err(BakeError::InvalidBakeConfig);
        }
        if !self.slope_warning_threshold.is_finite() || self.slope_warning_threshold <= 0.0 {
            return Err(BakeError::InvalidBakeConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BakedSample {
    pub time: f64,
    pub value: f64,
    pub param_u: f64,
    pub depth: u8,
    pub estimated_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BakeSummary {
    pub sample_count: usize,
    pub max_estimated_error: f64,
    pub max_depth_reached: u8,
    pub clamped_value_count: usize,
    pub diagnostic_counts: BTreeMap<BakeDiagnosticKind, usize>,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BakedCurve {
    pub samples: Vec<BakedSample>,
    pub diagnostics: Vec<BakeDiagnostic>,
    pub summary: BakeSummary,
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    for byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(state, normalized.to_bits());
}

fn build_summary(samples: &[BakedSample], diagnostics: &[BakeDiagnostic]) -> BakeSummary {
    let mut max_err = 0.0f64;
    let mut max_depth = 0u8;
    let mut digest = FNV_OFFSET_BASIS;

    for sample in samples {
        if sample.estimated_error > max_err {
            max_err = sample.estimated_error;
        }
        if sample.depth > max_depth {
            max_depth = sample.depth;
        }
        fnv1a_update_f64(&mut digest, sample.time);
        fnv1a_update_f64(&mut digest, sample.value);
        fnv1a_update_u64(&mut digest, u64::from(sample.depth));
    }

    let mut counts = BTreeMap::new();
    let mut clamped_count = 0usize;
    for diag in diagnostics {
        *counts.entry(diag.kind).or_insert(0usize) += 1;
        if diag.kind == BakeDiagnosticKind::OutOfRangeValueClamped {
            clamped_count += 1;
        }
    }

    BakeSummary {
        sample_count: samples.len(),
        max_estimated_error: max_err,
        max_depth_reached: max_depth,
        clamped_value_count: clamped_count,
        diagnostic_counts: counts,
        digest,
    }
}

fn apply_value_bounds(
    raw_value: f64,
    time: f64,
    config: &BakeConfig,
    diagnostics: &mut Vec<BakeDiagnostic>,
) -> Result<f64, BakeError> {
    if !raw_value.is_finite() {
        return Err(BakeError::NonFiniteCoordinate);
    }
    if config.clamp_values {
        let clamped = raw_value.clamp(config.value_min, config.value_max);
        if (clamped - raw_value).abs() > 1e-12 {
            diagnostics.push(BakeDiagnostic {
                kind: BakeDiagnosticKind::OutOfRangeValueClamped,
                severity: DiagnosticSeverity::Warning,
                time,
                detail: "采样值超出配置边界，已执行钳位".to_string(),
            });
        }
        return Ok(clamped);
    }
    if raw_value < config.value_min - 1e-12 || raw_value > config.value_max + 1e-12 {
        return Err(BakeError::ValueOutOfBounds);
    }
    Ok(raw_value)
}

fn push_sample_dedup(samples: &mut Vec<BakedSample>, candidate: BakedSample, dedup_eps: f64) {
    if let Some(last) = samples.last_mut() {
        if (candidate.time - last.time).abs() <= dedup_eps {
            if candidate.depth >= last.depth {
                *last = candidate;
            }
            return;
        }
    }
    samples.push(candidate);
}

struct BakeCtx<'a> {
    config: &'a BakeConfig,
    samples: Vec<BakedSample>,
    diagnostics: Vec<BakeDiagnostic>,
    budget_hit: bool,
    depth_hit: bool,
}

impl<'a> BakeCtx<'a> {
    fn subdivide(
        &mut self,
        seg: &CubicBezierSegment,
        u0: f64,
        u1: f64,
        depth: u8,
    ) -> Result<(), BakeError> {
        let dx = seg.deriv_x(0.5);
        let dy = seg.deriv_y(0.5);
        if dx.abs() > MIN_TIME_SPAN && (dy / dx).abs() >= self.config.slope_warning_threshold {
            self.diagnostics.push(BakeDiagnostic {
                kind: BakeDiagnosticKind::NearVerticalSlope,
                severity: DiagnosticSeverity::Info,
                time: seg.eval_x(0.5),
                detail: "分段中点斜率接近垂直阈值，建议检查听感突变".to_string(),
            });
        }

        let err = seg.estimate_error(self.config.strategy);
        if err <= self.config.max_value_error {
            let val = apply_value_bounds(seg.p3.y, seg.p3.x, self.config, &mut self.diagnostics)?;
            push_sample_dedup(
                &mut self.samples,
                BakedSample {
                    time: seg.p3.x,
                    value: val,
                    param_u: u1,
                    depth,
                    estimated_error: err,
                },
                self.config.dedup_time_epsilon,
            );
            return Ok(());
        }

        if depth >= self.config.max_subdivision_depth {
            if !self.depth_hit {
                self.depth_hit = true;
                self.diagnostics.push(BakeDiagnostic {
                    kind: BakeDiagnosticKind::MaxDepthReached,
                    severity: DiagnosticSeverity::Warning,
                    time: seg.p0.x,
                    detail: "局部曲线达到最大细分深度，按当前误差上限近似输出".to_string(),
                });
            }
            let val = apply_value_bounds(seg.p3.y, seg.p3.x, self.config, &mut self.diagnostics)?;
            push_sample_dedup(
                &mut self.samples,
                BakedSample {
                    time: seg.p3.x,
                    value: val,
                    param_u: u1,
                    depth,
                    estimated_error: err,
                },
                self.config.dedup_time_epsilon,
            );
            return Ok(());
        }

        if self.samples.len() + 2 > self.config.max_samples {
            if !self.budget_hit {
                self.budget_hit = true;
                self.diagnostics.push(BakeDiagnostic {
                    kind: BakeDiagnosticKind::MaxSamplesReached,
                    severity: DiagnosticSeverity::Warning,
                    time: seg.p0.x,
                    detail: "已达到最大采样点数预算，提前终止进一步细分".to_string(),
                });
            }
            let val = apply_value_bounds(seg.p3.y, seg.p3.x, self.config, &mut self.diagnostics)?;
            push_sample_dedup(
                &mut self.samples,
                BakedSample {
                    time: seg.p3.x,
                    value: val,
                    param_u: u1,
                    depth,
                    estimated_error: err,
                },
                self.config.dedup_time_epsilon,
            );
            return Ok(());
        }

        let u_mid = 0.5 * (u0 + u1);
        let (left, right) = seg.split(0.5);
        self.subdivide(&left, u0, u_mid, depth + 1)?;
        self.subdivide(&right, u_mid, u1, depth + 1)?;
        Ok(())
    }
}

pub fn bake_cubic_segment(
    segment: &CubicBezierSegment,
    config: &BakeConfig,
) -> Result<BakedCurve, BakeError> {
    config.validate()?;
    segment.validate()?;
    if !segment.is_monotonic_x() {
        return Err(BakeError::NonMonotonicControlPoints);
    }

    let mut ctx = BakeCtx {
        config,
        samples: Vec::new(),
        diagnostics: Vec::new(),
        budget_hit: false,
        depth_hit: false,
    };

    let start_val = apply_value_bounds(segment.p0.y, segment.p0.x, config, &mut ctx.diagnostics)?;
    ctx.samples.push(BakedSample {
        time: segment.p0.x,
        value: start_val,
        param_u: 0.0,
        depth: 0,
        estimated_error: 0.0,
    });

    ctx.subdivide(segment, 0.0, 1.0, 0)?;

    if ctx.samples.len() > config.max_samples {
        return Err(BakeError::SampleBudgetExceeded);
    }

    let summary = build_summary(&ctx.samples, &ctx.diagnostics);
    Ok(BakedCurve {
        samples: ctx.samples,
        diagnostics: ctx.diagnostics,
        summary,
    })
}

pub fn bake_multi_segments(
    segments: &[CubicBezierSegment],
    config: &BakeConfig,
) -> Result<BakedCurve, BakeError> {
    config.validate()?;
    if segments.is_empty() {
        return Err(BakeError::EmptySegmentList);
    }

    let mut all_samples: Vec<BakedSample> = Vec::new();
    let mut all_diagnostics: Vec<BakeDiagnostic> = Vec::new();

    for (idx, seg) in segments.iter().enumerate() {
        if idx > 0 {
            let prev = &segments[idx - 1];
            let time_gap = (seg.p0.x - prev.p3.x).abs();
            if time_gap > config.dedup_time_epsilon.max(1e-6) {
                return Err(BakeError::DiscontinuousSegments);
            }
            if seg.p0.x < prev.p3.x - 1e-12 {
                return Err(BakeError::DiscontinuousSegments);
            }
        }
        let baked = bake_cubic_segment(seg, config)?;
        for sample in baked.samples {
            push_sample_dedup(&mut all_samples, sample, config.dedup_time_epsilon);
        }
        all_diagnostics.extend(baked.diagnostics);
    }

    if all_samples.len() > config.max_samples {
        all_diagnostics.push(BakeDiagnostic {
            kind: BakeDiagnosticKind::MaxSamplesReached,
            severity: DiagnosticSeverity::Warning,
            time: all_samples[0].time,
            detail: "多段合并结果超出单次采样预算，已截断超限检查".to_string(),
        });
        return Err(BakeError::SampleBudgetExceeded);
    }

    let summary = build_summary(&all_samples, &all_diagnostics);
    Ok(BakedCurve {
        samples: all_samples,
        diagnostics: all_diagnostics,
        summary,
    })
}

pub fn evaluate_baked_linear(curve: &BakedCurve, time: f64) -> Result<f64, BakeError> {
    if curve.samples.is_empty() {
        return Err(BakeError::EmptySegmentList);
    }
    if !time.is_finite() {
        return Err(BakeError::NonFiniteCoordinate);
    }
    let first = curve.samples[0];
    let last = curve.samples[curve.samples.len() - 1];
    if time < first.time - 1e-9 || time > last.time + 1e-9 {
        return Err(BakeError::TimeOutOfBounds);
    }
    if time <= first.time {
        return Ok(first.value);
    }
    if time >= last.time {
        return Ok(last.value);
    }

    let mut lo = 0usize;
    let mut hi = curve.samples.len() - 1;
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if curve.samples[mid].time <= time {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let a = curve.samples[lo];
    let b = curve.samples[hi];
    let dt = b.time - a.time;
    if dt <= MIN_TIME_SPAN {
        return Ok(b.value);
    }
    let alpha = ((time - a.time) / dt).clamp(0.0, 1.0);
    Ok(a.value + (b.value - a.value) * alpha)
}

pub fn measure_max_bake_error(
    segment: &CubicBezierSegment,
    curve: &BakedCurve,
    solver_cfg: &InverseSolverConfig,
    check_points: usize,
) -> Result<f64, BakeError> {
    segment.validate()?;
    solver_cfg.validate()?;
    if check_points < 2 {
        return Err(BakeError::InvalidBakeConfig);
    }

    let mut max_err = 0.0f64;
    let span = segment.p3.x - segment.p0.x;
    for i in 0..check_points {
        let alpha = (i as f64) / ((check_points - 1) as f64);
        let t = segment.p0.x + span * alpha;
        let (exact_y, _, _) = sample_y_at_x(segment, t, solver_cfg, None)?;
        let baked_y = evaluate_baked_linear(curve, t)?;
        let err = (exact_y - baked_y).abs();
        if err > max_err {
            max_err = err;
        }
    }
    Ok(max_err)
}

#[cfg(test)]
mod tests;
