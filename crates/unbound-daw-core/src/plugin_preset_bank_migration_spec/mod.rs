use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_BANK_PRESETS: usize = 256;
const MAX_PARAMS_PER_PRESET: usize = 256;
const MAX_MIGRATION_RULES: usize = 512;
const MAX_SNAPSHOTS_DEFAULT: usize = 32;
const MAX_ID_LEN: usize = 96;
const MAX_NAME_LEN: usize = 128;
const MAX_CATEGORY_LEN: usize = 64;
const MAX_TAGS_PER_PRESET: usize = 32;
const MAX_MACROS_PER_PRESET: usize = 16;
const MAX_CHAIN_STEPS: usize = 32;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_FLOAT_EPSILON: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetBankError {
    InvalidIdentifier { field: &'static str },
    TextTooLong { field: &'static str, max: usize },
    InvalidVersionRange,
    IncompatiblePluginId,
    LimitExceeded { item: &'static str, max: usize },
    DuplicateRule { param_id: String },
    InvalidParamSpec { param_id: String },
    InvalidParamValue { param_id: String },
    MissingRequiredParam { preset_id: String, param_id: String },
    DisallowedLossyDrop { param_id: String },
    DisallowedOutOfRange { preset_id: String, param_id: String },
    TargetParamUnknown { param_id: String },
    ChecksumMismatch { recorded: u64, actual: u64 },
    SnapshotNotFound { snapshot_id: String },
    SnapshotDuplicate { snapshot_id: String },
    InvalidSnapshotCapacity,
    EmptyMigrationChain,
    NonContiguousChain,
    InvalidTolerance,
}

impl fmt::Display for PresetBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field } => {
                write!(f, "标识符字段非法：{field}")
            }
            Self::TextTooLong { field, max } => {
                write!(f, "文本字段超出长度上限：{field}，最多 {max} 字节")
            }
            Self::InvalidVersionRange => {
                write!(f, "迁移版本范围无效，目标版本必须高于源版本")
            }
            Self::IncompatiblePluginId => {
                write!(f, "预设库与迁移计划的插件标识不一致")
            }
            Self::LimitExceeded { item, max } => {
                write!(f, "数量超出规范上限：{item}，最多允许 {max} 项")
            }
            Self::DuplicateRule { param_id } => {
                write!(f, "存在重复的参数映射规则：{param_id}")
            }
            Self::InvalidParamSpec { param_id } => {
                write!(f, "参数定义非法：{param_id}")
            }
            Self::InvalidParamValue { param_id } => {
                write!(f, "参数值非法或非有限数值：{param_id}")
            }
            Self::MissingRequiredParam {
                preset_id,
                param_id,
            } => {
                write!(f, "预设「{preset_id}」缺少目标必需参数：{param_id}")
            }
            Self::DisallowedLossyDrop { param_id } => {
                write!(f, "当前策略禁止丢弃旧参数：{param_id}")
            }
            Self::DisallowedOutOfRange {
                preset_id,
                param_id,
            } => {
                write!(f, "预设「{preset_id}」参数越界且禁止截断：{param_id}")
            }
            Self::TargetParamUnknown { param_id } => {
                write!(f, "映射目标参数未在目标架构中定义：{param_id}")
            }
            Self::ChecksumMismatch { recorded, actual } => {
                write!(
                    f,
                    "校验和不匹配，记录值 {recorded:#018x}，实际值 {actual:#018x}"
                )
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到指定的回滚快照：{snapshot_id}")
            }
            Self::SnapshotDuplicate { snapshot_id } => {
                write!(f, "回滚快照标识已存在：{snapshot_id}")
            }
            Self::InvalidSnapshotCapacity => {
                write!(f, "回滚快照仓库容量必须大于零且不超过上限")
            }
            Self::EmptyMigrationChain => {
                write!(f, "迁移链不能为空")
            }
            Self::NonContiguousChain => {
                write!(f, "迁移链相邻步骤的版本不连续或插件标识不一致")
            }
            Self::InvalidTolerance => {
                write!(f, "差异比较容差必须为非负有限数值")
            }
        }
    }
}

impl Error for PresetBankError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankSchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl BankSchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_same_major(self, other: Self) -> bool {
        self.major == other.major
    }

    pub fn requires_migration_to(self, target: Self) -> bool {
        self < target
    }

    pub fn is_downgrade_to(self, target: Self) -> bool {
        self > target
    }
}

impl fmt::Display for BankSchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ParamCurve {
    Linear,
    Logarithmic,
    Exponential,
    Stepped { steps: u16 },
    Boolean,
}

impl ParamCurve {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Stepped { steps } => steps >= 2,
            Self::Linear | Self::Logarithmic | Self::Exponential | Self::Boolean => true,
        }
    }

    pub fn apply_forward(self, normalized: f64) -> f64 {
        let x = normalized.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Logarithmic => {
                let base = 10.0_f64;
                ((1.0 + x * (base - 1.0)).log10()).clamp(0.0, 1.0)
            }
            Self::Exponential => (x * x).clamp(0.0, 1.0),
            Self::Stepped { steps } => {
                let denom = f64::from(steps.saturating_sub(1).max(1));
                ((x * denom).round() / denom).clamp(0.0, 1.0)
            }
            Self::Boolean => {
                if x >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn apply_inverse(self, curved: f64) -> f64 {
        let y = curved.clamp(0.0, 1.0);
        match self {
            Self::Linear => y,
            Self::Logarithmic => {
                let base = 10.0_f64;
                ((base.powf(y) - 1.0) / (base - 1.0)).clamp(0.0, 1.0)
            }
            Self::Exponential => y.sqrt().clamp(0.0, 1.0),
            Self::Stepped { steps } => {
                let denom = f64::from(steps.saturating_sub(1).max(1));
                ((y * denom).round() / denom).clamp(0.0, 1.0)
            }
            Self::Boolean => {
                if y >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpec {
    pub param_id: String,
    pub display_name: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub curve: ParamCurve,
    pub unit_label: String,
    pub required: bool,
}

impl ParamSpec {
    pub fn validate(&self) -> Result<(), PresetBankError> {
        validate_identifier(&self.param_id, "参数标识")?;
        validate_text_len(&self.display_name, "参数名称", MAX_NAME_LEN)?;
        validate_text_len(&self.unit_label, "参数单位", MAX_CATEGORY_LEN)?;
        if !self.curve.is_valid()
            || !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
            || self.min_value >= self.max_value
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(PresetBankError::InvalidParamSpec {
                param_id: self.param_id.clone(),
            });
        }
        Ok(())
    }

    pub fn normalize(&self, raw_value: f64) -> Result<f64, PresetBankError> {
        self.validate()?;
        if !raw_value.is_finite() {
            return Err(PresetBankError::InvalidParamValue {
                param_id: self.param_id.clone(),
            });
        }
        let span = self.max_value - self.min_value;
        let ratio = (raw_value - self.min_value) / span;
        Ok(self.curve.apply_forward(ratio))
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, PresetBankError> {
        self.validate()?;
        if !normalized.is_finite() {
            return Err(PresetBankError::InvalidParamValue {
                param_id: self.param_id.clone(),
            });
        }
        let linear = self.curve.apply_inverse(normalized);
        Ok(self.min_value + linear * (self.max_value - self.min_value))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamMappingKind {
    Identity,
    Rename {
        target_id: String,
    },
    Rescale {
        target_id: String,
        source_min: f64,
        source_max: f64,
        target_min: f64,
        target_max: f64,
        clamp: bool,
    },
    CurveTransform {
        target_id: String,
        source_curve: ParamCurve,
        target_curve: ParamCurve,
    },
    ConstantDefault {
        target_id: String,
        value: f64,
    },
    DeprecatedDrop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamMappingRule {
    pub source_id: String,
    pub kind: ParamMappingKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetEntry {
    pub preset_id: String,
    pub name: String,
    pub category: String,
    pub author: String,
    pub params: BTreeMap<String, f64>,
    pub tags: BTreeSet<String>,
    pub macro_assignments: BTreeMap<u8, String>,
    pub locked: bool,
}

impl PresetEntry {
    pub fn validate(&self) -> Result<(), PresetBankError> {
        validate_identifier(&self.preset_id, "预设标识")?;
        validate_text_len(&self.name, "预设名称", MAX_NAME_LEN)?;
        validate_text_len(&self.category, "预设分类", MAX_CATEGORY_LEN)?;
        validate_text_len(&self.author, "预设作者", MAX_NAME_LEN)?;
        if self.params.len() > MAX_PARAMS_PER_PRESET {
            return Err(PresetBankError::LimitExceeded {
                item: "预设参数",
                max: MAX_PARAMS_PER_PRESET,
            });
        }
        if self.tags.len() > MAX_TAGS_PER_PRESET {
            return Err(PresetBankError::LimitExceeded {
                item: "预设标签",
                max: MAX_TAGS_PER_PRESET,
            });
        }
        if self.macro_assignments.len() > MAX_MACROS_PER_PRESET {
            return Err(PresetBankError::LimitExceeded {
                item: "宏绑定项",
                max: MAX_MACROS_PER_PRESET,
            });
        }
        for (param_id, value) in &self.params {
            validate_identifier(param_id, "参数标识")?;
            if !value.is_finite() {
                return Err(PresetBankError::InvalidParamValue {
                    param_id: param_id.clone(),
                });
            }
        }
        for tag in &self.tags {
            validate_text_len(tag, "预设标签", MAX_CATEGORY_LEN)?;
        }
        for param_id in self.macro_assignments.values() {
            validate_identifier(param_id, "宏绑定参数标识")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetBank {
    pub bank_id: String,
    pub plugin_id: String,
    pub schema_version: BankSchemaVersion,
    pub presets: BTreeMap<String, PresetEntry>,
    pub revision: u64,
    pub checksum_fnv64: u64,
}

impl PresetBank {
    pub fn new(
        bank_id: String,
        plugin_id: String,
        schema_version: BankSchemaVersion,
        presets: BTreeMap<String, PresetEntry>,
        revision: u64,
    ) -> Result<Self, PresetBankError> {
        let mut bank = Self {
            bank_id,
            plugin_id,
            schema_version,
            presets,
            revision,
            checksum_fnv64: 0,
        };
        bank.validate()?;
        bank.refresh_checksum();
        Ok(bank)
    }

    pub fn validate(&self) -> Result<(), PresetBankError> {
        validate_identifier(&self.bank_id, "预设库标识")?;
        validate_identifier(&self.plugin_id, "插件标识")?;
        if self.presets.len() > MAX_BANK_PRESETS {
            return Err(PresetBankError::LimitExceeded {
                item: "预设库条目",
                max: MAX_BANK_PRESETS,
            });
        }
        for (key, entry) in &self.presets {
            validate_identifier(key, "预设映射键")?;
            entry.validate()?;
            if key != &entry.preset_id {
                return Err(PresetBankError::InvalidIdentifier {
                    field: "预设映射键与条目预设标识不一致",
                });
            }
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS_64;
        hash_str(&mut hash, &self.bank_id);
        hash_str(&mut hash, &self.plugin_id);
        hash_u16(&mut hash, self.schema_version.major);
        hash_u16(&mut hash, self.schema_version.minor);
        hash_u16(&mut hash, self.schema_version.patch);
        hash_u64(&mut hash, self.revision);
        hash_u64(&mut hash, self.presets.len() as u64);
        for (preset_id, entry) in &self.presets {
            hash_str(&mut hash, preset_id);
            hash_str(&mut hash, &entry.name);
            hash_str(&mut hash, &entry.category);
            hash_str(&mut hash, &entry.author);
            hash_byte(&mut hash, u8::from(entry.locked));
            hash_u64(&mut hash, entry.params.len() as u64);
            for (param_id, value) in &entry.params {
                hash_str(&mut hash, param_id);
                let normalized_bits = if *value == 0.0 {
                    0.0_f64.to_bits()
                } else {
                    value.to_bits()
                };
                hash_u64(&mut hash, normalized_bits);
            }
            hash_u64(&mut hash, entry.tags.len() as u64);
            for tag in &entry.tags {
                hash_str(&mut hash, tag);
            }
            hash_u64(&mut hash, entry.macro_assignments.len() as u64);
            for (slot, param_id) in &entry.macro_assignments {
                hash_byte(&mut hash, *slot);
                hash_str(&mut hash, param_id);
            }
        }
        hash
    }

    pub fn refresh_checksum(&mut self) {
        self.checksum_fnv64 = self.compute_checksum();
    }

    pub fn verify_integrity(&self) -> Result<(), PresetBankError> {
        self.validate()?;
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv64 {
            return Err(PresetBankError::ChecksumMismatch {
                recorded: self.checksum_fnv64,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationPlan {
    pub plugin_id: String,
    pub from_version: BankSchemaVersion,
    pub to_version: BankSchemaVersion,
    pub rules: Vec<ParamMappingRule>,
    pub target_schema: BTreeMap<String, ParamSpec>,
    pub allow_lossy_drop: bool,
    pub allow_out_of_range_clamp: bool,
}

impl MigrationPlan {
    pub fn validate(&self) -> Result<(), PresetBankError> {
        validate_identifier(&self.plugin_id, "插件标识")?;
        if !self.from_version.requires_migration_to(self.to_version) {
            return Err(PresetBankError::InvalidVersionRange);
        }
        if self.rules.len() > MAX_MIGRATION_RULES {
            return Err(PresetBankError::LimitExceeded {
                item: "迁移映射规则",
                max: MAX_MIGRATION_RULES,
            });
        }
        if self.target_schema.len() > MAX_PARAMS_PER_PRESET {
            return Err(PresetBankError::LimitExceeded {
                item: "目标参数架构",
                max: MAX_PARAMS_PER_PRESET,
            });
        }
        for (id, spec) in &self.target_schema {
            spec.validate()?;
            if id != &spec.param_id {
                return Err(PresetBankError::InvalidParamSpec {
                    param_id: id.clone(),
                });
            }
        }
        let mut seen_sources = BTreeSet::new();
        for rule in &self.rules {
            validate_identifier(&rule.source_id, "源参数标识")?;
            if !seen_sources.insert(rule.source_id.as_str()) {
                return Err(PresetBankError::DuplicateRule {
                    param_id: rule.source_id.clone(),
                });
            }
            match &rule.kind {
                ParamMappingKind::Identity => {
                    if !self.target_schema.contains_key(&rule.source_id) {
                        return Err(PresetBankError::TargetParamUnknown {
                            param_id: rule.source_id.clone(),
                        });
                    }
                }
                ParamMappingKind::Rename { target_id } => {
                    validate_identifier(target_id, "目标参数标识")?;
                    if !self.target_schema.contains_key(target_id) {
                        return Err(PresetBankError::TargetParamUnknown {
                            param_id: target_id.clone(),
                        });
                    }
                }
                ParamMappingKind::Rescale {
                    target_id,
                    source_min,
                    source_max,
                    target_min,
                    target_max,
                    ..
                } => {
                    validate_identifier(target_id, "目标参数标识")?;
                    if !self.target_schema.contains_key(target_id) {
                        return Err(PresetBankError::TargetParamUnknown {
                            param_id: target_id.clone(),
                        });
                    }
                    if !source_min.is_finite()
                        || !source_max.is_finite()
                        || !target_min.is_finite()
                        || !target_max.is_finite()
                        || source_min >= source_max
                        || target_min >= target_max
                    {
                        return Err(PresetBankError::InvalidParamSpec {
                            param_id: rule.source_id.clone(),
                        });
                    }
                }
                ParamMappingKind::CurveTransform {
                    target_id,
                    source_curve,
                    target_curve,
                } => {
                    validate_identifier(target_id, "目标参数标识")?;
                    if !self.target_schema.contains_key(target_id) {
                        return Err(PresetBankError::TargetParamUnknown {
                            param_id: target_id.clone(),
                        });
                    }
                    if !source_curve.is_valid() || !target_curve.is_valid() {
                        return Err(PresetBankError::InvalidParamSpec {
                            param_id: rule.source_id.clone(),
                        });
                    }
                }
                ParamMappingKind::ConstantDefault { target_id, value } => {
                    validate_identifier(target_id, "目标参数标识")?;
                    if !self.target_schema.contains_key(target_id) {
                        return Err(PresetBankError::TargetParamUnknown {
                            param_id: target_id.clone(),
                        });
                    }
                    if !value.is_finite() {
                        return Err(PresetBankError::InvalidParamValue {
                            param_id: target_id.clone(),
                        });
                    }
                }
                ParamMappingKind::DeprecatedDrop => {}
            }
        }
        Ok(())
    }

    fn rule_map(&self) -> BTreeMap<&str, &ParamMappingKind> {
        let mut map = BTreeMap::new();
        for rule in &self.rules {
            map.insert(rule.source_id.as_str(), &rule.kind);
        }
        map
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatIssueSeverity {
    Info,
    Warning,
    Blocking,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompatIssue {
    pub severity: CompatIssueSeverity,
    pub preset_id: String,
    pub param_id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompatReport {
    pub plugin_id: String,
    pub from_version: BankSchemaVersion,
    pub to_version: BankSchemaVersion,
    pub is_compatible: bool,
    pub mapped_count: usize,
    pub defaulted_count: usize,
    pub dropped_count: usize,
    pub clamped_count: usize,
    pub issues: Vec<CompatIssue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RollbackSnapshot {
    pub snapshot_id: String,
    pub reason: String,
    pub created_at_unix_s: u64,
    pub source_version: BankSchemaVersion,
    pub target_version: BankSchemaVersion,
    pub checksum_fnv64: u64,
    pub bank: PresetBank,
}

impl RollbackSnapshot {
    pub fn capture(
        snapshot_id: String,
        reason: String,
        created_at_unix_s: u64,
        target_version: BankSchemaVersion,
        bank: &PresetBank,
    ) -> Result<Self, PresetBankError> {
        validate_identifier(&snapshot_id, "快照标识")?;
        validate_text_len(&reason, "快照原因", MAX_NAME_LEN)?;
        bank.verify_integrity()?;
        let mut snap = Self {
            snapshot_id,
            reason,
            created_at_unix_s,
            source_version: bank.schema_version,
            target_version,
            checksum_fnv64: 0,
            bank: bank.clone(),
        };
        snap.checksum_fnv64 = snap.compute_checksum();
        Ok(snap)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS_64;
        hash_str(&mut hash, &self.snapshot_id);
        hash_str(&mut hash, &self.reason);
        hash_u64(&mut hash, self.created_at_unix_s);
        hash_u16(&mut hash, self.source_version.major);
        hash_u16(&mut hash, self.source_version.minor);
        hash_u16(&mut hash, self.source_version.patch);
        hash_u16(&mut hash, self.target_version.major);
        hash_u16(&mut hash, self.target_version.minor);
        hash_u16(&mut hash, self.target_version.patch);
        hash_u64(&mut hash, self.bank.compute_checksum());
        hash
    }

    pub fn verify(&self) -> Result<(), PresetBankError> {
        self.bank.verify_integrity()?;
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv64 {
            return Err(PresetBankError::ChecksumMismatch {
                recorded: self.checksum_fnv64,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotVault {
    max_snapshots: usize,
    snapshots: BTreeMap<String, RollbackSnapshot>,
}

impl Default for SnapshotVault {
    fn default() -> Self {
        Self {
            max_snapshots: MAX_SNAPSHOTS_DEFAULT,
            snapshots: BTreeMap::new(),
        }
    }
}

impl SnapshotVault {
    pub fn with_capacity(max_snapshots: usize) -> Result<Self, PresetBankError> {
        if max_snapshots == 0 || max_snapshots > MAX_SNAPSHOTS_DEFAULT {
            return Err(PresetBankError::InvalidSnapshotCapacity);
        }
        Ok(Self {
            max_snapshots,
            snapshots: BTreeMap::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.snapshots.keys().cloned().collect()
    }

    pub fn record(&mut self, snapshot: RollbackSnapshot) -> Result<(), PresetBankError> {
        snapshot.verify()?;
        if self.snapshots.contains_key(&snapshot.snapshot_id) {
            return Err(PresetBankError::SnapshotDuplicate {
                snapshot_id: snapshot.snapshot_id,
            });
        }
        if self.snapshots.len() >= self.max_snapshots
            && let Some(oldest_key) = self
                .snapshots
                .iter()
                .min_by_key(|(id, snap)| (snap.created_at_unix_s, *id))
                .map(|(id, _)| id.clone())
        {
            self.snapshots.remove(&oldest_key);
        }
        self.snapshots
            .insert(snapshot.snapshot_id.clone(), snapshot);
        Ok(())
    }

    pub fn restore(&self, snapshot_id: &str) -> Result<PresetBank, PresetBankError> {
        let snap =
            self.snapshots
                .get(snapshot_id)
                .ok_or_else(|| PresetBankError::SnapshotNotFound {
                    snapshot_id: snapshot_id.to_owned(),
                })?;
        snap.verify()?;
        Ok(snap.bank.clone())
    }

    pub fn remove(&mut self, snapshot_id: &str) -> Result<RollbackSnapshot, PresetBankError> {
        self.snapshots
            .remove(snapshot_id)
            .ok_or_else(|| PresetBankError::SnapshotNotFound {
                snapshot_id: snapshot_id.to_owned(),
            })
    }

    pub fn verify_all(&self) -> Result<usize, PresetBankError> {
        for snap in self.snapshots.values() {
            snap.verify()?;
        }
        Ok(self.snapshots.len())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationOutcome {
    pub migrated_bank: PresetBank,
    pub report: CompatReport,
    pub rollback_snapshot: RollbackSnapshot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationChain {
    pub steps: Vec<MigrationPlan>,
}

impl MigrationChain {
    pub fn new(steps: Vec<MigrationPlan>) -> Result<Self, PresetBankError> {
        if steps.is_empty() {
            return Err(PresetBankError::EmptyMigrationChain);
        }
        if steps.len() > MAX_CHAIN_STEPS {
            return Err(PresetBankError::LimitExceeded {
                item: "迁移链步骤",
                max: MAX_CHAIN_STEPS,
            });
        }
        for step in &steps {
            step.validate()?;
        }
        for pair in steps.windows(2) {
            if pair[0].plugin_id != pair[1].plugin_id || pair[0].to_version != pair[1].from_version
            {
                return Err(PresetBankError::NonContiguousChain);
            }
        }
        Ok(Self { steps })
    }

    pub fn execute(
        &self,
        bank: &PresetBank,
        snapshot_id: &str,
        created_at_unix_s: u64,
    ) -> Result<MigrationOutcome, PresetBankError> {
        let Some(first) = self.steps.first() else {
            return Err(PresetBankError::EmptyMigrationChain);
        };
        let Some(last) = self.steps.last() else {
            return Err(PresetBankError::EmptyMigrationChain);
        };
        let initial_snapshot = RollbackSnapshot::capture(
            snapshot_id.to_owned(),
            String::from("多阶段迁移前回滚快照"),
            created_at_unix_s,
            last.to_version,
            bank,
        )?;
        let mut current = bank.clone();
        let mut total_mapped = 0usize;
        let mut total_defaulted = 0usize;
        let mut total_dropped = 0usize;
        let mut total_clamped = 0usize;
        let mut all_issues = Vec::new();
        for (idx, step) in self.steps.iter().enumerate() {
            let step_snap_id = format!("{snapshot_id}-s{idx}");
            let step_outcome =
                execute_bank_migration(&current, step, &step_snap_id, created_at_unix_s)?;
            current = step_outcome.migrated_bank;
            total_mapped += step_outcome.report.mapped_count;
            total_defaulted += step_outcome.report.defaulted_count;
            total_dropped += step_outcome.report.dropped_count;
            total_clamped += step_outcome.report.clamped_count;
            all_issues.extend(step_outcome.report.issues);
        }
        Ok(MigrationOutcome {
            migrated_bank: current,
            report: CompatReport {
                plugin_id: first.plugin_id.clone(),
                from_version: first.from_version,
                to_version: last.to_version,
                is_compatible: true,
                mapped_count: total_mapped,
                defaulted_count: total_defaulted,
                dropped_count: total_dropped,
                clamped_count: total_clamped,
                issues: all_issues,
            },
            rollback_snapshot: initial_snapshot,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamDelta {
    pub preset_id: String,
    pub param_id: String,
    pub before: Option<f64>,
    pub after: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BankDiffReport {
    pub added_presets: Vec<String>,
    pub removed_presets: Vec<String>,
    pub changed_params: Vec<ParamDelta>,
    pub unchanged_presets: usize,
}

impl BankDiffReport {
    pub fn is_identical(&self) -> bool {
        self.added_presets.is_empty()
            && self.removed_presets.is_empty()
            && self.changed_params.is_empty()
    }
}

pub fn validate_migration_compatibility(
    bank: &PresetBank,
    plan: &MigrationPlan,
) -> Result<CompatReport, PresetBankError> {
    let (_, report) = run_migration_inner(bank, plan)?;
    Ok(report)
}

pub fn execute_bank_migration(
    bank: &PresetBank,
    plan: &MigrationPlan,
    snapshot_id: &str,
    created_at_unix_s: u64,
) -> Result<MigrationOutcome, PresetBankError> {
    let snapshot = RollbackSnapshot::capture(
        snapshot_id.to_owned(),
        format!(
            "迁移前快照：版本 {} 升级至 {}",
            plan.from_version, plan.to_version
        ),
        created_at_unix_s,
        plan.to_version,
        bank,
    )?;
    let (migrated_bank, report) = run_migration_inner(bank, plan)?;
    if !report.is_compatible {
        if let Some(blocking) = report
            .issues
            .iter()
            .find(|issue| issue.severity == CompatIssueSeverity::Blocking)
        {
            return Err(PresetBankError::MissingRequiredParam {
                preset_id: blocking.preset_id.clone(),
                param_id: blocking.param_id.clone(),
            });
        }
        return Err(PresetBankError::InvalidVersionRange);
    }
    Ok(MigrationOutcome {
        migrated_bank,
        report,
        rollback_snapshot: snapshot,
    })
}

pub fn diff_preset_banks(
    before: &PresetBank,
    after: &PresetBank,
    epsilon: f64,
) -> Result<BankDiffReport, PresetBankError> {
    let tol = if epsilon == 0.0 {
        DEFAULT_FLOAT_EPSILON
    } else {
        epsilon
    };
    if !tol.is_finite() || tol < 0.0 {
        return Err(PresetBankError::InvalidTolerance);
    }
    let mut added_presets = Vec::new();
    let mut removed_presets = Vec::new();
    let mut changed_params = Vec::new();
    let mut unchanged_presets = 0usize;

    for preset_id in before.presets.keys() {
        if !after.presets.contains_key(preset_id) {
            removed_presets.push(preset_id.clone());
        }
    }
    for (preset_id, after_entry) in &after.presets {
        let Some(before_entry) = before.presets.get(preset_id) else {
            added_presets.push(preset_id.clone());
            continue;
        };
        let mut all_keys = BTreeSet::new();
        for key in before_entry.params.keys() {
            all_keys.insert(key.as_str());
        }
        for key in after_entry.params.keys() {
            all_keys.insert(key.as_str());
        }
        let mut preset_changed = false;
        for key in all_keys {
            let lhs = before_entry.params.get(key).copied();
            let rhs = after_entry.params.get(key).copied();
            let diff = match (lhs, rhs) {
                (Some(a), Some(b)) => (a - b).abs() > tol,
                (None, None) => false,
                _ => true,
            };
            if diff {
                preset_changed = true;
                changed_params.push(ParamDelta {
                    preset_id: preset_id.clone(),
                    param_id: key.to_owned(),
                    before: lhs,
                    after: rhs,
                });
            }
        }
        if !preset_changed {
            unchanged_presets += 1;
        }
    }

    Ok(BankDiffReport {
        added_presets,
        removed_presets,
        changed_params,
        unchanged_presets,
    })
}

fn run_migration_inner(
    bank: &PresetBank,
    plan: &MigrationPlan,
) -> Result<(PresetBank, CompatReport), PresetBankError> {
    bank.verify_integrity()?;
    plan.validate()?;
    if bank.plugin_id != plan.plugin_id {
        return Err(PresetBankError::IncompatiblePluginId);
    }
    if bank.schema_version != plan.from_version {
        return Err(PresetBankError::InvalidVersionRange);
    }

    let rules = plan.rule_map();
    let mut mapped_count = 0usize;
    let mut defaulted_count = 0usize;
    let mut dropped_count = 0usize;
    let mut clamped_count = 0usize;
    let mut issues = Vec::new();
    let mut new_presets = BTreeMap::new();

    for (preset_id, entry) in &bank.presets {
        let mut next_params = BTreeMap::new();
        let mut rename_map = BTreeMap::new();

        for (source_id, raw_value) in &entry.params {
            let Some(kind) = rules.get(source_id.as_str()) else {
                if !plan.allow_lossy_drop {
                    return Err(PresetBankError::DisallowedLossyDrop {
                        param_id: source_id.clone(),
                    });
                }
                dropped_count += 1;
                issues.push(CompatIssue {
                    severity: CompatIssueSeverity::Warning,
                    preset_id: preset_id.clone(),
                    param_id: source_id.clone(),
                    message: String::from("源参数未配置映射规则，已按有损策略移除"),
                });
                continue;
            };

            match kind {
                ParamMappingKind::Identity => {
                    if let Some(spec) = plan.target_schema.get(source_id) {
                        let value = apply_range_policy(
                            preset_id,
                            source_id,
                            *raw_value,
                            spec.min_value,
                            spec.max_value,
                            plan.allow_out_of_range_clamp,
                            &mut clamped_count,
                            &mut issues,
                        )?;
                        next_params.insert(source_id.clone(), value);
                        rename_map.insert(source_id.as_str(), source_id.as_str());
                        mapped_count += 1;
                    }
                }
                ParamMappingKind::Rename { target_id } => {
                    if let Some(spec) = plan.target_schema.get(target_id) {
                        let value = apply_range_policy(
                            preset_id,
                            target_id,
                            *raw_value,
                            spec.min_value,
                            spec.max_value,
                            plan.allow_out_of_range_clamp,
                            &mut clamped_count,
                            &mut issues,
                        )?;
                        next_params.insert(target_id.clone(), value);
                        rename_map.insert(source_id.as_str(), target_id.as_str());
                        mapped_count += 1;
                    }
                }
                ParamMappingKind::Rescale {
                    target_id,
                    source_min,
                    source_max,
                    target_min,
                    target_max,
                    clamp,
                } => {
                    let ratio = (raw_value - source_min) / (source_max - source_min);
                    let scaled = if *clamp {
                        target_min + ratio.clamp(0.0, 1.0) * (target_max - target_min)
                    } else {
                        target_min + ratio * (target_max - target_min)
                    };
                    if let Some(spec) = plan.target_schema.get(target_id) {
                        let value = apply_range_policy(
                            preset_id,
                            target_id,
                            scaled,
                            spec.min_value,
                            spec.max_value,
                            plan.allow_out_of_range_clamp || *clamp,
                            &mut clamped_count,
                            &mut issues,
                        )?;
                        next_params.insert(target_id.clone(), value);
                        rename_map.insert(source_id.as_str(), target_id.as_str());
                        mapped_count += 1;
                    }
                }
                ParamMappingKind::CurveTransform {
                    target_id,
                    source_curve,
                    target_curve,
                } => {
                    let linear = source_curve.apply_inverse(*raw_value);
                    let transformed = target_curve.apply_forward(linear);
                    if let Some(spec) = plan.target_schema.get(target_id) {
                        let value = apply_range_policy(
                            preset_id,
                            target_id,
                            transformed,
                            spec.min_value,
                            spec.max_value,
                            plan.allow_out_of_range_clamp,
                            &mut clamped_count,
                            &mut issues,
                        )?;
                        next_params.insert(target_id.clone(), value);
                        rename_map.insert(source_id.as_str(), target_id.as_str());
                        mapped_count += 1;
                    }
                }
                ParamMappingKind::ConstantDefault { target_id, value } => {
                    if let Some(spec) = plan.target_schema.get(target_id) {
                        let checked = apply_range_policy(
                            preset_id,
                            target_id,
                            *value,
                            spec.min_value,
                            spec.max_value,
                            plan.allow_out_of_range_clamp,
                            &mut clamped_count,
                            &mut issues,
                        )?;
                        next_params.insert(target_id.clone(), checked);
                        rename_map.insert(source_id.as_str(), target_id.as_str());
                        defaulted_count += 1;
                    }
                }
                ParamMappingKind::DeprecatedDrop => {
                    if !plan.allow_lossy_drop {
                        return Err(PresetBankError::DisallowedLossyDrop {
                            param_id: source_id.clone(),
                        });
                    }
                    dropped_count += 1;
                    issues.push(CompatIssue {
                        severity: CompatIssueSeverity::Info,
                        preset_id: preset_id.clone(),
                        param_id: source_id.clone(),
                        message: String::from("已按废弃参数规则移除旧参数"),
                    });
                }
            }
        }

        for (target_id, spec) in &plan.target_schema {
            if !next_params.contains_key(target_id) {
                if spec.required {
                    next_params.insert(target_id.clone(), spec.default_value);
                    defaulted_count += 1;
                    issues.push(CompatIssue {
                        severity: CompatIssueSeverity::Warning,
                        preset_id: preset_id.clone(),
                        param_id: target_id.clone(),
                        message: String::from("目标必需参数缺失，已自动填充架构默认值"),
                    });
                } else {
                    issues.push(CompatIssue {
                        severity: CompatIssueSeverity::Info,
                        preset_id: preset_id.clone(),
                        param_id: target_id.clone(),
                        message: String::from("目标可选参数未出现，保持省略"),
                    });
                }
            }
        }

        let mut next_macros = BTreeMap::new();
        for (slot, source_param) in &entry.macro_assignments {
            if let Some(mapped_id) = rename_map.get(source_param.as_str()) {
                next_macros.insert(*slot, (*mapped_id).to_owned());
            } else if plan.target_schema.contains_key(source_param) {
                next_macros.insert(*slot, source_param.clone());
            }
        }

        new_presets.insert(
            preset_id.clone(),
            PresetEntry {
                preset_id: entry.preset_id.clone(),
                name: entry.name.clone(),
                category: entry.category.clone(),
                author: entry.author.clone(),
                params: next_params,
                tags: entry.tags.clone(),
                macro_assignments: next_macros,
                locked: entry.locked,
            },
        );
    }

    let is_compatible = issues
        .iter()
        .all(|issue| issue.severity != CompatIssueSeverity::Blocking);
    let next_bank = PresetBank::new(
        bank.bank_id.clone(),
        bank.plugin_id.clone(),
        plan.to_version,
        new_presets,
        bank.revision.saturating_add(1),
    )?;
    let report = CompatReport {
        plugin_id: plan.plugin_id.clone(),
        from_version: plan.from_version,
        to_version: plan.to_version,
        is_compatible,
        mapped_count,
        defaulted_count,
        dropped_count,
        clamped_count,
        issues,
    };
    Ok((next_bank, report))
}

#[allow(clippy::too_many_arguments)]
fn apply_range_policy(
    preset_id: &str,
    param_id: &str,
    value: f64,
    min_value: f64,
    max_value: f64,
    allow_clamp: bool,
    clamped_count: &mut usize,
    issues: &mut Vec<CompatIssue>,
) -> Result<f64, PresetBankError> {
    if !value.is_finite() {
        return Err(PresetBankError::InvalidParamValue {
            param_id: param_id.to_owned(),
        });
    }
    if value < min_value || value > max_value {
        if !allow_clamp {
            return Err(PresetBankError::DisallowedOutOfRange {
                preset_id: preset_id.to_owned(),
                param_id: param_id.to_owned(),
            });
        }
        *clamped_count += 1;
        issues.push(CompatIssue {
            severity: CompatIssueSeverity::Warning,
            preset_id: preset_id.to_owned(),
            param_id: param_id.to_owned(),
            message: String::from("参数数值越界，已按规范截断至允许范围"),
        });
        return Ok(value.clamp(min_value, max_value));
    }
    Ok(value)
}

fn validate_identifier(value: &str, field: &'static str) -> Result<(), PresetBankError> {
    if value.is_empty() || value.len() > MAX_ID_LEN {
        return Err(PresetBankError::InvalidIdentifier { field });
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b':')
    {
        return Err(PresetBankError::InvalidIdentifier { field });
    }
    Ok(())
}

fn validate_text_len(value: &str, field: &'static str, max: usize) -> Result<(), PresetBankError> {
    if value.len() > max {
        return Err(PresetBankError::TextTooLong { field, max });
    }
    Ok(())
}

fn hash_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME_64);
}

fn hash_u16(hash: &mut u64, value: u16) {
    for b in value.to_le_bytes() {
        hash_byte(hash, b);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        hash_byte(hash, b);
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_u64(hash, value.len() as u64);
    for b in value.as_bytes() {
        hash_byte(hash, *b);
    }
}

#[cfg(test)]
mod tests;
