use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MAX_ID_LEN: usize = 96;
const MAX_NAME_LEN: usize = 128;
const MAX_TAG_LEN: usize = 48;
const MAX_NOTES_LEN: usize = 512;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetBankSchemaError {
    InvalidIdentifier { field: String },
    InvalidName { field: String },
    InvalidTag { value: String },
    InvalidSchemaVersion,
    UnsupportedVersionRange,
    PluginIdMismatch,
    SchemaVersionMismatch,
    DuplicatePresetId { preset_id: String },
    DuplicateParamId { param_id: String },
    InvalidParamBounds { param_id: String },
    InvalidParamType { param_id: String },
    ParamOutOfRange { param_id: String },
    ParamNotFinite { param_id: String },
    MissingRequiredParam { param_id: String },
    UnknownParam { param_id: String },
    UnknownCategory { category: String },
    TooManyPresets,
    TooManyTags { preset_id: String },
    NotesTooLong { preset_id: String },
    MigrationDowngradeForbidden,
    MigrationPathMissing,
    MigrationRenameCollision { param_id: String },
    MigrationInvalidScale { param_id: String },
    MigrationStepInvalid,
    PresetNotFound { preset_id: String },
    EmptyBankId,
}

impl fmt::Display for PresetBankSchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { .. } => write!(f, "标识符格式非法或长度越界"),
            Self::InvalidName { .. } => write!(f, "名称为空或超过长度上限"),
            Self::InvalidTag { .. } => write!(f, "标签格式非法或长度越界"),
            Self::InvalidSchemaVersion => write!(f, "模式版本号不能为零"),
            Self::UnsupportedVersionRange => write!(f, "模式版本超出受支持范围"),
            Self::PluginIdMismatch => write!(f, "预设库插件标识与模式定义不一致"),
            Self::SchemaVersionMismatch => write!(f, "预设库版本与目标模式版本不一致"),
            Self::DuplicatePresetId { .. } => write!(f, "预设库中存在重复的预设标识"),
            Self::DuplicateParamId { .. } => write!(f, "模式定义中存在重复的参数标识"),
            Self::InvalidParamBounds { .. } => write!(f, "参数边界非法或包含非有限数值"),
            Self::InvalidParamType { .. } => write!(f, "参数值类型与模式定义不匹配"),
            Self::ParamOutOfRange { .. } => write!(f, "参数数值超出允许范围"),
            Self::ParamNotFinite { .. } => write!(f, "参数包含非有限浮点数值"),
            Self::MissingRequiredParam { .. } => write!(f, "预设缺少必需参数"),
            Self::UnknownParam { .. } => write!(f, "预设包含模式未定义的未知参数"),
            Self::UnknownCategory { .. } => write!(f, "预设分类不在允许集合内"),
            Self::TooManyPresets => write!(f, "预设数量超过模式允许上限"),
            Self::TooManyTags { .. } => write!(f, "单个预设的标签数量超过上限"),
            Self::NotesTooLong { .. } => write!(f, "预设备注长度超过上限"),
            Self::MigrationDowngradeForbidden => write!(f, "禁止执行模式版本降级迁移"),
            Self::MigrationPathMissing => write!(f, "未找到可用的版本迁移路径"),
            Self::MigrationRenameCollision { .. } => write!(f, "迁移重命名参数时发生标识冲突"),
            Self::MigrationInvalidScale { .. } => write!(f, "迁移数值重映射区间非法"),
            Self::MigrationStepInvalid => write!(f, "迁移步骤定义无效或存在回退"),
            Self::PresetNotFound { .. } => write!(f, "索引中未找到指定预设"),
            Self::EmptyBankId => write!(f, "预设库标识不能为空"),
        }
    }
}

impl Error for PresetBankSchemaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Result<Self, PresetBankSchemaError> {
        if major == 0 && minor == 0 && patch == 0 {
            return Err(PresetBankSchemaError::InvalidSchemaVersion);
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn v1_0_0() -> Self {
        Self {
            major: 1,
            minor: 0,
            patch: 0,
        }
    }

    pub fn v1_1_0() -> Self {
        Self {
            major: 1,
            minor: 1,
            patch: 0,
        }
    }

    pub fn v2_0_0() -> Self {
        Self {
            major: 2,
            minor: 0,
            patch: 0,
        }
    }

    pub fn latest() -> Self {
        Self::v2_0_0()
    }

    pub fn is_compatible_with(&self, required: Self) -> bool {
        self.major == required.major && self.minor >= required.minor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamValueKind {
    Float,
    Integer,
    Bool,
    EnumIndex,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Float(f64),
    Integer(i64),
    Bool(bool),
    EnumIndex(u32),
}

impl ParamValue {
    pub fn kind(&self) -> ParamValueKind {
        match self {
            Self::Float(_) => ParamValueKind::Float,
            Self::Integer(_) => ParamValueKind::Integer,
            Self::Bool(_) => ParamValueKind::Bool,
            Self::EnumIndex(_) => ParamValueKind::EnumIndex,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamConstraint {
    pub id: String,
    pub kind: ParamValueKind,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: ParamValue,
    pub required: bool,
    pub unit_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginPresetSchema {
    pub schema_id: String,
    pub plugin_id: String,
    pub version: SchemaVersion,
    pub params: BTreeMap<String, ParamConstraint>,
    pub allowed_categories: BTreeSet<String>,
    pub max_presets: usize,
    pub max_tags_per_preset: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub category: String,
    pub tags: BTreeSet<String>,
    pub is_factory: bool,
    pub is_favorite: bool,
    pub values: BTreeMap<String, ParamValue>,
    pub extra_notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetBank {
    pub bank_id: String,
    pub plugin_id: String,
    pub display_name: String,
    pub schema_version: SchemaVersion,
    pub presets: Vec<PresetEntry>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub preset_id: String,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub valid: bool,
    pub checked_presets: usize,
    pub checked_params: usize,
    pub issues: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationOp {
    RenameParam {
        from: String,
        to: String,
    },
    AddParam {
        id: String,
        default_value: ParamValue,
    },
    RemoveParam {
        id: String,
    },
    RescaleFloat {
        id: String,
        from_min: f64,
        from_max: f64,
        to_min: f64,
        to_max: f64,
        clamp: bool,
    },
    ClampParam {
        id: String,
        min_value: f64,
        max_value: f64,
    },
    RenameCategory {
        from: String,
        to: String,
    },
    NormalizeTag {
        from: String,
        to: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStep {
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub description: String,
    pub ops: Vec<MigrationOp>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationSummary {
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub applied_steps: usize,
    pub updated_presets: usize,
    pub renamed_params: usize,
    pub added_params: usize,
    pub removed_params: usize,
    pub rescaled_values: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetQuery {
    pub required_tags: BTreeSet<String>,
    pub any_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub category: Option<String>,
    pub author: Option<String>,
    pub only_favorites: bool,
    pub only_factory: bool,
    pub text_keyword: Option<String>,
}

impl PresetQuery {
    pub fn empty() -> Self {
        Self {
            required_tags: BTreeSet::new(),
            any_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            category: None,
            author: None,
            only_favorites: false,
            only_factory: false,
            text_keyword: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexStats {
    pub preset_count: usize,
    pub unique_tags: usize,
    pub unique_categories: usize,
    pub favorite_count: usize,
    pub factory_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetTagIndex {
    by_tag: BTreeMap<String, BTreeSet<String>>,
    by_category: BTreeMap<String, BTreeSet<String>>,
    by_author: BTreeMap<String, BTreeSet<String>>,
    favorites: BTreeSet<String>,
    factory_ids: BTreeSet<String>,
    all_ids: BTreeSet<String>,
    name_tokens: BTreeMap<String, BTreeSet<String>>,
    preset_tags: BTreeMap<String, BTreeSet<String>>,
}

fn is_valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_ID_LEN {
        return false;
    }
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

fn is_valid_display_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= MAX_NAME_LEN
}

pub fn normalize_tag(raw: &str) -> Result<String, PresetBankSchemaError> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_TAG_LEN {
        return Err(PresetBankSchemaError::InvalidTag {
            value: raw.to_string(),
        });
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c == ',' || c == ';' || c == '/')
    {
        return Err(PresetBankSchemaError::InvalidTag {
            value: raw.to_string(),
        });
    }
    Ok(trimmed)
}

fn normalize_float_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_str(hash: u64, value: &str) -> u64 {
    let len_bytes = (value.len() as u64).to_le_bytes();
    let h = fnv1a_update(hash, &len_bytes);
    fnv1a_update(h, value.as_bytes())
}

pub fn compute_bank_fingerprint(bank: &PresetBank) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_str(hash, &bank.bank_id);
    hash = fnv1a_str(hash, &bank.plugin_id);
    hash = fnv1a_update(hash, &bank.schema_version.major.to_le_bytes());
    hash = fnv1a_update(hash, &bank.schema_version.minor.to_le_bytes());
    hash = fnv1a_update(hash, &bank.schema_version.patch.to_le_bytes());

    let mut ordered: BTreeMap<&str, &PresetEntry> = BTreeMap::new();
    for preset in &bank.presets {
        ordered.insert(preset.id.as_str(), preset);
    }

    for (id, preset) in ordered {
        hash = fnv1a_str(hash, id);
        hash = fnv1a_str(hash, &preset.name);
        hash = fnv1a_str(hash, &preset.category);
        hash = fnv1a_update(hash, &[u8::from(preset.is_factory)]);
        hash = fnv1a_update(hash, &[u8::from(preset.is_favorite)]);
        for tag in &preset.tags {
            hash = fnv1a_str(hash, tag);
        }
        for (pid, val) in &preset.values {
            hash = fnv1a_str(hash, pid);
            match val {
                ParamValue::Float(v) => {
                    hash = fnv1a_update(hash, &[0]);
                    let norm = normalize_float_zero(*v);
                    hash = fnv1a_update(hash, &norm.to_bits().to_le_bytes());
                }
                ParamValue::Integer(v) => {
                    hash = fnv1a_update(hash, &[1]);
                    hash = fnv1a_update(hash, &v.to_le_bytes());
                }
                ParamValue::Bool(v) => {
                    hash = fnv1a_update(hash, &[2, u8::from(*v)]);
                }
                ParamValue::EnumIndex(v) => {
                    hash = fnv1a_update(hash, &[3]);
                    hash = fnv1a_update(hash, &v.to_le_bytes());
                }
            }
        }
    }
    hash
}

pub fn validate_param_value(
    constraint: &ParamConstraint,
    value: &ParamValue,
) -> Result<(), PresetBankSchemaError> {
    if value.kind() != constraint.kind {
        return Err(PresetBankSchemaError::InvalidParamType {
            param_id: constraint.id.clone(),
        });
    }
    match value {
        ParamValue::Float(v) => {
            if !v.is_finite() {
                return Err(PresetBankSchemaError::ParamNotFinite {
                    param_id: constraint.id.clone(),
                });
            }
            if *v < constraint.min_value || *v > constraint.max_value {
                return Err(PresetBankSchemaError::ParamOutOfRange {
                    param_id: constraint.id.clone(),
                });
            }
        }
        ParamValue::Integer(v) => {
            let vf = *v as f64;
            if vf < constraint.min_value || vf > constraint.max_value {
                return Err(PresetBankSchemaError::ParamOutOfRange {
                    param_id: constraint.id.clone(),
                });
            }
        }
        ParamValue::Bool(_) => {}
        ParamValue::EnumIndex(v) => {
            let vf = f64::from(*v);
            if vf < constraint.min_value || vf > constraint.max_value {
                return Err(PresetBankSchemaError::ParamOutOfRange {
                    param_id: constraint.id.clone(),
                });
            }
        }
    }
    Ok(())
}

pub fn validate_schema(schema: &PluginPresetSchema) -> Result<(), PresetBankSchemaError> {
    if !is_valid_identifier(&schema.schema_id) {
        return Err(PresetBankSchemaError::InvalidIdentifier {
            field: "schema_id".to_string(),
        });
    }
    if !is_valid_identifier(&schema.plugin_id) {
        return Err(PresetBankSchemaError::InvalidIdentifier {
            field: "plugin_id".to_string(),
        });
    }
    if schema.version.major == 0 && schema.version.minor == 0 && schema.version.patch == 0 {
        return Err(PresetBankSchemaError::InvalidSchemaVersion);
    }
    if schema.max_presets == 0 {
        return Err(PresetBankSchemaError::TooManyPresets);
    }
    if schema.version > SchemaVersion::latest() {
        return Err(PresetBankSchemaError::UnsupportedVersionRange);
    }
    for (key, constraint) in &schema.params {
        if !is_valid_identifier(key) || key != &constraint.id {
            return Err(PresetBankSchemaError::DuplicateParamId {
                param_id: key.clone(),
            });
        }
        if !constraint.min_value.is_finite()
            || !constraint.max_value.is_finite()
            || constraint.min_value > constraint.max_value
        {
            return Err(PresetBankSchemaError::InvalidParamBounds {
                param_id: constraint.id.clone(),
            });
        }
        validate_param_value(constraint, &constraint.default_value)?;
    }
    for category in &schema.allowed_categories {
        if !is_valid_display_name(category) {
            return Err(PresetBankSchemaError::UnknownCategory {
                category: category.clone(),
            });
        }
    }
    Ok(())
}

pub fn validate_preset_against_schema(
    preset: &PresetEntry,
    schema: &PluginPresetSchema,
) -> Result<(), PresetBankSchemaError> {
    if !is_valid_identifier(&preset.id) {
        return Err(PresetBankSchemaError::InvalidIdentifier {
            field: "preset.id".to_string(),
        });
    }
    if !is_valid_display_name(&preset.name) {
        return Err(PresetBankSchemaError::InvalidName {
            field: "preset.name".to_string(),
        });
    }
    if preset.tags.len() > schema.max_tags_per_preset {
        return Err(PresetBankSchemaError::TooManyTags {
            preset_id: preset.id.clone(),
        });
    }
    for tag in &preset.tags {
        normalize_tag(tag)?;
    }
    if preset.extra_notes.chars().count() > MAX_NOTES_LEN {
        return Err(PresetBankSchemaError::NotesTooLong {
            preset_id: preset.id.clone(),
        });
    }
    if !schema.allowed_categories.is_empty()
        && !schema.allowed_categories.contains(&preset.category)
    {
        return Err(PresetBankSchemaError::UnknownCategory {
            category: preset.category.clone(),
        });
    }
    for (param_id, constraint) in &schema.params {
        if constraint.required && !preset.values.contains_key(param_id) {
            return Err(PresetBankSchemaError::MissingRequiredParam {
                param_id: param_id.clone(),
            });
        }
    }
    for (param_id, value) in &preset.values {
        match schema.params.get(param_id) {
            Some(constraint) => validate_param_value(constraint, value)?,
            None => {
                return Err(PresetBankSchemaError::UnknownParam {
                    param_id: param_id.clone(),
                });
            }
        }
    }
    Ok(())
}

pub fn validate_bank(
    bank: &PresetBank,
    schema: &PluginPresetSchema,
) -> Result<ValidationReport, PresetBankSchemaError> {
    validate_schema(schema)?;
    if bank.bank_id.trim().is_empty() {
        return Err(PresetBankSchemaError::EmptyBankId);
    }
    if !is_valid_identifier(&bank.bank_id) {
        return Err(PresetBankSchemaError::InvalidIdentifier {
            field: "bank_id".to_string(),
        });
    }
    if bank.plugin_id != schema.plugin_id {
        return Err(PresetBankSchemaError::PluginIdMismatch);
    }
    if bank.schema_version != schema.version {
        return Err(PresetBankSchemaError::SchemaVersionMismatch);
    }
    if bank.presets.len() > schema.max_presets {
        return Err(PresetBankSchemaError::TooManyPresets);
    }

    let mut seen_ids = BTreeSet::new();
    let mut issues = Vec::new();
    let mut checked_params = 0usize;

    for preset in &bank.presets {
        if !seen_ids.insert(preset.id.clone()) {
            return Err(PresetBankSchemaError::DuplicatePresetId {
                preset_id: preset.id.clone(),
            });
        }
        checked_params = checked_params.saturating_add(preset.values.len());
        if let Err(err) = validate_preset_against_schema(preset, schema) {
            issues.push(ValidationIssue {
                preset_id: preset.id.clone(),
                field: "preset".to_string(),
                message: err.to_string(),
            });
        }
    }

    Ok(ValidationReport {
        valid: issues.is_empty(),
        checked_presets: bank.presets.len(),
        checked_params,
        issues,
    })
}

pub fn plan_migration_path(
    from: SchemaVersion,
    to: SchemaVersion,
    steps: &[MigrationStep],
) -> Result<Vec<MigrationStep>, PresetBankSchemaError> {
    if from > to {
        return Err(PresetBankSchemaError::MigrationDowngradeForbidden);
    }
    if from == to {
        return Ok(Vec::new());
    }

    let mut adjacency: BTreeMap<SchemaVersion, Vec<MigrationStep>> = BTreeMap::new();
    for step in steps {
        if step.from_version >= step.to_version {
            return Err(PresetBankSchemaError::MigrationStepInvalid);
        }
        adjacency
            .entry(step.from_version)
            .or_default()
            .push(step.clone());
    }

    for list in adjacency.values_mut() {
        list.sort_by_key(|s| s.to_version);
    }

    let mut queue: VecDeque<SchemaVersion> = VecDeque::new();
    let mut visited: BTreeSet<SchemaVersion> = BTreeSet::new();
    let mut parent: BTreeMap<SchemaVersion, MigrationStep> = BTreeMap::new();

    queue.push_back(from);
    visited.insert(from);

    let mut found = false;
    while let Some(current) = queue.pop_front() {
        if current == to {
            found = true;
            break;
        }
        if let Some(next_steps) = adjacency.get(&current) {
            for step in next_steps {
                if step.to_version <= to && visited.insert(step.to_version) {
                    parent.insert(step.to_version, step.clone());
                    queue.push_back(step.to_version);
                }
            }
        }
    }

    if !found {
        return Err(PresetBankSchemaError::MigrationPathMissing);
    }

    let mut path = Vec::new();
    let mut cursor = to;
    while cursor != from {
        let Some(step) = parent.get(&cursor).cloned() else {
            return Err(PresetBankSchemaError::MigrationPathMissing);
        };
        cursor = step.from_version;
        path.push(step);
    }
    path.reverse();
    Ok(path)
}

pub fn apply_migration(
    bank: &PresetBank,
    target_version: SchemaVersion,
    steps: &[MigrationStep],
    target_schema: Option<&PluginPresetSchema>,
) -> Result<(PresetBank, MigrationSummary), PresetBankSchemaError> {
    let path = plan_migration_path(bank.schema_version, target_version, steps)?;
    let mut migrated = bank.clone();
    let mut summary = MigrationSummary {
        from_version: bank.schema_version,
        to_version: target_version,
        applied_steps: path.len(),
        updated_presets: 0,
        renamed_params: 0,
        added_params: 0,
        removed_params: 0,
        rescaled_values: 0,
    };

    for step in &path {
        for preset in &mut migrated.presets {
            let mut touched = false;
            for op in &step.ops {
                match op {
                    MigrationOp::RenameParam { from, to } => {
                        if let Some(val) = preset.values.remove(from) {
                            if preset.values.contains_key(to) {
                                return Err(PresetBankSchemaError::MigrationRenameCollision {
                                    param_id: to.clone(),
                                });
                            }
                            preset.values.insert(to.clone(), val);
                            summary.renamed_params = summary.renamed_params.saturating_add(1);
                            touched = true;
                        }
                    }
                    MigrationOp::AddParam { id, default_value } => {
                        if !preset.values.contains_key(id) {
                            preset.values.insert(id.clone(), default_value.clone());
                            summary.added_params = summary.added_params.saturating_add(1);
                            touched = true;
                        }
                    }
                    MigrationOp::RemoveParam { id } => {
                        if preset.values.remove(id).is_some() {
                            summary.removed_params = summary.removed_params.saturating_add(1);
                            touched = true;
                        }
                    }
                    MigrationOp::RescaleFloat {
                        id,
                        from_min,
                        from_max,
                        to_min,
                        to_max,
                        clamp,
                    } => {
                        if !from_min.is_finite()
                            || !from_max.is_finite()
                            || !to_min.is_finite()
                            || !to_max.is_finite()
                            || (from_max - from_min).abs() <= f64::EPSILON
                            || to_min > to_max
                        {
                            return Err(PresetBankSchemaError::MigrationInvalidScale {
                                param_id: id.clone(),
                            });
                        }
                        if let Some(ParamValue::Float(val)) = preset.values.get_mut(id) {
                            if !val.is_finite() {
                                return Err(PresetBankSchemaError::ParamNotFinite {
                                    param_id: id.clone(),
                                });
                            }
                            let norm = (*val - *from_min) / (*from_max - *from_min);
                            let mut mapped = *to_min + norm * (*to_max - *to_min);
                            if *clamp {
                                mapped = mapped.clamp(*to_min, *to_max);
                            }
                            *val = normalize_float_zero(mapped);
                            summary.rescaled_values = summary.rescaled_values.saturating_add(1);
                            touched = true;
                        }
                    }
                    MigrationOp::ClampParam {
                        id,
                        min_value,
                        max_value,
                    } => {
                        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value
                        {
                            return Err(PresetBankSchemaError::InvalidParamBounds {
                                param_id: id.clone(),
                            });
                        }
                        if let Some(ParamValue::Float(val)) = preset.values.get_mut(id) {
                            let clamped = normalize_float_zero(val.clamp(*min_value, *max_value));
                            if (*val - clamped).abs() > 0.0 {
                                *val = clamped;
                                summary.rescaled_values = summary.rescaled_values.saturating_add(1);
                                touched = true;
                            }
                        }
                    }
                    MigrationOp::RenameCategory { from, to } => {
                        if preset.category == *from {
                            preset.category = to.clone();
                            touched = true;
                        }
                    }
                    MigrationOp::NormalizeTag { from, to } => {
                        let norm_from = normalize_tag(from)?;
                        let norm_to = normalize_tag(to)?;
                        if preset.tags.remove(&norm_from) {
                            preset.tags.insert(norm_to);
                            touched = true;
                        }
                    }
                }
            }
            if touched {
                summary.updated_presets = summary.updated_presets.saturating_add(1);
            }
        }
        migrated.schema_version = step.to_version;
    }

    migrated.revision = migrated.revision.saturating_add(1);

    if let Some(schema) = target_schema {
        let report = validate_bank(&migrated, schema)?;
        if !report.valid {
            return Err(PresetBankSchemaError::MigrationStepInvalid);
        }
    }

    Ok((migrated, summary))
}

fn tokenize_text(input: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let lower = input.to_lowercase();
    for part in lower.split(|c: char| c.is_whitespace() || c == '_' || c == '-' || c == '.') {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            tokens.insert(trimmed.to_string());
        }
    }
    tokens
}

impl PresetTagIndex {
    pub fn empty() -> Self {
        Self {
            by_tag: BTreeMap::new(),
            by_category: BTreeMap::new(),
            by_author: BTreeMap::new(),
            favorites: BTreeSet::new(),
            factory_ids: BTreeSet::new(),
            all_ids: BTreeSet::new(),
            name_tokens: BTreeMap::new(),
            preset_tags: BTreeMap::new(),
        }
    }

    pub fn insert_preset(&mut self, entry: &PresetEntry) -> Result<(), PresetBankSchemaError> {
        if !is_valid_identifier(&entry.id) {
            return Err(PresetBankSchemaError::InvalidIdentifier {
                field: "preset.id".to_string(),
            });
        }
        if self.all_ids.contains(&entry.id) {
            return Err(PresetBankSchemaError::DuplicatePresetId {
                preset_id: entry.id.clone(),
            });
        }

        let mut normalized_tags = BTreeSet::new();
        for tag in &entry.tags {
            let norm = normalize_tag(tag)?;
            normalized_tags.insert(norm);
        }

        self.all_ids.insert(entry.id.clone());
        if entry.is_favorite {
            self.favorites.insert(entry.id.clone());
        }
        if entry.is_factory {
            self.factory_ids.insert(entry.id.clone());
        }
        if !entry.category.trim().is_empty() {
            self.by_category
                .entry(entry.category.trim().to_string())
                .or_default()
                .insert(entry.id.clone());
        }
        if !entry.author.trim().is_empty() {
            self.by_author
                .entry(entry.author.trim().to_lowercase())
                .or_default()
                .insert(entry.id.clone());
        }
        for norm in &normalized_tags {
            self.by_tag
                .entry(norm.clone())
                .or_default()
                .insert(entry.id.clone());
        }
        for token in tokenize_text(&entry.name) {
            self.name_tokens
                .entry(token)
                .or_default()
                .insert(entry.id.clone());
        }
        self.preset_tags.insert(entry.id.clone(), normalized_tags);
        Ok(())
    }

    pub fn remove_preset(&mut self, preset_id: &str) -> bool {
        if !self.all_ids.remove(preset_id) {
            return false;
        }
        self.favorites.remove(preset_id);
        self.factory_ids.remove(preset_id);
        self.preset_tags.remove(preset_id);

        prune_id_from_map(&mut self.by_tag, preset_id);
        prune_id_from_map(&mut self.by_category, preset_id);
        prune_id_from_map(&mut self.by_author, preset_id);
        prune_id_from_map(&mut self.name_tokens, preset_id);
        true
    }

    pub fn query(&self, filter: &PresetQuery) -> Vec<String> {
        let mut candidates = self.all_ids.clone();

        if filter.only_favorites {
            candidates = candidates.intersection(&self.favorites).cloned().collect();
        }
        if filter.only_factory {
            candidates = candidates
                .intersection(&self.factory_ids)
                .cloned()
                .collect();
        }
        if let Some(cat) = &filter.category {
            match self.by_category.get(cat.trim()) {
                Some(set) => candidates = candidates.intersection(set).cloned().collect(),
                None => return Vec::new(),
            }
        }
        if let Some(author) = &filter.author {
            let key = author.trim().to_lowercase();
            match self.by_author.get(&key) {
                Some(set) => candidates = candidates.intersection(set).cloned().collect(),
                None => return Vec::new(),
            }
        }
        for tag in &filter.required_tags {
            let key = tag.trim().to_lowercase();
            match self.by_tag.get(&key) {
                Some(set) => candidates = candidates.intersection(set).cloned().collect(),
                None => return Vec::new(),
            }
        }
        if !filter.any_tags.is_empty() {
            let mut matched = BTreeSet::new();
            for tag in &filter.any_tags {
                let key = tag.trim().to_lowercase();
                if let Some(set) = self.by_tag.get(&key) {
                    for id in set {
                        matched.insert(id.clone());
                    }
                }
            }
            candidates = candidates.intersection(&matched).cloned().collect();
        }
        for tag in &filter.excluded_tags {
            let key = tag.trim().to_lowercase();
            if let Some(set) = self.by_tag.get(&key) {
                candidates = candidates.difference(set).cloned().collect();
            }
        }
        if let Some(kw) = &filter.text_keyword {
            let tokens = tokenize_text(kw);
            for token in tokens {
                match self.name_tokens.get(&token) {
                    Some(set) => candidates = candidates.intersection(set).cloned().collect(),
                    None => return Vec::new(),
                }
            }
        }

        candidates.into_iter().collect()
    }

    pub fn tag_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for (tag, ids) in &self.by_tag {
            counts.insert(tag.clone(), ids.len());
        }
        counts
    }

    pub fn related_tags(&self, tag: &str, limit: usize) -> Vec<(String, usize)> {
        let key = tag.trim().to_lowercase();
        let Some(preset_ids) = self.by_tag.get(&key) else {
            return Vec::new();
        };
        let mut co_counts: BTreeMap<String, usize> = BTreeMap::new();
        for pid in preset_ids {
            if let Some(tags) = self.preset_tags.get(pid) {
                for other in tags {
                    if other != &key {
                        let counter = co_counts.entry(other.clone()).or_insert(0);
                        *counter = counter.saturating_add(1);
                    }
                }
            }
        }
        let mut list: Vec<(String, usize)> = co_counts.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        if list.len() > limit {
            list.truncate(limit);
        }
        list
    }

    pub fn stats(&self) -> IndexStats {
        IndexStats {
            preset_count: self.all_ids.len(),
            unique_tags: self.by_tag.len(),
            unique_categories: self.by_category.len(),
            favorite_count: self.favorites.len(),
            factory_count: self.factory_ids.len(),
        }
    }
}

fn prune_id_from_map(map: &mut BTreeMap<String, BTreeSet<String>>, preset_id: &str) {
    let mut empty_keys = Vec::new();
    for (k, set) in map.iter_mut() {
        set.remove(preset_id);
        if set.is_empty() {
            empty_keys.push(k.clone());
        }
    }
    for k in empty_keys {
        map.remove(&k);
    }
}

pub fn build_tag_index(bank: &PresetBank) -> Result<PresetTagIndex, PresetBankSchemaError> {
    let mut index = PresetTagIndex::empty();
    for preset in &bank.presets {
        index.insert_preset(preset)?;
    }
    Ok(index)
}

#[cfg(test)]
mod tests;
