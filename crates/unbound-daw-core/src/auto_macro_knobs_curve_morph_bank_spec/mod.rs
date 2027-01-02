use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroBankError {
    KnobIndexOutOfRange {
        index: u8,
        capacity: u8,
    },
    InvalidNormalizedValue {
        field: &'static str,
        value: f64,
    },
    InvalidRangeBounds {
        min_value: f64,
        max_value: f64,
    },
    InvalidCurveParameter {
        detail: String,
    },
    InvalidDeadzoneConfig {
        detail: String,
    },
    InvalidQuantizeSteps {
        steps: u32,
    },
    InvalidSmoothingConfig {
        detail: String,
    },
    DuplicateBindingId {
        binding_id: String,
    },
    BindingNotFound {
        binding_id: String,
    },
    DuplicateMacroTargetBinding {
        macro_index: u8,
        target_desc: String,
    },
    CyclicBinding {
        cycle: Vec<u8>,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
    InvalidMorphPath {
        detail: String,
    },
    InvalidMorphPad {
        detail: String,
    },
    InvalidDeltaTime {
        dt_ms: f64,
    },
}

impl fmt::Display for MacroBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KnobIndexOutOfRange { index, capacity } => {
                write!(f, "宏旋钮索引 {} 超出当前银行容量 {}", index, capacity)
            }
            Self::InvalidNormalizedValue { field, value } => {
                write!(
                    f,
                    "字段 {} 的归一化数值 {} 无效，必须为有限值且位于 0.0 至 1.0 之间",
                    field, value
                )
            }
            Self::InvalidRangeBounds {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "目标区间端点无效：最小值 {} 与最大值 {} 必须为有限值",
                    min_value, max_value
                )
            }
            Self::InvalidCurveParameter { detail } => {
                write!(f, "映射曲线参数无效：{}", detail)
            }
            Self::InvalidDeadzoneConfig { detail } => {
                write!(f, "死区配置无效：{}", detail)
            }
            Self::InvalidQuantizeSteps { steps } => {
                write!(f, "量化步进数 {} 无效，启用量化时必须不少于 2 步", steps)
            }
            Self::InvalidSmoothingConfig { detail } => {
                write!(f, "平滑阻尼配置无效：{}", detail)
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定标识 {} 已存在，不允许重复注册", binding_id)
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到绑定标识 {}", binding_id)
            }
            Self::DuplicateMacroTargetBinding {
                macro_index,
                target_desc,
            } => {
                write!(
                    f,
                    "宏旋钮 {} 对目标 {} 已存在重复绑定",
                    macro_index, target_desc
                )
            }
            Self::CyclicBinding { cycle } => {
                write!(f, "检测到宏旋钮循环绑定冲突：{:?}", cycle)
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {} 不能为空", field)
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到宏快照 {}", snapshot_id)
            }
            Self::InvalidMorphPath { detail } => {
                write!(f, "变形路径配置无效：{}", detail)
            }
            Self::InvalidMorphPad { detail } => {
                write!(f, "二维变形面板配置无效：{}", detail)
            }
            Self::InvalidDeltaTime { dt_ms } => {
                write!(f, "时间步长 {} 毫秒无效，必须为非负有限值", dt_ms)
            }
        }
    }
}

impl std::error::Error for MacroBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroBankCapacity {
    Bank8,
    Bank16,
}

impl MacroBankCapacity {
    pub fn count(self) -> u8 {
        match self {
            Self::Bank8 => 8,
            Self::Bank16 => 16,
        }
    }

    pub fn as_usize(self) -> usize {
        usize::from(self.count())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingPolarity {
    UnipolarForward,
    UnipolarInverted,
    BipolarCentered,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetRangeSpec {
    pub min_value: f64,
    pub max_value: f64,
    pub polarity: MappingPolarity,
}

impl TargetRangeSpec {
    pub fn new(
        min_value: f64,
        max_value: f64,
        polarity: MappingPolarity,
    ) -> Result<Self, MacroBankError> {
        if !min_value.is_finite() || !max_value.is_finite() {
            return Err(MacroBankError::InvalidRangeBounds {
                min_value,
                max_value,
            });
        }
        Ok(Self {
            min_value,
            max_value,
            polarity,
        })
    }

    pub fn is_inverted_bounds(&self) -> bool {
        self.min_value > self.max_value
    }

    pub fn inverted(&self) -> Self {
        Self {
            min_value: self.max_value,
            max_value: self.min_value,
            polarity: self.polarity,
        }
    }

    pub fn scale_normalized(&self, shaped_norm: f64) -> f64 {
        let clamped = shaped_norm.clamp(0.0, 1.0);
        match self.polarity {
            MappingPolarity::UnipolarForward => {
                self.min_value + (self.max_value - self.min_value) * clamped
            }
            MappingPolarity::UnipolarInverted => {
                self.min_value + (self.max_value - self.min_value) * (1.0 - clamped)
            }
            MappingPolarity::BipolarCentered => {
                let midpoint = (self.min_value + self.max_value) * 0.5;
                let half_span = (self.max_value - self.min_value) * 0.5;
                let bipolar = clamped * 2.0 - 1.0;
                midpoint + half_span * bipolar
            }
        }
    }

    pub fn bipolar_offset(&self, shaped_norm: f64) -> f64 {
        let clamped = shaped_norm.clamp(0.0, 1.0);
        let half_span = (self.max_value - self.min_value) * 0.5;
        let bipolar = clamped * 2.0 - 1.0;
        half_span * bipolar
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { tension: f64 },
    SCurve { steepness: f64, inflection: f64 },
    PiecewiseLinear { points: Vec<CurvePoint> },
}

impl MappingCurve {
    pub fn validate(&self) -> Result<(), MacroBankError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential { tension } => {
                if !tension.is_finite() || *tension < -20.0 || *tension > 20.0 {
                    return Err(MacroBankError::InvalidCurveParameter {
                        detail: format!(
                            "指数曲线张力 {} 必须为有限值且位于 -20.0 至 20.0 之间",
                            tension
                        ),
                    });
                }
                Ok(())
            }
            Self::SCurve {
                steepness,
                inflection,
            } => {
                if !steepness.is_finite() || *steepness <= 0.0 || *steepness > 20.0 {
                    return Err(MacroBankError::InvalidCurveParameter {
                        detail: format!(
                            "S 型曲线陡度 {} 必须为有限值且位于 (0.0, 20.0] 之间",
                            steepness
                        ),
                    });
                }
                if !inflection.is_finite() || *inflection < 0.05 || *inflection > 0.95 {
                    return Err(MacroBankError::InvalidCurveParameter {
                        detail: format!(
                            "S 型曲线拐点 {} 必须为有限值且位于 0.05 至 0.95 之间",
                            inflection
                        ),
                    });
                }
                Ok(())
            }
            Self::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return Err(MacroBankError::InvalidCurveParameter {
                        detail: String::from("分段线性曲线至少需要 2 个控制点"),
                    });
                }
                let mut prev_x = -1.0_f64;
                for (idx, point) in points.iter().enumerate() {
                    if !point.x.is_finite()
                        || !point.y.is_finite()
                        || point.x < 0.0
                        || point.x > 1.0
                        || point.y < 0.0
                        || point.y > 1.0
                    {
                        return Err(MacroBankError::InvalidCurveParameter {
                            detail: format!(
                                "第 {} 个控制点坐标 ({}, {}) 超出 [0.0, 1.0] 有效范围",
                                idx, point.x, point.y
                            ),
                        });
                    }
                    if idx > 0 && point.x <= prev_x {
                        return Err(MacroBankError::InvalidCurveParameter {
                            detail: format!(
                                "第 {} 个控制点横坐标 {} 未严格递增于前一点 {}",
                                idx, point.x, prev_x
                            ),
                        });
                    }
                    prev_x = point.x;
                }
                if let (Some(first), Some(last)) = (points.first(), points.last())
                    && (first.x.abs() > 1e-9 || (last.x - 1.0).abs() > 1e-9)
                {
                    return Err(MacroBankError::InvalidCurveParameter {
                        detail: String::from("分段线性曲线首尾控制点横坐标必须分别为 0.0 与 1.0"),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, input: f64) -> f64 {
        let x = input.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Exponential { tension } => {
                if tension.abs() < 1e-9 {
                    return x;
                }
                let denom = tension.exp() - 1.0;
                if denom.abs() < 1e-12 {
                    return x;
                }
                (((tension * x).exp() - 1.0) / denom).clamp(0.0, 1.0)
            }
            Self::SCurve {
                steepness,
                inflection,
            } => {
                let raw = logistic_sigmoid(x, *steepness, *inflection);
                let low = logistic_sigmoid(0.0, *steepness, *inflection);
                let high = logistic_sigmoid(1.0, *steepness, *inflection);
                let span = high - low;
                if span.abs() < 1e-12 {
                    return x;
                }
                ((raw - low) / span).clamp(0.0, 1.0)
            }
            Self::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return x;
                }
                for pair in points.windows(2) {
                    let p0 = pair[0];
                    let p1 = pair[1];
                    if x <= p1.x || (p1.x - 1.0).abs() < 1e-9 {
                        let span = p1.x - p0.x;
                        if span <= 1e-12 {
                            return p0.y.clamp(0.0, 1.0);
                        }
                        let local_t = ((x - p0.x) / span).clamp(0.0, 1.0);
                        return (p0.y + (p1.y - p0.y) * local_t).clamp(0.0, 1.0);
                    }
                }
                match points.last() {
                    Some(last) => last.y.clamp(0.0, 1.0),
                    None => x,
                }
            }
        }
    }
}

fn logistic_sigmoid(x: f64, steepness: f64, inflection: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - inflection)).exp())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneConfig {
    pub lower: f64,
    pub upper: f64,
    pub center: f64,
    pub center_width: f64,
}

impl DeadzoneConfig {
    pub fn none() -> Self {
        Self {
            lower: 0.0,
            upper: 0.0,
            center: 0.5,
            center_width: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), MacroBankError> {
        if !self.lower.is_finite()
            || !self.upper.is_finite()
            || !self.center.is_finite()
            || !self.center_width.is_finite()
        {
            return Err(MacroBankError::InvalidDeadzoneConfig {
                detail: String::from("死区所有参数必须为有限值"),
            });
        }
        if self.lower < 0.0 || self.upper < 0.0 || self.lower + self.upper >= 1.0 {
            return Err(MacroBankError::InvalidDeadzoneConfig {
                detail: format!(
                    "边界死区下限 {} 与上限 {} 必须非负且总和小于 1.0",
                    self.lower, self.upper
                ),
            });
        }
        if self.center_width < 0.0 {
            return Err(MacroBankError::InvalidDeadzoneConfig {
                detail: format!("中心死区宽度 {} 不能为负数", self.center_width),
            });
        }
        if self.center_width > 0.0 {
            let half = self.center_width * 0.5;
            if self.center - half <= 0.0 || self.center + half >= 1.0 {
                return Err(MacroBankError::InvalidDeadzoneConfig {
                    detail: format!(
                        "中心死区中心 {} 与宽度 {} 必须严格位于 (0.0, 1.0) 内部",
                        self.center, self.center_width
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn apply(&self, input: f64) -> f64 {
        let x = input.clamp(0.0, 1.0);
        if x <= self.lower {
            return 0.0;
        }
        if x >= 1.0 - self.upper {
            return 1.0;
        }
        let active_span = 1.0 - self.lower - self.upper;
        let u = if active_span <= 1e-12 {
            0.0
        } else {
            ((x - self.lower) / active_span).clamp(0.0, 1.0)
        };
        if self.center_width <= 0.0 {
            return u;
        }
        let half = self.center_width * 0.5;
        let lo = self.center - half;
        let hi = self.center + half;
        if u >= lo && u <= hi {
            self.center
        } else if u < lo {
            ((u / lo) * self.center).clamp(0.0, 1.0)
        } else {
            (self.center + ((u - hi) / (1.0 - hi)) * (1.0 - self.center)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeConfig {
    pub steps: u32,
    pub mode: QuantizeMode,
}

impl QuantizeConfig {
    pub fn disabled() -> Self {
        Self {
            steps: 0,
            mode: QuantizeMode::Nearest,
        }
    }

    pub fn validate(&self) -> Result<(), MacroBankError> {
        if self.steps == 1 {
            return Err(MacroBankError::InvalidQuantizeSteps { steps: self.steps });
        }
        Ok(())
    }

    pub fn apply(&self, input: f64) -> f64 {
        let x = input.clamp(0.0, 1.0);
        if self.steps < 2 {
            return x;
        }
        let intervals = f64::from(self.steps - 1);
        let scaled = x * intervals;
        let snapped = match self.mode {
            QuantizeMode::Nearest => scaled.round(),
            QuantizeMode::Floor => scaled.floor(),
            QuantizeMode::Ceil => scaled.ceil(),
        };
        (snapped / intervals).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamTargetId {
    pub track_id: u32,
    pub device_id: u32,
    pub param_id: u32,
}

impl ParamTargetId {
    pub fn new(track_id: u32, device_id: u32, param_id: u32) -> Self {
        Self {
            track_id,
            device_id,
            param_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingTarget {
    Parameter(ParamTargetId),
    MacroKnob(u8),
}

impl BindingTarget {
    fn describe(&self) -> String {
        match self {
            Self::Parameter(param) => {
                format!(
                    "参数(轨道={}, 效果器={}, 参数={})",
                    param.track_id, param.device_id, param.param_id
                )
            }
            Self::MacroKnob(index) => format!("宏旋钮({})", index),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationCombineMode {
    Additive,
    Average,
    Multiply,
    Max,
    Min,
    LastWins,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBinding {
    pub binding_id: String,
    pub macro_index: u8,
    pub target: BindingTarget,
    pub range: TargetRangeSpec,
    pub curve: MappingCurve,
    pub deadzone: DeadzoneConfig,
    pub quantize: QuantizeConfig,
    pub enabled: bool,
    pub priority: u16,
}

impl MacroBinding {
    pub fn evaluate(&self, macro_norm: f64) -> f64 {
        let after_deadzone = self.deadzone.apply(macro_norm);
        let after_curve = self.curve.evaluate(after_deadzone);
        let after_quantize = self.quantize.apply(after_curve);
        self.range.scale_normalized(after_quantize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothingMode {
    OnePoleExponential,
    LinearSlewRate,
    CriticallyDampedSpring,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingConfig {
    pub time_ms: f64,
    pub sample_rate_hz: f64,
    pub mode: SmoothingMode,
}

impl SmoothingConfig {
    pub fn instant() -> Self {
        Self {
            time_ms: 0.0,
            sample_rate_hz: 48_000.0,
            mode: SmoothingMode::OnePoleExponential,
        }
    }

    pub fn validate(&self) -> Result<(), MacroBankError> {
        if !self.time_ms.is_finite() || self.time_ms < 0.0 {
            return Err(MacroBankError::InvalidSmoothingConfig {
                detail: format!("平滑时间 {} 毫秒必须为非负有限值", self.time_ms),
            });
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(MacroBankError::InvalidSmoothingConfig {
                detail: format!("采样率 {} 赫兹必须为正有限值", self.sample_rate_hz),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnobSmootherState {
    pub current: f64,
    pub velocity: f64,
}

impl KnobSmootherState {
    pub fn new(initial: f64) -> Self {
        Self {
            current: initial.clamp(0.0, 1.0),
            velocity: 0.0,
        }
    }

    pub fn advance(&mut self, target: f64, dt_ms: f64, config: &SmoothingConfig) -> f64 {
        let clamped_target = target.clamp(0.0, 1.0);
        if config.time_ms <= 1e-9 {
            self.current = clamped_target;
            self.velocity = 0.0;
            return self.current;
        }
        if dt_ms <= 0.0 {
            return self.current;
        }
        match config.mode {
            SmoothingMode::OnePoleExponential => {
                let alpha = 1.0 - (-dt_ms / config.time_ms).exp();
                self.current =
                    (self.current + (clamped_target - self.current) * alpha).clamp(0.0, 1.0);
                self.velocity = 0.0;
            }
            SmoothingMode::LinearSlewRate => {
                let max_step = dt_ms / config.time_ms;
                let delta = clamped_target - self.current;
                if delta.abs() <= max_step {
                    self.current = clamped_target;
                    self.velocity = 0.0;
                } else {
                    self.current = (self.current + delta.signum() * max_step).clamp(0.0, 1.0);
                    self.velocity = delta.signum() / config.time_ms;
                }
            }
            SmoothingMode::CriticallyDampedSpring => {
                let omega = 4.0 / config.time_ms;
                let x0 = self.current - clamped_target;
                let v0 = self.velocity;
                let decay = (-omega * dt_ms).exp();
                let c2 = v0 + omega * x0;
                let x1 = (x0 + c2 * dt_ms) * decay;
                let v1 = (v0 - c2 * omega * dt_ms) * decay;
                self.current = (clamped_target + x1).clamp(0.0, 1.0);
                self.velocity = v1;
            }
        }
        self.current
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobState {
    pub index: u8,
    pub label: String,
    pub target_value: f64,
    pub default_value: f64,
    pub smoother: KnobSmootherState,
    pub smoothing: SmoothingConfig,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSnapshot {
    pub snapshot_id: String,
    pub name: String,
    pub knob_values: BTreeMap<u8, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphKeyframe {
    pub position: f64,
    pub snapshot_id: String,
    pub curve_to_next: MappingCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphPathSpec {
    pub keyframes: Vec<MorphKeyframe>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BilinearPadSpec {
    pub top_left: String,
    pub top_right: String,
    pub bottom_left: String,
    pub bottom_right: String,
    pub x_curve: MappingCurve,
    pub y_curve: MappingCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphPoint2D {
    pub x: f64,
    pub y: f64,
    pub snapshot_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphPad2DSpec {
    pub points: Vec<MorphPoint2D>,
    pub distance_power: f64,
    pub radial_curve: MappingCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetConflictEntry {
    pub target: BindingTarget,
    pub binding_ids: Vec<String>,
    pub macro_indices: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingConflictReport {
    pub multi_source_targets: Vec<TargetConflictEntry>,
    pub evaluation_order: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedBankFrame {
    pub effective_macros: BTreeMap<u8, f64>,
    pub parameter_outputs: BTreeMap<ParamTargetId, f64>,
    pub per_binding_outputs: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroCurveMorphBank {
    capacity: MacroBankCapacity,
    knobs: Vec<MacroKnobState>,
    bindings: BTreeMap<String, MacroBinding>,
    snapshots: BTreeMap<String, MacroSnapshot>,
    combine_modes: BTreeMap<ParamTargetId, ModulationCombineMode>,
    default_combine_mode: ModulationCombineMode,
}

impl MacroCurveMorphBank {
    pub fn new(capacity: MacroBankCapacity) -> Self {
        let count = capacity.count();
        let mut knobs = Vec::with_capacity(capacity.as_usize());
        for index in 0..count {
            knobs.push(MacroKnobState {
                index,
                label: format!("宏 {}", index + 1),
                target_value: 0.0,
                default_value: 0.0,
                smoother: KnobSmootherState::new(0.0),
                smoothing: SmoothingConfig::instant(),
                locked: false,
            });
        }
        Self {
            capacity,
            knobs,
            bindings: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            combine_modes: BTreeMap::new(),
            default_combine_mode: ModulationCombineMode::Additive,
        }
    }

    pub fn capacity(&self) -> MacroBankCapacity {
        self.capacity
    }

    pub fn knob(&self, index: u8) -> Result<&MacroKnobState, MacroBankError> {
        self.validate_knob_index(index)?;
        match self.knobs.get(usize::from(index)) {
            Some(knob) => Ok(knob),
            None => Err(MacroBankError::KnobIndexOutOfRange {
                index,
                capacity: self.capacity.count(),
            }),
        }
    }

    pub fn set_knob_label(
        &mut self,
        index: u8,
        label: impl Into<String>,
    ) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        let text = label.into();
        if text.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier { field: "label" });
        }
        if let Some(knob) = self.knobs.get_mut(usize::from(index)) {
            knob.label = text;
        }
        Ok(())
    }

    pub fn set_knob_default(
        &mut self,
        index: u8,
        default_value: f64,
    ) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        validate_normalized("default_value", default_value)?;
        if let Some(knob) = self.knobs.get_mut(usize::from(index)) {
            knob.default_value = default_value;
        }
        Ok(())
    }

    pub fn set_knob_locked(&mut self, index: u8, locked: bool) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        if let Some(knob) = self.knobs.get_mut(usize::from(index)) {
            knob.locked = locked;
        }
        Ok(())
    }

    pub fn set_knob_smoothing(
        &mut self,
        index: u8,
        config: SmoothingConfig,
    ) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        config.validate()?;
        if let Some(knob) = self.knobs.get_mut(usize::from(index)) {
            knob.smoothing = config;
        }
        Ok(())
    }

    pub fn set_knob_target(&mut self, index: u8, value: f64) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        validate_normalized("target_value", value)?;
        if let Some(knob) = self.knobs.get_mut(usize::from(index)) {
            if knob.locked {
                return Ok(());
            }
            knob.target_value = value;
            if knob.smoothing.time_ms <= 1e-9 {
                knob.smoother.current = value;
                knob.smoother.velocity = 0.0;
            }
        }
        Ok(())
    }

    pub fn reset_knob_to_default(&mut self, index: u8) -> Result<(), MacroBankError> {
        self.validate_knob_index(index)?;
        let default_val = self.knob(index)?.default_value;
        self.set_knob_target(index, default_val)
    }

    pub fn snap_all_to_target(&mut self) {
        for knob in &mut self.knobs {
            knob.smoother.current = knob.target_value;
            knob.smoother.velocity = 0.0;
        }
    }

    pub fn advance_smoothing_ms(&mut self, dt_ms: f64) -> Result<(), MacroBankError> {
        if !dt_ms.is_finite() || dt_ms < 0.0 {
            return Err(MacroBankError::InvalidDeltaTime { dt_ms });
        }
        for knob in &mut self.knobs {
            knob.smoother
                .advance(knob.target_value, dt_ms, &knob.smoothing);
        }
        Ok(())
    }

    pub fn advance_smoothing_samples(&mut self, sample_count: u32) -> Result<(), MacroBankError> {
        for knob in &mut self.knobs {
            let dt_ms = (f64::from(sample_count) * 1000.0) / knob.smoothing.sample_rate_hz;
            knob.smoother
                .advance(knob.target_value, dt_ms, &knob.smoothing);
        }
        Ok(())
    }

    pub fn all_knobs_settled(&self, epsilon: f64) -> bool {
        let tol = if epsilon.is_finite() && epsilon > 0.0 {
            epsilon
        } else {
            1e-4
        };
        self.knobs
            .iter()
            .all(|knob| (knob.smoother.current - knob.target_value).abs() <= tol)
    }

    pub fn add_binding(&mut self, binding: MacroBinding) -> Result<(), MacroBankError> {
        if binding.binding_id.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier {
                field: "binding_id",
            });
        }
        self.validate_knob_index(binding.macro_index)?;
        if let BindingTarget::MacroKnob(dst_index) = binding.target {
            self.validate_knob_index(dst_index)?;
        }
        if !binding.range.min_value.is_finite() || !binding.range.max_value.is_finite() {
            return Err(MacroBankError::InvalidRangeBounds {
                min_value: binding.range.min_value,
                max_value: binding.range.max_value,
            });
        }
        binding.curve.validate()?;
        binding.deadzone.validate()?;
        binding.quantize.validate()?;
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(MacroBankError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }
        for existing in self.bindings.values() {
            if existing.macro_index == binding.macro_index && existing.target == binding.target {
                return Err(MacroBankError::DuplicateMacroTargetBinding {
                    macro_index: binding.macro_index,
                    target_desc: binding.target.describe(),
                });
            }
        }
        let id = binding.binding_id.clone();
        self.bindings.insert(id.clone(), binding);
        if let Err(err) = self.detect_cycles() {
            self.bindings.remove(&id);
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_binding(&mut self, binding_id: &str) -> Result<MacroBinding, MacroBankError> {
        match self.bindings.remove(binding_id) {
            Some(removed) => Ok(removed),
            None => Err(MacroBankError::BindingNotFound {
                binding_id: String::from(binding_id),
            }),
        }
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: &str,
        enabled: bool,
    ) -> Result<(), MacroBankError> {
        match self.bindings.get_mut(binding_id) {
            Some(binding) => {
                binding.enabled = enabled;
                Ok(())
            }
            None => Err(MacroBankError::BindingNotFound {
                binding_id: String::from(binding_id),
            }),
        }
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn set_target_combine_mode(&mut self, target: ParamTargetId, mode: ModulationCombineMode) {
        self.combine_modes.insert(target, mode);
    }

    pub fn set_default_combine_mode(&mut self, mode: ModulationCombineMode) {
        self.default_combine_mode = mode;
    }

    pub fn detect_cycles(&self) -> Result<Vec<u8>, MacroBankError> {
        let count = self.capacity.count();
        let mut adj: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        for index in 0..count {
            adj.insert(index, BTreeSet::new());
        }
        for binding in self.bindings.values() {
            if let BindingTarget::MacroKnob(dst) = binding.target {
                if binding.macro_index == dst {
                    return Err(MacroBankError::CyclicBinding {
                        cycle: vec![dst, dst],
                    });
                }
                if let Some(edges) = adj.get_mut(&binding.macro_index) {
                    edges.insert(dst);
                }
            }
        }
        let mut state: BTreeMap<u8, u8> = BTreeMap::new();
        let mut stack: Vec<u8> = Vec::new();
        for node in 0..count {
            let node_state = match state.get(&node) {
                Some(&s) => s,
                None => 0,
            };
            if node_state == 0 {
                dfs_cycle_check(node, &adj, &mut state, &mut stack)?;
            }
        }
        let mut indegree: BTreeMap<u8, usize> = BTreeMap::new();
        for index in 0..count {
            indegree.insert(index, 0);
        }
        for edges in adj.values() {
            for dst in edges {
                if let Some(deg) = indegree.get_mut(dst) {
                    *deg += 1;
                }
            }
        }
        let mut ready: BTreeSet<u8> = BTreeSet::new();
        for (node, deg) in &indegree {
            if *deg == 0 {
                ready.insert(*node);
            }
        }
        let mut order = Vec::with_capacity(self.capacity.as_usize());
        while let Some(&node) = ready.first() {
            ready.remove(&node);
            order.push(node);
            if let Some(edges) = adj.get(&node) {
                for dst in edges {
                    if let Some(deg) = indegree.get_mut(dst) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(*dst);
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn analyze_conflicts(&self) -> Result<BindingConflictReport, MacroBankError> {
        let evaluation_order = self.detect_cycles()?;
        let mut grouped: BTreeMap<BindingTarget, Vec<(String, u8)>> = BTreeMap::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            grouped
                .entry(binding.target)
                .or_default()
                .push((binding.binding_id.clone(), binding.macro_index));
        }
        let mut multi_source_targets = Vec::new();
        for (target, items) in grouped {
            if items.len() > 1 {
                let mut binding_ids = Vec::with_capacity(items.len());
                let mut macro_indices = Vec::with_capacity(items.len());
                for (bid, m_idx) in items {
                    binding_ids.push(bid);
                    macro_indices.push(m_idx);
                }
                multi_source_targets.push(TargetConflictEntry {
                    target,
                    binding_ids,
                    macro_indices,
                });
            }
        }
        Ok(BindingConflictReport {
            multi_source_targets,
            evaluation_order,
        })
    }

    pub fn capture_snapshot(
        &mut self,
        snapshot_id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<MacroSnapshot, MacroBankError> {
        let id = snapshot_id.into();
        let display_name = name.into();
        if id.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier {
                field: "snapshot_id",
            });
        }
        if display_name.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier { field: "name" });
        }
        let mut knob_values = BTreeMap::new();
        for knob in &self.knobs {
            knob_values.insert(knob.index, knob.target_value);
        }
        let snapshot = MacroSnapshot {
            snapshot_id: id.clone(),
            name: display_name,
            knob_values,
        };
        self.snapshots.insert(id, snapshot.clone());
        Ok(snapshot)
    }

    pub fn register_snapshot(&mut self, snapshot: MacroSnapshot) -> Result<(), MacroBankError> {
        if snapshot.snapshot_id.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier {
                field: "snapshot_id",
            });
        }
        if snapshot.name.trim().is_empty() {
            return Err(MacroBankError::EmptyIdentifier { field: "name" });
        }
        for (&index, &value) in &snapshot.knob_values {
            self.validate_knob_index(index)?;
            validate_normalized("snapshot_knob_value", value)?;
        }
        self.snapshots
            .insert(snapshot.snapshot_id.clone(), snapshot);
        Ok(())
    }

    pub fn recall_snapshot(
        &mut self,
        snapshot_id: &str,
        snap_immediately: bool,
    ) -> Result<(), MacroBankError> {
        let values = match self.snapshots.get(snapshot_id) {
            Some(snap) => snap.knob_values.clone(),
            None => {
                return Err(MacroBankError::SnapshotNotFound {
                    snapshot_id: String::from(snapshot_id),
                });
            }
        };
        for (index, value) in values {
            self.set_knob_target(index, value)?;
            if snap_immediately
                && let Some(knob) = self.knobs.get_mut(usize::from(index))
                && !knob.locked
            {
                knob.smoother.current = value;
                knob.smoother.velocity = 0.0;
            }
        }
        Ok(())
    }

    pub fn morph_ab(
        &mut self,
        snapshot_a: &str,
        snapshot_b: &str,
        morph_t: f64,
        curve: &MappingCurve,
        per_knob_curves: &BTreeMap<u8, MappingCurve>,
    ) -> Result<BTreeMap<u8, f64>, MacroBankError> {
        validate_normalized("morph_t", morph_t)?;
        curve.validate()?;
        for (&index, knob_curve) in per_knob_curves {
            self.validate_knob_index(index)?;
            knob_curve.validate()?;
        }
        let snap_a = self.require_snapshot(snapshot_a)?.clone();
        let snap_b = self.require_snapshot(snapshot_b)?.clone();
        let mut blended = BTreeMap::new();
        for index in 0..self.capacity.count() {
            let va = match snap_a.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let vb = match snap_b.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let active_curve = match per_knob_curves.get(&index) {
                Some(c) => c,
                None => curve,
            };
            let shaped_t = active_curve.evaluate(morph_t);
            let value = (va + (vb - va) * shaped_t).clamp(0.0, 1.0);
            blended.insert(index, value);
        }
        for (&index, &value) in &blended {
            self.set_knob_target(index, value)?;
        }
        Ok(blended)
    }

    pub fn morph_path(
        &mut self,
        path: &MorphPathSpec,
        position: f64,
    ) -> Result<BTreeMap<u8, f64>, MacroBankError> {
        validate_normalized("position", position)?;
        if path.keyframes.len() < 2 {
            return Err(MacroBankError::InvalidMorphPath {
                detail: String::from("多点变形路径至少需要 2 个关键帧"),
            });
        }
        let mut prev_pos = -1.0_f64;
        for (idx, kf) in path.keyframes.iter().enumerate() {
            if !kf.position.is_finite() || kf.position < 0.0 || kf.position > 1.0 {
                return Err(MacroBankError::InvalidMorphPath {
                    detail: format!("第 {} 个关键帧位置 {} 超出 [0.0, 1.0]", idx, kf.position),
                });
            }
            if idx > 0 && kf.position <= prev_pos {
                return Err(MacroBankError::InvalidMorphPath {
                    detail: format!(
                        "第 {} 个关键帧位置 {} 未严格递增于前一位置 {}",
                        idx, kf.position, prev_pos
                    ),
                });
            }
            kf.curve_to_next.validate()?;
            let _ = self.require_snapshot(&kf.snapshot_id)?;
            prev_pos = kf.position;
        }
        if let (Some(first), Some(last)) = (path.keyframes.first(), path.keyframes.last())
            && (first.position.abs() > 1e-9 || (last.position - 1.0).abs() > 1e-9)
        {
            return Err(MacroBankError::InvalidMorphPath {
                detail: String::from("多点变形路径首尾关键帧位置必须分别为 0.0 与 1.0"),
            });
        }
        let empty_overrides = BTreeMap::new();
        for pair in path.keyframes.windows(2) {
            let k0 = &pair[0];
            let k1 = &pair[1];
            if position <= k1.position || (k1.position - 1.0).abs() < 1e-9 {
                let span = k1.position - k0.position;
                let local_t = if span <= 1e-12 {
                    0.0
                } else {
                    ((position - k0.position) / span).clamp(0.0, 1.0)
                };
                return self.morph_ab(
                    &k0.snapshot_id,
                    &k1.snapshot_id,
                    local_t,
                    &k0.curve_to_next,
                    &empty_overrides,
                );
            }
        }
        Err(MacroBankError::InvalidMorphPath {
            detail: String::from("无法在变形路径中定位有效插值区间"),
        })
    }

    pub fn morph_bilinear_pad(
        &mut self,
        pad: &BilinearPadSpec,
        x: f64,
        y: f64,
    ) -> Result<BTreeMap<u8, f64>, MacroBankError> {
        validate_normalized("x", x)?;
        validate_normalized("y", y)?;
        pad.x_curve.validate()?;
        pad.y_curve.validate()?;
        let tl = self.require_snapshot(&pad.top_left)?.clone();
        let tr = self.require_snapshot(&pad.top_right)?.clone();
        let bl = self.require_snapshot(&pad.bottom_left)?.clone();
        let br = self.require_snapshot(&pad.bottom_right)?.clone();
        let sx = pad.x_curve.evaluate(x);
        let sy = pad.y_curve.evaluate(y);
        let w_tl = (1.0 - sx) * (1.0 - sy);
        let w_tr = sx * (1.0 - sy);
        let w_bl = (1.0 - sx) * sy;
        let w_br = sx * sy;
        let mut blended = BTreeMap::new();
        for index in 0..self.capacity.count() {
            let v_tl = match tl.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let v_tr = match tr.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let v_bl = match bl.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let v_br = match br.knob_values.get(&index) {
                Some(&v) => v,
                None => 0.0,
            };
            let val = (v_tl * w_tl + v_tr * w_tr + v_bl * w_bl + v_br * w_br).clamp(0.0, 1.0);
            blended.insert(index, val);
        }
        for (&index, &value) in &blended {
            self.set_knob_target(index, value)?;
        }
        Ok(blended)
    }

    pub fn morph_multipoint_pad(
        &mut self,
        pad: &MorphPad2DSpec,
        x: f64,
        y: f64,
    ) -> Result<BTreeMap<u8, f64>, MacroBankError> {
        validate_normalized("x", x)?;
        validate_normalized("y", y)?;
        if pad.points.is_empty() {
            return Err(MacroBankError::InvalidMorphPad {
                detail: String::from("二维多点变形面板至少需要 1 个快照锚点"),
            });
        }
        if !pad.distance_power.is_finite() || pad.distance_power <= 0.0 || pad.distance_power > 8.0
        {
            return Err(MacroBankError::InvalidMorphPad {
                detail: format!(
                    "距离衰减幂次 {} 必须为有限值且位于 (0.0, 8.0] 之间",
                    pad.distance_power
                ),
            });
        }
        pad.radial_curve.validate()?;
        let mut resolved = Vec::with_capacity(pad.points.len());
        for (idx, pt) in pad.points.iter().enumerate() {
            if !pt.x.is_finite()
                || !pt.y.is_finite()
                || pt.x < 0.0
                || pt.x > 1.0
                || pt.y < 0.0
                || pt.y > 1.0
            {
                return Err(MacroBankError::InvalidMorphPad {
                    detail: format!(
                        "第 {} 个锚点坐标 ({}, {}) 超出 [0.0, 1.0] 有效范围",
                        idx, pt.x, pt.y
                    ),
                });
            }
            let snap = self.require_snapshot(&pt.snapshot_id)?.clone();
            resolved.push((pt.x, pt.y, snap));
        }
        let max_diag = 2.0_f64.sqrt();
        let mut weights = Vec::with_capacity(resolved.len());
        let mut exact_hit_index: Option<usize> = None;
        for (idx, (px, py, _)) in resolved.iter().enumerate() {
            let dist = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
            if dist <= 1e-9 {
                exact_hit_index = Some(idx);
                break;
            }
            let norm_dist = (dist / max_diag).clamp(0.0, 1.0);
            let proximity = pad.radial_curve.evaluate(1.0 - norm_dist);
            let weight = (proximity.max(1e-6) / norm_dist.powf(pad.distance_power)).max(1e-12);
            weights.push(weight);
        }
        let mut blended = BTreeMap::new();
        if let Some(hit_idx) = exact_hit_index {
            let snap = &resolved[hit_idx].2;
            for index in 0..self.capacity.count() {
                let val = match snap.knob_values.get(&index) {
                    Some(&v) => v,
                    None => 0.0,
                };
                blended.insert(index, val.clamp(0.0, 1.0));
            }
        } else {
            let weight_sum: f64 = weights.iter().sum();
            for index in 0..self.capacity.count() {
                let mut acc = 0.0_f64;
                for ((_, _, snap), w) in resolved.iter().zip(weights.iter()) {
                    let val = match snap.knob_values.get(&index) {
                        Some(&v) => v,
                        None => 0.0,
                    };
                    acc += val * (*w / weight_sum);
                }
                blended.insert(index, acc.clamp(0.0, 1.0));
            }
        }
        for (&index, &value) in &blended {
            self.set_knob_target(index, value)?;
        }
        Ok(blended)
    }

    pub fn evaluate_frame(&self) -> Result<EvaluatedBankFrame, MacroBankError> {
        let eval_order = self.detect_cycles()?;
        let mut effective_macros = BTreeMap::new();
        for knob in &self.knobs {
            effective_macros.insert(knob.index, knob.smoother.current);
        }
        let mut per_binding_outputs = BTreeMap::new();
        for macro_idx in eval_order {
            let source_val = match effective_macros.get(&macro_idx) {
                Some(&v) => v,
                None => 0.0,
            };
            let mut outgoing: Vec<&MacroBinding> = self
                .bindings
                .values()
                .filter(|b| b.enabled && b.macro_index == macro_idx)
                .collect();
            outgoing.sort_by(|a, b| {
                a.priority
                    .cmp(&b.priority)
                    .then_with(|| a.binding_id.cmp(&b.binding_id))
            });
            for binding in outgoing {
                let evaluated = binding.evaluate(source_val);
                per_binding_outputs.insert(binding.binding_id.clone(), evaluated);
                if let BindingTarget::MacroKnob(dst_macro) = binding.target {
                    let current_dst = match effective_macros.get(&dst_macro) {
                        Some(&v) => v,
                        None => 0.0,
                    };
                    effective_macros.insert(dst_macro, (current_dst + evaluated).clamp(0.0, 1.0));
                }
            }
        }
        let mut param_samples: BTreeMap<ParamTargetId, Vec<(u16, String, f64)>> = BTreeMap::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if let BindingTarget::Parameter(param_id) = binding.target
                && let Some(&val) = per_binding_outputs.get(&binding.binding_id)
            {
                param_samples.entry(param_id).or_default().push((
                    binding.priority,
                    binding.binding_id.clone(),
                    val,
                ));
            }
        }
        let mut parameter_outputs = BTreeMap::new();
        for (param_id, mut entries) in param_samples {
            entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            let mode = match self.combine_modes.get(&param_id) {
                Some(&m) => m,
                None => self.default_combine_mode,
            };
            let combined = combine_values(&entries, mode);
            parameter_outputs.insert(param_id, combined);
        }
        Ok(EvaluatedBankFrame {
            effective_macros,
            parameter_outputs,
            per_binding_outputs,
        })
    }

    fn validate_knob_index(&self, index: u8) -> Result<(), MacroBankError> {
        if index >= self.capacity.count() {
            return Err(MacroBankError::KnobIndexOutOfRange {
                index,
                capacity: self.capacity.count(),
            });
        }
        Ok(())
    }

    fn require_snapshot(&self, snapshot_id: &str) -> Result<&MacroSnapshot, MacroBankError> {
        match self.snapshots.get(snapshot_id) {
            Some(snapshot) => Ok(snapshot),
            None => Err(MacroBankError::SnapshotNotFound {
                snapshot_id: String::from(snapshot_id),
            }),
        }
    }
}

fn validate_normalized(field: &'static str, value: f64) -> Result<(), MacroBankError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MacroBankError::InvalidNormalizedValue { field, value });
    }
    Ok(())
}

fn dfs_cycle_check(
    node: u8,
    adj: &BTreeMap<u8, BTreeSet<u8>>,
    state: &mut BTreeMap<u8, u8>,
    stack: &mut Vec<u8>,
) -> Result<(), MacroBankError> {
    state.insert(node, 1);
    stack.push(node);
    if let Some(neighbors) = adj.get(&node) {
        for &next in neighbors {
            let next_state = match state.get(&next) {
                Some(&s) => s,
                None => 0,
            };
            if next_state == 1 {
                let mut cycle = Vec::new();
                if let Some(pos) = stack.iter().position(|&item| item == next) {
                    cycle.extend_from_slice(&stack[pos..]);
                }
                cycle.push(next);
                return Err(MacroBankError::CyclicBinding { cycle });
            }
            if next_state == 0 {
                dfs_cycle_check(next, adj, state, stack)?;
            }
        }
    }
    stack.pop();
    state.insert(node, 2);
    Ok(())
}

fn combine_values(entries: &[(u16, String, f64)], mode: ModulationCombineMode) -> f64 {
    if entries.is_empty() {
        return 0.0;
    }
    match mode {
        ModulationCombineMode::Additive => entries.iter().map(|entry| entry.2).sum(),
        ModulationCombineMode::Average => {
            let sum: f64 = entries.iter().map(|entry| entry.2).sum();
            sum / (entries.len() as f64)
        }
        ModulationCombineMode::Multiply => entries.iter().fold(1.0_f64, |acc, entry| acc * entry.2),
        ModulationCombineMode::Max => entries
            .iter()
            .fold(f64::NEG_INFINITY, |acc, entry| acc.max(entry.2)),
        ModulationCombineMode::Min => entries
            .iter()
            .fold(f64::INFINITY, |acc, entry| acc.min(entry.2)),
        ModulationCombineMode::LastWins => match entries.last() {
            Some(last) => last.2,
            None => 0.0,
        },
    }
}
