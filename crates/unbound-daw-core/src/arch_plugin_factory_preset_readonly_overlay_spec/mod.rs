use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayError {
    EmptyIdentifier {
        field: String,
    },
    FactoryLayerImmutable {
        preset_id: String,
    },
    PresetNotFound {
        preset_id: String,
    },
    PluginMismatch {
        wanted_plugin: String,
        actual_plugin: String,
    },
    BaseVersionMismatch {
        preset_id: String,
        base_revision: u64,
        current_revision: u64,
    },
    InvalidParamValue {
        param_id: String,
        reason: String,
    },
    UnknownParameter {
        preset_id: String,
        param_id: String,
    },
    DuplicateFactoryPreset {
        preset_id: String,
    },
    OverlayConflict {
        param_id: String,
        reason: String,
    },
    EmptyPatch {
        overlay_id: String,
    },
    ChecksumMismatch {
        overlay_id: String,
        recorded: u64,
        computed: u64,
    },
    RollbackOutOfBounds {
        overlay_id: String,
        index: usize,
        count: usize,
    },
    InvalidTag {
        tag: String,
    },
    OverlayNotFound {
        overlay_id: String,
    },
}

impl fmt::Display for OverlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::FactoryLayerImmutable { preset_id } => {
                write!(f, "出厂只读预设层禁止直接修改：{preset_id}")
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到指定的出厂预设：{preset_id}")
            }
            Self::PluginMismatch {
                wanted_plugin,
                actual_plugin,
            } => {
                write!(
                    f,
                    "插件标识不匹配：要求 {wanted_plugin}，实际 {actual_plugin}"
                )
            }
            Self::BaseVersionMismatch {
                preset_id,
                base_revision,
                current_revision,
            } => {
                write!(
                    f,
                    "预设 {preset_id} 的基线版本不一致：补丁基线 {base_revision}，当前出厂版本 {current_revision}"
                )
            }
            Self::InvalidParamValue { param_id, reason } => {
                write!(f, "参数 {param_id} 取值无效：{reason}")
            }
            Self::UnknownParameter {
                preset_id,
                param_id,
            } => {
                write!(f, "预设 {preset_id} 不存在参数：{param_id}")
            }
            Self::DuplicateFactoryPreset { preset_id } => {
                write!(f, "出厂预设已存在，禁止重复注册：{preset_id}")
            }
            Self::OverlayConflict { param_id, reason } => {
                write!(f, "覆盖补丁冲突（参数 {param_id}）：{reason}")
            }
            Self::EmptyPatch { overlay_id } => {
                write!(f, "用户覆盖补丁为空，无需保存：{overlay_id}")
            }
            Self::ChecksumMismatch {
                overlay_id,
                recorded,
                computed,
            } => {
                write!(
                    f,
                    "覆盖补丁 {overlay_id} 校验和不匹配：记录值 {recorded:#018x}，计算值 {computed:#018x}"
                )
            }
            Self::RollbackOutOfBounds {
                overlay_id,
                index,
                count,
            } => {
                write!(
                    f,
                    "覆盖补丁 {overlay_id} 回滚索引越界：索引 {index}，历史总数 {count}"
                )
            }
            Self::InvalidTag { tag } => {
                write!(f, "预设标签不合法：{tag}")
            }
            Self::OverlayNotFound { overlay_id } => {
                write!(f, "未找到指定的用户覆盖补丁：{overlay_id}")
            }
        }
    }
}

impl Error for OverlayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetLayerKind {
    FactoryReadOnly,
    UserOverlay,
    SessionTemporary,
}

impl fmt::Display for PresetLayerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FactoryReadOnly => write!(f, "出厂只读层"),
            Self::UserOverlay => write!(f, "用户覆盖层"),
            Self::SessionTemporary => write!(f, "会话临时层"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Normalized(f64),
    Integer(i64),
    Toggle(bool),
    Choice(String),
}

impl ParamValue {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Normalized(_) => "归一化浮点",
            Self::Integer(_) => "整数",
            Self::Toggle(_) => "开关",
            Self::Choice(_) => "枚举选项",
        }
    }

    pub fn same_value(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Normalized(a), Self::Normalized(b)) => (a - b).abs() <= 1e-9,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Toggle(a), Self::Toggle(b)) => a == b,
            (Self::Choice(a), Self::Choice(b)) => a == b,
            _ => false,
        }
    }

    fn feed_hash(&self, hasher: &mut Fnv64) {
        match self {
            Self::Normalized(v) => {
                hasher.write_u8(1);
                let bits = if *v == 0.0 {
                    0.0_f64.to_bits()
                } else {
                    v.to_bits()
                };
                hasher.write_u64(bits);
            }
            Self::Integer(v) => {
                hasher.write_u8(2);
                hasher.write_u64(*v as u64);
            }
            Self::Toggle(v) => {
                hasher.write_u8(3);
                hasher.write_u8(u8::from(*v));
            }
            Self::Choice(s) => {
                hasher.write_u8(4);
                hasher.write_str(s);
            }
        }
    }
}

impl fmt::Display for ParamValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normalized(v) => write!(f, "{v:.6}"),
            Self::Integer(v) => write!(f, "{v}"),
            Self::Toggle(v) => write!(f, "{}", if *v { "开" } else { "关" }),
            Self::Choice(s) => write!(f, "{s}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub param_id: String,
    pub display_name: String,
    pub default_value: ParamValue,
    pub min_integer: Option<i64>,
    pub max_integer: Option<i64>,
    pub allowed_choices: BTreeSet<String>,
    pub locked_in_factory: bool,
}

impl ParamSpec {
    pub fn validate_value(&self, value: &ParamValue) -> Result<(), OverlayError> {
        match (&self.default_value, value) {
            (ParamValue::Normalized(_), ParamValue::Normalized(v)) => {
                if !v.is_finite() || *v < 0.0 || *v > 1.0 {
                    return Err(OverlayError::InvalidParamValue {
                        param_id: self.param_id.clone(),
                        reason: "归一化浮点参数必须在 0.0 到 1.0 之间且为有限值".to_string(),
                    });
                }
                Ok(())
            }
            (ParamValue::Integer(_), ParamValue::Integer(v)) => {
                if let Some(min_v) = self.min_integer
                    && *v < min_v
                {
                    return Err(OverlayError::InvalidParamValue {
                        param_id: self.param_id.clone(),
                        reason: format!("整数值 {v} 小于下限 {min_v}"),
                    });
                }
                if let Some(max_v) = self.max_integer
                    && *v > max_v
                {
                    return Err(OverlayError::InvalidParamValue {
                        param_id: self.param_id.clone(),
                        reason: format!("整数值 {v} 大于上限 {max_v}"),
                    });
                }
                Ok(())
            }
            (ParamValue::Toggle(_), ParamValue::Toggle(_)) => Ok(()),
            (ParamValue::Choice(_), ParamValue::Choice(s)) => {
                if s.trim().is_empty() {
                    return Err(OverlayError::InvalidParamValue {
                        param_id: self.param_id.clone(),
                        reason: "枚举选项不能为空字符串".to_string(),
                    });
                }
                if !self.allowed_choices.is_empty() && !self.allowed_choices.contains(s) {
                    return Err(OverlayError::InvalidParamValue {
                        param_id: self.param_id.clone(),
                        reason: format!("枚举选项 {s} 不在允许集合内"),
                    });
                }
                Ok(())
            }
            _ => Err(OverlayError::InvalidParamValue {
                param_id: self.param_id.clone(),
                reason: format!(
                    "参数类型不匹配：规范要求 {}，实际传入 {}",
                    self.default_value.kind_label(),
                    value.kind_label()
                ),
            }),
        }
    }
}

struct Fnv64(u64);

impl Fnv64 {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write_u8(&mut self, byte: u8) {
        self.0 ^= u64::from(byte);
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }

    fn write_u64(&mut self, val: u64) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, text: &str) {
        self.write_u64(text.len() as u64);
        for b in text.as_bytes() {
            self.write_u8(*b);
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn require_non_empty(field: &str, value: &str) -> Result<(), OverlayError> {
    if value.trim().is_empty() {
        return Err(OverlayError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn validate_tag(tag: &str) -> Result<(), OverlayError> {
    let trimmed = tag.trim();
    if trimmed.is_empty() || trimmed.len() > 48 || trimmed.contains('\n') || trimmed.contains('\r')
    {
        return Err(OverlayError::InvalidTag {
            tag: tag.to_string(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct FactoryPreset {
    pub preset_id: String,
    pub plugin_id: String,
    pub name: String,
    pub category: String,
    pub tags: BTreeSet<String>,
    pub revision: u64,
    pub schema_version: u32,
    pub params: BTreeMap<String, ParamValue>,
    pub param_specs: BTreeMap<String, ParamSpec>,
    read_only_sealed: bool,
    fingerprint: u64,
}

impl FactoryPreset {
    #[allow(clippy::too_many_arguments)]
    pub fn seal(
        preset_id: String,
        plugin_id: String,
        name: String,
        category: String,
        tags: BTreeSet<String>,
        revision: u64,
        schema_version: u32,
        param_specs: BTreeMap<String, ParamSpec>,
        params: BTreeMap<String, ParamValue>,
    ) -> Result<Self, OverlayError> {
        require_non_empty("preset_id", &preset_id)?;
        require_non_empty("plugin_id", &plugin_id)?;
        require_non_empty("name", &name)?;
        require_non_empty("category", &category)?;
        for tag in &tags {
            validate_tag(tag)?;
        }
        for (pid, spec) in &param_specs {
            require_non_empty("param_id", pid)?;
            if spec.param_id != *pid {
                return Err(OverlayError::InvalidParamValue {
                    param_id: pid.clone(),
                    reason: "参数规范键名与内部标识不一致".to_string(),
                });
            }
            spec.validate_value(&spec.default_value)?;
        }
        for (pid, val) in &params {
            let spec = param_specs
                .get(pid)
                .ok_or_else(|| OverlayError::UnknownParameter {
                    preset_id: preset_id.clone(),
                    param_id: pid.clone(),
                })?;
            spec.validate_value(val)?;
        }
        let mut materialized = BTreeMap::new();
        for (pid, spec) in &param_specs {
            let v = params
                .get(pid)
                .cloned()
                .unwrap_or_else(|| spec.default_value.clone());
            materialized.insert(pid.clone(), v);
        }
        let mut preset = Self {
            preset_id,
            plugin_id,
            name,
            category,
            tags,
            revision,
            schema_version,
            params: materialized,
            param_specs,
            read_only_sealed: true,
            fingerprint: 0,
        };
        preset.fingerprint = preset.compute_fingerprint();
        Ok(preset)
    }

    pub fn is_sealed(&self) -> bool {
        self.read_only_sealed
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn verify_seal(&self) -> bool {
        self.read_only_sealed && self.fingerprint == self.compute_fingerprint()
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_str("factory_v1");
        hasher.write_str(&self.preset_id);
        hasher.write_str(&self.plugin_id);
        hasher.write_str(&self.name);
        hasher.write_str(&self.category);
        hasher.write_u64(self.revision);
        hasher.write_u64(u64::from(self.schema_version));
        hasher.write_u64(self.tags.len() as u64);
        for t in &self.tags {
            hasher.write_str(t);
        }
        hasher.write_u64(self.params.len() as u64);
        for (k, v) in &self.params {
            hasher.write_str(k);
            v.feed_hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn attempt_direct_edit(
        &self,
        _param_id: &str,
        _value: ParamValue,
    ) -> Result<(), OverlayError> {
        Err(OverlayError::FactoryLayerImmutable {
            preset_id: self.preset_id.clone(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamPatchOp {
    Set {
        param_id: String,
        value: ParamValue,
        prior_value: Option<ParamValue>,
    },
    ResetToFactory {
        param_id: String,
        prior_value: ParamValue,
    },
}

impl ParamPatchOp {
    pub fn param_id(&self) -> &str {
        match self {
            Self::Set { param_id, .. } | Self::ResetToFactory { param_id, .. } => param_id,
        }
    }

    fn feed_hash(&self, hasher: &mut Fnv64) {
        match self {
            Self::Set {
                param_id,
                value,
                prior_value,
            } => {
                hasher.write_u8(10);
                hasher.write_str(param_id);
                value.feed_hash(hasher);
                match prior_value {
                    Some(prev) => {
                        hasher.write_u8(1);
                        prev.feed_hash(hasher);
                    }
                    None => hasher.write_u8(0),
                }
            }
            Self::ResetToFactory {
                param_id,
                prior_value,
            } => {
                hasher.write_u8(20);
                hasher.write_str(param_id);
                prior_value.feed_hash(hasher);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserOverlayPatch {
    pub overlay_id: String,
    pub base_preset_id: String,
    pub plugin_id: String,
    pub base_revision: u64,
    pub author: String,
    pub label: String,
    pub notes: String,
    pub added_tags: BTreeSet<String>,
    pub removed_tags: BTreeSet<String>,
    pub ops: BTreeMap<String, ParamPatchOp>,
    pub checksum: u64,
    pub layer_kind: PresetLayerKind,
}

impl UserOverlayPatch {
    #[allow(clippy::too_many_arguments)]
    pub fn diff_from_effective(
        overlay_id: String,
        factory: &FactoryPreset,
        effective_params: &BTreeMap<String, ParamValue>,
        effective_tags: &BTreeSet<String>,
        author: String,
        label: String,
        notes: String,
    ) -> Result<Self, OverlayError> {
        require_non_empty("overlay_id", &overlay_id)?;
        require_non_empty("author", &author)?;
        require_non_empty("label", &label)?;
        if !factory.verify_seal() {
            return Err(OverlayError::FactoryLayerImmutable {
                preset_id: factory.preset_id.clone(),
            });
        }
        let mut ops = BTreeMap::new();
        for (pid, next_val) in effective_params {
            let spec =
                factory
                    .param_specs
                    .get(pid)
                    .ok_or_else(|| OverlayError::UnknownParameter {
                        preset_id: factory.preset_id.clone(),
                        param_id: pid.clone(),
                    })?;
            spec.validate_value(next_val)?;
            let factory_val = factory.params.get(pid);
            let changed = match factory_val {
                Some(fv) => !fv.same_value(next_val),
                None => true,
            };
            if changed {
                if spec.locked_in_factory {
                    return Err(OverlayError::OverlayConflict {
                        param_id: pid.clone(),
                        reason: "出厂锁定的只读参数不允许被用户层覆盖".to_string(),
                    });
                }
                ops.insert(
                    pid.clone(),
                    ParamPatchOp::Set {
                        param_id: pid.clone(),
                        value: next_val.clone(),
                        prior_value: factory_val.cloned(),
                    },
                );
            }
        }
        let mut added_tags = BTreeSet::new();
        let mut removed_tags = BTreeSet::new();
        for tag in effective_tags {
            validate_tag(tag)?;
            if !factory.tags.contains(tag) {
                added_tags.insert(tag.clone());
            }
        }
        for tag in &factory.tags {
            if !effective_tags.contains(tag) {
                removed_tags.insert(tag.clone());
            }
        }
        if ops.is_empty() && added_tags.is_empty() && removed_tags.is_empty() {
            return Err(OverlayError::EmptyPatch { overlay_id });
        }
        let mut patch = Self {
            overlay_id,
            base_preset_id: factory.preset_id.clone(),
            plugin_id: factory.plugin_id.clone(),
            base_revision: factory.revision,
            author,
            label,
            notes,
            added_tags,
            removed_tags,
            ops,
            checksum: 0,
            layer_kind: PresetLayerKind::UserOverlay,
        };
        patch.checksum = patch.compute_checksum();
        Ok(patch)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_str("overlay_v1");
        hasher.write_str(&self.overlay_id);
        hasher.write_str(&self.base_preset_id);
        hasher.write_str(&self.plugin_id);
        hasher.write_u64(self.base_revision);
        hasher.write_str(&self.author);
        hasher.write_str(&self.label);
        hasher.write_str(&self.notes);
        hasher.write_u64(self.added_tags.len() as u64);
        for t in &self.added_tags {
            hasher.write_str(t);
        }
        hasher.write_u64(self.removed_tags.len() as u64);
        for t in &self.removed_tags {
            hasher.write_str(t);
        }
        hasher.write_u64(self.ops.len() as u64);
        for (k, op) in &self.ops {
            hasher.write_str(k);
            op.feed_hash(&mut hasher);
        }
        hasher.finish()
    }

    pub fn verify_checksum(&self) -> Result<(), OverlayError> {
        let computed = self.compute_checksum();
        if self.checksum != computed {
            return Err(OverlayError::ChecksumMismatch {
                overlay_id: self.overlay_id.clone(),
                recorded: self.checksum,
                computed,
            });
        }
        Ok(())
    }

    pub fn validate_against(&self, factory: &FactoryPreset) -> Result<(), OverlayError> {
        self.verify_checksum()?;
        if self.layer_kind == PresetLayerKind::FactoryReadOnly {
            return Err(OverlayError::FactoryLayerImmutable {
                preset_id: factory.preset_id.clone(),
            });
        }
        if self.base_preset_id != factory.preset_id {
            return Err(OverlayError::PresetNotFound {
                preset_id: self.base_preset_id.clone(),
            });
        }
        if self.plugin_id != factory.plugin_id {
            return Err(OverlayError::PluginMismatch {
                wanted_plugin: factory.plugin_id.clone(),
                actual_plugin: self.plugin_id.clone(),
            });
        }
        if self.base_revision != factory.revision {
            return Err(OverlayError::BaseVersionMismatch {
                preset_id: factory.preset_id.clone(),
                base_revision: self.base_revision,
                current_revision: factory.revision,
            });
        }
        for (pid, op) in &self.ops {
            if op.param_id() != pid {
                return Err(OverlayError::OverlayConflict {
                    param_id: pid.clone(),
                    reason: "补丁操作键名与内部参数标识不一致".to_string(),
                });
            }
            let spec =
                factory
                    .param_specs
                    .get(pid)
                    .ok_or_else(|| OverlayError::UnknownParameter {
                        preset_id: factory.preset_id.clone(),
                        param_id: pid.clone(),
                    })?;
            if spec.locked_in_factory {
                return Err(OverlayError::OverlayConflict {
                    param_id: pid.clone(),
                    reason: "出厂锁定的只读参数不允许应用覆盖操作".to_string(),
                });
            }
            if let ParamPatchOp::Set { value, .. } = op {
                spec.validate_value(value)?;
            }
        }
        for tag in &self.added_tags {
            validate_tag(tag)?;
        }
        for tag in &self.removed_tags {
            validate_tag(tag)?;
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty() && self.added_tags.is_empty() && self.removed_tags.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectivePresetView {
    pub preset_id: String,
    pub plugin_id: String,
    pub name: String,
    pub base_revision: u64,
    pub overlay_id: Option<String>,
    pub tags: BTreeSet<String>,
    pub params: BTreeMap<String, ParamValue>,
    pub overridden_params: BTreeSet<String>,
    pub session_dirty_params: BTreeSet<String>,
    pub is_dirty: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayHistoryEntry {
    pub seq: u64,
    pub summary: String,
    pub patch: UserOverlayPatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseReport {
    pub overlay_id: String,
    pub from_revision: u64,
    pub to_revision: u64,
    pub kept_params: BTreeSet<String>,
    pub dropped_unknown_params: BTreeSet<String>,
    pub dropped_locked_params: BTreeSet<String>,
    pub dropped_invalid_params: BTreeSet<String>,
    pub dropped_redundant_params: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditReport {
    pub factory_count: usize,
    pub overlay_count: usize,
    pub active_overlay_count: usize,
    pub total_overridden_params: usize,
    pub sealed_integrity_ok: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FactoryPresetRegistry {
    factories: BTreeMap<String, FactoryPreset>,
    overlays: BTreeMap<String, UserOverlayPatch>,
    active_by_preset: BTreeMap<String, String>,
    history_by_overlay: BTreeMap<String, Vec<OverlayHistoryEntry>>,
    next_seq: u64,
}

impl FactoryPresetRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_factory_preset(&mut self, preset: FactoryPreset) -> Result<(), OverlayError> {
        if !preset.verify_seal() {
            return Err(OverlayError::FactoryLayerImmutable {
                preset_id: preset.preset_id.clone(),
            });
        }
        if self.factories.contains_key(&preset.preset_id) {
            return Err(OverlayError::DuplicateFactoryPreset {
                preset_id: preset.preset_id.clone(),
            });
        }
        self.factories.insert(preset.preset_id.clone(), preset);
        Ok(())
    }

    pub fn upgrade_factory_revision(&mut self, preset: FactoryPreset) -> Result<(), OverlayError> {
        if !preset.verify_seal() {
            return Err(OverlayError::FactoryLayerImmutable {
                preset_id: preset.preset_id.clone(),
            });
        }
        let current =
            self.factories
                .get(&preset.preset_id)
                .ok_or_else(|| OverlayError::PresetNotFound {
                    preset_id: preset.preset_id.clone(),
                })?;
        if preset.plugin_id != current.plugin_id {
            return Err(OverlayError::PluginMismatch {
                wanted_plugin: current.plugin_id.clone(),
                actual_plugin: preset.plugin_id.clone(),
            });
        }
        if preset.revision <= current.revision {
            return Err(OverlayError::BaseVersionMismatch {
                preset_id: preset.preset_id.clone(),
                base_revision: preset.revision,
                current_revision: current.revision,
            });
        }
        self.factories.insert(preset.preset_id.clone(), preset);
        Ok(())
    }

    pub fn get_factory_preset(&self, preset_id: &str) -> Option<&FactoryPreset> {
        self.factories.get(preset_id)
    }

    pub fn get_overlay(&self, overlay_id: &str) -> Option<&UserOverlayPatch> {
        self.overlays.get(overlay_id)
    }

    pub fn try_mutate_factory_param(
        &self,
        preset_id: &str,
        param_id: &str,
        value: ParamValue,
    ) -> Result<(), OverlayError> {
        let factory =
            self.factories
                .get(preset_id)
                .ok_or_else(|| OverlayError::PresetNotFound {
                    preset_id: preset_id.to_string(),
                })?;
        factory.attempt_direct_edit(param_id, value)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_overlay_from_effective(
        &mut self,
        overlay_id: String,
        preset_id: &str,
        effective_params: &BTreeMap<String, ParamValue>,
        effective_tags: &BTreeSet<String>,
        author: String,
        label: String,
        notes: String,
    ) -> Result<UserOverlayPatch, OverlayError> {
        let factory =
            self.factories
                .get(preset_id)
                .ok_or_else(|| OverlayError::PresetNotFound {
                    preset_id: preset_id.to_string(),
                })?;
        let patch = UserOverlayPatch::diff_from_effective(
            overlay_id,
            factory,
            effective_params,
            effective_tags,
            author,
            label,
            notes,
        )?;
        self.apply_overlay_patch(patch.clone())?;
        Ok(patch)
    }

    pub fn apply_overlay_patch(&mut self, patch: UserOverlayPatch) -> Result<(), OverlayError> {
        let factory = self.factories.get(&patch.base_preset_id).ok_or_else(|| {
            OverlayError::PresetNotFound {
                preset_id: patch.base_preset_id.clone(),
            }
        })?;
        patch.validate_against(factory)?;
        self.next_seq += 1;
        let summary = format!(
            "保存覆盖层 {}（{} 项参数变更，+{} / -{} 标签）",
            patch.label,
            patch.ops.len(),
            patch.added_tags.len(),
            patch.removed_tags.len()
        );
        self.history_by_overlay
            .entry(patch.overlay_id.clone())
            .or_default()
            .push(OverlayHistoryEntry {
                seq: self.next_seq,
                summary,
                patch: patch.clone(),
            });
        self.active_by_preset
            .insert(patch.base_preset_id.clone(), patch.overlay_id.clone());
        self.overlays.insert(patch.overlay_id.clone(), patch);
        Ok(())
    }

    pub fn resolve_effective(
        &self,
        preset_id: &str,
        session_overrides: Option<&BTreeMap<String, ParamValue>>,
    ) -> Result<EffectivePresetView, OverlayError> {
        let factory =
            self.factories
                .get(preset_id)
                .ok_or_else(|| OverlayError::PresetNotFound {
                    preset_id: preset_id.to_string(),
                })?;
        let mut params = factory.params.clone();
        let mut tags = factory.tags.clone();
        let mut overridden_params = BTreeSet::new();
        let mut overlay_id_out = None;
        if let Some(active_id) = self.active_by_preset.get(preset_id)
            && let Some(patch) = self.overlays.get(active_id)
        {
            patch.validate_against(factory)?;
            overlay_id_out = Some(active_id.clone());
            for (pid, op) in &patch.ops {
                match op {
                    ParamPatchOp::Set { value, .. } => {
                        params.insert(pid.clone(), value.clone());
                        overridden_params.insert(pid.clone());
                    }
                    ParamPatchOp::ResetToFactory { .. } => {
                        if let Some(fv) = factory.params.get(pid) {
                            params.insert(pid.clone(), fv.clone());
                        }
                        overridden_params.remove(pid);
                    }
                }
            }
            for t in &patch.removed_tags {
                tags.remove(t);
            }
            for t in &patch.added_tags {
                tags.insert(t.clone());
            }
        }
        let mut session_dirty_params = BTreeSet::new();
        if let Some(sess) = session_overrides {
            for (pid, val) in sess {
                let spec =
                    factory
                        .param_specs
                        .get(pid)
                        .ok_or_else(|| OverlayError::UnknownParameter {
                            preset_id: factory.preset_id.clone(),
                            param_id: pid.clone(),
                        })?;
                spec.validate_value(val)?;
                if spec.locked_in_factory {
                    return Err(OverlayError::OverlayConflict {
                        param_id: pid.clone(),
                        reason: "出厂锁定的只读参数不允许会话临时层覆盖".to_string(),
                    });
                }
                let base_same = params.get(pid).is_some_and(|cur| cur.same_value(val));
                if !base_same {
                    params.insert(pid.clone(), val.clone());
                    session_dirty_params.insert(pid.clone());
                }
            }
        }
        let is_dirty = !session_dirty_params.is_empty();
        Ok(EffectivePresetView {
            preset_id: factory.preset_id.clone(),
            plugin_id: factory.plugin_id.clone(),
            name: factory.name.clone(),
            base_revision: factory.revision,
            overlay_id: overlay_id_out,
            tags,
            params,
            overridden_params,
            session_dirty_params,
            is_dirty,
        })
    }

    pub fn revert_param_to_factory(
        &mut self,
        preset_id: &str,
        param_id: &str,
    ) -> Result<bool, OverlayError> {
        let active_id = match self.active_by_preset.get(preset_id) {
            Some(id) => id.clone(),
            None => return Ok(false),
        };
        let mut patch = self.overlays.get(&active_id).cloned().ok_or_else(|| {
            OverlayError::OverlayNotFound {
                overlay_id: active_id.clone(),
            }
        })?;
        let removed = patch.ops.remove(param_id).is_some();
        if !removed {
            return Ok(false);
        }
        if patch.is_empty() {
            self.overlays.remove(&active_id);
            self.active_by_preset.remove(preset_id);
        } else {
            patch.checksum = patch.compute_checksum();
            self.next_seq += 1;
            self.history_by_overlay
                .entry(active_id.clone())
                .or_default()
                .push(OverlayHistoryEntry {
                    seq: self.next_seq,
                    summary: format!("将参数 {param_id} 恢复为出厂默认值"),
                    patch: patch.clone(),
                });
            self.overlays.insert(active_id, patch);
        }
        Ok(true)
    }

    pub fn reset_preset_to_factory(&mut self, preset_id: &str) -> Result<bool, OverlayError> {
        if !self.factories.contains_key(preset_id) {
            return Err(OverlayError::PresetNotFound {
                preset_id: preset_id.to_string(),
            });
        }
        Ok(self.active_by_preset.remove(preset_id).is_some())
    }

    pub fn rollback_overlay(
        &mut self,
        overlay_id: &str,
        history_index: usize,
    ) -> Result<UserOverlayPatch, OverlayError> {
        let entries = self.history_by_overlay.get(overlay_id).ok_or_else(|| {
            OverlayError::OverlayNotFound {
                overlay_id: overlay_id.to_string(),
            }
        })?;
        let entry =
            entries
                .get(history_index)
                .ok_or_else(|| OverlayError::RollbackOutOfBounds {
                    overlay_id: overlay_id.to_string(),
                    index: history_index,
                    count: entries.len(),
                })?;
        let restored = entry.patch.clone();
        let factory = self
            .factories
            .get(&restored.base_preset_id)
            .ok_or_else(|| OverlayError::PresetNotFound {
                preset_id: restored.base_preset_id.clone(),
            })?;
        restored.validate_against(factory)?;
        self.overlays
            .insert(restored.overlay_id.clone(), restored.clone());
        self.active_by_preset
            .insert(restored.base_preset_id.clone(), restored.overlay_id.clone());
        Ok(restored)
    }

    pub fn rebase_overlay_to_latest_factory(
        &mut self,
        overlay_id: &str,
    ) -> Result<RebaseReport, OverlayError> {
        let old_patch = self.overlays.get(overlay_id).cloned().ok_or_else(|| {
            OverlayError::OverlayNotFound {
                overlay_id: overlay_id.to_string(),
            }
        })?;
        old_patch.verify_checksum()?;
        let factory = self
            .factories
            .get(&old_patch.base_preset_id)
            .ok_or_else(|| OverlayError::PresetNotFound {
                preset_id: old_patch.base_preset_id.clone(),
            })?;
        let mut kept_params = BTreeSet::new();
        let mut dropped_unknown_params = BTreeSet::new();
        let mut dropped_locked_params = BTreeSet::new();
        let mut dropped_invalid_params = BTreeSet::new();
        let mut dropped_redundant_params = BTreeSet::new();
        let mut next_ops = BTreeMap::new();
        for (pid, op) in old_patch.ops {
            let Some(spec) = factory.param_specs.get(&pid) else {
                dropped_unknown_params.insert(pid);
                continue;
            };
            if spec.locked_in_factory {
                dropped_locked_params.insert(pid);
                continue;
            }
            match op {
                ParamPatchOp::Set { value, .. } => {
                    if spec.validate_value(&value).is_err() {
                        dropped_invalid_params.insert(pid);
                        continue;
                    }
                    let fv = factory.params.get(&pid);
                    if fv.is_some_and(|base| base.same_value(&value)) {
                        dropped_redundant_params.insert(pid);
                        continue;
                    }
                    kept_params.insert(pid.clone());
                    next_ops.insert(
                        pid.clone(),
                        ParamPatchOp::Set {
                            param_id: pid,
                            value,
                            prior_value: fv.cloned(),
                        },
                    );
                }
                ParamPatchOp::ResetToFactory { .. } => {
                    dropped_redundant_params.insert(pid);
                }
            }
        }
        let mut next_patch = UserOverlayPatch {
            overlay_id: old_patch.overlay_id.clone(),
            base_preset_id: factory.preset_id.clone(),
            plugin_id: factory.plugin_id.clone(),
            base_revision: factory.revision,
            author: old_patch.author,
            label: old_patch.label,
            notes: old_patch.notes,
            added_tags: old_patch.added_tags,
            removed_tags: old_patch.removed_tags,
            ops: next_ops,
            checksum: 0,
            layer_kind: PresetLayerKind::UserOverlay,
        };
        let report = RebaseReport {
            overlay_id: old_patch.overlay_id.clone(),
            from_revision: old_patch.base_revision,
            to_revision: factory.revision,
            kept_params,
            dropped_unknown_params,
            dropped_locked_params,
            dropped_invalid_params,
            dropped_redundant_params,
        };
        if next_patch.is_empty() {
            self.overlays.remove(overlay_id);
            self.active_by_preset.remove(&factory.preset_id);
        } else {
            next_patch.checksum = next_patch.compute_checksum();
            self.next_seq += 1;
            self.history_by_overlay
                .entry(overlay_id.to_string())
                .or_default()
                .push(OverlayHistoryEntry {
                    seq: self.next_seq,
                    summary: format!(
                        "从基线版本 {} 变基到 {}",
                        report.from_revision, report.to_revision
                    ),
                    patch: next_patch.clone(),
                });
            self.overlays.insert(overlay_id.to_string(), next_patch);
        }
        Ok(report)
    }

    pub fn history_of(&self, overlay_id: &str) -> &[OverlayHistoryEntry] {
        self.history_by_overlay
            .get(overlay_id)
            .map_or(&[], Vec::as_slice)
    }

    pub fn audit_summary(&self) -> RegistryAuditReport {
        let sealed_integrity_ok = self.factories.values().all(FactoryPreset::verify_seal)
            && self.overlays.values().all(|p| p.verify_checksum().is_ok());
        let total_overridden_params = self
            .active_by_preset
            .values()
            .filter_map(|oid| self.overlays.get(oid))
            .map(|p| p.ops.len())
            .sum();
        RegistryAuditReport {
            factory_count: self.factories.len(),
            overlay_count: self.overlays.len(),
            active_overlay_count: self.active_by_preset.len(),
            total_overridden_params,
            sealed_integrity_ok,
        }
    }
}

#[cfg(test)]
mod tests;
