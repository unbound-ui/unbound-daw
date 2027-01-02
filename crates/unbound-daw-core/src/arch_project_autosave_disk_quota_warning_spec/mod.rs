use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiskWatermarkLevel {
    Healthy,
    Notice,
    Warning,
    Critical,
    Emergency,
}

impl DiskWatermarkLevel {
    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Notice => 1,
            Self::Warning => 2,
            Self::Critical => 3,
            Self::Emergency => 4,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Notice => "提示",
            Self::Warning => "预警",
            Self::Critical => "严重",
            Self::Emergency => "紧急",
        }
    }

    pub fn should_notify_user(self) -> bool {
        self.severity_rank() >= Self::Notice.severity_rank()
    }

    pub fn allows_full_snapshot(self) -> bool {
        matches!(self, Self::Healthy | Self::Notice)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationMode {
    Normal,
    IntervalExtended,
    SkipPeakCache,
    CompressMetadataOnly,
    EvictOlderAutosaves,
    PausedReadOnly,
}

impl DegradationMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Normal => "正常全量",
            Self::IntervalExtended => "拉长周期",
            Self::SkipPeakCache => "跳过峰值缓存",
            Self::CompressMetadataOnly => "仅保存压缩元数据",
            Self::EvictOlderAutosaves => "自动回收旧快照",
            Self::PausedReadOnly => "暂停自动保存",
        }
    }

    pub fn priority_order(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::IntervalExtended => 1,
            Self::SkipPeakCache => 2,
            Self::CompressMetadataOnly => 3,
            Self::EvictOlderAutosaves => 4,
            Self::PausedReadOnly => 5,
        }
    }

    pub fn writes_audio_peaks(self) -> bool {
        matches!(self, Self::Normal | Self::IntervalExtended)
    }

    pub fn writes_full_project(self) -> bool {
        matches!(
            self,
            Self::Normal | Self::IntervalExtended | Self::SkipPeakCache | Self::EvictOlderAutosaves
        )
    }

    pub fn allows_autosave_write(self) -> bool {
        !matches!(self, Self::PausedReadOnly)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskQuotaError {
    InvalidVolumeId,
    InvalidTotalCapacity,
    FreeExceedsTotal { free_bytes: u64, total_bytes: u64 },
    InvalidThresholdOrder { detail: String },
    InvalidBaseInterval,
    InvalidReserveBytes,
    InvalidHysteresisMargin { margin_bps: u16 },
    InvalidSafetyFactor { factor_bps: u16 },
    InvalidSnapshotEstimate { detail: String },
    VolumeNotRegistered { volume_id: String },
    DuplicateVolumeId { volume_id: String },
    InvalidSlotId,
    InvalidIntervalMultiplier,
}

impl fmt::Display for DiskQuotaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVolumeId => write!(f, "卷标识不能为空或仅包含空白字符"),
            Self::InvalidTotalCapacity => write!(f, "磁盘卷总容量必须大于零"),
            Self::FreeExceedsTotal {
                free_bytes,
                total_bytes,
            } => write!(
                f,
                "剩余空间（{} 字节）不能大于卷总容量（{} 字节）",
                free_bytes, total_bytes
            ),
            Self::InvalidThresholdOrder { detail } => {
                write!(f, "水位阈值配置无效：{}", detail)
            }
            Self::InvalidBaseInterval => write!(f, "基础自动保存间隔秒数必须大于零"),
            Self::InvalidReserveBytes => write!(f, "最小保留空间字节数必须大于零"),
            Self::InvalidHysteresisMargin { margin_bps } => {
                write!(f, "迟滞回差万分比无效：{}（允许范围 0..2000）", margin_bps)
            }
            Self::InvalidSafetyFactor { factor_bps } => {
                write!(
                    f,
                    "空间安全系数万分比无效：{}（必须不小于 10000）",
                    factor_bps
                )
            }
            Self::InvalidSnapshotEstimate { detail } => {
                write!(f, "自动保存写入估算无效：{}", detail)
            }
            Self::VolumeNotRegistered { volume_id } => {
                write!(f, "未找到已注册的磁盘卷：{}", volume_id)
            }
            Self::DuplicateVolumeId { volume_id } => {
                write!(f, "磁盘卷标识重复注册：{}", volume_id)
            }
            Self::InvalidSlotId => write!(f, "自动保存快照槽位标识不能为空"),
            Self::InvalidIntervalMultiplier => write!(f, "自动保存间隔倍增系数必须不小于 1"),
        }
    }
}

impl std::error::Error for DiskQuotaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkThresholds {
    pub notice_free_ratio_bps: u16,
    pub warning_free_ratio_bps: u16,
    pub critical_free_ratio_bps: u16,
    pub emergency_free_ratio_bps: u16,
    pub notice_free_bytes_floor: u64,
    pub warning_free_bytes_floor: u64,
    pub critical_free_bytes_floor: u64,
    pub emergency_free_bytes_floor: u64,
    pub min_reserve_bytes: u64,
    pub hysteresis_margin_bps: u16,
}

impl Default for WatermarkThresholds {
    fn default() -> Self {
        Self {
            notice_free_ratio_bps: 2000,
            warning_free_ratio_bps: 1000,
            critical_free_ratio_bps: 500,
            emergency_free_ratio_bps: 200,
            notice_free_bytes_floor: 4 * 1024 * 1024 * 1024,
            warning_free_bytes_floor: 2 * 1024 * 1024 * 1024,
            critical_free_bytes_floor: 1024 * 1024 * 1024,
            emergency_free_bytes_floor: 256 * 1024 * 1024,
            min_reserve_bytes: 128 * 1024 * 1024,
            hysteresis_margin_bps: 150,
        }
    }
}

impl WatermarkThresholds {
    pub fn validate(&self) -> Result<(), DiskQuotaError> {
        if self.notice_free_ratio_bps > 10_000 {
            return Err(DiskQuotaError::InvalidThresholdOrder {
                detail: String::from("提示水位比例不能超过 10000 万分比"),
            });
        }
        if !(self.notice_free_ratio_bps > self.warning_free_ratio_bps
            && self.warning_free_ratio_bps > self.critical_free_ratio_bps
            && self.critical_free_ratio_bps > self.emergency_free_ratio_bps
            && self.emergency_free_ratio_bps > 0)
        {
            return Err(DiskQuotaError::InvalidThresholdOrder {
                detail: String::from("水位比例必须严格满足 提示 > 预警 > 严重 > 紧急 > 0"),
            });
        }
        if !(self.notice_free_bytes_floor > self.warning_free_bytes_floor
            && self.warning_free_bytes_floor > self.critical_free_bytes_floor
            && self.critical_free_bytes_floor > self.emergency_free_bytes_floor
            && self.emergency_free_bytes_floor > 0)
        {
            return Err(DiskQuotaError::InvalidThresholdOrder {
                detail: String::from("水位绝对字节底线必须严格满足 提示 > 预警 > 严重 > 紧急 > 0"),
            });
        }
        if self.min_reserve_bytes == 0 {
            return Err(DiskQuotaError::InvalidReserveBytes);
        }
        if self.hysteresis_margin_bps >= 2000 {
            return Err(DiskQuotaError::InvalidHysteresisMargin {
                margin_bps: self.hysteresis_margin_bps,
            });
        }
        Ok(())
    }

    pub fn classify_raw(&self, free_ratio_bps: u16, free_bytes: u64) -> DiskWatermarkLevel {
        if free_ratio_bps <= self.emergency_free_ratio_bps
            || free_bytes <= self.emergency_free_bytes_floor
            || free_bytes <= self.min_reserve_bytes
        {
            return DiskWatermarkLevel::Emergency;
        }
        if free_ratio_bps <= self.critical_free_ratio_bps
            || free_bytes <= self.critical_free_bytes_floor
        {
            return DiskWatermarkLevel::Critical;
        }
        if free_ratio_bps <= self.warning_free_ratio_bps
            || free_bytes <= self.warning_free_bytes_floor
        {
            return DiskWatermarkLevel::Warning;
        }
        if free_ratio_bps <= self.notice_free_ratio_bps
            || free_bytes <= self.notice_free_bytes_floor
        {
            return DiskWatermarkLevel::Notice;
        }
        DiskWatermarkLevel::Healthy
    }

    pub fn apply_hysteresis(
        &self,
        current: DiskWatermarkLevel,
        free_ratio_bps: u16,
        free_bytes: u64,
    ) -> DiskWatermarkLevel {
        let raw = self.classify_raw(free_ratio_bps, free_bytes);
        if raw.severity_rank() >= current.severity_rank() {
            return raw;
        }
        let margin = self.hysteresis_margin_bps;
        let recovered_from_emergency = free_ratio_bps
            > self.emergency_free_ratio_bps.saturating_add(margin)
            && free_bytes > self.emergency_free_bytes_floor
            && free_bytes > self.min_reserve_bytes;
        let recovered_from_critical = free_ratio_bps
            > self.critical_free_ratio_bps.saturating_add(margin)
            && free_bytes > self.critical_free_bytes_floor;
        let recovered_from_warning = free_ratio_bps
            > self.warning_free_ratio_bps.saturating_add(margin)
            && free_bytes > self.warning_free_bytes_floor;
        let recovered_from_notice = free_ratio_bps
            > self.notice_free_ratio_bps.saturating_add(margin)
            && free_bytes > self.notice_free_bytes_floor;

        match current {
            DiskWatermarkLevel::Healthy => DiskWatermarkLevel::Healthy,
            DiskWatermarkLevel::Notice => {
                if recovered_from_notice {
                    DiskWatermarkLevel::Healthy
                } else {
                    DiskWatermarkLevel::Notice
                }
            }
            DiskWatermarkLevel::Warning => {
                if recovered_from_warning {
                    raw
                } else {
                    DiskWatermarkLevel::Warning
                }
            }
            DiskWatermarkLevel::Critical => {
                if recovered_from_critical {
                    raw
                } else {
                    DiskWatermarkLevel::Critical
                }
            }
            DiskWatermarkLevel::Emergency => {
                if recovered_from_emergency {
                    raw
                } else {
                    DiskWatermarkLevel::Emergency
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskVolumeSnapshot {
    pub volume_id: String,
    pub mount_label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub autosave_used_bytes: u64,
    pub observed_at_tick: u64,
    pub is_removable: bool,
    pub is_network_share: bool,
}

impl DiskVolumeSnapshot {
    pub fn new(
        volume_id: impl Into<String>,
        mount_label: impl Into<String>,
        total_bytes: u64,
        free_bytes: u64,
        autosave_used_bytes: u64,
        observed_at_tick: u64,
        is_removable: bool,
        is_network_share: bool,
    ) -> Result<Self, DiskQuotaError> {
        let volume_id = volume_id.into();
        if volume_id.trim().is_empty() {
            return Err(DiskQuotaError::InvalidVolumeId);
        }
        if total_bytes == 0 {
            return Err(DiskQuotaError::InvalidTotalCapacity);
        }
        if free_bytes > total_bytes {
            return Err(DiskQuotaError::FreeExceedsTotal {
                free_bytes,
                total_bytes,
            });
        }
        Ok(Self {
            volume_id,
            mount_label: mount_label.into(),
            total_bytes,
            free_bytes,
            autosave_used_bytes,
            observed_at_tick,
            is_removable,
            is_network_share,
        })
    }

    pub fn free_ratio_bps(&self) -> u16 {
        if self.total_bytes == 0 {
            return 0;
        }
        let ratio = (u128::from(self.free_bytes) * 10_000u128) / u128::from(self.total_bytes);
        if ratio > 10_000u128 {
            10_000
        } else {
            ratio as u16
        }
    }

    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn effective_free_after_reserve(&self, reserve_bytes: u64) -> u64 {
        self.free_bytes.saturating_sub(reserve_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveWriteEstimate {
    pub project_meta_bytes: u64,
    pub undo_journal_bytes: u64,
    pub peak_cache_bytes: u64,
    pub staged_audio_bytes: u64,
    pub requires_atomic_temp_copy: bool,
}

impl AutosaveWriteEstimate {
    pub fn validate(&self) -> Result<(), DiskQuotaError> {
        if self.project_meta_bytes == 0 {
            return Err(DiskQuotaError::InvalidSnapshotEstimate {
                detail: String::from("工程元数据字节数必须大于零"),
            });
        }
        Ok(())
    }

    pub fn full_payload_bytes(&self) -> u64 {
        self.project_meta_bytes
            .saturating_add(self.undo_journal_bytes)
            .saturating_add(self.peak_cache_bytes)
            .saturating_add(self.staged_audio_bytes)
    }

    pub fn metadata_only_bytes(&self) -> u64 {
        self.project_meta_bytes
            .saturating_add(self.undo_journal_bytes)
    }

    pub fn bytes_for_mode(&self, mode: DegradationMode) -> u64 {
        match mode {
            DegradationMode::Normal
            | DegradationMode::IntervalExtended
            | DegradationMode::EvictOlderAutosaves => self.full_payload_bytes(),
            DegradationMode::SkipPeakCache => self
                .project_meta_bytes
                .saturating_add(self.undo_journal_bytes)
                .saturating_add(self.staged_audio_bytes),
            DegradationMode::CompressMetadataOnly => {
                let raw = self.metadata_only_bytes();
                let compressed = raw / 2;
                compressed.max(self.project_meta_bytes / 2).max(1)
            }
            DegradationMode::PausedReadOnly => 0,
        }
    }

    pub fn required_free_bytes(
        &self,
        mode: DegradationMode,
        reserve_bytes: u64,
        safety_factor_bps: u16,
    ) -> u64 {
        let base = self.bytes_for_mode(mode);
        let temp_multiplier = if self.requires_atomic_temp_copy && base > 0 {
            2u128
        } else {
            1u128
        };
        let scaled =
            (u128::from(base) * temp_multiplier * u128::from(safety_factor_bps)) / 10_000u128;
        let payload_with_margin = if scaled > u128::from(u64::MAX) {
            u64::MAX
        } else {
            scaled as u64
        };
        payload_with_margin.saturating_add(reserve_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveCandidate {
    pub slot_id: String,
    pub volume_id: String,
    pub size_bytes: u64,
    pub created_at_tick: u64,
    pub pinned: bool,
    pub is_latest_checkpoint: bool,
}

impl AutosaveCandidate {
    pub fn is_evictable(&self) -> bool {
        !self.pinned && !self.is_latest_checkpoint
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarningAction {
    EmitToast {
        level: DiskWatermarkLevel,
        message: String,
    },
    SwitchDegradationMode {
        from: DegradationMode,
        to: DegradationMode,
    },
    ExtendInterval {
        base_interval_secs: u64,
        effective_interval_secs: u64,
    },
    ScheduleEviction {
        target_slot_ids: Vec<String>,
        reclaim_bytes: u64,
    },
    RedirectToFallbackVolume {
        from_volume_id: String,
        to_volume_id: String,
    },
    PauseAutosave {
        reason: String,
    },
    ClearWarning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveDiskQuotaPolicy {
    pub thresholds: WatermarkThresholds,
    pub base_interval_secs: u64,
    pub warning_interval_multiplier: u64,
    pub critical_interval_multiplier: u64,
    pub warning_cooldown_ticks: u64,
    pub min_keep_slots: usize,
    pub allow_fallback_volume: bool,
    pub allow_auto_eviction: bool,
    pub safety_factor_bps: u16,
}

impl Default for AutosaveDiskQuotaPolicy {
    fn default() -> Self {
        Self {
            thresholds: WatermarkThresholds::default(),
            base_interval_secs: 300,
            warning_interval_multiplier: 2,
            critical_interval_multiplier: 4,
            warning_cooldown_ticks: 60,
            min_keep_slots: 2,
            allow_fallback_volume: true,
            allow_auto_eviction: true,
            safety_factor_bps: 12_000,
        }
    }
}

impl AutosaveDiskQuotaPolicy {
    pub fn validate(&self) -> Result<(), DiskQuotaError> {
        self.thresholds.validate()?;
        if self.base_interval_secs == 0 {
            return Err(DiskQuotaError::InvalidBaseInterval);
        }
        if self.warning_interval_multiplier == 0 || self.critical_interval_multiplier == 0 {
            return Err(DiskQuotaError::InvalidIntervalMultiplier);
        }
        if self.safety_factor_bps < 10_000 {
            return Err(DiskQuotaError::InvalidSafetyFactor {
                factor_bps: self.safety_factor_bps,
            });
        }
        Ok(())
    }

    pub fn effective_interval_for_level(&self, level: DiskWatermarkLevel) -> u64 {
        match level {
            DiskWatermarkLevel::Healthy | DiskWatermarkLevel::Notice => self.base_interval_secs,
            DiskWatermarkLevel::Warning => self
                .base_interval_secs
                .saturating_mul(self.warning_interval_multiplier),
            DiskWatermarkLevel::Critical => self
                .base_interval_secs
                .saturating_mul(self.critical_interval_multiplier),
            DiskWatermarkLevel::Emergency => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeRuntimeState {
    pub current_level: DiskWatermarkLevel,
    pub current_mode: DegradationMode,
    pub last_notified_tick: Option<u64>,
    pub last_notified_level: Option<DiskWatermarkLevel>,
    pub consecutive_emergency_ticks: u64,
    pub last_reclaimed_bytes: u64,
}

impl Default for VolumeRuntimeState {
    fn default() -> Self {
        Self {
            current_level: DiskWatermarkLevel::Healthy,
            current_mode: DegradationMode::Normal,
            last_notified_tick: None,
            last_notified_level: None,
            consecutive_emergency_ticks: 0,
            last_reclaimed_bytes: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub tick: u64,
    pub volume_id: String,
    pub from_level: DiskWatermarkLevel,
    pub to_level: DiskWatermarkLevel,
    pub from_mode: DegradationMode,
    pub to_mode: DegradationMode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationReport {
    pub volume_id: String,
    pub previous_level: DiskWatermarkLevel,
    pub current_level: DiskWatermarkLevel,
    pub previous_mode: DegradationMode,
    pub current_mode: DegradationMode,
    pub free_ratio_bps: u16,
    pub free_bytes: u64,
    pub required_bytes: u64,
    pub effective_interval_secs: u64,
    pub deficit_bytes: u64,
    pub actions: Vec<WarningAction>,
    pub evicted_slot_ids: Vec<String>,
    pub fallback_volume_id: Option<String>,
    pub notification_suppressed_by_cooldown: bool,
    pub summary_message: String,
}

#[derive(Debug, Clone)]
pub struct AutosaveDiskQuotaGuard {
    policy: AutosaveDiskQuotaPolicy,
    volumes: BTreeMap<String, DiskVolumeSnapshot>,
    states: BTreeMap<String, VolumeRuntimeState>,
    slots: BTreeMap<String, AutosaveCandidate>,
    fallback_volumes: BTreeSet<String>,
    audit_log: Vec<AuditRecord>,
}

impl AutosaveDiskQuotaGuard {
    pub fn new(policy: AutosaveDiskQuotaPolicy) -> Result<Self, DiskQuotaError> {
        policy.validate()?;
        Ok(Self {
            policy,
            volumes: BTreeMap::new(),
            states: BTreeMap::new(),
            slots: BTreeMap::new(),
            fallback_volumes: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &AutosaveDiskQuotaPolicy {
        &self.policy
    }

    pub fn register_volume(&mut self, snapshot: DiskVolumeSnapshot) -> Result<(), DiskQuotaError> {
        if self.volumes.contains_key(&snapshot.volume_id) {
            return Err(DiskQuotaError::DuplicateVolumeId {
                volume_id: snapshot.volume_id,
            });
        }
        let key = snapshot.volume_id.clone();
        self.volumes.insert(key.clone(), snapshot);
        self.states.insert(key, VolumeRuntimeState::default());
        Ok(())
    }

    pub fn update_volume_snapshot(
        &mut self,
        snapshot: DiskVolumeSnapshot,
    ) -> Result<(), DiskQuotaError> {
        if !self.volumes.contains_key(&snapshot.volume_id) {
            return Err(DiskQuotaError::VolumeNotRegistered {
                volume_id: snapshot.volume_id,
            });
        }
        self.volumes.insert(snapshot.volume_id.clone(), snapshot);
        Ok(())
    }

    pub fn register_autosave_slot(
        &mut self,
        candidate: AutosaveCandidate,
    ) -> Result<(), DiskQuotaError> {
        if candidate.slot_id.trim().is_empty() {
            return Err(DiskQuotaError::InvalidSlotId);
        }
        if !self.volumes.contains_key(&candidate.volume_id) {
            return Err(DiskQuotaError::VolumeNotRegistered {
                volume_id: candidate.volume_id,
            });
        }
        self.slots.insert(candidate.slot_id.clone(), candidate);
        Ok(())
    }

    pub fn remove_autosave_slot(&mut self, slot_id: &str) -> Option<AutosaveCandidate> {
        self.slots.remove(slot_id)
    }

    pub fn add_fallback_volume(&mut self, volume_id: &str) -> Result<(), DiskQuotaError> {
        if !self.volumes.contains_key(volume_id) {
            return Err(DiskQuotaError::VolumeNotRegistered {
                volume_id: volume_id.to_string(),
            });
        }
        self.fallback_volumes.insert(volume_id.to_string());
        Ok(())
    }

    pub fn volume_state(&self, volume_id: &str) -> Option<&VolumeRuntimeState> {
        self.states.get(volume_id)
    }

    pub fn audit_records(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn plan_eviction(&self, volume_id: &str, target_reclaim_bytes: u64) -> (Vec<String>, u64) {
        if target_reclaim_bytes == 0 || !self.policy.allow_auto_eviction {
            return (Vec::new(), 0);
        }
        let mut volume_slots: Vec<&AutosaveCandidate> = self
            .slots
            .values()
            .filter(|slot| slot.volume_id == volume_id)
            .collect();
        let total_slots = volume_slots.len();
        if total_slots <= self.policy.min_keep_slots {
            return (Vec::new(), 0);
        }
        let max_removable = total_slots - self.policy.min_keep_slots;
        volume_slots.sort_by(|a, b| {
            a.created_at_tick
                .cmp(&b.created_at_tick)
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
                .then_with(|| a.slot_id.cmp(&b.slot_id))
        });

        let mut planned = Vec::new();
        let mut reclaimed = 0u64;
        for slot in volume_slots {
            if planned.len() >= max_removable || reclaimed >= target_reclaim_bytes {
                break;
            }
            if !slot.is_evictable() {
                continue;
            }
            planned.push(slot.slot_id.clone());
            reclaimed = reclaimed.saturating_add(slot.size_bytes);
        }
        (planned, reclaimed)
    }

    pub fn commit_eviction_plan(&mut self, slot_ids: &[String]) -> u64 {
        let mut reclaimed = 0u64;
        for id in slot_ids {
            if let Some(removed) = self.slots.remove(id) {
                reclaimed = reclaimed.saturating_add(removed.size_bytes);
                if let Some(vol) = self.volumes.get_mut(&removed.volume_id) {
                    vol.free_bytes = vol
                        .free_bytes
                        .saturating_add(removed.size_bytes)
                        .min(vol.total_bytes);
                    vol.autosave_used_bytes =
                        vol.autosave_used_bytes.saturating_sub(removed.size_bytes);
                }
            }
        }
        reclaimed
    }

    pub fn find_best_fallback_volume(
        &self,
        primary_volume_id: &str,
        required_bytes: u64,
    ) -> Option<String> {
        if !self.policy.allow_fallback_volume {
            return None;
        }
        let mut best: Option<(&DiskVolumeSnapshot, u8)> = None;
        for candidate_id in &self.fallback_volumes {
            if candidate_id == primary_volume_id {
                continue;
            }
            let Some(vol) = self.volumes.get(candidate_id) else {
                continue;
            };
            let level = self
                .policy
                .thresholds
                .classify_raw(vol.free_ratio_bps(), vol.free_bytes);
            if !level.allows_full_snapshot() || vol.free_bytes < required_bytes {
                continue;
            }
            let locality_penalty = match (vol.is_network_share, vol.is_removable) {
                (false, false) => 0u8,
                (false, true) => 1u8,
                (true, _) => 2u8,
            };
            let replace = match best {
                None => true,
                Some((prev_vol, prev_penalty)) => {
                    locality_penalty < prev_penalty
                        || (locality_penalty == prev_penalty
                            && vol.free_bytes > prev_vol.free_bytes)
                        || (locality_penalty == prev_penalty
                            && vol.free_bytes == prev_vol.free_bytes
                            && vol.volume_id < prev_vol.volume_id)
                }
            };
            if replace {
                best = Some((vol, locality_penalty));
            }
        }
        best.map(|(vol, _)| vol.volume_id.clone())
    }

    pub fn evaluate_autosave(
        &mut self,
        volume_id: &str,
        estimate: &AutosaveWriteEstimate,
        now_tick: u64,
    ) -> Result<EvaluationReport, DiskQuotaError> {
        estimate.validate()?;
        let snapshot = self.volumes.get(volume_id).cloned().ok_or_else(|| {
            DiskQuotaError::VolumeNotRegistered {
                volume_id: volume_id.to_string(),
            }
        })?;
        let prev_state = match self.states.get(volume_id) {
            Some(s) => s.clone(),
            None => VolumeRuntimeState::default(),
        };

        let free_ratio_bps = snapshot.free_ratio_bps();
        let next_level = self.policy.thresholds.apply_hysteresis(
            prev_state.current_level,
            free_ratio_bps,
            snapshot.free_bytes,
        );
        let full_required = estimate.required_free_bytes(
            DegradationMode::Normal,
            self.policy.thresholds.min_reserve_bytes,
            self.policy.safety_factor_bps,
        );
        let meta_required = estimate.required_free_bytes(
            DegradationMode::CompressMetadataOnly,
            self.policy.thresholds.min_reserve_bytes,
            self.policy.safety_factor_bps,
        );
        let deficit_bytes = full_required.saturating_sub(snapshot.free_bytes);

        let (planned_evictions, planned_reclaim) = if next_level.severity_rank()
            >= DiskWatermarkLevel::Critical.severity_rank()
            || deficit_bytes > 0
        {
            self.plan_eviction(
                volume_id,
                deficit_bytes.max(self.policy.thresholds.min_reserve_bytes),
            )
        } else {
            (Vec::new(), 0)
        };

        let projected_free = snapshot.free_bytes.saturating_add(planned_reclaim);
        let fallback_volume_id = if next_level.severity_rank()
            >= DiskWatermarkLevel::Critical.severity_rank()
            || projected_free < meta_required
        {
            self.find_best_fallback_volume(volume_id, full_required)
        } else {
            None
        };

        let next_mode = self.select_mode(
            next_level,
            snapshot.free_bytes,
            meta_required,
            !planned_evictions.is_empty(),
            fallback_volume_id.is_some(),
        );
        let required_bytes = estimate.required_free_bytes(
            next_mode,
            self.policy.thresholds.min_reserve_bytes,
            self.policy.safety_factor_bps,
        );
        let effective_interval_secs = self.policy.effective_interval_for_level(next_level);

        let mut actions = Vec::new();
        if prev_state.current_level.should_notify_user() && !next_level.should_notify_user() {
            actions.push(WarningAction::ClearWarning);
        }
        if prev_state.current_mode != next_mode {
            actions.push(WarningAction::SwitchDegradationMode {
                from: prev_state.current_mode,
                to: next_mode,
            });
        }
        if effective_interval_secs > self.policy.base_interval_secs {
            actions.push(WarningAction::ExtendInterval {
                base_interval_secs: self.policy.base_interval_secs,
                effective_interval_secs,
            });
        }
        if !planned_evictions.is_empty() {
            actions.push(WarningAction::ScheduleEviction {
                target_slot_ids: planned_evictions.clone(),
                reclaim_bytes: planned_reclaim,
            });
        }
        if let Some(ref target_vol) = fallback_volume_id {
            actions.push(WarningAction::RedirectToFallbackVolume {
                from_volume_id: volume_id.to_string(),
                to_volume_id: target_vol.clone(),
            });
        }

        let summary_message = format!(
            "磁盘卷 {} 水位：{}（剩余 {} 字节 / 万分比 {}），策略：{}",
            snapshot.mount_label,
            next_level.display_name(),
            snapshot.free_bytes,
            free_ratio_bps,
            next_mode.display_name()
        );

        if next_mode == DegradationMode::PausedReadOnly {
            actions.push(WarningAction::PauseAutosave {
                reason: format!(
                    "磁盘卷 {} 剩余空间不足以安全写入最小工程元数据，已暂停自动保存",
                    snapshot.mount_label
                ),
            });
        }

        let escalated = match prev_state.last_notified_level {
            None => true,
            Some(last_lvl) => next_level.severity_rank() > last_lvl.severity_rank(),
        };
        let in_cooldown = match prev_state.last_notified_tick {
            None => false,
            Some(last_tick) => {
                now_tick.saturating_sub(last_tick) < self.policy.warning_cooldown_ticks
            }
        };

        let mut notification_suppressed_by_cooldown = false;
        let mut next_last_notified_tick = prev_state.last_notified_tick;
        let mut next_last_notified_level = prev_state.last_notified_level;
        if next_level.should_notify_user() {
            if escalated || !in_cooldown {
                actions.push(WarningAction::EmitToast {
                    level: next_level,
                    message: summary_message.clone(),
                });
                next_last_notified_tick = Some(now_tick);
                next_last_notified_level = Some(next_level);
            } else {
                notification_suppressed_by_cooldown = true;
            }
        } else {
            next_last_notified_tick = None;
            next_last_notified_level = None;
        }

        let consecutive_emergency_ticks = if next_level == DiskWatermarkLevel::Emergency {
            prev_state.consecutive_emergency_ticks.saturating_add(1)
        } else {
            0
        };

        self.states.insert(
            volume_id.to_string(),
            VolumeRuntimeState {
                current_level: next_level,
                current_mode: next_mode,
                last_notified_tick: next_last_notified_tick,
                last_notified_level: next_last_notified_level,
                consecutive_emergency_ticks,
                last_reclaimed_bytes: planned_reclaim,
            },
        );

        if prev_state.current_level != next_level || prev_state.current_mode != next_mode {
            self.audit_log.push(AuditRecord {
                tick: now_tick,
                volume_id: volume_id.to_string(),
                from_level: prev_state.current_level,
                to_level: next_level,
                from_mode: prev_state.current_mode,
                to_mode: next_mode,
                message: summary_message.clone(),
            });
        }

        Ok(EvaluationReport {
            volume_id: volume_id.to_string(),
            previous_level: prev_state.current_level,
            current_level: next_level,
            previous_mode: prev_state.current_mode,
            current_mode: next_mode,
            free_ratio_bps,
            free_bytes: snapshot.free_bytes,
            required_bytes,
            effective_interval_secs,
            deficit_bytes,
            actions,
            evicted_slot_ids: planned_evictions,
            fallback_volume_id,
            notification_suppressed_by_cooldown,
            summary_message,
        })
    }

    fn select_mode(
        &self,
        level: DiskWatermarkLevel,
        free_bytes: u64,
        meta_required_bytes: u64,
        has_evictable_slots: bool,
        has_fallback_volume: bool,
    ) -> DegradationMode {
        match level {
            DiskWatermarkLevel::Healthy => DegradationMode::Normal,
            DiskWatermarkLevel::Notice => DegradationMode::IntervalExtended,
            DiskWatermarkLevel::Warning => DegradationMode::SkipPeakCache,
            DiskWatermarkLevel::Critical => {
                if has_evictable_slots {
                    DegradationMode::EvictOlderAutosaves
                } else {
                    DegradationMode::CompressMetadataOnly
                }
            }
            DiskWatermarkLevel::Emergency => {
                if has_fallback_volume {
                    DegradationMode::CompressMetadataOnly
                } else if has_evictable_slots {
                    DegradationMode::EvictOlderAutosaves
                } else if free_bytes >= meta_required_bytes {
                    DegradationMode::CompressMetadataOnly
                } else {
                    DegradationMode::PausedReadOnly
                }
            }
        }
    }

    pub fn build_diagnostics_snapshot(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(String::from("volume_count"), self.volumes.len().to_string());
        map.insert(String::from("slot_count"), self.slots.len().to_string());
        map.insert(
            String::from("fallback_count"),
            self.fallback_volumes.len().to_string(),
        );
        map.insert(
            String::from("audit_count"),
            self.audit_log.len().to_string(),
        );
        for (id, state) in &self.states {
            map.insert(
                format!("volume.{}.level", id),
                state.current_level.display_name().to_string(),
            );
            map.insert(
                format!("volume.{}.mode", id),
                state.current_mode.display_name().to_string(),
            );
        }
        map
    }
}

#[cfg(test)]
mod tests;
