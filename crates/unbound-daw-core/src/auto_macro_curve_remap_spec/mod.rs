use std::error::Error;
use std::fmt;

const MAX_TARGETS: usize = 64;
const MIN_SIGMOID_STEEPNESS: f64 = 0.1;
const MAX_SIGMOID_STEEPNESS: f64 = 20.0;
const MAX_CENTER_DEADZONE: f64 = 0.49;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroCurveRemapError {
    EmptyId {
        field: &'static str,
    },
    DuplicateTargetId {
        target_id: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    InvalidRange {
        field: &'static str,
    },
    InvalidDeadzone {
        lower: String,
        upper: String,
    },
    InvalidCurveParam {
        field: &'static str,
        value: String,
    },
    InsufficientBreakpoints {
        count: usize,
    },
    NonMonotonicBreakpointX {
        index: usize,
    },
    DuplicateBreakpointX {
        index: usize,
    },
    TargetNotFound {
        target_id: String,
    },
    TargetLimitExceeded {
        count: usize,
        max: usize,
    },
    InvalidSyncTransition {
        from: &'static str,
        to: &'static str,
    },
    EmptyTargetList,
}

impl fmt::Display for MacroCurveRemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "字段 {field} 不能为空"),
            Self::DuplicateTargetId { target_id } => {
                write!(f, "目标参数标识重复：{target_id}")
            }
            Self::NonFiniteValue { field } => write!(f, "字段 {field} 必须为有限数值"),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "字段 {field} 数值 {value} 超出有效范围 [{min}, {max}]"),
            Self::InvalidRange { field } => {
                write!(f, "字段 {field} 的最小值必须严格小于最大值")
            }
            Self::InvalidDeadzone { lower, upper } => {
                write!(f, "死区区间无效：下界 {lower} 必须小于上界 {upper}")
            }
            Self::InvalidCurveParam { field, value } => {
                write!(f, "曲线参数 {field} 数值无效：{value}")
            }
            Self::InsufficientBreakpoints { count } => {
                write!(f, "分段折线至少需要 2 个控制点，当前为 {count} 个")
            }
            Self::NonMonotonicBreakpointX { index } => {
                write!(f, "分段折线第 {index} 个控制点的横坐标必须严格递增")
            }
            Self::DuplicateBreakpointX { index } => {
                write!(f, "分段折线第 {index} 个控制点的横坐标不能重复")
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到目标参数绑定：{target_id}")
            }
            Self::TargetLimitExceeded { count, max } => {
                write!(f, "目标参数数量 {count} 超出上限 {max}")
            }
            Self::InvalidSyncTransition { from, to } => {
                write!(f, "非法同步状态转换：{from} -> {to}")
            }
            Self::EmptyTargetList => write!(f, "当前宏旋钮未绑定任何目标参数"),
        }
    }
}

impl Error for MacroCurveRemapError {}

fn check_finite(field: &'static str, value: f64) -> Result<f64, MacroCurveRemapError> {
    if !value.is_finite() {
        return Err(MacroCurveRemapError::NonFiniteValue { field });
    }
    if value == 0.0 { Ok(0.0) } else { Ok(value) }
}

fn check_unit(field: &'static str, value: f64) -> Result<f64, MacroCurveRemapError> {
    let v = check_finite(field, value)?;
    if !(0.0..=1.0).contains(&v) {
        return Err(MacroCurveRemapError::OutOfRange {
            field,
            value: format!("{v:.6}"),
            min: "0.0".to_string(),
            max: "1.0".to_string(),
        });
    }
    Ok(v)
}

fn check_non_empty_id(field: &'static str, id: &str) -> Result<(), MacroCurveRemapError> {
    if id.trim().is_empty() {
        return Err(MacroCurveRemapError::EmptyId { field });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PolarityMode {
    #[default]
    UnipolarNormal,
    UnipolarInverted,
    BipolarNormal,
    BipolarInverted,
}

impl PolarityMode {
    pub fn is_bipolar(self) -> bool {
        matches!(self, Self::BipolarNormal | Self::BipolarInverted)
    }

    pub fn apply(self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        match self {
            Self::UnipolarNormal | Self::BipolarNormal => clamped,
            Self::UnipolarInverted | Self::BipolarInverted => 1.0 - clamped,
        }
    }

    pub fn to_bipolar(self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        clamped * 2.0 - 1.0
    }

    pub fn code(self) -> u8 {
        match self {
            Self::UnipolarNormal => 0,
            Self::UnipolarInverted => 1,
            Self::BipolarNormal => 2,
            Self::BipolarInverted => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneSpec {
    pub lower: f64,
    pub upper: f64,
    pub center_width: f64,
}

impl Default for DeadzoneSpec {
    fn default() -> Self {
        Self::passthrough()
    }
}

impl DeadzoneSpec {
    pub fn passthrough() -> Self {
        Self {
            lower: 0.0,
            upper: 1.0,
            center_width: 0.0,
        }
    }

    pub fn new(lower: f64, upper: f64, center_width: f64) -> Result<Self, MacroCurveRemapError> {
        let l = check_unit("deadzone.lower", lower)?;
        let u = check_unit("deadzone.upper", upper)?;
        if l >= u {
            return Err(MacroCurveRemapError::InvalidDeadzone {
                lower: format!("{l:.6}"),
                upper: format!("{u:.6}"),
            });
        }
        let cw = check_finite("deadzone.center_width", center_width)?;
        if !(0.0..=MAX_CENTER_DEADZONE).contains(&cw) {
            return Err(MacroCurveRemapError::OutOfRange {
                field: "deadzone.center_width",
                value: format!("{cw:.6}"),
                min: "0.0".to_string(),
                max: format!("{MAX_CENTER_DEADZONE:.2}"),
            });
        }
        Ok(Self {
            lower: l,
            upper: u,
            center_width: cw,
        })
    }

    pub fn validate(self) -> Result<(), MacroCurveRemapError> {
        let _ = Self::new(self.lower, self.upper, self.center_width)?;
        Ok(())
    }

    pub fn apply(self, input: f64, bipolar: bool) -> Result<f64, MacroCurveRemapError> {
        self.validate()?;
        let x = check_unit("macro_input", input)?;
        let rescaled = if x <= self.lower {
            0.0
        } else if x >= self.upper {
            1.0
        } else {
            (x - self.lower) / (self.upper - self.lower)
        };
        if !bipolar || self.center_width <= 0.0 {
            return Ok(rescaled.clamp(0.0, 1.0));
        }
        let offset = rescaled - 0.5;
        let abs_offset = offset.abs();
        if abs_offset <= self.center_width {
            return Ok(0.5);
        }
        let span = 0.5 - self.center_width;
        let scaled = ((abs_offset - self.center_width) / span) * 0.5;
        let signed = if offset < 0.0 { -scaled } else { scaled };
        Ok((0.5 + signed).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveBreakpoint {
    pub x: f64,
    pub y: f64,
}

impl CurveBreakpoint {
    pub fn new(x: f64, y: f64) -> Result<Self, MacroCurveRemapError> {
        let nx = check_unit("breakpoint.x", x)?;
        let ny = check_unit("breakpoint.y", y)?;
        Ok(Self { x: nx, y: ny })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum CurveShape {
    #[default]
    Linear,
    Logarithmic {
        base: f64,
    },
    SCurve {
        steepness: f64,
    },
    PiecewiseLinear {
        points: Vec<CurveBreakpoint>,
    },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), MacroCurveRemapError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { base } => {
                let b = check_finite("curve.base", *base)?;
                if b <= 0.0 || (b - 1.0).abs() < 1e-6 {
                    return Err(MacroCurveRemapError::InvalidCurveParam {
                        field: "curve.base",
                        value: format!("{b:.6}"),
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                let k = check_finite("curve.steepness", *steepness)?;
                if !(MIN_SIGMOID_STEEPNESS..=MAX_SIGMOID_STEEPNESS).contains(&k) {
                    return Err(MacroCurveRemapError::OutOfRange {
                        field: "curve.steepness",
                        value: format!("{k:.6}"),
                        min: format!("{MIN_SIGMOID_STEEPNESS:.1}"),
                        max: format!("{MAX_SIGMOID_STEEPNESS:.1}"),
                    });
                }
                Ok(())
            }
            Self::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return Err(MacroCurveRemapError::InsufficientBreakpoints {
                        count: points.len(),
                    });
                }
                let mut prev_x: Option<f64> = None;
                for (index, pt) in points.iter().enumerate() {
                    let x = check_unit("breakpoint.x", pt.x)?;
                    let _ = check_unit("breakpoint.y", pt.y)?;
                    if let Some(px) = prev_x {
                        if (x - px).abs() == 0.0 {
                            return Err(MacroCurveRemapError::DuplicateBreakpointX { index });
                        }
                        if x < px {
                            return Err(MacroCurveRemapError::NonMonotonicBreakpointX { index });
                        }
                    }
                    prev_x = Some(x);
                }
                Ok(())
            }
        }
    }

    pub fn eval(&self, input: f64) -> Result<f64, MacroCurveRemapError> {
        self.validate()?;
        let t = check_unit("curve_input", input)?;
        let out = match self {
            Self::Linear => t,
            Self::Logarithmic { base } => {
                let denom = base.ln();
                let numer = (1.0 + (base - 1.0) * t).ln();
                numer / denom
            }
            Self::SCurve { steepness } => {
                let low = sigmoid(-0.5 * steepness);
                let high = sigmoid(0.5 * steepness);
                let raw = sigmoid((t - 0.5) * steepness);
                (raw - low) / (high - low)
            }
            Self::PiecewiseLinear { points } => eval_piecewise(points, t),
        };
        Ok(out.clamp(0.0, 1.0))
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Logarithmic { .. } => 1,
            Self::SCurve { .. } => 2,
            Self::PiecewiseLinear { .. } => 3,
        }
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn eval_piecewise(points: &[CurveBreakpoint], t: f64) -> f64 {
    let first = match points.first() {
        Some(p) => p,
        None => return t,
    };
    if t <= first.x {
        return first.y;
    }
    let last = match points.last() {
        Some(p) => p,
        None => return t,
    };
    if t >= last.x {
        return last.y;
    }
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if t >= a.x && t <= b.x {
            let ratio = (t - a.x) / (b.x - a.x);
            return a.y + ratio * (b.y - a.y);
        }
    }
    last.y
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    pub fn new(min: f64, max: f64) -> Result<Self, MacroCurveRemapError> {
        let lo = check_finite("range.min", min)?;
        let hi = check_finite("range.max", max)?;
        if lo >= hi {
            return Err(MacroCurveRemapError::InvalidRange { field: "range" });
        }
        Ok(Self { min: lo, max: hi })
    }

    pub fn validate(self) -> Result<(), MacroCurveRemapError> {
        let _ = Self::new(self.min, self.max)?;
        Ok(())
    }

    pub fn normalized_to_domain(self, normalized: f64) -> f64 {
        let t = normalized.clamp(0.0, 1.0);
        self.min + t * (self.max - self.min)
    }

    pub fn domain_to_normalized(self, value: f64) -> Result<f64, MacroCurveRemapError> {
        self.validate()?;
        let v = check_finite("domain_value", value)?;
        let clamped = v.clamp(self.min, self.max);
        Ok(((clamped - self.min) / (self.max - self.min)).clamp(0.0, 1.0))
    }

    pub fn clamp(self, value: f64) -> f64 {
        value.clamp(self.min, self.max)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroTargetBinding {
    pub target_id: String,
    pub parameter_label: String,
    pub output_range: ValueRange,
    pub curve: CurveShape,
    pub polarity: PolarityMode,
    pub deadzone: DeadzoneSpec,
    pub enabled: bool,
    pub current_normalized: f64,
}

impl MacroTargetBinding {
    pub fn new(
        target_id: impl Into<String>,
        parameter_label: impl Into<String>,
        output_range: ValueRange,
        curve: CurveShape,
        polarity: PolarityMode,
        deadzone: DeadzoneSpec,
    ) -> Result<Self, MacroCurveRemapError> {
        let binding = Self {
            target_id: target_id.into(),
            parameter_label: parameter_label.into(),
            output_range,
            curve,
            polarity,
            deadzone,
            enabled: true,
            current_normalized: 0.0,
        };
        binding.validate()?;
        Ok(binding)
    }

    pub fn validate(&self) -> Result<(), MacroCurveRemapError> {
        check_non_empty_id("target_id", &self.target_id)?;
        check_non_empty_id("parameter_label", &self.parameter_label)?;
        self.output_range.validate()?;
        self.curve.validate()?;
        self.deadzone.validate()?;
        let _ = check_unit("current_normalized", self.current_normalized)?;
        Ok(())
    }

    pub fn evaluate_input(
        &self,
        macro_input: f64,
    ) -> Result<EvaluatedTarget, MacroCurveRemapError> {
        self.validate()?;
        let raw = check_unit("macro_input", macro_input)?;
        if !self.enabled {
            let kept = self.current_normalized.clamp(0.0, 1.0);
            return Ok(EvaluatedTarget {
                target_id: self.target_id.clone(),
                normalized_output: kept,
                mapped_value: self.output_range.normalized_to_domain(kept),
                bipolar_output: self.polarity.to_bipolar(kept),
                bypassed: true,
            });
        }
        let after_deadzone = self.deadzone.apply(raw, self.polarity.is_bipolar())?;
        let shaped = self.curve.eval(after_deadzone)?;
        let polarized = self.polarity.apply(shaped);
        let mapped = self.output_range.normalized_to_domain(polarized);
        Ok(EvaluatedTarget {
            target_id: self.target_id.clone(),
            normalized_output: polarized,
            mapped_value: mapped,
            bipolar_output: self.polarity.to_bipolar(polarized),
            bypassed: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedTarget {
    pub target_id: String,
    pub normalized_output: f64,
    pub mapped_value: f64,
    pub bipolar_output: f64,
    pub bypassed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncState {
    #[default]
    Idle,
    Armed,
    Applying,
    Synced,
    Faulted,
}

impl SyncState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Armed => "预备同步",
            Self::Applying => "正在应用",
            Self::Synced => "已同步",
            Self::Faulted => "异常",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Idle, Self::Armed)
                | (Self::Armed, Self::Applying)
                | (Self::Armed, Self::Idle)
                | (Self::Applying, Self::Synced)
                | (Self::Applying, Self::Faulted)
                | (Self::Synced, Self::Armed)
                | (Self::Synced, Self::Idle)
                | (Self::Faulted, Self::Idle)
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Armed => 1,
            Self::Applying => 2,
            Self::Synced => 3,
            Self::Faulted => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobController {
    pub macro_id: String,
    pub macro_value: f64,
    pub targets: Vec<MacroTargetBinding>,
    pub sync_state: SyncState,
    pub revision: u64,
    pub last_error: Option<MacroCurveRemapError>,
}

impl MacroKnobController {
    pub fn new(
        macro_id: impl Into<String>,
        initial_value: f64,
    ) -> Result<Self, MacroCurveRemapError> {
        let id = macro_id.into();
        check_non_empty_id("macro_id", &id)?;
        let value = check_unit("macro_value", initial_value)?;
        Ok(Self {
            macro_id: id,
            macro_value: value,
            targets: Vec::new(),
            sync_state: SyncState::Idle,
            revision: 0,
            last_error: None,
        })
    }

    pub fn add_target(&mut self, binding: MacroTargetBinding) -> Result<(), MacroCurveRemapError> {
        binding.validate()?;
        if self.targets.len() >= MAX_TARGETS {
            return Err(MacroCurveRemapError::TargetLimitExceeded {
                count: self.targets.len() + 1,
                max: MAX_TARGETS,
            });
        }
        if self
            .targets
            .iter()
            .any(|item| item.target_id == binding.target_id)
        {
            return Err(MacroCurveRemapError::DuplicateTargetId {
                target_id: binding.target_id,
            });
        }
        self.targets.push(binding);
        Ok(())
    }

    pub fn remove_target(
        &mut self,
        target_id: &str,
    ) -> Result<MacroTargetBinding, MacroCurveRemapError> {
        let pos = self
            .targets
            .iter()
            .position(|item| item.target_id == target_id)
            .ok_or_else(|| MacroCurveRemapError::TargetNotFound {
                target_id: target_id.to_string(),
            })?;
        Ok(self.targets.remove(pos))
    }

    pub fn set_target_enabled(
        &mut self,
        target_id: &str,
        enabled: bool,
    ) -> Result<(), MacroCurveRemapError> {
        let binding = self
            .targets
            .iter_mut()
            .find(|item| item.target_id == target_id)
            .ok_or_else(|| MacroCurveRemapError::TargetNotFound {
                target_id: target_id.to_string(),
            })?;
        binding.enabled = enabled;
        Ok(())
    }

    pub fn transition_sync(&mut self, next: SyncState) -> Result<(), MacroCurveRemapError> {
        if !self.sync_state.can_transition_to(next) {
            return Err(MacroCurveRemapError::InvalidSyncTransition {
                from: self.sync_state.label(),
                to: next.label(),
            });
        }
        self.sync_state = next;
        Ok(())
    }

    pub fn set_macro_value(
        &mut self,
        value: f64,
    ) -> Result<Vec<EvaluatedTarget>, MacroCurveRemapError> {
        let v = check_unit("macro_value", value)?;
        self.macro_value = v;
        if self.targets.is_empty() {
            return Ok(Vec::new());
        }
        self.sync_all_targets()
    }

    pub fn sync_all_targets(&mut self) -> Result<Vec<EvaluatedTarget>, MacroCurveRemapError> {
        if self.targets.is_empty() {
            let err = MacroCurveRemapError::EmptyTargetList;
            self.last_error = Some(err.clone());
            return Err(err);
        }
        if matches!(self.sync_state, SyncState::Idle | SyncState::Synced) {
            self.transition_sync(SyncState::Armed)?;
        }
        if self.sync_state == SyncState::Armed {
            self.transition_sync(SyncState::Applying)?;
        }
        if self.sync_state != SyncState::Applying {
            let err = MacroCurveRemapError::InvalidSyncTransition {
                from: self.sync_state.label(),
                to: SyncState::Applying.label(),
            };
            self.last_error = Some(err.clone());
            return Err(err);
        }
        let mut results = Vec::with_capacity(self.targets.len());
        for target in &self.targets {
            match target.evaluate_input(self.macro_value) {
                Ok(eval) => results.push(eval),
                Err(err) => {
                    self.sync_state = SyncState::Faulted;
                    self.last_error = Some(err.clone());
                    return Err(err);
                }
            }
        }
        for (target, eval) in self.targets.iter_mut().zip(results.iter()) {
            if !eval.bypassed {
                target.current_normalized = eval.normalized_output;
            }
        }
        self.sync_state = SyncState::Synced;
        self.revision = self.revision.saturating_add(1);
        self.last_error = None;
        Ok(results)
    }

    pub fn reset_sync(&mut self) -> Result<(), MacroCurveRemapError> {
        if self.sync_state == SyncState::Idle {
            self.last_error = None;
            return Ok(());
        }
        self.transition_sync(SyncState::Idle)?;
        self.last_error = None;
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_bytes(hash, self.macro_id.as_bytes());
        hash = fnv1a_u64(hash, self.macro_value.to_bits());
        hash = fnv1a_bytes(hash, &[self.sync_state.code()]);
        hash = fnv1a_u64(hash, self.revision);
        hash = fnv1a_u64(hash, self.targets.len() as u64);
        for target in &self.targets {
            hash = fnv1a_bytes(hash, target.target_id.as_bytes());
            hash = fnv1a_bytes(hash, &[target.curve.code(), target.polarity.code()]);
            hash = fnv1a_bytes(hash, &[u8::from(target.enabled)]);
            hash = fnv1a_u64(hash, target.current_normalized.to_bits());
            hash = fnv1a_u64(hash, target.output_range.min.to_bits());
            hash = fnv1a_u64(hash, target.output_range.max.to_bits());
        }
        hash
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
