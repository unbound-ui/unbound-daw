use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_EPSILON: f64 = 1e-9;
const MAX_BINDINGS_PER_MACRO: usize = 64;
const MAX_MOD_SOURCES_PER_TARGET: usize = 32;
const MAX_DEPENDENCY_DEPTH: usize = 16;
const MIN_DB_FLOOR: f64 = -120.0;
const MAX_CURVATURE: f64 = 16.0;
const MIN_STEEPNESS: f64 = 0.1;
const MAX_STEEPNESS: f64 = 40.0;
const MAX_STEPS: u32 = 256;
const MIN_STEPS: u32 = 2;
const DEFAULT_HISTORY_LIMIT: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroKnobId(pub String);

impl MacroKnobId {
    pub fn new(raw: &str) -> Result<Self, MacroMapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "宏旋钮标识".to_string(),
            });
        }
        if trimmed.len() > 128 {
            return Err(MacroMapError::IdentifierTooLong {
                field: "宏旋钮标识".to_string(),
                actual: trimmed.len(),
                limit: 128,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MacroKnobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId(pub String);

impl TargetParamId {
    pub fn new(raw: &str) -> Result<Self, MacroMapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "目标参数标识".to_string(),
            });
        }
        if trimmed.len() > 128 {
            return Err(MacroMapError::IdentifierTooLong {
                field: "目标参数标识".to_string(),
                actual: trimmed.len(),
                limit: 128,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TargetParamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModSourceId(pub String);

impl ModSourceId {
    pub fn new(raw: &str) -> Result<Self, MacroMapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "调制源标识".to_string(),
            });
        }
        if trimmed.len() > 128 {
            return Err(MacroMapError::IdentifierTooLong {
                field: "调制源标识".to_string(),
                actual: trimmed.len(),
                limit: 128,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ModSourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MappingBindingId(pub String);

impl MappingBindingId {
    pub fn new(raw: &str) -> Result<Self, MacroMapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "映射绑定标识".to_string(),
            });
        }
        if trimmed.len() > 128 {
            return Err(MacroMapError::IdentifierTooLong {
                field: "映射绑定标识".to_string(),
                actual: trimmed.len(),
                limit: 128,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MappingBindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalibrationProfileId(pub String);

impl CalibrationProfileId {
    pub fn new(raw: &str) -> Result<Self, MacroMapError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "校准档案标识".to_string(),
            });
        }
        if trimmed.len() > 128 {
            return Err(MacroMapError::IdentifierTooLong {
                field: "校准档案标识".to_string(),
                actual: trimmed.len(),
                limit: 128,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CalibrationProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroMapError {
    EmptyIdentifier {
        field: String,
    },
    IdentifierTooLong {
        field: String,
        actual: usize,
        limit: usize,
    },
    NonFiniteValue {
        field: String,
        value: f64,
    },
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRangeInterval {
        min: f64,
        max: f64,
        reason: String,
    },
    InversionForbidden {
        target_id: TargetParamId,
    },
    InvalidCurveParameter {
        field: String,
        reason: String,
    },
    InvalidDeadzone {
        reason: String,
    },
    MacroNotFound {
        macro_id: MacroKnobId,
    },
    MacroAlreadyExists {
        macro_id: MacroKnobId,
    },
    TargetNotFound {
        target_id: TargetParamId,
    },
    TargetAlreadyExists {
        target_id: TargetParamId,
    },
    BindingNotFound {
        binding_id: MappingBindingId,
    },
    BindingAlreadyExists {
        binding_id: MappingBindingId,
    },
    ModSourceNotFound {
        source_id: ModSourceId,
    },
    ModSourceAlreadyExists {
        source_id: ModSourceId,
    },
    CalibrationProfileNotFound {
        profile_id: CalibrationProfileId,
    },
    BindingLimitExceeded {
        macro_id: MacroKnobId,
        limit: usize,
    },
    ModSourceLimitExceeded {
        target_id: TargetParamId,
        limit: usize,
    },
    CircularDependency {
        cycle_path: Vec<MacroKnobId>,
        binding_ids: Vec<MappingBindingId>,
    },
    SelfLoopForbidden {
        macro_id: MacroKnobId,
    },
    DependencyDepthExceeded {
        macro_id: MacroKnobId,
        depth: usize,
        limit: usize,
    },
    MacroLocked {
        macro_id: MacroKnobId,
    },
    InsufficientCalibrationSamples {
        count: usize,
        required: usize,
    },
    InvalidCalibrationBounds {
        raw_min: f64,
        raw_center: f64,
        raw_max: f64,
    },
    LutSizeInvalid {
        size: usize,
    },
    SnapshotParseError {
        line: usize,
        reason: String,
    },
    HistoryEmpty,
    NumericConvergenceFailure {
        context: String,
    },
}

impl fmt::Display for MacroMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段「{field}」不能为空")
            }
            Self::IdentifierTooLong {
                field,
                actual,
                limit,
            } => {
                write!(f, "字段「{field}」长度 {actual} 超过上限 {limit}")
            }
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段「{field}」包含非有限数值：{value}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段「{field}」数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidRangeInterval { min, max, reason } => {
                write!(f, "区间 [{min}, {max}] 无效：{reason}")
            }
            Self::InversionForbidden { target_id } => {
                write!(f, "目标参数「{target_id}」禁止最小/最大反转区间")
            }
            Self::InvalidCurveParameter { field, reason } => {
                write!(f, "曲线参数「{field}」无效：{reason}")
            }
            Self::InvalidDeadzone { reason } => {
                write!(f, "死区校准参数无效：{reason}")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到宏旋钮「{macro_id}」")
            }
            Self::MacroAlreadyExists { macro_id } => {
                write!(f, "宏旋钮「{macro_id}」已存在")
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到目标参数「{target_id}」")
            }
            Self::TargetAlreadyExists { target_id } => {
                write!(f, "目标参数「{target_id}」已存在")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到映射绑定「{binding_id}」")
            }
            Self::BindingAlreadyExists { binding_id } => {
                write!(f, "映射绑定「{binding_id}」已存在")
            }
            Self::ModSourceNotFound { source_id } => {
                write!(f, "未找到调制源「{source_id}」")
            }
            Self::ModSourceAlreadyExists { source_id } => {
                write!(f, "调制源「{source_id}」已存在")
            }
            Self::CalibrationProfileNotFound { profile_id } => {
                write!(f, "未找到校准档案「{profile_id}」")
            }
            Self::BindingLimitExceeded { macro_id, limit } => {
                write!(f, "宏旋钮「{macro_id}」的目标映射数量已达上限 {limit}")
            }
            Self::ModSourceLimitExceeded { target_id, limit } => {
                write!(f, "目标参数「{target_id}」的调制源数量已达上限 {limit}")
            }
            Self::CircularDependency {
                cycle_path,
                binding_ids,
            } => {
                let path = cycle_path
                    .iter()
                    .map(MacroKnobId::as_str)
                    .collect::<Vec<_>>()
                    .join(" -> ");
                let edges = binding_ids
                    .iter()
                    .map(MappingBindingId::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "检测到循环依赖：{path}（涉及绑定：{edges}）")
            }
            Self::SelfLoopForbidden { macro_id } => {
                write!(f, "宏旋钮「{macro_id}」禁止自循环映射")
            }
            Self::DependencyDepthExceeded {
                macro_id,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "宏旋钮「{macro_id}」依赖链路深度 {depth} 超过上限 {limit}"
                )
            }
            Self::MacroLocked { macro_id } => {
                write!(f, "宏旋钮「{macro_id}」处于锁定状态，拒绝修改")
            }
            Self::InsufficientCalibrationSamples { count, required } => {
                write!(f, "校准样本不足：当前 {count}，至少需要 {required}")
            }
            Self::InvalidCalibrationBounds {
                raw_min,
                raw_center,
                raw_max,
            } => {
                write!(
                    f,
                    "校准边界无效：要求 raw_min({raw_min}) < raw_center({raw_center}) < raw_max({raw_max})"
                )
            }
            Self::LutSizeInvalid { size } => {
                write!(f, "曲线查找表大小 {size} 无效，要求至少为 2 且不超过 4096")
            }
            Self::SnapshotParseError { line, reason } => {
                write!(f, "快照第 {line} 行解析失败：{reason}")
            }
            Self::HistoryEmpty => write!(f, "撤销历史为空，无法回退"),
            Self::NumericConvergenceFailure { context } => {
                write!(f, "数值求解未能收敛：{context}")
            }
        }
    }
}

impl Error for MacroMapError {}

fn ensure_finite(field: &str, value: f64) -> Result<f64, MacroMapError> {
    if !value.is_finite() {
        return Err(MacroMapError::NonFiniteValue {
            field: field.to_string(),
            value,
        });
    }
    Ok(value)
}

fn ensure_range(field: &str, value: f64, min: f64, max: f64) -> Result<f64, MacroMapError> {
    ensure_finite(field, value)?;
    if value < min - DEFAULT_EPSILON || value > max + DEFAULT_EPSILON {
        return Err(MacroMapError::OutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(value.clamp(min, max))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroPolarity {
    Unipolar,
    Bipolar,
}

impl MacroPolarity {
    pub fn input_bounds(self) -> (f64, f64) {
        match self {
            Self::Unipolar => (0.0, 1.0),
            Self::Bipolar => (-1.0, 1.0),
        }
    }

    pub fn center_value(self) -> f64 {
        match self {
            Self::Unipolar => 0.5,
            Self::Bipolar => 0.0,
        }
    }

    pub fn to_unit(self, value: f64) -> Result<f64, MacroMapError> {
        let (min, max) = self.input_bounds();
        let clamped = ensure_range("宏输入值", value, min, max)?;
        Ok(match self {
            Self::Unipolar => clamped,
            Self::Bipolar => (clamped + 1.0) * 0.5,
        })
    }

    pub fn from_unit(self, unit: f64) -> Result<f64, MacroMapError> {
        let clamped = ensure_range("归一化输入值", unit, 0.0, 1.0)?;
        Ok(match self {
            Self::Unipolar => clamped,
            Self::Bipolar => clamped * 2.0 - 1.0,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unipolar => "unipolar",
            Self::Bipolar => "bipolar",
        }
    }

    pub fn parse_label(raw: &str) -> Result<Self, MacroMapError> {
        match raw.trim() {
            "unipolar" => Ok(Self::Unipolar),
            "bipolar" => Ok(Self::Bipolar),
            other => Err(MacroMapError::SnapshotParseError {
                line: 0,
                reason: format!("未知极性标识：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterUnit {
    Normalized,
    Decibels,
    Hertz,
    Milliseconds,
    Seconds,
    Percent,
    Semitones,
    Cents,
    Pan,
    Ratio,
    Custom(String),
}

impl ParameterUnit {
    pub fn symbol(&self) -> &str {
        match self {
            Self::Normalized => "norm",
            Self::Decibels => "dB",
            Self::Hertz => "Hz",
            Self::Milliseconds => "ms",
            Self::Seconds => "s",
            Self::Percent => "%",
            Self::Semitones => "st",
            Self::Cents => "ct",
            Self::Pan => "pan",
            Self::Ratio => "x",
            Self::Custom(s) => s.as_str(),
        }
    }

    pub fn parse_symbol(raw: &str) -> Self {
        match raw.trim() {
            "norm" => Self::Normalized,
            "dB" => Self::Decibels,
            "Hz" => Self::Hertz,
            "ms" => Self::Milliseconds,
            "s" => Self::Seconds,
            "%" => Self::Percent,
            "st" => Self::Semitones,
            "ct" => Self::Cents,
            "pan" => Self::Pan,
            "x" => Self::Ratio,
            other => Self::Custom(other.to_string()),
        }
    }
}

pub fn decibel_to_linear(db: f64) -> Result<f64, MacroMapError> {
    let val = ensure_finite("分贝值", db)?;
    if val <= MIN_DB_FLOOR {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(val / 20.0))
}

pub fn linear_to_decibel(linear: f64) -> Result<f64, MacroMapError> {
    let val = ensure_finite("线性增益", linear)?;
    if val <= 0.0 {
        return Ok(MIN_DB_FLOOR);
    }
    let db = 20.0 * val.log10();
    Ok(db.max(MIN_DB_FLOOR))
}

pub fn semitone_to_ratio(semitones: f64) -> Result<f64, MacroMapError> {
    let val = ensure_finite("半音数", semitones)?;
    Ok(2.0_f64.powf(val / 12.0))
}

pub fn ratio_to_semitone(ratio: f64) -> Result<f64, MacroMapError> {
    let val = ensure_finite("频率比", ratio)?;
    if val <= 0.0 {
        return Err(MacroMapError::OutOfRange {
            field: "频率比".to_string(),
            value: val,
            min: DEFAULT_EPSILON,
            max: f64::MAX,
        });
    }
    Ok(12.0 * val.log2())
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    pub id: MacroKnobId,
    pub name: String,
    pub polarity: MacroPolarity,
    pub default_value: f64,
    pub current_value: f64,
    pub smoothing_ms: f64,
    pub fine_step: f64,
    pub locked: bool,
    pub group_tag: String,
    pub max_bindings: usize,
}

impl MacroKnobSpec {
    pub fn new(
        id: MacroKnobId,
        name: &str,
        polarity: MacroPolarity,
        default_value: f64,
    ) -> Result<Self, MacroMapError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "宏旋钮名称".to_string(),
            });
        }
        let (min, max) = polarity.input_bounds();
        let def = ensure_range("宏默认数值", default_value, min, max)?;
        Ok(Self {
            id,
            name: trimmed.to_string(),
            polarity,
            default_value: def,
            current_value: def,
            smoothing_ms: 8.0,
            fine_step: 0.005,
            locked: false,
            group_tag: "default".to_string(),
            max_bindings: MAX_BINDINGS_PER_MACRO,
        })
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        if self.name.trim().is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "宏旋钮名称".to_string(),
            });
        }
        let (min, max) = self.polarity.input_bounds();
        ensure_range("宏默认数值", self.default_value, min, max)?;
        ensure_range("宏当前数值", self.current_value, min, max)?;
        ensure_range("平滑时间", self.smoothing_ms, 0.0, 5000.0)?;
        ensure_range("精细步进", self.fine_step, 1e-6, 0.5)?;
        if self.max_bindings == 0 || self.max_bindings > MAX_BINDINGS_PER_MACRO {
            return Err(MacroMapError::OutOfRange {
                field: "最大映射数量".to_string(),
                value: self.max_bindings as f64,
                min: 1.0,
                max: MAX_BINDINGS_PER_MACRO as f64,
            });
        }
        Ok(())
    }

    pub fn set_value(&mut self, value: f64) -> Result<f64, MacroMapError> {
        if self.locked {
            return Err(MacroMapError::MacroLocked {
                macro_id: self.id.clone(),
            });
        }
        let (min, max) = self.polarity.input_bounds();
        let clamped = ensure_range("宏输入值", value, min, max)?;
        self.current_value = clamped;
        Ok(clamped)
    }

    pub fn reset_to_default(&mut self) -> Result<f64, MacroMapError> {
        self.set_value(self.default_value)
    }

    pub fn current_unit(&self) -> Result<f64, MacroMapError> {
        self.polarity.to_unit(self.current_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParamSpec {
    pub id: TargetParamId,
    pub name: String,
    pub unit: ParameterUnit,
    pub physical_min: f64,
    pub physical_max: f64,
    pub default_normalized: f64,
    pub bipolar_center_norm: Option<f64>,
    pub allow_inversion: bool,
    pub max_modulation_sources: usize,
    pub linked_macro_id: Option<MacroKnobId>,
}

impl TargetParamSpec {
    pub fn new(
        id: TargetParamId,
        name: &str,
        unit: ParameterUnit,
        physical_min: f64,
        physical_max: f64,
        default_normalized: f64,
    ) -> Result<Self, MacroMapError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "目标参数名称".to_string(),
            });
        }
        ensure_finite("物理最小值", physical_min)?;
        ensure_finite("物理最大值", physical_max)?;
        if physical_max <= physical_min {
            return Err(MacroMapError::InvalidRangeInterval {
                min: physical_min,
                max: physical_max,
                reason: "物理最大值必须大于物理最小值".to_string(),
            });
        }
        let def_norm = ensure_range("目标默认归一化值", default_normalized, 0.0, 1.0)?;
        Ok(Self {
            id,
            name: trimmed.to_string(),
            unit,
            physical_min,
            physical_max,
            default_normalized: def_norm,
            bipolar_center_norm: None,
            allow_inversion: true,
            max_modulation_sources: MAX_MOD_SOURCES_PER_TARGET,
            linked_macro_id: None,
        })
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        if self.name.trim().is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "目标参数名称".to_string(),
            });
        }
        ensure_finite("物理最小值", self.physical_min)?;
        ensure_finite("物理最大值", self.physical_max)?;
        if self.physical_max <= self.physical_min {
            return Err(MacroMapError::InvalidRangeInterval {
                min: self.physical_min,
                max: self.physical_max,
                reason: "物理最大值必须大于物理最小值".to_string(),
            });
        }
        ensure_range("目标默认归一化值", self.default_normalized, 0.0, 1.0)?;
        if let Some(center) = self.bipolar_center_norm {
            ensure_range("双极中心归一化值", center, 0.0, 1.0)?;
        }
        if self.max_modulation_sources == 0
            || self.max_modulation_sources > MAX_MOD_SOURCES_PER_TARGET
        {
            return Err(MacroMapError::OutOfRange {
                field: "最大调制源数量".to_string(),
                value: self.max_modulation_sources as f64,
                min: 1.0,
                max: MAX_MOD_SOURCES_PER_TARGET as f64,
            });
        }
        Ok(())
    }

    pub fn norm_to_physical(&self, norm: f64) -> Result<f64, MacroMapError> {
        let clamped = ensure_range("目标归一化值", norm, 0.0, 1.0)?;
        if self.unit == ParameterUnit::Hertz && self.physical_min > 0.0 {
            let ratio = self.physical_max / self.physical_min;
            return Ok(self.physical_min * ratio.powf(clamped));
        }
        Ok(self.physical_min + (self.physical_max - self.physical_min) * clamped)
    }

    pub fn physical_to_norm(&self, physical: f64) -> Result<f64, MacroMapError> {
        let clamped = ensure_range("目标物理值", physical, self.physical_min, self.physical_max)?;
        if self.unit == ParameterUnit::Hertz && self.physical_min > 0.0 {
            let ratio = self.physical_max / self.physical_min;
            return Ok((clamped / self.physical_min).ln() / ratio.ln());
        }
        Ok((clamped - self.physical_min) / (self.physical_max - self.physical_min))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeInterval {
    pub min_norm: f64,
    pub max_norm: f64,
    pub clamp_output: bool,
    pub snap_epsilon: f64,
}

impl RangeInterval {
    pub fn new(min_norm: f64, max_norm: f64) -> Result<Self, MacroMapError> {
        let min = ensure_range("区间最小值", min_norm, 0.0, 1.0)?;
        let max = ensure_range("区间最大值", max_norm, 0.0, 1.0)?;
        Ok(Self {
            min_norm: min,
            max_norm: max,
            clamp_output: true,
            snap_epsilon: 0.0,
        })
    }

    pub fn full() -> Self {
        Self {
            min_norm: 0.0,
            max_norm: 1.0,
            clamp_output: true,
            snap_epsilon: 0.0,
        }
    }

    pub fn inverted_full() -> Self {
        Self {
            min_norm: 1.0,
            max_norm: 0.0,
            clamp_output: true,
            snap_epsilon: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        ensure_range("区间最小值", self.min_norm, 0.0, 1.0)?;
        ensure_range("区间最大值", self.max_norm, 0.0, 1.0)?;
        ensure_range("边界吸附容差", self.snap_epsilon, 0.0, 0.1)?;
        Ok(())
    }

    pub fn is_inverted(&self) -> bool {
        self.min_norm > self.max_norm
    }

    pub fn is_collapsed(&self) -> bool {
        (self.max_norm - self.min_norm).abs() <= DEFAULT_EPSILON
    }

    pub fn span(&self) -> f64 {
        (self.max_norm - self.min_norm).abs()
    }

    pub fn signed_span(&self) -> f64 {
        self.max_norm - self.min_norm
    }

    pub fn flip(self) -> Self {
        Self {
            min_norm: self.max_norm,
            max_norm: self.min_norm,
            clamp_output: self.clamp_output,
            snap_epsilon: self.snap_epsilon,
        }
    }

    pub fn contains_output(&self, value: f64) -> bool {
        let low = self.min_norm.min(self.max_norm);
        let high = self.min_norm.max(self.max_norm);
        value >= low - DEFAULT_EPSILON && value <= high + DEFAULT_EPSILON
    }

    pub fn map_unit(&self, unit: f64) -> Result<f64, MacroMapError> {
        let u = ensure_range("区间映射输入", unit, 0.0, 1.0)?;
        let mut out = self.min_norm + (self.max_norm - self.min_norm) * u;
        if self.snap_epsilon > 0.0 {
            if (out - self.min_norm).abs() <= self.snap_epsilon {
                out = self.min_norm;
            } else if (out - self.max_norm).abs() <= self.snap_epsilon {
                out = self.max_norm;
            }
        }
        if self.clamp_output {
            let low = self.min_norm.min(self.max_norm);
            let high = self.min_norm.max(self.max_norm);
            out = out.clamp(low, high);
        }
        Ok(out)
    }

    pub fn inverse_map_unit(&self, output: f64) -> Result<f64, MacroMapError> {
        ensure_finite("区间反映射输出", output)?;
        if self.is_collapsed() {
            return Ok(0.5);
        }
        let u = (output - self.min_norm) / (self.max_norm - self.min_norm);
        Ok(u.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveShape {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    Power,
    StepQuantized,
    HermiteBlend,
}

impl CurveShape {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
            Self::SCurve => "s_curve",
            Self::Power => "power",
            Self::StepQuantized => "step_quantized",
            Self::HermiteBlend => "hermite_blend",
        }
    }

    pub fn parse_label(raw: &str) -> Result<Self, MacroMapError> {
        match raw.trim() {
            "linear" => Ok(Self::Linear),
            "exponential" => Ok(Self::Exponential),
            "logarithmic" => Ok(Self::Logarithmic),
            "s_curve" => Ok(Self::SCurve),
            "power" => Ok(Self::Power),
            "step_quantized" => Ok(Self::StepQuantized),
            "hermite_blend" => Ok(Self::HermiteBlend),
            other => Err(MacroMapError::SnapshotParseError {
                line: 0,
                reason: format!("未知曲线类型：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSpec {
    pub shape: CurveShape,
    pub curvature: f64,
    pub bias: f64,
    pub steepness: f64,
    pub steps: u32,
    pub midpoint_shift: f64,
    pub symmetry: bool,
}

impl CurveSpec {
    pub fn linear() -> Self {
        Self {
            shape: CurveShape::Linear,
            curvature: 0.0,
            bias: 0.0,
            steepness: 6.0,
            steps: 8,
            midpoint_shift: 0.0,
            symmetry: false,
        }
    }

    pub fn exponential(curvature: f64) -> Result<Self, MacroMapError> {
        let mut spec = Self::linear();
        spec.shape = CurveShape::Exponential;
        spec.curvature = ensure_range("指数曲率", curvature, -MAX_CURVATURE, MAX_CURVATURE)?;
        Ok(spec)
    }

    pub fn logarithmic(curvature: f64) -> Result<Self, MacroMapError> {
        let mut spec = Self::linear();
        spec.shape = CurveShape::Logarithmic;
        spec.curvature = ensure_range("对数曲率", curvature, 0.0, MAX_CURVATURE)?;
        Ok(spec)
    }

    pub fn s_curve(steepness: f64, midpoint_shift: f64) -> Result<Self, MacroMapError> {
        let mut spec = Self::linear();
        spec.shape = CurveShape::SCurve;
        spec.steepness = ensure_range("S曲线陡度", steepness, MIN_STEEPNESS, MAX_STEEPNESS)?;
        spec.midpoint_shift = ensure_range("S曲线中点偏移", midpoint_shift, -0.45, 0.45)?;
        Ok(spec)
    }

    pub fn power(exponent: f64) -> Result<Self, MacroMapError> {
        let mut spec = Self::linear();
        spec.shape = CurveShape::Power;
        spec.curvature = ensure_range("幂指数", exponent, 0.1, MAX_CURVATURE)?;
        Ok(spec)
    }

    pub fn step_quantized(steps: u32) -> Result<Self, MacroMapError> {
        if !(MIN_STEPS..=MAX_STEPS).contains(&steps) {
            return Err(MacroMapError::InvalidCurveParameter {
                field: "量化阶梯数".to_string(),
                reason: format!("要求在 [{MIN_STEPS}, {MAX_STEPS}] 范围内，实际为 {steps}"),
            });
        }
        let mut spec = Self::linear();
        spec.shape = CurveShape::StepQuantized;
        spec.steps = steps;
        Ok(spec)
    }

    pub fn hermite_blend(bias: f64) -> Result<Self, MacroMapError> {
        let mut spec = Self::linear();
        spec.shape = CurveShape::HermiteBlend;
        spec.bias = ensure_range("埃尔米特偏置", bias, -1.0, 1.0)?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        match self.shape {
            CurveShape::Linear => Ok(()),
            CurveShape::Exponential => {
                ensure_range("指数曲率", self.curvature, -MAX_CURVATURE, MAX_CURVATURE)?;
                Ok(())
            }
            CurveShape::Logarithmic => {
                ensure_range("对数曲率", self.curvature, 0.0, MAX_CURVATURE)?;
                Ok(())
            }
            CurveShape::SCurve => {
                ensure_range("S曲线陡度", self.steepness, MIN_STEEPNESS, MAX_STEEPNESS)?;
                ensure_range("S曲线中点偏移", self.midpoint_shift, -0.45, 0.45)?;
                Ok(())
            }
            CurveShape::Power => {
                ensure_range("幂指数", self.curvature, 0.1, MAX_CURVATURE)?;
                Ok(())
            }
            CurveShape::StepQuantized => {
                if !(MIN_STEPS..=MAX_STEPS).contains(&self.steps) {
                    return Err(MacroMapError::InvalidCurveParameter {
                        field: "量化阶梯数".to_string(),
                        reason: format!(
                            "要求在 [{MIN_STEPS}, {MAX_STEPS}] 范围内，实际为 {}",
                            self.steps
                        ),
                    });
                }
                Ok(())
            }
            CurveShape::HermiteBlend => {
                ensure_range("埃尔米特偏置", self.bias, -1.0, 1.0)?;
                Ok(())
            }
        }
    }

    fn apply_raw(&self, x: f64) -> f64 {
        match self.shape {
            CurveShape::Linear => x,
            CurveShape::Exponential => {
                if self.curvature.abs() <= DEFAULT_EPSILON {
                    x
                } else {
                    let denom = self.curvature.exp() - 1.0;
                    ((self.curvature * x).exp() - 1.0) / denom
                }
            }
            CurveShape::Logarithmic => {
                if self.curvature <= DEFAULT_EPSILON {
                    x
                } else {
                    let k = self.curvature;
                    (1.0 + k * x).ln() / (1.0 + k).ln()
                }
            }
            CurveShape::SCurve => {
                let k = self.steepness;
                let mid = 0.5 + self.midpoint_shift;
                let s = |v: f64| 1.0 / (1.0 + (-k * (v - mid)).exp());
                let lo = s(0.0);
                let hi = s(1.0);
                if (hi - lo).abs() <= DEFAULT_EPSILON {
                    x
                } else {
                    (s(x) - lo) / (hi - lo)
                }
            }
            CurveShape::Power => x.powf(self.curvature),
            CurveShape::StepQuantized => {
                let n = (self.steps - 1) as f64;
                ((x * n).round() / n).clamp(0.0, 1.0)
            }
            CurveShape::HermiteBlend => {
                let smooth = x * x * (3.0 - 2.0 * x);
                let blend = (self.bias + 1.0) * 0.5;
                x * (1.0 - blend) + smooth * blend
            }
        }
    }

    pub fn apply_curve(&self, unit: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let x = ensure_range("曲线输入值", unit, 0.0, 1.0)?;
        if self.symmetry {
            let centered = x * 2.0 - 1.0;
            let mag = self.apply_raw(centered.abs());
            let signed = mag.copysign(centered);
            return Ok(((signed + 1.0) * 0.5).clamp(0.0, 1.0));
        }
        Ok(self.apply_raw(x).clamp(0.0, 1.0))
    }

    pub fn invert_curve(&self, output: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let y = ensure_range("曲线反求输出值", output, 0.0, 1.0)?;
        if self.shape == CurveShape::Linear {
            return Ok(y);
        }
        if self.shape == CurveShape::StepQuantized {
            return Ok(y);
        }
        if !self.symmetry {
            match self.shape {
                CurveShape::Exponential => {
                    if self.curvature.abs() <= DEFAULT_EPSILON {
                        return Ok(y);
                    }
                    let denom = self.curvature.exp() - 1.0;
                    let inner = (1.0 + y * denom).max(DEFAULT_EPSILON);
                    return Ok((inner.ln() / self.curvature).clamp(0.0, 1.0));
                }
                CurveShape::Logarithmic => {
                    if self.curvature <= DEFAULT_EPSILON {
                        return Ok(y);
                    }
                    let k = self.curvature;
                    return Ok((((1.0 + k).powf(y) - 1.0) / k).clamp(0.0, 1.0));
                }
                CurveShape::Power => {
                    return Ok(y.powf(1.0 / self.curvature).clamp(0.0, 1.0));
                }
                _ => {}
            }
        }
        let mut lo = 0.0;
        let mut hi = 1.0;
        for _ in 0..64 {
            let mid = (lo + hi) * 0.5;
            let val = self.apply_curve(mid)?;
            if (val - y).abs() <= 1e-10 {
                return Ok(mid);
            }
            if val < y {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mid = (lo + hi) * 0.5;
        let err = (self.apply_curve(mid)? - y).abs();
        if err > 1e-4 {
            return Err(MacroMapError::NumericConvergenceFailure {
                context: format!("曲线 {:?} 反求目标 {y}", self.shape),
            });
        }
        Ok(mid)
    }

    pub fn build_lut(&self, size: usize) -> Result<CurveLookupTable, MacroMapError> {
        CurveLookupTable::from_spec(self, size)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveLookupTable {
    pub samples: Vec<f64>,
    pub monotonic_non_decreasing: bool,
    pub max_endpoint_error: f64,
}

impl CurveLookupTable {
    pub fn from_spec(spec: &CurveSpec, size: usize) -> Result<Self, MacroMapError> {
        if !(2..=4096).contains(&size) {
            return Err(MacroMapError::LutSizeInvalid { size });
        }
        let mut samples = Vec::with_capacity(size);
        let denom = (size - 1) as f64;
        for i in 0..size {
            let x = i as f64 / denom;
            samples.push(spec.apply_curve(x)?);
        }
        let mut monotonic = true;
        for pair in samples.windows(2) {
            if pair[1] + DEFAULT_EPSILON < pair[0] {
                monotonic = false;
                break;
            }
        }
        let start_err = samples.first().map(|v| v.abs()).unwrap_or(0.0);
        let end_err = samples.last().map(|v| (v - 1.0).abs()).unwrap_or(0.0);
        Ok(Self {
            samples,
            monotonic_non_decreasing: monotonic,
            max_endpoint_error: start_err.max(end_err),
        })
    }

    pub fn sample(&self, unit: f64) -> Result<f64, MacroMapError> {
        let x = ensure_range("查找表采样位置", unit, 0.0, 1.0)?;
        if self.samples.len() < 2 {
            return Err(MacroMapError::LutSizeInvalid {
                size: self.samples.len(),
            });
        }
        let scaled = x * (self.samples.len() - 1) as f64;
        let idx = scaled.floor() as usize;
        if idx >= self.samples.len() - 1 {
            return Ok(self.samples[self.samples.len() - 1]);
        }
        let frac = scaled - idx as f64;
        let a = self.samples[idx];
        let b = self.samples[idx + 1];
        Ok(a + (b - a) * frac)
    }

    pub fn max_deviation_from(
        &self,
        spec: &CurveSpec,
        probes: usize,
    ) -> Result<f64, MacroMapError> {
        if probes < 2 {
            return Err(MacroMapError::LutSizeInvalid { size: probes });
        }
        let denom = (probes - 1) as f64;
        let mut max_err = 0.0_f64;
        for i in 0..probes {
            let x = i as f64 / denom;
            let exact = spec.apply_curve(x)?;
            let approx = self.sample(x)?;
            let diff = (exact - approx).abs();
            if diff > max_err {
                max_err = diff;
            }
        }
        Ok(max_err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeadzoneMode {
    CenterSymmetric,
    EdgeSnap,
    BipolarWindow,
    HysteresisCenter,
}

impl DeadzoneMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::CenterSymmetric => "center_symmetric",
            Self::EdgeSnap => "edge_snap",
            Self::BipolarWindow => "bipolar_window",
            Self::HysteresisCenter => "hysteresis_center",
        }
    }

    pub fn parse_label(raw: &str) -> Result<Self, MacroMapError> {
        match raw.trim() {
            "center_symmetric" => Ok(Self::CenterSymmetric),
            "edge_snap" => Ok(Self::EdgeSnap),
            "bipolar_window" => Ok(Self::BipolarWindow),
            "hysteresis_center" => Ok(Self::HysteresisCenter),
            other => Err(MacroMapError::SnapshotParseError {
                line: 0,
                reason: format!("未知死区模式：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneSpec {
    pub center: f64,
    pub half_width: f64,
    pub hysteresis: f64,
    pub mode: DeadzoneMode,
    pub snap_strength: f64,
    pub soft_knee: f64,
}

impl DeadzoneSpec {
    pub fn disabled() -> Self {
        Self {
            center: 0.5,
            half_width: 0.0,
            hysteresis: 0.0,
            mode: DeadzoneMode::CenterSymmetric,
            snap_strength: 1.0,
            soft_knee: 0.0,
        }
    }

    pub fn center_symmetric(center: f64, half_width: f64) -> Result<Self, MacroMapError> {
        let spec = Self {
            center,
            half_width,
            hysteresis: 0.0,
            mode: DeadzoneMode::CenterSymmetric,
            snap_strength: 1.0,
            soft_knee: 0.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn hysteresis_center(
        center: f64,
        half_width: f64,
        hysteresis: f64,
    ) -> Result<Self, MacroMapError> {
        let spec = Self {
            center,
            half_width,
            hysteresis,
            mode: DeadzoneMode::HysteresisCenter,
            snap_strength: 1.0,
            soft_knee: 0.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        ensure_range("死区中心位置", self.center, 0.0, 1.0)?;
        ensure_range("死区半宽", self.half_width, 0.0, 0.45)?;
        ensure_range("死区滞回宽度", self.hysteresis, 0.0, 0.2)?;
        ensure_range("死区吸附强度", self.snap_strength, 0.0, 1.0)?;
        ensure_range("死区软拐点", self.soft_knee, 0.0, 0.25)?;
        if self.half_width + self.hysteresis > 0.49 {
            return Err(MacroMapError::InvalidDeadzone {
                reason: "死区半宽与滞回宽度之和不能超过 0.49".to_string(),
            });
        }
        Ok(())
    }

    pub fn apply(&self, unit: f64) -> Result<f64, MacroMapError> {
        self.validate()?;
        let x = ensure_range("死区输入值", unit, 0.0, 1.0)?;
        if self.half_width <= DEFAULT_EPSILON {
            return Ok(x);
        }
        match self.mode {
            DeadzoneMode::CenterSymmetric | DeadzoneMode::HysteresisCenter => {
                let delta = x - self.center;
                let dist = delta.abs();
                if dist <= self.half_width {
                    let snapped = self.center;
                    return Ok(x * (1.0 - self.snap_strength) + snapped * self.snap_strength);
                }
                if delta > 0.0 {
                    let avail = (1.0 - self.center - self.half_width).max(DEFAULT_EPSILON);
                    let t = ((delta - self.half_width) / avail).clamp(0.0, 1.0);
                    let shaped = if self.soft_knee > 0.0 && t < self.soft_knee {
                        let k = t / self.soft_knee;
                        t * k * (2.0 - k)
                    } else {
                        t
                    };
                    Ok((self.center + shaped * (1.0 - self.center)).clamp(0.0, 1.0))
                } else {
                    let avail = (self.center - self.half_width).max(DEFAULT_EPSILON);
                    let t = ((dist - self.half_width) / avail).clamp(0.0, 1.0);
                    let shaped = if self.soft_knee > 0.0 && t < self.soft_knee {
                        let k = t / self.soft_knee;
                        t * k * (2.0 - k)
                    } else {
                        t
                    };
                    Ok((self.center - shaped * self.center).clamp(0.0, 1.0))
                }
            }
            DeadzoneMode::EdgeSnap => {
                if x <= self.half_width {
                    return Ok(0.0);
                }
                if x >= 1.0 - self.half_width {
                    return Ok(1.0);
                }
                let span = (1.0 - 2.0 * self.half_width).max(DEFAULT_EPSILON);
                Ok(((x - self.half_width) / span).clamp(0.0, 1.0))
            }
            DeadzoneMode::BipolarWindow => {
                let dist = (x - self.center).abs();
                if dist <= self.half_width {
                    Ok(self.center)
                } else {
                    Ok(x)
                }
            }
        }
    }

    pub fn apply_with_state(
        &self,
        unit: f64,
        state: &mut DeadzoneState,
    ) -> Result<f64, MacroMapError> {
        self.validate()?;
        let x = ensure_range("死区输入值", unit, 0.0, 1.0)?;
        if self.mode != DeadzoneMode::HysteresisCenter {
            let out = self.apply(x)?;
            let at_center = (out - self.center).abs() <= DEFAULT_EPSILON;
            if at_center && !state.latched_center {
                state.snap_count = state.snap_count.saturating_add(1);
            } else if !at_center && state.latched_center {
                state.exit_count = state.exit_count.saturating_add(1);
            }
            state.latched_center = at_center;
            state.last_output = out;
            return Ok(out);
        }
        let dist = (x - self.center).abs();
        let exit_threshold = self.half_width + self.hysteresis;
        if state.latched_center {
            if dist <= exit_threshold {
                state.last_output = self.center;
                return Ok(self.center);
            }
            state.latched_center = false;
            state.exit_count = state.exit_count.saturating_add(1);
        } else if dist <= self.half_width {
            state.latched_center = true;
            state.snap_count = state.snap_count.saturating_add(1);
            state.last_output = self.center;
            return Ok(self.center);
        }
        let out = self.apply(x)?;
        state.last_output = out;
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadzoneState {
    pub last_output: f64,
    pub latched_center: bool,
    pub snap_count: u64,
    pub exit_count: u64,
}

impl Default for DeadzoneState {
    fn default() -> Self {
        Self {
            last_output: 0.5,
            latched_center: false,
            snap_count: 0,
            exit_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationSample {
    pub raw_value: f64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeadzoneCalibrationReport {
    pub sample_count: usize,
    pub mean_raw: f64,
    pub min_raw: f64,
    pub max_raw: f64,
    pub peak_to_peak_jitter: f64,
    pub std_dev: f64,
    pub drift_offset: f64,
    pub recommended_half_width: f64,
    pub passed: bool,
    pub summary_zh: String,
}

pub fn calibrate_center_deadzone(
    samples: &[CalibrationSample],
    expected_center: f64,
    max_allowed_jitter: f64,
) -> Result<DeadzoneCalibrationReport, MacroMapError> {
    if samples.len() < 4 {
        return Err(MacroMapError::InsufficientCalibrationSamples {
            count: samples.len(),
            required: 4,
        });
    }
    let center = ensure_range("期望中心值", expected_center, 0.0, 1.0)?;
    let jitter_limit = ensure_range("最大允许抖动", max_allowed_jitter, 0.001, 0.45)?;
    let mut sum = 0.0;
    let mut min_raw = f64::MAX;
    let mut max_raw = f64::MIN;
    for sample in samples {
        let v = ensure_finite("校准采样值", sample.raw_value)?;
        sum += v;
        if v < min_raw {
            min_raw = v;
        }
        if v > max_raw {
            max_raw = v;
        }
    }
    let count_f = samples.len() as f64;
    let mean_raw = sum / count_f;
    let mut var_sum = 0.0;
    for sample in samples {
        let d = sample.raw_value - mean_raw;
        var_sum += d * d;
    }
    let std_dev = (var_sum / count_f).sqrt();
    let peak_to_peak_jitter = max_raw - min_raw;
    let drift_offset = mean_raw - center;
    let raw_rec = (peak_to_peak_jitter * 0.65 + std_dev * 1.5).max(0.005);
    let recommended_half_width = raw_rec.min(0.45);
    let passed = peak_to_peak_jitter <= jitter_limit && drift_offset.abs() <= jitter_limit * 0.75;
    let summary_zh = if passed {
        format!(
            "中心死区校准通过：抖动峰峰值 {peak_to_peak_jitter:.4}，推荐半宽 {recommended_half_width:.4}"
        )
    } else {
        format!(
            "中心死区校准告警：抖动峰峰值 {peak_to_peak_jitter:.4}，偏移 {drift_offset:.4}，建议检查硬件电位器"
        )
    };
    Ok(DeadzoneCalibrationReport {
        sample_count: samples.len(),
        mean_raw,
        min_raw,
        max_raw,
        peak_to_peak_jitter,
        std_dev,
        drift_offset,
        recommended_half_width,
        passed,
        summary_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnobCalibrationProfile {
    pub id: CalibrationProfileId,
    pub macro_id: MacroKnobId,
    pub raw_min: f64,
    pub raw_center: f64,
    pub raw_max: f64,
    pub deadzone: DeadzoneSpec,
    pub timestamp_ms: u64,
    pub drift_warnings: Vec<String>,
}

impl KnobCalibrationProfile {
    pub fn new(
        id: CalibrationProfileId,
        macro_id: MacroKnobId,
        raw_min: f64,
        raw_center: f64,
        raw_max: f64,
        deadzone: DeadzoneSpec,
        timestamp_ms: u64,
    ) -> Result<Self, MacroMapError> {
        ensure_finite("最小原始值", raw_min)?;
        ensure_finite("中心原始值", raw_center)?;
        ensure_finite("最大原始值", raw_max)?;
        if !(raw_min < raw_center && raw_center < raw_max) {
            return Err(MacroMapError::InvalidCalibrationBounds {
                raw_min,
                raw_center,
                raw_max,
            });
        }
        deadzone.validate()?;
        let mut warnings = Vec::new();
        let expected_mid = (raw_min + raw_max) * 0.5;
        let span = raw_max - raw_min;
        let asymmetry = (raw_center - expected_mid).abs() / span;
        if asymmetry > 0.1 {
            warnings.push(format!("硬件中心偏移比例达 {:.2}%", asymmetry * 100.0));
        }
        Ok(Self {
            id,
            macro_id,
            raw_min,
            raw_center,
            raw_max,
            deadzone,
            timestamp_ms,
            drift_warnings: warnings,
        })
    }

    pub fn normalize_raw(&self, raw: f64) -> Result<f64, MacroMapError> {
        let v = ensure_finite("硬件原始输入", raw)?;
        let clamped = v.clamp(self.raw_min, self.raw_max);
        let unit = if clamped <= self.raw_center {
            let denom = (self.raw_center - self.raw_min).max(DEFAULT_EPSILON);
            ((clamped - self.raw_min) / denom) * 0.5
        } else {
            let denom = (self.raw_max - self.raw_center).max(DEFAULT_EPSILON);
            0.5 + ((clamped - self.raw_center) / denom) * 0.5
        };
        self.deadzone.apply(unit.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModSourceKind {
    Macro,
    Lfo,
    Envelope,
    Velocity,
    Aftertouch,
    KeyTrack,
    Expression,
    ExternalCc,
    RandomSample,
}

impl ModSourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Macro => "macro",
            Self::Lfo => "lfo",
            Self::Envelope => "envelope",
            Self::Velocity => "velocity",
            Self::Aftertouch => "aftertouch",
            Self::KeyTrack => "key_track",
            Self::Expression => "expression",
            Self::ExternalCc => "external_cc",
            Self::RandomSample => "random_sample",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModCombineMode {
    Additive,
    Multiplicative,
    Maximum,
    Minimum,
    Average,
    PriorityOverride,
    BipolarSum,
}

impl ModCombineMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Additive => "additive",
            Self::Multiplicative => "multiplicative",
            Self::Maximum => "maximum",
            Self::Minimum => "minimum",
            Self::Average => "average",
            Self::PriorityOverride => "priority_override",
            Self::BipolarSum => "bipolar_sum",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimiterMode {
    HardClip,
    SoftKneeTanh,
    CubicSoftClip,
    FoldBack,
    ScaleNormalize,
}

impl LimiterMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::HardClip => "hard_clip",
            Self::SoftKneeTanh => "soft_knee_tanh",
            Self::CubicSoftClip => "cubic_soft_clip",
            Self::FoldBack => "fold_back",
            Self::ScaleNormalize => "scale_normalize",
        }
    }

    pub fn apply(self, value: f64, low: f64, high: f64) -> Result<(f64, bool, f64), MacroMapError> {
        ensure_finite("限幅输入值", value)?;
        ensure_finite("限幅下界", low)?;
        ensure_finite("限幅上界", high)?;
        if high <= low {
            return Err(MacroMapError::InvalidRangeInterval {
                min: low,
                max: high,
                reason: "限幅上界必须大于下界".to_string(),
            });
        }
        let clipped = value < low || value > high;
        let mid = (low + high) * 0.5;
        let half = (high - low) * 0.5;
        let out = match self {
            Self::HardClip => value.clamp(low, high),
            Self::SoftKneeTanh => {
                let norm = (value - mid) / half;
                mid + norm.tanh() * half
            }
            Self::CubicSoftClip => {
                let norm = ((value - mid) / half).clamp(-1.5, 1.5);
                let shaped = if norm.abs() >= 1.0 {
                    norm.signum()
                } else {
                    1.5 * norm - 0.5 * norm * norm * norm
                };
                mid + shaped.clamp(-1.0, 1.0) * half
            }
            Self::FoldBack => {
                let span = high - low;
                let mut shifted = (value - low).rem_euclid(2.0 * span);
                if shifted > span {
                    shifted = 2.0 * span - shifted;
                }
                low + shifted
            }
            Self::ScaleNormalize => {
                let norm = (value - mid) / half;
                if norm.abs() > 1.0 {
                    mid + norm.signum() * half
                } else {
                    value
                }
            }
        };
        let attenuation = (value - out).abs();
        Ok((out.clamp(low, high), clipped, attenuation))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModSourceSpec {
    pub id: ModSourceId,
    pub name: String,
    pub kind: ModSourceKind,
    pub value: f64,
    pub depth: f64,
    pub bipolar: bool,
    pub enabled: bool,
    pub slew_limit_per_sec: f64,
}

impl ModSourceSpec {
    pub fn new(
        id: ModSourceId,
        name: &str,
        kind: ModSourceKind,
        bipolar: bool,
        depth: f64,
    ) -> Result<Self, MacroMapError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MacroMapError::EmptyIdentifier {
                field: "调制源名称".to_string(),
            });
        }
        let d = ensure_range("调制深度", depth, -2.0, 2.0)?;
        Ok(Self {
            id,
            name: trimmed.to_string(),
            kind,
            value: 0.0,
            depth: d,
            bipolar,
            enabled: true,
            slew_limit_per_sec: 100.0,
        })
    }

    pub fn validate(&self) -> Result<(), MacroMapError> {
        let (min, max) = if self.bipolar {
            (-1.0, 1.0)
        } else {
            (0.0, 1.0)
        };
        ensure_range("调制源当前值", self.value, min, max)?;
        ensure_range("调制深度", self.depth, -2.0, 2.0)?;
        ensure_range("调制压摆率", self.slew_limit_per_sec, 0.01, 10000.0)?;
        Ok(())
    }

    pub fn step_toward(&mut self, target: f64, dt_sec: f64) -> Result<f64, MacroMapError> {
        let dt = ensure_range("步进时间间隔", dt_sec, 0.0, 10.0)?;
        let (min, max) = if self.bipolar {
            (-1.0, 1.0)
        } else {
            (0.0, 1.0)
        };
        let clamped_target = ensure_range("调制目标值", target, min, max)?;
        let max_delta = self.slew_limit_per_sec * dt;
        let delta = clamped_target - self.value;
        let next = if delta.abs() <= max_delta {
            clamped_target
        } else {
            self.value + max_delta.copysign(delta)
        };
        self.value = next.clamp(min, max);
        Ok(self.value)
    }

    pub fn contribution(&self) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        self.value * self.depth
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationContribution {
    pub source_id: ModSourceId,
    pub raw_value: f64,
    pub effective_depth: f64,
    pub contribution: f64,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationFrame {
    pub target_id: TargetParamId,
    pub base_value: f64,
    pub pre_limit_sum: f64,
    pub post_limit_value: f64,
    pub clipped: bool,
    pub limiter_attenuation: f64,
    pub combine_mode: ModCombineMode,
    pub limiter_mode: LimiterMode,
    pub contributions: Vec<ModulationContribution>,
}

pub fn combine_and_limit_modulations(
    target_id: &TargetParamId,
    base_value: f64,
    sources: &[(&ModSourceSpec, f64)],
    combine_mode: ModCombineMode,
    limiter_mode: LimiterMode,
) -> Result<ModulationFrame, MacroMapError> {
    let base = ensure_range("调制基础值", base_value, 0.0, 1.0)?;
    let mut contributions = Vec::with_capacity(sources.len());
    let mut active_values = Vec::new();
    let mut total_abs_weight = 0.0_f64;

    for (src, weight) in sources {
        src.validate()?;
        let w = ensure_range("调制权重", *weight, -2.0, 2.0)?;
        let effective_depth = src.depth * w;
        let contrib = if src.enabled {
            src.value * effective_depth
        } else {
            0.0
        };
        contributions.push(ModulationContribution {
            source_id: src.id.clone(),
            raw_value: src.value,
            effective_depth,
            contribution: contrib,
            bypassed: !src.enabled,
        });
        if src.enabled {
            active_values.push(contrib);
            total_abs_weight += effective_depth.abs();
        }
    }

    let pre_limit_sum = if active_values.is_empty() {
        base
    } else {
        match combine_mode {
            ModCombineMode::Additive => base + active_values.iter().sum::<f64>(),
            ModCombineMode::Multiplicative => {
                active_values.iter().fold(base, |acc, v| acc * (1.0 + v))
            }
            ModCombineMode::Maximum => active_values.iter().fold(base, |acc, v| acc.max(base + v)),
            ModCombineMode::Minimum => active_values.iter().fold(base, |acc, v| acc.min(base + v)),
            ModCombineMode::Average => {
                let sum: f64 = active_values.iter().sum();
                base + sum / (active_values.len() as f64)
            }
            ModCombineMode::PriorityOverride => base + active_values[active_values.len() - 1],
            ModCombineMode::BipolarSum => {
                let sum: f64 = active_values.iter().sum();
                let scale = if total_abs_weight > 1.0 {
                    1.0 / total_abs_weight
                } else {
                    1.0
                };
                base + sum * scale
            }
        }
    };

    let (post_limit_value, clipped, limiter_attenuation) =
        limiter_mode.apply(pre_limit_sum, 0.0, 1.0)?;

    Ok(ModulationFrame {
        target_id: target_id.clone(),
        base_value: base,
        pre_limit_sum,
        post_limit_value,
        clipped,
        limiter_attenuation,
        combine_mode,
        limiter_mode,
        contributions,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBinding {
    pub id: MappingBindingId,
    pub macro_id: MacroKnobId,
    pub target_id: TargetParamId,
    pub enabled: bool,
    pub range: RangeInterval,
    pub curve: CurveSpec,
    pub deadzone: DeadzoneSpec,
    pub modulation_weight: f64,
    pub priority: i32,
    pub label: String,
}

impl MacroBinding {
    pub fn new(
        id: MappingBindingId,
        macro_id: MacroKnobId,
        target_id: TargetParamId,
        range: RangeInterval,
        curve: CurveSpec,
        deadzone: DeadzoneSpec,
    ) -> Result<Self, MacroMapError> {
        range.validate()?;
        curve.validate()?;
        deadzone.validate()?;
        Ok(Self {
            id,
            macro_id,
            target_id,
            enabled: true,
            range,
            curve,
            deadzone,
            modulation_weight: 1.0,
            priority: 0,
            label: String::new(),
        })
    }

    pub fn validate(&self, target: &TargetParamSpec) -> Result<(), MacroMapError> {
        self.range.validate()?;
        self.curve.validate()?;
        self.deadzone.validate()?;
        ensure_range("映射调制权重", self.modulation_weight, -2.0, 2.0)?;
        if self.range.is_inverted() && !target.allow_inversion {
            return Err(MacroMapError::InversionForbidden {
                target_id: target.id.clone(),
            });
        }
        Ok(())
    }

    pub fn evaluate_unit(&self, input_unit: f64) -> Result<f64, MacroMapError> {
        let deadzoned = self.deadzone.apply(input_unit)?;
        let curved = self.curve.apply_curve(deadzoned)?;
        self.range.map_unit(curved)
    }

    pub fn evaluate_with_state(
        &self,
        input_unit: f64,
        state: &mut DeadzoneState,
    ) -> Result<f64, MacroMapError> {
        let deadzoned = self.deadzone.apply_with_state(input_unit, state)?;
        let curved = self.curve.apply_curve(deadzoned)?;
        self.range.map_unit(curved)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingEvaluation {
    pub binding_id: MappingBindingId,
    pub macro_id: MacroKnobId,
    pub target_id: TargetParamId,
    pub input_raw: f64,
    pub input_unit: f64,
    pub deadzoned_unit: f64,
    pub curved_unit: f64,
    pub mapped_norm: f64,
    pub mapped_physical: f64,
    pub inverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DependencyEdge {
    pub from_macro: MacroKnobId,
    pub to_target: TargetParamId,
    pub binding_id: MappingBindingId,
    pub target_as_macro: Option<MacroKnobId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CycleReport {
    pub cycle_path: Vec<MacroKnobId>,
    pub binding_ids: Vec<MappingBindingId>,
    pub description_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineAuditReport {
    pub macro_count: usize,
    pub target_count: usize,
    pub binding_count: usize,
    pub mod_source_count: usize,
    pub cycle_count: usize,
    pub findings: Vec<AuditFinding>,
}

impl EngineAuditReport {
    pub fn has_errors(&self) -> bool {
        self.findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub added_macros: Vec<MacroKnobId>,
    pub removed_macros: Vec<MacroKnobId>,
    pub modified_macros: Vec<MacroKnobId>,
    pub added_bindings: Vec<MappingBindingId>,
    pub removed_bindings: Vec<MappingBindingId>,
    pub modified_bindings: Vec<MappingBindingId>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.added_macros.is_empty()
            && self.removed_macros.is_empty()
            && self.modified_macros.is_empty()
            && self.added_bindings.is_empty()
            && self.removed_bindings.is_empty()
            && self.modified_bindings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct EngineSnapshotData {
    macros: BTreeMap<MacroKnobId, MacroKnobSpec>,
    targets: BTreeMap<TargetParamId, TargetParamSpec>,
    bindings: BTreeMap<MappingBindingId, MacroBinding>,
    mod_sources: BTreeMap<ModSourceId, ModSourceSpec>,
}

#[derive(Debug, Clone)]
pub struct MacroKnobRangeMapEngine {
    macros: BTreeMap<MacroKnobId, MacroKnobSpec>,
    targets: BTreeMap<TargetParamId, TargetParamSpec>,
    bindings: BTreeMap<MappingBindingId, MacroBinding>,
    mod_sources: BTreeMap<ModSourceId, ModSourceSpec>,
    target_mod_links: BTreeMap<TargetParamId, BTreeMap<ModSourceId, f64>>,
    calibration_profiles: BTreeMap<CalibrationProfileId, KnobCalibrationProfile>,
    deadzone_states: BTreeMap<MappingBindingId, DeadzoneState>,
    history: Vec<EngineSnapshotData>,
    history_limit: usize,
}

impl Default for MacroKnobRangeMapEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MacroKnobRangeMapEngine {
    pub fn new() -> Self {
        Self {
            macros: BTreeMap::new(),
            targets: BTreeMap::new(),
            bindings: BTreeMap::new(),
            mod_sources: BTreeMap::new(),
            target_mod_links: BTreeMap::new(),
            calibration_profiles: BTreeMap::new(),
            deadzone_states: BTreeMap::new(),
            history: Vec::new(),
            history_limit: DEFAULT_HISTORY_LIMIT,
        }
    }

    pub fn with_history_limit(mut self, limit: usize) -> Self {
        self.history_limit = limit.max(1);
        self
    }

    fn capture_history(&mut self) {
        if self.history.len() >= self.history_limit {
            self.history.remove(0);
        }
        self.history.push(EngineSnapshotData {
            macros: self.macros.clone(),
            targets: self.targets.clone(),
            bindings: self.bindings.clone(),
            mod_sources: self.mod_sources.clone(),
        });
    }

    pub fn undo(&mut self) -> Result<(), MacroMapError> {
        let Some(prev) = self.history.pop() else {
            return Err(MacroMapError::HistoryEmpty);
        };
        self.macros = prev.macros;
        self.targets = prev.targets;
        self.bindings = prev.bindings;
        self.mod_sources = prev.mod_sources;
        Ok(())
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn register_macro(&mut self, spec: MacroKnobSpec) -> Result<(), MacroMapError> {
        spec.validate()?;
        if self.macros.contains_key(&spec.id) {
            return Err(MacroMapError::MacroAlreadyExists {
                macro_id: spec.id.clone(),
            });
        }
        self.capture_history();
        self.macros.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn get_macro(&self, id: &MacroKnobId) -> Option<&MacroKnobSpec> {
        self.macros.get(id)
    }

    pub fn set_macro_value(&mut self, id: &MacroKnobId, value: f64) -> Result<f64, MacroMapError> {
        let macro_spec = self
            .macros
            .get_mut(id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: id.clone(),
            })?;
        macro_spec.set_value(value)
    }

    pub fn set_macro_locked(
        &mut self,
        id: &MacroKnobId,
        locked: bool,
    ) -> Result<(), MacroMapError> {
        let macro_spec = self
            .macros
            .get_mut(id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: id.clone(),
            })?;
        macro_spec.locked = locked;
        Ok(())
    }

    pub fn remove_macro(&mut self, id: &MacroKnobId) -> Result<MacroKnobSpec, MacroMapError> {
        if !self.macros.contains_key(id) {
            return Err(MacroMapError::MacroNotFound {
                macro_id: id.clone(),
            });
        }
        self.capture_history();
        self.bindings.retain(|_, b| &b.macro_id != id);
        let removed = self
            .macros
            .remove(id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: id.clone(),
            })?;
        Ok(removed)
    }

    pub fn register_target(&mut self, spec: TargetParamSpec) -> Result<(), MacroMapError> {
        spec.validate()?;
        if self.targets.contains_key(&spec.id) {
            return Err(MacroMapError::TargetAlreadyExists {
                target_id: spec.id.clone(),
            });
        }
        self.capture_history();
        self.targets.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn get_target(&self, id: &TargetParamId) -> Option<&TargetParamSpec> {
        self.targets.get(id)
    }

    pub fn register_mod_source(&mut self, spec: ModSourceSpec) -> Result<(), MacroMapError> {
        spec.validate()?;
        if self.mod_sources.contains_key(&spec.id) {
            return Err(MacroMapError::ModSourceAlreadyExists {
                source_id: spec.id.clone(),
            });
        }
        self.capture_history();
        self.mod_sources.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn set_mod_source_value(
        &mut self,
        id: &ModSourceId,
        value: f64,
    ) -> Result<(), MacroMapError> {
        let src = self
            .mod_sources
            .get_mut(id)
            .ok_or_else(|| MacroMapError::ModSourceNotFound {
                source_id: id.clone(),
            })?;
        let (min, max) = if src.bipolar { (-1.0, 1.0) } else { (0.0, 1.0) };
        src.value = ensure_range("调制源当前值", value, min, max)?;
        Ok(())
    }

    pub fn link_mod_source_to_target(
        &mut self,
        target_id: &TargetParamId,
        source_id: &ModSourceId,
        weight: f64,
    ) -> Result<(), MacroMapError> {
        let target = self
            .targets
            .get(target_id)
            .ok_or_else(|| MacroMapError::TargetNotFound {
                target_id: target_id.clone(),
            })?;
        if !self.mod_sources.contains_key(source_id) {
            return Err(MacroMapError::ModSourceNotFound {
                source_id: source_id.clone(),
            });
        }
        let w = ensure_range("调制权重", weight, -2.0, 2.0)?;
        let entry = self.target_mod_links.entry(target_id.clone()).or_default();
        if !entry.contains_key(source_id) && entry.len() >= target.max_modulation_sources {
            return Err(MacroMapError::ModSourceLimitExceeded {
                target_id: target_id.clone(),
                limit: target.max_modulation_sources,
            });
        }
        entry.insert(source_id.clone(), w);
        Ok(())
    }

    pub fn register_calibration_profile(
        &mut self,
        profile: KnobCalibrationProfile,
    ) -> Result<(), MacroMapError> {
        if !self.macros.contains_key(&profile.macro_id) {
            return Err(MacroMapError::MacroNotFound {
                macro_id: profile.macro_id.clone(),
            });
        }
        self.calibration_profiles
            .insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn get_calibration_profile(
        &self,
        id: &CalibrationProfileId,
    ) -> Option<&KnobCalibrationProfile> {
        self.calibration_profiles.get(id)
    }

    pub fn apply_calibrated_raw_input(
        &mut self,
        profile_id: &CalibrationProfileId,
        raw: f64,
    ) -> Result<f64, MacroMapError> {
        let profile = self.calibration_profiles.get(profile_id).ok_or_else(|| {
            MacroMapError::CalibrationProfileNotFound {
                profile_id: profile_id.clone(),
            }
        })?;
        let macro_id = profile.macro_id.clone();
        let unit = profile.normalize_raw(raw)?;
        let macro_spec =
            self.macros
                .get_mut(&macro_id)
                .ok_or_else(|| MacroMapError::MacroNotFound {
                    macro_id: macro_id.clone(),
                })?;
        let value = macro_spec.polarity.from_unit(unit)?;
        macro_spec.set_value(value)
    }

    pub fn bind_macro_to_target(&mut self, binding: MacroBinding) -> Result<(), MacroMapError> {
        if self.bindings.contains_key(&binding.id) {
            return Err(MacroMapError::BindingAlreadyExists {
                binding_id: binding.id.clone(),
            });
        }
        let macro_spec =
            self.macros
                .get(&binding.macro_id)
                .ok_or_else(|| MacroMapError::MacroNotFound {
                    macro_id: binding.macro_id.clone(),
                })?;
        let target_spec =
            self.targets
                .get(&binding.target_id)
                .ok_or_else(|| MacroMapError::TargetNotFound {
                    target_id: binding.target_id.clone(),
                })?;
        binding.validate(target_spec)?;

        let current_count = self
            .bindings
            .values()
            .filter(|b| b.macro_id == binding.macro_id)
            .count();
        if current_count >= macro_spec.max_bindings {
            return Err(MacroMapError::BindingLimitExceeded {
                macro_id: binding.macro_id.clone(),
                limit: macro_spec.max_bindings,
            });
        }

        if let Some(linked_macro) = &target_spec.linked_macro_id {
            if linked_macro == &binding.macro_id {
                return Err(MacroMapError::SelfLoopForbidden {
                    macro_id: binding.macro_id.clone(),
                });
            }
        }

        let binding_id = binding.id.clone();
        self.bindings.insert(binding_id.clone(), binding);

        if let Some(cycle) = self.detect_cycles().into_iter().next() {
            self.bindings.remove(&binding_id);
            return Err(MacroMapError::CircularDependency {
                cycle_path: cycle.cycle_path,
                binding_ids: cycle.binding_ids,
            });
        }

        if let Err(err) = self.check_dependency_depths() {
            self.bindings.remove(&binding_id);
            return Err(err);
        }

        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        binding_id: &MappingBindingId,
    ) -> Result<MacroBinding, MacroMapError> {
        self.deadzone_states.remove(binding_id);
        self.bindings
            .remove(binding_id)
            .ok_or_else(|| MacroMapError::BindingNotFound {
                binding_id: binding_id.clone(),
            })
    }

    pub fn bindings_for_macro(&self, macro_id: &MacroKnobId) -> Vec<&MacroBinding> {
        let mut list: Vec<&MacroBinding> = self
            .bindings
            .values()
            .filter(|b| &b.macro_id == macro_id)
            .collect();
        list.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)));
        list
    }

    pub fn dependency_edges(&self) -> Vec<DependencyEdge> {
        let mut edges = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            let target_as_macro = self
                .targets
                .get(&binding.target_id)
                .and_then(|t| t.linked_macro_id.clone());
            edges.push(DependencyEdge {
                from_macro: binding.macro_id.clone(),
                to_target: binding.target_id.clone(),
                binding_id: binding.id.clone(),
                target_as_macro,
            });
        }
        edges
    }

    pub fn detect_cycles(&self) -> Vec<CycleReport> {
        let mut adjacency: BTreeMap<MacroKnobId, Vec<(MacroKnobId, MappingBindingId)>> =
            BTreeMap::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if let Some(target) = self.targets.get(&binding.target_id) {
                if let Some(next_macro) = &target.linked_macro_id {
                    adjacency
                        .entry(binding.macro_id.clone())
                        .or_default()
                        .push((next_macro.clone(), binding.id.clone()));
                }
            }
        }
        for neighbors in adjacency.values_mut() {
            neighbors.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        }

        let mut visiting: BTreeSet<MacroKnobId> = BTreeSet::new();
        let mut visited: BTreeSet<MacroKnobId> = BTreeSet::new();
        let mut stack_nodes: Vec<MacroKnobId> = Vec::new();
        let mut stack_edges: Vec<MappingBindingId> = Vec::new();
        let mut reports = Vec::new();

        for node in self.macros.keys() {
            if !visited.contains(node) {
                dfs_cycles(
                    node,
                    &adjacency,
                    &mut visiting,
                    &mut visited,
                    &mut stack_nodes,
                    &mut stack_edges,
                    &mut reports,
                );
            }
        }
        reports
    }

    pub fn check_dependency_depths(&self) -> Result<usize, MacroMapError> {
        let mut adjacency: BTreeMap<MacroKnobId, Vec<MacroKnobId>> = BTreeMap::new();
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if let Some(next) = self
                .targets
                .get(&binding.target_id)
                .and_then(|t| t.linked_macro_id.clone())
            {
                adjacency
                    .entry(binding.macro_id.clone())
                    .or_default()
                    .push(next);
            }
        }
        let mut max_depth = 0usize;
        let mut memo: BTreeMap<MacroKnobId, usize> = BTreeMap::new();
        for macro_id in self.macros.keys() {
            let mut active = BTreeSet::new();
            let depth = compute_depth(macro_id, &adjacency, &mut active, &mut memo)?;
            if depth > MAX_DEPENDENCY_DEPTH {
                return Err(MacroMapError::DependencyDepthExceeded {
                    macro_id: macro_id.clone(),
                    depth,
                    limit: MAX_DEPENDENCY_DEPTH,
                });
            }
            if depth > max_depth {
                max_depth = depth;
            }
        }
        Ok(max_depth)
    }

    pub fn topological_order(&self) -> Result<Vec<MacroKnobId>, MacroMapError> {
        if let Some(cycle) = self.detect_cycles().into_iter().next() {
            return Err(MacroMapError::CircularDependency {
                cycle_path: cycle.cycle_path,
                binding_ids: cycle.binding_ids,
            });
        }
        let mut indegree: BTreeMap<MacroKnobId, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<MacroKnobId, Vec<MacroKnobId>> = BTreeMap::new();
        for macro_id in self.macros.keys() {
            indegree.insert(macro_id.clone(), 0);
        }
        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            if let Some(next_macro) = self
                .targets
                .get(&binding.target_id)
                .and_then(|t| t.linked_macro_id.clone())
            {
                if indegree.contains_key(&next_macro) {
                    adjacency
                        .entry(binding.macro_id.clone())
                        .or_default()
                        .push(next_macro.clone());
                    if let Some(deg) = indegree.get_mut(&next_macro) {
                        *deg += 1;
                    }
                }
            }
        }
        let mut ready: BTreeSet<MacroKnobId> = indegree
            .iter()
            .filter_map(|(k, v)| if *v == 0 { Some(k.clone()) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.macros.len());
        while let Some(node) = ready.pop_first() {
            order.push(node.clone());
            if let Some(neighbors) = adjacency.get(&node) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn evaluate_macro(
        &mut self,
        macro_id: &MacroKnobId,
    ) -> Result<Vec<BindingEvaluation>, MacroMapError> {
        let macro_spec = self
            .macros
            .get(macro_id)
            .ok_or_else(|| MacroMapError::MacroNotFound {
                macro_id: macro_id.clone(),
            })?
            .clone();
        let input_raw = macro_spec.current_value;
        let input_unit = macro_spec.polarity.to_unit(input_raw)?;
        let binding_ids: Vec<MappingBindingId> = self
            .bindings_for_macro(macro_id)
            .into_iter()
            .filter(|b| b.enabled)
            .map(|b| b.id.clone())
            .collect();

        let mut results = Vec::with_capacity(binding_ids.len());
        for bid in binding_ids {
            let binding = self
                .bindings
                .get(&bid)
                .ok_or_else(|| MacroMapError::BindingNotFound {
                    binding_id: bid.clone(),
                })?
                .clone();
            let target = self
                .targets
                .get(&binding.target_id)
                .ok_or_else(|| MacroMapError::TargetNotFound {
                    target_id: binding.target_id.clone(),
                })?
                .clone();
            let state = self.deadzone_states.entry(bid.clone()).or_default();
            let deadzoned_unit = binding.deadzone.apply_with_state(input_unit, state)?;
            let curved_unit = binding.curve.apply_curve(deadzoned_unit)?;
            let mapped_norm = binding.range.map_unit(curved_unit)?;
            let mapped_physical = target.norm_to_physical(mapped_norm)?;
            results.push(BindingEvaluation {
                binding_id: bid,
                macro_id: macro_id.clone(),
                target_id: target.id,
                input_raw,
                input_unit,
                deadzoned_unit,
                curved_unit,
                mapped_norm,
                mapped_physical,
                inverted: binding.range.is_inverted(),
            });
        }
        Ok(results)
    }

    pub fn evaluate_all(&mut self) -> Result<Vec<BindingEvaluation>, MacroMapError> {
        let order = self.topological_order()?;
        let mut all = Vec::new();
        for macro_id in order {
            let mut evals = self.evaluate_macro(&macro_id)?;
            all.append(&mut evals);
        }
        Ok(all)
    }

    pub fn evaluate_target_with_modulation(
        &mut self,
        target_id: &TargetParamId,
        combine_mode: ModCombineMode,
        limiter_mode: LimiterMode,
    ) -> Result<ModulationFrame, MacroMapError> {
        let target = self
            .targets
            .get(target_id)
            .ok_or_else(|| MacroMapError::TargetNotFound {
                target_id: target_id.clone(),
            })?
            .clone();

        let mut base_value = target.default_normalized;
        let matching_bindings: Vec<MacroBinding> = self
            .bindings
            .values()
            .filter(|b| b.enabled && &b.target_id == target_id)
            .cloned()
            .collect();
        if !matching_bindings.is_empty() {
            let mut weighted_delta = 0.0;
            let mut weight_sum = 0.0;
            for b in &matching_bindings {
                if let Some(m) = self.macros.get(&b.macro_id) {
                    let u = m.polarity.to_unit(m.current_value)?;
                    let v = b.evaluate_unit(u)?;
                    weighted_delta += v * b.modulation_weight;
                    weight_sum += b.modulation_weight.abs();
                }
            }
            if weight_sum > DEFAULT_EPSILON {
                base_value = (weighted_delta / weight_sum).clamp(0.0, 1.0);
            }
        }

        let mut source_refs: Vec<(&ModSourceSpec, f64)> = Vec::new();
        if let Some(links) = self.target_mod_links.get(target_id) {
            for (src_id, weight) in links {
                if let Some(src) = self.mod_sources.get(src_id) {
                    source_refs.push((src, *weight));
                }
            }
        }

        combine_and_limit_modulations(
            target_id,
            base_value,
            &source_refs,
            combine_mode,
            limiter_mode,
        )
    }

    pub fn audit(&self) -> EngineAuditReport {
        let cycles = self.detect_cycles();
        let mut findings = Vec::new();
        for cycle in &cycles {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "CYCLE_DETECTED".to_string(),
                message_zh: cycle.description_zh.clone(),
            });
        }
        for macro_spec in self.macros.values() {
            let count = self
                .bindings
                .values()
                .filter(|b| b.macro_id == macro_spec.id)
                .count();
            if count == 0 {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "UNBOUND_MACRO".to_string(),
                    message_zh: format!("宏旋钮「{}」尚未绑定任何目标参数", macro_spec.id),
                });
            }
        }
        for binding in self.bindings.values() {
            if binding.range.is_collapsed() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "COLLAPSED_RANGE".to_string(),
                    message_zh: format!("映射绑定「{}」的最小与最大值相同，输出为常量", binding.id),
                });
            }
            if binding.range.is_inverted() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Info,
                    code: "INVERTED_RANGE".to_string(),
                    message_zh: format!("映射绑定「{}」启用了最小/最大反转区间", binding.id),
                });
            }
        }
        EngineAuditReport {
            macro_count: self.macros.len(),
            target_count: self.targets.len(),
            binding_count: self.bindings.len(),
            mod_source_count: self.mod_sources.len(),
            cycle_count: cycles.len(),
            findings,
        }
    }

    pub fn diff_against(&self, other: &Self) -> SnapshotDiff {
        let mut added_macros = Vec::new();
        let mut removed_macros = Vec::new();
        let mut modified_macros = Vec::new();
        for id in other.macros.keys() {
            if !self.macros.contains_key(id) {
                added_macros.push(id.clone());
            } else if self.macros.get(id) != other.macros.get(id) {
                modified_macros.push(id.clone());
            }
        }
        for id in self.macros.keys() {
            if !other.macros.contains_key(id) {
                removed_macros.push(id.clone());
            }
        }

        let mut added_bindings = Vec::new();
        let mut removed_bindings = Vec::new();
        let mut modified_bindings = Vec::new();
        for id in other.bindings.keys() {
            if !self.bindings.contains_key(id) {
                added_bindings.push(id.clone());
            } else if self.bindings.get(id) != other.bindings.get(id) {
                modified_bindings.push(id.clone());
            }
        }
        for id in self.bindings.keys() {
            if !other.bindings.contains_key(id) {
                removed_bindings.push(id.clone());
            }
        }

        SnapshotDiff {
            added_macros,
            removed_macros,
            modified_macros,
            added_bindings,
            removed_bindings,
            modified_bindings,
        }
    }

    pub fn export_snapshot(&self) -> String {
        let mut lines = Vec::new();
        lines.push("FORMAT=AUTO_CTRL_W86_V1".to_string());
        for m in self.macros.values() {
            lines.push(format!(
                "MACRO|{}|{}|{}|{}|{}|{}|{}|{}",
                m.id.as_str(),
                m.name,
                m.polarity.label(),
                m.default_value,
                m.current_value,
                m.smoothing_ms,
                m.fine_step,
                m.locked
            ));
        }
        for t in self.targets.values() {
            let linked = t
                .linked_macro_id
                .as_ref()
                .map(MacroKnobId::as_str)
                .unwrap_or("");
            lines.push(format!(
                "TARGET|{}|{}|{}|{}|{}|{}|{}|{}",
                t.id.as_str(),
                t.name,
                t.unit.symbol(),
                t.physical_min,
                t.physical_max,
                t.default_normalized,
                t.allow_inversion,
                linked
            ));
        }
        for b in self.bindings.values() {
            lines.push(format!(
                "BINDING|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                b.id.as_str(),
                b.macro_id.as_str(),
                b.target_id.as_str(),
                b.enabled,
                b.range.min_norm,
                b.range.max_norm,
                b.curve.shape.label(),
                b.curve.curvature,
                b.curve.steepness,
                b.curve.steps,
                b.curve.symmetry,
                b.deadzone.center,
                b.deadzone.half_width,
                b.deadzone.hysteresis,
                b.deadzone.mode.label(),
                b.modulation_weight
            ));
        }
        lines.join("\n")
    }

    pub fn import_snapshot(text: &str) -> Result<Self, MacroMapError> {
        let mut engine = Self::new();
        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line == "FORMAT=AUTO_CTRL_W86_V1" {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            match parts.first().copied() {
                Some("MACRO") if parts.len() == 9 => {
                    let id = MacroKnobId::new(parts[1])?;
                    let polarity = MacroPolarity::parse_label(parts[3])?;
                    let default_val = parse_f64_field(line_no, parts[4])?;
                    let current_val = parse_f64_field(line_no, parts[5])?;
                    let smoothing_ms = parse_f64_field(line_no, parts[6])?;
                    let fine_step = parse_f64_field(line_no, parts[7])?;
                    let locked = parse_bool_field(line_no, parts[8])?;
                    let mut spec = MacroKnobSpec::new(id, parts[2], polarity, default_val)?;
                    spec.current_value = current_val;
                    spec.smoothing_ms = smoothing_ms;
                    spec.fine_step = fine_step;
                    spec.locked = locked;
                    engine.register_macro(spec)?;
                }
                Some("TARGET") if parts.len() == 9 => {
                    let id = TargetParamId::new(parts[1])?;
                    let unit = ParameterUnit::parse_symbol(parts[3]);
                    let physical_min = parse_f64_field(line_no, parts[4])?;
                    let physical_max = parse_f64_field(line_no, parts[5])?;
                    let default_norm = parse_f64_field(line_no, parts[6])?;
                    let allow_inv = parse_bool_field(line_no, parts[7])?;
                    let linked = if parts[8].is_empty() {
                        None
                    } else {
                        Some(MacroKnobId::new(parts[8])?)
                    };
                    let mut spec = TargetParamSpec::new(
                        id,
                        parts[2],
                        unit,
                        physical_min,
                        physical_max,
                        default_norm,
                    )?;
                    spec.allow_inversion = allow_inv;
                    spec.linked_macro_id = linked;
                    engine.register_target(spec)?;
                }
                Some("BINDING") if parts.len() == 17 => {
                    let id = MappingBindingId::new(parts[1])?;
                    let macro_id = MacroKnobId::new(parts[2])?;
                    let target_id = TargetParamId::new(parts[3])?;
                    let enabled = parse_bool_field(line_no, parts[4])?;
                    let min_norm = parse_f64_field(line_no, parts[5])?;
                    let max_norm = parse_f64_field(line_no, parts[6])?;
                    let shape = CurveShape::parse_label(parts[7])?;
                    let curvature = parse_f64_field(line_no, parts[8])?;
                    let steepness = parse_f64_field(line_no, parts[9])?;
                    let steps = parts[10].parse::<u32>().map_err(|_| {
                        MacroMapError::SnapshotParseError {
                            line: line_no,
                            reason: format!("无效整数阶梯值：{}", parts[10]),
                        }
                    })?;
                    let symmetry = parse_bool_field(line_no, parts[11])?;
                    let dz_center = parse_f64_field(line_no, parts[12])?;
                    let dz_hw = parse_f64_field(line_no, parts[13])?;
                    let dz_hyst = parse_f64_field(line_no, parts[14])?;
                    let dz_mode = DeadzoneMode::parse_label(parts[15])?;
                    let weight = parse_f64_field(line_no, parts[16])?;
                    let range = RangeInterval::new(min_norm, max_norm)?;
                    let mut curve = CurveSpec::linear();
                    curve.shape = shape;
                    curve.curvature = curvature;
                    curve.steepness = steepness;
                    curve.steps = steps;
                    curve.symmetry = symmetry;
                    let deadzone = DeadzoneSpec {
                        center: dz_center,
                        half_width: dz_hw,
                        hysteresis: dz_hyst,
                        mode: dz_mode,
                        snap_strength: 1.0,
                        soft_knee: 0.0,
                    };
                    let mut binding =
                        MacroBinding::new(id, macro_id, target_id, range, curve, deadzone)?;
                    binding.enabled = enabled;
                    binding.modulation_weight = weight;
                    engine.bind_macro_to_target(binding)?;
                }
                _ => {
                    return Err(MacroMapError::SnapshotParseError {
                        line: line_no,
                        reason: format!("无法识别或字段数不匹配：{line}"),
                    });
                }
            }
        }
        Ok(engine)
    }

    pub fn counts(&self) -> (usize, usize, usize, usize) {
        (
            self.macros.len(),
            self.targets.len(),
            self.bindings.len(),
            self.mod_sources.len(),
        )
    }
}

fn parse_f64_field(line: usize, raw: &str) -> Result<f64, MacroMapError> {
    let val = raw
        .parse::<f64>()
        .map_err(|_| MacroMapError::SnapshotParseError {
            line,
            reason: format!("无法解析浮点数值：{raw}"),
        })?;
    if !val.is_finite() {
        return Err(MacroMapError::SnapshotParseError {
            line,
            reason: format!("包含非有限数值：{raw}"),
        });
    }
    Ok(val)
}

fn parse_bool_field(line: usize, raw: &str) -> Result<bool, MacroMapError> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(MacroMapError::SnapshotParseError {
            line,
            reason: format!("无法解析布尔值：{other}"),
        }),
    }
}

fn dfs_cycles(
    node: &MacroKnobId,
    adjacency: &BTreeMap<MacroKnobId, Vec<(MacroKnobId, MappingBindingId)>>,
    visiting: &mut BTreeSet<MacroKnobId>,
    visited: &mut BTreeSet<MacroKnobId>,
    stack_nodes: &mut Vec<MacroKnobId>,
    stack_edges: &mut Vec<MappingBindingId>,
    reports: &mut Vec<CycleReport>,
) {
    visiting.insert(node.clone());
    stack_nodes.push(node.clone());

    if let Some(neighbors) = adjacency.get(node) {
        for (next, binding_id) in neighbors {
            if visiting.contains(next) {
                let start_idx = stack_nodes.iter().position(|n| n == next).unwrap_or(0);
                let mut cycle_path = stack_nodes[start_idx..].to_vec();
                cycle_path.push(next.clone());
                let mut edge_ids = if start_idx < stack_edges.len() {
                    stack_edges[start_idx..].to_vec()
                } else {
                    Vec::new()
                };
                edge_ids.push(binding_id.clone());
                let desc = format!(
                    "宏旋钮循环链路：{}",
                    cycle_path
                        .iter()
                        .map(MacroKnobId::as_str)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                );
                reports.push(CycleReport {
                    cycle_path,
                    binding_ids: edge_ids,
                    description_zh: desc,
                });
            } else if !visited.contains(next) {
                stack_edges.push(binding_id.clone());
                dfs_cycles(
                    next,
                    adjacency,
                    visiting,
                    visited,
                    stack_nodes,
                    stack_edges,
                    reports,
                );
                stack_edges.pop();
            }
        }
    }

    stack_nodes.pop();
    visiting.remove(node);
    visited.insert(node.clone());
}

fn compute_depth(
    node: &MacroKnobId,
    adjacency: &BTreeMap<MacroKnobId, Vec<MacroKnobId>>,
    active: &mut BTreeSet<MacroKnobId>,
    memo: &mut BTreeMap<MacroKnobId, usize>,
) -> Result<usize, MacroMapError> {
    if let Some(cached) = memo.get(node) {
        return Ok(*cached);
    }
    if active.contains(node) {
        return Err(MacroMapError::CircularDependency {
            cycle_path: vec![node.clone()],
            binding_ids: Vec::new(),
        });
    }
    active.insert(node.clone());
    let mut best = 0usize;
    if let Some(neighbors) = adjacency.get(node) {
        for next in neighbors {
            let child_depth = compute_depth(next, adjacency, active, memo)?;
            if child_depth + 1 > best {
                best = child_depth + 1;
            }
        }
    }
    active.remove(node);
    memo.insert(node.clone(), best);
    Ok(best)
}

pub fn build_filter_cutoff_macro_preset() -> Result<MacroKnobRangeMapEngine, MacroMapError> {
    let mut engine = MacroKnobRangeMapEngine::new();
    let m1 = MacroKnobId::new("macro_tone")?;
    engine.register_macro(MacroKnobSpec::new(
        m1.clone(),
        "音色亮度",
        MacroPolarity::Unipolar,
        0.5,
    )?)?;
    let t_cutoff = TargetParamId::new("filter_cutoff")?;
    engine.register_target(TargetParamSpec::new(
        t_cutoff.clone(),
        "滤波截止频率",
        ParameterUnit::Hertz,
        40.0,
        18000.0,
        0.5,
    )?)?;
    let t_res = TargetParamId::new("filter_resonance")?;
    engine.register_target(TargetParamSpec::new(
        t_res.clone(),
        "滤波共振",
        ParameterUnit::Percent,
        0.0,
        100.0,
        0.2,
    )?)?;
    let b1 = MacroBinding::new(
        MappingBindingId::new("bind_tone_cutoff")?,
        m1.clone(),
        t_cutoff,
        RangeInterval::new(0.1, 0.98)?,
        CurveSpec::exponential(3.2)?,
        DeadzoneSpec::disabled(),
    )?;
    let b2 = MacroBinding::new(
        MappingBindingId::new("bind_tone_res")?,
        m1,
        t_res,
        RangeInterval::new(0.75, 0.15)?,
        CurveSpec::logarithmic(2.5)?,
        DeadzoneSpec::center_symmetric(0.5, 0.03)?,
    )?;
    engine.bind_macro_to_target(b1)?;
    engine.bind_macro_to_target(b2)?;
    Ok(engine)
}

pub fn build_tilt_eq_macro_preset() -> Result<MacroKnobRangeMapEngine, MacroMapError> {
    let mut engine = MacroKnobRangeMapEngine::new();
    let m1 = MacroKnobId::new("macro_tilt")?;
    engine.register_macro(MacroKnobSpec::new(
        m1.clone(),
        "双极倾斜均衡",
        MacroPolarity::Bipolar,
        0.0,
    )?)?;
    let t_low = TargetParamId::new("eq_low_shelf")?;
    engine.register_target(TargetParamSpec::new(
        t_low.clone(),
        "低频搁架增益",
        ParameterUnit::Decibels,
        -12.0,
        12.0,
        0.5,
    )?)?;
    let t_high = TargetParamId::new("eq_high_shelf")?;
    engine.register_target(TargetParamSpec::new(
        t_high.clone(),
        "高频搁架增益",
        ParameterUnit::Decibels,
        -12.0,
        12.0,
        0.5,
    )?)?;
    let b_low = MacroBinding::new(
        MappingBindingId::new("bind_tilt_low")?,
        m1.clone(),
        t_low,
        RangeInterval::inverted_full(),
        CurveSpec::s_curve(6.0, 0.0)?,
        DeadzoneSpec::hysteresis_center(0.5, 0.04, 0.015)?,
    )?;
    let b_high = MacroBinding::new(
        MappingBindingId::new("bind_tilt_high")?,
        m1,
        t_high,
        RangeInterval::full(),
        CurveSpec::s_curve(6.0, 0.0)?,
        DeadzoneSpec::hysteresis_center(0.5, 0.04, 0.015)?,
    )?;
    engine.bind_macro_to_target(b_low)?;
    engine.bind_macro_to_target(b_high)?;
    Ok(engine)
}

pub fn build_stereo_width_macro_preset() -> Result<MacroKnobRangeMapEngine, MacroMapError> {
    let mut engine = MacroKnobRangeMapEngine::new();
    let m1 = MacroKnobId::new("macro_space")?;
    engine.register_macro(MacroKnobSpec::new(
        m1.clone(),
        "声场宽度与混响",
        MacroPolarity::Bipolar,
        0.0,
    )?)?;
    let t_width = TargetParamId::new("stereo_width")?;
    engine.register_target(TargetParamSpec::new(
        t_width.clone(),
        "立体声宽度",
        ParameterUnit::Percent,
        0.0,
        200.0,
        0.5,
    )?)?;
    let t_wet = TargetParamId::new("reverb_wet")?;
    engine.register_target(TargetParamSpec::new(
        t_wet.clone(),
        "混响湿声比例",
        ParameterUnit::Percent,
        0.0,
        100.0,
        0.25,
    )?)?;
    let b_width = MacroBinding::new(
        MappingBindingId::new("bind_space_width")?,
        m1.clone(),
        t_width,
        RangeInterval::full(),
        CurveSpec::hermite_blend(0.5)?,
        DeadzoneSpec::center_symmetric(0.5, 0.05)?,
    )?;
    let b_wet = MacroBinding::new(
        MappingBindingId::new("bind_space_wet")?,
        m1,
        t_wet,
        RangeInterval::new(0.0, 0.8)?,
        CurveSpec::power(1.8)?,
        DeadzoneSpec::center_symmetric(0.5, 0.02)?,
    )?;
    engine.bind_macro_to_target(b_width)?;
    engine.bind_macro_to_target(b_wet)?;
    Ok(engine)
}

#[cfg(test)]
mod tests;
