use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackupKind {
    AutoInterval,
    PreSave,
    PreMigration,
    ManualSnapshot,
    CrashRecovery,
    MilestonePinned,
}

impl BackupKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoInterval => "定时自动备份",
            Self::PreSave => "保存前备份",
            Self::PreMigration => "迁移前安全备份",
            Self::ManualSnapshot => "手动快照",
            Self::CrashRecovery => "崩溃恢复备份",
            Self::MilestonePinned => "里程碑固定备份",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::AutoInterval => 1,
            Self::PreSave => 2,
            Self::PreMigration => 3,
            Self::ManualSnapshot => 4,
            Self::CrashRecovery => 5,
            Self::MilestonePinned => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetentionTier {
    Hot,
    Warm,
    Cold,
    Pinned,
}

impl RetentionTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hot => "热层",
            Self::Warm => "温层",
            Self::Cold => "冷层",
            Self::Pinned => "固定层",
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::Cold => 1,
            Self::Warm => 2,
            Self::Hot => 3,
            Self::Pinned => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiskPressureLevel {
    Normal,
    Elevated,
    High,
    Critical,
    Emergency,
}

impl DiskPressureLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "偏高",
            Self::High => "高水位",
            Self::Critical => "危急水位",
            Self::Emergency => "紧急水位",
        }
    }

    pub fn requires_eviction(self) -> bool {
        matches!(self, Self::High | Self::Critical | Self::Emergency)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Elevated => 1,
            Self::High => 2,
            Self::Critical => 3,
            Self::Emergency => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionReason {
    CorruptOrInvalid,
    SupersededDuplicate,
    MaxAgeExceeded,
    TierQuotaExceeded,
    RingSlotOverflow,
    TotalQuotaExceeded,
    DiskWatermarkHigh,
    DiskWatermarkCritical,
    DiskWatermarkEmergency,
}

impl EvictionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CorruptOrInvalid => "备份损坏或缺失",
            Self::SupersededDuplicate => "重复内容已被新备份替代",
            Self::MaxAgeExceeded => "超过最大保留时长",
            Self::TierQuotaExceeded => "超过分层配额上限",
            Self::RingSlotOverflow => "超过轮转槽位容量上限",
            Self::TotalQuotaExceeded => "超过总字节配额上限",
            Self::DiskWatermarkHigh => "磁盘高水位触发清理",
            Self::DiskWatermarkCritical => "磁盘危急水位触发清理",
            Self::DiskWatermarkEmergency => "磁盘紧急水位触发清理",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::CorruptOrInvalid => 1,
            Self::SupersededDuplicate => 2,
            Self::MaxAgeExceeded => 3,
            Self::TierQuotaExceeded => 4,
            Self::RingSlotOverflow => 5,
            Self::TotalQuotaExceeded => 6,
            Self::DiskWatermarkHigh => 7,
            Self::DiskWatermarkCritical => 8,
            Self::DiskWatermarkEmergency => 9,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionFlag {
    Pinned,
    LockedByUser,
    ActiveRecoverySource,
    PreMigrationSafety,
    LatestHealthyGuard,
    MinimumKeepGuard,
}

impl ProtectionFlag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pinned => "已固定",
            Self::LockedByUser => "用户已锁定",
            Self::ActiveRecoverySource => "当前活跃恢复源",
            Self::PreMigrationSafety => "迁移前安全保护",
            Self::LatestHealthyGuard => "最新健康备份保护",
            Self::MinimumKeepGuard => "最小保留数量保护",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuotaEnforcementMode {
    Strict,
    WarnOnly,
    AdaptivePressure,
}

impl QuotaEnforcementMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Strict => "严格执行",
            Self::WarnOnly => "仅告警不清理",
            Self::AdaptivePressure => "按水位自适应清理",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Strict => 1,
            Self::WarnOnly => 2,
            Self::AdaptivePressure => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackupHealthStatus {
    Healthy,
    Degraded,
    Corrupted,
    MissingBlob,
}

impl BackupHealthStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::Corrupted => "已损坏",
            Self::MissingBlob => "数据块缺失",
        }
    }

    pub fn is_invalid(self) -> bool {
        matches!(self, Self::Corrupted | Self::MissingBlob)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Healthy => 1,
            Self::Degraded => 2,
            Self::Corrupted => 3,
            Self::MissingBlob => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupQuotaError {
    EmptyField(&'static str),
    InvalidConfig(String),
    InvalidDiskSnapshot(String),
    DuplicateEntryId(String),
    EntryNotFound(String),
    ProjectMismatch { expected: String, actual: String },
    NumericOverflow(&'static str),
    InvalidPlan(String),
}

impl BackupQuotaError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyField(field) => format!("字段“{field}”不能为空"),
            Self::InvalidConfig(detail) => format!("轮转配额配置无效：{detail}"),
            Self::InvalidDiskSnapshot(detail) => format!("磁盘水位快照无效：{detail}"),
            Self::DuplicateEntryId(id) => format!("备份条目编号重复：{id}"),
            Self::EntryNotFound(id) => format!("未找到指定备份条目：{id}"),
            Self::ProjectMismatch { expected, actual } => {
                format!("工程编号不匹配：期望“{expected}”，实际“{actual}”")
            }
            Self::NumericOverflow(context) => format!("数值计算溢出：{context}"),
            Self::InvalidPlan(detail) => format!("清理计划无效：{detail}"),
        }
    }
}

impl fmt::Display for BackupQuotaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for BackupQuotaError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatermarkThresholds {
    pub elevated_ppm: u32,
    pub high_ppm: u32,
    pub critical_ppm: u32,
    pub emergency_ppm: u32,
    pub target_after_clean_ppm: u32,
    pub min_free_bytes_reserve: u64,
}

impl WatermarkThresholds {
    pub fn validate(&self) -> Result<(), BackupQuotaError> {
        if self.emergency_ppm > 1_000_000 {
            return Err(BackupQuotaError::InvalidConfig(
                "紧急水位比例不能超过 1000000 ppm".to_string(),
            ));
        }
        if !(self.target_after_clean_ppm < self.high_ppm
            && self.elevated_ppm < self.high_ppm
            && self.high_ppm < self.critical_ppm
            && self.critical_ppm <= self.emergency_ppm)
        {
            return Err(BackupQuotaError::InvalidConfig(
                "水位阈值必须满足 target < high、elevated < high < critical <= emergency"
                    .to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierQuotaRule {
    pub max_count: usize,
    pub max_bytes: u64,
    pub max_age_secs: Option<u64>,
    pub allow_pressure_eviction: bool,
}

impl TierQuotaRule {
    pub fn validate(&self, tier: RetentionTier) -> Result<(), BackupQuotaError> {
        if self.max_count == 0 {
            return Err(BackupQuotaError::InvalidConfig(format!(
                "{}最大保留数量必须大于 0",
                tier.label_zh()
            )));
        }
        if self.max_bytes == 0 {
            return Err(BackupQuotaError::InvalidConfig(format!(
                "{}最大字节配额必须大于 0",
                tier.label_zh()
            )));
        }
        if matches!(self.max_age_secs, Some(0)) {
            return Err(BackupQuotaError::InvalidConfig(format!(
                "{}最大保留时长若已设置则必须大于 0",
                tier.label_zh()
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetentionRingConfig {
    pub config_id: String,
    pub ring_capacity: usize,
    pub max_total_bytes: u64,
    pub min_keep_count: usize,
    pub max_age_secs: u64,
    pub enforcement_mode: QuotaEnforcementMode,
    pub watermarks: WatermarkThresholds,
    pub tier_rules: BTreeMap<RetentionTier, TierQuotaRule>,
    pub kind_default_tier: BTreeMap<BackupKind, RetentionTier>,
    pub dedup_same_content_hash: bool,
    pub protect_latest_healthy: bool,
    pub protect_pre_migration: bool,
}

impl RetentionRingConfig {
    pub fn validate(&self) -> Result<(), BackupQuotaError> {
        if self.config_id.trim().is_empty() {
            return Err(BackupQuotaError::EmptyField("config_id"));
        }
        if self.ring_capacity == 0 {
            return Err(BackupQuotaError::InvalidConfig(
                "轮转槽位容量必须大于 0".to_string(),
            ));
        }
        if self.max_total_bytes == 0 {
            return Err(BackupQuotaError::InvalidConfig(
                "总字节配额必须大于 0".to_string(),
            ));
        }
        if self.min_keep_count > self.ring_capacity {
            return Err(BackupQuotaError::InvalidConfig(
                "最小保留数量不能大于轮转槽位容量".to_string(),
            ));
        }
        if self.max_age_secs == 0 {
            return Err(BackupQuotaError::InvalidConfig(
                "全局最大保留时长必须大于 0".to_string(),
            ));
        }
        self.watermarks.validate()?;
        for (tier, rule) in &self.tier_rules {
            rule.validate(*tier)?;
        }
        Ok(())
    }

    pub fn default_tier_for_kind(&self, kind: BackupKind) -> RetentionTier {
        match self.kind_default_tier.get(&kind) {
            Some(tier) => *tier,
            None => match kind {
                BackupKind::MilestonePinned => RetentionTier::Pinned,
                BackupKind::PreMigration | BackupKind::CrashRecovery => RetentionTier::Hot,
                BackupKind::ManualSnapshot | BackupKind::PreSave => RetentionTier::Warm,
                BackupKind::AutoInterval => RetentionTier::Cold,
            },
        }
    }
}

fn default_kind_tier_map() -> BTreeMap<BackupKind, RetentionTier> {
    let mut map = BTreeMap::new();
    map.insert(BackupKind::AutoInterval, RetentionTier::Cold);
    map.insert(BackupKind::PreSave, RetentionTier::Warm);
    map.insert(BackupKind::ManualSnapshot, RetentionTier::Warm);
    map.insert(BackupKind::CrashRecovery, RetentionTier::Hot);
    map.insert(BackupKind::PreMigration, RetentionTier::Hot);
    map.insert(BackupKind::MilestonePinned, RetentionTier::Pinned);
    map
}

pub fn studio_default_config() -> RetentionRingConfig {
    let mut tier_rules = BTreeMap::new();
    tier_rules.insert(
        RetentionTier::Hot,
        TierQuotaRule {
            max_count: 16,
            max_bytes: 4 * 1024 * 1024 * 1024,
            max_age_secs: Some(7 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Warm,
        TierQuotaRule {
            max_count: 24,
            max_bytes: 6 * 1024 * 1024 * 1024,
            max_age_secs: Some(30 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Cold,
        TierQuotaRule {
            max_count: 32,
            max_bytes: 4 * 1024 * 1024 * 1024,
            max_age_secs: Some(14 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Pinned,
        TierQuotaRule {
            max_count: 16,
            max_bytes: 8 * 1024 * 1024 * 1024,
            max_age_secs: None,
            allow_pressure_eviction: false,
        },
    );
    RetentionRingConfig {
        config_id: "studio-default".to_string(),
        ring_capacity: 64,
        max_total_bytes: 16 * 1024 * 1024 * 1024,
        min_keep_count: 3,
        max_age_secs: 90 * 86_400,
        enforcement_mode: QuotaEnforcementMode::AdaptivePressure,
        watermarks: WatermarkThresholds {
            elevated_ppm: 700_000,
            high_ppm: 800_000,
            critical_ppm: 900_000,
            emergency_ppm: 950_000,
            target_after_clean_ppm: 720_000,
            min_free_bytes_reserve: 4 * 1024 * 1024 * 1024,
        },
        tier_rules,
        kind_default_tier: default_kind_tier_map(),
        dedup_same_content_hash: true,
        protect_latest_healthy: true,
        protect_pre_migration: true,
    }
}

pub fn compact_laptop_config() -> RetentionRingConfig {
    let mut tier_rules = BTreeMap::new();
    tier_rules.insert(
        RetentionTier::Hot,
        TierQuotaRule {
            max_count: 8,
            max_bytes: 1024 * 1024 * 1024,
            max_age_secs: Some(3 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Warm,
        TierQuotaRule {
            max_count: 8,
            max_bytes: 1536 * 1024 * 1024,
            max_age_secs: Some(7 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Cold,
        TierQuotaRule {
            max_count: 10,
            max_bytes: 1024 * 1024 * 1024,
            max_age_secs: Some(2 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Pinned,
        TierQuotaRule {
            max_count: 6,
            max_bytes: 2 * 1024 * 1024 * 1024,
            max_age_secs: None,
            allow_pressure_eviction: false,
        },
    );
    RetentionRingConfig {
        config_id: "compact-laptop".to_string(),
        ring_capacity: 24,
        max_total_bytes: 4 * 1024 * 1024 * 1024,
        min_keep_count: 2,
        max_age_secs: 30 * 86_400,
        enforcement_mode: QuotaEnforcementMode::Strict,
        watermarks: WatermarkThresholds {
            elevated_ppm: 650_000,
            high_ppm: 750_000,
            critical_ppm: 850_000,
            emergency_ppm: 920_000,
            target_after_clean_ppm: 680_000,
            min_free_bytes_reserve: 2 * 1024 * 1024 * 1024,
        },
        tier_rules,
        kind_default_tier: default_kind_tier_map(),
        dedup_same_content_hash: true,
        protect_latest_healthy: true,
        protect_pre_migration: true,
    }
}

pub fn archival_production_config() -> RetentionRingConfig {
    let mut tier_rules = BTreeMap::new();
    tier_rules.insert(
        RetentionTier::Hot,
        TierQuotaRule {
            max_count: 48,
            max_bytes: 16 * 1024 * 1024 * 1024,
            max_age_secs: Some(30 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Warm,
        TierQuotaRule {
            max_count: 96,
            max_bytes: 32 * 1024 * 1024 * 1024,
            max_age_secs: Some(120 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Cold,
        TierQuotaRule {
            max_count: 128,
            max_bytes: 32 * 1024 * 1024 * 1024,
            max_age_secs: Some(60 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Pinned,
        TierQuotaRule {
            max_count: 64,
            max_bytes: 64 * 1024 * 1024 * 1024,
            max_age_secs: None,
            allow_pressure_eviction: false,
        },
    );
    RetentionRingConfig {
        config_id: "archival-production".to_string(),
        ring_capacity: 256,
        max_total_bytes: 128 * 1024 * 1024 * 1024,
        min_keep_count: 8,
        max_age_secs: 365 * 86_400,
        enforcement_mode: QuotaEnforcementMode::WarnOnly,
        watermarks: WatermarkThresholds {
            elevated_ppm: 750_000,
            high_ppm: 850_000,
            critical_ppm: 920_000,
            emergency_ppm: 960_000,
            target_after_clean_ppm: 780_000,
            min_free_bytes_reserve: 16 * 1024 * 1024 * 1024,
        },
        tier_rules,
        kind_default_tier: default_kind_tier_map(),
        dedup_same_content_hash: false,
        protect_latest_healthy: true,
        protect_pre_migration: true,
    }
}

pub fn strict_low_disk_config() -> RetentionRingConfig {
    let mut tier_rules = BTreeMap::new();
    tier_rules.insert(
        RetentionTier::Hot,
        TierQuotaRule {
            max_count: 4,
            max_bytes: 256 * 1024 * 1024,
            max_age_secs: Some(86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Warm,
        TierQuotaRule {
            max_count: 4,
            max_bytes: 256 * 1024 * 1024,
            max_age_secs: Some(2 * 86_400),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Cold,
        TierQuotaRule {
            max_count: 4,
            max_bytes: 128 * 1024 * 1024,
            max_age_secs: Some(43_200),
            allow_pressure_eviction: true,
        },
    );
    tier_rules.insert(
        RetentionTier::Pinned,
        TierQuotaRule {
            max_count: 2,
            max_bytes: 512 * 1024 * 1024,
            max_age_secs: None,
            allow_pressure_eviction: false,
        },
    );
    RetentionRingConfig {
        config_id: "strict-low-disk".to_string(),
        ring_capacity: 10,
        max_total_bytes: 768 * 1024 * 1024,
        min_keep_count: 1,
        max_age_secs: 7 * 86_400,
        enforcement_mode: QuotaEnforcementMode::Strict,
        watermarks: WatermarkThresholds {
            elevated_ppm: 600_000,
            high_ppm: 700_000,
            critical_ppm: 800_000,
            emergency_ppm: 880_000,
            target_after_clean_ppm: 620_000,
            min_free_bytes_reserve: 512 * 1024 * 1024,
        },
        tier_rules,
        kind_default_tier: default_kind_tier_map(),
        dedup_same_content_hash: true,
        protect_latest_healthy: true,
        protect_pre_migration: true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskSpaceSnapshot {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub backup_dir_bytes: u64,
}

impl DiskSpaceSnapshot {
    pub fn validate(&self) -> Result<(), BackupQuotaError> {
        if self.total_bytes == 0 {
            return Err(BackupQuotaError::InvalidDiskSnapshot(
                "磁盘总容量必须大于 0".to_string(),
            ));
        }
        if self.available_bytes > self.total_bytes {
            return Err(BackupQuotaError::InvalidDiskSnapshot(
                "可用空间不能大于磁盘总容量".to_string(),
            ));
        }
        if self.backup_dir_bytes > self.total_bytes {
            return Err(BackupQuotaError::InvalidDiskSnapshot(
                "备份目录占用不能大于磁盘总容量".to_string(),
            ));
        }
        Ok(())
    }

    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn used_ppm(&self) -> Result<u32, BackupQuotaError> {
        self.validate()?;
        let used = u128::from(self.used_bytes());
        let total = u128::from(self.total_bytes);
        let ppm = used
            .saturating_mul(1_000_000)
            .checked_div(total)
            .ok_or(BackupQuotaError::NumericOverflow("计算磁盘使用比例"))?;
        Ok(ppm as u32)
    }

    pub fn classify_pressure(
        &self,
        thresholds: &WatermarkThresholds,
    ) -> Result<DiskPressureLevel, BackupQuotaError> {
        thresholds.validate()?;
        let ppm = self.used_ppm()?;
        let below_reserve = self.available_bytes < thresholds.min_free_bytes_reserve;
        if ppm >= thresholds.emergency_ppm {
            Ok(DiskPressureLevel::Emergency)
        } else if ppm >= thresholds.critical_ppm {
            Ok(DiskPressureLevel::Critical)
        } else if ppm >= thresholds.high_ppm || below_reserve {
            Ok(DiskPressureLevel::High)
        } else if ppm >= thresholds.elevated_ppm {
            Ok(DiskPressureLevel::Elevated)
        } else {
            Ok(DiskPressureLevel::Normal)
        }
    }

    pub fn bytes_needed_for_target(
        &self,
        thresholds: &WatermarkThresholds,
    ) -> Result<u64, BackupQuotaError> {
        self.validate()?;
        thresholds.validate()?;
        let target_used = u128::from(self.total_bytes)
            .saturating_mul(u128::from(thresholds.target_after_clean_ppm))
            / 1_000_000;
        let current_used = u128::from(self.used_bytes());
        let need_for_ratio = current_used.saturating_sub(target_used) as u64;
        let need_for_reserve = thresholds
            .min_free_bytes_reserve
            .saturating_sub(self.available_bytes);
        Ok(need_for_ratio.max(need_for_reserve))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupEntry {
    pub id: String,
    pub project_id: String,
    pub sequence: u64,
    pub created_at_epoch_secs: u64,
    pub size_bytes: u64,
    pub kind: BackupKind,
    pub tier: RetentionTier,
    pub health: BackupHealthStatus,
    pub content_hash: Option<String>,
    pub pinned: bool,
    pub locked: bool,
    pub is_active_recovery_source: bool,
    pub tags: BTreeSet<String>,
}

impl BackupEntry {
    pub fn validate(&self) -> Result<(), BackupQuotaError> {
        if self.id.trim().is_empty() {
            return Err(BackupQuotaError::EmptyField("id"));
        }
        if self.project_id.trim().is_empty() {
            return Err(BackupQuotaError::EmptyField("project_id"));
        }
        if let Some(hash) = &self.content_hash
            && hash.trim().is_empty()
        {
            return Err(BackupQuotaError::EmptyField("content_hash"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionCandidate {
    pub id: String,
    pub reason: EvictionReason,
    pub tier: RetentionTier,
    pub kind: BackupKind,
    pub size_bytes: u64,
    pub age_secs: u64,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionPlan {
    pub project_id: String,
    pub pressure_level: DiskPressureLevel,
    pub enforcement_mode: QuotaEnforcementMode,
    pub keep_ids: Vec<String>,
    pub evict_items: Vec<EvictionCandidate>,
    pub protected_map: BTreeMap<String, Vec<ProtectionFlag>>,
    pub reclaim_bytes: u64,
    pub projected_remaining_bytes: u64,
    pub projected_available_bytes: u64,
    pub projected_pressure: DiskPressureLevel,
    pub shortfall_bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierSummary {
    pub count: usize,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingSummary {
    pub project_id: String,
    pub total_entries: usize,
    pub total_bytes: u64,
    pub healthy_count: usize,
    pub degraded_count: usize,
    pub invalid_count: usize,
    pub pinned_count: usize,
    pub locked_count: usize,
    pub by_tier: BTreeMap<RetentionTier, TierSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetentionAuditReport {
    pub project_id: String,
    pub config_id: String,
    pub pressure_level: DiskPressureLevel,
    pub used_ppm: u32,
    pub ring_capacity: usize,
    pub total_entries: usize,
    pub max_total_bytes: u64,
    pub total_bytes: u64,
    pub planned_evict_count: usize,
    pub planned_reclaim_bytes: u64,
    pub shortfall_bytes: u64,
    pub over_capacity: bool,
    pub over_byte_quota: bool,
    pub fingerprint_u64: u64,
    pub warnings: Vec<String>,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update(hash, &(text.len() as u64).to_le_bytes());
    fnv1a_update(hash, text.as_bytes());
}

#[derive(Clone, Debug)]
pub struct BackupRetentionRing {
    project_id: String,
    config: RetentionRingConfig,
    entries: BTreeMap<String, BackupEntry>,
}

impl BackupRetentionRing {
    pub fn new(project_id: String, config: RetentionRingConfig) -> Result<Self, BackupQuotaError> {
        if project_id.trim().is_empty() {
            return Err(BackupQuotaError::EmptyField("project_id"));
        }
        config.validate()?;
        Ok(Self {
            project_id,
            config,
            entries: BTreeMap::new(),
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn config(&self) -> &RetentionRingConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: RetentionRingConfig) -> Result<(), BackupQuotaError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&BackupEntry> {
        self.entries.get(id)
    }

    pub fn register(&mut self, entry: BackupEntry) -> Result<(), BackupQuotaError> {
        entry.validate()?;
        if entry.project_id != self.project_id {
            return Err(BackupQuotaError::ProjectMismatch {
                expected: self.project_id.clone(),
                actual: entry.project_id,
            });
        }
        if self.entries.contains_key(&entry.id) {
            return Err(BackupQuotaError::DuplicateEntryId(entry.id));
        }
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<BackupEntry, BackupQuotaError> {
        self.entries
            .remove(id)
            .ok_or_else(|| BackupQuotaError::EntryNotFound(id.to_string()))
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool) -> Result<(), BackupQuotaError> {
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| BackupQuotaError::EntryNotFound(id.to_string()))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn set_locked(&mut self, id: &str, locked: bool) -> Result<(), BackupQuotaError> {
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| BackupQuotaError::EntryNotFound(id.to_string()))?;
        entry.locked = locked;
        Ok(())
    }

    pub fn set_health(
        &mut self,
        id: &str,
        health: BackupHealthStatus,
    ) -> Result<(), BackupQuotaError> {
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| BackupQuotaError::EntryNotFound(id.to_string()))?;
        entry.health = health;
        Ok(())
    }

    pub fn set_active_recovery_source(
        &mut self,
        id: &str,
        active: bool,
    ) -> Result<(), BackupQuotaError> {
        let entry = self
            .entries
            .get_mut(id)
            .ok_or_else(|| BackupQuotaError::EntryNotFound(id.to_string()))?;
        entry.is_active_recovery_source = active;
        Ok(())
    }

    pub fn classify_pressure(
        &self,
        disk: &DiskSpaceSnapshot,
    ) -> Result<DiskPressureLevel, BackupQuotaError> {
        disk.classify_pressure(&self.config.watermarks)
    }

    pub fn summary(&self) -> RingSummary {
        let mut total_bytes = 0u64;
        let mut healthy_count = 0usize;
        let mut degraded_count = 0usize;
        let mut invalid_count = 0usize;
        let mut pinned_count = 0usize;
        let mut locked_count = 0usize;
        let mut by_tier: BTreeMap<RetentionTier, TierSummary> = BTreeMap::new();

        for entry in self.entries.values() {
            total_bytes = total_bytes.saturating_add(entry.size_bytes);
            match entry.health {
                BackupHealthStatus::Healthy => healthy_count = healthy_count.saturating_add(1),
                BackupHealthStatus::Degraded => degraded_count = degraded_count.saturating_add(1),
                BackupHealthStatus::Corrupted | BackupHealthStatus::MissingBlob => {
                    invalid_count = invalid_count.saturating_add(1);
                }
            }
            if entry.pinned || entry.tier == RetentionTier::Pinned {
                pinned_count = pinned_count.saturating_add(1);
            }
            if entry.locked {
                locked_count = locked_count.saturating_add(1);
            }
            let slot = by_tier
                .entry(entry.tier)
                .or_insert(TierSummary { count: 0, bytes: 0 });
            slot.count = slot.count.saturating_add(1);
            slot.bytes = slot.bytes.saturating_add(entry.size_bytes);
        }

        RingSummary {
            project_id: self.project_id.clone(),
            total_entries: self.entries.len(),
            total_bytes,
            healthy_count,
            degraded_count,
            invalid_count,
            pinned_count,
            locked_count,
            by_tier,
        }
    }

    fn sorted_newest_first(&self) -> Vec<&BackupEntry> {
        let mut list: Vec<&BackupEntry> = self.entries.values().collect();
        list.sort_by(|a, b| {
            b.created_at_epoch_secs
                .cmp(&a.created_at_epoch_secs)
                .then_with(|| b.sequence.cmp(&a.sequence))
                .then_with(|| b.id.cmp(&a.id))
        });
        list
    }

    fn sorted_oldest_eviction_order(&self) -> Vec<&BackupEntry> {
        let mut list: Vec<&BackupEntry> = self.entries.values().collect();
        list.sort_by(|a, b| {
            a.tier
                .priority_rank()
                .cmp(&b.tier.priority_rank())
                .then_with(|| a.created_at_epoch_secs.cmp(&b.created_at_epoch_secs))
                .then_with(|| a.sequence.cmp(&b.sequence))
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    fn build_protection_map(&self) -> BTreeMap<String, Vec<ProtectionFlag>> {
        let mut protected: BTreeMap<String, Vec<ProtectionFlag>> = BTreeMap::new();
        for entry in self.entries.values() {
            let mut flags = Vec::new();
            if entry.pinned || entry.tier == RetentionTier::Pinned {
                flags.push(ProtectionFlag::Pinned);
            }
            if entry.locked {
                flags.push(ProtectionFlag::LockedByUser);
            }
            if entry.is_active_recovery_source {
                flags.push(ProtectionFlag::ActiveRecoverySource);
            }
            if self.config.protect_pre_migration && entry.kind == BackupKind::PreMigration {
                flags.push(ProtectionFlag::PreMigrationSafety);
            }
            if !flags.is_empty() {
                protected.insert(entry.id.clone(), flags);
            }
        }

        let newest = self.sorted_newest_first();
        if self.config.protect_latest_healthy {
            for entry in &newest {
                if entry.health == BackupHealthStatus::Healthy {
                    protected
                        .entry(entry.id.clone())
                        .or_default()
                        .push(ProtectionFlag::LatestHealthyGuard);
                    break;
                }
            }
        }

        let mut kept_valid = 0usize;
        for entry in &newest {
            if kept_valid >= self.config.min_keep_count {
                break;
            }
            if !entry.health.is_invalid() {
                protected
                    .entry(entry.id.clone())
                    .or_default()
                    .push(ProtectionFlag::MinimumKeepGuard);
                kept_valid = kept_valid.saturating_add(1);
            }
        }
        protected
    }

    fn mark_evict(
        evicted: &mut BTreeMap<String, EvictionReason>,
        entry: &BackupEntry,
        reason: EvictionReason,
    ) {
        evicted.entry(entry.id.clone()).or_insert(reason);
    }

    pub fn plan_eviction(
        &self,
        now_epoch_secs: u64,
        disk: &DiskSpaceSnapshot,
    ) -> Result<EvictionPlan, BackupQuotaError> {
        let pressure_level = self.classify_pressure(disk)?;
        let protected_map = self.build_protection_map();
        let mut evicted: BTreeMap<String, EvictionReason> = BTreeMap::new();
        let mut warnings = Vec::new();

        let is_hard_protected = |id: &str| -> bool {
            match protected_map.get(id) {
                Some(flags) => flags.iter().any(|flag| {
                    matches!(
                        flag,
                        ProtectionFlag::LockedByUser | ProtectionFlag::ActiveRecoverySource
                    )
                }),
                None => false,
            }
        };

        let is_protected = |id: &str| -> bool { protected_map.contains_key(id) };

        for entry in self.entries.values() {
            if entry.health.is_invalid() && !is_hard_protected(&entry.id) {
                Self::mark_evict(&mut evicted, entry, EvictionReason::CorruptOrInvalid);
            }
        }

        if self.config.dedup_same_content_hash {
            let mut seen_hashes: BTreeMap<String, &BackupEntry> = BTreeMap::new();
            let mut ordered: Vec<&BackupEntry> = self.entries.values().collect();
            ordered.sort_by(|a, b| {
                b.tier
                    .priority_rank()
                    .cmp(&a.tier.priority_rank())
                    .then_with(|| b.created_at_epoch_secs.cmp(&a.created_at_epoch_secs))
                    .then_with(|| b.sequence.cmp(&a.sequence))
                    .then_with(|| b.id.cmp(&a.id))
            });
            for entry in ordered {
                if evicted.contains_key(&entry.id) || entry.health.is_invalid() {
                    continue;
                }
                if let Some(hash) = &entry.content_hash {
                    if seen_hashes.contains_key(hash) {
                        if !is_protected(&entry.id) {
                            Self::mark_evict(
                                &mut evicted,
                                entry,
                                EvictionReason::SupersededDuplicate,
                            );
                        }
                    } else {
                        seen_hashes.insert(hash.clone(), entry);
                    }
                }
            }
        }

        let enforce_non_emergency = self.config.enforcement_mode != QuotaEnforcementMode::WarnOnly;

        if enforce_non_emergency {
            for entry in self.entries.values() {
                if evicted.contains_key(&entry.id) || is_protected(&entry.id) {
                    continue;
                }
                let age = now_epoch_secs.saturating_sub(entry.created_at_epoch_secs);
                let tier_max_age = self
                    .config
                    .tier_rules
                    .get(&entry.tier)
                    .and_then(|rule| rule.max_age_secs);
                let effective_max_age = match tier_max_age {
                    Some(limit) => limit.min(self.config.max_age_secs),
                    None => self.config.max_age_secs,
                };
                if age > effective_max_age {
                    Self::mark_evict(&mut evicted, entry, EvictionReason::MaxAgeExceeded);
                }
            }

            let tiers = [
                RetentionTier::Cold,
                RetentionTier::Warm,
                RetentionTier::Hot,
                RetentionTier::Pinned,
            ];
            for tier in tiers {
                let rule = match self.config.tier_rules.get(&tier) {
                    Some(r) => r,
                    None => continue,
                };
                let mut tier_entries: Vec<&BackupEntry> = self
                    .entries
                    .values()
                    .filter(|e| e.tier == tier && !evicted.contains_key(&e.id))
                    .collect();
                tier_entries.sort_by(|a, b| {
                    a.created_at_epoch_secs
                        .cmp(&b.created_at_epoch_secs)
                        .then_with(|| a.sequence.cmp(&b.sequence))
                        .then_with(|| a.id.cmp(&b.id))
                });
                let mut count = tier_entries.len();
                let mut bytes: u64 = tier_entries
                    .iter()
                    .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));
                for entry in tier_entries {
                    if count <= rule.max_count && bytes <= rule.max_bytes {
                        break;
                    }
                    if is_protected(&entry.id) {
                        continue;
                    }
                    Self::mark_evict(&mut evicted, entry, EvictionReason::TierQuotaExceeded);
                    count = count.saturating_sub(1);
                    bytes = bytes.saturating_sub(entry.size_bytes);
                }
            }

            let evict_order = self.sorted_oldest_eviction_order();
            let mut active_count = self
                .entries
                .values()
                .filter(|e| !evicted.contains_key(&e.id))
                .count();
            for entry in &evict_order {
                if active_count <= self.config.ring_capacity {
                    break;
                }
                if evicted.contains_key(&entry.id) || is_protected(&entry.id) {
                    continue;
                }
                Self::mark_evict(&mut evicted, entry, EvictionReason::RingSlotOverflow);
                active_count = active_count.saturating_sub(1);
            }

            let mut active_bytes: u64 = self
                .entries
                .values()
                .filter(|e| !evicted.contains_key(&e.id))
                .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));
            for entry in &evict_order {
                if active_bytes <= self.config.max_total_bytes {
                    break;
                }
                if evicted.contains_key(&entry.id) || is_protected(&entry.id) {
                    continue;
                }
                Self::mark_evict(&mut evicted, entry, EvictionReason::TotalQuotaExceeded);
                active_bytes = active_bytes.saturating_sub(entry.size_bytes);
            }

            if pressure_level.requires_eviction() {
                let reason = match pressure_level {
                    DiskPressureLevel::Emergency => EvictionReason::DiskWatermarkEmergency,
                    DiskPressureLevel::Critical => EvictionReason::DiskWatermarkCritical,
                    _ => EvictionReason::DiskWatermarkHigh,
                };
                let needed_bytes = disk.bytes_needed_for_target(&self.config.watermarks)?;
                let mut reclaimed_so_far: u64 = self
                    .entries
                    .values()
                    .filter(|e| evicted.contains_key(&e.id))
                    .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));

                for entry in &evict_order {
                    if reclaimed_so_far >= needed_bytes {
                        break;
                    }
                    if evicted.contains_key(&entry.id) {
                        continue;
                    }
                    let tier_allows = self
                        .config
                        .tier_rules
                        .get(&entry.tier)
                        .map(|r| r.allow_pressure_eviction)
                        .unwrap_or(true);
                    if !tier_allows && pressure_level != DiskPressureLevel::Emergency {
                        continue;
                    }
                    if is_hard_protected(&entry.id) {
                        continue;
                    }
                    if is_protected(&entry.id) && pressure_level != DiskPressureLevel::Emergency {
                        continue;
                    }
                    if let Some(flags) = protected_map.get(&entry.id)
                        && flags.iter().any(|f| {
                            matches!(
                                f,
                                ProtectionFlag::Pinned
                                    | ProtectionFlag::LatestHealthyGuard
                                    | ProtectionFlag::MinimumKeepGuard
                            )
                        })
                    {
                        continue;
                    }
                    Self::mark_evict(&mut evicted, entry, reason);
                    reclaimed_so_far = reclaimed_so_far.saturating_add(entry.size_bytes);
                }
            }
        } else {
            if self.entries.len() > self.config.ring_capacity {
                warnings.push("仅告警模式：当前备份数量已超过轮转槽位容量上限".to_string());
            }
            let total_now = self
                .entries
                .values()
                .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));
            if total_now > self.config.max_total_bytes {
                warnings.push("仅告警模式：当前备份总大小已超过字节配额上限".to_string());
            }
            if pressure_level.requires_eviction() {
                warnings.push(format!(
                    "仅告警模式：当前磁盘处于{}，未执行自动清理",
                    pressure_level.label_zh()
                ));
            }
        }

        let mut keep_ids = Vec::new();
        let mut evict_items = Vec::new();
        let mut reclaim_bytes = 0u64;
        let mut projected_remaining_bytes = 0u64;

        for entry in self.entries.values() {
            if let Some(reason) = evicted.get(&entry.id) {
                reclaim_bytes = reclaim_bytes.saturating_add(entry.size_bytes);
                evict_items.push(EvictionCandidate {
                    id: entry.id.clone(),
                    reason: *reason,
                    tier: entry.tier,
                    kind: entry.kind,
                    size_bytes: entry.size_bytes,
                    age_secs: now_epoch_secs.saturating_sub(entry.created_at_epoch_secs),
                    sequence: entry.sequence,
                });
            } else {
                projected_remaining_bytes =
                    projected_remaining_bytes.saturating_add(entry.size_bytes);
                keep_ids.push(entry.id.clone());
            }
        }

        evict_items.sort_by(|a, b| {
            a.reason
                .code()
                .cmp(&b.reason.code())
                .then_with(|| a.sequence.cmp(&b.sequence))
                .then_with(|| a.id.cmp(&b.id))
        });

        let projected_available_bytes = disk
            .available_bytes
            .saturating_add(reclaim_bytes)
            .min(disk.total_bytes);
        let projected_disk = DiskSpaceSnapshot {
            total_bytes: disk.total_bytes,
            available_bytes: projected_available_bytes,
            backup_dir_bytes: projected_remaining_bytes,
        };
        let projected_pressure = projected_disk.classify_pressure(&self.config.watermarks)?;

        let shortfall_bytes = if pressure_level.requires_eviction() {
            let target_need = disk.bytes_needed_for_target(&self.config.watermarks)?;
            target_need.saturating_sub(reclaim_bytes)
        } else {
            0
        };

        if keep_ids.len() > self.config.ring_capacity {
            warnings.push("受保护条目过多，清理后数量仍高于轮转槽位上限".to_string());
        }
        if projected_remaining_bytes > self.config.max_total_bytes {
            warnings.push("受保护条目过多，清理后占用仍高于总字节配额上限".to_string());
        }
        if shortfall_bytes > 0 {
            warnings.push(format!(
                "磁盘水位清理仍缺口 {} 字节，请手动释放空间或解除部分保护",
                shortfall_bytes
            ));
        }

        Ok(EvictionPlan {
            project_id: self.project_id.clone(),
            pressure_level,
            enforcement_mode: self.config.enforcement_mode,
            keep_ids,
            evict_items,
            protected_map,
            reclaim_bytes,
            projected_remaining_bytes,
            projected_available_bytes,
            projected_pressure,
            shortfall_bytes,
            warnings,
        })
    }

    pub fn apply_eviction_plan(&mut self, plan: &EvictionPlan) -> Result<usize, BackupQuotaError> {
        if plan.project_id != self.project_id {
            return Err(BackupQuotaError::ProjectMismatch {
                expected: self.project_id.clone(),
                actual: plan.project_id.clone(),
            });
        }
        let mut removed = 0usize;
        for candidate in &plan.evict_items {
            if let Some(entry) = self.entries.get(&candidate.id)
                && (entry.locked || entry.is_active_recovery_source)
            {
                return Err(BackupQuotaError::InvalidPlan(format!(
                    "条目“{}”处于锁定或活跃恢复状态，禁止删除",
                    candidate.id
                )));
            }
        }
        for candidate in &plan.evict_items {
            if self.entries.remove(&candidate.id).is_some() {
                removed = removed.saturating_add(1);
            }
        }
        Ok(removed)
    }

    pub fn fingerprint_u64(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        fnv1a_update_str(&mut hash, &self.project_id);
        fnv1a_update_str(&mut hash, &self.config.config_id);
        fnv1a_update(&mut hash, &(self.config.ring_capacity as u64).to_le_bytes());
        fnv1a_update(&mut hash, &self.config.max_total_bytes.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &(self.config.min_keep_count as u64).to_le_bytes(),
        );
        fnv1a_update(&mut hash, &self.config.max_age_secs.to_le_bytes());
        fnv1a_update(&mut hash, &[self.config.enforcement_mode.code()]);
        fnv1a_update(&mut hash, &self.config.watermarks.high_ppm.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &self.config.watermarks.critical_ppm.to_le_bytes(),
        );
        fnv1a_update(
            &mut hash,
            &self.config.watermarks.emergency_ppm.to_le_bytes(),
        );
        fnv1a_update(&mut hash, &(self.entries.len() as u64).to_le_bytes());

        for entry in self.entries.values() {
            fnv1a_update_str(&mut hash, &entry.id);
            fnv1a_update(&mut hash, &entry.sequence.to_le_bytes());
            fnv1a_update(&mut hash, &entry.created_at_epoch_secs.to_le_bytes());
            fnv1a_update(&mut hash, &entry.size_bytes.to_le_bytes());
            fnv1a_update(
                &mut hash,
                &[
                    entry.kind.code(),
                    entry.tier.priority_rank(),
                    entry.health.code(),
                    u8::from(entry.pinned),
                    u8::from(entry.locked),
                    u8::from(entry.is_active_recovery_source),
                ],
            );
            if let Some(content_hash) = &entry.content_hash {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update_str(&mut hash, content_hash);
            } else {
                fnv1a_update(&mut hash, &[0]);
            }
            for tag in &entry.tags {
                fnv1a_update_str(&mut hash, tag);
            }
        }
        hash
    }

    pub fn verify_fingerprint(&self, expected: u64) -> bool {
        self.fingerprint_u64() == expected
    }

    pub fn audit(
        &self,
        now_epoch_secs: u64,
        disk: &DiskSpaceSnapshot,
    ) -> Result<RetentionAuditReport, BackupQuotaError> {
        let used_ppm = disk.used_ppm()?;
        let plan = self.plan_eviction(now_epoch_secs, disk)?;
        let summary = self.summary();
        Ok(RetentionAuditReport {
            project_id: self.project_id.clone(),
            config_id: self.config.config_id.clone(),
            pressure_level: plan.pressure_level,
            used_ppm,
            ring_capacity: self.config.ring_capacity,
            total_entries: summary.total_entries,
            max_total_bytes: self.config.max_total_bytes,
            total_bytes: summary.total_bytes,
            planned_evict_count: plan.evict_items.len(),
            planned_reclaim_bytes: plan.reclaim_bytes,
            shortfall_bytes: plan.shortfall_bytes,
            over_capacity: summary.total_entries > self.config.ring_capacity,
            over_byte_quota: summary.total_bytes > self.config.max_total_bytes,
            fingerprint_u64: self.fingerprint_u64(),
            warnings: plan.warnings,
        })
    }
}

#[cfg(test)]
mod tests;
