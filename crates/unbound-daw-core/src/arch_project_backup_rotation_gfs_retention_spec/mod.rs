use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn schema_version() -> u32 {
    1
}

fn fnv_offset_basis() -> u64 {
    0xcbf29ce484222325
}

fn fnv_prime() -> u64 {
    0x100000001b3
}

fn fnv_update_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(fnv_prime())
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = fnv_update_byte(hash, *byte);
    }
    hash
}

fn fnv_update_str(hash: u64, value: &str) -> u64 {
    let h = fnv_update_u64(hash, value.len() as u64);
    fnv_update_bytes(h, value.as_bytes())
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_u32(hash: u64, value: u32) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_u8(hash: u64, value: u8) -> u64 {
    fnv_update_byte(hash, value)
}

fn fnv_update_bool(hash: u64, value: bool) -> u64 {
    fnv_update_byte(hash, u8::from(value))
}

pub fn compute_content_hash(bytes: &[u8]) -> u64 {
    fnv_update_bytes(fnv_offset_basis(), bytes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GfsRetentionError {
    EmptyProjectId,
    EmptyBackupId,
    DuplicateBackupId(String),
    BackupNotFound(String),
    ProjectMismatch { expected: String, actual: String },
    ProtectedBackupRemoval(String),
    InvalidPolicy(String),
    InvalidTimestamp(u64),
    InvalidWeekStartDay(u8),
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    EmptyTag,
    InvalidPlanProject { expected: String, actual: String },
}

impl GfsRetentionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyProjectId => String::from("工程标识符不能为空"),
            Self::EmptyBackupId => String::from("备份标识符不能为空"),
            Self::DuplicateBackupId(id) => format!("备份标识符重复：{}", id),
            Self::BackupNotFound(id) => format!("未找到指定备份记录：{}", id),
            Self::ProjectMismatch { expected, actual } => {
                format!("工程标识符不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::ProtectedBackupRemoval(id) => {
                format!("备份处于保护或置顶状态，禁止直接移除：{}", id)
            }
            Self::InvalidPolicy(reason) => format!("GFS 轮转保留策略无效：{}", reason),
            Self::InvalidTimestamp(ts) => format!("时间戳超出有效日历范围：{}", ts),
            Self::InvalidWeekStartDay(day) => {
                format!(
                    "周起始日设置无效：{}（仅支持 1 表示周一或 7 表示周日）",
                    day
                )
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照结构版本不兼容：期望 v{}，实际 v{}", expected, actual)
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!(
                    "快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::EmptyTag => String::from("备份标签不能为空"),
            Self::InvalidPlanProject { expected, actual } => {
                format!("轮转计划所属工程不匹配：期望 {}，实际 {}", expected, actual)
            }
        }
    }
}

impl fmt::Display for GfsRetentionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for GfsRetentionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackupTier {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
    Pinned,
}

impl BackupTier {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Hourly => "小时级",
            Self::Daily => "日级（子）",
            Self::Weekly => "周级（父）",
            Self::Monthly => "月级（祖父）",
            Self::Yearly => "年级（归档）",
            Self::Pinned => "置顶保护",
        }
    }

    pub fn strength(self) -> u8 {
        match self {
            Self::Hourly => 1,
            Self::Daily => 2,
            Self::Weekly => 3,
            Self::Monthly => 4,
            Self::Yearly => 5,
            Self::Pinned => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackupOrigin {
    AutoSave,
    ManualSave,
    RecoveryCheckpoint,
    PreRender,
    PreMigration,
    Milestone,
}

impl BackupOrigin {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::AutoSave => "自动保存",
            Self::ManualSave => "手动保存",
            Self::RecoveryCheckpoint => "恢复检查点",
            Self::PreRender => "并轨前快照",
            Self::PreMigration => "迁移前快照",
            Self::Milestone => "里程碑版本",
        }
    }

    pub fn priority(self) -> u8 {
        match self {
            Self::AutoSave => 1,
            Self::RecoveryCheckpoint => 2,
            Self::ManualSave => 3,
            Self::PreRender => 4,
            Self::PreMigration => 5,
            Self::Milestone => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SelectionRule {
    KeepNewestInBucket,
    KeepOldestInBucket,
    KeepLargestInBucket,
    KeepMilestonePreferred,
}

impl SelectionRule {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::KeepNewestInBucket => "同桶保留最新",
            Self::KeepOldestInBucket => "同桶保留最早",
            Self::KeepLargestInBucket => "同桶保留体积最大",
            Self::KeepMilestonePreferred => "同桶优先里程碑",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetentionDisposition {
    Keep,
    Prune,
    DedupPrune,
}

impl RetentionDisposition {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Keep => "保留",
            Self::Prune => "按策略淘汰",
            Self::DedupPrune => "内容重复淘汰",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub weekday: u8,
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_unix_secs(ts: u64) -> Result<CivilDateTime, GfsRetentionError> {
    let max_ts = 253_402_300_799_u64;
    if ts > max_ts {
        return Err(GfsRetentionError::InvalidTimestamp(ts));
    }
    let days = (ts / 86_400) as i64;
    let secs_of_day = ts % 86_400;
    let hour = (secs_of_day / 3_600) as u8;
    let minute = ((secs_of_day % 3_600) / 60) as u8;
    let second = (secs_of_day % 60) as u8;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    let weekday = (((days + 3).rem_euclid(7)) + 1) as u8;
    Ok(CivilDateTime {
        year,
        month: m as u8,
        day: d as u8,
        hour,
        minute,
        second,
        weekday,
    })
}

fn day_of_year(dt: CivilDateTime) -> u16 {
    let mut total = 0_u16;
    for m in 1..dt.month {
        total += u16::from(days_in_month(dt.year, m));
    }
    total + u16::from(dt.day)
}

pub fn iso_week_year_and_number(dt: CivilDateTime) -> (i32, u8) {
    let doy = i32::from(day_of_year(dt));
    let wd = i32::from(dt.weekday);
    let raw_week = (doy - wd + 10) / 7;
    if raw_week < 1 {
        let prev_year = dt.year - 1;
        let last_day = days_in_month(prev_year, 12);
        let prev_days = days_from_civil(prev_year, 12, last_day);
        let prev_wd = (((prev_days + 3).rem_euclid(7)) + 1) as u8;
        let prev_dt = CivilDateTime {
            year: prev_year,
            month: 12,
            day: last_day,
            hour: 0,
            minute: 0,
            second: 0,
            weekday: prev_wd,
        };
        return iso_week_year_and_number(prev_dt);
    }
    if raw_week == 53 {
        let jan1_days = days_from_civil(dt.year, 1, 1);
        let jan1_wd = (((jan1_days + 3).rem_euclid(7)) + 1) as u8;
        let has_53 = jan1_wd == 4 || (is_leap_year(dt.year) && jan1_wd == 3);
        if !has_53 {
            return (dt.year + 1, 1);
        }
    }
    (dt.year, raw_week as u8)
}

fn sunday_week_year_and_number(dt: CivilDateTime) -> (i32, u8) {
    let doy = i32::from(day_of_year(dt));
    let wd_sun0 = i32::from(dt.weekday % 7);
    let thurs_offset = 3 - wd_sun0;
    let target_days = days_from_civil(dt.year, dt.month, dt.day) + i64::from(thurs_offset);
    let target_ts = if target_days < 0 {
        0
    } else {
        (target_days as u64) * 86_400
    };
    if let Ok(target_dt) = civil_from_unix_secs(target_ts) {
        let target_doy = i32::from(day_of_year(target_dt));
        let week = ((target_doy - 1) / 7) + 1;
        return (target_dt.year, week as u8);
    }
    (dt.year, (((doy - 1) / 7) + 1) as u8)
}

pub fn bucket_key_for_tier(
    ts: u64,
    tier: BackupTier,
    week_start_day: u8,
) -> Result<String, GfsRetentionError> {
    if week_start_day != 1 && week_start_day != 7 {
        return Err(GfsRetentionError::InvalidWeekStartDay(week_start_day));
    }
    let dt = civil_from_unix_secs(ts)?;
    let key = match tier {
        BackupTier::Hourly => {
            format!(
                "{:04}-{:02}-{:02}T{:02}",
                dt.year, dt.month, dt.day, dt.hour
            )
        }
        BackupTier::Daily => format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day),
        BackupTier::Weekly => {
            let (wy, wn) = if week_start_day == 7 {
                sunday_week_year_and_number(dt)
            } else {
                iso_week_year_and_number(dt)
            };
            format!("{:04}-W{:02}", wy, wn)
        }
        BackupTier::Monthly => format!("{:04}-{:02}", dt.year, dt.month),
        BackupTier::Yearly => format!("{:04}", dt.year),
        BackupTier::Pinned => String::from("PINNED"),
    };
    Ok(key)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GfsRetentionPolicy {
    pub keep_hourly: usize,
    pub keep_daily: usize,
    pub keep_weekly: usize,
    pub keep_monthly: usize,
    pub keep_yearly: usize,
    pub min_keep_latest: usize,
    pub max_total_bytes: u64,
    pub max_total_count: usize,
    pub max_backup_age_secs: u64,
    pub selection_rule: SelectionRule,
    pub protect_milestones: bool,
    pub protect_pre_migration: bool,
    pub dedup_identical_content: bool,
    pub grace_period_secs: u64,
    pub week_start_day: u8,
}

impl GfsRetentionPolicy {
    pub fn studio_default() -> Self {
        Self {
            keep_hourly: 24,
            keep_daily: 14,
            keep_weekly: 8,
            keep_monthly: 12,
            keep_yearly: 5,
            min_keep_latest: 3,
            max_total_bytes: 0,
            max_total_count: 0,
            max_backup_age_secs: 0,
            selection_rule: SelectionRule::KeepMilestonePreferred,
            protect_milestones: true,
            protect_pre_migration: true,
            dedup_identical_content: true,
            grace_period_secs: 3_600,
            week_start_day: 1,
        }
    }

    pub fn compact_laptop() -> Self {
        Self {
            keep_hourly: 8,
            keep_daily: 7,
            keep_weekly: 4,
            keep_monthly: 3,
            keep_yearly: 1,
            min_keep_latest: 2,
            max_total_bytes: 512 * 1024 * 1024,
            max_total_count: 32,
            max_backup_age_secs: 365 * 86_400,
            selection_rule: SelectionRule::KeepNewestInBucket,
            protect_milestones: true,
            protect_pre_migration: true,
            dedup_identical_content: true,
            grace_period_secs: 1_800,
            week_start_day: 1,
        }
    }

    pub fn archival_mastering() -> Self {
        Self {
            keep_hourly: 48,
            keep_daily: 30,
            keep_weekly: 24,
            keep_monthly: 36,
            keep_yearly: 10,
            min_keep_latest: 5,
            max_total_bytes: 0,
            max_total_count: 0,
            max_backup_age_secs: 0,
            selection_rule: SelectionRule::KeepMilestonePreferred,
            protect_milestones: true,
            protect_pre_migration: true,
            dedup_identical_content: false,
            grace_period_secs: 86_400,
            week_start_day: 1,
        }
    }

    pub fn tier_limit(&self, tier: BackupTier) -> usize {
        match tier {
            BackupTier::Hourly => self.keep_hourly,
            BackupTier::Daily => self.keep_daily,
            BackupTier::Weekly => self.keep_weekly,
            BackupTier::Monthly => self.keep_monthly,
            BackupTier::Yearly => self.keep_yearly,
            BackupTier::Pinned => usize::MAX,
        }
    }

    pub fn validate(&self) -> Result<(), GfsRetentionError> {
        if self.week_start_day != 1 && self.week_start_day != 7 {
            return Err(GfsRetentionError::InvalidWeekStartDay(self.week_start_day));
        }
        let total_tiers = self
            .keep_hourly
            .saturating_add(self.keep_daily)
            .saturating_add(self.keep_weekly)
            .saturating_add(self.keep_monthly)
            .saturating_add(self.keep_yearly);
        if total_tiers == 0 && self.min_keep_latest == 0 {
            return Err(GfsRetentionError::InvalidPolicy(String::from(
                "所有 GFS 层级配额与保底最新备份数不能同时为零",
            )));
        }
        if self.max_total_count > 0 && self.min_keep_latest > self.max_total_count {
            return Err(GfsRetentionError::InvalidPolicy(String::from(
                "保底最新备份数不能超过总数量上限",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecord {
    pub backup_id: String,
    pub project_id: String,
    pub created_at_secs: u64,
    pub size_bytes: u64,
    pub content_hash_fnv64: u64,
    pub origin: BackupOrigin,
    pub label: String,
    pub pinned: bool,
    pub verified: bool,
    pub parent_backup_id: Option<String>,
    pub revision_number: u64,
    pub tags: BTreeSet<String>,
}

impl BackupRecord {
    pub fn validate(&self) -> Result<(), GfsRetentionError> {
        if self.project_id.trim().is_empty() {
            return Err(GfsRetentionError::EmptyProjectId);
        }
        if self.backup_id.trim().is_empty() {
            return Err(GfsRetentionError::EmptyBackupId);
        }
        let _ = civil_from_unix_secs(self.created_at_secs)?;
        for tag in &self.tags {
            if tag.trim().is_empty() {
                return Err(GfsRetentionError::EmptyTag);
            }
        }
        Ok(())
    }

    fn hash_into(&self, mut h: u64) -> u64 {
        h = fnv_update_str(h, &self.backup_id);
        h = fnv_update_str(h, &self.project_id);
        h = fnv_update_u64(h, self.created_at_secs);
        h = fnv_update_u64(h, self.size_bytes);
        h = fnv_update_u64(h, self.content_hash_fnv64);
        h = fnv_update_u8(h, self.origin.priority());
        h = fnv_update_str(h, &self.label);
        h = fnv_update_bool(h, self.pinned);
        h = fnv_update_bool(h, self.verified);
        match &self.parent_backup_id {
            Some(parent) => {
                h = fnv_update_bool(h, true);
                h = fnv_update_str(h, parent);
            }
            None => {
                h = fnv_update_bool(h, false);
            }
        }
        h = fnv_update_u64(h, self.revision_number);
        h = fnv_update_u64(h, self.tags.len() as u64);
        for tag in &self.tags {
            h = fnv_update_str(h, tag);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupEvaluation {
    pub backup_id: String,
    pub disposition: RetentionDisposition,
    pub assigned_tiers: BTreeSet<BackupTier>,
    pub protection_reasons: BTreeSet<String>,
    pub prune_reason: Option<String>,
    pub duplicate_of: Option<String>,
    pub age_secs: u64,
    pub bucket_keys: BTreeMap<BackupTier, String>,
}

impl BackupEvaluation {
    pub fn is_protected(&self) -> bool {
        !self.protection_reasons.is_empty()
    }

    pub fn highest_tier(&self) -> Option<BackupTier> {
        self.assigned_tiers.iter().next_back().copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationPlan {
    pub project_id: String,
    pub evaluated_at_secs: u64,
    pub evaluations: BTreeMap<String, BackupEvaluation>,
    pub keep_ids: Vec<String>,
    pub prune_ids: Vec<String>,
    pub dedup_prune_ids: Vec<String>,
    pub tier_counts: BTreeMap<BackupTier, usize>,
    pub total_bytes_before: u64,
    pub total_bytes_kept: u64,
    pub total_bytes_reclaimed: u64,
    pub storage_budget_satisfied: bool,
    pub count_budget_satisfied: bool,
    pub warnings: Vec<String>,
    pub plan_checksum: u64,
}

impl RotationPlan {
    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "工程备份 GFS 轮转计划（工程：{}）",
            self.project_id
        ));
        lines.push(format!(
            "评估总数：{}，保留：{}，按策略淘汰：{}，重复淘汰：{}",
            self.evaluations.len(),
            self.keep_ids.len(),
            self.prune_ids.len(),
            self.dedup_prune_ids.len()
        ));
        lines.push(format!(
            "空间统计：原占用 {} 字节，保留 {} 字节，预计回收 {} 字节",
            self.total_bytes_before, self.total_bytes_kept, self.total_bytes_reclaimed
        ));
        lines.push(format!(
            "预算状态：空间预算={}，数量预算={}，校验和={:#018x}",
            if self.storage_budget_satisfied {
                "满足"
            } else {
                "超限"
            },
            if self.count_budget_satisfied {
                "满足"
            } else {
                "超限"
            },
            self.plan_checksum
        ));
        for warning in &self.warnings {
            lines.push(format!("告警：{}", warning));
        }
        lines.join("\n")
    }
}

fn select_bucket_winner<'a>(
    candidates: &[&'a BackupRecord],
    rule: SelectionRule,
) -> Option<&'a BackupRecord> {
    let mut best: Option<&'a BackupRecord> = None;
    for candidate in candidates {
        best = match best {
            None => Some(*candidate),
            Some(current) => {
                let replace = match rule {
                    SelectionRule::KeepNewestInBucket => {
                        (
                            candidate.created_at_secs,
                            candidate.revision_number,
                            std::cmp::Reverse(&candidate.backup_id),
                        ) > (
                            current.created_at_secs,
                            current.revision_number,
                            std::cmp::Reverse(&current.backup_id),
                        )
                    }
                    SelectionRule::KeepOldestInBucket => {
                        (
                            candidate.created_at_secs,
                            candidate.revision_number,
                            &candidate.backup_id,
                        ) < (
                            current.created_at_secs,
                            current.revision_number,
                            &current.backup_id,
                        )
                    }
                    SelectionRule::KeepLargestInBucket => {
                        (
                            candidate.size_bytes,
                            candidate.created_at_secs,
                            candidate.revision_number,
                            std::cmp::Reverse(&candidate.backup_id),
                        ) > (
                            current.size_bytes,
                            current.created_at_secs,
                            current.revision_number,
                            std::cmp::Reverse(&current.backup_id),
                        )
                    }
                    SelectionRule::KeepMilestonePreferred => {
                        (
                            candidate.pinned,
                            candidate.origin.priority(),
                            candidate.created_at_secs,
                            candidate.revision_number,
                            std::cmp::Reverse(&candidate.backup_id),
                        ) > (
                            current.pinned,
                            current.origin.priority(),
                            current.created_at_secs,
                            current.revision_number,
                            std::cmp::Reverse(&current.backup_id),
                        )
                    }
                };
                if replace {
                    Some(*candidate)
                } else {
                    Some(current)
                }
            }
        };
    }
    best
}

pub fn evaluate_rotation_plan(
    project_id: &str,
    records: &[BackupRecord],
    policy: &GfsRetentionPolicy,
    now_secs: u64,
) -> Result<RotationPlan, GfsRetentionError> {
    if project_id.trim().is_empty() {
        return Err(GfsRetentionError::EmptyProjectId);
    }
    policy.validate()?;
    let _ = civil_from_unix_secs(now_secs)?;

    let mut seen_ids = BTreeSet::new();
    for rec in records {
        rec.validate()?;
        if rec.project_id != project_id {
            return Err(GfsRetentionError::ProjectMismatch {
                expected: String::from(project_id),
                actual: rec.project_id.clone(),
            });
        }
        if !seen_ids.insert(rec.backup_id.clone()) {
            return Err(GfsRetentionError::DuplicateBackupId(rec.backup_id.clone()));
        }
    }

    let mut sorted: Vec<&BackupRecord> = records.iter().collect();
    sorted.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.revision_number.cmp(&a.revision_number))
            .then_with(|| a.backup_id.cmp(&b.backup_id))
    });

    let mut evaluations: BTreeMap<String, BackupEvaluation> = BTreeMap::new();
    let mut record_map: BTreeMap<String, &BackupRecord> = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut total_bytes_before = 0_u64;
    let mut future_count = 0_usize;

    let tiers = [
        BackupTier::Hourly,
        BackupTier::Daily,
        BackupTier::Weekly,
        BackupTier::Monthly,
        BackupTier::Yearly,
    ];

    for (idx, rec) in sorted.iter().enumerate() {
        total_bytes_before = total_bytes_before.saturating_add(rec.size_bytes);
        record_map.insert(rec.backup_id.clone(), *rec);
        let age_secs = if rec.created_at_secs > now_secs {
            future_count += 1;
            0
        } else {
            now_secs - rec.created_at_secs
        };
        let mut bucket_keys = BTreeMap::new();
        for tier in tiers {
            let key = bucket_key_for_tier(rec.created_at_secs, tier, policy.week_start_day)?;
            bucket_keys.insert(tier, key);
        }
        let mut protection_reasons = BTreeSet::new();
        let mut assigned_tiers = BTreeSet::new();
        if rec.pinned {
            protection_reasons.insert(String::from("用户显式置顶"));
            assigned_tiers.insert(BackupTier::Pinned);
        }
        if policy.protect_milestones && rec.origin == BackupOrigin::Milestone {
            protection_reasons.insert(String::from("里程碑版本保护"));
        }
        if policy.protect_pre_migration && rec.origin == BackupOrigin::PreMigration {
            protection_reasons.insert(String::from("迁移前安全快照保护"));
        }
        if policy.grace_period_secs > 0
            && rec.created_at_secs <= now_secs
            && age_secs < policy.grace_period_secs
        {
            protection_reasons.insert(String::from("处于宽限保护窗口内"));
        }
        if idx < policy.min_keep_latest {
            protection_reasons.insert(String::from("属于保底最新备份"));
        }
        evaluations.insert(
            rec.backup_id.clone(),
            BackupEvaluation {
                backup_id: rec.backup_id.clone(),
                disposition: RetentionDisposition::Prune,
                assigned_tiers,
                protection_reasons,
                prune_reason: None,
                duplicate_of: None,
                age_secs,
                bucket_keys,
            },
        );
    }

    if future_count > 0 {
        warnings.push(format!(
            "检测到 {} 份时间戳晚于当前评估时刻的备份，可能存在系统时钟偏移",
            future_count
        ));
    }

    if let Some(newest) = sorted.first()
        && !newest.verified
    {
        warnings.push(format!("最新备份 {} 尚未完成完整性校验", newest.backup_id));
    }

    for tier in tiers {
        let limit = policy.tier_limit(tier);
        if limit == 0 {
            continue;
        }
        let mut buckets: BTreeMap<String, Vec<&BackupRecord>> = BTreeMap::new();
        for rec in &sorted {
            if let Some(eval) = evaluations.get(&rec.backup_id)
                && let Some(key) = eval.bucket_keys.get(&tier)
            {
                buckets.entry(key.clone()).or_default().push(*rec);
            }
        }
        for (_, candidates) in buckets.into_iter().rev().take(limit) {
            if let Some(winner) = select_bucket_winner(&candidates, policy.selection_rule)
                && let Some(eval) = evaluations.get_mut(&winner.backup_id)
            {
                eval.assigned_tiers.insert(tier);
            }
        }
    }

    for eval in evaluations.values_mut() {
        if eval.is_protected() || !eval.assigned_tiers.is_empty() {
            eval.disposition = RetentionDisposition::Keep;
        } else {
            eval.disposition = RetentionDisposition::Prune;
            eval.prune_reason = Some(String::from("超出 GFS 各层级时间桶保留配额"));
        }
    }

    if policy.max_backup_age_secs > 0 {
        for eval in evaluations.values_mut() {
            if eval.disposition == RetentionDisposition::Keep
                && !eval.is_protected()
                && eval.age_secs > policy.max_backup_age_secs
            {
                eval.disposition = RetentionDisposition::Prune;
                eval.prune_reason = Some(String::from("超过最大保留时长限制"));
            }
        }
    }

    if policy.dedup_identical_content {
        let mut canonical_by_hash: BTreeMap<u64, String> = BTreeMap::new();
        for rec in &sorted {
            let eval_opt = evaluations.get(&rec.backup_id);
            let is_kept = matches!(
                eval_opt.map(|e| e.disposition),
                Some(RetentionDisposition::Keep)
            );
            if !is_kept {
                continue;
            }
            if let Some(existing_id) = canonical_by_hash.get(&rec.content_hash_fnv64).cloned() {
                let existing_protected = evaluations
                    .get(&existing_id)
                    .map(BackupEvaluation::is_protected)
                    .unwrap_or(false);
                let current_protected = evaluations
                    .get(&rec.backup_id)
                    .map(BackupEvaluation::is_protected)
                    .unwrap_or(false);
                if current_protected && !existing_protected {
                    if let Some(old_eval) = evaluations.get_mut(&existing_id) {
                        old_eval.disposition = RetentionDisposition::DedupPrune;
                        old_eval.duplicate_of = Some(rec.backup_id.clone());
                        old_eval.prune_reason =
                            Some(format!("与受保护备份 {} 内容指纹相同", rec.backup_id));
                    }
                    canonical_by_hash.insert(rec.content_hash_fnv64, rec.backup_id.clone());
                } else if !current_protected {
                    if let Some(cur_eval) = evaluations.get_mut(&rec.backup_id) {
                        cur_eval.disposition = RetentionDisposition::DedupPrune;
                        cur_eval.duplicate_of = Some(existing_id.clone());
                        cur_eval.prune_reason =
                            Some(format!("与备份 {} 内容指纹相同", existing_id));
                    }
                }
            } else {
                canonical_by_hash.insert(rec.content_hash_fnv64, rec.backup_id.clone());
            }
        }
    }

    let mut kept_candidates: Vec<String> = evaluations
        .values()
        .filter(|e| e.disposition == RetentionDisposition::Keep && !e.is_protected())
        .map(|e| e.backup_id.clone())
        .collect();

    kept_candidates.sort_by(|a_id, b_id| {
        let a_tier = evaluations
            .get(a_id)
            .and_then(BackupEvaluation::highest_tier)
            .map(BackupTier::strength)
            .unwrap_or(0);
        let b_tier = evaluations
            .get(b_id)
            .and_then(BackupEvaluation::highest_tier)
            .map(BackupTier::strength)
            .unwrap_or(0);
        let a_rec = record_map.get(a_id);
        let b_rec = record_map.get(b_id);
        let a_ts = a_rec.map(|r| r.created_at_secs).unwrap_or(0);
        let b_ts = b_rec.map(|r| r.created_at_secs).unwrap_or(0);
        let a_pri = a_rec.map(|r| r.origin.priority()).unwrap_or(0);
        let b_pri = b_rec.map(|r| r.origin.priority()).unwrap_or(0);
        a_tier
            .cmp(&b_tier)
            .then_with(|| a_pri.cmp(&b_pri))
            .then_with(|| a_ts.cmp(&b_ts))
            .then_with(|| a_id.cmp(b_id))
    });

    let compute_kept_stats = |evals: &BTreeMap<String, BackupEvaluation>| -> (usize, u64) {
        let mut cnt = 0_usize;
        let mut bytes = 0_u64;
        for eval in evals.values() {
            if eval.disposition == RetentionDisposition::Keep {
                cnt += 1;
                if let Some(rec) = record_map.get(&eval.backup_id) {
                    bytes = bytes.saturating_add(rec.size_bytes);
                }
            }
        }
        (cnt, bytes)
    };

    if policy.max_total_count > 0 || policy.max_total_bytes > 0 {
        for cand_id in kept_candidates {
            let (cur_count, cur_bytes) = compute_kept_stats(&evaluations);
            let over_count = policy.max_total_count > 0 && cur_count > policy.max_total_count;
            let over_bytes = policy.max_total_bytes > 0 && cur_bytes > policy.max_total_bytes;
            if !over_count && !over_bytes {
                break;
            }
            if let Some(eval) = evaluations.get_mut(&cand_id) {
                eval.disposition = RetentionDisposition::Prune;
                eval.prune_reason = Some(if over_bytes && over_count {
                    String::from("超出总数量与总空间预算上限")
                } else if over_bytes {
                    String::from("超出总空间预算上限")
                } else {
                    String::from("超出总数量预算上限")
                });
            }
        }
    }

    let (final_kept_count, total_bytes_kept) = compute_kept_stats(&evaluations);
    let storage_budget_satisfied =
        policy.max_total_bytes == 0 || total_bytes_kept <= policy.max_total_bytes;
    let count_budget_satisfied =
        policy.max_total_count == 0 || final_kept_count <= policy.max_total_count;

    if !storage_budget_satisfied {
        warnings.push(format!(
            "受保护备份占用 {} 字节，仍超出空间预算上限 {} 字节",
            total_bytes_kept, policy.max_total_bytes
        ));
    }
    if !count_budget_satisfied {
        warnings.push(format!(
            "受保护备份共 {} 份，仍超出数量预算上限 {} 份",
            final_kept_count, policy.max_total_count
        ));
    }

    let mut keep_ids = Vec::new();
    let mut prune_ids = Vec::new();
    let mut dedup_prune_ids = Vec::new();
    let mut tier_counts: BTreeMap<BackupTier, usize> = BTreeMap::new();

    for rec in &sorted {
        if let Some(eval) = evaluations.get(&rec.backup_id) {
            match eval.disposition {
                RetentionDisposition::Keep => {
                    keep_ids.push(rec.backup_id.clone());
                    for tier in &eval.assigned_tiers {
                        *tier_counts.entry(*tier).or_insert(0) += 1;
                    }
                }
                RetentionDisposition::Prune => prune_ids.push(rec.backup_id.clone()),
                RetentionDisposition::DedupPrune => dedup_prune_ids.push(rec.backup_id.clone()),
            }
        }
    }

    let total_bytes_reclaimed = total_bytes_before.saturating_sub(total_bytes_kept);

    let mut h = fnv_offset_basis();
    h = fnv_update_u32(h, schema_version());
    h = fnv_update_str(h, project_id);
    h = fnv_update_u64(h, now_secs);
    h = fnv_update_u64(h, total_bytes_before);
    h = fnv_update_u64(h, total_bytes_kept);
    for (id, eval) in &evaluations {
        h = fnv_update_str(h, id);
        let code = match eval.disposition {
            RetentionDisposition::Keep => 1_u8,
            RetentionDisposition::Prune => 2_u8,
            RetentionDisposition::DedupPrune => 3_u8,
        };
        h = fnv_update_u8(h, code);
        for tier in &eval.assigned_tiers {
            h = fnv_update_u8(h, tier.strength());
        }
    }

    Ok(RotationPlan {
        project_id: String::from(project_id),
        evaluated_at_secs: now_secs,
        evaluations,
        keep_ids,
        prune_ids,
        dedup_prune_ids,
        tier_counts,
        total_bytes_before,
        total_bytes_kept,
        total_bytes_reclaimed,
        storage_budget_satisfied,
        count_budget_satisfied,
        warnings,
        plan_checksum: h,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyPlanResult {
    pub project_id: String,
    pub removed_ids: Vec<String>,
    pub reclaimed_bytes: u64,
    pub remaining_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub schema_version: u32,
    pub records: BTreeMap<String, BackupRecord>,
    pub checksum: u64,
}

impl RegistrySnapshot {
    pub fn compute_checksum(records: &BTreeMap<String, BackupRecord>) -> u64 {
        let mut h = fnv_offset_basis();
        h = fnv_update_u32(h, schema_version());
        h = fnv_update_u64(h, records.len() as u64);
        for (id, rec) in records {
            h = fnv_update_str(h, id);
            h = rec.hash_into(h);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_ids: BTreeSet<String>,
    pub removed_ids: BTreeSet<String>,
    pub modified_ids: BTreeSet<String>,
}

pub fn diff_snapshots(before: &RegistrySnapshot, after: &RegistrySnapshot) -> SnapshotDiff {
    let mut added_ids = BTreeSet::new();
    let mut removed_ids = BTreeSet::new();
    let mut modified_ids = BTreeSet::new();
    for id in before.records.keys() {
        if !after.records.contains_key(id) {
            removed_ids.insert(id.clone());
        }
    }
    for (id, after_rec) in &after.records {
        match before.records.get(id) {
            None => {
                added_ids.insert(id.clone());
            }
            Some(before_rec) => {
                if before_rec != after_rec {
                    modified_ids.insert(id.clone());
                }
            }
        }
    }
    SnapshotDiff {
        added_ids,
        removed_ids,
        modified_ids,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditReport {
    pub total_backups: usize,
    pub total_projects: usize,
    pub total_bytes: u64,
    pub unverified_count: usize,
    pub zero_size_count: usize,
    pub dangling_parent_ids: BTreeSet<String>,
    pub duplicate_hash_groups: usize,
    pub health_score_bps: u16,
    pub findings_zh: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectBackupRegistry {
    records: BTreeMap<String, BackupRecord>,
}

impl ProjectBackupRegistry {
    pub fn new() -> Self {
        Self {
            records: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn register_backup(&mut self, record: BackupRecord) -> Result<(), GfsRetentionError> {
        record.validate()?;
        if self.records.contains_key(&record.backup_id) {
            return Err(GfsRetentionError::DuplicateBackupId(record.backup_id));
        }
        self.records.insert(record.backup_id.clone(), record);
        Ok(())
    }

    pub fn get_backup(&self, backup_id: &str) -> Option<&BackupRecord> {
        self.records.get(backup_id)
    }

    pub fn set_pinned(&mut self, backup_id: &str, pinned: bool) -> Result<(), GfsRetentionError> {
        let rec = self
            .records
            .get_mut(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))?;
        rec.pinned = pinned;
        Ok(())
    }

    pub fn mark_verified(
        &mut self,
        backup_id: &str,
        verified: bool,
    ) -> Result<(), GfsRetentionError> {
        let rec = self
            .records
            .get_mut(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))?;
        rec.verified = verified;
        Ok(())
    }

    pub fn add_tag(&mut self, backup_id: &str, tag: &str) -> Result<(), GfsRetentionError> {
        if tag.trim().is_empty() {
            return Err(GfsRetentionError::EmptyTag);
        }
        let rec = self
            .records
            .get_mut(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))?;
        rec.tags.insert(String::from(tag));
        Ok(())
    }

    pub fn remove_tag(&mut self, backup_id: &str, tag: &str) -> Result<(), GfsRetentionError> {
        let rec = self
            .records
            .get_mut(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))?;
        rec.tags.remove(tag);
        Ok(())
    }

    pub fn remove_backup(
        &mut self,
        backup_id: &str,
        force: bool,
    ) -> Result<BackupRecord, GfsRetentionError> {
        let rec = self
            .records
            .get(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))?;
        if rec.pinned && !force {
            return Err(GfsRetentionError::ProtectedBackupRemoval(String::from(
                backup_id,
            )));
        }
        self.records
            .remove(backup_id)
            .ok_or_else(|| GfsRetentionError::BackupNotFound(String::from(backup_id)))
    }

    pub fn list_by_project(&self, project_id: &str) -> Vec<BackupRecord> {
        let mut items: Vec<BackupRecord> = self
            .records
            .values()
            .filter(|r| r.project_id == project_id)
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.created_at_secs
                .cmp(&a.created_at_secs)
                .then_with(|| b.revision_number.cmp(&a.revision_number))
                .then_with(|| a.backup_id.cmp(&b.backup_id))
        });
        items
    }

    pub fn evaluate_project(
        &self,
        project_id: &str,
        policy: &GfsRetentionPolicy,
        now_secs: u64,
    ) -> Result<RotationPlan, GfsRetentionError> {
        let records = self.list_by_project(project_id);
        evaluate_rotation_plan(project_id, &records, policy, now_secs)
    }

    pub fn apply_plan(
        &mut self,
        plan: &RotationPlan,
    ) -> Result<ApplyPlanResult, GfsRetentionError> {
        let mut removed_ids = Vec::new();
        let mut reclaimed_bytes = 0_u64;
        for id in plan.prune_ids.iter().chain(plan.dedup_prune_ids.iter()) {
            let rec = self
                .records
                .get(id)
                .ok_or_else(|| GfsRetentionError::BackupNotFound(id.clone()))?;
            if rec.project_id != plan.project_id {
                return Err(GfsRetentionError::InvalidPlanProject {
                    expected: plan.project_id.clone(),
                    actual: rec.project_id.clone(),
                });
            }
            if rec.pinned {
                return Err(GfsRetentionError::ProtectedBackupRemoval(id.clone()));
            }
        }
        for id in plan.prune_ids.iter().chain(plan.dedup_prune_ids.iter()) {
            if let Some(removed) = self.records.remove(id) {
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.size_bytes);
                removed_ids.push(removed.backup_id);
            }
        }
        let remaining_count = self.list_by_project(&plan.project_id).len();
        Ok(ApplyPlanResult {
            project_id: plan.project_id.clone(),
            removed_ids,
            reclaimed_bytes,
            remaining_count,
        })
    }

    pub fn export_snapshot(&self) -> RegistrySnapshot {
        let checksum = RegistrySnapshot::compute_checksum(&self.records);
        RegistrySnapshot {
            schema_version: schema_version(),
            records: self.records.clone(),
            checksum,
        }
    }

    pub fn import_snapshot(snapshot: &RegistrySnapshot) -> Result<Self, GfsRetentionError> {
        if snapshot.schema_version != schema_version() {
            return Err(GfsRetentionError::SnapshotVersionMismatch {
                expected: schema_version(),
                actual: snapshot.schema_version,
            });
        }
        let actual_checksum = RegistrySnapshot::compute_checksum(&snapshot.records);
        if actual_checksum != snapshot.checksum {
            return Err(GfsRetentionError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual: actual_checksum,
            });
        }
        for (key, rec) in &snapshot.records {
            rec.validate()?;
            if key != &rec.backup_id {
                return Err(GfsRetentionError::InvalidPolicy(format!(
                    "快照键 {} 与记录标识符 {} 不一致",
                    key, rec.backup_id
                )));
            }
        }
        Ok(Self {
            records: snapshot.records.clone(),
        })
    }

    pub fn audit_integrity(&self) -> RegistryAuditReport {
        let mut projects = BTreeSet::new();
        let mut total_bytes = 0_u64;
        let mut unverified_count = 0_usize;
        let mut zero_size_count = 0_usize;
        let mut dangling_parent_ids = BTreeSet::new();
        let mut hash_counts: BTreeMap<(String, u64), usize> = BTreeMap::new();
        let mut findings_zh = Vec::new();

        for rec in self.records.values() {
            projects.insert(rec.project_id.clone());
            total_bytes = total_bytes.saturating_add(rec.size_bytes);
            if !rec.verified {
                unverified_count += 1;
            }
            if rec.size_bytes == 0 {
                zero_size_count += 1;
            }
            if let Some(parent_id) = &rec.parent_backup_id
                && !self.records.contains_key(parent_id)
            {
                dangling_parent_ids.insert(rec.backup_id.clone());
            }
            *hash_counts
                .entry((rec.project_id.clone(), rec.content_hash_fnv64))
                .or_insert(0) += 1;
        }

        let duplicate_hash_groups = hash_counts.values().filter(|c| **c > 1).count();

        let mut penalty = 0_u32;
        if unverified_count > 0 {
            findings_zh.push(format!("存在 {} 份未校验备份", unverified_count));
            penalty =
                penalty.saturating_add((unverified_count as u32).saturating_mul(250).min(2500));
        }
        if zero_size_count > 0 {
            findings_zh.push(format!("存在 {} 份零字节异常备份", zero_size_count));
            penalty =
                penalty.saturating_add((zero_size_count as u32).saturating_mul(800).min(3000));
        }
        if !dangling_parent_ids.is_empty() {
            findings_zh.push(format!(
                "存在 {} 份父级快照引用悬空的备份",
                dangling_parent_ids.len()
            ));
            penalty = penalty.saturating_add(
                (dangling_parent_ids.len() as u32)
                    .saturating_mul(600)
                    .min(3000),
            );
        }
        if duplicate_hash_groups > 0 {
            findings_zh.push(format!(
                "存在 {} 组内容指纹完全重复的备份",
                duplicate_hash_groups
            ));
            penalty = penalty
                .saturating_add((duplicate_hash_groups as u32).saturating_mul(150).min(1500));
        }

        let health_score_bps = 10_000_u16.saturating_sub(penalty.min(10_000) as u16);

        RegistryAuditReport {
            total_backups: self.records.len(),
            total_projects: projects.len(),
            total_bytes,
            unverified_count,
            zero_size_count,
            dangling_parent_ids,
            duplicate_hash_groups,
            health_score_bps,
            findings_zh,
        }
    }
}

#[cfg(test)]
mod tests;
