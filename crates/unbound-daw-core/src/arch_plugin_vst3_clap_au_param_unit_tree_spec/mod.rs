use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const SCHEMA_VERSION: u32 = 1;
const ROOT_PATH_CANONICAL: &str = "/";
const QUARANTINE_UNIT_SEGMENT: &str = "__orphan_quarantine__";
const QUARANTINE_UNIT_LABEL: &str = "孤立参数隔离单元";
const ROOT_UNIT_DEFAULT_LABEL: &str = "根单元";
const VST3_ROOT_UNIT_ID: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AuV2,
    AuV3,
}

impl PluginFormat {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AuV2 => "AUv2",
            Self::AuV3 => "AUv3",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::Clap => 2,
            Self::AuV2 => 3,
            Self::AuV3 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnifiedUnitId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnifiedParamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuScope {
    Global,
    Input,
    Output,
    Group,
    Part,
}

impl AuScope {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Global => "全局域",
            Self::Input => "输入域",
            Self::Output => "输出域",
            Self::Group => "分组域",
            Self::Part => "声部域",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Global => 0,
            Self::Input => 1,
            Self::Output => 2,
            Self::Group => 3,
            Self::Part => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NativeUnitKey {
    Vst3 { unit_id: i32 },
    Clap { module_path: String },
    AuClump { clump_id: u32 },
    AuGroup { group_path: String },
    SyntheticRoot,
    SyntheticQuarantine,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NativeParamKey {
    Vst3 {
        param_id: u32,
    },
    Clap {
        param_id: u32,
    },
    Au {
        address: u64,
        scope: AuScope,
        element: u32,
    },
}

impl NativeParamKey {
    pub fn format_token(&self) -> String {
        match self {
            Self::Vst3 { param_id } => format!("vst3_p{}", param_id),
            Self::Clap { param_id } => format!("clap_p{}", param_id),
            Self::Au {
                address,
                scope,
                element,
            } => format!("au_a{}_s{}_e{}", address, scope.tag_byte(), element),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueScaleKind {
    Linear,
    Logarithmic,
    Exponential,
    Power { exponent_milli: u32 },
    Stepped { step_count: u32 },
    Boolean,
    IndexedEnum,
}

impl ValueScaleKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic => "对数",
            Self::Exponential => "指数",
            Self::Power { .. } => "幂律",
            Self::Stepped { .. } => "离散步进",
            Self::Boolean => "布尔开关",
            Self::IndexedEnum => "枚举索引",
        }
    }

    fn tag_and_aux(&self) -> (u8, u32) {
        match self {
            Self::Linear => (1, 0),
            Self::Logarithmic => (2, 0),
            Self::Exponential => (3, 0),
            Self::Power { exponent_milli } => (4, *exponent_milli),
            Self::Stepped { step_count } => (5, *step_count),
            Self::Boolean => (6, 1),
            Self::IndexedEnum => (7, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhysicalUnitKind {
    Generic,
    Percent,
    Decibels,
    Hertz,
    Seconds,
    Milliseconds,
    Semitones,
    Cents,
    Ratio,
    Pan,
    SampleFrames,
    Bpm,
    Boolean,
    Indexed,
}

impl PhysicalUnitKind {
    pub fn suffix(&self) -> &'static str {
        match self {
            Self::Generic => "",
            Self::Percent => "%",
            Self::Decibels => "dB",
            Self::Hertz => "Hz",
            Self::Seconds => "s",
            Self::Milliseconds => "ms",
            Self::Semitones => "st",
            Self::Cents => "ct",
            Self::Ratio => ":1",
            Self::Pan => "pan",
            Self::SampleFrames => "smp",
            Self::Bpm => "BPM",
            Self::Boolean => "",
            Self::Indexed => "",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Generic => 0,
            Self::Percent => 1,
            Self::Decibels => 2,
            Self::Hertz => 3,
            Self::Seconds => 4,
            Self::Milliseconds => 5,
            Self::Semitones => 6,
            Self::Cents => 7,
            Self::Ratio => 8,
            Self::Pan => 9,
            Self::SampleFrames => 10,
            Self::Bpm => 11,
            Self::Boolean => 12,
            Self::Indexed => 13,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ParamCapabilityFlags {
    pub automatable: bool,
    pub automatable_per_note_id: bool,
    pub automatable_per_key: bool,
    pub automatable_per_channel: bool,
    pub automatable_per_port: bool,
    pub modulatable: bool,
    pub modulatable_per_note_id: bool,
    pub modulatable_per_key: bool,
    pub modulatable_per_channel: bool,
    pub modulatable_per_port: bool,
    pub read_only: bool,
    pub hidden: bool,
    pub bypass: bool,
    pub program_change: bool,
    pub stepped: bool,
    pub periodic: bool,
    pub can_ramp: bool,
    pub requires_process: bool,
    pub non_real_time: bool,
    pub deprecated: bool,
}

impl ParamCapabilityFlags {
    pub fn supports_polyphonic_modulation(&self) -> bool {
        self.modulatable
            && (self.modulatable_per_note_id
                || self.modulatable_per_key
                || self.modulatable_per_channel
                || self.modulatable_per_port)
    }

    pub fn supports_polyphonic_automation(&self) -> bool {
        self.automatable
            && (self.automatable_per_note_id
                || self.automatable_per_key
                || self.automatable_per_channel
                || self.automatable_per_port)
    }

    pub fn pack_bits(&self) -> u32 {
        let flags = [
            self.automatable,
            self.automatable_per_note_id,
            self.automatable_per_key,
            self.automatable_per_channel,
            self.automatable_per_port,
            self.modulatable,
            self.modulatable_per_note_id,
            self.modulatable_per_key,
            self.modulatable_per_channel,
            self.modulatable_per_port,
            self.read_only,
            self.hidden,
            self.bypass,
            self.program_change,
            self.stepped,
            self.periodic,
            self.can_ramp,
            self.requires_process,
            self.non_real_time,
            self.deprecated,
        ];
        let mut bits = 0u32;
        for (idx, flag) in flags.iter().enumerate() {
            if *flag {
                bits |= 1u32 << (idx as u32);
            }
        }
        bits
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamValueRange {
    pub min_plain: f64,
    pub max_plain: f64,
    pub default_plain: f64,
    pub scale: ValueScaleKind,
    pub unit_kind: PhysicalUnitKind,
    pub unit_label: String,
    pub enum_labels: Vec<String>,
}

impl ParamValueRange {
    pub fn validate(&self, param_label: &str) -> Result<(), ParamUnitTreeError> {
        if !self.min_plain.is_finite()
            || !self.max_plain.is_finite()
            || !self.default_plain.is_finite()
        {
            return Err(ParamUnitTreeError::NonFiniteValue {
                param_label: param_label.to_string(),
            });
        }
        if self.min_plain > self.max_plain {
            return Err(ParamUnitTreeError::InvalidValueRange {
                param_label: param_label.to_string(),
                min_plain: self.min_plain,
                max_plain: self.max_plain,
            });
        }
        if self.default_plain < self.min_plain || self.default_plain > self.max_plain {
            return Err(ParamUnitTreeError::DefaultValueOutOfRange {
                param_label: param_label.to_string(),
                default_plain: self.default_plain,
                min_plain: self.min_plain,
                max_plain: self.max_plain,
            });
        }
        match self.scale {
            ValueScaleKind::Logarithmic => {
                if self.min_plain <= 0.0 || self.max_plain <= 0.0 {
                    return Err(ParamUnitTreeError::InvalidLogarithmicDomain {
                        param_label: param_label.to_string(),
                        min_plain: self.min_plain,
                        max_plain: self.max_plain,
                    });
                }
            }
            ValueScaleKind::Power { exponent_milli } => {
                if exponent_milli == 0 {
                    return Err(ParamUnitTreeError::InvalidPowerExponent {
                        param_label: param_label.to_string(),
                    });
                }
            }
            ValueScaleKind::Stepped { step_count } => {
                if step_count == 0 {
                    return Err(ParamUnitTreeError::InvalidStepCount {
                        param_label: param_label.to_string(),
                    });
                }
            }
            ValueScaleKind::IndexedEnum => {
                if self.enum_labels.len() < 2 {
                    return Err(ParamUnitTreeError::InsufficientEnumLabels {
                        param_label: param_label.to_string(),
                        count: self.enum_labels.len(),
                    });
                }
            }
            ValueScaleKind::Linear | ValueScaleKind::Exponential | ValueScaleKind::Boolean => {}
        }
        Ok(())
    }

    pub fn plain_to_normalized(&self, plain: f64) -> Result<f64, ParamUnitTreeError> {
        if !plain.is_finite() {
            return Err(ParamUnitTreeError::NonFiniteValue {
                param_label: self.unit_label.clone(),
            });
        }
        let span = self.max_plain - self.min_plain;
        if span <= 0.0 {
            return Ok(0.0);
        }
        let clamped = plain.clamp(self.min_plain, self.max_plain);
        let norm = match self.scale {
            ValueScaleKind::Linear => (clamped - self.min_plain) / span,
            ValueScaleKind::Logarithmic => {
                let ratio = self.max_plain / self.min_plain;
                if ratio <= 1.0 {
                    0.0
                } else {
                    (clamped / self.min_plain).ln() / ratio.ln()
                }
            }
            ValueScaleKind::Exponential => {
                let linear = (clamped - self.min_plain) / span;
                (linear * (core::f64::consts::E - 1.0) + 1.0).ln()
            }
            ValueScaleKind::Power { exponent_milli } => {
                let exp = (exponent_milli as f64) / 1000.0;
                let linear = (clamped - self.min_plain) / span;
                linear.powf(1.0 / exp)
            }
            ValueScaleKind::Stepped { step_count } => {
                let linear = (clamped - self.min_plain) / span;
                let idx = (linear * (step_count as f64)).round();
                idx / (step_count as f64)
            }
            ValueScaleKind::Boolean => {
                let mid = self.min_plain + span * 0.5;
                if clamped >= mid { 1.0 } else { 0.0 }
            }
            ValueScaleKind::IndexedEnum => {
                let max_idx = (self.enum_labels.len().saturating_sub(1)) as f64;
                if max_idx <= 0.0 {
                    0.0
                } else {
                    let linear = (clamped - self.min_plain) / span;
                    let idx = (linear * max_idx).round().clamp(0.0, max_idx);
                    idx / max_idx
                }
            }
        };
        Ok(norm.clamp(0.0, 1.0))
    }

    pub fn normalized_to_plain(&self, normalized: f64) -> Result<f64, ParamUnitTreeError> {
        if !normalized.is_finite() {
            return Err(ParamUnitTreeError::NonFiniteValue {
                param_label: self.unit_label.clone(),
            });
        }
        let span = self.max_plain - self.min_plain;
        if span <= 0.0 {
            return Ok(self.min_plain);
        }
        let t = normalized.clamp(0.0, 1.0);
        let plain = match self.scale {
            ValueScaleKind::Linear => self.min_plain + t * span,
            ValueScaleKind::Logarithmic => {
                let ratio = self.max_plain / self.min_plain;
                self.min_plain * ratio.powf(t)
            }
            ValueScaleKind::Exponential => {
                let shaped = (t.exp() - 1.0) / (core::f64::consts::E - 1.0);
                self.min_plain + shaped * span
            }
            ValueScaleKind::Power { exponent_milli } => {
                let exp = (exponent_milli as f64) / 1000.0;
                self.min_plain + t.powf(exp) * span
            }
            ValueScaleKind::Stepped { step_count } => {
                let idx = (t * (step_count as f64)).round();
                let snapped = idx / (step_count as f64);
                self.min_plain + snapped * span
            }
            ValueScaleKind::Boolean => {
                if t >= 0.5 {
                    self.max_plain
                } else {
                    self.min_plain
                }
            }
            ValueScaleKind::IndexedEnum => {
                let max_idx = (self.enum_labels.len().saturating_sub(1)) as f64;
                if max_idx <= 0.0 {
                    self.min_plain
                } else {
                    let idx = (t * max_idx).round().clamp(0.0, max_idx);
                    self.min_plain + (idx / max_idx) * span
                }
            }
        };
        Ok(plain.clamp(self.min_plain, self.max_plain))
    }

    pub fn format_display_value(&self, plain: f64) -> Result<String, ParamUnitTreeError> {
        let norm = self.plain_to_normalized(plain)?;
        let snapped = self.normalized_to_plain(norm)?;
        match self.scale {
            ValueScaleKind::Boolean => {
                if norm >= 0.5 {
                    Ok("开".to_string())
                } else {
                    Ok("关".to_string())
                }
            }
            ValueScaleKind::IndexedEnum => {
                let max_idx = self.enum_labels.len().saturating_sub(1);
                let idx = ((norm * (max_idx as f64)).round() as usize).min(max_idx);
                Ok(self
                    .enum_labels
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| format!("{}", idx)))
            }
            _ => {
                let suffix = if self.unit_label.is_empty() {
                    self.unit_kind.suffix()
                } else {
                    self.unit_label.as_str()
                };
                if suffix.is_empty() {
                    Ok(format!("{:.3}", snapped))
                } else {
                    Ok(format!("{:.3} {}", snapped, suffix))
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vst3UnitDescriptor {
    pub unit_id: i32,
    pub parent_unit_id: i32,
    pub name: String,
    pub program_list_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst3ParamDescriptor {
    pub param_id: u32,
    pub unit_id: i32,
    pub title: String,
    pub short_title: String,
    pub units: String,
    pub step_count: u32,
    pub default_normalized: f64,
    pub min_plain: f64,
    pub max_plain: f64,
    pub scale: ValueScaleKind,
    pub unit_kind: PhysicalUnitKind,
    pub flags: ParamCapabilityFlags,
    pub enum_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst3PluginParamManifest {
    pub plugin_uid: String,
    pub plugin_name: String,
    pub units: Vec<Vst3UnitDescriptor>,
    pub params: Vec<Vst3ParamDescriptor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapParamDescriptor {
    pub param_id: u32,
    pub name: String,
    pub module_path: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub scale: ValueScaleKind,
    pub unit_kind: PhysicalUnitKind,
    pub unit_label: String,
    pub flags: ParamCapabilityFlags,
    pub enum_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapPluginParamManifest {
    pub plugin_id: String,
    pub plugin_name: String,
    pub params: Vec<ClapParamDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuClumpDescriptor {
    pub clump_id: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuGroupNodeDescriptor {
    pub identifier: String,
    pub display_name: String,
    pub parent_identifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuParamDescriptor {
    pub address: u64,
    pub scope: AuScope,
    pub element: u32,
    pub identifier: String,
    pub display_name: String,
    pub clump_id: Option<u32>,
    pub group_identifier: Option<String>,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub scale: ValueScaleKind,
    pub unit_kind: PhysicalUnitKind,
    pub unit_label: String,
    pub flags: ParamCapabilityFlags,
    pub enum_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuPluginParamManifest {
    pub component_uid: String,
    pub plugin_name: String,
    pub is_v3: bool,
    pub clumps: Vec<AuClumpDescriptor>,
    pub groups: Vec<AuGroupNodeDescriptor>,
    pub params: Vec<AuParamDescriptor>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NativePluginManifest {
    Vst3(Vst3PluginParamManifest),
    Clap(ClapPluginParamManifest),
    Au(AuPluginParamManifest),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisambiguationPolicy {
    Reject,
    AppendNativeKey,
    AppendSequence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrphanPolicy {
    Reject,
    AttachToRoot,
    AttachToQuarantineUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeMappingConfig {
    pub max_depth: usize,
    pub max_units: usize,
    pub max_params: usize,
    pub prune_empty_units: bool,
    pub include_hidden_params: bool,
    pub include_deprecated_params: bool,
    pub disambiguation: DisambiguationPolicy,
    pub orphan_policy: OrphanPolicy,
}

impl Default for TreeMappingConfig {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_units: 4096,
            max_params: 65536,
            prune_empty_units: false,
            include_hidden_params: true,
            include_deprecated_params: false,
            disambiguation: DisambiguationPolicy::AppendNativeKey,
            orphan_policy: OrphanPolicy::AttachToQuarantineUnit,
        }
    }
}

impl TreeMappingConfig {
    pub fn validate(&self) -> Result<(), ParamUnitTreeError> {
        if self.max_depth == 0 || self.max_depth > 64 {
            return Err(ParamUnitTreeError::InvalidConfig {
                reason: format!(
                    "最大树深度必须位于 1 到 64 之间，当前值为 {}",
                    self.max_depth
                ),
            });
        }
        if self.max_units == 0 {
            return Err(ParamUnitTreeError::InvalidConfig {
                reason: "最大单元数量必须大于 0".to_string(),
            });
        }
        if self.max_params == 0 {
            return Err(ParamUnitTreeError::InvalidConfig {
                reason: "最大参数数量必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnifiedUnitNode {
    pub id: UnifiedUnitId,
    pub parent_id: Option<UnifiedUnitId>,
    pub depth: usize,
    pub segment_name: String,
    pub display_name: String,
    pub canonical_path: String,
    pub native_key: NativeUnitKey,
    pub program_list_id: Option<i32>,
    pub child_unit_ids: Vec<UnifiedUnitId>,
    pub param_ids: Vec<UnifiedParamId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedParamNode {
    pub id: UnifiedParamId,
    pub unit_id: UnifiedUnitId,
    pub native_key: NativeParamKey,
    pub segment_name: String,
    pub display_name: String,
    pub short_name: String,
    pub canonical_path: String,
    pub value_range: ParamValueRange,
    pub flags: ParamCapabilityFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedTreeEntry {
    pub depth: usize,
    pub unit_id: UnifiedUnitId,
    pub param_id: Option<UnifiedParamId>,
    pub canonical_path: String,
    pub display_name: String,
    pub is_unit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamFilterQuery {
    pub under_unit_id: Option<UnifiedUnitId>,
    pub name_contains: Option<String>,
    pub only_automatable: bool,
    pub only_modulatable: bool,
    pub only_polyphonic_modulatable: bool,
    pub only_bypass: bool,
    pub exclude_hidden: bool,
    pub exclude_read_only: bool,
}

impl Default for ParamFilterQuery {
    fn default() -> Self {
        Self {
            under_unit_id: None,
            name_contains: None,
            only_automatable: false,
            only_modulatable: false,
            only_polyphonic_modulatable: false,
            only_bypass: false,
            exclude_hidden: false,
            exclude_read_only: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeAuditWarning {
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeAuditReport {
    pub schema_version: u32,
    pub format: PluginFormat,
    pub plugin_uid: String,
    pub unit_count: usize,
    pub param_count: usize,
    pub empty_unit_count: usize,
    pub max_observed_depth: usize,
    pub bypass_param_count: usize,
    pub automatable_param_count: usize,
    pub poly_modulatable_param_count: usize,
    pub fingerprint: u64,
    pub warnings: Vec<TreeAuditWarning>,
}

impl TreeAuditReport {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "插件 {}（格式 {}，架构版本 {}）：单元 {} 个（空单元 {} 个），参数 {} 个（可自动化 {}，复音可调制 {}，旁通 {}），最大深度 {}，告警 {} 条，校验指纹 0x{:016x}",
            self.plugin_uid,
            self.format.label_zh(),
            self.schema_version,
            self.unit_count,
            self.empty_unit_count,
            self.param_count,
            self.automatable_param_count,
            self.poly_modulatable_param_count,
            self.bypass_param_count,
            self.max_observed_depth,
            self.warnings.len(),
            self.fingerprint
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMigrationRecord {
    pub source_param_id: UnifiedParamId,
    pub target_param_id: UnifiedParamId,
    pub native_key: NativeParamKey,
    pub old_path: String,
    pub new_path: String,
    pub range_changed: bool,
    pub scale_changed: bool,
    pub compatibility_note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TreeDiffReport {
    pub unchanged_param_ids: BTreeSet<UnifiedParamId>,
    pub migrated_params: Vec<ParamMigrationRecord>,
    pub added_param_ids: BTreeSet<UnifiedParamId>,
    pub removed_param_ids: BTreeSet<UnifiedParamId>,
    pub source_fingerprint: u64,
    pub target_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationRemapEntry {
    pub source_param_id: UnifiedParamId,
    pub target_param_id: UnifiedParamId,
    pub source_range: ParamValueRange,
    pub target_range: ParamValueRange,
    pub requires_value_rescaling: bool,
    pub warning_zh: Option<String>,
}

impl AutomationRemapEntry {
    pub fn remap_normalized(&self, source_normalized: f64) -> Result<f64, ParamUnitTreeError> {
        if !self.requires_value_rescaling {
            if !source_normalized.is_finite() {
                return Err(ParamUnitTreeError::NonFiniteValue {
                    param_label: self.source_range.unit_label.clone(),
                });
            }
            return Ok(source_normalized.clamp(0.0, 1.0));
        }
        let plain = self.source_range.normalized_to_plain(source_normalized)?;
        self.target_range.plain_to_normalized(plain)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationRemapPlan {
    pub entries: BTreeMap<UnifiedParamId, AutomationRemapEntry>,
    pub orphaned_source_params: BTreeSet<UnifiedParamId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamUnitTreeError {
    InvalidConfig {
        reason: String,
    },
    EmptyIdentifier {
        field_name: String,
    },
    InvalidPathSegment {
        raw_path: String,
        reason: String,
    },
    DuplicateNativeUnit {
        unit_desc: String,
    },
    DuplicateNativeParam {
        param_desc: String,
    },
    DuplicateCanonicalPath {
        path: String,
    },
    MissingVst3RootUnit,
    UnitCycleDetected {
        unit_desc: String,
    },
    OrphanUnitRejected {
        unit_desc: String,
        missing_parent: String,
    },
    OrphanParamRejected {
        param_desc: String,
        missing_unit: String,
    },
    MaxDepthExceeded {
        path: String,
        depth: usize,
        max_depth: usize,
    },
    UnitLimitExceeded {
        count: usize,
        max_units: usize,
    },
    ParamLimitExceeded {
        count: usize,
        max_params: usize,
    },
    NonFiniteValue {
        param_label: String,
    },
    InvalidValueRange {
        param_label: String,
        min_plain: f64,
        max_plain: f64,
    },
    DefaultValueOutOfRange {
        param_label: String,
        default_plain: f64,
        min_plain: f64,
        max_plain: f64,
    },
    InvalidLogarithmicDomain {
        param_label: String,
        min_plain: f64,
        max_plain: f64,
    },
    InvalidPowerExponent {
        param_label: String,
    },
    InvalidStepCount {
        param_label: String,
    },
    InsufficientEnumLabels {
        param_label: String,
        count: usize,
    },
    UnifiedIdCollision {
        id: u64,
        existing_path: String,
        incoming_path: String,
    },
    UnitNotFound {
        unit_id: UnifiedUnitId,
    },
    ParamNotFound {
        param_id: UnifiedParamId,
    },
    IntegrityViolation {
        reason: String,
    },
}

impl ParamUnitTreeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig { reason } => format!("映射配置无效：{}", reason),
            Self::EmptyIdentifier { field_name } => format!("标识字段不能为空：{}", field_name),
            Self::InvalidPathSegment { raw_path, reason } => {
                format!("参数路径「{}」非法：{}", raw_path, reason)
            }
            Self::DuplicateNativeUnit { unit_desc } => {
                format!("检测到重复的原生单元：{}", unit_desc)
            }
            Self::DuplicateNativeParam { param_desc } => {
                format!("检测到重复的原生参数：{}", param_desc)
            }
            Self::DuplicateCanonicalPath { path } => format!("检测到重复的规范路径：{}", path),
            Self::MissingVst3RootUnit => "VST3 清单缺少根单元（单元编号 0）".to_string(),
            Self::UnitCycleDetected { unit_desc } => {
                format!("检测到单元树父子循环引用：{}", unit_desc)
            }
            Self::OrphanUnitRejected {
                unit_desc,
                missing_parent,
            } => format!(
                "单元「{}」引用了不存在的父单元「{}」，已被孤立策略拒绝",
                unit_desc, missing_parent
            ),
            Self::OrphanParamRejected {
                param_desc,
                missing_unit,
            } => format!(
                "参数「{}」引用了不存在的归属单元「{}」，已被孤立策略拒绝",
                param_desc, missing_unit
            ),
            Self::MaxDepthExceeded {
                path,
                depth,
                max_depth,
            } => format!(
                "路径「{}」深度为 {}，超出最大允许深度 {}",
                path, depth, max_depth
            ),
            Self::UnitLimitExceeded { count, max_units } => {
                format!("单元总数 {} 超出上限 {}", count, max_units)
            }
            Self::ParamLimitExceeded { count, max_params } => {
                format!("参数总数 {} 超出上限 {}", count, max_params)
            }
            Self::NonFiniteValue { param_label } => {
                format!("参数「{}」包含非有限浮点值（NaN 或无穷大）", param_label)
            }
            Self::InvalidValueRange {
                param_label,
                min_plain,
                max_plain,
            } => format!(
                "参数「{}」值域倒置：最小值 {} 大于最大值 {}",
                param_label, min_plain, max_plain
            ),
            Self::DefaultValueOutOfRange {
                param_label,
                default_plain,
                min_plain,
                max_plain,
            } => format!(
                "参数「{}」默认值 {} 超出合法范围 [{}, {}]",
                param_label, default_plain, min_plain, max_plain
            ),
            Self::InvalidLogarithmicDomain {
                param_label,
                min_plain,
                max_plain,
            } => format!(
                "参数「{}」使用对数刻度但值域 [{}, {}] 非严格正数",
                param_label, min_plain, max_plain
            ),
            Self::InvalidPowerExponent { param_label } => {
                format!("参数「{}」的幂律指数必须大于 0", param_label)
            }
            Self::InvalidStepCount { param_label } => {
                format!("参数「{}」的离散步进总数必须大于 0", param_label)
            }
            Self::InsufficientEnumLabels { param_label, count } => format!(
                "参数「{}」为枚举索引类型，但枚举项数量仅为 {}（至少需要 2 项）",
                param_label, count
            ),
            Self::UnifiedIdCollision {
                id,
                existing_path,
                incoming_path,
            } => format!(
                "统一标识哈希发生碰撞（0x{:016x}）：既有路径「{}」与新路径「{}」冲突",
                id, existing_path, incoming_path
            ),
            Self::UnitNotFound { unit_id } => {
                format!("未找到指定统一单元标识：0x{:016x}", unit_id.0)
            }
            Self::ParamNotFound { param_id } => {
                format!("未找到指定统一参数标识：0x{:016x}", param_id.0)
            }
            Self::IntegrityViolation { reason } => format!("参数单元树完整性校验失败：{}", reason),
        }
    }
}

impl fmt::Display for ParamUnitTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ParamUnitTreeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedParamUnitTree {
    pub schema_version: u32,
    pub format: PluginFormat,
    pub plugin_uid: String,
    pub plugin_name: String,
    pub root_unit_id: UnifiedUnitId,
    pub units: BTreeMap<UnifiedUnitId, UnifiedUnitNode>,
    pub params: BTreeMap<UnifiedParamId, UnifiedParamNode>,
    pub unit_path_index: BTreeMap<String, UnifiedUnitId>,
    pub param_path_index: BTreeMap<String, UnifiedParamId>,
    pub native_param_index: BTreeMap<NativeParamKey, UnifiedParamId>,
    pub native_unit_index: BTreeMap<NativeUnitKey, UnifiedUnitId>,
    pub fingerprint: u64,
}

impl UnifiedParamUnitTree {
    pub fn build(
        manifest: &NativePluginManifest,
        config: &TreeMappingConfig,
    ) -> Result<Self, ParamUnitTreeError> {
        config.validate()?;
        match manifest {
            NativePluginManifest::Vst3(m) => Self::build_from_vst3(m, config),
            NativePluginManifest::Clap(m) => Self::build_from_clap(m, config),
            NativePluginManifest::Au(m) => Self::build_from_au(m, config),
        }
    }

    pub fn build_from_vst3(
        manifest: &Vst3PluginParamManifest,
        config: &TreeMappingConfig,
    ) -> Result<Self, ParamUnitTreeError> {
        config.validate()?;
        require_non_empty(&manifest.plugin_uid, "VST3 插件 UID")?;
        require_non_empty(&manifest.plugin_name, "VST3 插件名称")?;

        let mut raw_units: BTreeMap<i32, &Vst3UnitDescriptor> = BTreeMap::new();
        for unit in &manifest.units {
            if raw_units.insert(unit.unit_id, unit).is_some() {
                return Err(ParamUnitTreeError::DuplicateNativeUnit {
                    unit_desc: format!("VST3 单元 {}", unit.unit_id),
                });
            }
        }
        if !raw_units.contains_key(&VST3_ROOT_UNIT_ID) {
            return Err(ParamUnitTreeError::MissingVst3RootUnit);
        }

        for (&uid, desc) in &raw_units {
            if uid == VST3_ROOT_UNIT_ID {
                continue;
            }
            let mut visited = BTreeSet::new();
            visited.insert(uid);
            let mut cur = desc.parent_unit_id;
            while cur != VST3_ROOT_UNIT_ID {
                if !visited.insert(cur) {
                    return Err(ParamUnitTreeError::UnitCycleDetected {
                        unit_desc: format!("VST3 单元 {}", uid),
                    });
                }
                match raw_units.get(&cur) {
                    Some(parent_desc) => {
                        if parent_desc.parent_unit_id == cur {
                            return Err(ParamUnitTreeError::UnitCycleDetected {
                                unit_desc: format!("VST3 单元 {}", cur),
                            });
                        }
                        cur = parent_desc.parent_unit_id;
                    }
                    None => match config.orphan_policy {
                        OrphanPolicy::Reject => {
                            return Err(ParamUnitTreeError::OrphanUnitRejected {
                                unit_desc: format!("VST3 单元 {}（{}）", uid, desc.name),
                                missing_parent: format!("VST3 单元 {}", cur),
                            });
                        }
                        OrphanPolicy::AttachToRoot | OrphanPolicy::AttachToQuarantineUnit => {
                            break;
                        }
                    },
                }
            }
        }

        let root_desc = raw_units.get(&VST3_ROOT_UNIT_ID);
        let root_label = root_desc
            .map(|u| {
                let trimmed = u.name.trim();
                if trimmed.is_empty() {
                    ROOT_UNIT_DEFAULT_LABEL.to_string()
                } else {
                    trimmed.to_string()
                }
            })
            .unwrap_or_else(|| ROOT_UNIT_DEFAULT_LABEL.to_string());
        let root_prog_list = root_desc.and_then(|u| u.program_list_id);

        let mut builder = TreeBuilder::new(
            PluginFormat::Vst3,
            manifest.plugin_uid.clone(),
            manifest.plugin_name.clone(),
            root_label,
            NativeUnitKey::Vst3 {
                unit_id: VST3_ROOT_UNIT_ID,
            },
            root_prog_list,
            config.clone(),
        );

        let mut vst3_id_to_unified: BTreeMap<i32, UnifiedUnitId> = BTreeMap::new();
        vst3_id_to_unified.insert(VST3_ROOT_UNIT_ID, builder.root_unit_id);

        let mut ordered_unit_ids: Vec<i32> = raw_units
            .keys()
            .copied()
            .filter(|&id| id != VST3_ROOT_UNIT_ID)
            .collect();
        ordered_unit_ids.sort();

        let mut pending: BTreeSet<i32> = ordered_unit_ids.iter().copied().collect();
        while !pending.is_empty() {
            let mut progressed = false;
            let snapshot: Vec<i32> = pending.iter().copied().collect();
            for uid in snapshot {
                let Some(desc) = raw_units.get(&uid) else {
                    pending.remove(&uid);
                    continue;
                };
                let resolved_parent = if let Some(&p) = vst3_id_to_unified.get(&desc.parent_unit_id)
                {
                    Some(p)
                } else if !raw_units.contains_key(&desc.parent_unit_id) {
                    match config.orphan_policy {
                        OrphanPolicy::AttachToRoot => Some(builder.root_unit_id),
                        OrphanPolicy::AttachToQuarantineUnit => {
                            Some(builder.ensure_quarantine_unit()?)
                        }
                        OrphanPolicy::Reject => {
                            return Err(ParamUnitTreeError::OrphanUnitRejected {
                                unit_desc: format!("VST3 单元 {}", uid),
                                missing_parent: format!("VST3 单元 {}", desc.parent_unit_id),
                            });
                        }
                    }
                } else {
                    None
                };

                if let Some(parent_unified) = resolved_parent {
                    let seg = sanitize_segment(&desc.name, &format!("unit_{}", uid))?;
                    let display = if desc.name.trim().is_empty() {
                        format!("单元 {}", uid)
                    } else {
                        desc.name.trim().to_string()
                    };
                    let native_key = NativeUnitKey::Vst3 { unit_id: uid };
                    let unified = builder.add_unit(
                        parent_unified,
                        &seg,
                        display,
                        native_key,
                        desc.program_list_id,
                        &format!("u{}", uid),
                    )?;
                    vst3_id_to_unified.insert(uid, unified);
                    pending.remove(&uid);
                    progressed = true;
                }
            }
            if !progressed {
                let first_stuck = pending.iter().next().copied().unwrap_or(0);
                return Err(ParamUnitTreeError::UnitCycleDetected {
                    unit_desc: format!("VST3 单元 {}", first_stuck),
                });
            }
        }

        let mut sorted_params: Vec<&Vst3ParamDescriptor> = manifest.params.iter().collect();
        sorted_params.sort_by_key(|p| p.param_id);

        for param in sorted_params {
            if !config.include_hidden_params && param.flags.hidden {
                continue;
            }
            if !config.include_deprecated_params && param.flags.deprecated {
                continue;
            }
            require_non_empty(&param.title, "VST3 参数名称")?;
            if !param.default_normalized.is_finite()
                || param.default_normalized < 0.0
                || param.default_normalized > 1.0
            {
                return Err(ParamUnitTreeError::DefaultValueOutOfRange {
                    param_label: param.title.clone(),
                    default_plain: param.default_normalized,
                    min_plain: 0.0,
                    max_plain: 1.0,
                });
            }

            let target_unit = match vst3_id_to_unified.get(&param.unit_id).copied() {
                Some(u) => u,
                None => match config.orphan_policy {
                    OrphanPolicy::Reject => {
                        return Err(ParamUnitTreeError::OrphanParamRejected {
                            param_desc: format!("VST3 参数 {}（{}）", param.param_id, param.title),
                            missing_unit: format!("VST3 单元 {}", param.unit_id),
                        });
                    }
                    OrphanPolicy::AttachToRoot => builder.root_unit_id,
                    OrphanPolicy::AttachToQuarantineUnit => builder.ensure_quarantine_unit()?,
                },
            };

            let effective_scale =
                if param.step_count == 1 && matches!(param.scale, ValueScaleKind::Linear) {
                    ValueScaleKind::Boolean
                } else if param.step_count > 1 && matches!(param.scale, ValueScaleKind::Linear) {
                    ValueScaleKind::Stepped {
                        step_count: param.step_count,
                    }
                } else {
                    param.scale
                };

            let prelim_range = ParamValueRange {
                min_plain: param.min_plain,
                max_plain: param.max_plain,
                default_plain: param.min_plain,
                scale: effective_scale,
                unit_kind: param.unit_kind,
                unit_label: param.units.clone(),
                enum_labels: param.enum_labels.clone(),
            };
            prelim_range.validate(&param.title)?;
            let default_plain = prelim_range.normalized_to_plain(param.default_normalized)?;
            let value_range = ParamValueRange {
                default_plain,
                ..prelim_range
            };
            value_range.validate(&param.title)?;

            let mut flags = param.flags;
            if param.step_count >= 1 {
                flags.stepped = true;
            }

            let seg = sanitize_segment(&param.title, &format!("param_{}", param.param_id))?;
            let short_name = if param.short_title.trim().is_empty() {
                param.title.trim().to_string()
            } else {
                param.short_title.trim().to_string()
            };

            builder.add_param(
                target_unit,
                NativeParamKey::Vst3 {
                    param_id: param.param_id,
                },
                &seg,
                param.title.trim().to_string(),
                short_name,
                value_range,
                flags,
            )?;
        }

        builder.finish()
    }

    pub fn build_from_clap(
        manifest: &ClapPluginParamManifest,
        config: &TreeMappingConfig,
    ) -> Result<Self, ParamUnitTreeError> {
        config.validate()?;
        require_non_empty(&manifest.plugin_id, "CLAP 插件标识")?;
        require_non_empty(&manifest.plugin_name, "CLAP 插件名称")?;

        let mut builder = TreeBuilder::new(
            PluginFormat::Clap,
            manifest.plugin_id.clone(),
            manifest.plugin_name.clone(),
            ROOT_UNIT_DEFAULT_LABEL.to_string(),
            NativeUnitKey::Clap {
                module_path: String::new(),
            },
            None,
            config.clone(),
        );

        let mut sorted_params: Vec<&ClapParamDescriptor> = manifest.params.iter().collect();
        sorted_params.sort_by_key(|p| p.param_id);

        for param in sorted_params {
            if !config.include_hidden_params && param.flags.hidden {
                continue;
            }
            if !config.include_deprecated_params && param.flags.deprecated {
                continue;
            }
            require_non_empty(&param.name, "CLAP 参数名称")?;

            let segments = parse_slash_module_path(&param.module_path)?;
            let mut current_unit = builder.root_unit_id;
            let mut accumulated_module = String::new();
            for segment in segments {
                if !accumulated_module.is_empty() {
                    accumulated_module.push('/');
                }
                accumulated_module.push_str(&segment);
                let native_key = NativeUnitKey::Clap {
                    module_path: accumulated_module.clone(),
                };
                if let Some(&existing_id) = builder.native_unit_index.get(&native_key) {
                    current_unit = existing_id;
                } else {
                    let clean_seg = sanitize_segment(&segment, "module")?;
                    current_unit = builder.add_unit(
                        current_unit,
                        &clean_seg,
                        segment,
                        native_key,
                        None,
                        &accumulated_module,
                    )?;
                }
            }

            let value_range = ParamValueRange {
                min_plain: param.min_value,
                max_plain: param.max_value,
                default_plain: param.default_value,
                scale: param.scale,
                unit_kind: param.unit_kind,
                unit_label: param.unit_label.clone(),
                enum_labels: param.enum_labels.clone(),
            };
            value_range.validate(&param.name)?;

            let seg = sanitize_segment(&param.name, &format!("param_{}", param.param_id))?;
            builder.add_param(
                current_unit,
                NativeParamKey::Clap {
                    param_id: param.param_id,
                },
                &seg,
                param.name.trim().to_string(),
                param.name.trim().to_string(),
                value_range,
                param.flags,
            )?;
        }

        builder.finish()
    }

    pub fn build_from_au(
        manifest: &AuPluginParamManifest,
        config: &TreeMappingConfig,
    ) -> Result<Self, ParamUnitTreeError> {
        config.validate()?;
        require_non_empty(&manifest.component_uid, "AU 组件标识")?;
        require_non_empty(&manifest.plugin_name, "AU 插件名称")?;

        let format = if manifest.is_v3 {
            PluginFormat::AuV3
        } else {
            PluginFormat::AuV2
        };

        let mut builder = TreeBuilder::new(
            format,
            manifest.component_uid.clone(),
            manifest.plugin_name.clone(),
            ROOT_UNIT_DEFAULT_LABEL.to_string(),
            NativeUnitKey::SyntheticRoot,
            None,
            config.clone(),
        );

        let mut clump_to_unit: BTreeMap<u32, UnifiedUnitId> = BTreeMap::new();
        let mut group_to_unit: BTreeMap<String, UnifiedUnitId> = BTreeMap::new();

        if manifest.is_v3 {
            let mut raw_groups: BTreeMap<String, &AuGroupNodeDescriptor> = BTreeMap::new();
            for group in &manifest.groups {
                require_non_empty(&group.identifier, "AUv3 参数组标识")?;
                if raw_groups.insert(group.identifier.clone(), group).is_some() {
                    return Err(ParamUnitTreeError::DuplicateNativeUnit {
                        unit_desc: format!("AUv3 参数组 {}", group.identifier),
                    });
                }
            }

            for (gid, gdesc) in &raw_groups {
                let mut visited = BTreeSet::new();
                visited.insert(gid.clone());
                let mut cur = gdesc.parent_identifier.clone();
                while let Some(parent_id) = cur {
                    if !visited.insert(parent_id.clone()) {
                        return Err(ParamUnitTreeError::UnitCycleDetected {
                            unit_desc: format!("AUv3 参数组 {}", gid),
                        });
                    }
                    match raw_groups.get(&parent_id) {
                        Some(parent_desc) => cur = parent_desc.parent_identifier.clone(),
                        None => match config.orphan_policy {
                            OrphanPolicy::Reject => {
                                return Err(ParamUnitTreeError::OrphanUnitRejected {
                                    unit_desc: format!("AUv3 参数组 {}", gid),
                                    missing_parent: format!("AUv3 参数组 {}", parent_id),
                                });
                            }
                            OrphanPolicy::AttachToRoot | OrphanPolicy::AttachToQuarantineUnit => {
                                break;
                            }
                        },
                    }
                }
            }

            let mut pending: BTreeSet<String> = raw_groups.keys().cloned().collect();
            while !pending.is_empty() {
                let mut progressed = false;
                let snapshot: Vec<String> = pending.iter().cloned().collect();
                for gid in snapshot {
                    let Some(gdesc) = raw_groups.get(&gid) else {
                        pending.remove(&gid);
                        continue;
                    };
                    let resolved_parent = match &gdesc.parent_identifier {
                        None => Some(builder.root_unit_id),
                        Some(pid) => {
                            if let Some(&u) = group_to_unit.get(pid) {
                                Some(u)
                            } else if !raw_groups.contains_key(pid) {
                                match config.orphan_policy {
                                    OrphanPolicy::AttachToRoot => Some(builder.root_unit_id),
                                    OrphanPolicy::AttachToQuarantineUnit => {
                                        Some(builder.ensure_quarantine_unit()?)
                                    }
                                    OrphanPolicy::Reject => {
                                        return Err(ParamUnitTreeError::OrphanUnitRejected {
                                            unit_desc: format!("AUv3 参数组 {}", gid),
                                            missing_parent: format!("AUv3 参数组 {}", pid),
                                        });
                                    }
                                }
                            } else {
                                None
                            }
                        }
                    };
                    if let Some(parent_u) = resolved_parent {
                        let seg = sanitize_segment(&gdesc.identifier, &gid)?;
                        let display = if gdesc.display_name.trim().is_empty() {
                            gdesc.identifier.clone()
                        } else {
                            gdesc.display_name.trim().to_string()
                        };
                        let native_key = NativeUnitKey::AuGroup {
                            group_path: gid.clone(),
                        };
                        let unified =
                            builder.add_unit(parent_u, &seg, display, native_key, None, &gid)?;
                        group_to_unit.insert(gid.clone(), unified);
                        pending.remove(&gid);
                        progressed = true;
                    }
                }
                if !progressed {
                    let stuck = pending.iter().next().cloned().unwrap_or_default();
                    return Err(ParamUnitTreeError::UnitCycleDetected {
                        unit_desc: format!("AUv3 参数组 {}", stuck),
                    });
                }
            }
        } else {
            let mut sorted_clumps: Vec<&AuClumpDescriptor> = manifest.clumps.iter().collect();
            sorted_clumps.sort_by_key(|c| c.clump_id);
            let mut seen_clumps = BTreeSet::new();
            for clump in sorted_clumps {
                if !seen_clumps.insert(clump.clump_id) {
                    return Err(ParamUnitTreeError::DuplicateNativeUnit {
                        unit_desc: format!("AUv2 分组 {}", clump.clump_id),
                    });
                }
                let seg = sanitize_segment(&clump.name, &format!("clump_{}", clump.clump_id))?;
                let display = if clump.name.trim().is_empty() {
                    format!("分组 {}", clump.clump_id)
                } else {
                    clump.name.trim().to_string()
                };
                let unified = builder.add_unit(
                    builder.root_unit_id,
                    &seg,
                    display,
                    NativeUnitKey::AuClump {
                        clump_id: clump.clump_id,
                    },
                    None,
                    &format!("c{}", clump.clump_id),
                )?;
                clump_to_unit.insert(clump.clump_id, unified);
            }
        }

        let mut sorted_params: Vec<&AuParamDescriptor> = manifest.params.iter().collect();
        sorted_params.sort_by_key(|p| (p.scope, p.element, p.address));

        for param in sorted_params {
            if !config.include_hidden_params && param.flags.hidden {
                continue;
            }
            if !config.include_deprecated_params && param.flags.deprecated {
                continue;
            }
            require_non_empty(&param.display_name, "AU 参数名称")?;

            let target_unit = if manifest.is_v3 {
                match &param.group_identifier {
                    None => builder.root_unit_id,
                    Some(gid) => match group_to_unit.get(gid).copied() {
                        Some(u) => u,
                        None => match config.orphan_policy {
                            OrphanPolicy::Reject => {
                                return Err(ParamUnitTreeError::OrphanParamRejected {
                                    param_desc: format!(
                                        "AUv3 参数 {}（{}）",
                                        param.address, param.display_name
                                    ),
                                    missing_unit: format!("AUv3 参数组 {}", gid),
                                });
                            }
                            OrphanPolicy::AttachToRoot => builder.root_unit_id,
                            OrphanPolicy::AttachToQuarantineUnit => {
                                builder.ensure_quarantine_unit()?
                            }
                        },
                    },
                }
            } else {
                match param.clump_id {
                    None => builder.root_unit_id,
                    Some(cid) => match clump_to_unit.get(&cid).copied() {
                        Some(u) => u,
                        None => match config.orphan_policy {
                            OrphanPolicy::Reject => {
                                return Err(ParamUnitTreeError::OrphanParamRejected {
                                    param_desc: format!(
                                        "AUv2 参数 {}（{}）",
                                        param.address, param.display_name
                                    ),
                                    missing_unit: format!("AUv2 分组 {}", cid),
                                });
                            }
                            OrphanPolicy::AttachToRoot => builder.root_unit_id,
                            OrphanPolicy::AttachToQuarantineUnit => {
                                builder.ensure_quarantine_unit()?
                            }
                        },
                    },
                }
            };

            let value_range = ParamValueRange {
                min_plain: param.min_value,
                max_plain: param.max_value,
                default_plain: param.default_value,
                scale: param.scale,
                unit_kind: param.unit_kind,
                unit_label: param.unit_label.clone(),
                enum_labels: param.enum_labels.clone(),
            };
            value_range.validate(&param.display_name)?;

            let seg_source = if param.identifier.trim().is_empty() {
                &param.display_name
            } else {
                &param.identifier
            };
            let seg = sanitize_segment(seg_source, &format!("addr_{}", param.address))?;

            builder.add_param(
                target_unit,
                NativeParamKey::Au {
                    address: param.address,
                    scope: param.scope,
                    element: param.element,
                },
                &seg,
                param.display_name.trim().to_string(),
                param.display_name.trim().to_string(),
                value_range,
                param.flags,
            )?;
        }

        builder.finish()
    }

    pub fn get_unit(&self, unit_id: UnifiedUnitId) -> Result<&UnifiedUnitNode, ParamUnitTreeError> {
        self.units
            .get(&unit_id)
            .ok_or(ParamUnitTreeError::UnitNotFound { unit_id })
    }

    pub fn get_param(
        &self,
        param_id: UnifiedParamId,
    ) -> Result<&UnifiedParamNode, ParamUnitTreeError> {
        self.params
            .get(&param_id)
            .ok_or(ParamUnitTreeError::ParamNotFound { param_id })
    }

    pub fn find_unit_by_path(&self, canonical_path: &str) -> Option<&UnifiedUnitNode> {
        self.unit_path_index
            .get(canonical_path)
            .and_then(|id| self.units.get(id))
    }

    pub fn find_param_by_path(&self, canonical_path: &str) -> Option<&UnifiedParamNode> {
        self.param_path_index
            .get(canonical_path)
            .and_then(|id| self.params.get(id))
    }

    pub fn find_param_by_native(&self, native_key: &NativeParamKey) -> Option<&UnifiedParamNode> {
        self.native_param_index
            .get(native_key)
            .and_then(|id| self.params.get(id))
    }

    pub fn breadcrumb_for_param(
        &self,
        param_id: UnifiedParamId,
    ) -> Result<Vec<String>, ParamUnitTreeError> {
        let param = self.get_param(param_id)?;
        let mut chain = Vec::new();
        chain.push(param.display_name.clone());
        let mut current = Some(param.unit_id);
        let mut guard = 0usize;
        while let Some(uid) = current {
            guard += 1;
            if guard > self.units.len() + 1 {
                return Err(ParamUnitTreeError::IntegrityViolation {
                    reason: "回溯参数面包屑时检测到异常环路".to_string(),
                });
            }
            let unit = self.get_unit(uid)?;
            chain.push(unit.display_name.clone());
            current = unit.parent_id;
        }
        chain.reverse();
        Ok(chain)
    }

    pub fn flatten_preorder(&self) -> Vec<FlattenedTreeEntry> {
        let mut entries = Vec::new();
        self.collect_preorder(self.root_unit_id, &mut entries);
        entries
    }

    fn collect_preorder(&self, unit_id: UnifiedUnitId, out: &mut Vec<FlattenedTreeEntry>) {
        let Some(unit) = self.units.get(&unit_id) else {
            return;
        };
        out.push(FlattenedTreeEntry {
            depth: unit.depth,
            unit_id: unit.id,
            param_id: None,
            canonical_path: unit.canonical_path.clone(),
            display_name: unit.display_name.clone(),
            is_unit: true,
        });
        for &pid in &unit.param_ids {
            if let Some(param) = self.params.get(&pid) {
                out.push(FlattenedTreeEntry {
                    depth: unit.depth + 1,
                    unit_id: unit.id,
                    param_id: Some(param.id),
                    canonical_path: param.canonical_path.clone(),
                    display_name: param.display_name.clone(),
                    is_unit: false,
                });
            }
        }
        for &child_id in &unit.child_unit_ids {
            self.collect_preorder(child_id, out);
        }
    }

    pub fn collect_subtree_unit_ids(
        &self,
        root_id: UnifiedUnitId,
    ) -> Result<BTreeSet<UnifiedUnitId>, ParamUnitTreeError> {
        let _ = self.get_unit(root_id)?;
        let mut result = BTreeSet::new();
        let mut stack = vec![root_id];
        while let Some(uid) = stack.pop() {
            if result.insert(uid)
                && let Some(node) = self.units.get(&uid)
            {
                for &child in &node.child_unit_ids {
                    stack.push(child);
                }
            }
        }
        Ok(result)
    }

    pub fn query_params(
        &self,
        query: &ParamFilterQuery,
    ) -> Result<Vec<&UnifiedParamNode>, ParamUnitTreeError> {
        let allowed_units = match query.under_unit_id {
            Some(uid) => Some(self.collect_subtree_unit_ids(uid)?),
            None => None,
        };
        let needle_lower = query.name_contains.as_ref().map(|s| s.to_lowercase());
        let mut results = Vec::new();
        for param in self.params.values() {
            if let Some(ref set) = allowed_units
                && !set.contains(&param.unit_id)
            {
                continue;
            }
            if query.only_automatable && !param.flags.automatable {
                continue;
            }
            if query.only_modulatable && !param.flags.modulatable {
                continue;
            }
            if query.only_polyphonic_modulatable && !param.flags.supports_polyphonic_modulation() {
                continue;
            }
            if query.only_bypass && !param.flags.bypass {
                continue;
            }
            if query.exclude_hidden && param.flags.hidden {
                continue;
            }
            if query.exclude_read_only && param.flags.read_only {
                continue;
            }
            if let Some(ref needle) = needle_lower {
                let name_match = param.display_name.to_lowercase().contains(needle);
                let path_match = param.canonical_path.to_lowercase().contains(needle);
                if !name_match && !path_match {
                    continue;
                }
            }
            results.push(param);
        }
        results.sort_by(|a, b| a.canonical_path.cmp(&b.canonical_path));
        Ok(results)
    }

    pub fn audit(&self) -> Result<TreeAuditReport, ParamUnitTreeError> {
        let Some(root) = self.units.get(&self.root_unit_id) else {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: "树中缺少根单元节点".to_string(),
            });
        };
        if root.parent_id.is_some() || root.depth != 0 {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: "根单元节点必须无父节点且深度为 0".to_string(),
            });
        }

        let reachable = self.collect_subtree_unit_ids(self.root_unit_id)?;
        if reachable.len() != self.units.len() {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: format!(
                    "存在不可达孤立单元：总计 {} 个，根可达 {} 个",
                    self.units.len(),
                    reachable.len()
                ),
            });
        }

        if self.unit_path_index.len() != self.units.len() {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: "单元路径索引数量与单元表不一致".to_string(),
            });
        }
        if self.param_path_index.len() != self.params.len()
            || self.native_param_index.len() != self.params.len()
        {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: "参数索引数量与参数表不一致".to_string(),
            });
        }

        let mut empty_unit_count = 0usize;
        let mut max_observed_depth = 0usize;
        for unit in self.units.values() {
            if unit.depth > max_observed_depth {
                max_observed_depth = unit.depth;
            }
            if unit.id != self.root_unit_id
                && unit.child_unit_ids.is_empty()
                && unit.param_ids.is_empty()
            {
                empty_unit_count += 1;
            }
            if self.unit_path_index.get(&unit.canonical_path) != Some(&unit.id) {
                return Err(ParamUnitTreeError::IntegrityViolation {
                    reason: format!("单元路径索引与节点标识不匹配：{}", unit.canonical_path),
                });
            }
            for &pid in &unit.param_ids {
                let Some(p) = self.params.get(&pid) else {
                    return Err(ParamUnitTreeError::IntegrityViolation {
                        reason: format!("单元引用了不存在的参数 0x{:016x}", pid.0),
                    });
                };
                if p.unit_id != unit.id {
                    return Err(ParamUnitTreeError::IntegrityViolation {
                        reason: format!("参数「{}」反向归属单元不一致", p.canonical_path),
                    });
                }
            }
        }

        let mut bypass_param_count = 0usize;
        let mut automatable_param_count = 0usize;
        let mut poly_modulatable_param_count = 0usize;
        let mut warnings = Vec::new();

        for param in self.params.values() {
            if self.param_path_index.get(&param.canonical_path) != Some(&param.id) {
                return Err(ParamUnitTreeError::IntegrityViolation {
                    reason: format!("参数路径索引与参数标识不匹配：{}", param.canonical_path),
                });
            }
            if self.native_param_index.get(&param.native_key) != Some(&param.id) {
                return Err(ParamUnitTreeError::IntegrityViolation {
                    reason: format!("原生参数键索引与参数标识不匹配：{}", param.canonical_path),
                });
            }
            if param.flags.bypass {
                bypass_param_count += 1;
            }
            if param.flags.automatable {
                automatable_param_count += 1;
            }
            if param.flags.supports_polyphonic_modulation() {
                poly_modulatable_param_count += 1;
            }
            if param.flags.automatable && param.flags.read_only {
                warnings.push(TreeAuditWarning {
                    code: "AUTOMATABLE_READ_ONLY".to_string(),
                    message_zh: format!(
                        "参数「{}」同时标记为可自动化与只读，宿主应优先按只读处理",
                        param.canonical_path
                    ),
                });
            }
            if param.flags.non_real_time && param.flags.automatable {
                warnings.push(TreeAuditWarning {
                    code: "NON_RT_AUTOMATABLE".to_string(),
                    message_zh: format!(
                        "参数「{}」标记为非实时且可自动化，自动化写入可能触发音频卡顿",
                        param.canonical_path
                    ),
                });
            }
        }

        if bypass_param_count > 1 {
            warnings.push(TreeAuditWarning {
                code: "MULTIPLE_BYPASS_PARAMS".to_string(),
                message_zh: format!(
                    "检测到 {} 个旁通参数，建议仅保留单个主旁通参数",
                    bypass_param_count
                ),
            });
        }
        if empty_unit_count > 0 {
            warnings.push(TreeAuditWarning {
                code: "EMPTY_UNITS_PRESENT".to_string(),
                message_zh: format!(
                    "树中存在 {} 个空单元，可启用空单元裁剪配置以精简宿主视图",
                    empty_unit_count
                ),
            });
        }

        let recomputed = self.compute_fingerprint();
        if recomputed != self.fingerprint {
            return Err(ParamUnitTreeError::IntegrityViolation {
                reason: format!(
                    "树校验指纹不匹配：记录值 0x{:016x}，重算值 0x{:016x}",
                    self.fingerprint, recomputed
                ),
            });
        }

        Ok(TreeAuditReport {
            schema_version: self.schema_version,
            format: self.format,
            plugin_uid: self.plugin_uid.clone(),
            unit_count: self.units.len(),
            param_count: self.params.len(),
            empty_unit_count,
            max_observed_depth,
            bypass_param_count,
            automatable_param_count,
            poly_modulatable_param_count,
            fingerprint: self.fingerprint,
            warnings,
        })
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u32(self.schema_version);
        hasher.write_u8(self.format.tag_byte());
        hasher.write_str(&self.plugin_uid);
        hasher.write_str(&self.plugin_name);
        hasher.write_u64(self.root_unit_id.0);
        for unit in self.units.values() {
            hasher.write_u64(unit.id.0);
            hasher.write_u64(unit.parent_id.map(|p| p.0).unwrap_or(0));
            hasher.write_u64(unit.depth as u64);
            hasher.write_str(&unit.canonical_path);
            hasher.write_str(&unit.display_name);
            hasher.write_u32(unit.program_list_id.unwrap_or(-1) as u32);
        }
        for param in self.params.values() {
            hasher.write_u64(param.id.0);
            hasher.write_u64(param.unit_id.0);
            hasher.write_str(&param.native_key.format_token());
            hasher.write_str(&param.canonical_path);
            hasher.write_str(&param.display_name);
            hasher.write_f64(param.value_range.min_plain);
            hasher.write_f64(param.value_range.max_plain);
            hasher.write_f64(param.value_range.default_plain);
            let (scale_tag, scale_aux) = param.value_range.scale.tag_and_aux();
            hasher.write_u8(scale_tag);
            hasher.write_u32(scale_aux);
            hasher.write_u8(param.value_range.unit_kind.tag_byte());
            hasher.write_u32(param.flags.pack_bits());
        }
        hasher.finish()
    }
}

pub fn diff_trees(source: &UnifiedParamUnitTree, target: &UnifiedParamUnitTree) -> TreeDiffReport {
    let mut unchanged_param_ids = BTreeSet::new();
    let mut migrated_params = Vec::new();
    let mut matched_target_ids = BTreeSet::new();
    let mut removed_param_ids = BTreeSet::new();

    for src_param in source.params.values() {
        let matched = target
            .find_param_by_native(&src_param.native_key)
            .or_else(|| target.find_param_by_path(&src_param.canonical_path));

        match matched {
            Some(dst_param) => {
                matched_target_ids.insert(dst_param.id);
                let path_changed = src_param.canonical_path != dst_param.canonical_path;
                let range_changed = (src_param.value_range.min_plain
                    - dst_param.value_range.min_plain)
                    .abs()
                    > 1e-12
                    || (src_param.value_range.max_plain - dst_param.value_range.max_plain).abs()
                        > 1e-12;
                let scale_changed = src_param.value_range.scale != dst_param.value_range.scale;

                if !path_changed && !range_changed && !scale_changed && src_param.id == dst_param.id
                {
                    unchanged_param_ids.insert(src_param.id);
                } else {
                    let mut notes = Vec::new();
                    if path_changed {
                        notes.push("单元路径已迁移");
                    }
                    if range_changed {
                        notes.push("物理值域已变更，需重映射自动化曲线");
                    }
                    if scale_changed {
                        notes.push("值刻度曲线已变更，需重新采样");
                    }
                    if notes.is_empty() {
                        notes.push("统一标识已更新");
                    }
                    migrated_params.push(ParamMigrationRecord {
                        source_param_id: src_param.id,
                        target_param_id: dst_param.id,
                        native_key: dst_param.native_key.clone(),
                        old_path: src_param.canonical_path.clone(),
                        new_path: dst_param.canonical_path.clone(),
                        range_changed,
                        scale_changed,
                        compatibility_note_zh: notes.join("；"),
                    });
                }
            }
            None => {
                removed_param_ids.insert(src_param.id);
            }
        }
    }

    let mut added_param_ids = BTreeSet::new();
    for dst_id in target.params.keys() {
        if !matched_target_ids.contains(dst_id) {
            added_param_ids.insert(*dst_id);
        }
    }

    migrated_params.sort_by(|a, b| a.new_path.cmp(&b.new_path));

    TreeDiffReport {
        unchanged_param_ids,
        migrated_params,
        added_param_ids,
        removed_param_ids,
        source_fingerprint: source.fingerprint,
        target_fingerprint: target.fingerprint,
    }
}

pub fn build_automation_remap_plan(
    source: &UnifiedParamUnitTree,
    target: &UnifiedParamUnitTree,
) -> AutomationRemapPlan {
    let diff = diff_trees(source, target);
    let mut entries = BTreeMap::new();

    for &pid in &diff.unchanged_param_ids {
        if let (Some(src), Some(dst)) = (source.params.get(&pid), target.params.get(&pid)) {
            entries.insert(
                pid,
                AutomationRemapEntry {
                    source_param_id: src.id,
                    target_param_id: dst.id,
                    source_range: src.value_range.clone(),
                    target_range: dst.value_range.clone(),
                    requires_value_rescaling: false,
                    warning_zh: None,
                },
            );
        }
    }

    for rec in &diff.migrated_params {
        if let (Some(src), Some(dst)) = (
            source.params.get(&rec.source_param_id),
            target.params.get(&rec.target_param_id),
        ) {
            let requires_rescaling = rec.range_changed || rec.scale_changed;
            let warning_zh = if !dst.flags.automatable && src.flags.automatable {
                Some(format!(
                    "目标参数「{}」已不可自动化，迁移后曲线将被冻结",
                    dst.canonical_path
                ))
            } else if requires_rescaling {
                Some(rec.compatibility_note_zh.clone())
            } else {
                None
            };
            entries.insert(
                src.id,
                AutomationRemapEntry {
                    source_param_id: src.id,
                    target_param_id: dst.id,
                    source_range: src.value_range.clone(),
                    target_range: dst.value_range.clone(),
                    requires_value_rescaling: requires_rescaling,
                    warning_zh,
                },
            );
        }
    }

    AutomationRemapPlan {
        entries,
        orphaned_source_params: diff.removed_param_ids,
    }
}

struct TreeBuilder {
    format: PluginFormat,
    plugin_uid: String,
    plugin_name: String,
    root_unit_id: UnifiedUnitId,
    quarantine_unit_id: Option<UnifiedUnitId>,
    config: TreeMappingConfig,
    units: BTreeMap<UnifiedUnitId, UnifiedUnitNode>,
    params: BTreeMap<UnifiedParamId, UnifiedParamNode>,
    unit_path_index: BTreeMap<String, UnifiedUnitId>,
    param_path_index: BTreeMap<String, UnifiedParamId>,
    native_param_index: BTreeMap<NativeParamKey, UnifiedParamId>,
    native_unit_index: BTreeMap<NativeUnitKey, UnifiedUnitId>,
}

impl TreeBuilder {
    fn new(
        format: PluginFormat,
        plugin_uid: String,
        plugin_name: String,
        root_display_name: String,
        root_native_key: NativeUnitKey,
        root_program_list_id: Option<i32>,
        config: TreeMappingConfig,
    ) -> Self {
        let root_id = compute_unit_id(format, &plugin_uid, ROOT_PATH_CANONICAL);
        let root_node = UnifiedUnitNode {
            id: root_id,
            parent_id: None,
            depth: 0,
            segment_name: String::new(),
            display_name: root_display_name,
            canonical_path: ROOT_PATH_CANONICAL.to_string(),
            native_key: root_native_key.clone(),
            program_list_id: root_program_list_id,
            child_unit_ids: Vec::new(),
            param_ids: Vec::new(),
        };
        let mut units = BTreeMap::new();
        units.insert(root_id, root_node);
        let mut unit_path_index = BTreeMap::new();
        unit_path_index.insert(ROOT_PATH_CANONICAL.to_string(), root_id);
        let mut native_unit_index = BTreeMap::new();
        native_unit_index.insert(root_native_key, root_id);

        Self {
            format,
            plugin_uid,
            plugin_name,
            root_unit_id: root_id,
            quarantine_unit_id: None,
            config,
            units,
            params: BTreeMap::new(),
            unit_path_index,
            param_path_index: BTreeMap::new(),
            native_param_index: BTreeMap::new(),
            native_unit_index,
        }
    }

    fn ensure_quarantine_unit(&mut self) -> Result<UnifiedUnitId, ParamUnitTreeError> {
        if let Some(id) = self.quarantine_unit_id {
            return Ok(id);
        }
        let id = self.add_unit(
            self.root_unit_id,
            QUARANTINE_UNIT_SEGMENT,
            QUARANTINE_UNIT_LABEL.to_string(),
            NativeUnitKey::SyntheticQuarantine,
            None,
            "quarantine",
        )?;
        self.quarantine_unit_id = Some(id);
        Ok(id)
    }

    fn add_unit(
        &mut self,
        parent_id: UnifiedUnitId,
        raw_segment: &str,
        display_name: String,
        native_key: NativeUnitKey,
        program_list_id: Option<i32>,
        native_disambiguator: &str,
    ) -> Result<UnifiedUnitId, ParamUnitTreeError> {
        if self.units.len() >= self.config.max_units {
            return Err(ParamUnitTreeError::UnitLimitExceeded {
                count: self.units.len() + 1,
                max_units: self.config.max_units,
            });
        }
        if self.native_unit_index.contains_key(&native_key) {
            return Err(ParamUnitTreeError::DuplicateNativeUnit {
                unit_desc: display_name,
            });
        }
        let (parent_path, parent_depth) = {
            let parent = self
                .units
                .get(&parent_id)
                .ok_or(ParamUnitTreeError::UnitNotFound { unit_id: parent_id })?;
            (parent.canonical_path.clone(), parent.depth)
        };
        let depth = parent_depth + 1;
        if depth > self.config.max_depth {
            return Err(ParamUnitTreeError::MaxDepthExceeded {
                path: join_canonical_path(&parent_path, raw_segment),
                depth,
                max_depth: self.config.max_depth,
            });
        }

        let (final_segment, canonical_path) =
            self.resolve_unique_unit_path(&parent_path, raw_segment, native_disambiguator)?;

        let id = compute_unit_id(self.format, &self.plugin_uid, &canonical_path);
        if let Some(existing) = self.units.get(&id) {
            return Err(ParamUnitTreeError::UnifiedIdCollision {
                id: id.0,
                existing_path: existing.canonical_path.clone(),
                incoming_path: canonical_path,
            });
        }

        let node = UnifiedUnitNode {
            id,
            parent_id: Some(parent_id),
            depth,
            segment_name: final_segment,
            display_name,
            canonical_path: canonical_path.clone(),
            native_key: native_key.clone(),
            program_list_id,
            child_unit_ids: Vec::new(),
            param_ids: Vec::new(),
        };
        self.units.insert(id, node);
        if let Some(parent) = self.units.get_mut(&parent_id) {
            parent.child_unit_ids.push(id);
        }
        self.unit_path_index.insert(canonical_path, id);
        self.native_unit_index.insert(native_key, id);
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    fn add_param(
        &mut self,
        unit_id: UnifiedUnitId,
        native_key: NativeParamKey,
        raw_segment: &str,
        display_name: String,
        short_name: String,
        value_range: ParamValueRange,
        flags: ParamCapabilityFlags,
    ) -> Result<UnifiedParamId, ParamUnitTreeError> {
        if self.params.len() >= self.config.max_params {
            return Err(ParamUnitTreeError::ParamLimitExceeded {
                count: self.params.len() + 1,
                max_params: self.config.max_params,
            });
        }
        if self.native_param_index.contains_key(&native_key) {
            return Err(ParamUnitTreeError::DuplicateNativeParam {
                param_desc: format!("{}（{}）", display_name, native_key.format_token()),
            });
        }
        let unit_path = {
            let unit = self
                .units
                .get(&unit_id)
                .ok_or(ParamUnitTreeError::UnitNotFound { unit_id })?;
            unit.canonical_path.clone()
        };

        let token = native_key.format_token();
        let (final_segment, canonical_path) =
            self.resolve_unique_param_path(&unit_path, raw_segment, &token)?;

        let id = compute_param_id(self.format, &self.plugin_uid, &native_key, &canonical_path);
        if let Some(existing) = self.params.get(&id) {
            return Err(ParamUnitTreeError::UnifiedIdCollision {
                id: id.0,
                existing_path: existing.canonical_path.clone(),
                incoming_path: canonical_path,
            });
        }

        let node = UnifiedParamNode {
            id,
            unit_id,
            native_key: native_key.clone(),
            segment_name: final_segment,
            display_name,
            short_name,
            canonical_path: canonical_path.clone(),
            value_range,
            flags,
        };
        self.params.insert(id, node);
        if let Some(unit) = self.units.get_mut(&unit_id) {
            unit.param_ids.push(id);
        }
        self.param_path_index.insert(canonical_path, id);
        self.native_param_index.insert(native_key, id);
        Ok(id)
    }

    fn resolve_unique_unit_path(
        &self,
        parent_path: &str,
        raw_segment: &str,
        native_disambiguator: &str,
    ) -> Result<(String, String), ParamUnitTreeError> {
        let candidate = join_canonical_path(parent_path, raw_segment);
        if !self.unit_path_index.contains_key(&candidate) {
            return Ok((raw_segment.to_string(), candidate));
        }
        match self.config.disambiguation {
            DisambiguationPolicy::Reject => {
                Err(ParamUnitTreeError::DuplicateCanonicalPath { path: candidate })
            }
            DisambiguationPolicy::AppendNativeKey => {
                let seg = format!("{}__{}", raw_segment, native_disambiguator);
                let path = join_canonical_path(parent_path, &seg);
                if self.unit_path_index.contains_key(&path) {
                    return Err(ParamUnitTreeError::DuplicateCanonicalPath { path });
                }
                Ok((seg, path))
            }
            DisambiguationPolicy::AppendSequence => {
                let mut seq = 2u32;
                loop {
                    let seg = format!("{}_{}", raw_segment, seq);
                    let path = join_canonical_path(parent_path, &seg);
                    if !self.unit_path_index.contains_key(&path) {
                        return Ok((seg, path));
                    }
                    seq = seq.saturating_add(1);
                }
            }
        }
    }

    fn resolve_unique_param_path(
        &self,
        unit_path: &str,
        raw_segment: &str,
        native_token: &str,
    ) -> Result<(String, String), ParamUnitTreeError> {
        let candidate = join_canonical_path(unit_path, raw_segment);
        if !self.param_path_index.contains_key(&candidate) {
            return Ok((raw_segment.to_string(), candidate));
        }
        match self.config.disambiguation {
            DisambiguationPolicy::Reject => {
                Err(ParamUnitTreeError::DuplicateCanonicalPath { path: candidate })
            }
            DisambiguationPolicy::AppendNativeKey => {
                let seg = format!("{}__{}", raw_segment, native_token);
                let path = join_canonical_path(unit_path, &seg);
                if self.param_path_index.contains_key(&path) {
                    return Err(ParamUnitTreeError::DuplicateCanonicalPath { path });
                }
                Ok((seg, path))
            }
            DisambiguationPolicy::AppendSequence => {
                let mut seq = 2u32;
                loop {
                    let seg = format!("{}_{}", raw_segment, seq);
                    let path = join_canonical_path(unit_path, &seg);
                    if !self.param_path_index.contains_key(&path) {
                        return Ok((seg, path));
                    }
                    seq = seq.saturating_add(1);
                }
            }
        }
    }

    fn prune_empty_units(&mut self) {
        loop {
            let mut to_remove = Vec::new();
            for (&uid, node) in &self.units {
                if uid != self.root_unit_id
                    && node.child_unit_ids.is_empty()
                    && node.param_ids.is_empty()
                {
                    to_remove.push(uid);
                }
            }
            if to_remove.is_empty() {
                break;
            }
            for uid in to_remove {
                if let Some(removed) = self.units.remove(&uid) {
                    self.unit_path_index.remove(&removed.canonical_path);
                    self.native_unit_index.remove(&removed.native_key);
                    if let Some(pid) = removed.parent_id
                        && let Some(parent) = self.units.get_mut(&pid)
                    {
                        parent.child_unit_ids.retain(|&c| c != uid);
                    }
                }
            }
        }
    }

    fn sort_children_deterministically(&mut self) {
        let unit_paths: BTreeMap<UnifiedUnitId, String> = self
            .units
            .iter()
            .map(|(&id, node)| (id, node.canonical_path.clone()))
            .collect();
        let param_paths: BTreeMap<UnifiedParamId, String> = self
            .params
            .iter()
            .map(|(&id, node)| (id, node.canonical_path.clone()))
            .collect();

        for node in self.units.values_mut() {
            node.child_unit_ids.sort_by(|a, b| {
                let pa = unit_paths.get(a).map(String::as_str).unwrap_or("");
                let pb = unit_paths.get(b).map(String::as_str).unwrap_or("");
                pa.cmp(pb).then_with(|| a.cmp(b))
            });
            node.param_ids.sort_by(|a, b| {
                let pa = param_paths.get(a).map(String::as_str).unwrap_or("");
                let pb = param_paths.get(b).map(String::as_str).unwrap_or("");
                pa.cmp(pb).then_with(|| a.cmp(b))
            });
        }
    }

    fn finish(mut self) -> Result<UnifiedParamUnitTree, ParamUnitTreeError> {
        if self.config.prune_empty_units {
            self.prune_empty_units();
        }
        self.sort_children_deterministically();
        let mut tree = UnifiedParamUnitTree {
            schema_version: SCHEMA_VERSION,
            format: self.format,
            plugin_uid: self.plugin_uid,
            plugin_name: self.plugin_name,
            root_unit_id: self.root_unit_id,
            units: self.units,
            params: self.params,
            unit_path_index: self.unit_path_index,
            param_path_index: self.param_path_index,
            native_param_index: self.native_param_index,
            native_unit_index: self.native_unit_index,
            fingerprint: 0,
        };
        tree.fingerprint = tree.compute_fingerprint();
        let _ = tree.audit()?;
        Ok(tree)
    }
}

fn require_non_empty(value: &str, field_name: &str) -> Result<(), ParamUnitTreeError> {
    if value.trim().is_empty() {
        return Err(ParamUnitTreeError::EmptyIdentifier {
            field_name: field_name.to_string(),
        });
    }
    Ok(())
}

fn parse_slash_module_path(raw: &str) -> Result<Vec<String>, ParamUnitTreeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let mut segments = Vec::new();
    for part in trimmed.split('/') {
        let seg = part.trim();
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." {
            return Err(ParamUnitTreeError::InvalidPathSegment {
                raw_path: raw.to_string(),
                reason: "不允许包含相对路径段「.」或「..」".to_string(),
            });
        }
        if seg.chars().any(|c| c.is_control()) {
            return Err(ParamUnitTreeError::InvalidPathSegment {
                raw_path: raw.to_string(),
                reason: "不允许包含控制字符".to_string(),
            });
        }
        segments.push(seg.to_string());
    }
    Ok(segments)
}

fn sanitize_segment(raw: &str, fallback: &str) -> Result<String, ParamUnitTreeError> {
    let trimmed = raw.trim();
    if trimmed == "." || trimmed == ".." {
        return Err(ParamUnitTreeError::InvalidPathSegment {
            raw_path: raw.to_string(),
            reason: "节点段名不能为「.」或「..」".to_string(),
        });
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(ParamUnitTreeError::InvalidPathSegment {
            raw_path: raw.to_string(),
            reason: "节点段名不能包含控制字符".to_string(),
        });
    }
    let mut out = String::new();
    let mut last_was_sep = false;
    for ch in trimmed.chars() {
        if ch == '/' || ch == '\\' {
            if !last_was_sep && !out.is_empty() {
                out.push('_');
                last_was_sep = true;
            }
        } else if ch.is_whitespace() {
            if !last_was_sep && !out.is_empty() {
                out.push('_');
                last_was_sep = true;
            }
        } else {
            out.push(ch);
            last_was_sep = false;
        }
    }
    let cleaned = out.trim_matches('_').to_string();
    if cleaned.is_empty() {
        Ok(fallback.to_string())
    } else {
        Ok(cleaned)
    }
}

fn join_canonical_path(parent: &str, segment: &str) -> String {
    if parent == ROOT_PATH_CANONICAL {
        format!("/{}", segment)
    } else {
        format!("{}/{}", parent, segment)
    }
}

fn compute_unit_id(format: PluginFormat, plugin_uid: &str, canonical_path: &str) -> UnifiedUnitId {
    let mut hasher = Fnv1a64::new();
    hasher.write_str("UNIFIED_UNIT_V1");
    hasher.write_u8(format.tag_byte());
    hasher.write_str(plugin_uid);
    hasher.write_str(canonical_path);
    UnifiedUnitId(hasher.finish())
}

fn compute_param_id(
    format: PluginFormat,
    plugin_uid: &str,
    native_key: &NativeParamKey,
    canonical_path: &str,
) -> UnifiedParamId {
    let mut hasher = Fnv1a64::new();
    hasher.write_str("UNIFIED_PARAM_V1");
    hasher.write_u8(format.tag_byte());
    hasher.write_str(plugin_uid);
    hasher.write_str(&native_key.format_token());
    hasher.write_str(canonical_path);
    UnifiedParamId(hasher.finish())
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_f64(&mut self, v: f64) {
        let canonical = if v == 0.0 { 0.0f64 } else { v };
        self.write_bytes(&canonical.to_bits().to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
