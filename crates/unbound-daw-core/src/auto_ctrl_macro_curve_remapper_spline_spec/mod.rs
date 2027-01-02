use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum RemapperError {
    EmptyName {
        field: String,
    },
    InvalidRange {
        field: String,
        min: f64,
        max: f64,
    },
    NonFiniteInput {
        field: String,
    },
    TooFewControlPoints {
        count: usize,
    },
    TooManyControlPoints {
        count: usize,
        max: usize,
    },
    OutOfOrderControlPoint {
        index: usize,
        prev_x: f64,
        curr_x: f64,
    },
    DuplicateControlPointX {
        index: usize,
        x: f64,
    },
    ControlPointOutOfUnitRange {
        index: usize,
        x: f64,
        y: f64,
    },
    InvalidDeadzone {
        detail: String,
    },
    InvalidHysteresis {
        value: f64,
    },
    InvalidTension {
        value: f64,
    },
    InvalidCurvature {
        value: f64,
    },
    InvalidSteps {
        steps: u32,
    },
    EmptySnapPoints,
    TargetNotFound {
        target_id: String,
    },
    DuplicateTargetId {
        target_id: String,
    },
    MappingCapacityExceeded {
        max: usize,
    },
    InvalidSampleCount {
        count: usize,
    },
    InvalidBipolarCenter {
        center: f64,
    },
    InvalidPolarityConfig {
        detail: String,
    },
    InvalidSlewRate {
        value: f64,
    },
    InvalidWeight {
        value: f64,
    },
    InvalidKneeWidth {
        value: f64,
    },
}

impl RemapperError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyName { field } => {
                format!("字段“{}”不能为空字符串。", field)
            }
            Self::InvalidRange { field, min, max } => {
                format!(
                    "字段“{}”取值范围无效：最小值 {} 必须小于最大值 {}。",
                    field, min, max
                )
            }
            Self::NonFiniteInput { field } => {
                format!("字段“{}”包含非有限数值。", field)
            }
            Self::TooFewControlPoints { count } => {
                format!("样条控制点数量不足：当前 {} 个，至少需要 2 个。", count)
            }
            Self::TooManyControlPoints { count, max } => {
                format!(
                    "样条控制点数量超限：当前 {} 个，最大允许 {} 个。",
                    count, max
                )
            }
            Self::OutOfOrderControlPoint {
                index,
                prev_x,
                curr_x,
            } => {
                format!(
                    "第 {} 个控制点横坐标乱序：前一点 x={}，当前点 x={}。",
                    index, prev_x, curr_x
                )
            }
            Self::DuplicateControlPointX { index, x } => {
                format!("第 {} 个控制点存在重复横坐标 x={}。", index, x)
            }
            Self::ControlPointOutOfUnitRange { index, x, y } => {
                format!(
                    "第 {} 个控制点坐标超出单位区间 [0, 1]：x={}，y={}。",
                    index, x, y
                )
            }
            Self::InvalidDeadzone { detail } => {
                format!("死区配置无效：{}。", detail)
            }
            Self::InvalidHysteresis { value } => {
                format!("迟滞宽度无效：{}，必须落在 [0, 0.25] 区间内。", value)
            }
            Self::InvalidTension { value } => {
                format!("样条张力参数无效：{}，必须落在 [0, 1] 区间内。", value)
            }
            Self::InvalidCurvature { value } => {
                format!(
                    "曲线曲率参数无效：{}，必须为有限值且绝对值不超过 20。",
                    value
                )
            }
            Self::InvalidSteps { steps } => {
                format!("量化步数无效：{}，必须大于等于 2。", steps)
            }
            Self::EmptySnapPoints => "吸附量化点集合不能为空。".to_string(),
            Self::TargetNotFound { target_id } => {
                format!("未找到目标参数绑定：{}。", target_id)
            }
            Self::DuplicateTargetId { target_id } => {
                format!("目标参数绑定标识重复：{}。", target_id)
            }
            Self::MappingCapacityExceeded { max } => {
                format!("宏旋钮目标绑定数量已达上限：{}。", max)
            }
            Self::InvalidSampleCount { count } => {
                format!("采样点数无效：{}，至少需要 2 个采样点。", count)
            }
            Self::InvalidBipolarCenter { center } => {
                format!("双极性中心点无效：{}，必须落在 (0, 1) 开区间内。", center)
            }
            Self::InvalidPolarityConfig { detail } => {
                format!("极性配置无效：{}。", detail)
            }
            Self::InvalidSlewRate { value } => {
                format!("最大变化斜率无效：{}，必须为大于 0 的有限值。", value)
            }
            Self::InvalidWeight { value } => {
                format!(
                    "绑定权重无效：{}，必须为落在 [0, 4] 区间内的有限值。",
                    value
                )
            }
            Self::InvalidKneeWidth { value } => {
                format!("软限幅拐点宽度无效：{}，必须落在 (0, 0.5] 区间内。", value)
            }
        }
    }
}

impl fmt::Display for RemapperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for RemapperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InterpolationMode {
    Linear,
    StepHold,
    SmoothStep,
    CubicHermite,
    MonotoneFritschCarlson,
    CatmullRom { tension: f64 },
    Exponential { curvature: f64 },
    Logarithmic { curvature: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurvePolarity {
    Unipolar,
    Bipolar { center: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeadzoneMode {
    None,
    ClampEdges,
    ZeroSnap,
    CenterFlat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClampMode {
    HardClamp,
    SoftKnee { knee_width: f64 },
    FoldBack,
    WrapModulo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum QuantizeMode {
    Disabled,
    UniformSteps { steps: u32 },
    SnapPoints { values: Vec<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlPoint {
    pub x: f64,
    pub y: f64,
    pub tangent_in: Option<f64>,
    pub tangent_out: Option<f64>,
}

impl ControlPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            tangent_in: None,
            tangent_out: None,
        }
    }

    pub fn with_tangents(x: f64, y: f64, tangent_in: f64, tangent_out: f64) -> Self {
        Self {
            x,
            y,
            tangent_in: Some(tangent_in),
            tangent_out: Some(tangent_out),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneConfig {
    pub mode: DeadzoneMode,
    pub low_edge: f64,
    pub high_edge: f64,
    pub center_width: f64,
    pub hysteresis: f64,
    pub rest_value: f64,
}

impl DeadzoneConfig {
    pub fn disabled() -> Self {
        Self {
            mode: DeadzoneMode::None,
            low_edge: 0.0,
            high_edge: 1.0,
            center_width: 0.0,
            hysteresis: 0.0,
            rest_value: 0.0,
        }
    }

    pub fn clamp_edges(low_edge: f64, high_edge: f64, hysteresis: f64) -> Self {
        Self {
            mode: DeadzoneMode::ClampEdges,
            low_edge,
            high_edge,
            center_width: 0.0,
            hysteresis,
            rest_value: 0.0,
        }
    }

    pub fn center_flat(center_width: f64, hysteresis: f64, rest_value: f64) -> Self {
        Self {
            mode: DeadzoneMode::CenterFlat,
            low_edge: 0.0,
            high_edge: 1.0,
            center_width,
            hysteresis,
            rest_value,
        }
    }

    pub fn total_width(&self) -> f64 {
        match self.mode {
            DeadzoneMode::None => 0.0,
            DeadzoneMode::ClampEdges | DeadzoneMode::ZeroSnap => {
                (self.low_edge.max(0.0)) + ((1.0 - self.high_edge).max(0.0))
            }
            DeadzoneMode::CenterFlat => self.center_width.max(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputLimiter {
    pub clamp_mode: ClampMode,
    pub out_min: f64,
    pub out_max: f64,
    pub invert: bool,
    pub quantize: QuantizeMode,
    pub max_slew_per_step: Option<f64>,
}

impl OutputLimiter {
    pub fn unit_hard_clamp() -> Self {
        Self {
            clamp_mode: ClampMode::HardClamp,
            out_min: 0.0,
            out_max: 1.0,
            invert: false,
            quantize: QuantizeMode::Disabled,
            max_slew_per_step: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplineCurveSpec {
    pub name: String,
    pub interpolation: InterpolationMode,
    pub polarity: CurvePolarity,
    pub points: Vec<ControlPoint>,
    pub deadzone: DeadzoneConfig,
    pub limiter: OutputLimiter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetBinding {
    pub target_id: String,
    pub display_name: String,
    pub weight: f64,
    pub enabled: bool,
    pub curve: SplineCurveSpec,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemapSampleReport {
    pub raw_input: f64,
    pub after_deadzone: f64,
    pub after_spline: f64,
    pub after_clamp: f64,
    pub final_output: f64,
    pub deadzone_engaged: bool,
    pub clamped: bool,
    pub slew_limited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveAuditReport {
    pub monotonic_non_decreasing: bool,
    pub monotonic_non_increasing: bool,
    pub has_overshoot: bool,
    pub min_sampled: f64,
    pub max_sampled: f64,
    pub max_derivative_abs: f64,
    pub deadzone_width_total: f64,
    pub sample_count: usize,
    pub fingerprint_u64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveDiffSummary {
    pub max_abs_diff: f64,
    pub rms_diff: f64,
    pub mean_signed_diff: f64,
    pub sample_count: usize,
    pub endpoint_changed: bool,
}

#[derive(Debug, Clone)]
pub struct MacroCurveRemapper {
    pub macro_id: String,
    pub macro_name: String,
    pub max_bindings: usize,
    bindings: BTreeMap<String, TargetBinding>,
    last_outputs: BTreeMap<String, f64>,
    in_deadzone_state: BTreeMap<String, bool>,
    locked_targets: BTreeSet<String>,
}

fn max_control_points() -> usize {
    64
}

fn unit_epsilon() -> f64 {
    1e-9
}

fn fnv1a_offset() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_prime() -> u64 {
    0x00000100000001b3
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    let prime = fnv1a_prime();
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn hash_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    hash_bytes(hash, &normalized.to_le_bytes());
}

fn check_finite(field: &str, value: f64) -> Result<(), RemapperError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(RemapperError::NonFiniteInput {
            field: field.to_string(),
        })
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn validate_interpolation(mode: InterpolationMode) -> Result<(), RemapperError> {
    match mode {
        InterpolationMode::Linear
        | InterpolationMode::StepHold
        | InterpolationMode::SmoothStep
        | InterpolationMode::CubicHermite
        | InterpolationMode::MonotoneFritschCarlson => Ok(()),
        InterpolationMode::CatmullRom { tension } => {
            check_finite("catmull_rom_tension", tension)?;
            if (0.0..=1.0).contains(&tension) {
                Ok(())
            } else {
                Err(RemapperError::InvalidTension { value: tension })
            }
        }
        InterpolationMode::Exponential { curvature }
        | InterpolationMode::Logarithmic { curvature } => {
            check_finite("curvature", curvature)?;
            if curvature.abs() <= 20.0 {
                Ok(())
            } else {
                Err(RemapperError::InvalidCurvature { value: curvature })
            }
        }
    }
}

fn validate_polarity(polarity: CurvePolarity) -> Result<(), RemapperError> {
    match polarity {
        CurvePolarity::Unipolar => Ok(()),
        CurvePolarity::Bipolar { center } => {
            check_finite("bipolar_center", center)?;
            if center > 0.0 && center < 1.0 {
                Ok(())
            } else {
                Err(RemapperError::InvalidBipolarCenter { center })
            }
        }
    }
}

fn validate_deadzone(dz: &DeadzoneConfig, polarity: CurvePolarity) -> Result<(), RemapperError> {
    check_finite("deadzone_low_edge", dz.low_edge)?;
    check_finite("deadzone_high_edge", dz.high_edge)?;
    check_finite("deadzone_center_width", dz.center_width)?;
    check_finite("deadzone_hysteresis", dz.hysteresis)?;
    check_finite("deadzone_rest_value", dz.rest_value)?;

    if !(0.0..=0.25).contains(&dz.hysteresis) {
        return Err(RemapperError::InvalidHysteresis {
            value: dz.hysteresis,
        });
    }
    if !(0.0..=1.0).contains(&dz.rest_value) {
        return Err(RemapperError::InvalidDeadzone {
            detail: "静止回落值必须落在 [0, 1] 区间内".to_string(),
        });
    }

    match dz.mode {
        DeadzoneMode::None => Ok(()),
        DeadzoneMode::ClampEdges | DeadzoneMode::ZeroSnap => {
            if dz.low_edge < 0.0 || dz.high_edge > 1.0 || dz.low_edge >= dz.high_edge {
                return Err(RemapperError::InvalidDeadzone {
                    detail: "下边界与上边界必须满足 0 <= low_edge < high_edge <= 1".to_string(),
                });
            }
            Ok(())
        }
        DeadzoneMode::CenterFlat => {
            if dz.center_width < 0.0 || dz.center_width >= 1.0 {
                return Err(RemapperError::InvalidDeadzone {
                    detail: "中心死区宽度必须满足 0 <= center_width < 1".to_string(),
                });
            }
            if let CurvePolarity::Bipolar { center } = polarity {
                let half = dz.center_width * 0.5;
                if center - half < 0.0 || center + half > 1.0 {
                    return Err(RemapperError::InvalidPolarityConfig {
                        detail: "双极性中心死区超出 [0, 1] 输入范围".to_string(),
                    });
                }
            }
            Ok(())
        }
    }
}

fn validate_limiter(limiter: &OutputLimiter) -> Result<(), RemapperError> {
    check_finite("out_min", limiter.out_min)?;
    check_finite("out_max", limiter.out_max)?;
    if limiter.out_min >= limiter.out_max {
        return Err(RemapperError::InvalidRange {
            field: "output_range".to_string(),
            min: limiter.out_min,
            max: limiter.out_max,
        });
    }

    if let ClampMode::SoftKnee { knee_width } = limiter.clamp_mode {
        check_finite("knee_width", knee_width)?;
        if knee_width <= 0.0 || knee_width > 0.5 {
            return Err(RemapperError::InvalidKneeWidth { value: knee_width });
        }
    }

    match &limiter.quantize {
        QuantizeMode::Disabled => {}
        QuantizeMode::UniformSteps { steps } => {
            if *steps < 2 {
                return Err(RemapperError::InvalidSteps { steps: *steps });
            }
        }
        QuantizeMode::SnapPoints { values } => {
            if values.is_empty() {
                return Err(RemapperError::EmptySnapPoints);
            }
            for v in values {
                check_finite("snap_point", *v)?;
                if !(0.0..=1.0).contains(v) {
                    return Err(RemapperError::InvalidRange {
                        field: "snap_point".to_string(),
                        min: 0.0,
                        max: 1.0,
                    });
                }
            }
        }
    }

    if let Some(slew) = limiter.max_slew_per_step {
        check_finite("max_slew_per_step", slew)?;
        if slew <= 0.0 {
            return Err(RemapperError::InvalidSlewRate { value: slew });
        }
    }

    Ok(())
}

pub fn validate_curve(spec: &SplineCurveSpec) -> Result<(), RemapperError> {
    if spec.name.trim().is_empty() {
        return Err(RemapperError::EmptyName {
            field: "curve_name".to_string(),
        });
    }

    validate_interpolation(spec.interpolation)?;
    validate_polarity(spec.polarity)?;
    validate_deadzone(&spec.deadzone, spec.polarity)?;
    validate_limiter(&spec.limiter)?;

    let count = spec.points.len();
    if count < 2 {
        return Err(RemapperError::TooFewControlPoints { count });
    }
    if count > max_control_points() {
        return Err(RemapperError::TooManyControlPoints {
            count,
            max: max_control_points(),
        });
    }

    let eps = unit_epsilon();
    let mut prev_x = -1.0;
    for (idx, pt) in spec.points.iter().enumerate() {
        check_finite("control_point.x", pt.x)?;
        check_finite("control_point.y", pt.y)?;
        if let Some(tin) = pt.tangent_in {
            check_finite("control_point.tangent_in", tin)?;
        }
        if let Some(tout) = pt.tangent_out {
            check_finite("control_point.tangent_out", tout)?;
        }
        if pt.x < 0.0 || pt.x > 1.0 || pt.y < 0.0 || pt.y > 1.0 {
            return Err(RemapperError::ControlPointOutOfUnitRange {
                index: idx,
                x: pt.x,
                y: pt.y,
            });
        }
        if idx > 0 {
            if pt.x < prev_x {
                return Err(RemapperError::OutOfOrderControlPoint {
                    index: idx,
                    prev_x,
                    curr_x: pt.x,
                });
            }
            if (pt.x - prev_x).abs() <= eps {
                return Err(RemapperError::DuplicateControlPointX {
                    index: idx,
                    x: pt.x,
                });
            }
        }
        prev_x = pt.x;
    }

    Ok(())
}

fn apply_deadzone(
    raw: f64,
    dz: &DeadzoneConfig,
    polarity: CurvePolarity,
    was_engaged: bool,
) -> (f64, bool) {
    let x = clamp_unit(raw);
    let h = if was_engaged { dz.hysteresis } else { 0.0 };

    match dz.mode {
        DeadzoneMode::None => (x, false),
        DeadzoneMode::ClampEdges => {
            let low = (dz.low_edge + h).min(dz.high_edge - unit_epsilon());
            let high = (dz.high_edge - h).max(low + unit_epsilon());
            if x <= low {
                (0.0, true)
            } else if x >= high {
                (1.0, true)
            } else {
                ((x - dz.low_edge) / (dz.high_edge - dz.low_edge), false)
            }
        }
        DeadzoneMode::ZeroSnap => {
            let low = (dz.low_edge + h).min(dz.high_edge - unit_epsilon());
            let high = (dz.high_edge - h).max(low + unit_epsilon());
            if x <= low || x >= high {
                (dz.rest_value, true)
            } else {
                (x, false)
            }
        }
        DeadzoneMode::CenterFlat => {
            let center = match polarity {
                CurvePolarity::Unipolar => 0.5,
                CurvePolarity::Bipolar { center } => center,
            };
            let half = dz.center_width * 0.5 + h;
            let left = (center - half).max(0.0);
            let right = (center + half).min(1.0);
            if x >= left && x <= right {
                (dz.rest_value, true)
            } else if x < left {
                let denom = (center - dz.center_width * 0.5).max(unit_epsilon());
                let ratio = clamp_unit(x / denom);
                (ratio * center, false)
            } else {
                let start = center + dz.center_width * 0.5;
                let denom = (1.0 - start).max(unit_epsilon());
                let ratio = clamp_unit((x - start) / denom);
                (center + ratio * (1.0 - center), false)
            }
        }
    }
}

fn compute_fritsch_carlson_tangents(points: &[ControlPoint]) -> Vec<f64> {
    let n = points.len();
    if n < 2 {
        return vec![0.0; n];
    }

    let mut secants = Vec::with_capacity(n - 1);
    let mut hs = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        let h = points[i + 1].x - points[i].x;
        hs.push(h);
        secants.push((points[i + 1].y - points[i].y) / h);
    }

    let mut tangents = vec![0.0; n];
    tangents[0] = secants[0];
    tangents[n - 1] = secants[n - 2];

    for i in 1..(n - 1) {
        let m0 = secants[i - 1];
        let m1 = secants[i];
        if m0 == 0.0 || m1 == 0.0 || (m0 > 0.0) != (m1 > 0.0) {
            tangents[i] = 0.0;
        } else {
            let w1 = 2.0 * hs[i] + hs[i - 1];
            let w2 = hs[i] + 2.0 * hs[i - 1];
            tangents[i] = (w1 + w2) / (w1 / m0 + w2 / m1);
        }
    }

    for i in 0..(n - 1) {
        let d = secants[i];
        if d.abs() <= unit_epsilon() {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let alpha = tangents[i] / d;
            let beta = tangents[i + 1] / d;
            let s = alpha * alpha + beta * beta;
            if s > 9.0 {
                let tau = 3.0 / s.sqrt();
                tangents[i] = tau * alpha * d;
                tangents[i + 1] = tau * beta * d;
            }
        }
    }

    tangents
}

fn eval_hermite(t: f64, h: f64, y0: f64, y1: f64, m0: f64, m1: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y0 + h10 * h * m0 + h01 * y1 + h11 * h * m1
}

fn eval_exp_curve(t: f64, curvature: f64) -> f64 {
    if curvature.abs() <= 1e-6 {
        t
    } else {
        let num = (curvature * t).exp() - 1.0;
        let den = curvature.exp() - 1.0;
        num / den
    }
}

fn eval_log_curve(t: f64, curvature: f64) -> f64 {
    if curvature.abs() <= 1e-6 {
        t
    } else {
        let scale = curvature.abs();
        let num = (1.0 + scale * t).ln();
        let den = (1.0 + scale).ln();
        let v = num / den;
        if curvature < 0.0 { 1.0 - v } else { v }
    }
}

fn evaluate_spline_raw(spec: &SplineCurveSpec, x: f64) -> f64 {
    let points = &spec.points;
    let n = points.len();
    if x <= points[0].x {
        return points[0].y;
    }
    if x >= points[n - 1].x {
        return points[n - 1].y;
    }

    let mut seg = 0usize;
    for i in 0..(n - 1) {
        if x >= points[i].x && x <= points[i + 1].x {
            seg = i;
            break;
        }
    }

    let p0 = points[seg];
    let p1 = points[seg + 1];
    let h = p1.x - p0.x;
    let t = (x - p0.x) / h;

    match spec.interpolation {
        InterpolationMode::Linear => p0.y + (p1.y - p0.y) * t,
        InterpolationMode::StepHold => p0.y,
        InterpolationMode::SmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            p0.y + (p1.y - p0.y) * s
        }
        InterpolationMode::Exponential { curvature } => {
            let s = eval_exp_curve(t, curvature);
            p0.y + (p1.y - p0.y) * s
        }
        InterpolationMode::Logarithmic { curvature } => {
            let s = eval_log_curve(t, curvature);
            p0.y + (p1.y - p0.y) * s
        }
        InterpolationMode::CubicHermite => {
            let sec = (p1.y - p0.y) / h;
            let m0 = match p0.tangent_out {
                Some(v) => v,
                None => sec,
            };
            let m1 = match p1.tangent_in {
                Some(v) => v,
                None => sec,
            };
            eval_hermite(t, h, p0.y, p1.y, m0, m1)
        }
        InterpolationMode::MonotoneFritschCarlson => {
            let tangents = compute_fritsch_carlson_tangents(points);
            eval_hermite(t, h, p0.y, p1.y, tangents[seg], tangents[seg + 1])
        }
        InterpolationMode::CatmullRom { tension } => {
            let scale = 1.0 - tension;
            let m0 = if seg == 0 {
                scale * (p1.y - p0.y) / h
            } else {
                let prev = points[seg - 1];
                scale * (p1.y - prev.y) / (p1.x - prev.x)
            };
            let m1 = if seg + 1 == n - 1 {
                scale * (p1.y - p0.y) / h
            } else {
                let next = points[seg + 2];
                scale * (next.y - p0.y) / (next.x - p0.x)
            };
            eval_hermite(t, h, p0.y, p1.y, m0, m1)
        }
    }
}

fn apply_clamp_mode(value: f64, mode: ClampMode) -> (f64, bool) {
    match mode {
        ClampMode::HardClamp => {
            if value < 0.0 {
                (0.0, true)
            } else if value > 1.0 {
                (1.0, true)
            } else {
                (value, false)
            }
        }
        ClampMode::SoftKnee { knee_width } => {
            if value <= knee_width {
                let t = clamp_unit((value + knee_width) / (2.0 * knee_width));
                let out = 0.5 * knee_width * t * t;
                (out, value < 0.0)
            } else if value >= 1.0 - knee_width {
                let dist = (1.0 + knee_width) - value;
                let t = clamp_unit(dist / (2.0 * knee_width));
                let out = 1.0 - 0.5 * knee_width * t * t;
                (out, value > 1.0)
            } else {
                (value, false)
            }
        }
        ClampMode::FoldBack => {
            if (0.0..=1.0).contains(&value) {
                return (value, false);
            }
            let period = value.rem_euclid(2.0);
            let folded = if period <= 1.0 { period } else { 2.0 - period };
            (folded, true)
        }
        ClampMode::WrapModulo => {
            if (0.0..=1.0).contains(&value) {
                (value, false)
            } else {
                (value.rem_euclid(1.0), true)
            }
        }
    }
}

fn apply_quantize(value: f64, mode: &QuantizeMode) -> f64 {
    match mode {
        QuantizeMode::Disabled => value,
        QuantizeMode::UniformSteps { steps } => {
            let max_idx = f64::from(*steps - 1);
            (value * max_idx).round() / max_idx
        }
        QuantizeMode::SnapPoints { values } => {
            let mut best = values[0];
            let mut best_dist = (value - best).abs();
            for candidate in values.iter().skip(1) {
                let d = (value - *candidate).abs();
                if d < best_dist {
                    best = *candidate;
                    best_dist = d;
                }
            }
            best
        }
    }
}

pub fn evaluate_curve(spec: &SplineCurveSpec, raw_input: f64) -> Result<f64, RemapperError> {
    let report = evaluate_curve_detailed(spec, raw_input, false, None)?;
    Ok(report.final_output)
}

pub fn evaluate_curve_detailed(
    spec: &SplineCurveSpec,
    raw_input: f64,
    was_deadzone_engaged: bool,
    previous_output: Option<f64>,
) -> Result<RemapSampleReport, RemapperError> {
    validate_curve(spec)?;
    check_finite("raw_input", raw_input)?;

    let (after_deadzone, deadzone_engaged) = apply_deadzone(
        raw_input,
        &spec.deadzone,
        spec.polarity,
        was_deadzone_engaged,
    );
    let after_spline = evaluate_spline_raw(spec, after_deadzone);
    let (mut clamped_unit, clamped) = apply_clamp_mode(after_spline, spec.limiter.clamp_mode);
    if spec.limiter.invert {
        clamped_unit = 1.0 - clamped_unit;
    }
    let quantized = apply_quantize(clamped_unit, &spec.limiter.quantize);
    let scaled = spec.limiter.out_min + quantized * (spec.limiter.out_max - spec.limiter.out_min);

    let (final_output, slew_limited) = match (previous_output, spec.limiter.max_slew_per_step) {
        (Some(prev), Some(max_slew)) => {
            let delta = scaled - prev;
            if delta.abs() > max_slew {
                (prev + max_slew.copysign(delta), true)
            } else {
                (scaled, false)
            }
        }
        _ => (scaled, false),
    };

    Ok(RemapSampleReport {
        raw_input,
        after_deadzone,
        after_spline,
        after_clamp: clamped_unit,
        final_output,
        deadzone_engaged,
        clamped,
        slew_limited,
    })
}

pub fn sample_curve(
    spec: &SplineCurveSpec,
    sample_count: usize,
) -> Result<Vec<f64>, RemapperError> {
    validate_curve(spec)?;
    if sample_count < 2 {
        return Err(RemapperError::InvalidSampleCount {
            count: sample_count,
        });
    }

    let mut out = Vec::with_capacity(sample_count);
    let denom = (sample_count - 1) as f64;
    for i in 0..sample_count {
        let x = (i as f64) / denom;
        let report = evaluate_curve_detailed(spec, x, false, None)?;
        out.push(report.final_output);
    }
    Ok(out)
}

pub fn fingerprint_curve_u64(spec: &SplineCurveSpec) -> Result<u64, RemapperError> {
    validate_curve(spec)?;
    let mut hash = fnv1a_offset();
    hash_bytes(&mut hash, spec.name.as_bytes());
    match spec.interpolation {
        InterpolationMode::Linear => hash_bytes(&mut hash, b"lin"),
        InterpolationMode::StepHold => hash_bytes(&mut hash, b"step"),
        InterpolationMode::SmoothStep => hash_bytes(&mut hash, b"smooth"),
        InterpolationMode::CubicHermite => hash_bytes(&mut hash, b"hermite"),
        InterpolationMode::MonotoneFritschCarlson => hash_bytes(&mut hash, b"mono"),
        InterpolationMode::CatmullRom { tension } => {
            hash_bytes(&mut hash, b"catmull");
            hash_f64(&mut hash, tension);
        }
        InterpolationMode::Exponential { curvature } => {
            hash_bytes(&mut hash, b"exp");
            hash_f64(&mut hash, curvature);
        }
        InterpolationMode::Logarithmic { curvature } => {
            hash_bytes(&mut hash, b"log");
            hash_f64(&mut hash, curvature);
        }
    }
    match spec.polarity {
        CurvePolarity::Unipolar => hash_bytes(&mut hash, b"uni"),
        CurvePolarity::Bipolar { center } => {
            hash_bytes(&mut hash, b"bi");
            hash_f64(&mut hash, center);
        }
    }
    for pt in &spec.points {
        hash_f64(&mut hash, pt.x);
        hash_f64(&mut hash, pt.y);
        match pt.tangent_in {
            Some(v) => {
                hash_bytes(&mut hash, b"1");
                hash_f64(&mut hash, v);
            }
            None => hash_bytes(&mut hash, b"0"),
        }
        match pt.tangent_out {
            Some(v) => {
                hash_bytes(&mut hash, b"1");
                hash_f64(&mut hash, v);
            }
            None => hash_bytes(&mut hash, b"0"),
        }
    }
    hash_f64(&mut hash, spec.deadzone.low_edge);
    hash_f64(&mut hash, spec.deadzone.high_edge);
    hash_f64(&mut hash, spec.deadzone.center_width);
    hash_f64(&mut hash, spec.deadzone.hysteresis);
    hash_f64(&mut hash, spec.deadzone.rest_value);
    hash_f64(&mut hash, spec.limiter.out_min);
    hash_f64(&mut hash, spec.limiter.out_max);
    hash_bytes(
        &mut hash,
        if spec.limiter.invert { b"inv" } else { b"norm" },
    );
    Ok(hash)
}

pub fn audit_curve(
    spec: &SplineCurveSpec,
    sample_count: usize,
) -> Result<CurveAuditReport, RemapperError> {
    let samples = sample_curve(spec, sample_count)?;
    let fp = fingerprint_curve_u64(spec)?;

    let mut non_dec = true;
    let mut non_inc = true;
    let mut has_overshoot = false;
    let mut min_s = samples[0];
    let mut max_s = samples[0];
    let mut max_deriv = 0.0_f64;

    let dx = 1.0 / ((sample_count - 1) as f64);
    for i in 0..sample_count {
        let v = samples[i];
        if v < min_s {
            min_s = v;
        }
        if v > max_s {
            max_s = v;
        }
        if v < spec.limiter.out_min - unit_epsilon() || v > spec.limiter.out_max + unit_epsilon() {
            has_overshoot = true;
        }
        if i > 0 {
            let diff = v - samples[i - 1];
            if diff < -unit_epsilon() {
                non_dec = false;
            }
            if diff > unit_epsilon() {
                non_inc = false;
            }
            let deriv = (diff / dx).abs();
            if deriv > max_deriv {
                max_deriv = deriv;
            }
        }
    }

    Ok(CurveAuditReport {
        monotonic_non_decreasing: non_dec,
        monotonic_non_increasing: non_inc,
        has_overshoot,
        min_sampled: min_s,
        max_sampled: max_s,
        max_derivative_abs: max_deriv,
        deadzone_width_total: spec.deadzone.total_width(),
        sample_count,
        fingerprint_u64: fp,
    })
}

pub fn diff_curves(
    a: &SplineCurveSpec,
    b: &SplineCurveSpec,
    sample_count: usize,
) -> Result<CurveDiffSummary, RemapperError> {
    let sa = sample_curve(a, sample_count)?;
    let sb = sample_curve(b, sample_count)?;

    let mut max_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum_signed = 0.0_f64;
    for i in 0..sample_count {
        let d = sb[i] - sa[i];
        let ad = d.abs();
        if ad > max_abs {
            max_abs = ad;
        }
        sum_sq += d * d;
        sum_signed += d;
    }

    let n = sample_count as f64;
    let endpoint_changed = (sb[0] - sa[0]).abs() > unit_epsilon()
        || (sb[sample_count - 1] - sa[sample_count - 1]).abs() > unit_epsilon();

    Ok(CurveDiffSummary {
        max_abs_diff: max_abs,
        rms_diff: (sum_sq / n).sqrt(),
        mean_signed_diff: sum_signed / n,
        sample_count,
        endpoint_changed,
    })
}

impl MacroCurveRemapper {
    pub fn new(
        macro_id: &str,
        macro_name: &str,
        max_bindings: usize,
    ) -> Result<Self, RemapperError> {
        if macro_id.trim().is_empty() {
            return Err(RemapperError::EmptyName {
                field: "macro_id".to_string(),
            });
        }
        if macro_name.trim().is_empty() {
            return Err(RemapperError::EmptyName {
                field: "macro_name".to_string(),
            });
        }
        if max_bindings == 0 {
            return Err(RemapperError::MappingCapacityExceeded { max: 0 });
        }
        Ok(Self {
            macro_id: macro_id.to_string(),
            macro_name: macro_name.to_string(),
            max_bindings,
            bindings: BTreeMap::new(),
            last_outputs: BTreeMap::new(),
            in_deadzone_state: BTreeMap::new(),
            locked_targets: BTreeSet::new(),
        })
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn add_binding(&mut self, binding: TargetBinding) -> Result<(), RemapperError> {
        if binding.target_id.trim().is_empty() {
            return Err(RemapperError::EmptyName {
                field: "target_id".to_string(),
            });
        }
        if binding.display_name.trim().is_empty() {
            return Err(RemapperError::EmptyName {
                field: "display_name".to_string(),
            });
        }
        check_finite("weight", binding.weight)?;
        if !(0.0..=4.0).contains(&binding.weight) {
            return Err(RemapperError::InvalidWeight {
                value: binding.weight,
            });
        }
        validate_curve(&binding.curve)?;

        if self.bindings.contains_key(&binding.target_id) {
            return Err(RemapperError::DuplicateTargetId {
                target_id: binding.target_id,
            });
        }
        if self.bindings.len() >= self.max_bindings {
            return Err(RemapperError::MappingCapacityExceeded {
                max: self.max_bindings,
            });
        }

        let id = binding.target_id.clone();
        self.bindings.insert(id, binding);
        Ok(())
    }

    pub fn remove_binding(&mut self, target_id: &str) -> Result<TargetBinding, RemapperError> {
        match self.bindings.remove(target_id) {
            Some(removed) => {
                self.last_outputs.remove(target_id);
                self.in_deadzone_state.remove(target_id);
                self.locked_targets.remove(target_id);
                Ok(removed)
            }
            None => Err(RemapperError::TargetNotFound {
                target_id: target_id.to_string(),
            }),
        }
    }

    pub fn lock_target(&mut self, target_id: &str) -> Result<(), RemapperError> {
        if !self.bindings.contains_key(target_id) {
            return Err(RemapperError::TargetNotFound {
                target_id: target_id.to_string(),
            });
        }
        self.locked_targets.insert(target_id.to_string());
        Ok(())
    }

    pub fn unlock_target(&mut self, target_id: &str) -> Result<(), RemapperError> {
        if !self.bindings.contains_key(target_id) {
            return Err(RemapperError::TargetNotFound {
                target_id: target_id.to_string(),
            });
        }
        self.locked_targets.remove(target_id);
        Ok(())
    }

    pub fn is_locked(&self, target_id: &str) -> bool {
        self.locked_targets.contains(target_id)
    }

    pub fn reset_states(&mut self) {
        self.last_outputs.clear();
        self.in_deadzone_state.clear();
    }

    pub fn evaluate_all(
        &mut self,
        raw_input: f64,
    ) -> Result<BTreeMap<String, RemapSampleReport>, RemapperError> {
        check_finite("raw_input", raw_input)?;
        let mut results = BTreeMap::new();
        for (id, binding) in &self.bindings {
            if !binding.enabled || self.locked_targets.contains(id) {
                continue;
            }
            let was_dz = match self.in_deadzone_state.get(id) {
                Some(v) => *v,
                None => false,
            };
            let prev = self.last_outputs.get(id).copied();
            let mut report = evaluate_curve_detailed(&binding.curve, raw_input, was_dz, prev)?;
            let weighted = report.final_output * binding.weight;
            report.final_output = weighted;
            self.in_deadzone_state
                .insert(id.clone(), report.deadzone_engaged);
            self.last_outputs.insert(id.clone(), report.final_output);
            results.insert(id.clone(), report);
        }
        Ok(results)
    }
}

pub fn preset_linear_full_range(name: &str) -> SplineCurveSpec {
    SplineCurveSpec {
        name: name.to_string(),
        interpolation: InterpolationMode::Linear,
        polarity: CurvePolarity::Unipolar,
        points: vec![ControlPoint::new(0.0, 0.0), ControlPoint::new(1.0, 1.0)],
        deadzone: DeadzoneConfig::disabled(),
        limiter: OutputLimiter::unit_hard_clamp(),
    }
}

pub fn preset_monotone_s_curve(name: &str) -> SplineCurveSpec {
    SplineCurveSpec {
        name: name.to_string(),
        interpolation: InterpolationMode::MonotoneFritschCarlson,
        polarity: CurvePolarity::Unipolar,
        points: vec![
            ControlPoint::new(0.0, 0.0),
            ControlPoint::new(0.25, 0.12),
            ControlPoint::new(0.5, 0.5),
            ControlPoint::new(0.75, 0.88),
            ControlPoint::new(1.0, 1.0),
        ],
        deadzone: DeadzoneConfig::clamp_edges(0.02, 0.98, 0.005),
        limiter: OutputLimiter::unit_hard_clamp(),
    }
}

pub fn preset_bipolar_center_deadzone(name: &str, center_width: f64) -> SplineCurveSpec {
    SplineCurveSpec {
        name: name.to_string(),
        interpolation: InterpolationMode::Linear,
        polarity: CurvePolarity::Bipolar { center: 0.5 },
        points: vec![
            ControlPoint::new(0.0, 0.0),
            ControlPoint::new(0.5, 0.5),
            ControlPoint::new(1.0, 1.0),
        ],
        deadzone: DeadzoneConfig::center_flat(center_width, 0.01, 0.5),
        limiter: OutputLimiter {
            clamp_mode: ClampMode::HardClamp,
            out_min: -1.0,
            out_max: 1.0,
            invert: false,
            quantize: QuantizeMode::Disabled,
            max_slew_per_step: None,
        },
    }
}

pub fn preset_log_cutoff_macro(name: &str) -> SplineCurveSpec {
    SplineCurveSpec {
        name: name.to_string(),
        interpolation: InterpolationMode::Logarithmic { curvature: 6.0 },
        polarity: CurvePolarity::Unipolar,
        points: vec![ControlPoint::new(0.0, 0.0), ControlPoint::new(1.0, 1.0)],
        deadzone: DeadzoneConfig::clamp_edges(0.01, 0.99, 0.0),
        limiter: OutputLimiter {
            clamp_mode: ClampMode::HardClamp,
            out_min: 20.0,
            out_max: 20000.0,
            invert: false,
            quantize: QuantizeMode::Disabled,
            max_slew_per_step: None,
        },
    }
}

pub fn preset_quantized_step_macro(name: &str, steps: u32) -> SplineCurveSpec {
    SplineCurveSpec {
        name: name.to_string(),
        interpolation: InterpolationMode::Linear,
        polarity: CurvePolarity::Unipolar,
        points: vec![ControlPoint::new(0.0, 0.0), ControlPoint::new(1.0, 1.0)],
        deadzone: DeadzoneConfig::disabled(),
        limiter: OutputLimiter {
            clamp_mode: ClampMode::HardClamp,
            out_min: 0.0,
            out_max: 1.0,
            invert: false,
            quantize: QuantizeMode::UniformSteps { steps },
            max_slew_per_step: None,
        },
    }
}

#[cfg(test)]
mod tests;
