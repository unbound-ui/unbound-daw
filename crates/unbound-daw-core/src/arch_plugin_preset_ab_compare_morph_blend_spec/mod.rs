use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbMorphError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateParamId {
        param_id: String,
    },
    UnknownParamId {
        param_id: String,
    },
    InvalidParamRange {
        param_id: String,
        min_text: String,
        max_text: String,
    },
    InvalidParamValue {
        param_id: String,
        detail: String,
    },
    InvalidDiscreteSteps {
        param_id: String,
        steps: u32,
    },
    InvalidEnumVariants {
        param_id: String,
        detail: String,
    },
    NonFiniteNumber {
        field: String,
    },
    InvalidMorphFactor {
        factor_text: String,
    },
    InvalidTolerance {
        tolerance_text: String,
    },
    ParamLocked {
        param_id: String,
    },
    TypeMismatch {
        param_id: String,
        expected: &'static str,
        actual: &'static str,
    },
    SlotPluginMismatch {
        expected: String,
        actual: String,
    },
    UndoHistoryEmpty,
    InvalidConfig {
        detail: String,
    },
}

impl Display for AbMorphError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段“{field}”不能为空")
            }
            Self::DuplicateParamId { param_id } => {
                write!(f, "存在重复的参数标识“{param_id}”")
            }
            Self::UnknownParamId { param_id } => {
                write!(f, "未找到参数标识“{param_id}”的定义")
            }
            Self::InvalidParamRange {
                param_id,
                min_text,
                max_text,
            } => {
                write!(
                    f,
                    "参数“{param_id}”取值范围无效：最小值 {min_text} 必须小于最大值 {max_text}"
                )
            }
            Self::InvalidParamValue { param_id, detail } => {
                write!(f, "参数“{param_id}”取值无效：{detail}")
            }
            Self::InvalidDiscreteSteps { param_id, steps } => {
                write!(f, "阶梯参数“{param_id}”步数无效：{steps}，至少需要 2 步")
            }
            Self::InvalidEnumVariants { param_id, detail } => {
                write!(f, "枚举参数“{param_id}”候选列表无效：{detail}")
            }
            Self::NonFiniteNumber { field } => {
                write!(f, "字段“{field}”包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidMorphFactor { factor_text } => {
                write!(
                    f,
                    "插值混合系数无效：{factor_text}，必须位于 0.0 到 1.0 之间"
                )
            }
            Self::InvalidTolerance { tolerance_text } => {
                write!(f, "差异阈值无效：{tolerance_text}，必须为非负有限数值")
            }
            Self::ParamLocked { param_id } => {
                write!(f, "参数“{param_id}”已锁定，拒绝修改")
            }
            Self::TypeMismatch {
                param_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "参数“{param_id}”类型不匹配：期望 {expected}，实际为 {actual}"
                )
            }
            Self::SlotPluginMismatch { expected, actual } => {
                write!(
                    f,
                    "预置快照插件标识不匹配：会话为“{expected}”，快照为“{actual}”"
                )
            }
            Self::UndoHistoryEmpty => write!(f, "撤销历史为空，无法继续回退"),
            Self::InvalidConfig { detail } => write!(f, "配置无效：{detail}"),
        }
    }
}

impl Error for AbMorphError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompareSlot {
    SlotA,
    SlotB,
}

impl CompareSlot {
    pub fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SlotA => "槽位A",
            Self::SlotB => "槽位B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphCurve {
    Linear,
    Logarithmic,
    EqualPower,
    Exponential { exponent: f64 },
    SmoothStep,
}

impl MorphCurve {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic => "对数",
            Self::EqualPower => "等功率",
            Self::Exponential { .. } => "指数",
            Self::SmoothStep => "平滑阶跃",
        }
    }

    pub fn validate(self, field: &str) -> Result<(), AbMorphError> {
        if let Self::Exponential { exponent } = self {
            if !exponent.is_finite() {
                return Err(AbMorphError::NonFiniteNumber {
                    field: field.to_owned(),
                });
            }
            if exponent <= 0.0 || exponent > 16.0 {
                return Err(AbMorphError::InvalidConfig {
                    detail: format!("指数曲线幂次 {exponent:.4} 必须位于 (0.0, 16.0]"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscreteSwitchMode {
    SnapAtHalf,
    PreferSlotA,
    PreferSlotB,
    StepQuantized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockBehavior {
    PreserveActive,
    PreserveSlotA,
    PreserveSlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffSeverity {
    Identical,
    Subtle,
    Moderate,
    Significant,
    Structural,
}

impl DiffSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Identical => "一致",
            Self::Subtle => "细微差异",
            Self::Moderate => "中等差异",
            Self::Significant => "显著差异",
            Self::Structural => "离散变更",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffHighlightLevel {
    None,
    Low,
    Medium,
    High,
    DiscreteChanged,
}

impl DiffHighlightLevel {
    pub fn from_severity(severity: DiffSeverity) -> Self {
        match severity {
            DiffSeverity::Identical => Self::None,
            DiffSeverity::Subtle => Self::Low,
            DiffSeverity::Moderate => Self::Medium,
            DiffSeverity::Significant => Self::High,
            DiffSeverity::Structural => Self::DiscreteChanged,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamKind {
    Continuous {
        min: f64,
        max: f64,
        default_value: f64,
        curve: MorphCurve,
        unit: String,
        epsilon: f64,
    },
    Stepped {
        min: f64,
        max: f64,
        default_value: f64,
        step_count: u32,
        unit: String,
    },
    EnumChoice {
        variants: Vec<String>,
        default_index: usize,
    },
}

impl ParamKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Continuous { .. } => "连续参数",
            Self::Stepped { .. } => "阶梯参数",
            Self::EnumChoice { .. } => "枚举参数",
        }
    }

    pub fn default_param_value(&self) -> ParamValue {
        match self {
            Self::Continuous { default_value, .. } => ParamValue::Continuous(*default_value),
            Self::Stepped {
                min,
                max,
                default_value,
                step_count,
                ..
            } => {
                let span = max - min;
                if span <= 0.0 || *step_count <= 1 {
                    return ParamValue::Stepped(0);
                }
                let ratio = ((default_value - min) / span).clamp(0.0, 1.0);
                let step = (ratio * f64::from(*step_count - 1)).round() as u32;
                ParamValue::Stepped(step.min(*step_count - 1))
            }
            Self::EnumChoice { default_index, .. } => ParamValue::EnumIndex(*default_index),
        }
    }

    pub fn validate(&self, param_id: &str) -> Result<(), AbMorphError> {
        match self {
            Self::Continuous {
                min,
                max,
                default_value,
                curve,
                epsilon,
                ..
            } => {
                ensure_finite(*min, "min")?;
                ensure_finite(*max, "max")?;
                ensure_finite(*default_value, "default_value")?;
                ensure_finite(*epsilon, "epsilon")?;
                if *min >= *max {
                    return Err(AbMorphError::InvalidParamRange {
                        param_id: param_id.to_owned(),
                        min_text: format!("{min:.6}"),
                        max_text: format!("{max:.6}"),
                    });
                }
                if *epsilon < 0.0 {
                    return Err(AbMorphError::InvalidTolerance {
                        tolerance_text: format!("{epsilon:.6}"),
                    });
                }
                if *default_value < *min || *default_value > *max {
                    return Err(AbMorphError::InvalidParamValue {
                        param_id: param_id.to_owned(),
                        detail: format!("默认值 {default_value:.6} 超出范围 [{min:.6}, {max:.6}]"),
                    });
                }
                curve.validate("curve")?;
                Ok(())
            }
            Self::Stepped {
                min,
                max,
                default_value,
                step_count,
                ..
            } => {
                ensure_finite(*min, "min")?;
                ensure_finite(*max, "max")?;
                ensure_finite(*default_value, "default_value")?;
                if *step_count < 2 {
                    return Err(AbMorphError::InvalidDiscreteSteps {
                        param_id: param_id.to_owned(),
                        steps: *step_count,
                    });
                }
                if *min >= *max {
                    return Err(AbMorphError::InvalidParamRange {
                        param_id: param_id.to_owned(),
                        min_text: format!("{min:.6}"),
                        max_text: format!("{max:.6}"),
                    });
                }
                if *default_value < *min || *default_value > *max {
                    return Err(AbMorphError::InvalidParamValue {
                        param_id: param_id.to_owned(),
                        detail: format!("默认值 {default_value:.6} 超出范围 [{min:.6}, {max:.6}]"),
                    });
                }
                Ok(())
            }
            Self::EnumChoice {
                variants,
                default_index,
            } => {
                if variants.len() < 2 {
                    return Err(AbMorphError::InvalidEnumVariants {
                        param_id: param_id.to_owned(),
                        detail: "至少需要 2 个枚举候选项".to_owned(),
                    });
                }
                let mut seen = BTreeSet::new();
                for item in variants {
                    let trimmed = item.trim();
                    if trimmed.is_empty() {
                        return Err(AbMorphError::InvalidEnumVariants {
                            param_id: param_id.to_owned(),
                            detail: "枚举候选项不能为空".to_owned(),
                        });
                    }
                    if !seen.insert(trimmed.to_owned()) {
                        return Err(AbMorphError::InvalidEnumVariants {
                            param_id: param_id.to_owned(),
                            detail: format!("存在重复枚举候选项“{trimmed}”"),
                        });
                    }
                }
                if *default_index >= variants.len() {
                    return Err(AbMorphError::InvalidEnumVariants {
                        param_id: param_id.to_owned(),
                        detail: format!(
                            "默认索引 {default_index} 超出候选项数量 {}",
                            variants.len()
                        ),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn validate_value(&self, param_id: &str, value: &ParamValue) -> Result<(), AbMorphError> {
        match (self, value) {
            (Self::Continuous { min, max, .. }, ParamValue::Continuous(v)) => {
                ensure_finite(*v, param_id)?;
                if *v < *min || *v > *max {
                    return Err(AbMorphError::InvalidParamValue {
                        param_id: param_id.to_owned(),
                        detail: format!("值 {v:.6} 超出范围 [{min:.6}, {max:.6}]"),
                    });
                }
                Ok(())
            }
            (Self::Stepped { step_count, .. }, ParamValue::Stepped(step)) => {
                if *step >= *step_count {
                    return Err(AbMorphError::InvalidParamValue {
                        param_id: param_id.to_owned(),
                        detail: format!("阶梯索引 {step} 超出最大步数 {}", step_count - 1),
                    });
                }
                Ok(())
            }
            (Self::EnumChoice { variants, .. }, ParamValue::EnumIndex(idx)) => {
                if *idx >= variants.len() {
                    return Err(AbMorphError::InvalidParamValue {
                        param_id: param_id.to_owned(),
                        detail: format!("枚举索引 {idx} 超出候选项数量 {}", variants.len()),
                    });
                }
                Ok(())
            }
            (spec, actual) => Err(AbMorphError::TypeMismatch {
                param_id: param_id.to_owned(),
                expected: spec.type_name(),
                actual: actual.type_name(),
            }),
        }
    }

    pub fn normalize_value(&self, param_id: &str, value: &ParamValue) -> Result<f64, AbMorphError> {
        self.validate_value(param_id, value)?;
        match (self, value) {
            (Self::Continuous { min, max, .. }, ParamValue::Continuous(v)) => {
                Ok(((*v - *min) / (*max - *min)).clamp(0.0, 1.0))
            }
            (Self::Stepped { step_count, .. }, ParamValue::Stepped(step)) => {
                Ok((f64::from(*step) / f64::from(*step_count - 1)).clamp(0.0, 1.0))
            }
            (Self::EnumChoice { variants, .. }, ParamValue::EnumIndex(idx)) => {
                Ok((*idx as f64 / (variants.len() - 1) as f64).clamp(0.0, 1.0))
            }
            (spec, actual) => Err(AbMorphError::TypeMismatch {
                param_id: param_id.to_owned(),
                expected: spec.type_name(),
                actual: actual.type_name(),
            }),
        }
    }

    pub fn stepped_numeric_value(&self, step: u32) -> Option<f64> {
        if let Self::Stepped {
            min,
            max,
            step_count,
            ..
        } = self
        {
            if *step_count < 2 {
                return None;
            }
            let clamped = step.min(*step_count - 1);
            let ratio = f64::from(clamped) / f64::from(*step_count - 1);
            return Some(*min + (*max - *min) * ratio);
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub id: String,
    pub label: String,
    pub group: String,
    pub kind: ParamKind,
    pub automatable: bool,
    pub morphable: bool,
    pub priority: u32,
}

impl ParamSpec {
    pub fn validate(&self) -> Result<(), AbMorphError> {
        ensure_non_empty(&self.id, "id")?;
        ensure_non_empty(&self.label, "label")?;
        ensure_non_empty(&self.group, "group")?;
        self.kind.validate(&self.id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Continuous(f64),
    Stepped(u32),
    EnumIndex(usize),
}

impl ParamValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Continuous(_) => "连续参数",
            Self::Stepped(_) => "阶梯参数",
            Self::EnumIndex(_) => "枚举参数",
        }
    }

    pub fn canonical_tag(&self) -> String {
        match self {
            Self::Continuous(v) => format!("c:{v:.6}"),
            Self::Stepped(s) => format!("s:{s}"),
            Self::EnumIndex(i) => format!("e:{i}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub preset_id: String,
    pub name: String,
    pub plugin_id: String,
    pub values: BTreeMap<String, ParamValue>,
    pub revision: u64,
}

impl PresetSnapshot {
    pub fn new(
        preset_id: impl Into<String>,
        name: impl Into<String>,
        plugin_id: impl Into<String>,
        values: BTreeMap<String, ParamValue>,
    ) -> Result<Self, AbMorphError> {
        let preset_id = preset_id.into();
        let name = name.into();
        let plugin_id = plugin_id.into();
        ensure_non_empty(&preset_id, "preset_id")?;
        ensure_non_empty(&name, "name")?;
        ensure_non_empty(&plugin_id, "plugin_id")?;
        Ok(Self {
            preset_id,
            name,
            plugin_id,
            values,
            revision: 0,
        })
    }

    pub fn canonical_fingerprint(&self) -> String {
        let mut pairs = Vec::with_capacity(self.values.len() + 3);
        pairs.push(format!("plugin={}", self.plugin_id));
        pairs.push(format!("preset={}", self.preset_id));
        pairs.push(format!("rev={}", self.revision));
        for (id, value) in &self.values {
            pairs.push(format!("{id}={}", value.canonical_tag()));
        }
        fnv1a_fingerprint("abpreset-v1", &pairs)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDiffEntry {
    pub param_id: String,
    pub label: String,
    pub group: String,
    pub value_a: ParamValue,
    pub value_b: ParamValue,
    pub normalized_a: f64,
    pub normalized_b: f64,
    pub signed_delta: f64,
    pub abs_delta: f64,
    pub log_ratio_octaves: Option<f64>,
    pub severity: DiffSeverity,
    pub highlight: DiffHighlightLevel,
    pub is_locked: bool,
    pub is_morphable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetDiffReport {
    pub slot_a_name: String,
    pub slot_b_name: String,
    pub total_params: usize,
    pub changed_count: usize,
    pub unchanged_count: usize,
    pub locked_changed_count: usize,
    pub max_abs_delta: f64,
    pub mean_abs_delta: f64,
    pub entries: Vec<ParamDiffEntry>,
    pub groups_with_changes: BTreeSet<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbMorphConfig {
    pub default_discrete_mode: DiscreteSwitchMode,
    pub lock_behavior: LockBehavior,
    pub subtle_threshold: f64,
    pub moderate_threshold: f64,
    pub significant_threshold: f64,
    pub max_undo_depth: usize,
    pub auto_snapshot_on_switch: bool,
    pub log_floor_epsilon: f64,
}

impl Default for AbMorphConfig {
    fn default() -> Self {
        Self {
            default_discrete_mode: DiscreteSwitchMode::SnapAtHalf,
            lock_behavior: LockBehavior::PreserveActive,
            subtle_threshold: 0.005,
            moderate_threshold: 0.10,
            significant_threshold: 0.35,
            max_undo_depth: 64,
            auto_snapshot_on_switch: true,
            log_floor_epsilon: 1.0e-6,
        }
    }
}

impl AbMorphConfig {
    pub fn validate(&self) -> Result<(), AbMorphError> {
        ensure_finite(self.subtle_threshold, "subtle_threshold")?;
        ensure_finite(self.moderate_threshold, "moderate_threshold")?;
        ensure_finite(self.significant_threshold, "significant_threshold")?;
        ensure_finite(self.log_floor_epsilon, "log_floor_epsilon")?;
        if self.subtle_threshold < 0.0
            || self.moderate_threshold < self.subtle_threshold
            || self.significant_threshold < self.moderate_threshold
            || self.significant_threshold > 1.0
        {
            return Err(AbMorphError::InvalidConfig {
                detail: "差异阈值必须满足 0.0 <= subtle <= moderate <= significant <= 1.0"
                    .to_owned(),
            });
        }
        if self.max_undo_depth == 0 {
            return Err(AbMorphError::InvalidConfig {
                detail: "撤销栈最大深度必须大于 0".to_owned(),
            });
        }
        if self.log_floor_epsilon <= 0.0 {
            return Err(AbMorphError::InvalidConfig {
                detail: "对数插值底噪 epsilon 必须大于 0.0".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoRecord {
    pub sequence: u64,
    pub action_label: String,
    pub active_slot: CompareSlot,
    pub slot_a: PresetSnapshot,
    pub slot_b: PresetSnapshot,
    pub morph_factor: f64,
    pub locked_params: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvaluationResult {
    pub morph_factor: f64,
    pub active_slot: CompareSlot,
    pub values: BTreeMap<String, ParamValue>,
    pub interpolated_count: usize,
    pub locked_skipped_count: usize,
    pub non_morphable_skipped_count: usize,
    pub discrete_switched_count: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbCompareSession {
    plugin_id: String,
    specs: BTreeMap<String, ParamSpec>,
    slot_a: PresetSnapshot,
    slot_b: PresetSnapshot,
    active_slot: CompareSlot,
    morph_factor: f64,
    locked_params: BTreeSet<String>,
    config: AbMorphConfig,
    undo_stack: Vec<UndoRecord>,
    next_sequence: u64,
    next_revision: u64,
}

impl AbCompareSession {
    pub fn new(
        plugin_id: impl Into<String>,
        specs_list: Vec<ParamSpec>,
        mut preset_a: PresetSnapshot,
        mut preset_b: PresetSnapshot,
        config: AbMorphConfig,
    ) -> Result<Self, AbMorphError> {
        let plugin_id = plugin_id.into();
        ensure_non_empty(&plugin_id, "plugin_id")?;
        config.validate()?;
        if specs_list.is_empty() {
            return Err(AbMorphError::InvalidConfig {
                detail: "参数规范列表不能为空".to_owned(),
            });
        }

        if preset_a.plugin_id != plugin_id {
            return Err(AbMorphError::SlotPluginMismatch {
                expected: plugin_id,
                actual: preset_a.plugin_id,
            });
        }
        if preset_b.plugin_id != plugin_id {
            return Err(AbMorphError::SlotPluginMismatch {
                expected: plugin_id,
                actual: preset_b.plugin_id,
            });
        }

        let mut specs = BTreeMap::new();
        for spec in specs_list {
            spec.validate()?;
            if specs.contains_key(&spec.id) {
                return Err(AbMorphError::DuplicateParamId { param_id: spec.id });
            }
            specs.insert(spec.id.clone(), spec);
        }

        fill_and_validate_snapshot(&specs, &mut preset_a)?;
        fill_and_validate_snapshot(&specs, &mut preset_b)?;

        Ok(Self {
            plugin_id,
            specs,
            slot_a: preset_a,
            slot_b: preset_b,
            active_slot: CompareSlot::SlotA,
            morph_factor: 0.0,
            locked_params: BTreeSet::new(),
            config,
            undo_stack: Vec::new(),
            next_sequence: 1,
            next_revision: 1,
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn active_slot(&self) -> CompareSlot {
        self.active_slot
    }

    pub fn morph_factor(&self) -> f64 {
        self.morph_factor
    }

    pub fn slot_snapshot(&self, slot: CompareSlot) -> &PresetSnapshot {
        match slot {
            CompareSlot::SlotA => &self.slot_a,
            CompareSlot::SlotB => &self.slot_b,
        }
    }

    pub fn locked_params(&self) -> &BTreeSet<String> {
        &self.locked_params
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn config(&self) -> &AbMorphConfig {
        &self.config
    }

    pub fn set_active_slot(&mut self, slot: CompareSlot) -> CompareSlot {
        if self.active_slot == slot {
            return self.active_slot;
        }
        if self.config.auto_snapshot_on_switch {
            self.push_undo(&format!(
                "切换对比槽位 {} -> {}",
                self.active_slot.label(),
                slot.label()
            ));
        }
        self.active_slot = slot;
        self.morph_factor = match slot {
            CompareSlot::SlotA => 0.0,
            CompareSlot::SlotB => 1.0,
        };
        self.active_slot
    }

    pub fn toggle_active_slot(&mut self) -> CompareSlot {
        let target = self.active_slot.other();
        self.set_active_slot(target)
    }

    pub fn copy_slot(
        &mut self,
        source: CompareSlot,
        target: CompareSlot,
        respect_locks: bool,
    ) -> Result<usize, AbMorphError> {
        if source == target {
            return Ok(0);
        }
        self.push_undo(&format!(
            "拷贝预置 {} -> {}",
            source.label(),
            target.label()
        ));

        let source_values = self.slot_snapshot(source).values.clone();
        let mut copied = 0usize;
        let rev = self.allocate_revision();
        let target_snap = match target {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        };
        for (id, value) in source_values {
            if respect_locks && self.locked_params.contains(&id) {
                continue;
            }
            if target_snap.values.get(&id) != Some(&value) {
                target_snap.values.insert(id, value);
                copied += 1;
            }
        }
        target_snap.revision = rev;
        Ok(copied)
    }

    pub fn swap_slots(&mut self, respect_locks: bool) -> Result<usize, AbMorphError> {
        self.push_undo("交换 A/B 槽位预置");

        let mut swapped = 0usize;
        let keys: Vec<String> = self.specs.keys().cloned().collect();
        for id in keys {
            if respect_locks && self.locked_params.contains(&id) {
                continue;
            }
            let val_a = self.slot_a.values.get(&id).cloned();
            let val_b = self.slot_b.values.get(&id).cloned();
            if val_a != val_b {
                if let Some(vb) = val_b {
                    self.slot_a.values.insert(id.clone(), vb);
                }
                if let Some(va) = val_a {
                    self.slot_b.values.insert(id, va);
                }
                swapped += 1;
            }
        }

        if !respect_locks || self.locked_params.is_empty() {
            std::mem::swap(&mut self.slot_a.preset_id, &mut self.slot_b.preset_id);
            std::mem::swap(&mut self.slot_a.name, &mut self.slot_b.name);
        }

        let rev_a = self.allocate_revision();
        let rev_b = self.allocate_revision();
        self.slot_a.revision = rev_a;
        self.slot_b.revision = rev_b;
        self.morph_factor = (1.0 - self.morph_factor).clamp(0.0, 1.0);
        Ok(swapped)
    }

    pub fn set_param_value(
        &mut self,
        slot: CompareSlot,
        param_id: &str,
        value: ParamValue,
    ) -> Result<(), AbMorphError> {
        let Some(spec) = self.specs.get(param_id) else {
            return Err(AbMorphError::UnknownParamId {
                param_id: param_id.to_owned(),
            });
        };
        if self.locked_params.contains(param_id) {
            return Err(AbMorphError::ParamLocked {
                param_id: param_id.to_owned(),
            });
        }
        spec.kind.validate_value(param_id, &value)?;

        self.push_undo(&format!("修改参数“{param_id}”（{}）", slot.label()));
        let rev = self.allocate_revision();
        let snap = self.slot_snapshot_mut(slot);
        snap.values.insert(param_id.to_owned(), value);
        snap.revision = rev;
        Ok(())
    }

    pub fn lock_param(&mut self, param_id: &str) -> Result<bool, AbMorphError> {
        if !self.specs.contains_key(param_id) {
            return Err(AbMorphError::UnknownParamId {
                param_id: param_id.to_owned(),
            });
        }
        Ok(self.locked_params.insert(param_id.to_owned()))
    }

    pub fn unlock_param(&mut self, param_id: &str) -> Result<bool, AbMorphError> {
        if !self.specs.contains_key(param_id) {
            return Err(AbMorphError::UnknownParamId {
                param_id: param_id.to_owned(),
            });
        }
        Ok(self.locked_params.remove(param_id))
    }

    pub fn lock_group(&mut self, group: &str) -> usize {
        let mut added = 0usize;
        for (id, spec) in &self.specs {
            if spec.group == group && self.locked_params.insert(id.clone()) {
                added += 1;
            }
        }
        added
    }

    pub fn unlock_all(&mut self) -> usize {
        let count = self.locked_params.len();
        self.locked_params.clear();
        count
    }

    pub fn set_morph_factor(&mut self, factor: f64) -> Result<(), AbMorphError> {
        validate_morph_factor(factor)?;
        self.morph_factor = factor;
        Ok(())
    }

    pub fn evaluate_current_morph(&self) -> Result<MorphEvaluationResult, AbMorphError> {
        self.evaluate_morph(self.morph_factor)
    }

    pub fn evaluate_morph(&self, factor: f64) -> Result<MorphEvaluationResult, AbMorphError> {
        validate_morph_factor(factor)?;

        let mut values = BTreeMap::new();
        let mut interpolated_count = 0usize;
        let mut locked_skipped_count = 0usize;
        let mut non_morphable_skipped_count = 0usize;
        let mut discrete_switched_count = 0usize;
        let mut fp_items = Vec::with_capacity(self.specs.len() + 1);
        fp_items.push(format!("factor={factor:.6}"));

        for (id, spec) in &self.specs {
            let val_a = self
                .slot_a
                .values
                .get(id)
                .ok_or_else(|| AbMorphError::UnknownParamId {
                    param_id: id.clone(),
                })?;
            let val_b = self
                .slot_b
                .values
                .get(id)
                .ok_or_else(|| AbMorphError::UnknownParamId {
                    param_id: id.clone(),
                })?;

            if self.locked_params.contains(id) {
                let preserved = self.pick_preserved_value(val_a, val_b);
                fp_items.push(format!("{id}={}(locked)", preserved.canonical_tag()));
                values.insert(id.clone(), preserved);
                locked_skipped_count += 1;
                continue;
            }

            if !spec.morphable {
                let preserved = self.pick_preserved_value(val_a, val_b);
                fp_items.push(format!("{id}={}(fixed)", preserved.canonical_tag()));
                values.insert(id.clone(), preserved);
                non_morphable_skipped_count += 1;
                continue;
            }

            let blended = match (&spec.kind, val_a, val_b) {
                (
                    ParamKind::Continuous {
                        min, max, curve, ..
                    },
                    ParamValue::Continuous(a),
                    ParamValue::Continuous(b),
                ) => {
                    let result = interpolate_continuous(
                        *a,
                        *b,
                        *min,
                        *max,
                        factor,
                        *curve,
                        self.config.log_floor_epsilon,
                    )?;
                    if (a - b).abs() > 0.0 {
                        interpolated_count += 1;
                    }
                    ParamValue::Continuous(result)
                }
                (
                    ParamKind::Stepped { step_count, .. },
                    ParamValue::Stepped(a),
                    ParamValue::Stepped(b),
                ) => {
                    let result = interpolate_stepped(
                        *a,
                        *b,
                        *step_count,
                        factor,
                        self.config.default_discrete_mode,
                    )?;
                    if result != *a {
                        discrete_switched_count += 1;
                    }
                    ParamValue::Stepped(result)
                }
                (
                    ParamKind::EnumChoice { variants, .. },
                    ParamValue::EnumIndex(a),
                    ParamValue::EnumIndex(b),
                ) => {
                    let result = interpolate_enum(
                        *a,
                        *b,
                        variants.len(),
                        factor,
                        self.config.default_discrete_mode,
                    )?;
                    if result != *a {
                        discrete_switched_count += 1;
                    }
                    ParamValue::EnumIndex(result)
                }
                (_, actual_a, _) => {
                    return Err(AbMorphError::TypeMismatch {
                        param_id: id.clone(),
                        expected: spec.kind.type_name(),
                        actual: actual_a.type_name(),
                    });
                }
            };

            fp_items.push(format!("{id}={}", blended.canonical_tag()));
            values.insert(id.clone(), blended);
        }

        let fingerprint = fnv1a_fingerprint("abmorph-v1", &fp_items);

        Ok(MorphEvaluationResult {
            morph_factor: factor,
            active_slot: self.active_slot,
            values,
            interpolated_count,
            locked_skipped_count,
            non_morphable_skipped_count,
            discrete_switched_count,
            fingerprint,
        })
    }

    pub fn commit_morph_to_slot(
        &mut self,
        target: CompareSlot,
        factor: f64,
    ) -> Result<usize, AbMorphError> {
        let evaluated = self.evaluate_morph(factor)?;
        self.push_undo(&format!("固化插值（{factor:.3}）至{}", target.label()));

        let mut updated = 0usize;
        let rev = self.allocate_revision();
        let target_snap = match target {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        };
        for (id, value) in evaluated.values {
            if self.locked_params.contains(&id) {
                continue;
            }
            if target_snap.values.get(&id) != Some(&value) {
                target_snap.values.insert(id, value);
                updated += 1;
            }
        }
        target_snap.revision = rev;
        self.morph_factor = factor;
        Ok(updated)
    }

    pub fn compute_diff(&self) -> PresetDiffReport {
        let mut entries = Vec::with_capacity(self.specs.len());
        let mut changed_count = 0usize;
        let mut unchanged_count = 0usize;
        let mut locked_changed_count = 0usize;
        let mut max_abs_delta = 0.0f64;
        let mut sum_abs_delta = 0.0f64;
        let mut groups_with_changes = BTreeSet::new();
        let mut fp_items = Vec::with_capacity(self.specs.len() + 2);
        fp_items.push(format!("a={}", self.slot_a.preset_id));
        fp_items.push(format!("b={}", self.slot_b.preset_id));

        for (id, spec) in &self.specs {
            let Some(val_a) = self.slot_a.values.get(id) else {
                continue;
            };
            let Some(val_b) = self.slot_b.values.get(id) else {
                continue;
            };
            let norm_a = match spec.kind.normalize_value(id, val_a) {
                Ok(v) => v,
                Err(_) => 0.0,
            };
            let norm_b = match spec.kind.normalize_value(id, val_b) {
                Ok(v) => v,
                Err(_) => 0.0,
            };
            let signed_delta = norm_b - norm_a;
            let abs_delta = signed_delta.abs();
            let is_locked = self.locked_params.contains(id);

            let (severity, log_ratio_octaves) = match (&spec.kind, val_a, val_b) {
                (
                    ParamKind::Continuous { epsilon, curve, .. },
                    ParamValue::Continuous(a),
                    ParamValue::Continuous(b),
                ) => {
                    let raw_diff = (*b - *a).abs();
                    let sev = if raw_diff <= *epsilon || abs_delta <= self.config.subtle_threshold {
                        if raw_diff <= *epsilon {
                            DiffSeverity::Identical
                        } else {
                            DiffSeverity::Subtle
                        }
                    } else if abs_delta <= self.config.moderate_threshold {
                        DiffSeverity::Subtle
                    } else if abs_delta <= self.config.significant_threshold {
                        DiffSeverity::Moderate
                    } else {
                        DiffSeverity::Significant
                    };
                    let octaves = if matches!(curve, MorphCurve::Logarithmic)
                        && *a > self.config.log_floor_epsilon
                        && *b > self.config.log_floor_epsilon
                    {
                        Some((*b / *a).log2())
                    } else {
                        None
                    };
                    (sev, octaves)
                }
                (ParamKind::Stepped { .. }, ParamValue::Stepped(a), ParamValue::Stepped(b)) => {
                    let sev = if a == b {
                        DiffSeverity::Identical
                    } else if abs_delta <= self.config.moderate_threshold {
                        DiffSeverity::Subtle
                    } else if abs_delta <= self.config.significant_threshold {
                        DiffSeverity::Moderate
                    } else {
                        DiffSeverity::Significant
                    };
                    (sev, None)
                }
                (
                    ParamKind::EnumChoice { .. },
                    ParamValue::EnumIndex(a),
                    ParamValue::EnumIndex(b),
                ) => {
                    let sev = if a == b {
                        DiffSeverity::Identical
                    } else {
                        DiffSeverity::Structural
                    };
                    (sev, None)
                }
                _ => (DiffSeverity::Structural, None),
            };

            let highlight = DiffHighlightLevel::from_severity(severity);
            if severity == DiffSeverity::Identical {
                unchanged_count += 1;
            } else {
                changed_count += 1;
                groups_with_changes.insert(spec.group.clone());
                if is_locked {
                    locked_changed_count += 1;
                }
            }
            if abs_delta > max_abs_delta {
                max_abs_delta = abs_delta;
            }
            sum_abs_delta += abs_delta;

            fp_items.push(format!("{id}:{}:{abs_delta:.5}", severity.label()));

            entries.push(ParamDiffEntry {
                param_id: id.clone(),
                label: spec.label.clone(),
                group: spec.group.clone(),
                value_a: val_a.clone(),
                value_b: val_b.clone(),
                normalized_a: norm_a,
                normalized_b: norm_b,
                signed_delta,
                abs_delta,
                log_ratio_octaves,
                severity,
                highlight,
                is_locked,
                is_morphable: spec.morphable,
            });
        }

        let total_params = entries.len();
        let mean_abs_delta = if total_params > 0 {
            sum_abs_delta / total_params as f64
        } else {
            0.0
        };

        PresetDiffReport {
            slot_a_name: self.slot_a.name.clone(),
            slot_b_name: self.slot_b.name.clone(),
            total_params,
            changed_count,
            unchanged_count,
            locked_changed_count,
            max_abs_delta,
            mean_abs_delta,
            entries,
            groups_with_changes,
            fingerprint: fnv1a_fingerprint("abdiff-v1", &fp_items),
        }
    }

    pub fn changed_params_only(&self) -> Vec<ParamDiffEntry> {
        self.compute_diff()
            .entries
            .into_iter()
            .filter(|entry| entry.severity != DiffSeverity::Identical)
            .collect()
    }

    pub fn undo_last(&mut self) -> Result<UndoRecord, AbMorphError> {
        let Some(record) = self.undo_stack.pop() else {
            return Err(AbMorphError::UndoHistoryEmpty);
        };
        self.active_slot = record.active_slot;
        self.slot_a = record.slot_a.clone();
        self.slot_b = record.slot_b.clone();
        self.morph_factor = record.morph_factor;
        self.locked_params = record.locked_params.clone();
        Ok(record)
    }

    pub fn undo_steps(&mut self, steps: usize) -> Result<UndoRecord, AbMorphError> {
        if steps == 0 || steps > self.undo_stack.len() {
            return Err(AbMorphError::UndoHistoryEmpty);
        }
        let mut last = None;
        for _ in 0..steps {
            last = Some(self.undo_last()?);
        }
        last.ok_or(AbMorphError::UndoHistoryEmpty)
    }

    pub fn format_diff_summary_zh(&self) -> String {
        let report = self.compute_diff();
        format!(
            "预置对比【{}】vs【{}】：总参数 {} 项，差异 {} 项（其中锁定 {} 项），一致 {} 项，最大归一化差异 {:.3}，平均差异 {:.3}，涉及分组 {} 个。",
            report.slot_a_name,
            report.slot_b_name,
            report.total_params,
            report.changed_count,
            report.locked_changed_count,
            report.unchanged_count,
            report.max_abs_delta,
            report.mean_abs_delta,
            report.groups_with_changes.len()
        )
    }

    fn slot_snapshot_mut(&mut self, slot: CompareSlot) -> &mut PresetSnapshot {
        match slot {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        }
    }

    fn pick_preserved_value(&self, val_a: &ParamValue, val_b: &ParamValue) -> ParamValue {
        match self.config.lock_behavior {
            LockBehavior::PreserveActive => match self.active_slot {
                CompareSlot::SlotA => val_a.clone(),
                CompareSlot::SlotB => val_b.clone(),
            },
            LockBehavior::PreserveSlotA => val_a.clone(),
            LockBehavior::PreserveSlotB => val_b.clone(),
        }
    }

    fn push_undo(&mut self, action_label: &str) {
        let record = UndoRecord {
            sequence: self.next_sequence,
            action_label: action_label.to_owned(),
            active_slot: self.active_slot,
            slot_a: self.slot_a.clone(),
            slot_b: self.slot_b.clone(),
            morph_factor: self.morph_factor,
            locked_params: self.locked_params.clone(),
        };
        self.next_sequence += 1;
        if self.undo_stack.len() >= self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
    }

    fn allocate_revision(&mut self) -> u64 {
        let rev = self.next_revision;
        self.next_revision += 1;
        rev
    }
}

pub fn interpolate_continuous(
    a: f64,
    b: f64,
    min: f64,
    max: f64,
    factor: f64,
    curve: MorphCurve,
    log_floor_epsilon: f64,
) -> Result<f64, AbMorphError> {
    ensure_finite(a, "a")?;
    ensure_finite(b, "b")?;
    ensure_finite(min, "min")?;
    ensure_finite(max, "max")?;
    ensure_finite(log_floor_epsilon, "log_floor_epsilon")?;
    validate_morph_factor(factor)?;
    curve.validate("curve")?;
    if min >= max {
        return Err(AbMorphError::InvalidParamRange {
            param_id: "continuous".to_owned(),
            min_text: format!("{min:.6}"),
            max_text: format!("{max:.6}"),
        });
    }
    if log_floor_epsilon <= 0.0 {
        return Err(AbMorphError::InvalidConfig {
            detail: "对数插值底噪 epsilon 必须大于 0.0".to_owned(),
        });
    }

    let t = factor.clamp(0.0, 1.0);
    if t == 0.0 {
        return Ok(a.clamp(min, max));
    }
    if t == 1.0 {
        return Ok(b.clamp(min, max));
    }

    let raw = match curve {
        MorphCurve::Linear => a + (b - a) * t,
        MorphCurve::Logarithmic => {
            if a > 0.0 && b > 0.0 {
                let sa = a.max(log_floor_epsilon);
                let sb = b.max(log_floor_epsilon);
                (sa.ln() + (sb.ln() - sa.ln()) * t).exp()
            } else {
                let shift = if min <= 0.0 {
                    log_floor_epsilon - min
                } else {
                    0.0
                };
                let sa = (a + shift).max(log_floor_epsilon);
                let sb = (b + shift).max(log_floor_epsilon);
                (sa.ln() + (sb.ln() - sa.ln()) * t).exp() - shift
            }
        }
        MorphCurve::EqualPower => {
            let angle = t * std::f64::consts::FRAC_PI_2;
            let wa = angle.cos();
            let wb = angle.sin();
            let norm_denom = wa + wb;
            if norm_denom <= 0.0 {
                a
            } else {
                (a * wa + b * wb) / norm_denom
            }
        }
        MorphCurve::Exponential { exponent } => {
            let shaped = t.powf(exponent);
            a + (b - a) * shaped
        }
        MorphCurve::SmoothStep => {
            let shaped = t * t * (3.0 - 2.0 * t);
            a + (b - a) * shaped
        }
    };

    Ok(raw.clamp(min, max))
}

pub fn interpolate_stepped(
    a: u32,
    b: u32,
    step_count: u32,
    factor: f64,
    mode: DiscreteSwitchMode,
) -> Result<u32, AbMorphError> {
    validate_morph_factor(factor)?;
    if step_count < 2 {
        return Err(AbMorphError::InvalidDiscreteSteps {
            param_id: "stepped".to_owned(),
            steps: step_count,
        });
    }
    let ca = a.min(step_count - 1);
    let cb = b.min(step_count - 1);
    let chosen = match mode {
        DiscreteSwitchMode::SnapAtHalf => {
            if factor < 0.5 {
                ca
            } else {
                cb
            }
        }
        DiscreteSwitchMode::PreferSlotA => {
            if factor >= 1.0 {
                cb
            } else {
                ca
            }
        }
        DiscreteSwitchMode::PreferSlotB => {
            if factor <= 0.0 {
                ca
            } else {
                cb
            }
        }
        DiscreteSwitchMode::StepQuantized => {
            let fa = f64::from(ca);
            let fb = f64::from(cb);
            (fa + (fb - fa) * factor).round() as u32
        }
    };
    Ok(chosen.min(step_count - 1))
}

pub fn interpolate_enum(
    a: usize,
    b: usize,
    variant_count: usize,
    factor: f64,
    mode: DiscreteSwitchMode,
) -> Result<usize, AbMorphError> {
    validate_morph_factor(factor)?;
    if variant_count < 2 {
        return Err(AbMorphError::InvalidEnumVariants {
            param_id: "enum".to_owned(),
            detail: "至少需要 2 个枚举候选项".to_owned(),
        });
    }
    let ca = a.min(variant_count - 1);
    let cb = b.min(variant_count - 1);
    let chosen = match mode {
        DiscreteSwitchMode::SnapAtHalf => {
            if factor < 0.5 {
                ca
            } else {
                cb
            }
        }
        DiscreteSwitchMode::PreferSlotA => {
            if factor >= 1.0 {
                cb
            } else {
                ca
            }
        }
        DiscreteSwitchMode::PreferSlotB => {
            if factor <= 0.0 {
                ca
            } else {
                cb
            }
        }
        DiscreteSwitchMode::StepQuantized => {
            let fa = ca as f64;
            let fb = cb as f64;
            (fa + (fb - fa) * factor).round() as usize
        }
    };
    Ok(chosen.min(variant_count - 1))
}

pub fn fnv1a_fingerprint(tag: &str, items: &[String]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x00000100000001b3;
    for byte in tag.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash ^= u64::from(b'|');
    hash = hash.wrapping_mul(prime);
    for item in items {
        for byte in item.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= u64::from(b';');
        hash = hash.wrapping_mul(prime);
    }
    format!("{tag}:{hash:016x}")
}

fn ensure_non_empty(value: &str, field: &'static str) -> Result<(), AbMorphError> {
    if value.trim().is_empty() {
        return Err(AbMorphError::EmptyIdentifier { field });
    }
    Ok(())
}

fn ensure_finite(value: f64, field: &str) -> Result<(), AbMorphError> {
    if !value.is_finite() {
        return Err(AbMorphError::NonFiniteNumber {
            field: field.to_owned(),
        });
    }
    Ok(())
}

fn validate_morph_factor(factor: f64) -> Result<(), AbMorphError> {
    if !factor.is_finite() {
        return Err(AbMorphError::NonFiniteNumber {
            field: "morph_factor".to_owned(),
        });
    }
    if !(0.0..=1.0).contains(&factor) {
        return Err(AbMorphError::InvalidMorphFactor {
            factor_text: format!("{factor:.6}"),
        });
    }
    Ok(())
}

fn fill_and_validate_snapshot(
    specs: &BTreeMap<String, ParamSpec>,
    snapshot: &mut PresetSnapshot,
) -> Result<(), AbMorphError> {
    for param_id in snapshot.values.keys() {
        if !specs.contains_key(param_id) {
            return Err(AbMorphError::UnknownParamId {
                param_id: param_id.clone(),
            });
        }
    }
    for (id, spec) in specs {
        let entry = snapshot
            .values
            .entry(id.clone())
            .or_insert_with(|| spec.kind.default_param_value());
        spec.kind.validate_value(id, entry)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
