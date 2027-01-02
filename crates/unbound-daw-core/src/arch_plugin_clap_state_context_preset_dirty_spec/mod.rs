use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateContextKind {
    ForProject,
    ForPreset,
    ForDuplicate,
}

impl StateContextKind {
    pub fn discriminant_byte(self) -> u8 {
        match self {
            Self::ForProject => 1,
            Self::ForPreset => 2,
            Self::ForDuplicate => 3,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ForProject => "工程上下文",
            Self::ForPreset => "预设上下文",
            Self::ForDuplicate => "复制上下文",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldScope {
    MusicalParam,
    ModulationMatrix,
    ProjectMediaRef,
    TrackRoutingBinding,
    HostInstanceIdentity,
    MidiLearnBinding,
    EditorLayoutHint,
    TransientRuntimeCache,
}

impl FieldScope {
    pub fn discriminant_byte(self) -> u8 {
        match self {
            Self::MusicalParam => 1,
            Self::ModulationMatrix => 2,
            Self::ProjectMediaRef => 3,
            Self::TrackRoutingBinding => 4,
            Self::HostInstanceIdentity => 5,
            Self::MidiLearnBinding => 6,
            Self::EditorLayoutHint => 7,
            Self::TransientRuntimeCache => 8,
        }
    }

    pub fn affects_preset_dirty(self) -> bool {
        matches!(self, Self::MusicalParam | Self::ModulationMatrix)
    }

    pub fn affects_project_dirty(self) -> bool {
        !matches!(self, Self::TransientRuntimeCache)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::MusicalParam => "音乐参数",
            Self::ModulationMatrix => "调制矩阵",
            Self::ProjectMediaRef => "工程媒体引用",
            Self::TrackRoutingBinding => "轨道路由绑定",
            Self::HostInstanceIdentity => "宿主实例标识",
            Self::MidiLearnBinding => "MIDI映射绑定",
            Self::EditorLayoutHint => "编辑器布局提示",
            Self::TransientRuntimeCache => "瞬态运行缓存",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirtyReason {
    ParamEdited,
    ModulationEdited,
    MediaRefChanged,
    RoutingChanged,
    IdentityAssigned,
    MidiLearnChanged,
    EditorLayoutChanged,
    PresetLoaded,
    ProjectLoaded,
    DuplicatedInstance,
    ExternalStateInvalidated,
}

impl DirtyReason {
    pub fn from_scope(scope: FieldScope) -> Self {
        match scope {
            FieldScope::MusicalParam => Self::ParamEdited,
            FieldScope::ModulationMatrix => Self::ModulationEdited,
            FieldScope::ProjectMediaRef => Self::MediaRefChanged,
            FieldScope::TrackRoutingBinding => Self::RoutingChanged,
            FieldScope::HostInstanceIdentity => Self::IdentityAssigned,
            FieldScope::MidiLearnBinding => Self::MidiLearnChanged,
            FieldScope::EditorLayoutHint => Self::EditorLayoutChanged,
            FieldScope::TransientRuntimeCache => Self::ExternalStateInvalidated,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateContextError {
    EmptyPluginId,
    InvalidInstanceId {
        instance_id: u64,
    },
    EmptyFieldKey,
    PluginIdMismatch {
        expected: String,
        actual: String,
    },
    FormatVersionIncompatible {
        supported_major: u32,
        actual_major: u32,
    },
    ContextMismatch {
        expected: StateContextKind,
        actual: StateContextKind,
    },
    DuplicateInstanceIdUnchanged {
        instance_id: u64,
    },
    SnapshotDigestMismatch {
        expected: u64,
        actual: u64,
    },
    ForbiddenScopeLeaked {
        context: StateContextKind,
        scope: FieldScope,
        key: String,
    },
    PayloadBudgetExceeded {
        max_bytes: usize,
        actual_bytes: usize,
    },
    FieldCountExceeded {
        max_fields: usize,
        actual_fields: usize,
    },
    MissingRequiredIdentity,
    FieldKeyLocked {
        key: String,
    },
}

impl fmt::Display for StateContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::InvalidInstanceId { instance_id } => {
                write!(f, "宿主实例标识无效，当前值为 {}", instance_id)
            }
            Self::EmptyFieldKey => write!(f, "状态字段键名不能为空"),
            Self::PluginIdMismatch { expected, actual } => {
                write!(f, "插件标识不匹配，预期 {}，实际 {}", expected, actual)
            }
            Self::FormatVersionIncompatible {
                supported_major,
                actual_major,
            } => write!(
                f,
                "状态格式主版本不兼容，支持 {}，实际 {}",
                supported_major, actual_major
            ),
            Self::ContextMismatch { expected, actual } => write!(
                f,
                "状态上下文类型不匹配，预期 {}，实际 {}",
                expected.display_name(),
                actual.display_name()
            ),
            Self::DuplicateInstanceIdUnchanged { instance_id } => {
                write!(
                    f,
                    "复制上下文必须分配新的实例标识，不能复用 {}",
                    instance_id
                )
            }
            Self::SnapshotDigestMismatch { expected, actual } => {
                write!(
                    f,
                    "状态快照校验摘要不一致，预期 {:#x}，实际 {:#x}",
                    expected, actual
                )
            }
            Self::ForbiddenScopeLeaked {
                context,
                scope,
                key,
            } => write!(
                f,
                "{}检测到越界隔离作用域 {}，字段键名为 {}",
                context.display_name(),
                scope.display_name(),
                key
            ),
            Self::PayloadBudgetExceeded {
                max_bytes,
                actual_bytes,
            } => write!(
                f,
                "状态载荷字节数超出预算上限 {}，实际为 {}",
                max_bytes, actual_bytes
            ),
            Self::FieldCountExceeded {
                max_fields,
                actual_fields,
            } => write!(
                f,
                "状态字段数量超出上限 {}，实际为 {}",
                max_fields, actual_fields
            ),
            Self::MissingRequiredIdentity => write!(f, "工程或实例缺少必要的宿主实例标识字段"),
            Self::FieldKeyLocked { key } => write!(f, "状态字段 {} 已被锁定，禁止直接覆写", key),
        }
    }
}

impl std::error::Error for StateContextError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateFieldEntry {
    pub key: String,
    pub scope: FieldScope,
    pub payload: Vec<u8>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextLimits {
    pub max_payload_bytes: usize,
    pub max_field_count: usize,
}

impl Default for ContextLimits {
    fn default() -> Self {
        Self {
            max_payload_bytes: 16 * 1024 * 1024,
            max_field_count: 8192,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationPolicy {
    pub context: StateContextKind,
    pub allowed_save_scopes: BTreeSet<FieldScope>,
    pub allowed_load_scopes: BTreeSet<FieldScope>,
    pub preserved_on_load_scopes: BTreeSet<FieldScope>,
    pub regenerate_identity: bool,
}

impl IsolationPolicy {
    pub fn for_context(context: StateContextKind) -> Self {
        let mut allowed_save_scopes = BTreeSet::new();
        let mut allowed_load_scopes = BTreeSet::new();
        let mut preserved_on_load_scopes = BTreeSet::new();
        let regenerate_identity = match context {
            StateContextKind::ForProject => {
                for scope in [
                    FieldScope::MusicalParam,
                    FieldScope::ModulationMatrix,
                    FieldScope::ProjectMediaRef,
                    FieldScope::TrackRoutingBinding,
                    FieldScope::HostInstanceIdentity,
                    FieldScope::MidiLearnBinding,
                    FieldScope::EditorLayoutHint,
                ] {
                    allowed_save_scopes.insert(scope);
                    allowed_load_scopes.insert(scope);
                }
                false
            }
            StateContextKind::ForPreset => {
                for scope in [FieldScope::MusicalParam, FieldScope::ModulationMatrix] {
                    allowed_save_scopes.insert(scope);
                    allowed_load_scopes.insert(scope);
                }
                for scope in [
                    FieldScope::ProjectMediaRef,
                    FieldScope::TrackRoutingBinding,
                    FieldScope::HostInstanceIdentity,
                    FieldScope::MidiLearnBinding,
                    FieldScope::EditorLayoutHint,
                ] {
                    preserved_on_load_scopes.insert(scope);
                }
                false
            }
            StateContextKind::ForDuplicate => {
                for scope in [
                    FieldScope::MusicalParam,
                    FieldScope::ModulationMatrix,
                    FieldScope::ProjectMediaRef,
                    FieldScope::TrackRoutingBinding,
                    FieldScope::MidiLearnBinding,
                    FieldScope::EditorLayoutHint,
                ] {
                    allowed_save_scopes.insert(scope);
                    allowed_load_scopes.insert(scope);
                }
                preserved_on_load_scopes.insert(FieldScope::HostInstanceIdentity);
                true
            }
        };
        Self {
            context,
            allowed_save_scopes,
            allowed_load_scopes,
            preserved_on_load_scopes,
            regenerate_identity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextStateSnapshot {
    pub context: StateContextKind,
    pub plugin_id: String,
    pub format_major: u32,
    pub source_instance_id: u64,
    pub fields: BTreeMap<String, StateFieldEntry>,
    pub digest: u64,
}

impl ContextStateSnapshot {
    pub fn total_payload_bytes(&self) -> usize {
        self.fields.values().map(|entry| entry.payload.len()).sum()
    }

    pub fn compute_digest(&self) -> u64 {
        compute_snapshot_digest(
            self.context,
            &self.plugin_id,
            self.format_major,
            &self.fields,
        )
    }

    pub fn verify_integrity(
        &self,
        expected_context: StateContextKind,
        expected_plugin_id: &str,
        supported_major: u32,
        limits: &ContextLimits,
    ) -> Result<(), StateContextError> {
        if self.context != expected_context {
            return Err(StateContextError::ContextMismatch {
                expected: expected_context,
                actual: self.context,
            });
        }
        if self.plugin_id != expected_plugin_id {
            return Err(StateContextError::PluginIdMismatch {
                expected: expected_plugin_id.to_owned(),
                actual: self.plugin_id.clone(),
            });
        }
        if self.format_major != supported_major {
            return Err(StateContextError::FormatVersionIncompatible {
                supported_major,
                actual_major: self.format_major,
            });
        }
        if self.fields.len() > limits.max_field_count {
            return Err(StateContextError::FieldCountExceeded {
                max_fields: limits.max_field_count,
                actual_fields: self.fields.len(),
            });
        }
        let payload_bytes = self.total_payload_bytes();
        if payload_bytes > limits.max_payload_bytes {
            return Err(StateContextError::PayloadBudgetExceeded {
                max_bytes: limits.max_payload_bytes,
                actual_bytes: payload_bytes,
            });
        }
        let policy = IsolationPolicy::for_context(expected_context);
        for (key, entry) in &self.fields {
            if key.is_empty() || entry.key.is_empty() {
                return Err(StateContextError::EmptyFieldKey);
            }
            if !policy.allowed_load_scopes.contains(&entry.scope) {
                return Err(StateContextError::ForbiddenScopeLeaked {
                    context: expected_context,
                    scope: entry.scope,
                    key: key.clone(),
                });
            }
        }
        let actual_digest = self.compute_digest();
        if self.digest != actual_digest {
            return Err(StateContextError::SnapshotDigestMismatch {
                expected: self.digest,
                actual: actual_digest,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyStateTracker {
    pub project_dirty: bool,
    pub preset_dirty: bool,
    pub current_revision: u64,
    pub saved_project_revision: u64,
    pub saved_preset_revision: u64,
    pub baseline_project_digest: u64,
    pub baseline_preset_digest: u64,
    pub dirty_scopes: BTreeSet<FieldScope>,
    pub dirty_keys: BTreeSet<String>,
    pub dirty_reasons: BTreeSet<DirtyReason>,
    pub save_epoch: u64,
    pub load_epoch: u64,
    pub duplicate_count: u64,
}

impl DirtyStateTracker {
    pub fn new(initial_project_digest: u64, initial_preset_digest: u64) -> Self {
        Self {
            project_dirty: false,
            preset_dirty: false,
            current_revision: 0,
            saved_project_revision: 0,
            saved_preset_revision: 0,
            baseline_project_digest: initial_project_digest,
            baseline_preset_digest: initial_preset_digest,
            dirty_scopes: BTreeSet::new(),
            dirty_keys: BTreeSet::new(),
            dirty_reasons: BTreeSet::new(),
            save_epoch: 0,
            load_epoch: 0,
            duplicate_count: 0,
        }
    }

    pub fn is_clean(&self) -> bool {
        !self.project_dirty && !self.preset_dirty
    }

    fn record_mutation(&mut self, scope: FieldScope, key: &str, reason: DirtyReason) {
        self.current_revision = self.current_revision.saturating_add(1);
        if scope.affects_project_dirty() {
            self.project_dirty = true;
            self.dirty_scopes.insert(scope);
            self.dirty_keys.insert(key.to_owned());
            self.dirty_reasons.insert(reason);
        }
        if scope.affects_preset_dirty() {
            self.preset_dirty = true;
        }
    }

    fn reconcile_baselines(&mut self, current_project_digest: u64, current_preset_digest: u64) {
        if current_project_digest == self.baseline_project_digest {
            self.project_dirty = false;
            self.dirty_scopes.clear();
            self.dirty_keys.clear();
            self.dirty_reasons.clear();
        }
        if current_preset_digest == self.baseline_preset_digest {
            self.preset_dirty = false;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadReport {
    pub context: StateContextKind,
    pub applied_keys: BTreeSet<String>,
    pub preserved_keys: BTreeSet<String>,
    pub skipped_locked_keys: BTreeSet<String>,
    pub removed_keys: BTreeSet<String>,
    pub resulting_project_dirty: bool,
    pub resulting_preset_dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateContextCoordinator {
    plugin_id: String,
    format_major: u32,
    instance_id: u64,
    limits: ContextLimits,
    fields: BTreeMap<String, StateFieldEntry>,
    locked_keys: BTreeSet<String>,
    dirty: DirtyStateTracker,
}

impl StateContextCoordinator {
    pub fn new(
        plugin_id: impl Into<String>,
        format_major: u32,
        instance_id: u64,
        limits: ContextLimits,
    ) -> Result<Self, StateContextError> {
        let plugin_id = plugin_id.into();
        if plugin_id.trim().is_empty() {
            return Err(StateContextError::EmptyPluginId);
        }
        if instance_id == 0 {
            return Err(StateContextError::InvalidInstanceId { instance_id });
        }
        let mut fields = BTreeMap::new();
        fields.insert(
            "host.instance_id".to_owned(),
            StateFieldEntry {
                key: "host.instance_id".to_owned(),
                scope: FieldScope::HostInstanceIdentity,
                payload: instance_id.to_le_bytes().to_vec(),
                revision: 0,
            },
        );
        let project_digest = compute_scoped_digest(
            StateContextKind::ForProject,
            &plugin_id,
            format_major,
            &fields,
        );
        let preset_digest = compute_scoped_digest(
            StateContextKind::ForPreset,
            &plugin_id,
            format_major,
            &fields,
        );
        Ok(Self {
            plugin_id,
            format_major,
            instance_id,
            limits,
            fields,
            locked_keys: BTreeSet::new(),
            dirty: DirtyStateTracker::new(project_digest, preset_digest),
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn format_major(&self) -> u32 {
        self.format_major
    }

    pub fn instance_id(&self) -> u64 {
        self.instance_id
    }

    pub fn limits(&self) -> &ContextLimits {
        &self.limits
    }

    pub fn dirty_tracker(&self) -> &DirtyStateTracker {
        &self.dirty
    }

    pub fn get_field(&self, key: &str) -> Option<&StateFieldEntry> {
        self.fields.get(key)
    }

    pub fn field_count(&self) -> usize {
        self.fields.len()
    }

    pub fn lock_key(&mut self, key: impl Into<String>) -> Result<(), StateContextError> {
        let key = key.into();
        if key.is_empty() {
            return Err(StateContextError::EmptyFieldKey);
        }
        self.locked_keys.insert(key);
        Ok(())
    }

    pub fn unlock_key(&mut self, key: &str) {
        self.locked_keys.remove(key);
    }

    pub fn is_locked(&self, key: &str) -> bool {
        self.locked_keys.contains(key)
    }

    pub fn set_field(
        &mut self,
        key: impl Into<String>,
        scope: FieldScope,
        payload: Vec<u8>,
    ) -> Result<(), StateContextError> {
        let key = key.into();
        if key.is_empty() {
            return Err(StateContextError::EmptyFieldKey);
        }
        if self.locked_keys.contains(&key) {
            return Err(StateContextError::FieldKeyLocked { key });
        }
        let existing_bytes: usize = self
            .fields
            .iter()
            .filter(|(existing_key, _)| existing_key.as_str() != key.as_str())
            .map(|(_, entry)| entry.payload.len())
            .sum();
        let next_bytes = existing_bytes.saturating_add(payload.len());
        if next_bytes > self.limits.max_payload_bytes {
            return Err(StateContextError::PayloadBudgetExceeded {
                max_bytes: self.limits.max_payload_bytes,
                actual_bytes: next_bytes,
            });
        }
        let next_count = if self.fields.contains_key(&key) {
            self.fields.len()
        } else {
            self.fields.len().saturating_add(1)
        };
        if next_count > self.limits.max_field_count {
            return Err(StateContextError::FieldCountExceeded {
                max_fields: self.limits.max_field_count,
                actual_fields: next_count,
            });
        }
        let changed = match self.fields.get(&key) {
            Some(previous) => previous.scope != scope || previous.payload != payload,
            None => true,
        };
        if !changed {
            return Ok(());
        }
        let next_rev = self.dirty.current_revision.saturating_add(1);
        self.fields.insert(
            key.clone(),
            StateFieldEntry {
                key: key.clone(),
                scope,
                payload,
                revision: next_rev,
            },
        );
        self.dirty
            .record_mutation(scope, &key, DirtyReason::from_scope(scope));
        let project_digest = self.current_digest(StateContextKind::ForProject);
        let preset_digest = self.current_digest(StateContextKind::ForPreset);
        self.dirty
            .reconcile_baselines(project_digest, preset_digest);
        Ok(())
    }

    pub fn remove_field(
        &mut self,
        key: &str,
    ) -> Result<Option<StateFieldEntry>, StateContextError> {
        if self.locked_keys.contains(key) {
            return Err(StateContextError::FieldKeyLocked {
                key: key.to_owned(),
            });
        }
        let removed = self.fields.remove(key);
        if let Some(ref entry) = removed {
            self.dirty
                .record_mutation(entry.scope, key, DirtyReason::from_scope(entry.scope));
            let project_digest = self.current_digest(StateContextKind::ForProject);
            let preset_digest = self.current_digest(StateContextKind::ForPreset);
            self.dirty
                .reconcile_baselines(project_digest, preset_digest);
        }
        Ok(removed)
    }

    pub fn invalidate_external(&mut self, key: impl Into<String>, scope: FieldScope) {
        let key = key.into();
        self.dirty
            .record_mutation(scope, &key, DirtyReason::ExternalStateInvalidated);
    }

    pub fn save_with_context(
        &mut self,
        context: StateContextKind,
    ) -> Result<ContextStateSnapshot, StateContextError> {
        let policy = IsolationPolicy::for_context(context);
        let mut filtered = BTreeMap::new();
        for (key, entry) in &self.fields {
            if policy.allowed_save_scopes.contains(&entry.scope) {
                filtered.insert(key.clone(), entry.clone());
            }
        }
        if filtered.len() > self.limits.max_field_count {
            return Err(StateContextError::FieldCountExceeded {
                max_fields: self.limits.max_field_count,
                actual_fields: filtered.len(),
            });
        }
        let total_bytes: usize = filtered.values().map(|entry| entry.payload.len()).sum();
        if total_bytes > self.limits.max_payload_bytes {
            return Err(StateContextError::PayloadBudgetExceeded {
                max_bytes: self.limits.max_payload_bytes,
                actual_bytes: total_bytes,
            });
        }
        let digest =
            compute_snapshot_digest(context, &self.plugin_id, self.format_major, &filtered);
        match context {
            StateContextKind::ForProject => {
                self.dirty.baseline_project_digest = digest;
                self.dirty.saved_project_revision = self.dirty.current_revision;
                self.dirty.project_dirty = false;
                self.dirty.dirty_scopes.clear();
                self.dirty.dirty_keys.clear();
                self.dirty.dirty_reasons.clear();
                self.dirty.save_epoch = self.dirty.save_epoch.saturating_add(1);
            }
            StateContextKind::ForPreset => {
                self.dirty.baseline_preset_digest = digest;
                self.dirty.saved_preset_revision = self.dirty.current_revision;
                self.dirty.preset_dirty = false;
                self.dirty.save_epoch = self.dirty.save_epoch.saturating_add(1);
            }
            StateContextKind::ForDuplicate => {}
        }
        Ok(ContextStateSnapshot {
            context,
            plugin_id: self.plugin_id.clone(),
            format_major: self.format_major,
            source_instance_id: self.instance_id,
            fields: filtered,
            digest,
        })
    }

    pub fn load_with_context(
        &mut self,
        snapshot: &ContextStateSnapshot,
        context: StateContextKind,
    ) -> Result<LoadReport, StateContextError> {
        snapshot.verify_integrity(context, &self.plugin_id, self.format_major, &self.limits)?;
        let policy = IsolationPolicy::for_context(context);
        let mut next_fields = BTreeMap::new();
        let mut applied_keys = BTreeSet::new();
        let mut preserved_keys = BTreeSet::new();
        let mut skipped_locked_keys = BTreeSet::new();
        let mut removed_keys = BTreeSet::new();

        match context {
            StateContextKind::ForProject => {
                if !snapshot.fields.contains_key("host.instance_id") {
                    return Err(StateContextError::MissingRequiredIdentity);
                }
                for (key, entry) in &self.fields {
                    if entry.scope == FieldScope::TransientRuntimeCache {
                        continue;
                    }
                    if self.locked_keys.contains(key) {
                        next_fields.insert(key.clone(), entry.clone());
                        skipped_locked_keys.insert(key.clone());
                        continue;
                    }
                    if !snapshot.fields.contains_key(key) {
                        removed_keys.insert(key.clone());
                    }
                }
                for (key, entry) in &snapshot.fields {
                    if self.locked_keys.contains(key) {
                        if !next_fields.contains_key(key) {
                            skipped_locked_keys.insert(key.clone());
                        }
                        continue;
                    }
                    next_fields.insert(key.clone(), entry.clone());
                    applied_keys.insert(key.clone());
                }
                if let Some(id_entry) = next_fields.get("host.instance_id") {
                    if let Ok(bytes) = <[u8; 8]>::try_from(id_entry.payload.as_slice()) {
                        let parsed = u64::from_le_bytes(bytes);
                        if parsed == 0 {
                            return Err(StateContextError::InvalidInstanceId { instance_id: 0 });
                        }
                        self.instance_id = parsed;
                    } else {
                        return Err(StateContextError::MissingRequiredIdentity);
                    }
                }
                self.fields = next_fields;
                self.dirty.load_epoch = self.dirty.load_epoch.saturating_add(1);
                self.dirty.current_revision = self.dirty.current_revision.saturating_add(1);
                let project_digest = self.current_digest(StateContextKind::ForProject);
                let preset_digest = self.current_digest(StateContextKind::ForPreset);
                self.dirty.baseline_project_digest = snapshot.digest;
                self.dirty.saved_project_revision = self.dirty.current_revision;
                self.dirty.baseline_preset_digest = preset_digest;
                self.dirty.saved_preset_revision = self.dirty.current_revision;
                self.dirty.dirty_scopes.clear();
                self.dirty.dirty_keys.clear();
                self.dirty.dirty_reasons.clear();
                self.dirty.project_dirty = project_digest != snapshot.digest;
                self.dirty.preset_dirty = false;
                if self.dirty.project_dirty {
                    self.dirty.dirty_reasons.insert(DirtyReason::ProjectLoaded);
                }
            }
            StateContextKind::ForPreset => {
                for (key, entry) in &self.fields {
                    if entry.scope == FieldScope::TransientRuntimeCache {
                        preserved_keys.insert(key.clone());
                        next_fields.insert(key.clone(), entry.clone());
                    } else if policy.preserved_on_load_scopes.contains(&entry.scope) {
                        preserved_keys.insert(key.clone());
                        next_fields.insert(key.clone(), entry.clone());
                    } else if self.locked_keys.contains(key) {
                        skipped_locked_keys.insert(key.clone());
                        next_fields.insert(key.clone(), entry.clone());
                    } else if !snapshot.fields.contains_key(key) {
                        removed_keys.insert(key.clone());
                    }
                }
                for (key, entry) in &snapshot.fields {
                    if self.locked_keys.contains(key) {
                        if !next_fields.contains_key(key) {
                            skipped_locked_keys.insert(key.clone());
                        }
                        continue;
                    }
                    next_fields.insert(key.clone(), entry.clone());
                    applied_keys.insert(key.clone());
                }
                self.fields = next_fields;
                self.dirty.load_epoch = self.dirty.load_epoch.saturating_add(1);
                self.dirty.current_revision = self.dirty.current_revision.saturating_add(1);
                let project_digest = self.current_digest(StateContextKind::ForProject);
                let preset_digest = self.current_digest(StateContextKind::ForPreset);
                self.dirty.baseline_preset_digest = snapshot.digest;
                self.dirty.saved_preset_revision = self.dirty.current_revision;
                self.dirty.preset_dirty = preset_digest != snapshot.digest;
                if project_digest != self.dirty.baseline_project_digest {
                    self.dirty.project_dirty = true;
                    self.dirty.dirty_reasons.insert(DirtyReason::PresetLoaded);
                    for key in &applied_keys {
                        self.dirty.dirty_keys.insert(key.clone());
                    }
                    for key in &removed_keys {
                        self.dirty.dirty_keys.insert(key.clone());
                    }
                } else {
                    self.dirty.project_dirty = false;
                    self.dirty.dirty_scopes.clear();
                    self.dirty.dirty_keys.clear();
                    self.dirty.dirty_reasons.clear();
                }
            }
            StateContextKind::ForDuplicate => {
                for (key, entry) in &self.fields {
                    if policy.preserved_on_load_scopes.contains(&entry.scope) {
                        preserved_keys.insert(key.clone());
                        next_fields.insert(key.clone(), entry.clone());
                    } else if self.locked_keys.contains(key) {
                        skipped_locked_keys.insert(key.clone());
                        next_fields.insert(key.clone(), entry.clone());
                    } else if entry.scope != FieldScope::TransientRuntimeCache
                        && !snapshot.fields.contains_key(key)
                    {
                        removed_keys.insert(key.clone());
                    }
                }
                for (key, entry) in &snapshot.fields {
                    if self.locked_keys.contains(key) {
                        if !next_fields.contains_key(key) {
                            skipped_locked_keys.insert(key.clone());
                        }
                        continue;
                    }
                    next_fields.insert(key.clone(), entry.clone());
                    applied_keys.insert(key.clone());
                }
                self.fields = next_fields;
                self.dirty.load_epoch = self.dirty.load_epoch.saturating_add(1);
                self.dirty.current_revision = self.dirty.current_revision.saturating_add(1);
                self.dirty.duplicate_count = self.dirty.duplicate_count.saturating_add(1);
                self.dirty.project_dirty = true;
                self.dirty.preset_dirty = false;
                self.dirty
                    .dirty_reasons
                    .insert(DirtyReason::DuplicatedInstance);
                let preset_digest = self.current_digest(StateContextKind::ForPreset);
                self.dirty.baseline_preset_digest = preset_digest;
            }
        }

        Ok(LoadReport {
            context,
            applied_keys,
            preserved_keys,
            skipped_locked_keys,
            removed_keys,
            resulting_project_dirty: self.dirty.project_dirty,
            resulting_preset_dirty: self.dirty.preset_dirty,
        })
    }

    pub fn duplicate_instance(
        &mut self,
        new_instance_id: u64,
    ) -> Result<(Self, LoadReport), StateContextError> {
        if new_instance_id == 0 {
            return Err(StateContextError::InvalidInstanceId {
                instance_id: new_instance_id,
            });
        }
        if new_instance_id == self.instance_id {
            return Err(StateContextError::DuplicateInstanceIdUnchanged {
                instance_id: new_instance_id,
            });
        }
        let snapshot = self.save_with_context(StateContextKind::ForDuplicate)?;
        let mut target = Self::new(
            self.plugin_id.clone(),
            self.format_major,
            new_instance_id,
            self.limits.clone(),
        )?;
        let report = target.load_with_context(&snapshot, StateContextKind::ForDuplicate)?;
        self.dirty.duplicate_count = self.dirty.duplicate_count.saturating_add(1);
        Ok((target, report))
    }

    pub fn current_digest(&self, context: StateContextKind) -> u64 {
        compute_scoped_digest(context, &self.plugin_id, self.format_major, &self.fields)
    }
}

fn compute_scoped_digest(
    context: StateContextKind,
    plugin_id: &str,
    format_major: u32,
    fields: &BTreeMap<String, StateFieldEntry>,
) -> u64 {
    let policy = IsolationPolicy::for_context(context);
    let mut filtered = BTreeMap::new();
    for (key, entry) in fields {
        if policy.allowed_save_scopes.contains(&entry.scope) {
            filtered.insert(key.clone(), entry.clone());
        }
    }
    compute_snapshot_digest(context, plugin_id, format_major, &filtered)
}

fn compute_snapshot_digest(
    context: StateContextKind,
    plugin_id: &str,
    format_major: u32,
    fields: &BTreeMap<String, StateFieldEntry>,
) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    fnv1a_update(&mut hash, &[context.discriminant_byte()]);
    fnv1a_update(&mut hash, &(plugin_id.len() as u64).to_le_bytes());
    fnv1a_update(&mut hash, plugin_id.as_bytes());
    fnv1a_update(&mut hash, &format_major.to_le_bytes());
    fnv1a_update(&mut hash, &(fields.len() as u64).to_le_bytes());
    for (key, entry) in fields {
        fnv1a_update(&mut hash, &(key.len() as u64).to_le_bytes());
        fnv1a_update(&mut hash, key.as_bytes());
        fnv1a_update(&mut hash, &[entry.scope.discriminant_byte()]);
        fnv1a_update(&mut hash, &(entry.payload.len() as u64).to_le_bytes());
        fnv1a_update(&mut hash, &entry.payload);
    }
    hash
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[cfg(test)]
mod tests;
