use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MacroSlotKind {
    Continuous,
    Bipolar,
    Stepped,
    Toggle,
    Selector,
}

impl MacroSlotKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Bipolar => "bipolar",
            Self::Stepped => "stepped",
            Self::Toggle => "toggle",
            Self::Selector => "selector",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Continuous => "连续旋钮",
            Self::Bipolar => "双极旋钮",
            Self::Stepped => "步进旋钮",
            Self::Toggle => "开关按钮",
            Self::Selector => "档位选择器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MappingCurve {
    Linear,
    Logarithmic,
    Exponential,
    SCurve,
    StepQuantized,
}

impl MappingCurve {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::SCurve => "s_curve",
            Self::StepQuantized => "step_quantized",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Normal,
    Inverted,
}

impl Polarity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Inverted => "inverted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindConflictPolicy {
    RejectDuplicate,
    AllowFanOut,
    RejectSharedTarget,
    LastWriteWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MacroBindError {
    InvalidTemplateId(String),
    InvalidSlotId(String),
    InvalidLabel(String),
    InvalidRange {
        slot_id: String,
        min: f64,
        max: f64,
        default_value: f64,
    },
    InvalidStepCount {
        slot_id: String,
        steps: u32,
    },
    InvalidCurveParam {
        slot_id: String,
        param: f64,
    },
    DuplicateSlotIndex {
        index: u32,
    },
    DuplicateSlotId {
        slot_id: String,
    },
    SlotCapacityExceeded {
        max_slots: usize,
        actual: usize,
    },
    TotalBindingLimitExceeded {
        max_bindings: usize,
        actual: usize,
    },
    SlotNotFound {
        slot_id: String,
    },
    BindingNotFound {
        binding_id: String,
    },
    DuplicateBindingId {
        binding_id: String,
    },
    InvalidTargetEndpoint {
        reason: String,
    },
    TargetRangeInvalid {
        binding_id: String,
        min: f64,
        max: f64,
    },
    TargetAlreadyBound {
        target_key: String,
        existing_binding_id: String,
    },
    FanOutLimitExceeded {
        slot_id: String,
        limit: usize,
    },
    NormalizedValueOutOfRange {
        slot_id: String,
        value: f64,
    },
    InvalidPolicy(String),
}

impl fmt::Display for MacroBindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTemplateId(id) => {
                write!(f, "工程模板标识无效：{id}")
            }
            Self::InvalidSlotId(id) => {
                write!(f, "宏旋钮槽位标识无效：{id}")
            }
            Self::InvalidLabel(label) => {
                write!(f, "显示名称无效：{label}")
            }
            Self::InvalidRange {
                slot_id,
                min,
                max,
                default_value,
            } => write!(
                f,
                "槽位 {slot_id} 的范围或默认值非法：最小值 {min}，最大值 {max}，默认值 {default_value}"
            ),
            Self::InvalidStepCount { slot_id, steps } => {
                write!(f, "槽位 {slot_id} 的步进档位数非法：{steps}")
            }
            Self::InvalidCurveParam { slot_id, param } => {
                write!(f, "槽位 {slot_id} 的曲线参数非法：{param}")
            }
            Self::DuplicateSlotIndex { index } => {
                write!(f, "宏旋钮槽位序号重复：{index}")
            }
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "宏旋钮槽位标识重复：{slot_id}")
            }
            Self::SlotCapacityExceeded { max_slots, actual } => {
                write!(f, "宏旋钮槽位数量超出上限：允许 {max_slots}，当前 {actual}")
            }
            Self::TotalBindingLimitExceeded {
                max_bindings,
                actual,
            } => write!(
                f,
                "模板宏绑定总数超出上限：允许 {max_bindings}，当前 {actual}"
            ),
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到宏旋钮槽位：{slot_id}")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到宏绑定条目：{binding_id}")
            }
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "宏绑定标识重复：{binding_id}")
            }
            Self::InvalidTargetEndpoint { reason } => {
                write!(f, "目标参数端点无效：{reason}")
            }
            Self::TargetRangeInvalid {
                binding_id,
                min,
                max,
            } => write!(
                f,
                "绑定 {binding_id} 的目标输出范围非法：最小 {min}，最大 {max}"
            ),
            Self::TargetAlreadyBound {
                target_key,
                existing_binding_id,
            } => write!(
                f,
                "目标参数 {target_key} 已被绑定条目 {existing_binding_id} 占用"
            ),
            Self::FanOutLimitExceeded { slot_id, limit } => {
                write!(f, "槽位 {slot_id} 的一对多绑定数量超出上限：{limit}")
            }
            Self::NormalizedValueOutOfRange { slot_id, value } => {
                write!(
                    f,
                    "槽位 {slot_id} 的归一化数值超出 [0.0, 1.0] 范围：{value}"
                )
            }
            Self::InvalidPolicy(reason) => {
                write!(f, "宏绑定策略配置非法：{reason}")
            }
        }
    }
}

impl std::error::Error for MacroBindError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamRef {
    pub track_tag: String,
    pub plugin_tag: String,
    pub param_id: String,
}

impl TargetParamRef {
    pub fn new(
        track_tag: impl Into<String>,
        plugin_tag: impl Into<String>,
        param_id: impl Into<String>,
    ) -> Result<Self, MacroBindError> {
        let track_tag = track_tag.into();
        let plugin_tag = plugin_tag.into();
        let param_id = param_id.into();
        if !is_valid_identifier(&track_tag) {
            return Err(MacroBindError::InvalidTargetEndpoint {
                reason: "轨道标签为空或包含非法字符".to_owned(),
            });
        }
        if !is_valid_identifier(&plugin_tag) {
            return Err(MacroBindError::InvalidTargetEndpoint {
                reason: "插件标签为空或包含非法字符".to_owned(),
            });
        }
        if !is_valid_identifier(&param_id) {
            return Err(MacroBindError::InvalidTargetEndpoint {
                reason: "参数标识为空或包含非法字符".to_owned(),
            });
        }
        Ok(Self {
            track_tag,
            plugin_tag,
            param_id,
        })
    }

    pub fn canonical_key(&self) -> String {
        format!("{}:{}:{}", self.track_tag, self.plugin_tag, self.param_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSlotSpec {
    pub id: String,
    pub index: u32,
    pub label: String,
    pub group: String,
    pub kind: MacroSlotKind,
    pub unit: String,
    pub display_min: f64,
    pub display_max: f64,
    pub default_normalized: f64,
    pub step_count: u32,
    pub curve_exponent: f64,
    pub required_binding: bool,
    pub allow_automation: bool,
    pub allow_midi_learn: bool,
}

impl MacroSlotSpec {
    pub fn validate(&self) -> Result<(), MacroBindError> {
        if !is_valid_identifier(&self.id) {
            return Err(MacroBindError::InvalidSlotId(self.id.clone()));
        }
        if self.label.trim().is_empty() || self.label.chars().count() > 64 {
            return Err(MacroBindError::InvalidLabel(self.label.clone()));
        }
        if !self.display_min.is_finite()
            || !self.display_max.is_finite()
            || self.display_min >= self.display_max
            || !self.default_normalized.is_finite()
            || self.default_normalized < 0.0
            || self.default_normalized > 1.0
        {
            return Err(MacroBindError::InvalidRange {
                slot_id: self.id.clone(),
                min: self.display_min,
                max: self.display_max,
                default_value: self.default_normalized,
            });
        }
        if !self.curve_exponent.is_finite()
            || self.curve_exponent < 0.1
            || self.curve_exponent > 10.0
        {
            return Err(MacroBindError::InvalidCurveParam {
                slot_id: self.id.clone(),
                param: self.curve_exponent,
            });
        }
        match self.kind {
            MacroSlotKind::Stepped | MacroSlotKind::Selector => {
                if self.step_count < 2 || self.step_count > 128 {
                    return Err(MacroBindError::InvalidStepCount {
                        slot_id: self.id.clone(),
                        steps: self.step_count,
                    });
                }
            }
            MacroSlotKind::Toggle => {
                if self.step_count != 2 {
                    return Err(MacroBindError::InvalidStepCount {
                        slot_id: self.id.clone(),
                        steps: self.step_count,
                    });
                }
            }
            MacroSlotKind::Continuous | MacroSlotKind::Bipolar => {}
        }
        Ok(())
    }

    pub fn display_value_for(&self, normalized: f64) -> f64 {
        let clamped = clamp_unit(normalized);
        let quantized = quantize_normalized(clamped, self.kind, self.step_count);
        self.display_min + (self.display_max - self.display_min) * quantized
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBindingSpec {
    pub binding_id: String,
    pub slot_id: String,
    pub target: TargetParamRef,
    pub output_min: f64,
    pub output_max: f64,
    pub curve: MappingCurve,
    pub curve_tension: f64,
    pub polarity: Polarity,
    pub enabled: bool,
}

impl MacroBindingSpec {
    pub fn validate(&self) -> Result<(), MacroBindError> {
        if !is_valid_identifier(&self.binding_id) {
            return Err(MacroBindError::InvalidTargetEndpoint {
                reason: "绑定标识为空或包含非法字符".to_owned(),
            });
        }
        if !is_valid_identifier(&self.slot_id) {
            return Err(MacroBindError::InvalidSlotId(self.slot_id.clone()));
        }
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || (self.output_max - self.output_min).abs() < f64::EPSILON
        {
            return Err(MacroBindError::TargetRangeInvalid {
                binding_id: self.binding_id.clone(),
                min: self.output_min,
                max: self.output_max,
            });
        }
        if !self.curve_tension.is_finite() || self.curve_tension < 0.1 || self.curve_tension > 10.0
        {
            return Err(MacroBindError::InvalidCurveParam {
                slot_id: self.slot_id.clone(),
                param: self.curve_tension,
            });
        }
        Ok(())
    }

    pub fn evaluate(&self, normalized_input: f64, slot: &MacroSlotSpec) -> EvaluatedBinding {
        let clamped = clamp_unit(normalized_input);
        let quantized = quantize_normalized(clamped, slot.kind, slot.step_count);
        let directional = match self.polarity {
            Polarity::Normal => quantized,
            Polarity::Inverted => 1.0 - quantized,
        };
        let shaped = apply_mapping_curve(directional, self.curve, self.curve_tension);
        let output_value = self.output_min + (self.output_max - self.output_min) * shaped;
        EvaluatedBinding {
            binding_id: self.binding_id.clone(),
            slot_id: self.slot_id.clone(),
            target_key: self.target.canonical_key(),
            normalized_input: quantized,
            shaped_input: shaped,
            output_value,
            enabled: self.enabled,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBindPolicy {
    pub max_slots: usize,
    pub max_bindings_per_slot: usize,
    pub max_total_bindings: usize,
    pub allow_shared_target: bool,
    pub require_all_slots_bound: bool,
    pub enforce_contiguous_indices: bool,
    pub default_conflict_policy: BindConflictPolicy,
}

impl MacroBindPolicy {
    pub fn validate(&self) -> Result<(), MacroBindError> {
        if self.max_slots == 0 || self.max_slots > 256 {
            return Err(MacroBindError::InvalidPolicy(
                "最大槽位数必须在 1 到 256 之间".to_owned(),
            ));
        }
        if self.max_bindings_per_slot == 0 || self.max_bindings_per_slot > 64 {
            return Err(MacroBindError::InvalidPolicy(
                "单槽位最大绑定数必须在 1 到 64 之间".to_owned(),
            ));
        }
        if self.max_total_bindings < self.max_slots {
            return Err(MacroBindError::InvalidPolicy(
                "总绑定上限不能小于最大槽位数".to_owned(),
            ));
        }
        Ok(())
    }
}

pub fn standard_template_policy() -> MacroBindPolicy {
    MacroBindPolicy {
        max_slots: 16,
        max_bindings_per_slot: 8,
        max_total_bindings: 128,
        allow_shared_target: false,
        require_all_slots_bound: false,
        enforce_contiguous_indices: false,
        default_conflict_policy: BindConflictPolicy::RejectSharedTarget,
    }
}

pub fn strict_mastering_policy() -> MacroBindPolicy {
    MacroBindPolicy {
        max_slots: 8,
        max_bindings_per_slot: 4,
        max_total_bindings: 32,
        allow_shared_target: false,
        require_all_slots_bound: true,
        enforce_contiguous_indices: true,
        default_conflict_policy: BindConflictPolicy::RejectSharedTarget,
    }
}

pub fn live_performance_policy() -> MacroBindPolicy {
    MacroBindPolicy {
        max_slots: 32,
        max_bindings_per_slot: 16,
        max_total_bindings: 256,
        allow_shared_target: true,
        require_all_slots_bound: false,
        enforce_contiguous_indices: false,
        default_conflict_policy: BindConflictPolicy::AllowFanOut,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedBinding {
    pub binding_id: String,
    pub slot_id: String,
    pub target_key: String,
    pub normalized_input: f64,
    pub shaped_input: f64,
    pub output_value: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: ValidationSeverity,
    pub code: String,
    pub subject_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroAuditReport {
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub bound_slot_count: usize,
    pub unbound_slot_count: usize,
    pub shared_target_count: usize,
    pub findings: Vec<AuditFinding>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDiff {
    pub added_slots: Vec<String>,
    pub removed_slots: Vec<String>,
    pub modified_slots: Vec<String>,
    pub added_bindings: Vec<String>,
    pub removed_bindings: Vec<String>,
    pub modified_bindings: Vec<String>,
    pub changed_values: Vec<String>,
}

impl ManifestDiff {
    pub fn is_empty(&self) -> bool {
        self.added_slots.is_empty()
            && self.removed_slots.is_empty()
            && self.modified_slots.is_empty()
            && self.added_bindings.is_empty()
            && self.removed_bindings.is_empty()
            && self.modified_bindings.is_empty()
            && self.changed_values.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateMacroManifest {
    pub template_id: String,
    pub template_name: String,
    pub schema_version: u32,
    slots: BTreeMap<String, MacroSlotSpec>,
    bindings: BTreeMap<String, MacroBindingSpec>,
    slot_values: BTreeMap<String, f64>,
}

impl TemplateMacroManifest {
    pub fn new(
        template_id: impl Into<String>,
        template_name: impl Into<String>,
        schema_version: u32,
    ) -> Result<Self, MacroBindError> {
        let template_id = template_id.into();
        let template_name = template_name.into();
        if !is_valid_identifier(&template_id) {
            return Err(MacroBindError::InvalidTemplateId(template_id));
        }
        if template_name.trim().is_empty() || template_name.chars().count() > 96 {
            return Err(MacroBindError::InvalidLabel(template_name));
        }
        if schema_version == 0 {
            return Err(MacroBindError::InvalidPolicy(
                "架构版本号必须大于 0".to_owned(),
            ));
        }
        Ok(Self {
            template_id,
            template_name,
            schema_version,
            slots: BTreeMap::new(),
            bindings: BTreeMap::new(),
            slot_values: BTreeMap::new(),
        })
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn get_slot(&self, slot_id: &str) -> Option<&MacroSlotSpec> {
        self.slots.get(slot_id)
    }

    pub fn get_binding(&self, binding_id: &str) -> Option<&MacroBindingSpec> {
        self.bindings.get(binding_id)
    }

    pub fn slot_normalized(&self, slot_id: &str) -> Option<f64> {
        self.slot_values.get(slot_id).copied()
    }

    pub fn register_slot(
        &mut self,
        slot: MacroSlotSpec,
        policy: &MacroBindPolicy,
    ) -> Result<(), MacroBindError> {
        policy.validate()?;
        slot.validate()?;
        if self.slots.contains_key(&slot.id) {
            return Err(MacroBindError::DuplicateSlotId {
                slot_id: slot.id.clone(),
            });
        }
        if self.slots.len() >= policy.max_slots {
            return Err(MacroBindError::SlotCapacityExceeded {
                max_slots: policy.max_slots,
                actual: self.slots.len() + 1,
            });
        }
        if self.slots.values().any(|s| s.index == slot.index) {
            return Err(MacroBindError::DuplicateSlotIndex { index: slot.index });
        }
        let default_val = quantize_normalized(slot.default_normalized, slot.kind, slot.step_count);
        let id = slot.id.clone();
        self.slots.insert(id.clone(), slot);
        self.slot_values.insert(id, default_val);
        Ok(())
    }

    pub fn remove_slot(&mut self, slot_id: &str) -> Result<Vec<String>, MacroBindError> {
        if self.slots.remove(slot_id).is_none() {
            return Err(MacroBindError::SlotNotFound {
                slot_id: slot_id.to_owned(),
            });
        }
        self.slot_values.remove(slot_id);
        let removed_ids: Vec<String> = self
            .bindings
            .values()
            .filter(|b| b.slot_id == slot_id)
            .map(|b| b.binding_id.clone())
            .collect();
        for bid in &removed_ids {
            self.bindings.remove(bid);
        }
        Ok(removed_ids)
    }

    pub fn bind_target(
        &mut self,
        binding: MacroBindingSpec,
        policy: &MacroBindPolicy,
    ) -> Result<(), MacroBindError> {
        policy.validate()?;
        binding.validate()?;
        if !self.slots.contains_key(&binding.slot_id) {
            return Err(MacroBindError::SlotNotFound {
                slot_id: binding.slot_id.clone(),
            });
        }
        if self.bindings.contains_key(&binding.binding_id) {
            if policy.default_conflict_policy == BindConflictPolicy::LastWriteWins {
                self.bindings.remove(&binding.binding_id);
            } else {
                return Err(MacroBindError::DuplicateBindingId {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
        if self.bindings.len() >= policy.max_total_bindings {
            return Err(MacroBindError::TotalBindingLimitExceeded {
                max_bindings: policy.max_total_bindings,
                actual: self.bindings.len() + 1,
            });
        }
        let fan_out = self
            .bindings
            .values()
            .filter(|b| b.slot_id == binding.slot_id)
            .count();
        if fan_out >= policy.max_bindings_per_slot {
            return Err(MacroBindError::FanOutLimitExceeded {
                slot_id: binding.slot_id.clone(),
                limit: policy.max_bindings_per_slot,
            });
        }
        let target_key = binding.target.canonical_key();
        if !policy.allow_shared_target {
            if let Some(existing) = self
                .bindings
                .values()
                .find(|b| b.target.canonical_key() == target_key)
            {
                return Err(MacroBindError::TargetAlreadyBound {
                    target_key,
                    existing_binding_id: existing.binding_id.clone(),
                });
            }
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        Ok(())
    }

    pub fn unbind_target(&mut self, binding_id: &str) -> Result<MacroBindingSpec, MacroBindError> {
        match self.bindings.remove(binding_id) {
            Some(removed) => Ok(removed),
            None => Err(MacroBindError::BindingNotFound {
                binding_id: binding_id.to_owned(),
            }),
        }
    }

    pub fn set_slot_normalized(
        &mut self,
        slot_id: &str,
        normalized: f64,
    ) -> Result<f64, MacroBindError> {
        let slot = match self.slots.get(slot_id) {
            Some(s) => s,
            None => {
                return Err(MacroBindError::SlotNotFound {
                    slot_id: slot_id.to_owned(),
                });
            }
        };
        if !normalized.is_finite() || normalized < 0.0 || normalized > 1.0 {
            return Err(MacroBindError::NormalizedValueOutOfRange {
                slot_id: slot_id.to_owned(),
                value: normalized,
            });
        }
        let quantized = quantize_normalized(normalized, slot.kind, slot.step_count);
        self.slot_values.insert(slot_id.to_owned(), quantized);
        Ok(quantized)
    }

    pub fn reset_slot_to_default(&mut self, slot_id: &str) -> Result<f64, MacroBindError> {
        let default_val = match self.slots.get(slot_id) {
            Some(s) => quantize_normalized(s.default_normalized, s.kind, s.step_count),
            None => {
                return Err(MacroBindError::SlotNotFound {
                    slot_id: slot_id.to_owned(),
                });
            }
        };
        self.slot_values.insert(slot_id.to_owned(), default_val);
        Ok(default_val)
    }

    pub fn reset_all_to_defaults(&mut self) {
        for (slot_id, slot) in &self.slots {
            let default_val =
                quantize_normalized(slot.default_normalized, slot.kind, slot.step_count);
            self.slot_values.insert(slot_id.clone(), default_val);
        }
    }

    pub fn bindings_for_slot(&self, slot_id: &str) -> Vec<&MacroBindingSpec> {
        self.bindings
            .values()
            .filter(|b| b.slot_id == slot_id)
            .collect()
    }

    pub fn shared_targets(&self) -> BTreeMap<String, Vec<String>> {
        let mut by_target: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for binding in self.bindings.values() {
            by_target
                .entry(binding.target.canonical_key())
                .or_default()
                .push(binding.binding_id.clone());
        }
        by_target.retain(|_, ids| ids.len() > 1);
        by_target
    }

    pub fn evaluate_slot_targets(
        &self,
        slot_id: &str,
    ) -> Result<Vec<EvaluatedBinding>, MacroBindError> {
        let slot = match self.slots.get(slot_id) {
            Some(s) => s,
            None => {
                return Err(MacroBindError::SlotNotFound {
                    slot_id: slot_id.to_owned(),
                });
            }
        };
        let normalized = self
            .slot_values
            .get(slot_id)
            .copied()
            .unwrap_or(slot.default_normalized);
        let mut evaluated = Vec::new();
        for binding in self.bindings.values() {
            if binding.slot_id == slot_id {
                evaluated.push(binding.evaluate(normalized, slot));
            }
        }
        Ok(evaluated)
    }

    pub fn evaluate_all_targets(&self) -> Result<Vec<EvaluatedBinding>, MacroBindError> {
        let mut all = Vec::new();
        for slot_id in self.slots.keys() {
            let mut batch = self.evaluate_slot_targets(slot_id)?;
            all.append(&mut batch);
        }
        Ok(all)
    }

    pub fn validate_manifest(&self, policy: &MacroBindPolicy) -> MacroAuditReport {
        let mut findings = Vec::new();
        if let Err(err) = policy.validate() {
            findings.push(AuditFinding {
                severity: ValidationSeverity::Error,
                code: "POLICY_INVALID".to_owned(),
                subject_id: self.template_id.clone(),
                message: err.to_string(),
            });
        }
        if self.slots.len() > policy.max_slots {
            findings.push(AuditFinding {
                severity: ValidationSeverity::Error,
                code: "SLOT_CAPACITY_EXCEEDED".to_owned(),
                subject_id: self.template_id.clone(),
                message: format!(
                    "槽位总数 {} 超出策略上限 {}",
                    self.slots.len(),
                    policy.max_slots
                ),
            });
        }
        if self.bindings.len() > policy.max_total_bindings {
            findings.push(AuditFinding {
                severity: ValidationSeverity::Error,
                code: "BINDING_CAPACITY_EXCEEDED".to_owned(),
                subject_id: self.template_id.clone(),
                message: format!(
                    "绑定总数 {} 超出策略上限 {}",
                    self.bindings.len(),
                    policy.max_total_bindings
                ),
            });
        }
        if policy.enforce_contiguous_indices && !self.slots.is_empty() {
            let indices: BTreeSet<u32> = self.slots.values().map(|s| s.index).collect();
            let mut expected = 0u32;
            for idx in indices {
                if idx != expected {
                    findings.push(AuditFinding {
                        severity: ValidationSeverity::Error,
                        code: "NON_CONTIGUOUS_INDEX".to_owned(),
                        subject_id: format!("index:{idx}"),
                        message: format!("槽位序号不连续：期望 {expected}，实际 {idx}"),
                    });
                    break;
                }
                expected += 1;
            }
        }
        let mut bound_counts: BTreeMap<String, usize> = BTreeMap::new();
        for binding in self.bindings.values() {
            if !self.slots.contains_key(&binding.slot_id) {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Error,
                    code: "DANGLING_BINDING".to_owned(),
                    subject_id: binding.binding_id.clone(),
                    message: format!("绑定引用了不存在的槽位 {}", binding.slot_id),
                });
                continue;
            }
            if let Err(err) = binding.validate() {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Error,
                    code: "BINDING_INVALID".to_owned(),
                    subject_id: binding.binding_id.clone(),
                    message: err.to_string(),
                });
            }
            if binding.enabled {
                *bound_counts.entry(binding.slot_id.clone()).or_insert(0) += 1;
            } else {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Info,
                    code: "BINDING_DISABLED".to_owned(),
                    subject_id: binding.binding_id.clone(),
                    message: "该绑定条目当前处于禁用状态".to_owned(),
                });
            }
        }
        let mut bound_slot_count = 0usize;
        let mut unbound_slot_count = 0usize;
        for (slot_id, slot) in &self.slots {
            if let Err(err) = slot.validate() {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Error,
                    code: "SLOT_INVALID".to_owned(),
                    subject_id: slot_id.clone(),
                    message: err.to_string(),
                });
            }
            let count = bound_counts.get(slot_id).copied().unwrap_or(0);
            if count > policy.max_bindings_per_slot {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Error,
                    code: "FAN_OUT_EXCEEDED".to_owned(),
                    subject_id: slot_id.clone(),
                    message: format!(
                        "槽位 {slot_id} 的启用绑定数 {count} 超出上限 {}",
                        policy.max_bindings_per_slot
                    ),
                });
            }
            if count == 0 {
                unbound_slot_count += 1;
                if slot.required_binding || policy.require_all_slots_bound {
                    findings.push(AuditFinding {
                        severity: ValidationSeverity::Error,
                        code: "REQUIRED_SLOT_UNBOUND".to_owned(),
                        subject_id: slot_id.clone(),
                        message: format!("必填槽位 {slot_id} 缺少有效绑定"),
                    });
                } else {
                    findings.push(AuditFinding {
                        severity: ValidationSeverity::Warning,
                        code: "UNBOUND_SLOT".to_owned(),
                        subject_id: slot_id.clone(),
                        message: format!("槽位 {slot_id} 尚未绑定任何目标参数"),
                    });
                }
            } else {
                bound_slot_count += 1;
            }
        }
        let shared = self.shared_targets();
        for (target_key, ids) in &shared {
            if !policy.allow_shared_target {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Error,
                    code: "SHARED_TARGET_FORBIDDEN".to_owned(),
                    subject_id: target_key.clone(),
                    message: format!("目标参数 {target_key} 被多个绑定共享（{}）", ids.join(", ")),
                });
            } else {
                findings.push(AuditFinding {
                    severity: ValidationSeverity::Warning,
                    code: "SHARED_TARGET_ALLOWED".to_owned(),
                    subject_id: target_key.clone(),
                    message: format!(
                        "目标参数 {target_key} 存在多源共享绑定（{}）",
                        ids.join(", ")
                    ),
                });
            }
        }
        let error_count = findings
            .iter()
            .filter(|f| f.severity == ValidationSeverity::Error)
            .count();
        let warning_count = findings
            .iter()
            .filter(|f| f.severity == ValidationSeverity::Warning)
            .count();
        let info_count = findings
            .iter()
            .filter(|f| f.severity == ValidationSeverity::Info)
            .count();
        MacroAuditReport {
            passed: error_count == 0,
            error_count,
            warning_count,
            info_count,
            bound_slot_count,
            unbound_slot_count,
            shared_target_count: shared.len(),
            findings,
            fingerprint: self.compute_fingerprint(),
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        fnv_feed_str(&mut h, &self.template_id);
        fnv_feed_str(&mut h, &self.template_name);
        fnv_feed_u64(&mut h, self.schema_version as u64);
        for (id, slot) in &self.slots {
            fnv_feed_str(&mut h, id);
            fnv_feed_u64(&mut h, slot.index as u64);
            fnv_feed_str(&mut h, &slot.label);
            fnv_feed_str(&mut h, &slot.group);
            fnv_feed_str(&mut h, slot.kind.as_str());
            fnv_feed_f64(&mut h, slot.display_min);
            fnv_feed_f64(&mut h, slot.display_max);
            fnv_feed_f64(&mut h, slot.default_normalized);
            fnv_feed_u64(&mut h, slot.step_count as u64);
            fnv_feed_f64(&mut h, slot.curve_exponent);
            fnv_feed_u64(&mut h, u64::from(slot.required_binding));
        }
        for (id, binding) in &self.bindings {
            fnv_feed_str(&mut h, id);
            fnv_feed_str(&mut h, &binding.slot_id);
            fnv_feed_str(&mut h, &binding.target.canonical_key());
            fnv_feed_f64(&mut h, binding.output_min);
            fnv_feed_f64(&mut h, binding.output_max);
            fnv_feed_str(&mut h, binding.curve.as_str());
            fnv_feed_f64(&mut h, binding.curve_tension);
            fnv_feed_str(&mut h, binding.polarity.as_str());
            fnv_feed_u64(&mut h, u64::from(binding.enabled));
        }
        for (id, val) in &self.slot_values {
            fnv_feed_str(&mut h, id);
            fnv_feed_f64(&mut h, *val);
        }
        h
    }

    pub fn verify_fingerprint(&self, expected: u64) -> bool {
        self.compute_fingerprint() == expected
    }

    pub fn diff_manifests(&self, other: &Self) -> ManifestDiff {
        let mut added_slots = Vec::new();
        let mut removed_slots = Vec::new();
        let mut modified_slots = Vec::new();
        for (id, spec) in &other.slots {
            match self.slots.get(id) {
                None => added_slots.push(id.clone()),
                Some(prev) => {
                    if prev != spec {
                        modified_slots.push(id.clone());
                    }
                }
            }
        }
        for id in self.slots.keys() {
            if !other.slots.contains_key(id) {
                removed_slots.push(id.clone());
            }
        }
        let mut added_bindings = Vec::new();
        let mut removed_bindings = Vec::new();
        let mut modified_bindings = Vec::new();
        for (id, spec) in &other.bindings {
            match self.bindings.get(id) {
                None => added_bindings.push(id.clone()),
                Some(prev) => {
                    if prev != spec {
                        modified_bindings.push(id.clone());
                    }
                }
            }
        }
        for id in self.bindings.keys() {
            if !other.bindings.contains_key(id) {
                removed_bindings.push(id.clone());
            }
        }
        let mut changed_values = Vec::new();
        for (id, val) in &other.slot_values {
            match self.slot_values.get(id) {
                Some(prev) if (*prev - *val).abs() < 1e-9 => {}
                Some(_) => changed_values.push(id.clone()),
                None => {}
            }
        }
        ManifestDiff {
            added_slots,
            removed_slots,
            modified_slots,
            added_bindings,
            removed_bindings,
            modified_bindings,
            changed_values,
        }
    }
}

pub fn apply_mapping_curve(t: f64, curve: MappingCurve, tension: f64) -> f64 {
    let x = clamp_unit(t);
    let p = if tension.is_finite() && tension >= 0.1 {
        tension.min(10.0)
    } else {
        1.0
    };
    match curve {
        MappingCurve::Linear => x,
        MappingCurve::Exponential => x.powf(p),
        MappingCurve::Logarithmic => {
            let denom = (1.0 + p * 9.0).ln();
            if denom <= 0.0 {
                x
            } else {
                (1.0 + p * 9.0 * x).ln() / denom
            }
        }
        MappingCurve::SCurve => {
            let smooth = x * x * (3.0 - 2.0 * x);
            if (p - 1.0).abs() < 1e-6 {
                smooth
            } else {
                let s = smooth.powf(p);
                let inv = (1.0 - smooth).powf(p);
                if s + inv > 0.0 { s / (s + inv) } else { x }
            }
        }
        MappingCurve::StepQuantized => {
            let steps = (p.round() as u32).max(2);
            let denom = (steps - 1) as f64;
            (x * denom).round() / denom
        }
    }
}

pub fn quantize_normalized(value: f64, kind: MacroSlotKind, step_count: u32) -> f64 {
    let x = clamp_unit(value);
    match kind {
        MacroSlotKind::Continuous | MacroSlotKind::Bipolar => x,
        MacroSlotKind::Toggle => {
            if x >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
        MacroSlotKind::Stepped | MacroSlotKind::Selector => {
            if step_count < 2 {
                x
            } else {
                let denom = (step_count - 1) as f64;
                (x * denom).round() / denom
            }
        }
    }
}

fn clamp_unit(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

fn is_valid_identifier(s: &str) -> bool {
    if s.is_empty() || s.len() > 64 {
        return false;
    }
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

fn fnv_feed_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn fnv_feed_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0f64 } else { value };
    fnv_feed_u64(hash, normalized.to_bits());
}

fn fnv_feed_str(hash: &mut u64, text: &str) {
    fnv_feed_u64(hash, text.len() as u64);
    for b in text.bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[cfg(test)]
mod tests;
