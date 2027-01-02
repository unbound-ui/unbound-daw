use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuV2BankKind {
    Factory,
    User,
    Expansion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetBank {
    pub bank_id: u16,
    pub name: String,
    pub kind: AuV2BankKind,
    pub vendor_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2FactoryPresetEntry {
    pub preset_number: i32,
    pub name: String,
    pub bank_id: u16,
    pub category: Option<String>,
    pub is_default: bool,
    pub version: u32,
    pub checksum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV2MissingPresetFallbackPolicy {
    DefaultPreset,
    LowestPresetNumber,
    LastKnownValid,
    SpecificPreset(i32),
    KeepUntitledState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV2PresetSyncMode {
    HostAuthoritative,
    PluginAuthoritative,
    LastWriterWins,
    StrictMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV2PresetSyncState {
    Synchronized,
    FallbackApplied,
    UntitledModified,
    Desynchronized,
    EmptyCatalog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV2FallbackReason {
    MissingPresetNumber,
    RemovedDuringCatalogUpdate,
    OutOfBoundsIndex,
    InvalidNegativePresetNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV2SyncSource {
    Host,
    Plugin,
    CatalogUpdate,
    ManualStep,
    Reconcile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetBankConfig {
    pub max_banks: usize,
    pub max_presets_per_bank: usize,
    pub allow_duplicate_names_across_banks: bool,
    pub require_contiguous_indices: bool,
    pub fallback_policy: AuV2MissingPresetFallbackPolicy,
    pub sync_mode: AuV2PresetSyncMode,
}

impl Default for AuV2PresetBankConfig {
    fn default() -> Self {
        Self {
            max_banks: 64,
            max_presets_per_bank: 512,
            allow_duplicate_names_across_banks: true,
            require_contiguous_indices: false,
            fallback_policy: AuV2MissingPresetFallbackPolicy::DefaultPreset,
            sync_mode: AuV2PresetSyncMode::HostAuthoritative,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuV2PresetError {
    InvalidFactoryPresetNumber {
        number: i32,
    },
    DuplicatePresetNumber {
        number: i32,
    },
    DuplicatePresetName {
        bank_id: u16,
        name: String,
    },
    EmptyPresetName {
        number: i32,
    },
    EmptyBankName {
        bank_id: u16,
    },
    DuplicateBankId {
        bank_id: u16,
    },
    UnknownBankId {
        bank_id: u16,
    },
    PresetNotFound {
        number: i32,
    },
    FactoryBankEmpty,
    BankLimitExceeded {
        max_banks: usize,
    },
    PresetLimitExceeded {
        max_presets: usize,
    },
    MultipleDefaultPresets {
        first: i32,
        second: i32,
    },
    NonContiguousPresetNumber {
        expected: i32,
        actual: i32,
    },
    FallbackPresetUnavailable {
        requested: i32,
        fallback: i32,
    },
    SnapshotOutOfRange {
        index: usize,
        total: usize,
    },
    InvalidVersionRegression {
        current: u32,
        incoming: u32,
    },
    StateDesynchronized {
        host_number: i32,
        plugin_number: i32,
    },
    InvalidConfig {
        detail: String,
    },
}

impl fmt::Display for AuV2PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFactoryPresetNumber { number } => {
                write!(f, "出厂预设编号必须为非负整数，实际为 {number}")
            }
            Self::DuplicatePresetNumber { number } => {
                write!(f, "出厂预设编号 {number} 重复注册")
            }
            Self::DuplicatePresetName { bank_id, name } => {
                write!(f, "预设库 {bank_id} 内存在重复预设名称：{name}")
            }
            Self::EmptyPresetName { number } => {
                write!(f, "预设编号 {number} 的名称不能为空")
            }
            Self::EmptyBankName { bank_id } => {
                write!(f, "预设库 {bank_id} 的名称不能为空")
            }
            Self::DuplicateBankId { bank_id } => {
                write!(f, "预设库编号 {bank_id} 重复注册")
            }
            Self::UnknownBankId { bank_id } => {
                write!(f, "未找到编号为 {bank_id} 的预设库")
            }
            Self::PresetNotFound { number } => {
                write!(f, "未找到编号为 {number} 的出厂预设")
            }
            Self::FactoryBankEmpty => {
                write!(f, "出厂预设库为空，无法执行枚举或回退")
            }
            Self::BankLimitExceeded { max_banks } => {
                write!(f, "预设库数量超出上限 {max_banks}")
            }
            Self::PresetLimitExceeded { max_presets } => {
                write!(f, "单个预设库的预设数量超出上限 {max_presets}")
            }
            Self::MultipleDefaultPresets { first, second } => {
                write!(f, "存在多个默认出厂预设：{first} 与 {second}")
            }
            Self::NonContiguousPresetNumber { expected, actual } => {
                write!(f, "出厂预设编号不连续，期望 {expected}，实际为 {actual}")
            }
            Self::FallbackPresetUnavailable {
                requested,
                fallback,
            } => {
                write!(
                    f,
                    "请求预设 {requested} 缺失且指定的回退预设 {fallback} 同样不可用"
                )
            }
            Self::SnapshotOutOfRange { index, total } => {
                write!(f, "预设索引 {index} 超出范围，总数为 {total}")
            }
            Self::InvalidVersionRegression { current, incoming } => {
                write!(f, "预设版本不可回退：当前版本 {current}，新版本 {incoming}")
            }
            Self::StateDesynchronized {
                host_number,
                plugin_number,
            } => {
                write!(
                    f,
                    "宿主与插件预设索引不一致：宿主 {host_number}，插件 {plugin_number}"
                )
            }
            Self::InvalidConfig { detail } => {
                write!(f, "预设库配置无效：{detail}")
            }
        }
    }
}

impl std::error::Error for AuV2PresetError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2CatalogDiff {
    pub added: Vec<i32>,
    pub removed: Vec<i32>,
    pub renamed: Vec<(i32, String, String)>,
    pub moved_bank: Vec<(i32, u16, u16)>,
    pub version_bumped: Vec<(i32, u32, u32)>,
}

impl AuV2CatalogDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.renamed.is_empty()
            && self.moved_bank.is_empty()
            && self.version_bumped.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2FallbackResolution {
    pub requested_number: i32,
    pub resolved_number: i32,
    pub resolved_name: String,
    pub degraded: bool,
    pub reason: Option<AuV2FallbackReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetSyncEvent {
    pub revision: u64,
    pub source: AuV2SyncSource,
    pub requested_number: i32,
    pub effective_number: i32,
    pub state: AuV2PresetSyncState,
    pub reason: Option<AuV2FallbackReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetSyncOutcome {
    pub state: AuV2PresetSyncState,
    pub effective_number: i32,
    pub effective_name: String,
    pub effective_index: Option<usize>,
    pub degraded: bool,
    pub reason: Option<AuV2FallbackReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetSyncReport {
    pub total_banks: usize,
    pub total_presets: usize,
    pub host_preset_number: i32,
    pub plugin_preset_number: i32,
    pub effective_preset_number: i32,
    pub effective_name: String,
    pub last_valid_factory_number: Option<i32>,
    pub sync_state: AuV2PresetSyncState,
    pub is_user_dirty: bool,
    pub fallback_count: u64,
    pub revision: u64,
    pub event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2FactoryPresetCatalog {
    config: AuV2PresetBankConfig,
    banks: BTreeMap<u16, AuV2PresetBank>,
    presets: BTreeMap<i32, AuV2FactoryPresetEntry>,
    default_preset_number: Option<i32>,
    catalog_version: u32,
}

impl AuV2FactoryPresetCatalog {
    pub fn untitled_preset_number() -> i32 {
        -1
    }

    pub fn untitled_preset_name() -> &'static str {
        "未命名预设"
    }

    pub fn new(config: AuV2PresetBankConfig) -> Result<Self, AuV2PresetError> {
        if config.max_banks == 0 {
            return Err(AuV2PresetError::InvalidConfig {
                detail: "最大预设库数量必须大于零".to_string(),
            });
        }
        if config.max_presets_per_bank == 0 {
            return Err(AuV2PresetError::InvalidConfig {
                detail: "单库最大预设数量必须大于零".to_string(),
            });
        }
        Ok(Self {
            config,
            banks: BTreeMap::new(),
            presets: BTreeMap::new(),
            default_preset_number: None,
            catalog_version: 1,
        })
    }

    pub fn config(&self) -> &AuV2PresetBankConfig {
        &self.config
    }

    pub fn catalog_version(&self) -> u32 {
        self.catalog_version
    }

    pub fn bump_version(&mut self, incoming: u32) -> Result<(), AuV2PresetError> {
        if incoming < self.catalog_version {
            return Err(AuV2PresetError::InvalidVersionRegression {
                current: self.catalog_version,
                incoming,
            });
        }
        self.catalog_version = incoming;
        Ok(())
    }

    pub fn register_bank(&mut self, bank: AuV2PresetBank) -> Result<(), AuV2PresetError> {
        if bank.name.trim().is_empty() {
            return Err(AuV2PresetError::EmptyBankName {
                bank_id: bank.bank_id,
            });
        }
        if self.banks.contains_key(&bank.bank_id) {
            return Err(AuV2PresetError::DuplicateBankId {
                bank_id: bank.bank_id,
            });
        }
        if self.banks.len() >= self.config.max_banks {
            return Err(AuV2PresetError::BankLimitExceeded {
                max_banks: self.config.max_banks,
            });
        }
        self.banks.insert(bank.bank_id, bank);
        Ok(())
    }

    pub fn register_preset(
        &mut self,
        entry: AuV2FactoryPresetEntry,
    ) -> Result<(), AuV2PresetError> {
        if entry.preset_number < 0 {
            return Err(AuV2PresetError::InvalidFactoryPresetNumber {
                number: entry.preset_number,
            });
        }
        if entry.name.trim().is_empty() {
            return Err(AuV2PresetError::EmptyPresetName {
                number: entry.preset_number,
            });
        }
        if !self.banks.contains_key(&entry.bank_id) {
            return Err(AuV2PresetError::UnknownBankId {
                bank_id: entry.bank_id,
            });
        }
        if self.presets.contains_key(&entry.preset_number) {
            return Err(AuV2PresetError::DuplicatePresetNumber {
                number: entry.preset_number,
            });
        }
        let bank_count = self
            .presets
            .values()
            .filter(|existing| existing.bank_id == entry.bank_id)
            .count();
        if bank_count >= self.config.max_presets_per_bank {
            return Err(AuV2PresetError::PresetLimitExceeded {
                max_presets: self.config.max_presets_per_bank,
            });
        }
        let trimmed = entry.name.trim();
        let name_conflict = self.presets.values().any(|existing| {
            let same_name = existing.name.trim().eq_ignore_ascii_case(trimmed);
            if self.config.allow_duplicate_names_across_banks {
                existing.bank_id == entry.bank_id && same_name
            } else {
                same_name
            }
        });
        if name_conflict {
            return Err(AuV2PresetError::DuplicatePresetName {
                bank_id: entry.bank_id,
                name: entry.name,
            });
        }
        if entry.is_default {
            if let Some(first) = self.default_preset_number {
                return Err(AuV2PresetError::MultipleDefaultPresets {
                    first,
                    second: entry.preset_number,
                });
            }
            self.default_preset_number = Some(entry.preset_number);
        }
        self.presets.insert(entry.preset_number, entry);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), AuV2PresetError> {
        let mut defaults: Vec<i32> = Vec::new();
        let mut seen_global_names: BTreeSet<String> = BTreeSet::new();
        let mut seen_bank_names: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
        let mut expected_number: i32 = 0;

        for (number, entry) in &self.presets {
            if *number < 0 || entry.preset_number != *number {
                return Err(AuV2PresetError::InvalidFactoryPresetNumber {
                    number: entry.preset_number,
                });
            }
            if !self.banks.contains_key(&entry.bank_id) {
                return Err(AuV2PresetError::UnknownBankId {
                    bank_id: entry.bank_id,
                });
            }
            if entry.name.trim().is_empty() {
                return Err(AuV2PresetError::EmptyPresetName { number: *number });
            }
            if self.config.require_contiguous_indices {
                if *number != expected_number {
                    return Err(AuV2PresetError::NonContiguousPresetNumber {
                        expected: expected_number,
                        actual: *number,
                    });
                }
                expected_number = expected_number.saturating_add(1);
            }
            let normalized = entry.name.trim().to_ascii_lowercase();
            if self.config.allow_duplicate_names_across_banks {
                let bank_set = seen_bank_names.entry(entry.bank_id).or_default();
                if !bank_set.insert(normalized) {
                    return Err(AuV2PresetError::DuplicatePresetName {
                        bank_id: entry.bank_id,
                        name: entry.name.clone(),
                    });
                }
            } else if !seen_global_names.insert(normalized) {
                return Err(AuV2PresetError::DuplicatePresetName {
                    bank_id: entry.bank_id,
                    name: entry.name.clone(),
                });
            }
            if entry.is_default {
                defaults.push(*number);
            }
        }
        if defaults.len() > 1 {
            return Err(AuV2PresetError::MultipleDefaultPresets {
                first: defaults[0],
                second: defaults[1],
            });
        }
        Ok(())
    }

    pub fn bank_count(&self) -> usize {
        self.banks.len()
    }

    pub fn preset_count(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn default_preset_number(&self) -> Option<i32> {
        self.default_preset_number
    }

    pub fn get_bank(&self, bank_id: u16) -> Option<&AuV2PresetBank> {
        self.banks.get(&bank_id)
    }

    pub fn find_by_number(&self, number: i32) -> Option<&AuV2FactoryPresetEntry> {
        if number < 0 {
            return None;
        }
        self.presets.get(&number)
    }

    pub fn find_by_name(&self, name: &str) -> Vec<&AuV2FactoryPresetEntry> {
        let needle = name.trim();
        self.presets
            .values()
            .filter(|entry| entry.name.trim().eq_ignore_ascii_case(needle))
            .collect()
    }

    pub fn enumerate_banks(&self) -> Vec<&AuV2PresetBank> {
        self.banks.values().collect()
    }

    pub fn enumerate_all(&self) -> Vec<&AuV2FactoryPresetEntry> {
        self.presets.values().collect()
    }

    pub fn enumerate_by_bank(
        &self,
        bank_id: u16,
    ) -> Result<Vec<&AuV2FactoryPresetEntry>, AuV2PresetError> {
        if !self.banks.contains_key(&bank_id) {
            return Err(AuV2PresetError::UnknownBankId { bank_id });
        }
        Ok(self
            .presets
            .values()
            .filter(|entry| entry.bank_id == bank_id)
            .collect())
    }

    pub fn enumerate_by_category(&self, category: &str) -> Vec<&AuV2FactoryPresetEntry> {
        let needle = category.trim();
        self.presets
            .values()
            .filter(|entry| {
                entry
                    .category
                    .as_deref()
                    .map(|cat| cat.trim().eq_ignore_ascii_case(needle))
                    .unwrap_or(false)
            })
            .collect()
    }

    pub fn index_of_number(&self, number: i32) -> Option<usize> {
        if number < 0 {
            return None;
        }
        self.presets.keys().position(|k| *k == number)
    }

    pub fn number_at_index(&self, index: usize) -> Result<i32, AuV2PresetError> {
        let total = self.presets.len();
        self.presets
            .keys()
            .nth(index)
            .copied()
            .ok_or(AuV2PresetError::SnapshotOutOfRange { index, total })
    }

    pub fn lowest_preset_number(&self) -> Option<i32> {
        self.presets.keys().next().copied()
    }

    pub fn diff(&self, newer: &Self) -> AuV2CatalogDiff {
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut renamed = Vec::new();
        let mut moved_bank = Vec::new();
        let mut version_bumped = Vec::new();

        for (number, old_entry) in &self.presets {
            match newer.presets.get(number) {
                None => removed.push(*number),
                Some(new_entry) => {
                    if old_entry.name != new_entry.name {
                        renamed.push((*number, old_entry.name.clone(), new_entry.name.clone()));
                    }
                    if old_entry.bank_id != new_entry.bank_id {
                        moved_bank.push((*number, old_entry.bank_id, new_entry.bank_id));
                    }
                    if old_entry.version != new_entry.version {
                        version_bumped.push((*number, old_entry.version, new_entry.version));
                    }
                }
            }
        }
        for number in newer.presets.keys() {
            if !self.presets.contains_key(number) {
                added.push(*number);
            }
        }

        AuV2CatalogDiff {
            added,
            removed,
            renamed,
            moved_bank,
            version_bumped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV2PresetSyncController {
    host_preset_number: i32,
    plugin_preset_number: i32,
    last_valid_factory_number: Option<i32>,
    effective_preset_number: i32,
    effective_name: String,
    sync_state: AuV2PresetSyncState,
    is_user_dirty: bool,
    host_revision: u64,
    plugin_revision: u64,
    revision: u64,
    fallback_count: u64,
    audit_log: Vec<AuV2PresetSyncEvent>,
    max_audit_entries: usize,
}

impl AuV2PresetSyncController {
    pub fn new(catalog: &AuV2FactoryPresetCatalog) -> Self {
        let initial_number = catalog
            .default_preset_number()
            .or_else(|| catalog.lowest_preset_number())
            .unwrap_or_else(AuV2FactoryPresetCatalog::untitled_preset_number);
        let (effective_name, sync_state, last_valid) =
            if let Some(entry) = catalog.find_by_number(initial_number) {
                (
                    entry.name.clone(),
                    AuV2PresetSyncState::Synchronized,
                    Some(entry.preset_number),
                )
            } else {
                (
                    AuV2FactoryPresetCatalog::untitled_preset_name().to_string(),
                    AuV2PresetSyncState::EmptyCatalog,
                    None,
                )
            };

        Self {
            host_preset_number: initial_number,
            plugin_preset_number: initial_number,
            last_valid_factory_number: last_valid,
            effective_preset_number: initial_number,
            effective_name,
            sync_state,
            is_user_dirty: false,
            host_revision: 0,
            plugin_revision: 0,
            revision: 0,
            fallback_count: 0,
            audit_log: Vec::new(),
            max_audit_entries: 128,
        }
    }

    pub fn resolve_missing_preset(
        &self,
        catalog: &AuV2FactoryPresetCatalog,
        requested_number: i32,
        reason: AuV2FallbackReason,
    ) -> Result<AuV2FallbackResolution, AuV2PresetError> {
        if let Some(entry) = catalog.find_by_number(requested_number) {
            return Ok(AuV2FallbackResolution {
                requested_number,
                resolved_number: entry.preset_number,
                resolved_name: entry.name.clone(),
                degraded: false,
                reason: None,
            });
        }

        let policy = catalog.config().fallback_policy;
        let untitled_num = AuV2FactoryPresetCatalog::untitled_preset_number();
        let untitled_name = AuV2FactoryPresetCatalog::untitled_preset_name().to_string();

        if catalog.is_empty() {
            return match policy {
                AuV2MissingPresetFallbackPolicy::KeepUntitledState => Ok(AuV2FallbackResolution {
                    requested_number,
                    resolved_number: untitled_num,
                    resolved_name: untitled_name,
                    degraded: true,
                    reason: Some(reason),
                }),
                _ => Err(AuV2PresetError::FactoryBankEmpty),
            };
        }

        let candidate = match policy {
            AuV2MissingPresetFallbackPolicy::DefaultPreset => catalog
                .default_preset_number()
                .or_else(|| catalog.lowest_preset_number()),
            AuV2MissingPresetFallbackPolicy::LowestPresetNumber => catalog.lowest_preset_number(),
            AuV2MissingPresetFallbackPolicy::LastKnownValid => self
                .last_valid_factory_number
                .filter(|num| catalog.find_by_number(*num).is_some())
                .or_else(|| catalog.default_preset_number())
                .or_else(|| catalog.lowest_preset_number()),
            AuV2MissingPresetFallbackPolicy::SpecificPreset(fallback) => {
                if catalog.find_by_number(fallback).is_some() {
                    Some(fallback)
                } else {
                    return Err(AuV2PresetError::FallbackPresetUnavailable {
                        requested: requested_number,
                        fallback,
                    });
                }
            }
            AuV2MissingPresetFallbackPolicy::KeepUntitledState => {
                return Ok(AuV2FallbackResolution {
                    requested_number,
                    resolved_number: untitled_num,
                    resolved_name: untitled_name,
                    degraded: true,
                    reason: Some(reason),
                });
            }
        };

        let resolved_number = candidate.ok_or(AuV2PresetError::FactoryBankEmpty)?;
        let entry =
            catalog
                .find_by_number(resolved_number)
                .ok_or(AuV2PresetError::PresetNotFound {
                    number: resolved_number,
                })?;

        Ok(AuV2FallbackResolution {
            requested_number,
            resolved_number: entry.preset_number,
            resolved_name: entry.name.clone(),
            degraded: true,
            reason: Some(reason),
        })
    }

    pub fn sync_from_host(
        &mut self,
        catalog: &AuV2FactoryPresetCatalog,
        host_number: i32,
        host_revision: u64,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        self.host_preset_number = host_number;
        self.host_revision = host_revision;
        let reason = if host_number < 0 {
            AuV2FallbackReason::InvalidNegativePresetNumber
        } else {
            AuV2FallbackReason::MissingPresetNumber
        };
        let resolution = self.resolve_missing_preset(catalog, host_number, reason)?;
        self.plugin_preset_number = resolution.resolved_number;
        self.apply_resolution(catalog, AuV2SyncSource::Host, resolution)
    }

    pub fn sync_from_plugin(
        &mut self,
        catalog: &AuV2FactoryPresetCatalog,
        plugin_number: i32,
        plugin_revision: u64,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        self.plugin_preset_number = plugin_number;
        self.plugin_revision = plugin_revision;
        let reason = if plugin_number < 0 {
            AuV2FallbackReason::InvalidNegativePresetNumber
        } else {
            AuV2FallbackReason::MissingPresetNumber
        };
        let resolution = self.resolve_missing_preset(catalog, plugin_number, reason)?;
        self.host_preset_number = resolution.resolved_number;
        self.apply_resolution(catalog, AuV2SyncSource::Plugin, resolution)
    }

    pub fn reconcile(
        &mut self,
        catalog: &AuV2FactoryPresetCatalog,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        let chosen = match catalog.config().sync_mode {
            AuV2PresetSyncMode::HostAuthoritative => self.host_preset_number,
            AuV2PresetSyncMode::PluginAuthoritative => self.plugin_preset_number,
            AuV2PresetSyncMode::LastWriterWins => {
                if self.plugin_revision > self.host_revision {
                    self.plugin_preset_number
                } else {
                    self.host_preset_number
                }
            }
            AuV2PresetSyncMode::StrictMatch => {
                if self.host_preset_number != self.plugin_preset_number {
                    self.sync_state = AuV2PresetSyncState::Desynchronized;
                    return Err(AuV2PresetError::StateDesynchronized {
                        host_number: self.host_preset_number,
                        plugin_number: self.plugin_preset_number,
                    });
                }
                self.host_preset_number
            }
        };
        let reason = if chosen < 0 {
            AuV2FallbackReason::InvalidNegativePresetNumber
        } else {
            AuV2FallbackReason::MissingPresetNumber
        };
        let resolution = self.resolve_missing_preset(catalog, chosen, reason)?;
        self.host_preset_number = resolution.resolved_number;
        self.plugin_preset_number = resolution.resolved_number;
        self.apply_resolution(catalog, AuV2SyncSource::Reconcile, resolution)
    }

    pub fn mark_user_modified(&mut self, custom_name: Option<&str>) {
        self.revision = self.revision.saturating_add(1);
        self.is_user_dirty = true;
        let untitled_num = AuV2FactoryPresetCatalog::untitled_preset_number();
        self.host_preset_number = untitled_num;
        self.plugin_preset_number = untitled_num;
        self.effective_preset_number = untitled_num;
        self.effective_name = match custom_name.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => name.to_string(),
            None => AuV2FactoryPresetCatalog::untitled_preset_name().to_string(),
        };
        self.sync_state = AuV2PresetSyncState::UntitledModified;
        self.push_event(AuV2PresetSyncEvent {
            revision: self.revision,
            source: AuV2SyncSource::Plugin,
            requested_number: untitled_num,
            effective_number: untitled_num,
            state: AuV2PresetSyncState::UntitledModified,
            reason: None,
        });
    }

    pub fn apply_catalog_update(
        &mut self,
        new_catalog: &AuV2FactoryPresetCatalog,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        let current = self.effective_preset_number;
        let resolution = self.resolve_missing_preset(
            new_catalog,
            current,
            AuV2FallbackReason::RemovedDuringCatalogUpdate,
        )?;
        self.host_preset_number = resolution.resolved_number;
        self.plugin_preset_number = resolution.resolved_number;
        self.apply_resolution(new_catalog, AuV2SyncSource::CatalogUpdate, resolution)
    }

    pub fn step_preset(
        &mut self,
        catalog: &AuV2FactoryPresetCatalog,
        delta: isize,
        wrap: bool,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        let entries = catalog.enumerate_all();
        if entries.is_empty() {
            return Err(AuV2PresetError::FactoryBankEmpty);
        }
        let len = entries.len() as isize;
        let current_idx = catalog
            .index_of_number(self.effective_preset_number)
            .unwrap_or(0) as isize;
        let next_idx = if wrap {
            (current_idx + delta).rem_euclid(len) as usize
        } else {
            (current_idx + delta).clamp(0, len - 1) as usize
        };
        let target_number = entries[next_idx].preset_number;
        let resolution = self.resolve_missing_preset(
            catalog,
            target_number,
            AuV2FallbackReason::OutOfBoundsIndex,
        )?;
        self.host_preset_number = resolution.resolved_number;
        self.plugin_preset_number = resolution.resolved_number;
        self.apply_resolution(catalog, AuV2SyncSource::ManualStep, resolution)
    }

    pub fn sync_state(&self) -> AuV2PresetSyncState {
        self.sync_state
    }

    pub fn effective_preset_number(&self) -> i32 {
        self.effective_preset_number
    }

    pub fn effective_name(&self) -> &str {
        &self.effective_name
    }

    pub fn last_valid_factory_number(&self) -> Option<i32> {
        self.last_valid_factory_number
    }

    pub fn is_user_dirty(&self) -> bool {
        self.is_user_dirty
    }

    pub fn fallback_count(&self) -> u64 {
        self.fallback_count
    }

    pub fn audit_log(&self) -> &[AuV2PresetSyncEvent] {
        &self.audit_log
    }

    pub fn build_report(&self, catalog: &AuV2FactoryPresetCatalog) -> AuV2PresetSyncReport {
        AuV2PresetSyncReport {
            total_banks: catalog.bank_count(),
            total_presets: catalog.preset_count(),
            host_preset_number: self.host_preset_number,
            plugin_preset_number: self.plugin_preset_number,
            effective_preset_number: self.effective_preset_number,
            effective_name: self.effective_name.clone(),
            last_valid_factory_number: self.last_valid_factory_number,
            sync_state: self.sync_state,
            is_user_dirty: self.is_user_dirty,
            fallback_count: self.fallback_count,
            revision: self.revision,
            event_count: self.audit_log.len(),
        }
    }

    fn apply_resolution(
        &mut self,
        catalog: &AuV2FactoryPresetCatalog,
        source: AuV2SyncSource,
        resolution: AuV2FallbackResolution,
    ) -> Result<AuV2PresetSyncOutcome, AuV2PresetError> {
        self.revision = self.revision.saturating_add(1);
        self.effective_preset_number = resolution.resolved_number;
        self.effective_name = resolution.resolved_name.clone();
        self.is_user_dirty = resolution.resolved_number < 0;

        if resolution.resolved_number >= 0 {
            self.last_valid_factory_number = Some(resolution.resolved_number);
        }

        let state = if resolution.degraded {
            self.fallback_count = self.fallback_count.saturating_add(1);
            AuV2PresetSyncState::FallbackApplied
        } else {
            AuV2PresetSyncState::Synchronized
        };
        self.sync_state = state;

        self.push_event(AuV2PresetSyncEvent {
            revision: self.revision,
            source,
            requested_number: resolution.requested_number,
            effective_number: resolution.resolved_number,
            state,
            reason: resolution.reason,
        });

        Ok(AuV2PresetSyncOutcome {
            state,
            effective_number: resolution.resolved_number,
            effective_name: resolution.resolved_name,
            effective_index: catalog.index_of_number(resolution.resolved_number),
            degraded: resolution.degraded,
            reason: resolution.reason,
        })
    }

    fn push_event(&mut self, event: AuV2PresetSyncEvent) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(event);
    }
}

#[cfg(test)]
mod tests;
