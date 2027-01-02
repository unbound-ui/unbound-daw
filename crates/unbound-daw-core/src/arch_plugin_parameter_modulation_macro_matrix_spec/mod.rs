use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0000_0100_0000_01b3
}

fn fnv1a_feed_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime = fnv1a_prime();
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_feed_u64(hash: u64, value: u64) -> u64 {
    fnv1a_feed_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_feed_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_feed_bytes(hash, &normalized.to_bits().to_le_bytes())
}

fn fnv1a_feed_str(hash: u64, text: &str) -> u64 {
    let with_len = fnv1a_feed_u64(hash, text.len() as u64);
    fnv1a_feed_bytes(with_len, text.as_bytes())
}

fn fnv1a_feed_bool(hash: u64, flag: bool) -> u64 {
    fnv1a_feed_bytes(hash, &[if flag { 1 } else { 0 }])
}

fn ensure_finite(value: f64, label: &str) -> Result<f64, MacroMatrixError> {
    if !value.is_finite() {
        return Err(MacroMatrixError::InvalidNormalizedValue(format!(
            "{label}必须为有限浮点数"
        )));
    }
    Ok(value)
}

fn ensure_unit_range(value: f64, label: &str) -> Result<f64, MacroMatrixError> {
    let v = ensure_finite(value, label)?;
    if !(0.0..=1.0).contains(&v) {
        return Err(MacroMatrixError::InvalidRange(format!(
            "{label}超出归一化区间 [0.0, 1.0]: {v:.6}"
        )));
    }
    Ok(v)
}

fn ensure_bipolar_range(value: f64, label: &str) -> Result<f64, MacroMatrixError> {
    let v = ensure_finite(value, label)?;
    if !(-1.0..=1.0).contains(&v) {
        return Err(MacroMatrixError::InvalidRange(format!(
            "{label}超出双极性区间 [-1.0, 1.0]: {v:.6}"
        )));
    }
    Ok(v)
}

fn ensure_non_empty_label(text: &str, label: &str) -> Result<(), MacroMatrixError> {
    if text.trim().is_empty() {
        return Err(MacroMatrixError::InvalidConfig(format!("{label}不能为空")));
    }
    Ok(())
}

fn soft_clip_unit(value: f64, knee: f64) -> f64 {
    let k = knee.clamp(0.01, 0.5);
    let low_knee = k;
    let high_knee = 1.0 - k;
    if value < low_knee {
        let excess = (low_knee - value) / k;
        (low_knee - k * excess.tanh()).clamp(0.0, 1.0)
    } else if value > high_knee {
        let excess = (value - high_knee) / k;
        (high_knee + k * excess.tanh()).clamp(0.0, 1.0)
    } else {
        value
    }
}

fn wrap_unit(value: f64) -> f64 {
    let rem = value.rem_euclid(1.0);
    if rem == 0.0 && value > 0.0 { 1.0 } else { rem }
}

fn fold_unit(value: f64) -> f64 {
    if (0.0..=1.0).contains(&value) {
        return value;
    }
    let period = value.rem_euclid(2.0);
    if period <= 1.0 { period } else { 2.0 - period }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroMatrixError {
    InvalidConfig(String),
    InvalidMacroId(String),
    InvalidTargetId(String),
    InvalidRouteId(String),
    InvalidRange(String),
    InvalidNormalizedValue(String),
    InvalidAmount(String),
    InvalidCurveParam(String),
    InvalidSmoothing(String),
    CapacityExceeded(String),
    DuplicateMacro(u16),
    DuplicateTarget(u32),
    DuplicateRoute(u64),
    MacroNotFound(u16),
    TargetNotFound(u32),
    RouteNotFound(u64),
    MacroLocked(u16),
    FingerprintMismatch { expected: u64, actual: u64 },
}

impl MacroMatrixError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig(msg) => format!("宏矩阵配置无效：{msg}"),
            Self::InvalidMacroId(msg) => format!("宏旋钮标识无效：{msg}"),
            Self::InvalidTargetId(msg) => format!("目标参数标识无效：{msg}"),
            Self::InvalidRouteId(msg) => format!("调制路由标识无效：{msg}"),
            Self::InvalidRange(msg) => format!("映射范围无效：{msg}"),
            Self::InvalidNormalizedValue(msg) => format!("归一化参数值无效：{msg}"),
            Self::InvalidAmount(msg) => format!("调制深度无效：{msg}"),
            Self::InvalidCurveParam(msg) => format!("映射曲线参数无效：{msg}"),
            Self::InvalidSmoothing(msg) => format!("平滑时间参数无效：{msg}"),
            Self::CapacityExceeded(msg) => format!("超出矩阵容量上限：{msg}"),
            Self::DuplicateMacro(id) => format!("宏旋钮编号重复：{id}"),
            Self::DuplicateTarget(id) => format!("目标参数编号重复：{id}"),
            Self::DuplicateRoute(id) => format!("调制路由编号重复：{id}"),
            Self::MacroNotFound(id) => format!("未找到宏旋钮编号：{id}"),
            Self::TargetNotFound(id) => format!("未找到目标参数编号：{id}"),
            Self::RouteNotFound(id) => format!("未找到调制路由编号：{id}"),
            Self::MacroLocked(id) => format!("宏旋钮处于锁定状态，拒绝修改：{id}"),
            Self::FingerprintMismatch { expected, actual } => {
                format!("矩阵指纹校验失败：期望 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for MacroMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MacroMatrixError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroId(pub u16);

impl MacroId {
    pub fn new(raw: u16) -> Result<Self, MacroMatrixError> {
        if raw == 0 {
            return Err(MacroMatrixError::InvalidMacroId(
                "宏旋钮编号必须大于 0".to_string(),
            ));
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetId(pub u32);

impl TargetId {
    pub fn new(raw: u32) -> Result<Self, MacroMatrixError> {
        if raw == 0 {
            return Err(MacroMatrixError::InvalidTargetId(
                "目标参数编号必须大于 0".to_string(),
            ));
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteId(pub u64);

impl RouteId {
    pub fn new(raw: u64) -> Result<Self, MacroMatrixError> {
        if raw == 0 {
            return Err(MacroMatrixError::InvalidRouteId(
                "调制路由编号必须大于 0".to_string(),
            ));
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingPolarity {
    Unipolar,
    Bipolar,
    InvertedUnipolar,
    InvertedBipolar,
}

impl MappingPolarity {
    pub fn tag_u64(self) -> u64 {
        match self {
            Self::Unipolar => 1,
            Self::Bipolar => 2,
            Self::InvertedUnipolar => 3,
            Self::InvertedBipolar => 4,
        }
    }

    pub fn is_bipolar(self) -> bool {
        matches!(self, Self::Bipolar | Self::InvertedBipolar)
    }

    pub fn is_inverted(self) -> bool {
        matches!(self, Self::InvertedUnipolar | Self::InvertedBipolar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential(f64),
    Logarithmic(f64),
    SCurve(f64),
    Stepped(u16),
    DeadzoneCenter(f64),
}

impl MappingCurve {
    pub fn validate(self) -> Result<(), MacroMatrixError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential(power) => {
                if !power.is_finite() || !(0.1..=12.0).contains(&power) {
                    return Err(MacroMatrixError::InvalidCurveParam(format!(
                        "指数曲线幂次超出 [0.1, 12.0]: {power}"
                    )));
                }
                Ok(())
            }
            Self::Logarithmic(strength) => {
                if !strength.is_finite() || !(0.5..=100.0).contains(&strength) {
                    return Err(MacroMatrixError::InvalidCurveParam(format!(
                        "对数曲线强度超出 [0.5, 100.0]: {strength}"
                    )));
                }
                Ok(())
            }
            Self::SCurve(tension) => {
                if !tension.is_finite() || !(0.0..=1.0).contains(&tension) {
                    return Err(MacroMatrixError::InvalidCurveParam(format!(
                        "S 形曲线张力超出 [0.0, 1.0]: {tension}"
                    )));
                }
                Ok(())
            }
            Self::Stepped(steps) => {
                if !(2..=256).contains(&steps) {
                    return Err(MacroMatrixError::InvalidCurveParam(format!(
                        "阶梯曲线档位数量超出 [2, 256]: {steps}"
                    )));
                }
                Ok(())
            }
            Self::DeadzoneCenter(width) => {
                if !width.is_finite() || !(0.0..=0.45).contains(&width) {
                    return Err(MacroMatrixError::InvalidCurveParam(format!(
                        "中心死区宽度超出 [0.0, 0.45]: {width}"
                    )));
                }
                Ok(())
            }
        }
    }

    pub fn shape_unit(self, raw_t: f64) -> Result<f64, MacroMatrixError> {
        self.validate()?;
        let t = ensure_unit_range(raw_t, "曲线输入")?;
        let shaped = match self {
            Self::Linear => t,
            Self::Exponential(power) => t.powf(power),
            Self::Logarithmic(strength) => {
                let denom = (1.0 + strength).ln();
                if denom <= 0.0 {
                    t
                } else {
                    (1.0 + strength * t).ln() / denom
                }
            }
            Self::SCurve(tension) => {
                let smooth = t * t * (3.0 - 2.0 * t);
                let linear_blend = 1.0 - tension;
                t * linear_blend + smooth * tension
            }
            Self::Stepped(steps) => {
                let intervals = f64::from(steps - 1);
                (t * intervals).round() / intervals
            }
            Self::DeadzoneCenter(width) => {
                let half = width * 0.5;
                let low = 0.5 - half;
                let high = 0.5 + half;
                if t <= low {
                    if low <= 0.0 { 0.0 } else { 0.5 * (t / low) }
                } else if t >= high {
                    let span = 1.0 - high;
                    if span <= 0.0 {
                        1.0
                    } else {
                        0.5 + 0.5 * ((t - high) / span)
                    }
                } else {
                    0.5
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }

    pub fn feed_hash(self, hash: u64) -> u64 {
        match self {
            Self::Linear => fnv1a_feed_u64(hash, 1),
            Self::Exponential(p) => fnv1a_feed_f64(fnv1a_feed_u64(hash, 2), p),
            Self::Logarithmic(s) => fnv1a_feed_f64(fnv1a_feed_u64(hash, 3), s),
            Self::SCurve(k) => fnv1a_feed_f64(fnv1a_feed_u64(hash, 4), k),
            Self::Stepped(n) => fnv1a_feed_u64(fnv1a_feed_u64(hash, 5), u64::from(n)),
            Self::DeadzoneCenter(w) => fnv1a_feed_f64(fnv1a_feed_u64(hash, 6), w),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombineMode {
    Additive,
    Multiplicative,
    Maximum,
    Minimum,
    Average,
}

impl CombineMode {
    pub fn tag_u64(self) -> u64 {
        match self {
            Self::Additive => 1,
            Self::Multiplicative => 2,
            Self::Maximum => 3,
            Self::Minimum => 4,
            Self::Average => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RangeClampMode {
    HardClamp,
    SoftClip,
    WrapAround,
    FoldBack,
}

impl RangeClampMode {
    pub fn tag_u64(self) -> u64 {
        match self {
            Self::HardClamp => 1,
            Self::SoftClip => 2,
            Self::WrapAround => 3,
            Self::FoldBack => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteState {
    Active,
    Muted,
    Soloed,
    Bypassed,
}

impl RouteState {
    pub fn tag_u64(self) -> u64 {
        match self {
            Self::Active => 1,
            Self::Muted => 2,
            Self::Soloed => 3,
            Self::Bypassed => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroMatrixConfig {
    pub max_macros: usize,
    pub max_targets: usize,
    pub max_routes: usize,
    pub max_routes_per_macro: usize,
    pub max_routes_per_target: usize,
    pub soft_clip_knee: f64,
    pub allow_zero_amount_routes: bool,
    pub default_clamp_mode: RangeClampMode,
    pub default_combine_mode: CombineMode,
}

impl MacroMatrixConfig {
    pub fn validate(&self) -> Result<(), MacroMatrixError> {
        if self.max_macros == 0 || self.max_macros > 256 {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "最大宏旋钮数量超出 [1, 256]: {}",
                self.max_macros
            )));
        }
        if self.max_targets == 0 || self.max_targets > 4096 {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "最大目标参数数量超出 [1, 4096]: {}",
                self.max_targets
            )));
        }
        if self.max_routes == 0 || self.max_routes > 16_384 {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "最大调制路由数量超出 [1, 16384]: {}",
                self.max_routes
            )));
        }
        if self.max_routes_per_macro == 0 || self.max_routes_per_macro > self.max_routes {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "单宏最大路由数必须介于 [1, {}]",
                self.max_routes
            )));
        }
        if self.max_routes_per_target == 0 || self.max_routes_per_target > self.max_routes {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "单目标最大路由数必须介于 [1, {}]",
                self.max_routes
            )));
        }
        if !self.soft_clip_knee.is_finite() || !(0.01..=0.5).contains(&self.soft_clip_knee) {
            return Err(MacroMatrixError::InvalidConfig(format!(
                "软限幅拐点超出 [0.01, 0.5]: {}",
                self.soft_clip_knee
            )));
        }
        Ok(())
    }
}

pub fn default_studio_config() -> MacroMatrixConfig {
    MacroMatrixConfig {
        max_macros: 16,
        max_targets: 256,
        max_routes: 512,
        max_routes_per_macro: 64,
        max_routes_per_target: 16,
        soft_clip_knee: 0.12,
        allow_zero_amount_routes: true,
        default_clamp_mode: RangeClampMode::HardClamp,
        default_combine_mode: CombineMode::Additive,
    }
}

pub fn live_performance_config() -> MacroMatrixConfig {
    MacroMatrixConfig {
        max_macros: 8,
        max_targets: 128,
        max_routes: 256,
        max_routes_per_macro: 32,
        max_routes_per_target: 8,
        soft_clip_knee: 0.18,
        allow_zero_amount_routes: false,
        default_clamp_mode: RangeClampMode::SoftClip,
        default_combine_mode: CombineMode::Additive,
    }
}

pub fn sound_design_deep_config() -> MacroMatrixConfig {
    MacroMatrixConfig {
        max_macros: 64,
        max_targets: 1024,
        max_routes: 4096,
        max_routes_per_macro: 256,
        max_routes_per_target: 64,
        soft_clip_knee: 0.10,
        allow_zero_amount_routes: true,
        default_clamp_mode: RangeClampMode::HardClamp,
        default_combine_mode: CombineMode::Additive,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroSlotSpec {
    pub id: MacroId,
    pub name: String,
    pub value: f64,
    pub default_value: f64,
    pub polarity: MappingPolarity,
    pub bipolar_center: f64,
    pub smoothing_ms: f64,
    pub locked: bool,
    pub group_tag: String,
}

impl MacroSlotSpec {
    pub fn new(
        id: MacroId,
        name: impl Into<String>,
        default_value: f64,
        polarity: MappingPolarity,
    ) -> Result<Self, MacroMatrixError> {
        let name_str = name.into();
        ensure_non_empty_label(&name_str, "宏旋钮名称")?;
        let def_val = ensure_unit_range(default_value, "宏旋钮默认值")?;
        Ok(Self {
            id,
            name: name_str,
            value: def_val,
            default_value: def_val,
            polarity,
            bipolar_center: 0.5,
            smoothing_ms: 8.0,
            locked: false,
            group_tag: "默认分组".to_string(),
        })
    }

    pub fn validate(&self) -> Result<(), MacroMatrixError> {
        let _ = MacroId::new(self.id.raw())?;
        ensure_non_empty_label(&self.name, "宏旋钮名称")?;
        let _ = ensure_unit_range(self.value, "宏旋钮当前值")?;
        let _ = ensure_unit_range(self.default_value, "宏旋钮默认值")?;
        let _ = ensure_unit_range(self.bipolar_center, "双极性中心点")?;
        if !self.smoothing_ms.is_finite() || !(0.0..=5000.0).contains(&self.smoothing_ms) {
            return Err(MacroMatrixError::InvalidSmoothing(format!(
                "平滑时间超出 [0.0, 5000.0] 毫秒: {}",
                self.smoothing_ms
            )));
        }
        Ok(())
    }

    pub fn bipolar_position(&self) -> f64 {
        let v = self.value.clamp(0.0, 1.0);
        let c = self.bipolar_center.clamp(0.0, 1.0);
        if v >= c {
            let span = 1.0 - c;
            if span <= f64::EPSILON {
                0.0
            } else {
                ((v - c) / span).clamp(0.0, 1.0)
            }
        } else if c <= f64::EPSILON {
            0.0
        } else {
            ((v - c) / c).clamp(-1.0, 0.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetRangeSpec {
    pub id: TargetId,
    pub name: String,
    pub base_value: f64,
    pub min_bound: f64,
    pub max_bound: f64,
    pub physical_min: f64,
    pub physical_max: f64,
    pub unit: String,
    pub combine_mode: CombineMode,
    pub clamp_mode: RangeClampMode,
    pub step_count: Option<u32>,
}

impl TargetRangeSpec {
    pub fn new(
        id: TargetId,
        name: impl Into<String>,
        base_value: f64,
        physical_min: f64,
        physical_max: f64,
        unit: impl Into<String>,
    ) -> Result<Self, MacroMatrixError> {
        let name_str = name.into();
        ensure_non_empty_label(&name_str, "目标参数名称")?;
        let base = ensure_unit_range(base_value, "目标基准值")?;
        let pmin = ensure_finite(physical_min, "物理下限")?;
        let pmax = ensure_finite(physical_max, "物理上限")?;
        if pmax <= pmin {
            return Err(MacroMatrixError::InvalidRange(format!(
                "物理上限必须大于物理下限: [{pmin}, {pmax}]"
            )));
        }
        Ok(Self {
            id,
            name: name_str,
            base_value: base,
            min_bound: 0.0,
            max_bound: 1.0,
            physical_min: pmin,
            physical_max: pmax,
            unit: unit.into(),
            combine_mode: CombineMode::Additive,
            clamp_mode: RangeClampMode::HardClamp,
            step_count: None,
        })
    }

    pub fn validate(&self) -> Result<(), MacroMatrixError> {
        let _ = TargetId::new(self.id.raw())?;
        ensure_non_empty_label(&self.name, "目标参数名称")?;
        let _ = ensure_unit_range(self.base_value, "目标基准值")?;
        let low = ensure_unit_range(self.min_bound, "目标安全下限")?;
        let high = ensure_unit_range(self.max_bound, "目标安全上限")?;
        if high < low {
            return Err(MacroMatrixError::InvalidRange(format!(
                "目标安全上限不能小于下限: [{low}, {high}]"
            )));
        }
        let pmin = ensure_finite(self.physical_min, "物理下限")?;
        let pmax = ensure_finite(self.physical_max, "物理上限")?;
        if pmax <= pmin {
            return Err(MacroMatrixError::InvalidRange(format!(
                "物理上限必须大于物理下限: [{pmin}, {pmax}]"
            )));
        }
        if let Some(steps) = self.step_count
            && !(2..=4096).contains(&steps)
        {
            return Err(MacroMatrixError::InvalidRange(format!(
                "目标参数量化步数超出 [2, 4096]: {steps}"
            )));
        }
        Ok(())
    }

    pub fn to_physical(&self, normalized: f64) -> f64 {
        let n = normalized.clamp(0.0, 1.0);
        self.physical_min + (self.physical_max - self.physical_min) * n
    }

    pub fn from_physical(&self, physical: f64) -> Result<f64, MacroMatrixError> {
        let p = ensure_finite(physical, "物理值")?;
        let span = self.physical_max - self.physical_min;
        if span <= 0.0 {
            return Err(MacroMatrixError::InvalidRange("物理量程为零".to_string()));
        }
        Ok(((p - self.physical_min) / span).clamp(0.0, 1.0))
    }

    pub fn quantize_normalized(&self, value: f64) -> f64 {
        let clamped = value.clamp(self.min_bound, self.max_bound);
        match self.step_count {
            Some(steps) if steps >= 2 => {
                let intervals = f64::from(steps - 1);
                ((clamped * intervals).round() / intervals).clamp(self.min_bound, self.max_bound)
            }
            _ => clamped,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModulationRoute {
    pub id: RouteId,
    pub macro_id: MacroId,
    pub target_id: TargetId,
    pub polarity: MappingPolarity,
    pub range_min: f64,
    pub range_max: f64,
    pub amount: f64,
    pub curve: MappingCurve,
    pub state: RouteState,
    pub priority: i32,
    pub label: String,
}

impl ModulationRoute {
    pub fn new(
        id: RouteId,
        macro_id: MacroId,
        target_id: TargetId,
        polarity: MappingPolarity,
        range_min: f64,
        range_max: f64,
        amount: f64,
        curve: MappingCurve,
    ) -> Result<Self, MacroMatrixError> {
        let route = Self {
            id,
            macro_id,
            target_id,
            polarity,
            range_min,
            range_max,
            amount,
            curve,
            state: RouteState::Active,
            priority: 0,
            label: String::new(),
        };
        route.validate(true)?;
        Ok(route)
    }

    pub fn from_center_depth(
        id: RouteId,
        macro_id: MacroId,
        target_id: TargetId,
        depth: f64,
        amount: f64,
        curve: MappingCurve,
    ) -> Result<Self, MacroMatrixError> {
        let d = ensure_unit_range(depth, "双极性对称深度")?;
        Self::new(
            id,
            macro_id,
            target_id,
            MappingPolarity::Bipolar,
            -d,
            d,
            amount,
            curve,
        )
    }

    pub fn validate(&self, allow_zero_amount: bool) -> Result<(), MacroMatrixError> {
        let _ = RouteId::new(self.id.raw())?;
        let _ = MacroId::new(self.macro_id.raw())?;
        let _ = TargetId::new(self.target_id.raw())?;
        let rmin = ensure_bipolar_range(self.range_min, "路由范围下限")?;
        let rmax = ensure_bipolar_range(self.range_max, "路由范围上限")?;
        if rmin > rmax {
            return Err(MacroMatrixError::InvalidRange(format!(
                "路由范围下限不能大于上限: [{rmin}, {rmax}]"
            )));
        }
        let amt = ensure_bipolar_range(self.amount, "路由调制深度")?;
        if !allow_zero_amount && amt.abs() <= f64::EPSILON {
            return Err(MacroMatrixError::InvalidAmount(
                "当前策略禁止添加零深度路由".to_string(),
            ));
        }
        self.curve.validate()?;
        Ok(())
    }

    pub fn effective_bounds(&self) -> (f64, f64) {
        let a = self.range_min * self.amount;
        let b = self.range_max * self.amount;
        if a <= b { (a, b) } else { (b, a) }
    }

    pub fn evaluate_delta(
        &self,
        macro_value: f64,
        bipolar_center: f64,
    ) -> Result<f64, MacroMatrixError> {
        let m = ensure_unit_range(macro_value, "宏旋钮值")?;
        let c = ensure_unit_range(bipolar_center, "双极性中心点")?;
        let shaped = match self.polarity {
            MappingPolarity::Unipolar => self.curve.shape_unit(m)?,
            MappingPolarity::InvertedUnipolar => 1.0 - self.curve.shape_unit(m)?,
            MappingPolarity::Bipolar => {
                let shifted = if m >= c {
                    let span = 1.0 - c;
                    if span <= f64::EPSILON {
                        0.0
                    } else {
                        ((m - c) / span).clamp(0.0, 1.0)
                    }
                } else if c <= f64::EPSILON {
                    0.0
                } else {
                    -((c - m) / c).clamp(0.0, 1.0)
                };
                let mag = self.curve.shape_unit(shifted.abs())?;
                if shifted >= 0.0 { mag } else { -mag }
            }
            MappingPolarity::InvertedBipolar => {
                let shifted = if m >= c {
                    let span = 1.0 - c;
                    if span <= f64::EPSILON {
                        0.0
                    } else {
                        ((m - c) / span).clamp(0.0, 1.0)
                    }
                } else if c <= f64::EPSILON {
                    0.0
                } else {
                    -((c - m) / c).clamp(0.0, 1.0)
                };
                let mag = self.curve.shape_unit(shifted.abs())?;
                if shifted >= 0.0 { -mag } else { mag }
            }
        };

        let raw_mapped = if self.polarity.is_bipolar() {
            let center_out = 0.5 * (self.range_min + self.range_max);
            let half_span = 0.5 * (self.range_max - self.range_min);
            center_out + shaped * half_span
        } else {
            self.range_min + shaped * (self.range_max - self.range_min)
        };
        Ok(raw_mapped * self.amount)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RouteContribution {
    pub route_id: RouteId,
    pub macro_id: MacroId,
    pub delta: f64,
    pub state: RouteState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: TargetId,
    pub base_value: f64,
    pub total_delta: f64,
    pub pre_clamp_value: f64,
    pub final_normalized: f64,
    pub final_physical: f64,
    pub was_clamped: bool,
    pub solo_active: bool,
    pub contributions: Vec<RouteContribution>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixCellSummary {
    pub route_id: RouteId,
    pub macro_id: MacroId,
    pub target_id: TargetId,
    pub polarity: MappingPolarity,
    pub effective_min: f64,
    pub effective_max: f64,
    pub current_delta: f64,
    pub state: RouteState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixSnapshot {
    pub fingerprint: u64,
    pub macro_values: BTreeMap<MacroId, f64>,
    pub target_values: BTreeMap<TargetId, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetDelta {
    pub target_id: TargetId,
    pub before: f64,
    pub after: f64,
    pub diff: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixAuditReport {
    pub macro_count: usize,
    pub target_count: usize,
    pub route_count: usize,
    pub active_route_count: usize,
    pub muted_route_count: usize,
    pub soloed_route_count: usize,
    pub bypassed_route_count: usize,
    pub unmapped_macros: BTreeSet<MacroId>,
    pub unmapped_targets: BTreeSet<TargetId>,
    pub clamped_targets: BTreeSet<TargetId>,
    pub warnings: Vec<String>,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroModulationMatrix {
    config: MacroMatrixConfig,
    macros: BTreeMap<MacroId, MacroSlotSpec>,
    targets: BTreeMap<TargetId, TargetRangeSpec>,
    routes: BTreeMap<RouteId, ModulationRoute>,
    macro_routes: BTreeMap<MacroId, BTreeSet<RouteId>>,
    target_routes: BTreeMap<TargetId, BTreeSet<RouteId>>,
}

impl MacroModulationMatrix {
    pub fn new(config: MacroMatrixConfig) -> Result<Self, MacroMatrixError> {
        config.validate()?;
        Ok(Self {
            config,
            macros: BTreeMap::new(),
            targets: BTreeMap::new(),
            routes: BTreeMap::new(),
            macro_routes: BTreeMap::new(),
            target_routes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &MacroMatrixConfig {
        &self.config
    }

    pub fn register_macro(&mut self, slot: MacroSlotSpec) -> Result<(), MacroMatrixError> {
        slot.validate()?;
        if self.macros.contains_key(&slot.id) {
            return Err(MacroMatrixError::DuplicateMacro(slot.id.raw()));
        }
        if self.macros.len() >= self.config.max_macros {
            return Err(MacroMatrixError::CapacityExceeded(format!(
                "宏旋钮数量已达上限 {}",
                self.config.max_macros
            )));
        }
        let id = slot.id;
        self.macros.insert(id, slot);
        self.macro_routes.entry(id).or_default();
        Ok(())
    }

    pub fn remove_macro(&mut self, macro_id: MacroId) -> Result<Vec<RouteId>, MacroMatrixError> {
        if !self.macros.contains_key(&macro_id) {
            return Err(MacroMatrixError::MacroNotFound(macro_id.raw()));
        }
        self.macros.remove(&macro_id);
        let removed_ids: Vec<RouteId> = match self.macro_routes.remove(&macro_id) {
            Some(set) => set.into_iter().collect(),
            None => Vec::new(),
        };
        for rid in &removed_ids {
            if let Some(route) = self.routes.remove(rid)
                && let Some(target_set) = self.target_routes.get_mut(&route.target_id)
            {
                target_set.remove(rid);
            }
        }
        Ok(removed_ids)
    }

    pub fn get_macro(&self, macro_id: MacroId) -> Result<&MacroSlotSpec, MacroMatrixError> {
        self.macros
            .get(&macro_id)
            .ok_or(MacroMatrixError::MacroNotFound(macro_id.raw()))
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: MacroId,
        new_value: f64,
    ) -> Result<(), MacroMatrixError> {
        let v = ensure_unit_range(new_value, "宏旋钮目标值")?;
        let slot = self
            .macros
            .get_mut(&macro_id)
            .ok_or(MacroMatrixError::MacroNotFound(macro_id.raw()))?;
        if slot.locked {
            return Err(MacroMatrixError::MacroLocked(macro_id.raw()));
        }
        slot.value = v;
        Ok(())
    }

    pub fn set_macro_locked(
        &mut self,
        macro_id: MacroId,
        locked: bool,
    ) -> Result<(), MacroMatrixError> {
        let slot = self
            .macros
            .get_mut(&macro_id)
            .ok_or(MacroMatrixError::MacroNotFound(macro_id.raw()))?;
        slot.locked = locked;
        Ok(())
    }

    pub fn reset_macro(&mut self, macro_id: MacroId) -> Result<(), MacroMatrixError> {
        let slot = self
            .macros
            .get_mut(&macro_id)
            .ok_or(MacroMatrixError::MacroNotFound(macro_id.raw()))?;
        if slot.locked {
            return Err(MacroMatrixError::MacroLocked(macro_id.raw()));
        }
        slot.value = slot.default_value;
        Ok(())
    }

    pub fn reset_all_macros(&mut self) -> usize {
        let mut reset_count = 0usize;
        for slot in self.macros.values_mut() {
            if !slot.locked {
                slot.value = slot.default_value;
                reset_count += 1;
            }
        }
        reset_count
    }

    pub fn register_target(&mut self, target: TargetRangeSpec) -> Result<(), MacroMatrixError> {
        target.validate()?;
        if self.targets.contains_key(&target.id) {
            return Err(MacroMatrixError::DuplicateTarget(target.id.raw()));
        }
        if self.targets.len() >= self.config.max_targets {
            return Err(MacroMatrixError::CapacityExceeded(format!(
                "目标参数数量已达上限 {}",
                self.config.max_targets
            )));
        }
        let id = target.id;
        self.targets.insert(id, target);
        self.target_routes.entry(id).or_default();
        Ok(())
    }

    pub fn remove_target(&mut self, target_id: TargetId) -> Result<Vec<RouteId>, MacroMatrixError> {
        if !self.targets.contains_key(&target_id) {
            return Err(MacroMatrixError::TargetNotFound(target_id.raw()));
        }
        self.targets.remove(&target_id);
        let removed_ids: Vec<RouteId> = match self.target_routes.remove(&target_id) {
            Some(set) => set.into_iter().collect(),
            None => Vec::new(),
        };
        for rid in &removed_ids {
            if let Some(route) = self.routes.remove(rid)
                && let Some(macro_set) = self.macro_routes.get_mut(&route.macro_id)
            {
                macro_set.remove(rid);
            }
        }
        Ok(removed_ids)
    }

    pub fn get_target(&self, target_id: TargetId) -> Result<&TargetRangeSpec, MacroMatrixError> {
        self.targets
            .get(&target_id)
            .ok_or(MacroMatrixError::TargetNotFound(target_id.raw()))
    }

    pub fn set_target_base(
        &mut self,
        target_id: TargetId,
        new_base: f64,
    ) -> Result<(), MacroMatrixError> {
        let base = ensure_unit_range(new_base, "目标基准值")?;
        let target = self
            .targets
            .get_mut(&target_id)
            .ok_or(MacroMatrixError::TargetNotFound(target_id.raw()))?;
        target.base_value = base;
        Ok(())
    }

    pub fn add_route(&mut self, route: ModulationRoute) -> Result<(), MacroMatrixError> {
        route.validate(self.config.allow_zero_amount_routes)?;
        if self.routes.contains_key(&route.id) {
            return Err(MacroMatrixError::DuplicateRoute(route.id.raw()));
        }
        if !self.macros.contains_key(&route.macro_id) {
            return Err(MacroMatrixError::MacroNotFound(route.macro_id.raw()));
        }
        if !self.targets.contains_key(&route.target_id) {
            return Err(MacroMatrixError::TargetNotFound(route.target_id.raw()));
        }
        if self.routes.len() >= self.config.max_routes {
            return Err(MacroMatrixError::CapacityExceeded(format!(
                "调制路由总数已达上限 {}",
                self.config.max_routes
            )));
        }
        let macro_count = self
            .macro_routes
            .get(&route.macro_id)
            .map_or(0, BTreeSet::len);
        if macro_count >= self.config.max_routes_per_macro {
            return Err(MacroMatrixError::CapacityExceeded(format!(
                "宏旋钮 {} 路由数已达上限 {}",
                route.macro_id.raw(),
                self.config.max_routes_per_macro
            )));
        }
        let target_count = self
            .target_routes
            .get(&route.target_id)
            .map_or(0, BTreeSet::len);
        if target_count >= self.config.max_routes_per_target {
            return Err(MacroMatrixError::CapacityExceeded(format!(
                "目标参数 {} 路由数已达上限 {}",
                route.target_id.raw(),
                self.config.max_routes_per_target
            )));
        }

        let rid = route.id;
        let mid = route.macro_id;
        let tid = route.target_id;
        self.routes.insert(rid, route);
        self.macro_routes.entry(mid).or_default().insert(rid);
        self.target_routes.entry(tid).or_default().insert(rid);
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: RouteId) -> Result<ModulationRoute, MacroMatrixError> {
        let route = self
            .routes
            .remove(&route_id)
            .ok_or(MacroMatrixError::RouteNotFound(route_id.raw()))?;
        if let Some(mset) = self.macro_routes.get_mut(&route.macro_id) {
            mset.remove(&route_id);
        }
        if let Some(tset) = self.target_routes.get_mut(&route.target_id) {
            tset.remove(&route_id);
        }
        Ok(route)
    }

    pub fn set_route_state(
        &mut self,
        route_id: RouteId,
        new_state: RouteState,
    ) -> Result<(), MacroMatrixError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(MacroMatrixError::RouteNotFound(route_id.raw()))?;
        route.state = new_state;
        Ok(())
    }

    pub fn set_route_amount(
        &mut self,
        route_id: RouteId,
        new_amount: f64,
    ) -> Result<(), MacroMatrixError> {
        let amt = ensure_bipolar_range(new_amount, "路由调制深度")?;
        if !self.config.allow_zero_amount_routes && amt.abs() <= f64::EPSILON {
            return Err(MacroMatrixError::InvalidAmount(
                "当前策略禁止将路由深度设为零".to_string(),
            ));
        }
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(MacroMatrixError::RouteNotFound(route_id.raw()))?;
        route.amount = amt;
        Ok(())
    }

    pub fn routes_for_macro(&self, macro_id: MacroId) -> Vec<&ModulationRoute> {
        self.macro_routes
            .get(&macro_id)
            .into_iter()
            .flat_map(|set| set.iter())
            .filter_map(|rid| self.routes.get(rid))
            .collect()
    }

    pub fn routes_for_target(&self, target_id: TargetId) -> Vec<&ModulationRoute> {
        self.target_routes
            .get(&target_id)
            .into_iter()
            .flat_map(|set| set.iter())
            .filter_map(|rid| self.routes.get(rid))
            .collect()
    }

    pub fn evaluate_target(
        &self,
        target_id: TargetId,
    ) -> Result<TargetEvaluation, MacroMatrixError> {
        let target = self
            .targets
            .get(&target_id)
            .ok_or(MacroMatrixError::TargetNotFound(target_id.raw()))?;
        let mut route_refs: Vec<&ModulationRoute> = self.routes_for_target(target_id);
        route_refs.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)));

        let solo_active = route_refs.iter().any(|r| r.state == RouteState::Soloed);
        let mut contributions = Vec::with_capacity(route_refs.len());
        let mut deltas = Vec::with_capacity(route_refs.len());

        for route in route_refs {
            let slot = self
                .macros
                .get(&route.macro_id)
                .ok_or(MacroMatrixError::MacroNotFound(route.macro_id.raw()))?;
            let participates = if solo_active {
                route.state == RouteState::Soloed
            } else {
                route.state == RouteState::Active
            };
            let delta = if participates {
                route.evaluate_delta(slot.value, slot.bipolar_center)?
            } else {
                0.0
            };
            if participates {
                deltas.push(delta);
            }
            contributions.push(RouteContribution {
                route_id: route.id,
                macro_id: route.macro_id,
                delta,
                state: route.state,
            });
        }

        let (pre_clamp, total_delta) = if deltas.is_empty() {
            (target.base_value, 0.0)
        } else {
            match target.combine_mode {
                CombineMode::Additive => {
                    let sum: f64 = deltas.iter().copied().sum();
                    (target.base_value + sum, sum)
                }
                CombineMode::Multiplicative => {
                    let mut factor = 1.0;
                    for d in &deltas {
                        factor *= (1.0 + *d).max(0.0);
                    }
                    let combined = target.base_value * factor;
                    (combined, combined - target.base_value)
                }
                CombineMode::Maximum => {
                    let max_d = deltas.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    (target.base_value + max_d, max_d)
                }
                CombineMode::Minimum => {
                    let min_d = deltas.iter().copied().fold(f64::INFINITY, f64::min);
                    (target.base_value + min_d, min_d)
                }
                CombineMode::Average => {
                    let sum: f64 = deltas.iter().copied().sum();
                    let avg = sum / (deltas.len() as f64);
                    (target.base_value + avg, avg)
                }
            }
        };

        let clamped_unit = match target.clamp_mode {
            RangeClampMode::HardClamp => pre_clamp.clamp(0.0, 1.0),
            RangeClampMode::SoftClip => soft_clip_unit(pre_clamp, self.config.soft_clip_knee),
            RangeClampMode::WrapAround => wrap_unit(pre_clamp),
            RangeClampMode::FoldBack => fold_unit(pre_clamp),
        };
        let bounded = clamped_unit.clamp(target.min_bound, target.max_bound);
        let was_clamped = (pre_clamp - bounded).abs() > 1e-9;
        let final_normalized = target.quantize_normalized(bounded);
        let final_physical = target.to_physical(final_normalized);

        Ok(TargetEvaluation {
            target_id,
            base_value: target.base_value,
            total_delta,
            pre_clamp_value: pre_clamp,
            final_normalized,
            final_physical,
            was_clamped,
            solo_active,
            contributions,
        })
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<TargetId, TargetEvaluation>, MacroMatrixError> {
        let mut results = BTreeMap::new();
        for tid in self.targets.keys().copied() {
            results.insert(tid, self.evaluate_target(tid)?);
        }
        Ok(results)
    }

    pub fn active_matrix_cells(&self) -> Result<Vec<MatrixCellSummary>, MacroMatrixError> {
        let mut cells = Vec::with_capacity(self.routes.len());
        for route in self.routes.values() {
            let slot = self
                .macros
                .get(&route.macro_id)
                .ok_or(MacroMatrixError::MacroNotFound(route.macro_id.raw()))?;
            let (eff_min, eff_max) = route.effective_bounds();
            let current_delta = if matches!(route.state, RouteState::Active | RouteState::Soloed) {
                route.evaluate_delta(slot.value, slot.bipolar_center)?
            } else {
                0.0
            };
            cells.push(MatrixCellSummary {
                route_id: route.id,
                macro_id: route.macro_id,
                target_id: route.target_id,
                polarity: route.polarity,
                effective_min: eff_min,
                effective_max: eff_max,
                current_delta,
                state: route.state,
            });
        }
        Ok(cells)
    }

    pub fn snapshot_values(&self) -> Result<MatrixSnapshot, MacroMatrixError> {
        let evals = self.evaluate_all()?;
        let mut macro_values = BTreeMap::new();
        for (mid, slot) in &self.macros {
            macro_values.insert(*mid, slot.value);
        }
        let mut target_values = BTreeMap::new();
        for (tid, eval) in evals {
            target_values.insert(tid, eval.final_normalized);
        }
        Ok(MatrixSnapshot {
            fingerprint: self.fingerprint_u64(),
            macro_values,
            target_values,
        })
    }

    pub fn diff_snapshots(
        before: &MatrixSnapshot,
        after: &MatrixSnapshot,
        epsilon: f64,
    ) -> Vec<TargetDelta> {
        let threshold = if epsilon.is_finite() && epsilon >= 0.0 {
            epsilon
        } else {
            1e-6
        };
        let mut all_ids = BTreeSet::new();
        for id in before.target_values.keys().copied() {
            all_ids.insert(id);
        }
        for id in after.target_values.keys().copied() {
            all_ids.insert(id);
        }
        let mut deltas = Vec::new();
        for tid in all_ids {
            let b = match before.target_values.get(&tid).copied() {
                Some(v) => v,
                None => 0.0,
            };
            let a = match after.target_values.get(&tid).copied() {
                Some(v) => v,
                None => 0.0,
            };
            let diff = a - b;
            if diff.abs() > threshold {
                deltas.push(TargetDelta {
                    target_id: tid,
                    before: b,
                    after: a,
                    diff,
                });
            }
        }
        deltas
    }

    pub fn audit(&self) -> Result<MatrixAuditReport, MacroMatrixError> {
        let mut active_route_count = 0usize;
        let mut muted_route_count = 0usize;
        let mut soloed_route_count = 0usize;
        let mut bypassed_route_count = 0usize;
        for route in self.routes.values() {
            match route.state {
                RouteState::Active => active_route_count += 1,
                RouteState::Muted => muted_route_count += 1,
                RouteState::Soloed => soloed_route_count += 1,
                RouteState::Bypassed => bypassed_route_count += 1,
            }
        }

        let mut unmapped_macros = BTreeSet::new();
        for mid in self.macros.keys().copied() {
            if self.macro_routes.get(&mid).is_none_or(BTreeSet::is_empty) {
                unmapped_macros.insert(mid);
            }
        }

        let mut unmapped_targets = BTreeSet::new();
        for tid in self.targets.keys().copied() {
            if self.target_routes.get(&tid).is_none_or(BTreeSet::is_empty) {
                unmapped_targets.insert(tid);
            }
        }

        let mut clamped_targets = BTreeSet::new();
        let mut warnings = Vec::new();
        for (tid, eval) in self.evaluate_all()? {
            if eval.was_clamped {
                clamped_targets.insert(tid);
                warnings.push(format!(
                    "目标参数 {} 发生越界限幅：限幅前 {:.4}，最终 {:.4}",
                    tid.raw(),
                    eval.pre_clamp_value,
                    eval.final_normalized
                ));
            }
        }

        if !unmapped_macros.is_empty() {
            warnings.push(format!(
                "存在 {} 个未绑定路由的宏旋钮",
                unmapped_macros.len()
            ));
        }
        if soloed_route_count > 0 {
            warnings.push(format!(
                "当前有 {} 条独奏路由生效，可能屏蔽同目标其他路由",
                soloed_route_count
            ));
        }

        Ok(MatrixAuditReport {
            macro_count: self.macros.len(),
            target_count: self.targets.len(),
            route_count: self.routes.len(),
            active_route_count,
            muted_route_count,
            soloed_route_count,
            bypassed_route_count,
            unmapped_macros,
            unmapped_targets,
            clamped_targets,
            warnings,
            fingerprint: self.fingerprint_u64(),
        })
    }

    pub fn fingerprint_u64(&self) -> u64 {
        let mut h = fnv1a_offset_basis();
        h = fnv1a_feed_u64(h, self.config.max_macros as u64);
        h = fnv1a_feed_u64(h, self.config.max_targets as u64);
        h = fnv1a_feed_u64(h, self.config.max_routes as u64);
        h = fnv1a_feed_u64(h, self.config.max_routes_per_macro as u64);
        h = fnv1a_feed_u64(h, self.config.max_routes_per_target as u64);
        h = fnv1a_feed_f64(h, self.config.soft_clip_knee);
        h = fnv1a_feed_bool(h, self.config.allow_zero_amount_routes);
        h = fnv1a_feed_u64(h, self.config.default_clamp_mode.tag_u64());
        h = fnv1a_feed_u64(h, self.config.default_combine_mode.tag_u64());

        h = fnv1a_feed_u64(h, self.macros.len() as u64);
        for slot in self.macros.values() {
            h = fnv1a_feed_u64(h, u64::from(slot.id.raw()));
            h = fnv1a_feed_str(h, &slot.name);
            h = fnv1a_feed_f64(h, slot.value);
            h = fnv1a_feed_f64(h, slot.default_value);
            h = fnv1a_feed_u64(h, slot.polarity.tag_u64());
            h = fnv1a_feed_f64(h, slot.bipolar_center);
            h = fnv1a_feed_f64(h, slot.smoothing_ms);
            h = fnv1a_feed_bool(h, slot.locked);
            h = fnv1a_feed_str(h, &slot.group_tag);
        }

        h = fnv1a_feed_u64(h, self.targets.len() as u64);
        for target in self.targets.values() {
            h = fnv1a_feed_u64(h, u64::from(target.id.raw()));
            h = fnv1a_feed_str(h, &target.name);
            h = fnv1a_feed_f64(h, target.base_value);
            h = fnv1a_feed_f64(h, target.min_bound);
            h = fnv1a_feed_f64(h, target.max_bound);
            h = fnv1a_feed_f64(h, target.physical_min);
            h = fnv1a_feed_f64(h, target.physical_max);
            h = fnv1a_feed_str(h, &target.unit);
            h = fnv1a_feed_u64(h, target.combine_mode.tag_u64());
            h = fnv1a_feed_u64(h, target.clamp_mode.tag_u64());
            h = match target.step_count {
                Some(steps) => fnv1a_feed_u64(fnv1a_feed_bool(h, true), u64::from(steps)),
                None => fnv1a_feed_bool(h, false),
            };
        }

        h = fnv1a_feed_u64(h, self.routes.len() as u64);
        for route in self.routes.values() {
            h = fnv1a_feed_u64(h, route.id.raw());
            h = fnv1a_feed_u64(h, u64::from(route.macro_id.raw()));
            h = fnv1a_feed_u64(h, u64::from(route.target_id.raw()));
            h = fnv1a_feed_u64(h, route.polarity.tag_u64());
            h = fnv1a_feed_f64(h, route.range_min);
            h = fnv1a_feed_f64(h, route.range_max);
            h = fnv1a_feed_f64(h, route.amount);
            h = route.curve.feed_hash(h);
            h = fnv1a_feed_u64(h, route.state.tag_u64());
            h = fnv1a_feed_u64(h, route.priority as u64);
            h = fnv1a_feed_str(h, &route.label);
        }

        h
    }

    pub fn verify_fingerprint(&self, expected: u64) -> Result<(), MacroMatrixError> {
        let actual = self.fingerprint_u64();
        if actual != expected {
            return Err(MacroMatrixError::FingerprintMismatch { expected, actual });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
