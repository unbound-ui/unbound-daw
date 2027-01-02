use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;
const MIN_TENSION: f64 = 0.05;
const MAX_TENSION: f64 = 20.0;
const DEFAULT_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MorphError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidRange {
        param_id: String,
        min: String,
        max: String,
    },
    NonFiniteValue {
        context: String,
    },
    ValueOutOfBounds {
        param_id: String,
        value: String,
    },
    DuplicateParameter {
        param_id: String,
    },
    UnknownParameter {
        param_id: String,
    },
    PluginMismatch {
        slot_a: String,
        slot_b: String,
    },
    SchemaVersionMismatch {
        version_a: u32,
        version_b: u32,
    },
    InvalidMorphPosition {
        value: String,
    },
    InvalidCurveTension {
        value: String,
    },
    InvalidThreshold {
        value: String,
    },
    InvalidWeight {
        value: String,
    },
    InvalidStepCount {
        param_id: String,
        steps: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockSize {
        block_size: usize,
    },
    InvalidSmoothingMs {
        smoothing_ms: String,
    },
    MissingParameterStrict {
        slot: &'static str,
        param_id: String,
    },
    SlotNotLoaded {
        slot: &'static str,
    },
    DuplicateGroup {
        group_id: String,
    },
    UnknownGroup {
        group_id: String,
    },
    HistoryEmpty,
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for MorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段「{field}」不能为空")
            }
            Self::InvalidRange { param_id, min, max } => {
                write!(f, "参数「{param_id}」范围非法：下限 {min}，上限 {max}")
            }
            Self::NonFiniteValue { context } => {
                write!(f, "数值不是有限浮点数：{context}")
            }
            Self::ValueOutOfBounds { param_id, value } => {
                write!(f, "参数「{param_id}」归一化值超出 [0, 1] 区间：{value}")
            }
            Self::DuplicateParameter { param_id } => {
                write!(f, "参数「{param_id}」已存在，无法重复注册")
            }
            Self::UnknownParameter { param_id } => {
                write!(f, "未找到参数「{param_id}」的描述符定义")
            }
            Self::PluginMismatch { slot_a, slot_b } => {
                write!(
                    f,
                    "预设 A 与预设 B 所属插件不一致：槽位 A 为「{slot_a}」，槽位 B 为「{slot_b}」"
                )
            }
            Self::SchemaVersionMismatch {
                version_a,
                version_b,
            } => {
                write!(
                    f,
                    "预设 A 与预设 B 参数结构版本不匹配：版本 {version_a} 与版本 {version_b}"
                )
            }
            Self::InvalidMorphPosition { value } => {
                write!(f, "形变位置超出合法区间 [0, 1]：{value}")
            }
            Self::InvalidCurveTension { value } => {
                write!(f, "指数曲线张力超出合法区间 [0.05, 20.0]：{value}")
            }
            Self::InvalidThreshold { value } => {
                write!(f, "离散切换阈值超出合法区间 [0, 1]：{value}")
            }
            Self::InvalidWeight { value } => {
                write!(f, "形变权重超出合法区间 [0, 1]：{value}")
            }
            Self::InvalidStepCount { param_id, steps } => {
                write!(f, "离散参数「{param_id}」步数必须至少为 2，当前为 {steps}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz，需位于 [8000, 384000]")
            }
            Self::InvalidBlockSize { block_size } => {
                write!(f, "音频块大小非法：{block_size}，需位于 [1, 65536]")
            }
            Self::InvalidSmoothingMs { smoothing_ms } => {
                write!(f, "平滑时间常数非法：{smoothing_ms} ms，需为有限非负数")
            }
            Self::MissingParameterStrict { slot, param_id } => {
                write!(f, "严格模式下预设槽位 {slot} 缺少参数「{param_id}」")
            }
            Self::SlotNotLoaded { slot } => {
                write!(f, "预设槽位 {slot} 尚未加载快照")
            }
            Self::DuplicateGroup { group_id } => {
                write!(f, "形变分组「{group_id}」已存在，无法重复添加")
            }
            Self::UnknownGroup { group_id } => {
                write!(f, "未找到形变分组「{group_id}」")
            }
            Self::HistoryEmpty => {
                write!(f, "形变历史栈为空，无法执行回滚操作")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "形变快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
        }
    }
}

impl Error for MorphError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(String);

impl ParamId {
    pub fn new(raw: &str) -> Result<Self, MorphError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "param_id" });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ParamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(String);

impl PresetId {
    pub fn new(raw: &str) -> Result<Self, MorphError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "preset_id" });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MorphGroupId(String);

impl MorphGroupId {
    pub fn new(raw: &str) -> Result<Self, MorphError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "group_id" });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MorphGroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    ContinuousLinear,
    Logarithmic,
    Decibel,
    Bipolar,
    SteppedDiscrete { steps: u32 },
    BooleanToggle,
    EnumChoice { variants: u32 },
    NonMorphable,
}

impl ParamKind {
    pub fn is_discrete(self) -> bool {
        matches!(
            self,
            Self::SteppedDiscrete { .. } | Self::BooleanToggle | Self::EnumChoice { .. }
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ContinuousLinear => "连续线性",
            Self::Logarithmic => "对数频率/时间",
            Self::Decibel => "分贝增益",
            Self::Bipolar => "双极性参数",
            Self::SteppedDiscrete { .. } => "阶梯离散",
            Self::BooleanToggle => "布尔开关",
            Self::EnumChoice { .. } => "枚举选项",
            Self::NonMorphable => "不可形变",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphCurve {
    Linear,
    EqualPower,
    SmoothStep,
    SmootherStep,
    EaseInCubic,
    EaseOutCubic,
    Exponential { tension: f64 },
    StepMidpoint,
}

impl MorphCurve {
    pub fn validate(self) -> Result<(), MorphError> {
        if let Self::Exponential { tension } = self {
            if !tension.is_finite() || !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
                return Err(MorphError::InvalidCurveTension {
                    value: format!("{tension}"),
                });
            }
        }
        Ok(())
    }

    pub fn evaluate(self, raw_t: f64) -> Result<f64, MorphError> {
        validate_unit("形变进度", raw_t)?;
        self.validate()?;
        let t = raw_t.clamp(0.0, 1.0);
        let mapped = match self {
            Self::Linear => t,
            Self::EqualPower => {
                let s = (t * FRAC_PI_2).sin();
                s * s
            }
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::SmootherStep => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
            Self::EaseInCubic => t * t * t,
            Self::EaseOutCubic => {
                let inv = 1.0 - t;
                1.0 - inv * inv * inv
            }
            Self::Exponential { tension } => {
                let denom = tension.exp() - 1.0;
                if denom.abs() < DEFAULT_EPSILON {
                    t
                } else {
                    ((tension * t).exp() - 1.0) / denom
                }
            }
            Self::StepMidpoint => {
                if t < 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
        };
        Ok(mapped.clamp(0.0, 1.0))
    }

    pub fn equal_power_gains(raw_t: f64) -> Result<(f64, f64), MorphError> {
        validate_unit("等功率交叉进度", raw_t)?;
        let angle = raw_t.clamp(0.0, 1.0) * FRAC_PI_2;
        Ok((angle.cos(), angle.sin()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiscretePolicy {
    SnapAtThreshold { threshold: f64 },
    SnapAtStart,
    SnapAtEnd,
    HoldSource,
    HoldTarget,
    QuantizedSweep,
}

impl Default for DiscretePolicy {
    fn default() -> Self {
        Self::SnapAtThreshold { threshold: 0.5 }
    }
}

impl DiscretePolicy {
    pub fn validate(self) -> Result<(), MorphError> {
        if let Self::SnapAtThreshold { threshold } = self {
            if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
                return Err(MorphError::InvalidThreshold {
                    value: format!("{threshold}"),
                });
            }
        }
        Ok(())
    }

    pub fn resolve(self, a: f64, b: f64, t: f64, steps: u32) -> Result<f64, MorphError> {
        self.validate()?;
        validate_unit("离散形变进度", t)?;
        let out = match self {
            Self::SnapAtThreshold { threshold } => {
                if t < threshold {
                    a
                } else {
                    b
                }
            }
            Self::SnapAtStart => {
                if t > 0.0 {
                    b
                } else {
                    a
                }
            }
            Self::SnapAtEnd => {
                if t >= 1.0 {
                    b
                } else {
                    a
                }
            }
            Self::HoldSource => a,
            Self::HoldTarget => b,
            Self::QuantizedSweep => {
                if steps <= 1 {
                    if t < 0.5 { a } else { b }
                } else {
                    let denom = (steps - 1) as f64;
                    let idx_a = (a * denom).round();
                    let idx_b = (b * denom).round();
                    let interp = idx_a + (idx_b - idx_a) * t;
                    (interp.round() / denom).clamp(0.0, 1.0)
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingParamPolicy {
    FallbackToDefault,
    #[default]
    KeepAvailable,
    IgnoreAndReport,
    StrictReject,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDescriptor {
    pub id: ParamId,
    pub display_name: String,
    pub kind: ParamKind,
    pub min_value: f64,
    pub max_value: f64,
    pub default_normalized: f64,
    pub unit: String,
    pub group_id: Option<MorphGroupId>,
    pub allow_morph: bool,
}

impl ParameterDescriptor {
    pub fn new(
        id: ParamId,
        display_name: &str,
        kind: ParamKind,
        min_value: f64,
        max_value: f64,
        default_normalized: f64,
        unit: &str,
        group_id: Option<MorphGroupId>,
    ) -> Result<Self, MorphError> {
        let trimmed_name = display_name.trim();
        if trimmed_name.is_empty() {
            return Err(MorphError::EmptyIdentifier {
                field: "display_name",
            });
        }
        if !min_value.is_finite() || !max_value.is_finite() || min_value >= max_value {
            return Err(MorphError::InvalidRange {
                param_id: id.as_str().to_string(),
                min: format!("{min_value}"),
                max: format!("{max_value}"),
            });
        }
        validate_param_unit(&id, default_normalized)?;
        match kind {
            ParamKind::SteppedDiscrete { steps } if steps < 2 => {
                return Err(MorphError::InvalidStepCount {
                    param_id: id.as_str().to_string(),
                    steps,
                });
            }
            ParamKind::EnumChoice { variants } if variants < 2 => {
                return Err(MorphError::InvalidStepCount {
                    param_id: id.as_str().to_string(),
                    steps: variants,
                });
            }
            _ => {}
        }
        let allow_morph = !matches!(kind, ParamKind::NonMorphable);
        Ok(Self {
            id,
            display_name: trimmed_name.to_string(),
            kind,
            min_value,
            max_value,
            default_normalized,
            unit: unit.trim().to_string(),
            group_id,
            allow_morph,
        })
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, MorphError> {
        validate_param_unit(&self.id, normalized)?;
        let n = normalized.clamp(0.0, 1.0);
        let value = match self.kind {
            ParamKind::Logarithmic if self.min_value > 0.0 => {
                let ratio = self.max_value / self.min_value;
                self.min_value * ratio.powf(n)
            }
            ParamKind::SteppedDiscrete { steps } => {
                let denom = (steps - 1) as f64;
                let stepped = (n * denom).round() / denom;
                self.min_value + (self.max_value - self.min_value) * stepped
            }
            ParamKind::BooleanToggle => {
                if n >= 0.5 {
                    self.max_value
                } else {
                    self.min_value
                }
            }
            ParamKind::EnumChoice { variants } => {
                let denom = (variants - 1) as f64;
                let stepped = (n * denom).round() / denom;
                self.min_value + (self.max_value - self.min_value) * stepped
            }
            _ => self.min_value + (self.max_value - self.min_value) * n,
        };
        Ok(value)
    }

    pub fn normalize(&self, physical: f64) -> Result<f64, MorphError> {
        if !physical.is_finite() {
            return Err(MorphError::NonFiniteValue {
                context: format!("参数「{}」物理值", self.id),
            });
        }
        let clamped = physical.clamp(self.min_value, self.max_value);
        let norm = match self.kind {
            ParamKind::Logarithmic if self.min_value > 0.0 => {
                (clamped / self.min_value).ln() / (self.max_value / self.min_value).ln()
            }
            _ => (clamped - self.min_value) / (self.max_value - self.min_value),
        };
        Ok(norm.clamp(0.0, 1.0))
    }

    pub fn interpolate_normalized(&self, a: f64, b: f64, mapped_t: f64) -> Result<f64, MorphError> {
        validate_param_unit(&self.id, a)?;
        validate_param_unit(&self.id, b)?;
        validate_unit("映射后进度", mapped_t)?;
        let out = match self.kind {
            ParamKind::Logarithmic if self.min_value > 0.0 => {
                let pa = self.denormalize(a)?;
                let pb = self.denormalize(b)?;
                let blended = pa * (pb / pa).powf(mapped_t);
                self.normalize(blended)?
            }
            _ => a + (b - a) * mapped_t,
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphGroup {
    pub id: MorphGroupId,
    pub label: String,
    pub weight: f64,
    pub offset: f64,
    pub locked: bool,
    pub curve_override: Option<MorphCurve>,
}

impl MorphGroup {
    pub fn new(
        id: MorphGroupId,
        label: &str,
        weight: f64,
        offset: f64,
    ) -> Result<Self, MorphError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "label" });
        }
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(MorphError::InvalidWeight {
                value: format!("{weight}"),
            });
        }
        if !offset.is_finite() || !(-1.0..=1.0).contains(&offset) {
            return Err(MorphError::InvalidMorphPosition {
                value: format!("{offset}"),
            });
        }
        Ok(Self {
            id,
            label: trimmed.to_string(),
            weight,
            offset,
            locked: false,
            curve_override: None,
        })
    }

    pub fn effective_t(&self, base_t: f64) -> f64 {
        (base_t * self.weight + self.offset).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMorphOverride {
    pub locked: bool,
    pub weight: f64,
    pub invert_direction: bool,
    pub curve_override: Option<MorphCurve>,
    pub discrete_override: Option<DiscretePolicy>,
}

impl Default for ParamMorphOverride {
    fn default() -> Self {
        Self {
            locked: false,
            weight: 1.0,
            invert_direction: false,
            curve_override: None,
            discrete_override: None,
        }
    }
}

impl ParamMorphOverride {
    pub fn validate(&self) -> Result<(), MorphError> {
        if !self.weight.is_finite() || !(0.0..=1.0).contains(&self.weight) {
            return Err(MorphError::InvalidWeight {
                value: format!("{}", self.weight),
            });
        }
        if let Some(curve) = self.curve_override {
            curve.validate()?;
        }
        if let Some(policy) = self.discrete_override {
            policy.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub preset_id: PresetId,
    pub name: String,
    pub plugin_id: String,
    pub schema_version: u32,
    pub values: BTreeMap<ParamId, f64>,
    pub pinned_params: BTreeSet<ParamId>,
}

impl PresetSnapshot {
    pub fn new(
        preset_id: PresetId,
        name: &str,
        plugin_id: &str,
        schema_version: u32,
        values: BTreeMap<ParamId, f64>,
    ) -> Result<Self, MorphError> {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "name" });
        }
        let trimmed_plugin = plugin_id.trim();
        if trimmed_plugin.is_empty() {
            return Err(MorphError::EmptyIdentifier { field: "plugin_id" });
        }
        for (id, value) in &values {
            validate_param_unit(id, *value)?;
        }
        Ok(Self {
            preset_id,
            name: trimmed_name.to_string(),
            plugin_id: trimmed_plugin.to_string(),
            schema_version,
            values,
            pinned_params: BTreeSet::new(),
        })
    }

    pub fn checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = hash_str(h, self.preset_id.as_str());
        h = hash_str(h, &self.plugin_id);
        h = hash_u32(h, self.schema_version);
        for (id, value) in &self.values {
            h = hash_str(h, id.as_str());
            h = hash_f64(h, *value);
        }
        for id in &self.pinned_params {
            h = hash_str(h, id.as_str());
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphWarning {
    pub param_id: Option<ParamId>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvaluationResult {
    pub raw_position: f64,
    pub normalized_values: BTreeMap<ParamId, f64>,
    pub physical_values: BTreeMap<ParamId, f64>,
    pub locked_params: BTreeSet<ParamId>,
    pub warnings: Vec<MorphWarning>,
    pub checksum: u64,
}

impl MorphEvaluationResult {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "形变位置 {:.3}，输出参数 {} 个，锁定参数 {} 个，告警 {} 条，校验和 {:#018x}",
            self.raw_position,
            self.normalized_values.len(),
            self.locked_params.len(),
            self.warnings.len(),
            self.checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphParamDiff {
    pub param_id: ParamId,
    pub value_a: Option<f64>,
    pub value_b: Option<f64>,
    pub abs_delta: f64,
    pub is_discrete: bool,
    pub is_locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphSnapshotDiff {
    pub total_params: usize,
    pub changed_params: usize,
    pub only_in_a: Vec<ParamId>,
    pub only_in_b: Vec<ParamId>,
    pub entries: Vec<MorphParamDiff>,
}

impl MorphSnapshotDiff {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "共对比参数 {} 个，存在差异 {} 个，仅 A 含 {} 个，仅 B 含 {} 个",
            self.total_params,
            self.changed_params,
            self.only_in_a.len(),
            self.only_in_b.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvent {
    pub frame_offset: usize,
    pub param_id: ParamId,
    pub normalized_value: f64,
    pub physical_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphBlockPlan {
    pub block_size: usize,
    pub start_position: f64,
    pub end_position: f64,
    pub events: Vec<MorphEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphSmoother {
    current: f64,
    target: f64,
    coeff: f64,
    max_step_per_sample: f64,
}

impl MorphSmoother {
    pub fn new(
        initial: f64,
        sample_rate_hz: u32,
        smoothing_ms: f64,
        max_step_per_sample: f64,
    ) -> Result<Self, MorphError> {
        validate_unit("初始平滑位置", initial)?;
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(MorphError::InvalidSampleRate { sample_rate_hz });
        }
        if !smoothing_ms.is_finite() || smoothing_ms < 0.0 {
            return Err(MorphError::InvalidSmoothingMs {
                smoothing_ms: format!("{smoothing_ms}"),
            });
        }
        if !max_step_per_sample.is_finite() || max_step_per_sample <= 0.0 {
            return Err(MorphError::InvalidSmoothingMs {
                smoothing_ms: format!("{max_step_per_sample}"),
            });
        }
        let coeff = if smoothing_ms <= DEFAULT_EPSILON {
            0.0
        } else {
            let samples = (smoothing_ms * 0.001) * f64::from(sample_rate_hz);
            (-1.0 / samples).exp()
        };
        Ok(Self {
            current: initial.clamp(0.0, 1.0),
            target: initial.clamp(0.0, 1.0),
            coeff,
            max_step_per_sample,
        })
    }

    pub fn set_target(&mut self, target: f64) -> Result<(), MorphError> {
        validate_unit("目标平滑位置", target)?;
        self.target = target.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn step(&mut self) -> f64 {
        let next = if self.coeff <= DEFAULT_EPSILON {
            self.target
        } else {
            self.target + (self.current - self.target) * self.coeff
        };
        let delta =
            (next - self.current).clamp(-self.max_step_per_sample, self.max_step_per_sample);
        self.current = (self.current + delta).clamp(0.0, 1.0);
        if (self.current - self.target).abs() <= DEFAULT_EPSILON {
            self.current = self.target;
        }
        self.current
    }

    pub fn is_settled(&self) -> bool {
        (self.current - self.target).abs() <= DEFAULT_EPSILON
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphCheckpoint {
    pub slot_a: Option<PresetSnapshot>,
    pub slot_b: Option<PresetSnapshot>,
    pub position: f64,
    pub curve: MorphCurve,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphAuditReport {
    pub is_ready: bool,
    pub descriptor_count: usize,
    pub group_count: usize,
    pub override_count: usize,
    pub locked_count: usize,
    pub warnings: Vec<MorphWarning>,
}

impl MorphAuditReport {
    pub fn render_summary_zh(&self) -> String {
        let status = if self.is_ready { "就绪" } else { "未就绪" };
        format!(
            "形变引擎状态：{status}，描述符 {} 个，分组 {} 个，覆盖规则 {} 条，锁定参数 {} 个，告警 {} 条",
            self.descriptor_count,
            self.group_count,
            self.override_count,
            self.locked_count,
            self.warnings.len()
        )
    }
}

#[derive(Debug, Clone)]
pub struct AbMorphEngine {
    descriptors: BTreeMap<ParamId, ParameterDescriptor>,
    groups: BTreeMap<MorphGroupId, MorphGroup>,
    overrides: BTreeMap<ParamId, ParamMorphOverride>,
    slot_a: Option<PresetSnapshot>,
    slot_b: Option<PresetSnapshot>,
    position: f64,
    default_curve: MorphCurve,
    default_discrete_policy: DiscretePolicy,
    missing_policy: MissingParamPolicy,
    enforce_plugin_match: bool,
    enforce_schema_match: bool,
    history: Vec<MorphCheckpoint>,
    max_history: usize,
}

impl Default for AbMorphEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AbMorphEngine {
    pub fn new() -> Self {
        Self {
            descriptors: BTreeMap::new(),
            groups: BTreeMap::new(),
            overrides: BTreeMap::new(),
            slot_a: None,
            slot_b: None,
            position: 0.0,
            default_curve: MorphCurve::Linear,
            default_discrete_policy: DiscretePolicy::default(),
            missing_policy: MissingParamPolicy::default(),
            enforce_plugin_match: true,
            enforce_schema_match: true,
            history: Vec::new(),
            max_history: 32,
        }
    }

    pub fn set_default_curve(&mut self, curve: MorphCurve) -> Result<(), MorphError> {
        curve.validate()?;
        self.default_curve = curve;
        Ok(())
    }

    pub fn set_default_discrete_policy(
        &mut self,
        policy: DiscretePolicy,
    ) -> Result<(), MorphError> {
        policy.validate()?;
        self.default_discrete_policy = policy;
        Ok(())
    }

    pub fn set_missing_policy(&mut self, policy: MissingParamPolicy) {
        self.missing_policy = policy;
    }

    pub fn set_enforce_compatibility(&mut self, plugin_match: bool, schema_match: bool) {
        self.enforce_plugin_match = plugin_match;
        self.enforce_schema_match = schema_match;
    }

    pub fn register_descriptor(
        &mut self,
        descriptor: ParameterDescriptor,
    ) -> Result<(), MorphError> {
        if let Some(group_id) = &descriptor.group_id {
            if !self.groups.contains_key(group_id) {
                return Err(MorphError::UnknownGroup {
                    group_id: group_id.as_str().to_string(),
                });
            }
        }
        if self.descriptors.contains_key(&descriptor.id) {
            return Err(MorphError::DuplicateParameter {
                param_id: descriptor.id.as_str().to_string(),
            });
        }
        self.descriptors.insert(descriptor.id.clone(), descriptor);
        Ok(())
    }

    pub fn add_group(&mut self, group: MorphGroup) -> Result<(), MorphError> {
        if let Some(curve) = group.curve_override {
            curve.validate()?;
        }
        if self.groups.contains_key(&group.id) {
            return Err(MorphError::DuplicateGroup {
                group_id: group.id.as_str().to_string(),
            });
        }
        self.groups.insert(group.id.clone(), group);
        Ok(())
    }

    pub fn set_group_weight(
        &mut self,
        group_id: &MorphGroupId,
        weight: f64,
    ) -> Result<(), MorphError> {
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(MorphError::InvalidWeight {
                value: format!("{weight}"),
            });
        }
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| MorphError::UnknownGroup {
                group_id: group_id.as_str().to_string(),
            })?;
        group.weight = weight;
        Ok(())
    }

    pub fn set_group_locked(
        &mut self,
        group_id: &MorphGroupId,
        locked: bool,
    ) -> Result<(), MorphError> {
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| MorphError::UnknownGroup {
                group_id: group_id.as_str().to_string(),
            })?;
        group.locked = locked;
        Ok(())
    }

    pub fn set_param_override(
        &mut self,
        param_id: &ParamId,
        rule: ParamMorphOverride,
    ) -> Result<(), MorphError> {
        if !self.descriptors.contains_key(param_id) {
            return Err(MorphError::UnknownParameter {
                param_id: param_id.as_str().to_string(),
            });
        }
        rule.validate()?;
        self.overrides.insert(param_id.clone(), rule);
        Ok(())
    }

    pub fn load_slot_a(&mut self, snapshot: PresetSnapshot) -> Result<(), MorphError> {
        if let Some(slot_b) = &self.slot_b {
            self.check_compatibility(&snapshot, slot_b)?;
        }
        self.push_checkpoint();
        self.slot_a = Some(snapshot);
        Ok(())
    }

    pub fn load_slot_b(&mut self, snapshot: PresetSnapshot) -> Result<(), MorphError> {
        if let Some(slot_a) = &self.slot_a {
            self.check_compatibility(slot_a, &snapshot)?;
        }
        self.push_checkpoint();
        self.slot_b = Some(snapshot);
        Ok(())
    }

    pub fn swap_ab(&mut self) -> Result<(), MorphError> {
        if self.slot_a.is_none() && self.slot_b.is_none() {
            return Err(MorphError::SlotNotLoaded { slot: "A/B" });
        }
        self.push_checkpoint();
        core::mem::swap(&mut self.slot_a, &mut self.slot_b);
        self.position = (1.0 - self.position).clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_morph_position(&mut self, position: f64) -> Result<(), MorphError> {
        validate_unit("形变位置", position)?;
        self.position = position.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn slot_a(&self) -> Option<&PresetSnapshot> {
        self.slot_a.as_ref()
    }

    pub fn slot_b(&self) -> Option<&PresetSnapshot> {
        self.slot_b.as_ref()
    }

    pub fn rollback(&mut self) -> Result<MorphCheckpoint, MorphError> {
        let checkpoint = self.history.pop().ok_or(MorphError::HistoryEmpty)?;
        let actual = compute_checkpoint_checksum(
            checkpoint.slot_a.as_ref(),
            checkpoint.slot_b.as_ref(),
            checkpoint.position,
            checkpoint.curve,
        );
        if actual != checkpoint.checksum {
            return Err(MorphError::ChecksumMismatch {
                expected: checkpoint.checksum,
                actual,
            });
        }
        self.slot_a = checkpoint.slot_a.clone();
        self.slot_b = checkpoint.slot_b.clone();
        self.position = checkpoint.position;
        self.default_curve = checkpoint.curve;
        Ok(checkpoint)
    }

    pub fn evaluate(&self) -> Result<MorphEvaluationResult, MorphError> {
        self.evaluate_at(self.position)
    }

    pub fn evaluate_at(&self, raw_position: f64) -> Result<MorphEvaluationResult, MorphError> {
        validate_unit("形变位置", raw_position)?;
        let slot_a = self
            .slot_a
            .as_ref()
            .ok_or(MorphError::SlotNotLoaded { slot: "A" })?;
        let slot_b = self
            .slot_b
            .as_ref()
            .ok_or(MorphError::SlotNotLoaded { slot: "B" })?;
        self.check_compatibility(slot_a, slot_b)?;

        let mut normalized_values = BTreeMap::new();
        let mut physical_values = BTreeMap::new();
        let mut locked_params = BTreeSet::new();
        let mut warnings = Vec::new();

        for (param_id, desc) in &self.descriptors {
            let val_a = slot_a.values.get(param_id).copied();
            let val_b = slot_b.values.get(param_id).copied();
            let rule = self.overrides.get(param_id);
            let group = desc.group_id.as_ref().and_then(|gid| self.groups.get(gid));

            let is_locked = !desc.allow_morph
                || slot_a.pinned_params.contains(param_id)
                || slot_b.pinned_params.contains(param_id)
                || group.is_some_and(|g| g.locked)
                || rule.is_some_and(|r| r.locked);

            if is_locked {
                locked_params.insert(param_id.clone());
            }

            let resolved_pair = match (val_a, val_b) {
                (Some(a), Some(b)) => Some((a, b)),
                (Some(a), None) => match self.missing_policy {
                    MissingParamPolicy::StrictReject => {
                        return Err(MorphError::MissingParameterStrict {
                            slot: "B",
                            param_id: param_id.as_str().to_string(),
                        });
                    }
                    MissingParamPolicy::FallbackToDefault => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 B 缺少参数「{}」，已回退到默认值",
                                desc.display_name
                            ),
                        });
                        Some((a, desc.default_normalized))
                    }
                    MissingParamPolicy::KeepAvailable => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 B 缺少参数「{}」，已保持槽位 A 数值",
                                desc.display_name
                            ),
                        });
                        Some((a, a))
                    }
                    MissingParamPolicy::IgnoreAndReport => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 B 缺少参数「{}」，已跳过该参数输出",
                                desc.display_name
                            ),
                        });
                        None
                    }
                },
                (None, Some(b)) => match self.missing_policy {
                    MissingParamPolicy::StrictReject => {
                        return Err(MorphError::MissingParameterStrict {
                            slot: "A",
                            param_id: param_id.as_str().to_string(),
                        });
                    }
                    MissingParamPolicy::FallbackToDefault => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 A 缺少参数「{}」，已回退到默认值",
                                desc.display_name
                            ),
                        });
                        Some((desc.default_normalized, b))
                    }
                    MissingParamPolicy::KeepAvailable => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 A 缺少参数「{}」，已保持槽位 B 数值",
                                desc.display_name
                            ),
                        });
                        Some((b, b))
                    }
                    MissingParamPolicy::IgnoreAndReport => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 A 缺少参数「{}」，已跳过该参数输出",
                                desc.display_name
                            ),
                        });
                        None
                    }
                },
                (None, None) => match self.missing_policy {
                    MissingParamPolicy::StrictReject => {
                        return Err(MorphError::MissingParameterStrict {
                            slot: "A/B",
                            param_id: param_id.as_str().to_string(),
                        });
                    }
                    MissingParamPolicy::FallbackToDefault => {
                        Some((desc.default_normalized, desc.default_normalized))
                    }
                    MissingParamPolicy::KeepAvailable | MissingParamPolicy::IgnoreAndReport => {
                        warnings.push(MorphWarning {
                            param_id: Some(param_id.clone()),
                            message_zh: format!(
                                "槽位 A 与 B 均缺少参数「{}」，已跳过",
                                desc.display_name
                            ),
                        });
                        None
                    }
                },
            };

            let Some((a, b)) = resolved_pair else {
                continue;
            };

            let blended = if is_locked {
                a
            } else {
                let mut local_t = if let Some(g) = group {
                    g.effective_t(raw_position)
                } else {
                    raw_position
                };
                if let Some(r) = rule {
                    local_t = (local_t * r.weight).clamp(0.0, 1.0);
                    if r.invert_direction {
                        local_t = (1.0 - local_t).clamp(0.0, 1.0);
                    }
                }
                let curve = rule
                    .and_then(|r| r.curve_override)
                    .or_else(|| group.and_then(|g| g.curve_override))
                    .unwrap_or(self.default_curve);
                let mapped_t = curve.evaluate(local_t)?;

                if desc.kind.is_discrete() {
                    let policy = rule
                        .and_then(|r| r.discrete_override)
                        .unwrap_or(self.default_discrete_policy);
                    let steps = match desc.kind {
                        ParamKind::SteppedDiscrete { steps } => steps,
                        ParamKind::EnumChoice { variants } => variants,
                        ParamKind::BooleanToggle => 2,
                        _ => 2,
                    };
                    policy.resolve(a, b, mapped_t, steps)?
                } else {
                    desc.interpolate_normalized(a, b, mapped_t)?
                }
            };

            let physical = desc.denormalize(blended)?;
            normalized_values.insert(param_id.clone(), blended);
            physical_values.insert(param_id.clone(), physical);
        }

        let mut checksum = FNV_OFFSET_BASIS;
        checksum = hash_f64(checksum, raw_position);
        for (id, value) in &normalized_values {
            checksum = hash_str(checksum, id.as_str());
            checksum = hash_f64(checksum, *value);
        }

        Ok(MorphEvaluationResult {
            raw_position,
            normalized_values,
            physical_values,
            locked_params,
            warnings,
            checksum,
        })
    }

    pub fn capture_morphed_as_preset(
        &self,
        preset_id: PresetId,
        name: &str,
    ) -> Result<PresetSnapshot, MorphError> {
        let slot_a = self
            .slot_a
            .as_ref()
            .ok_or(MorphError::SlotNotLoaded { slot: "A" })?;
        let eval = self.evaluate()?;
        let mut snap = PresetSnapshot::new(
            preset_id,
            name,
            &slot_a.plugin_id,
            slot_a.schema_version,
            eval.normalized_values,
        )?;
        snap.pinned_params = eval.locked_params;
        Ok(snap)
    }

    pub fn diff_ab(&self) -> Result<MorphSnapshotDiff, MorphError> {
        let slot_a = self
            .slot_a
            .as_ref()
            .ok_or(MorphError::SlotNotLoaded { slot: "A" })?;
        let slot_b = self
            .slot_b
            .as_ref()
            .ok_or(MorphError::SlotNotLoaded { slot: "B" })?;

        let mut keys = BTreeSet::new();
        for key in slot_a.values.keys() {
            keys.insert(key.clone());
        }
        for key in slot_b.values.keys() {
            keys.insert(key.clone());
        }

        let mut only_in_a = Vec::new();
        let mut only_in_b = Vec::new();
        let mut entries = Vec::new();
        let mut changed_params = 0usize;

        for key in keys {
            let va = slot_a.values.get(&key).copied();
            let vb = slot_b.values.get(&key).copied();
            let abs_delta = match (va, vb) {
                (Some(a), Some(b)) => (b - a).abs(),
                (Some(_), None) => {
                    only_in_a.push(key.clone());
                    1.0
                }
                (None, Some(_)) => {
                    only_in_b.push(key.clone());
                    1.0
                }
                (None, None) => 0.0,
            };
            if abs_delta > DEFAULT_EPSILON {
                changed_params += 1;
            }
            let is_discrete = self
                .descriptors
                .get(&key)
                .is_some_and(|d| d.kind.is_discrete());
            let is_locked = self.descriptors.get(&key).is_some_and(|d| !d.allow_morph)
                || self.overrides.get(&key).is_some_and(|r| r.locked)
                || slot_a.pinned_params.contains(&key)
                || slot_b.pinned_params.contains(&key);
            entries.push(MorphParamDiff {
                param_id: key,
                value_a: va,
                value_b: vb,
                abs_delta,
                is_discrete,
                is_locked,
            });
        }

        Ok(MorphSnapshotDiff {
            total_params: entries.len(),
            changed_params,
            only_in_a,
            only_in_b,
            entries,
        })
    }

    pub fn plan_block_morph(
        &self,
        smoother: &mut MorphSmoother,
        block_size: usize,
        deadband: f64,
    ) -> Result<MorphBlockPlan, MorphError> {
        if block_size == 0 || block_size > 65_536 {
            return Err(MorphError::InvalidBlockSize { block_size });
        }
        if !deadband.is_finite() || deadband < 0.0 {
            return Err(MorphError::InvalidThreshold {
                value: format!("{deadband}"),
            });
        }
        let start_position = smoother.current();
        let mut last_sent: BTreeMap<ParamId, f64> = BTreeMap::new();
        let mut events = Vec::new();

        for frame_offset in 0..block_size {
            let pos = smoother.step();
            let eval = self.evaluate_at(pos)?;
            for (param_id, norm_val) in eval.normalized_values {
                let should_emit = match last_sent.get(&param_id).copied() {
                    None => true,
                    Some(prev) => (norm_val - prev).abs() > deadband,
                };
                if should_emit {
                    let phys_val = eval.physical_values.get(&param_id).copied().unwrap_or(0.0);
                    last_sent.insert(param_id.clone(), norm_val);
                    events.push(MorphEvent {
                        frame_offset,
                        param_id,
                        normalized_value: norm_val,
                        physical_value: phys_val,
                    });
                }
            }
        }

        Ok(MorphBlockPlan {
            block_size,
            start_position,
            end_position: smoother.current(),
            events,
        })
    }

    pub fn audit(&self) -> MorphAuditReport {
        let mut warnings = Vec::new();
        if self.slot_a.is_none() {
            warnings.push(MorphWarning {
                param_id: None,
                message_zh: "预设槽位 A 尚未加载快照".to_string(),
            });
        }
        if self.slot_b.is_none() {
            warnings.push(MorphWarning {
                param_id: None,
                message_zh: "预设槽位 B 尚未加载快照".to_string(),
            });
        }
        let mut locked_count = 0usize;
        for (id, desc) in &self.descriptors {
            if !desc.allow_morph || self.overrides.get(id).is_some_and(|r| r.locked) {
                locked_count += 1;
            }
        }
        MorphAuditReport {
            is_ready: self.slot_a.is_some() && self.slot_b.is_some(),
            descriptor_count: self.descriptors.len(),
            group_count: self.groups.len(),
            override_count: self.overrides.len(),
            locked_count,
            warnings,
        }
    }

    fn check_compatibility(
        &self,
        slot_a: &PresetSnapshot,
        slot_b: &PresetSnapshot,
    ) -> Result<(), MorphError> {
        if self.enforce_plugin_match && slot_a.plugin_id != slot_b.plugin_id {
            return Err(MorphError::PluginMismatch {
                slot_a: slot_a.plugin_id.clone(),
                slot_b: slot_b.plugin_id.clone(),
            });
        }
        if self.enforce_schema_match && slot_a.schema_version != slot_b.schema_version {
            return Err(MorphError::SchemaVersionMismatch {
                version_a: slot_a.schema_version,
                version_b: slot_b.schema_version,
            });
        }
        Ok(())
    }

    fn push_checkpoint(&mut self) {
        let checksum = compute_checkpoint_checksum(
            self.slot_a.as_ref(),
            self.slot_b.as_ref(),
            self.position,
            self.default_curve,
        );
        self.history.push(MorphCheckpoint {
            slot_a: self.slot_a.clone(),
            slot_b: self.slot_b.clone(),
            position: self.position,
            curve: self.default_curve,
            checksum,
        });
        if self.history.len() > self.max_history {
            self.history.remove(0);
        }
    }
}

fn validate_unit(context: &str, value: f64) -> Result<(), MorphError> {
    if !value.is_finite() {
        return Err(MorphError::NonFiniteValue {
            context: context.to_string(),
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MorphError::InvalidMorphPosition {
            value: format!("{value}"),
        });
    }
    Ok(())
}

fn validate_param_unit(param_id: &ParamId, value: f64) -> Result<(), MorphError> {
    if !value.is_finite() {
        return Err(MorphError::NonFiniteValue {
            context: format!("参数「{param_id}」"),
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MorphError::ValueOutOfBounds {
            param_id: param_id.as_str().to_string(),
            value: format!("{value}"),
        });
    }
    Ok(())
}

fn compute_checkpoint_checksum(
    slot_a: Option<&PresetSnapshot>,
    slot_b: Option<&PresetSnapshot>,
    position: f64,
    curve: MorphCurve,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    if let Some(a) = slot_a {
        h = hash_u64(h, a.checksum());
    }
    if let Some(b) = slot_b {
        h = hash_u64(h, b.checksum());
    }
    h = hash_f64(h, position);
    let curve_tag = match curve {
        MorphCurve::Linear => 1u32,
        MorphCurve::EqualPower => 2,
        MorphCurve::SmoothStep => 3,
        MorphCurve::SmootherStep => 4,
        MorphCurve::EaseInCubic => 5,
        MorphCurve::EaseOutCubic => 6,
        MorphCurve::Exponential { .. } => 7,
        MorphCurve::StepMidpoint => 8,
    };
    h = hash_u32(h, curve_tag);
    if let MorphCurve::Exponential { tension } = curve {
        h = hash_f64(h, tension);
    }
    h
}

fn hash_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV_PRIME);
    }
    state
}

fn hash_str(state: u64, value: &str) -> u64 {
    let next = hash_bytes(state, value.as_bytes());
    hash_bytes(next, &[0xff])
}

fn hash_u32(state: u64, value: u32) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

fn hash_u64(state: u64, value: u64) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

fn hash_f64(state: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    hash_u64(state, normalized.to_bits())
}

#[cfg(test)]
mod tests;
