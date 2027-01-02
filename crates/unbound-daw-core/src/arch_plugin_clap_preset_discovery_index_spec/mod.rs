use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryError {
    InvalidPolicy(String),
    InvalidProviderId(String),
    InvalidLocationId(String),
    InvalidLocationKey(String),
    InvalidFileExtension(String),
    InvalidSoundpackId(String),
    InvalidPresetKey(String),
    InvalidMetadata(String),
    DuplicateProvider(String),
    DuplicateSoundpack(String),
    DuplicateLocation(String),
    MissingProvider(String),
    MissingSoundpack(String),
    MissingLocation(String),
    LimitExceeded {
        field: String,
        actual: usize,
        limit: usize,
    },
    IntegrityViolation(String),
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(detail) => write!(f, "扫描策略无效：{detail}"),
            Self::InvalidProviderId(id) => write!(f, "提供方标识无效：{id}"),
            Self::InvalidLocationId(id) => write!(f, "位置标识无效：{id}"),
            Self::InvalidLocationKey(key) => write!(f, "位置路径或键值无效：{key}"),
            Self::InvalidFileExtension(ext) => write!(f, "文件扩展名无效：{ext}"),
            Self::InvalidSoundpackId(id) => write!(f, "音色包标识无效：{id}"),
            Self::InvalidPresetKey(key) => write!(f, "预设加载键无效：{key}"),
            Self::InvalidMetadata(detail) => write!(f, "预设元数据无效：{detail}"),
            Self::DuplicateProvider(id) => write!(f, "提供方已注册：{id}"),
            Self::DuplicateSoundpack(id) => write!(f, "音色包已注册：{id}"),
            Self::DuplicateLocation(id) => write!(f, "预设位置已注册：{id}"),
            Self::MissingProvider(id) => write!(f, "未找到提供方：{id}"),
            Self::MissingSoundpack(id) => write!(f, "未找到音色包：{id}"),
            Self::MissingLocation(id) => write!(f, "未找到预设位置：{id}"),
            Self::LimitExceeded {
                field,
                actual,
                limit,
            } => write!(f, "超出扫描上限：{field} 实际为 {actual}，上限为 {limit}"),
            Self::IntegrityViolation(detail) => write!(f, "索引一致性校验失败：{detail}"),
        }
    }
}

impl Error for DiscoveryError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanPolicy {
    pub max_locations: usize,
    pub max_depth: u8,
    pub max_presets_per_location: usize,
    pub max_total_presets: usize,
    pub max_tags_per_preset: usize,
    pub max_features_per_preset: usize,
    pub max_plugin_targets_per_preset: usize,
    pub follow_symlinks: bool,
    pub allow_plugin_internal_locations: bool,
    pub stale_ttl_secs: u64,
}

impl Default for ScanPolicy {
    fn default() -> Self {
        Self {
            max_locations: 256,
            max_depth: 16,
            max_presets_per_location: 10_000,
            max_total_presets: 100_000,
            max_tags_per_preset: 32,
            max_features_per_preset: 16,
            max_plugin_targets_per_preset: 64,
            follow_symlinks: false,
            allow_plugin_internal_locations: true,
            stale_ttl_secs: 86_400,
        }
    }
}

impl ScanPolicy {
    pub fn validate(&self) -> Result<(), DiscoveryError> {
        if self.max_locations == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "最大位置数量必须大于 0".to_string(),
            ));
        }
        if self.max_depth == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "最大目录深度必须大于 0".to_string(),
            ));
        }
        if self.max_presets_per_location == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "单位置最大预设数量必须大于 0".to_string(),
            ));
        }
        if self.max_total_presets < self.max_presets_per_location {
            return Err(DiscoveryError::InvalidPolicy(
                "总预设上限不得小于单位置预设上限".to_string(),
            ));
        }
        if self.max_tags_per_preset == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "单预设最大标签数量必须大于 0".to_string(),
            ));
        }
        if self.max_features_per_preset == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "单预设最大特征数量必须大于 0".to_string(),
            ));
        }
        if self.max_plugin_targets_per_preset == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "单预设最大关联插件数量必须大于 0".to_string(),
            ));
        }
        if self.stale_ttl_secs == 0 {
            return Err(DiscoveryError::InvalidPolicy(
                "缓存失效时长必须大于 0 秒".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocationKind {
    File,
    PluginInternal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocationFlag {
    IsFactoryContent,
    IsUserContent,
    IsDemoContent,
    IsFavorite,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileTypeSpec {
    pub name: String,
    pub description: String,
    pub file_extension: String,
}

impl FileTypeSpec {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        file_extension: &str,
    ) -> Result<Self, DiscoveryError> {
        let name = name.into().trim().to_string();
        if name.is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "文件类型名称不能为空".to_string(),
            ));
        }
        let normalized_ext = normalize_extension(file_extension)?;
        Ok(Self {
            name,
            description: description.into().trim().to_string(),
            file_extension: normalized_ext,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDescriptor {
    pub provider_id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub declared_file_types: BTreeSet<FileTypeSpec>,
    pub enabled: bool,
}

impl ProviderDescriptor {
    pub fn validate(&self) -> Result<(), DiscoveryError> {
        validate_identifier(&self.provider_id)
            .map_err(|_| DiscoveryError::InvalidProviderId(self.provider_id.clone()))?;
        if self.name.trim().is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "提供方名称不能为空".to_string(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "提供方版本号不能为空".to_string(),
            ));
        }
        for spec in &self.declared_file_types {
            normalize_extension(&spec.file_extension)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundpackDescriptor {
    pub soundpack_id: String,
    pub name: String,
    pub description: String,
    pub vendor: String,
    pub version: String,
    pub flags: BTreeSet<LocationFlag>,
    pub release_timestamp_secs: u64,
}

impl SoundpackDescriptor {
    pub fn validate(&self) -> Result<(), DiscoveryError> {
        validate_identifier(&self.soundpack_id)
            .map_err(|_| DiscoveryError::InvalidSoundpackId(self.soundpack_id.clone()))?;
        if self.name.trim().is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "音色包名称不能为空".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryFingerprint {
    pub size_bytes: u64,
    pub modified_at_secs: u64,
    pub content_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationFingerprint {
    pub entry_count: u64,
    pub aggregate_digest: u64,
    pub scanned_at_secs: u64,
    pub provider_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetLocation {
    pub location_id: String,
    pub provider_id: String,
    pub name: String,
    pub kind: LocationKind,
    pub location_key: String,
    pub flags: BTreeSet<LocationFlag>,
    pub file_types: BTreeSet<FileTypeSpec>,
    pub soundpack_id: Option<String>,
    pub fingerprint: LocationFingerprint,
}

impl PresetLocation {
    pub fn normalize_and_validate(&mut self, policy: &ScanPolicy) -> Result<(), DiscoveryError> {
        validate_identifier(&self.location_id)
            .map_err(|_| DiscoveryError::InvalidLocationId(self.location_id.clone()))?;
        validate_identifier(&self.provider_id)
            .map_err(|_| DiscoveryError::InvalidProviderId(self.provider_id.clone()))?;
        if self.name.trim().is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "预设位置名称不能为空".to_string(),
            ));
        }
        match self.kind {
            LocationKind::File => {
                self.location_key = normalize_file_path(&self.location_key)?;
            }
            LocationKind::PluginInternal => {
                if !policy.allow_plugin_internal_locations {
                    return Err(DiscoveryError::InvalidPolicy(
                        "当前策略禁止插件内部预设位置".to_string(),
                    ));
                }
                let trimmed = self.location_key.trim();
                if trimmed.is_empty() || trimmed.contains('\0') {
                    return Err(DiscoveryError::InvalidLocationKey(
                        self.location_key.clone(),
                    ));
                }
                self.location_key = trimmed.to_string();
            }
        }
        if let Some(pack_id) = &self.soundpack_id {
            validate_identifier(pack_id)
                .map_err(|_| DiscoveryError::InvalidSoundpackId(pack_id.clone()))?;
        }
        let mut normalized_types = BTreeSet::new();
        for spec in &self.file_types {
            normalized_types.insert(FileTypeSpec::new(
                &spec.name,
                &spec.description,
                &spec.file_extension,
            )?);
        }
        self.file_types = normalized_types;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginTarget {
    pub abi: String,
    pub plugin_id: String,
}

impl PluginTarget {
    pub fn new(
        abi: impl Into<String>,
        plugin_id: impl Into<String>,
    ) -> Result<Self, DiscoveryError> {
        let abi = abi.into().trim().to_ascii_lowercase();
        let plugin_id = plugin_id.into().trim().to_string();
        if abi.is_empty() || plugin_id.is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "插件目标协议或标识不能为空".to_string(),
            ));
        }
        Ok(Self { abi, plugin_id })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetKey {
    pub location_id: String,
    pub load_key: String,
}

impl PresetKey {
    pub fn new(
        location_id: impl Into<String>,
        load_key: impl Into<String>,
    ) -> Result<Self, DiscoveryError> {
        let location_id = location_id.into();
        let load_key = load_key.into();
        validate_identifier(&location_id)
            .map_err(|_| DiscoveryError::InvalidLocationId(location_id.clone()))?;
        let trimmed_key = load_key.trim();
        if trimmed_key.is_empty() || trimmed_key.contains('\0') {
            return Err(DiscoveryError::InvalidPresetKey(load_key));
        }
        Ok(Self {
            location_id,
            load_key: trimmed_key.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetMetadata {
    pub name: String,
    pub creators: Vec<String>,
    pub description: String,
    pub features: BTreeSet<String>,
    pub tags: BTreeSet<String>,
    pub plugin_targets: BTreeSet<PluginTarget>,
    pub soundpack_id: Option<String>,
    pub created_at_secs: u64,
    pub modified_at_secs: u64,
    pub is_favorite: bool,
    pub extra_properties: BTreeMap<String, String>,
}

impl PresetMetadata {
    pub fn validate(&self, policy: &ScanPolicy) -> Result<(), DiscoveryError> {
        if self.name.trim().is_empty() {
            return Err(DiscoveryError::InvalidMetadata(
                "预设名称不能为空".to_string(),
            ));
        }
        if self.tags.len() > policy.max_tags_per_preset {
            return Err(DiscoveryError::LimitExceeded {
                field: "标签数量".to_string(),
                actual: self.tags.len(),
                limit: policy.max_tags_per_preset,
            });
        }
        if self.features.len() > policy.max_features_per_preset {
            return Err(DiscoveryError::LimitExceeded {
                field: "特征数量".to_string(),
                actual: self.features.len(),
                limit: policy.max_features_per_preset,
            });
        }
        if self.plugin_targets.len() > policy.max_plugin_targets_per_preset {
            return Err(DiscoveryError::LimitExceeded {
                field: "关联插件数量".to_string(),
                actual: self.plugin_targets.len(),
                limit: policy.max_plugin_targets_per_preset,
            });
        }
        for target in &self.plugin_targets {
            if target.abi.trim().is_empty() || target.plugin_id.trim().is_empty() {
                return Err(DiscoveryError::InvalidMetadata(
                    "关联插件目标包含空字段".to_string(),
                ));
            }
        }
        if let Some(pack_id) = &self.soundpack_id {
            validate_identifier(pack_id)
                .map_err(|_| DiscoveryError::InvalidSoundpackId(pack_id.clone()))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedPreset {
    pub key: PresetKey,
    pub provider_id: String,
    pub file_extension: Option<String>,
    pub file_fingerprint: Option<EntryFingerprint>,
    pub metadata: PresetMetadata,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InvalidationReason {
    NewLocation,
    RemovedLocation,
    ProviderVersionChanged,
    FileTypesChanged,
    LocationFlagsChanged,
    DirectoryDigestChanged,
    EntryCountChanged,
    TtlExpired,
    ManualForce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationScanAction {
    Skip,
    Rescan,
    Purge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationDecision {
    pub location_id: String,
    pub action: LocationScanAction,
    pub reasons: BTreeSet<InvalidationReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub decisions: BTreeMap<String, InvalidationDecision>,
    pub skip_count: usize,
    pub rescan_count: usize,
    pub purge_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresetQuery {
    pub plugin_target: Option<PluginTarget>,
    pub provider_id: Option<String>,
    pub location_id: Option<String>,
    pub soundpack_id: Option<String>,
    pub required_tags: BTreeSet<String>,
    pub required_features: BTreeSet<String>,
    pub only_favorites: bool,
    pub text_filter: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexStats {
    pub provider_count: usize,
    pub soundpack_count: usize,
    pub location_count: usize,
    pub preset_count: usize,
    pub plugin_target_buckets: usize,
    pub tag_buckets: usize,
    pub feature_buckets: usize,
    pub revision: u64,
}

#[derive(Debug, Clone)]
pub struct PresetDiscoveryIndex {
    policy: ScanPolicy,
    providers: BTreeMap<String, ProviderDescriptor>,
    soundpacks: BTreeMap<String, SoundpackDescriptor>,
    locations: BTreeMap<String, PresetLocation>,
    presets: BTreeMap<PresetKey, IndexedPreset>,
    by_plugin: BTreeMap<PluginTarget, BTreeSet<PresetKey>>,
    by_tag: BTreeMap<String, BTreeSet<PresetKey>>,
    by_feature: BTreeMap<String, BTreeSet<PresetKey>>,
    by_provider: BTreeMap<String, BTreeSet<PresetKey>>,
    by_location: BTreeMap<String, BTreeSet<PresetKey>>,
    revision: u64,
}

impl PresetDiscoveryIndex {
    pub fn new(policy: ScanPolicy) -> Result<Self, DiscoveryError> {
        policy.validate()?;
        Ok(Self {
            policy,
            providers: BTreeMap::new(),
            soundpacks: BTreeMap::new(),
            locations: BTreeMap::new(),
            presets: BTreeMap::new(),
            by_plugin: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_feature: BTreeMap::new(),
            by_provider: BTreeMap::new(),
            by_location: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn policy(&self) -> &ScanPolicy {
        &self.policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn register_provider(
        &mut self,
        provider: ProviderDescriptor,
    ) -> Result<(), DiscoveryError> {
        provider.validate()?;
        if self.providers.contains_key(&provider.provider_id) {
            return Err(DiscoveryError::DuplicateProvider(provider.provider_id));
        }
        self.providers
            .insert(provider.provider_id.clone(), provider);
        self.bump_revision();
        Ok(())
    }

    pub fn register_soundpack(&mut self, pack: SoundpackDescriptor) -> Result<(), DiscoveryError> {
        pack.validate()?;
        if self.soundpacks.contains_key(&pack.soundpack_id) {
            return Err(DiscoveryError::DuplicateSoundpack(pack.soundpack_id));
        }
        self.soundpacks.insert(pack.soundpack_id.clone(), pack);
        self.bump_revision();
        Ok(())
    }

    pub fn register_location(
        &mut self,
        mut location: PresetLocation,
    ) -> Result<(), DiscoveryError> {
        if self.locations.len() >= self.policy.max_locations {
            return Err(DiscoveryError::LimitExceeded {
                field: "位置数量".to_string(),
                actual: self.locations.len() + 1,
                limit: self.policy.max_locations,
            });
        }
        location.normalize_and_validate(&self.policy)?;
        if !self.providers.contains_key(&location.provider_id) {
            return Err(DiscoveryError::MissingProvider(location.provider_id));
        }
        if let Some(pack_id) = &location.soundpack_id
            && !self.soundpacks.contains_key(pack_id)
        {
            return Err(DiscoveryError::MissingSoundpack(pack_id.clone()));
        }
        if self.locations.contains_key(&location.location_id) {
            return Err(DiscoveryError::DuplicateLocation(location.location_id));
        }
        self.locations
            .insert(location.location_id.clone(), location);
        self.bump_revision();
        Ok(())
    }

    pub fn upsert_preset(&mut self, mut preset: IndexedPreset) -> Result<bool, DiscoveryError> {
        validate_identifier(&preset.key.location_id)
            .map_err(|_| DiscoveryError::InvalidLocationId(preset.key.location_id.clone()))?;
        if preset.key.load_key.trim().is_empty() || preset.key.load_key.contains('\0') {
            return Err(DiscoveryError::InvalidPresetKey(preset.key.load_key));
        }
        if !self.providers.contains_key(&preset.provider_id) {
            return Err(DiscoveryError::MissingProvider(preset.provider_id));
        }
        if !self.locations.contains_key(&preset.key.location_id) {
            return Err(DiscoveryError::MissingLocation(preset.key.location_id));
        }
        if let Some(pack_id) = &preset.metadata.soundpack_id
            && !self.soundpacks.contains_key(pack_id)
        {
            return Err(DiscoveryError::MissingSoundpack(pack_id.clone()));
        }
        preset.metadata.validate(&self.policy)?;
        if let Some(ext) = &preset.file_extension {
            preset.file_extension = Some(normalize_extension(ext)?);
        }

        let is_new = !self.presets.contains_key(&preset.key);
        if is_new {
            if self.presets.len() >= self.policy.max_total_presets {
                return Err(DiscoveryError::LimitExceeded {
                    field: "总预设数量".to_string(),
                    actual: self.presets.len() + 1,
                    limit: self.policy.max_total_presets,
                });
            }
            let loc_count = self
                .by_location
                .get(&preset.key.location_id)
                .map_or(0, BTreeSet::len);
            if loc_count >= self.policy.max_presets_per_location {
                return Err(DiscoveryError::LimitExceeded {
                    field: "单位置预设数量".to_string(),
                    actual: loc_count + 1,
                    limit: self.policy.max_presets_per_location,
                });
            }
        }

        if let Some(old) = self.presets.remove(&preset.key) {
            self.detach_secondary_indices(&old);
        }

        self.bump_revision();
        preset.revision = self.revision;
        self.attach_secondary_indices(&preset);
        self.presets.insert(preset.key.clone(), preset);
        Ok(is_new)
    }

    pub fn remove_preset(
        &mut self,
        key: &PresetKey,
    ) -> Result<Option<IndexedPreset>, DiscoveryError> {
        let removed = self.presets.remove(key);
        if let Some(ref entry) = removed {
            self.detach_secondary_indices(entry);
            self.bump_revision();
        }
        Ok(removed)
    }

    pub fn purge_location(&mut self, location_id: &str) -> usize {
        let removed_presets = self.clear_location_presets(location_id);
        let removed_location = self.locations.remove(location_id).is_some();
        if removed_presets > 0 || removed_location {
            self.bump_revision();
        }
        removed_presets
    }

    pub fn clear_location_presets(&mut self, location_id: &str) -> usize {
        let keys: Vec<PresetKey> = self
            .by_location
            .remove(location_id)
            .map(|set| set.into_iter().collect())
            .unwrap_or_default();
        let mut count = 0usize;
        for key in keys {
            if let Some(entry) = self.presets.remove(&key) {
                self.detach_secondary_indices_except_location(&entry);
                count += 1;
            }
        }
        if count > 0 {
            self.bump_revision();
        }
        count
    }

    pub fn apply_invalidation_plan(&mut self, report: &InvalidationReport) -> usize {
        let mut affected = 0usize;
        for decision in report.decisions.values() {
            match decision.action {
                LocationScanAction::Skip => {}
                LocationScanAction::Rescan => {
                    affected += self.clear_location_presets(&decision.location_id);
                }
                LocationScanAction::Purge => {
                    affected += self.purge_location(&decision.location_id);
                }
            }
        }
        affected
    }

    pub fn query(&self, filter: &PresetQuery) -> Vec<&IndexedPreset> {
        let text_lower = filter
            .text_filter
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let mut results: Vec<&IndexedPreset> = self
            .presets
            .values()
            .filter(|entry| {
                if let Some(ref provider) = filter.provider_id
                    && &entry.provider_id != provider
                {
                    return false;
                }
                if let Some(ref location) = filter.location_id
                    && &entry.key.location_id != location
                {
                    return false;
                }
                if let Some(ref pack) = filter.soundpack_id
                    && entry.metadata.soundpack_id.as_deref() != Some(pack.as_str())
                {
                    return false;
                }
                if let Some(ref target) = filter.plugin_target
                    && !entry.metadata.plugin_targets.contains(target)
                {
                    return false;
                }
                if filter.only_favorites && !entry.metadata.is_favorite {
                    return false;
                }
                if !filter.required_tags.is_subset(&entry.metadata.tags) {
                    return false;
                }
                if !filter.required_features.is_subset(&entry.metadata.features) {
                    return false;
                }
                if let Some(ref needle) = text_lower {
                    let name_hit = entry.metadata.name.to_ascii_lowercase().contains(needle);
                    let desc_hit = entry
                        .metadata
                        .description
                        .to_ascii_lowercase()
                        .contains(needle);
                    let creator_hit = entry
                        .metadata
                        .creators
                        .iter()
                        .any(|c| c.to_ascii_lowercase().contains(needle));
                    if !name_hit && !desc_hit && !creator_hit {
                        return false;
                    }
                }
                true
            })
            .collect();

        results.sort_by(|a, b| {
            a.metadata
                .name
                .to_ascii_lowercase()
                .cmp(&b.metadata.name.to_ascii_lowercase())
                .then_with(|| a.key.location_id.cmp(&b.key.location_id))
                .then_with(|| a.key.load_key.cmp(&b.key.load_key))
        });
        results
    }

    pub fn verify_integrity(&self) -> Result<IndexStats, DiscoveryError> {
        let mut expected_plugin = 0usize;
        let mut expected_tag = 0usize;
        let mut expected_feature = 0usize;
        let mut expected_provider = 0usize;
        let mut expected_location = 0usize;

        for (key, entry) in &self.presets {
            if &entry.key != key {
                return Err(DiscoveryError::IntegrityViolation(
                    "主索引键与预设内部键不一致".to_string(),
                ));
            }
            if !self.providers.contains_key(&entry.provider_id) {
                return Err(DiscoveryError::IntegrityViolation(format!(
                    "预设引用了未注册提供方：{}",
                    entry.provider_id
                )));
            }
            if !self.locations.contains_key(&entry.key.location_id) {
                return Err(DiscoveryError::IntegrityViolation(format!(
                    "预设引用了未注册位置：{}",
                    entry.key.location_id
                )));
            }
            for target in &entry.metadata.plugin_targets {
                let present = self
                    .by_plugin
                    .get(target)
                    .is_some_and(|set| set.contains(key));
                if !present {
                    return Err(DiscoveryError::IntegrityViolation(
                        "插件目标反向索引缺失记录".to_string(),
                    ));
                }
                expected_plugin += 1;
            }
            for tag in &entry.metadata.tags {
                let present = self.by_tag.get(tag).is_some_and(|set| set.contains(key));
                if !present {
                    return Err(DiscoveryError::IntegrityViolation(
                        "标签反向索引缺失记录".to_string(),
                    ));
                }
                expected_tag += 1;
            }
            for feature in &entry.metadata.features {
                let present = self
                    .by_feature
                    .get(feature)
                    .is_some_and(|set| set.contains(key));
                if !present {
                    return Err(DiscoveryError::IntegrityViolation(
                        "特征反向索引缺失记录".to_string(),
                    ));
                }
                expected_feature += 1;
            }
            let provider_present = self
                .by_provider
                .get(&entry.provider_id)
                .is_some_and(|set| set.contains(key));
            if !provider_present {
                return Err(DiscoveryError::IntegrityViolation(
                    "提供方反向索引缺失记录".to_string(),
                ));
            }
            expected_provider += 1;
            let location_present = self
                .by_location
                .get(&entry.key.location_id)
                .is_some_and(|set| set.contains(key));
            if !location_present {
                return Err(DiscoveryError::IntegrityViolation(
                    "位置反向索引缺失记录".to_string(),
                ));
            }
            expected_location += 1;
        }

        let actual_plugin: usize = self.by_plugin.values().map(BTreeSet::len).sum();
        let actual_tag: usize = self.by_tag.values().map(BTreeSet::len).sum();
        let actual_feature: usize = self.by_feature.values().map(BTreeSet::len).sum();
        let actual_provider: usize = self.by_provider.values().map(BTreeSet::len).sum();
        let actual_location: usize = self.by_location.values().map(BTreeSet::len).sum();

        if actual_plugin != expected_plugin
            || actual_tag != expected_tag
            || actual_feature != expected_feature
            || actual_provider != expected_provider
            || actual_location != expected_location
        {
            return Err(DiscoveryError::IntegrityViolation(
                "反向索引存在悬空记录".to_string(),
            ));
        }

        Ok(self.stats())
    }

    pub fn stats(&self) -> IndexStats {
        IndexStats {
            provider_count: self.providers.len(),
            soundpack_count: self.soundpacks.len(),
            location_count: self.locations.len(),
            preset_count: self.presets.len(),
            plugin_target_buckets: self.by_plugin.len(),
            tag_buckets: self.by_tag.len(),
            feature_buckets: self.by_feature.len(),
            revision: self.revision,
        }
    }

    pub fn locations(&self) -> &BTreeMap<String, PresetLocation> {
        &self.locations
    }

    pub fn get_preset(&self, key: &PresetKey) -> Option<&IndexedPreset> {
        self.presets.get(key)
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn attach_secondary_indices(&mut self, entry: &IndexedPreset) {
        for target in &entry.metadata.plugin_targets {
            self.by_plugin
                .entry(target.clone())
                .or_default()
                .insert(entry.key.clone());
        }
        for tag in &entry.metadata.tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(entry.key.clone());
        }
        for feature in &entry.metadata.features {
            self.by_feature
                .entry(feature.clone())
                .or_default()
                .insert(entry.key.clone());
        }
        self.by_provider
            .entry(entry.provider_id.clone())
            .or_default()
            .insert(entry.key.clone());
        self.by_location
            .entry(entry.key.location_id.clone())
            .or_default()
            .insert(entry.key.clone());
    }

    fn detach_secondary_indices(&mut self, entry: &IndexedPreset) {
        self.detach_secondary_indices_except_location(entry);
        remove_from_bucket(&mut self.by_location, &entry.key.location_id, &entry.key);
    }

    fn detach_secondary_indices_except_location(&mut self, entry: &IndexedPreset) {
        for target in &entry.metadata.plugin_targets {
            remove_from_bucket(&mut self.by_plugin, target, &entry.key);
        }
        for tag in &entry.metadata.tags {
            remove_from_bucket(&mut self.by_tag, tag, &entry.key);
        }
        for feature in &entry.metadata.features {
            remove_from_bucket(&mut self.by_feature, feature, &entry.key);
        }
        remove_from_bucket(&mut self.by_provider, &entry.provider_id, &entry.key);
    }
}

fn remove_from_bucket<K: Ord>(
    map: &mut BTreeMap<K, BTreeSet<PresetKey>>,
    bucket_key: &K,
    preset_key: &PresetKey,
) {
    let mut empty = false;
    if let Some(set) = map.get_mut(bucket_key) {
        set.remove(preset_key);
        empty = set.is_empty();
    }
    if empty {
        map.remove(bucket_key);
    }
}

pub fn diff_location_state(
    cached: Option<&PresetLocation>,
    current: Option<&PresetLocation>,
    now_secs: u64,
    policy: &ScanPolicy,
    force_rescan: bool,
) -> InvalidationDecision {
    let mut reasons = BTreeSet::new();
    match (cached, current) {
        (None, Some(curr)) => {
            reasons.insert(InvalidationReason::NewLocation);
            InvalidationDecision {
                location_id: curr.location_id.clone(),
                action: LocationScanAction::Rescan,
                reasons,
            }
        }
        (Some(prev), None) => {
            reasons.insert(InvalidationReason::RemovedLocation);
            InvalidationDecision {
                location_id: prev.location_id.clone(),
                action: LocationScanAction::Purge,
                reasons,
            }
        }
        (None, None) => InvalidationDecision {
            location_id: String::new(),
            action: LocationScanAction::Skip,
            reasons,
        },
        (Some(prev), Some(curr)) => {
            if force_rescan {
                reasons.insert(InvalidationReason::ManualForce);
            }
            if prev.fingerprint.provider_version != curr.fingerprint.provider_version {
                reasons.insert(InvalidationReason::ProviderVersionChanged);
            }
            if prev.file_types != curr.file_types {
                reasons.insert(InvalidationReason::FileTypesChanged);
            }
            if prev.flags != curr.flags {
                reasons.insert(InvalidationReason::LocationFlagsChanged);
            }
            if prev.fingerprint.aggregate_digest != curr.fingerprint.aggregate_digest {
                reasons.insert(InvalidationReason::DirectoryDigestChanged);
            }
            if prev.fingerprint.entry_count != curr.fingerprint.entry_count {
                reasons.insert(InvalidationReason::EntryCountChanged);
            }
            let elapsed = now_secs.saturating_sub(prev.fingerprint.scanned_at_secs);
            if elapsed >= policy.stale_ttl_secs {
                reasons.insert(InvalidationReason::TtlExpired);
            }
            let action = if reasons.is_empty() {
                LocationScanAction::Skip
            } else {
                LocationScanAction::Rescan
            };
            InvalidationDecision {
                location_id: curr.location_id.clone(),
                action,
                reasons,
            }
        }
    }
}

pub fn compute_index_invalidation_plan(
    cached: &BTreeMap<String, PresetLocation>,
    current: &BTreeMap<String, PresetLocation>,
    now_secs: u64,
    policy: &ScanPolicy,
    forced_location_ids: &BTreeSet<String>,
) -> InvalidationReport {
    let mut all_ids = BTreeSet::new();
    for id in cached.keys() {
        all_ids.insert(id.clone());
    }
    for id in current.keys() {
        all_ids.insert(id.clone());
    }

    let mut decisions = BTreeMap::new();
    let mut skip_count = 0usize;
    let mut rescan_count = 0usize;
    let mut purge_count = 0usize;

    for id in all_ids {
        let force = forced_location_ids.contains(&id);
        let decision =
            diff_location_state(cached.get(&id), current.get(&id), now_secs, policy, force);
        match decision.action {
            LocationScanAction::Skip => skip_count += 1,
            LocationScanAction::Rescan => rescan_count += 1,
            LocationScanAction::Purge => purge_count += 1,
        }
        decisions.insert(id, decision);
    }

    InvalidationReport {
        decisions,
        skip_count,
        rescan_count,
        purge_count,
    }
}

pub fn normalize_file_path(raw: &str) -> Result<String, DiscoveryError> {
    if raw.contains('\0') {
        return Err(DiscoveryError::InvalidLocationKey(raw.to_string()));
    }
    let replaced = raw.trim().replace('\\', "/");
    if replaced.is_empty() {
        return Err(DiscoveryError::InvalidLocationKey(raw.to_string()));
    }

    let is_abs_unix = replaced.starts_with('/');
    let mut prefix = String::new();
    let mut remainder = replaced.as_str();
    let bytes = replaced.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        prefix.push(bytes[0].to_ascii_uppercase() as char);
        prefix.push(':');
        remainder = &replaced[2..];
        if remainder.starts_with('/') {
            prefix.push('/');
            remainder = &remainder[1..];
        }
    } else if is_abs_unix {
        prefix.push('/');
        remainder = &remainder[1..];
    }

    let mut segments: Vec<&str> = Vec::new();
    for seg in remainder.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if segments.pop().is_none() {
                return Err(DiscoveryError::InvalidLocationKey(raw.to_string()));
            }
            continue;
        }
        segments.push(seg);
    }

    let joined = segments.join("/");
    if prefix.is_empty() && joined.is_empty() {
        return Err(DiscoveryError::InvalidLocationKey(raw.to_string()));
    }
    let mut out = prefix;
    out.push_str(&joined);
    Ok(out)
}

pub fn normalize_extension(raw: &str) -> Result<String, DiscoveryError> {
    let trimmed = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(DiscoveryError::InvalidFileExtension(raw.to_string()));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(DiscoveryError::InvalidFileExtension(raw.to_string()));
    }
    Ok(trimmed)
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn validate_identifier(raw: &str) -> Result<(), ()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_' || b == b':')
    {
        return Err(());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
