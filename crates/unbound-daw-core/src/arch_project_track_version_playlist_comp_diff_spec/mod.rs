use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "轨道#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VersionId(pub u64);

impl fmt::Display for VersionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "版本#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

impl fmt::Display for ClipId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "片段#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "编组#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimeRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, TrackVersionError> {
        if start_tick >= end_tick {
            return Err(TrackVersionError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let start = self.start_tick.max(other.start_tick);
        let end = self.end_tick.min(other.end_tick);
        if start < end {
            Some(Self {
                start_tick: start,
                end_tick: end,
            })
        } else {
            None
        }
    }

    pub fn contains_range(&self, other: &Self) -> bool {
        self.start_tick <= other.start_tick && other.end_tick <= self.end_tick
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistClip {
    pub clip_id: ClipId,
    pub source_asset_id: String,
    pub range: TimeRange,
    pub source_offset_tick: u64,
    pub gain_millidb: i32,
    pub muted: bool,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub color_tag: String,
    pub label: String,
}

impl PlaylistClip {
    pub fn validate(&self) -> Result<(), TrackVersionError> {
        if self.source_asset_id.trim().is_empty() {
            return Err(TrackVersionError::EmptyName {
                entity: "片段素材源标识",
            });
        }
        if self.range.start_tick >= self.range.end_tick {
            return Err(TrackVersionError::InvalidTimeRange {
                start_tick: self.range.start_tick,
                end_tick: self.range.end_tick,
            });
        }
        let duration = self.range.duration();
        let fade_total = self.fade_in_ticks.saturating_add(self.fade_out_ticks);
        if fade_total > duration {
            return Err(TrackVersionError::InvalidClipFade {
                clip_id: self.clip_id,
                fade_total,
                clip_duration: duration,
            });
        }
        if !(-96_000..=24_000).contains(&self.gain_millidb) {
            return Err(TrackVersionError::InvalidClipGain {
                clip_id: self.clip_id,
                gain_millidb: self.gain_millidb,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackVersionError {
    InvalidTimeRange {
        start_tick: u64,
        end_tick: u64,
    },
    EmptyName {
        entity: &'static str,
    },
    InvalidClipFade {
        clip_id: ClipId,
        fade_total: u64,
        clip_duration: u64,
    },
    InvalidClipGain {
        clip_id: ClipId,
        gain_millidb: i32,
    },
    ClipOverlap {
        track_id: TrackId,
        version_id: VersionId,
        existing_clip_id: ClipId,
        incoming_clip_id: ClipId,
    },
    TrackAlreadyExists {
        track_id: TrackId,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    VersionNotFound {
        track_id: TrackId,
        version_id: VersionId,
    },
    DuplicateVersionName {
        track_id: TrackId,
        name: String,
    },
    ClipNotFound {
        track_id: TrackId,
        version_id: VersionId,
        clip_id: ClipId,
    },
    VersionLocked {
        track_id: TrackId,
        version_id: VersionId,
        reason: String,
    },
    CannotDeleteActiveVersion {
        track_id: TrackId,
        version_id: VersionId,
    },
    GroupAlreadyExists {
        group_id: GroupId,
    },
    GroupNotFound {
        group_id: GroupId,
    },
    TrackAlreadyInGroup {
        track_id: TrackId,
        existing_group_id: GroupId,
    },
    TrackNotInGroup {
        group_id: GroupId,
        track_id: TrackId,
    },
    GroupSyncKeyNotFound {
        group_id: GroupId,
        sync_key: String,
        missing_tracks: Vec<TrackId>,
    },
    GroupSyncKeyAlreadyExists {
        group_id: GroupId,
        sync_key: String,
        conflicting_track_id: TrackId,
    },
    GroupSyncDisabled {
        group_id: GroupId,
    },
    SameVersionDiffNotAllowed {
        track_id: TrackId,
        version_id: VersionId,
    },
    VersionLimitExceeded {
        track_id: TrackId,
        limit: usize,
    },
    InvalidCleanupPolicy {
        detail: &'static str,
    },
}

impl fmt::Display for TrackVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起始刻度 {} 必须严格小于结束刻度 {}",
                start_tick, end_tick
            ),
            Self::EmptyName { entity } => write!(f, "{}不能为空或仅包含空白字符", entity),
            Self::InvalidClipFade {
                clip_id,
                fade_total,
                clip_duration,
            } => write!(
                f,
                "{}淡入与淡出总长度 {} 超过片段时长 {}",
                clip_id, fade_total, clip_duration
            ),
            Self::InvalidClipGain {
                clip_id,
                gain_millidb,
            } => write!(
                f,
                "{}增益值 {} 毫分贝超出允许范围（负九万六千至正二万四千毫分贝）",
                clip_id, gain_millidb
            ),
            Self::ClipOverlap {
                track_id,
                version_id,
                existing_clip_id,
                incoming_clip_id,
            } => write!(
                f,
                "{}的{}不允许片段重叠：新片段{}与已有片段{}时间区间冲突",
                track_id, version_id, incoming_clip_id, existing_clip_id
            ),
            Self::TrackAlreadyExists { track_id } => write!(f, "{}已存在，禁止重复注册", track_id),
            Self::TrackNotFound { track_id } => write!(f, "未找到{}", track_id),
            Self::VersionNotFound {
                track_id,
                version_id,
            } => write!(f, "{}中不存在{}", track_id, version_id),
            Self::DuplicateVersionName { track_id, name } => {
                write!(f, "{}中已存在同名版本「{}」", track_id, name)
            }
            Self::ClipNotFound {
                track_id,
                version_id,
                clip_id,
            } => write!(f, "{}的{}中不存在{}", track_id, version_id, clip_id),
            Self::VersionLocked {
                track_id,
                version_id,
                reason,
            } => write!(
                f,
                "{}的{}已处于只读锁定状态，禁止修改或删除（锁定原因：{}）",
                track_id, version_id, reason
            ),
            Self::CannotDeleteActiveVersion {
                track_id,
                version_id,
            } => write!(
                f,
                "{}的{}正处于激活播放状态，禁止直接删除",
                track_id, version_id
            ),
            Self::GroupAlreadyExists { group_id } => {
                write!(f, "{}已存在，禁止重复创建", group_id)
            }
            Self::GroupNotFound { group_id } => write!(f, "未找到{}", group_id),
            Self::TrackAlreadyInGroup {
                track_id,
                existing_group_id,
            } => write!(
                f,
                "{}已归属于{}，不可重复加入其他同步编组",
                track_id, existing_group_id
            ),
            Self::TrackNotInGroup { group_id, track_id } => {
                write!(f, "{}不属于{}的成员轨道", track_id, group_id)
            }
            Self::GroupSyncKeyNotFound {
                group_id,
                sync_key,
                missing_tracks,
            } => write!(
                f,
                "{}严格联动切换失败：同步键「{}」在 {} 条成员轨道上缺失对应版本",
                group_id,
                sync_key,
                missing_tracks.len()
            ),
            Self::GroupSyncKeyAlreadyExists {
                group_id,
                sync_key,
                conflicting_track_id,
            } => write!(
                f,
                "{}中同步键「{}」已在{}上存在，禁止重复创建",
                group_id, sync_key, conflicting_track_id
            ),
            Self::GroupSyncDisabled { group_id } => {
                write!(f, "{}当前未启用编组联动同步，无法执行联动操作", group_id)
            }
            Self::SameVersionDiffNotAllowed {
                track_id,
                version_id,
            } => write!(
                f,
                "{}的基准版本与目标版本均为{}，无需执行自身比对",
                track_id, version_id
            ),
            Self::VersionLimitExceeded { track_id, limit } => {
                write!(f, "{}版本数量已达上限 {} 个，无法继续创建", track_id, limit)
            }
            Self::InvalidCleanupPolicy { detail } => write!(f, "清理审计策略无效：{}", detail),
        }
    }
}

impl Error for TrackVersionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVersion {
    pub version_id: VersionId,
    pub track_id: TrackId,
    pub name: String,
    pub revision: u64,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub parent_version_id: Option<VersionId>,
    pub group_sync_key: Option<String>,
    pub locked: bool,
    pub lock_reason: Option<String>,
    pub notes: String,
    pub clips: BTreeMap<ClipId, PlaylistClip>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaylistState {
    pub track_id: TrackId,
    pub track_name: String,
    pub active_version_id: VersionId,
    pub state_revision: u64,
    pub allow_overlapping_clips: bool,
    pub versions: BTreeMap<VersionId, TrackVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVersionGroup {
    pub group_id: GroupId,
    pub name: String,
    pub member_tracks: BTreeSet<TrackId>,
    pub sync_enabled: bool,
    pub strict_atomic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneVersionOptions {
    pub new_name: String,
    pub group_sync_key: Option<String>,
    pub activate_immediately: bool,
    pub copy_notes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchTriggerSource {
    SingleTrack,
    GroupLinked { group_id: GroupId, sync_key: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchAuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub track_id: TrackId,
    pub from_version_id: VersionId,
    pub to_version_id: VersionId,
    pub source: SwitchTriggerSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSwitchOutcome {
    pub group_id: GroupId,
    pub sync_key: String,
    pub switched_tracks: BTreeMap<TrackId, (VersionId, VersionId)>,
    pub skipped_tracks: BTreeMap<TrackId, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipDiffField {
    Range,
    SourceAsset,
    SourceOffset,
    Gain,
    Muted,
    FadeIn,
    FadeOut,
    ColorTag,
    Label,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipChangeKind {
    Added,
    Removed,
    Modified,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffItem {
    pub clip_id: ClipId,
    pub kind: ClipChangeKind,
    pub changed_fields: BTreeSet<ClipDiffField>,
    pub base_range: Option<TimeRange>,
    pub target_range: Option<TimeRange>,
    pub start_delta: i64,
    pub duration_delta: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IntervalDiffKind {
    Identical,
    OnlyInBase,
    OnlyInTarget,
    ContentChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineIntervalDiff {
    pub range: TimeRange,
    pub kind: IntervalDiffKind,
    pub base_clip_ids: BTreeSet<ClipId>,
    pub target_clip_ids: BTreeSet<ClipId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiffSummary {
    pub added_clips: usize,
    pub removed_clips: usize,
    pub modified_clips: usize,
    pub unchanged_clips: usize,
    pub total_covered_ticks: u64,
    pub identical_ticks: u64,
    pub diff_ticks: u64,
    pub similarity_bps: u32,
    pub interval_diff_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiffReport {
    pub track_id: TrackId,
    pub base_version_id: VersionId,
    pub target_version_id: VersionId,
    pub clip_diffs: Vec<ClipDiffItem>,
    pub timeline_diffs: Vec<TimelineIntervalDiff>,
    pub summary: VersionDiffSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupVersionDiffReport {
    pub group_id: GroupId,
    pub base_sync_key: String,
    pub target_sync_key: String,
    pub track_reports: BTreeMap<TrackId, VersionDiffReport>,
    pub missing_tracks: BTreeMap<TrackId, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupScope {
    SingleTrack(TrackId),
    Group(GroupId),
    AllTracks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupPolicy {
    pub min_keep_inactive_per_track: usize,
    pub min_age_ms: u64,
    pub protect_locked: bool,
    pub protect_parent_of_active: bool,
    pub protect_group_synced: bool,
    pub max_delete_per_run: Option<usize>,
}

impl Default for CleanupPolicy {
    fn default() -> Self {
        Self {
            min_keep_inactive_per_track: 1,
            min_age_ms: 0,
            protect_locked: true,
            protect_parent_of_active: true,
            protect_group_synced: false,
            max_delete_per_run: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetentionReason {
    ActiveVersion,
    ReadOnlyLocked,
    ParentOfActiveVersion,
    GroupSyncProtected,
    WithinMinAgeWindow,
    KeepRecentInactiveQuota,
    ExceededMaxDeletePerRun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupCandidate {
    pub track_id: TrackId,
    pub version_id: VersionId,
    pub version_name: String,
    pub clip_count: usize,
    pub age_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupRetained {
    pub track_id: TrackId,
    pub version_id: VersionId,
    pub version_name: String,
    pub reasons: BTreeSet<RetentionReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupAuditPlan {
    pub audited_at_ms: u64,
    pub candidates: Vec<CleanupCandidate>,
    pub retained: Vec<CleanupRetained>,
    pub reclaimable_versions: usize,
    pub reclaimable_clips: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupAuditRecord {
    pub audit_seq: u64,
    pub executed_at_ms: u64,
    pub deleted_versions: Vec<CleanupCandidate>,
    pub retained_count: usize,
    pub reclaimed_clips: usize,
}

#[derive(Debug, Clone)]
pub struct TrackVersionPlaylistRegistry {
    max_versions_per_track: usize,
    next_version_id: u64,
    next_switch_seq: u64,
    next_cleanup_seq: u64,
    tracks: BTreeMap<TrackId, TrackPlaylistState>,
    groups: BTreeMap<GroupId, TrackVersionGroup>,
    track_to_group: BTreeMap<TrackId, GroupId>,
    switch_audit_log: Vec<SwitchAuditEntry>,
    cleanup_audit_log: Vec<CleanupAuditRecord>,
}

impl Default for TrackVersionPlaylistRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackVersionPlaylistRegistry {
    pub fn new() -> Self {
        Self::with_max_versions_per_track(64)
    }

    pub fn with_max_versions_per_track(limit: usize) -> Self {
        Self {
            max_versions_per_track: limit.max(1),
            next_version_id: 1,
            next_switch_seq: 1,
            next_cleanup_seq: 1,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            track_to_group: BTreeMap::new(),
            switch_audit_log: Vec::new(),
            cleanup_audit_log: Vec::new(),
        }
    }

    fn allocate_version_id(&mut self) -> VersionId {
        let id = VersionId(self.next_version_id);
        self.next_version_id = self.next_version_id.saturating_add(1);
        id
    }

    fn allocate_switch_seq(&mut self) -> u64 {
        let seq = self.next_switch_seq;
        self.next_switch_seq = self.next_switch_seq.saturating_add(1);
        seq
    }

    fn allocate_cleanup_seq(&mut self) -> u64 {
        let seq = self.next_cleanup_seq;
        self.next_cleanup_seq = self.next_cleanup_seq.saturating_add(1);
        seq
    }

    fn validate_non_empty(value: &str, entity: &'static str) -> Result<(), TrackVersionError> {
        if value.trim().is_empty() {
            return Err(TrackVersionError::EmptyName { entity });
        }
        Ok(())
    }

    fn ensure_version_unlocked(version: &TrackVersion) -> Result<(), TrackVersionError> {
        if version.locked {
            let reason = match &version.lock_reason {
                Some(r) => r.clone(),
                None => "未填写具体原因".to_string(),
            };
            return Err(TrackVersionError::VersionLocked {
                track_id: version.track_id,
                version_id: version.version_id,
                reason,
            });
        }
        Ok(())
    }

    fn ensure_unique_version_name(
        track: &TrackPlaylistState,
        name: &str,
        ignore_version_id: Option<VersionId>,
    ) -> Result<(), TrackVersionError> {
        for version in track.versions.values() {
            if ignore_version_id == Some(version.version_id) {
                continue;
            }
            if version.name == name {
                return Err(TrackVersionError::DuplicateVersionName {
                    track_id: track.track_id,
                    name: name.to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        track_name: &str,
        initial_version_name: &str,
        initial_sync_key: Option<String>,
        allow_overlapping_clips: bool,
        now_ms: u64,
    ) -> Result<VersionId, TrackVersionError> {
        Self::validate_non_empty(track_name, "轨道名称")?;
        Self::validate_non_empty(initial_version_name, "初始版本名称")?;
        if let Some(ref key) = initial_sync_key {
            Self::validate_non_empty(key, "编组同步键")?;
        }
        if self.tracks.contains_key(&track_id) {
            return Err(TrackVersionError::TrackAlreadyExists { track_id });
        }
        let version_id = self.allocate_version_id();
        let initial_version = TrackVersion {
            version_id,
            track_id,
            name: initial_version_name.to_string(),
            revision: 1,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
            parent_version_id: None,
            group_sync_key: initial_sync_key,
            locked: false,
            lock_reason: None,
            notes: String::new(),
            clips: BTreeMap::new(),
        };
        let mut versions = BTreeMap::new();
        versions.insert(version_id, initial_version);
        let state = TrackPlaylistState {
            track_id,
            track_name: track_name.to_string(),
            active_version_id: version_id,
            state_revision: 1,
            allow_overlapping_clips,
            versions,
        };
        self.tracks.insert(track_id, state);
        Ok(version_id)
    }

    pub fn track_state(&self, track_id: TrackId) -> Result<&TrackPlaylistState, TrackVersionError> {
        self.tracks
            .get(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })
    }

    pub fn active_version(&self, track_id: TrackId) -> Result<&TrackVersion, TrackVersionError> {
        let track = self.track_state(track_id)?;
        track
            .versions
            .get(&track.active_version_id)
            .ok_or(TrackVersionError::VersionNotFound {
                track_id,
                version_id: track.active_version_id,
            })
    }

    pub fn get_version(
        &self,
        track_id: TrackId,
        version_id: VersionId,
    ) -> Result<&TrackVersion, TrackVersionError> {
        let track = self.track_state(track_id)?;
        track
            .versions
            .get(&version_id)
            .ok_or(TrackVersionError::VersionNotFound {
                track_id,
                version_id,
            })
    }

    pub fn create_blank_version(
        &mut self,
        track_id: TrackId,
        name: &str,
        group_sync_key: Option<String>,
        activate_immediately: bool,
        now_ms: u64,
    ) -> Result<VersionId, TrackVersionError> {
        Self::validate_non_empty(name, "版本名称")?;
        if let Some(ref key) = group_sync_key {
            Self::validate_non_empty(key, "编组同步键")?;
        }
        let max_limit = self.max_versions_per_track;
        {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if track.versions.len() >= max_limit {
                return Err(TrackVersionError::VersionLimitExceeded {
                    track_id,
                    limit: max_limit,
                });
            }
            Self::ensure_unique_version_name(track, name, None)?;
        }
        let new_id = self.allocate_version_id();
        let prev_active = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            let prev = track.active_version_id;
            let version = TrackVersion {
                version_id: new_id,
                track_id,
                name: name.to_string(),
                revision: 1,
                created_at_ms: now_ms,
                updated_at_ms: now_ms,
                parent_version_id: None,
                group_sync_key,
                locked: false,
                lock_reason: None,
                notes: String::new(),
                clips: BTreeMap::new(),
            };
            track.versions.insert(new_id, version);
            if activate_immediately {
                track.active_version_id = new_id;
            }
            track.state_revision = track.state_revision.saturating_add(1);
            prev
        };
        if activate_immediately && prev_active != new_id {
            let seq = self.allocate_switch_seq();
            self.switch_audit_log.push(SwitchAuditEntry {
                seq,
                timestamp_ms: now_ms,
                track_id,
                from_version_id: prev_active,
                to_version_id: new_id,
                source: SwitchTriggerSource::SingleTrack,
            });
        }
        Ok(new_id)
    }

    pub fn clone_version(
        &mut self,
        track_id: TrackId,
        source_version_id: VersionId,
        options: CloneVersionOptions,
        now_ms: u64,
    ) -> Result<VersionId, TrackVersionError> {
        Self::validate_non_empty(&options.new_name, "克隆版本名称")?;
        if let Some(ref key) = options.group_sync_key {
            Self::validate_non_empty(key, "编组同步键")?;
        }
        let max_limit = self.max_versions_per_track;
        let (cloned_clips, cloned_notes) = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if track.versions.len() >= max_limit {
                return Err(TrackVersionError::VersionLimitExceeded {
                    track_id,
                    limit: max_limit,
                });
            }
            Self::ensure_unique_version_name(track, &options.new_name, None)?;
            let source = track.versions.get(&source_version_id).ok_or(
                TrackVersionError::VersionNotFound {
                    track_id,
                    version_id: source_version_id,
                },
            )?;
            let notes = if options.copy_notes {
                source.notes.clone()
            } else {
                String::new()
            };
            (source.clips.clone(), notes)
        };
        let new_id = self.allocate_version_id();
        let prev_active = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            let prev = track.active_version_id;
            let cloned = TrackVersion {
                version_id: new_id,
                track_id,
                name: options.new_name,
                revision: 1,
                created_at_ms: now_ms,
                updated_at_ms: now_ms,
                parent_version_id: Some(source_version_id),
                group_sync_key: options.group_sync_key,
                locked: false,
                lock_reason: None,
                notes: cloned_notes,
                clips: cloned_clips,
            };
            track.versions.insert(new_id, cloned);
            if options.activate_immediately {
                track.active_version_id = new_id;
            }
            track.state_revision = track.state_revision.saturating_add(1);
            prev
        };
        if options.activate_immediately && prev_active != new_id {
            let seq = self.allocate_switch_seq();
            self.switch_audit_log.push(SwitchAuditEntry {
                seq,
                timestamp_ms: now_ms,
                track_id,
                from_version_id: prev_active,
                to_version_id: new_id,
                source: SwitchTriggerSource::SingleTrack,
            });
        }
        Ok(new_id)
    }

    pub fn rename_version(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        new_name: &str,
        now_ms: u64,
    ) -> Result<(), TrackVersionError> {
        Self::validate_non_empty(new_name, "版本名称")?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        {
            let version =
                track
                    .versions
                    .get(&version_id)
                    .ok_or(TrackVersionError::VersionNotFound {
                        track_id,
                        version_id,
                    })?;
            Self::ensure_version_unlocked(version)?;
        }
        Self::ensure_unique_version_name(track, new_name, Some(version_id))?;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        version.name = new_name.to_string();
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(())
    }

    pub fn update_version_notes(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        notes: &str,
        now_ms: u64,
    ) -> Result<(), TrackVersionError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        Self::ensure_version_unlocked(version)?;
        version.notes = notes.to_string();
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(())
    }

    pub fn upsert_clip(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        clip: PlaylistClip,
        now_ms: u64,
    ) -> Result<(), TrackVersionError> {
        clip.validate()?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        let allow_overlap = track.allow_overlapping_clips;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        Self::ensure_version_unlocked(version)?;
        if !allow_overlap {
            for existing in version.clips.values() {
                if existing.clip_id != clip.clip_id && existing.range.overlaps(&clip.range) {
                    return Err(TrackVersionError::ClipOverlap {
                        track_id,
                        version_id,
                        existing_clip_id: existing.clip_id,
                        incoming_clip_id: clip.clip_id,
                    });
                }
            }
        }
        version.clips.insert(clip.clip_id, clip);
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        clip_id: ClipId,
        now_ms: u64,
    ) -> Result<PlaylistClip, TrackVersionError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        Self::ensure_version_unlocked(version)?;
        let removed = version
            .clips
            .remove(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound {
                track_id,
                version_id,
                clip_id,
            })?;
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(removed)
    }

    pub fn lock_version(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        reason: &str,
        now_ms: u64,
    ) -> Result<(), TrackVersionError> {
        Self::validate_non_empty(reason, "锁定原因")?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        version.locked = true;
        version.lock_reason = Some(reason.to_string());
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(())
    }

    pub fn unlock_version(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
        now_ms: u64,
    ) -> Result<(), TrackVersionError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        let version =
            track
                .versions
                .get_mut(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        version.locked = false;
        version.lock_reason = None;
        version.revision = version.revision.saturating_add(1);
        version.updated_at_ms = now_ms;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(())
    }

    pub fn delete_version(
        &mut self,
        track_id: TrackId,
        version_id: VersionId,
    ) -> Result<TrackVersion, TrackVersionError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackVersionError::TrackNotFound { track_id })?;
        if track.active_version_id == version_id {
            return Err(TrackVersionError::CannotDeleteActiveVersion {
                track_id,
                version_id,
            });
        }
        {
            let version =
                track
                    .versions
                    .get(&version_id)
                    .ok_or(TrackVersionError::VersionNotFound {
                        track_id,
                        version_id,
                    })?;
            Self::ensure_version_unlocked(version)?;
        }
        let removed =
            track
                .versions
                .remove(&version_id)
                .ok_or(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id,
                })?;
        track.state_revision = track.state_revision.saturating_add(1);
        Ok(removed)
    }

    pub fn switch_active_version(
        &mut self,
        track_id: TrackId,
        target_version_id: VersionId,
        now_ms: u64,
    ) -> Result<VersionId, TrackVersionError> {
        let previous = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if !track.versions.contains_key(&target_version_id) {
                return Err(TrackVersionError::VersionNotFound {
                    track_id,
                    version_id: target_version_id,
                });
            }
            let prev = track.active_version_id;
            if prev != target_version_id {
                track.active_version_id = target_version_id;
                track.state_revision = track.state_revision.saturating_add(1);
            }
            prev
        };
        if previous != target_version_id {
            let seq = self.allocate_switch_seq();
            self.switch_audit_log.push(SwitchAuditEntry {
                seq,
                timestamp_ms: now_ms,
                track_id,
                from_version_id: previous,
                to_version_id: target_version_id,
                source: SwitchTriggerSource::SingleTrack,
            });
        }
        Ok(previous)
    }

    pub fn create_group(
        &mut self,
        group_id: GroupId,
        name: &str,
        member_tracks: BTreeSet<TrackId>,
        sync_enabled: bool,
        strict_atomic: bool,
    ) -> Result<(), TrackVersionError> {
        Self::validate_non_empty(name, "编组名称")?;
        if self.groups.contains_key(&group_id) {
            return Err(TrackVersionError::GroupAlreadyExists { group_id });
        }
        for &track_id in &member_tracks {
            if !self.tracks.contains_key(&track_id) {
                return Err(TrackVersionError::TrackNotFound { track_id });
            }
            if let Some(&existing_group_id) = self.track_to_group.get(&track_id) {
                return Err(TrackVersionError::TrackAlreadyInGroup {
                    track_id,
                    existing_group_id,
                });
            }
        }
        for &track_id in &member_tracks {
            self.track_to_group.insert(track_id, group_id);
        }
        self.groups.insert(
            group_id,
            TrackVersionGroup {
                group_id,
                name: name.to_string(),
                member_tracks,
                sync_enabled,
                strict_atomic,
            },
        );
        Ok(())
    }

    pub fn dissolve_group(&mut self, group_id: GroupId) -> Result<(), TrackVersionError> {
        let group = self
            .groups
            .remove(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?;
        for track_id in group.member_tracks {
            self.track_to_group.remove(&track_id);
        }
        Ok(())
    }

    pub fn add_track_to_group(
        &mut self,
        group_id: GroupId,
        track_id: TrackId,
    ) -> Result<(), TrackVersionError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(TrackVersionError::TrackNotFound { track_id });
        }
        if !self.groups.contains_key(&group_id) {
            return Err(TrackVersionError::GroupNotFound { group_id });
        }
        if let Some(&existing_group_id) = self.track_to_group.get(&track_id) {
            return Err(TrackVersionError::TrackAlreadyInGroup {
                track_id,
                existing_group_id,
            });
        }
        if let Some(group) = self.groups.get_mut(&group_id) {
            group.member_tracks.insert(track_id);
        }
        self.track_to_group.insert(track_id, group_id);
        Ok(())
    }

    pub fn remove_track_from_group(
        &mut self,
        group_id: GroupId,
        track_id: TrackId,
    ) -> Result<(), TrackVersionError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?;
        if !group.member_tracks.remove(&track_id) {
            return Err(TrackVersionError::TrackNotInGroup { group_id, track_id });
        }
        self.track_to_group.remove(&track_id);
        Ok(())
    }

    pub fn set_group_sync_enabled(
        &mut self,
        group_id: GroupId,
        sync_enabled: bool,
    ) -> Result<(), TrackVersionError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?;
        group.sync_enabled = sync_enabled;
        Ok(())
    }

    pub fn group_state(&self, group_id: GroupId) -> Result<&TrackVersionGroup, TrackVersionError> {
        self.groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })
    }

    fn find_version_by_sync_key(track: &TrackPlaylistState, sync_key: &str) -> Option<VersionId> {
        track
            .versions
            .values()
            .find(|v| v.group_sync_key.as_deref() == Some(sync_key))
            .map(|v| v.version_id)
    }

    pub fn clone_group_versions(
        &mut self,
        group_id: GroupId,
        new_version_name: &str,
        new_sync_key: &str,
        activate_immediately: bool,
        now_ms: u64,
    ) -> Result<BTreeMap<TrackId, VersionId>, TrackVersionError> {
        Self::validate_non_empty(new_version_name, "编组克隆版本名称")?;
        Self::validate_non_empty(new_sync_key, "编组同步键")?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?
            .clone();
        if !group.sync_enabled {
            return Err(TrackVersionError::GroupSyncDisabled { group_id });
        }
        let max_limit = self.max_versions_per_track;
        let mut plan: Vec<(TrackId, VersionId)> = Vec::new();
        for &track_id in &group.member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if track.versions.len() >= max_limit {
                return Err(TrackVersionError::VersionLimitExceeded {
                    track_id,
                    limit: max_limit,
                });
            }
            Self::ensure_unique_version_name(track, new_version_name, None)?;
            if Self::find_version_by_sync_key(track, new_sync_key).is_some() {
                return Err(TrackVersionError::GroupSyncKeyAlreadyExists {
                    group_id,
                    sync_key: new_sync_key.to_string(),
                    conflicting_track_id: track_id,
                });
            }
            plan.push((track_id, track.active_version_id));
        }
        let mut created = BTreeMap::new();
        for (track_id, source_version_id) in plan {
            let new_id = self.clone_version(
                track_id,
                source_version_id,
                CloneVersionOptions {
                    new_name: new_version_name.to_string(),
                    group_sync_key: Some(new_sync_key.to_string()),
                    activate_immediately: false,
                    copy_notes: true,
                },
                now_ms,
            )?;
            created.insert(track_id, new_id);
        }
        if activate_immediately {
            self.switch_group_by_sync_key(group_id, new_sync_key, now_ms)?;
        }
        Ok(created)
    }

    pub fn switch_group_by_sync_key(
        &mut self,
        group_id: GroupId,
        sync_key: &str,
        now_ms: u64,
    ) -> Result<GroupSwitchOutcome, TrackVersionError> {
        Self::validate_non_empty(sync_key, "编组同步键")?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?
            .clone();
        if !group.sync_enabled {
            return Err(TrackVersionError::GroupSyncDisabled { group_id });
        }
        let mut resolved: BTreeMap<TrackId, VersionId> = BTreeMap::new();
        let mut missing: Vec<TrackId> = Vec::new();
        let mut skipped_tracks: BTreeMap<TrackId, String> = BTreeMap::new();
        for &track_id in &group.member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if let Some(version_id) = Self::find_version_by_sync_key(track, sync_key) {
                resolved.insert(track_id, version_id);
            } else {
                missing.push(track_id);
                skipped_tracks.insert(
                    track_id,
                    format!("该轨道缺少同步键「{}」对应的版本", sync_key),
                );
            }
        }
        if group.strict_atomic && !missing.is_empty() {
            return Err(TrackVersionError::GroupSyncKeyNotFound {
                group_id,
                sync_key: sync_key.to_string(),
                missing_tracks: missing,
            });
        }
        let mut switched_tracks = BTreeMap::new();
        for (track_id, target_version_id) in resolved {
            let previous = {
                let track = self
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(TrackVersionError::TrackNotFound { track_id })?;
                let prev = track.active_version_id;
                if prev != target_version_id {
                    track.active_version_id = target_version_id;
                    track.state_revision = track.state_revision.saturating_add(1);
                }
                prev
            };
            switched_tracks.insert(track_id, (previous, target_version_id));
            if previous != target_version_id {
                let seq = self.allocate_switch_seq();
                self.switch_audit_log.push(SwitchAuditEntry {
                    seq,
                    timestamp_ms: now_ms,
                    track_id,
                    from_version_id: previous,
                    to_version_id: target_version_id,
                    source: SwitchTriggerSource::GroupLinked {
                        group_id,
                        sync_key: sync_key.to_string(),
                    },
                });
            }
        }
        Ok(GroupSwitchOutcome {
            group_id,
            sync_key: sync_key.to_string(),
            switched_tracks,
            skipped_tracks,
        })
    }

    pub fn lock_group_versions_by_sync_key(
        &mut self,
        group_id: GroupId,
        sync_key: &str,
        reason: &str,
        now_ms: u64,
    ) -> Result<BTreeMap<TrackId, VersionId>, TrackVersionError> {
        Self::validate_non_empty(sync_key, "编组同步键")?;
        Self::validate_non_empty(reason, "锁定原因")?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?
            .clone();
        let mut targets = BTreeMap::new();
        let mut missing = Vec::new();
        for &track_id in &group.member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if let Some(version_id) = Self::find_version_by_sync_key(track, sync_key) {
                targets.insert(track_id, version_id);
            } else {
                missing.push(track_id);
            }
        }
        if group.strict_atomic && !missing.is_empty() {
            return Err(TrackVersionError::GroupSyncKeyNotFound {
                group_id,
                sync_key: sync_key.to_string(),
                missing_tracks: missing,
            });
        }
        for (&track_id, &version_id) in &targets {
            self.lock_version(track_id, version_id, reason, now_ms)?;
        }
        Ok(targets)
    }

    pub fn unlock_group_versions_by_sync_key(
        &mut self,
        group_id: GroupId,
        sync_key: &str,
        now_ms: u64,
    ) -> Result<BTreeMap<TrackId, VersionId>, TrackVersionError> {
        Self::validate_non_empty(sync_key, "编组同步键")?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?
            .clone();
        let mut targets = BTreeMap::new();
        let mut missing = Vec::new();
        for &track_id in &group.member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            if let Some(version_id) = Self::find_version_by_sync_key(track, sync_key) {
                targets.insert(track_id, version_id);
            } else {
                missing.push(track_id);
            }
        }
        if group.strict_atomic && !missing.is_empty() {
            return Err(TrackVersionError::GroupSyncKeyNotFound {
                group_id,
                sync_key: sync_key.to_string(),
                missing_tracks: missing,
            });
        }
        for (&track_id, &version_id) in &targets {
            self.unlock_version(track_id, version_id, now_ms)?;
        }
        Ok(targets)
    }

    fn clip_diff_fields(base: &PlaylistClip, target: &PlaylistClip) -> BTreeSet<ClipDiffField> {
        let mut fields = BTreeSet::new();
        if base.range != target.range {
            fields.insert(ClipDiffField::Range);
        }
        if base.source_asset_id != target.source_asset_id {
            fields.insert(ClipDiffField::SourceAsset);
        }
        if base.source_offset_tick != target.source_offset_tick {
            fields.insert(ClipDiffField::SourceOffset);
        }
        if base.gain_millidb != target.gain_millidb {
            fields.insert(ClipDiffField::Gain);
        }
        if base.muted != target.muted {
            fields.insert(ClipDiffField::Muted);
        }
        if base.fade_in_ticks != target.fade_in_ticks {
            fields.insert(ClipDiffField::FadeIn);
        }
        if base.fade_out_ticks != target.fade_out_ticks {
            fields.insert(ClipDiffField::FadeOut);
        }
        if base.color_tag != target.color_tag {
            fields.insert(ClipDiffField::ColorTag);
        }
        if base.label != target.label {
            fields.insert(ClipDiffField::Label);
        }
        fields
    }

    fn signed_delta(target: u64, base: u64) -> i64 {
        if target >= base {
            match i64::try_from(target - base) {
                Ok(v) => v,
                Err(_) => i64::MAX,
            }
        } else {
            let diff = base - target;
            match i64::try_from(diff) {
                Ok(v) => -v,
                Err(_) => i64::MIN,
            }
        }
    }

    fn interval_clips_signature(
        clips: &BTreeMap<ClipId, PlaylistClip>,
        slice: TimeRange,
    ) -> (BTreeSet<ClipId>, Vec<(ClipId, String, u64, i32, bool)>) {
        let mut ids = BTreeSet::new();
        let mut sig = Vec::new();
        for clip in clips.values() {
            if clip.range.contains_range(&slice) {
                ids.insert(clip.clip_id);
                let relative_offset = clip
                    .source_offset_tick
                    .saturating_add(slice.start_tick.saturating_sub(clip.range.start_tick));
                sig.push((
                    clip.clip_id,
                    clip.source_asset_id.clone(),
                    relative_offset,
                    clip.gain_millidb,
                    clip.muted,
                ));
            }
        }
        (ids, sig)
    }

    pub fn diff_versions(
        &self,
        track_id: TrackId,
        base_version_id: VersionId,
        target_version_id: VersionId,
    ) -> Result<VersionDiffReport, TrackVersionError> {
        if base_version_id == target_version_id {
            return Err(TrackVersionError::SameVersionDiffNotAllowed {
                track_id,
                version_id: base_version_id,
            });
        }
        let base = self.get_version(track_id, base_version_id)?;
        let target = self.get_version(track_id, target_version_id)?;

        let mut all_clip_ids = BTreeSet::new();
        for &id in base.clips.keys() {
            all_clip_ids.insert(id);
        }
        for &id in target.clips.keys() {
            all_clip_ids.insert(id);
        }

        let mut clip_diffs = Vec::new();
        let mut added_clips = 0usize;
        let mut removed_clips = 0usize;
        let mut modified_clips = 0usize;
        let mut unchanged_clips = 0usize;

        for clip_id in all_clip_ids {
            match (base.clips.get(&clip_id), target.clips.get(&clip_id)) {
                (None, Some(t)) => {
                    added_clips = added_clips.saturating_add(1);
                    clip_diffs.push(ClipDiffItem {
                        clip_id,
                        kind: ClipChangeKind::Added,
                        changed_fields: BTreeSet::new(),
                        base_range: None,
                        target_range: Some(t.range),
                        start_delta: 0,
                        duration_delta: Self::signed_delta(t.range.duration(), 0),
                    });
                }
                (Some(b), None) => {
                    removed_clips = removed_clips.saturating_add(1);
                    clip_diffs.push(ClipDiffItem {
                        clip_id,
                        kind: ClipChangeKind::Removed,
                        changed_fields: BTreeSet::new(),
                        base_range: Some(b.range),
                        target_range: None,
                        start_delta: 0,
                        duration_delta: Self::signed_delta(0, b.range.duration()),
                    });
                }
                (Some(b), Some(t)) => {
                    let changed_fields = Self::clip_diff_fields(b, t);
                    let kind = if changed_fields.is_empty() {
                        unchanged_clips = unchanged_clips.saturating_add(1);
                        ClipChangeKind::Unchanged
                    } else {
                        modified_clips = modified_clips.saturating_add(1);
                        ClipChangeKind::Modified
                    };
                    clip_diffs.push(ClipDiffItem {
                        clip_id,
                        kind,
                        changed_fields,
                        base_range: Some(b.range),
                        target_range: Some(t.range),
                        start_delta: Self::signed_delta(t.range.start_tick, b.range.start_tick),
                        duration_delta: Self::signed_delta(t.range.duration(), b.range.duration()),
                    });
                }
                (None, None) => {}
            }
        }

        let mut boundaries = BTreeSet::new();
        for clip in base.clips.values() {
            boundaries.insert(clip.range.start_tick);
            boundaries.insert(clip.range.end_tick);
        }
        for clip in target.clips.values() {
            boundaries.insert(clip.range.start_tick);
            boundaries.insert(clip.range.end_tick);
        }
        let sorted_points: Vec<u64> = boundaries.into_iter().collect();

        let mut timeline_diffs: Vec<TimelineIntervalDiff> = Vec::new();
        let mut total_covered_ticks = 0u64;
        let mut identical_ticks = 0u64;
        let mut diff_ticks = 0u64;

        for pair in sorted_points.windows(2) {
            let start_tick = pair[0];
            let end_tick = pair[1];
            if start_tick >= end_tick {
                continue;
            }
            let slice = TimeRange {
                start_tick,
                end_tick,
            };
            let (base_ids, base_sig) = Self::interval_clips_signature(&base.clips, slice);
            let (target_ids, target_sig) = Self::interval_clips_signature(&target.clips, slice);
            if base_ids.is_empty() && target_ids.is_empty() {
                continue;
            }
            let kind = match (base_ids.is_empty(), target_ids.is_empty()) {
                (false, true) => IntervalDiffKind::OnlyInBase,
                (true, false) => IntervalDiffKind::OnlyInTarget,
                (false, false) => {
                    if base_sig == target_sig {
                        IntervalDiffKind::Identical
                    } else {
                        IntervalDiffKind::ContentChanged
                    }
                }
                (true, true) => continue,
            };
            let duration = slice.duration();
            total_covered_ticks = total_covered_ticks.saturating_add(duration);
            if kind == IntervalDiffKind::Identical {
                identical_ticks = identical_ticks.saturating_add(duration);
            } else {
                diff_ticks = diff_ticks.saturating_add(duration);
            }

            let can_merge = if let Some(last) = timeline_diffs.last() {
                last.range.end_tick == slice.start_tick
                    && last.kind == kind
                    && last.base_clip_ids == base_ids
                    && last.target_clip_ids == target_ids
            } else {
                false
            };
            if can_merge {
                if let Some(last) = timeline_diffs.last_mut() {
                    last.range.end_tick = slice.end_tick;
                }
            } else {
                timeline_diffs.push(TimelineIntervalDiff {
                    range: slice,
                    kind,
                    base_clip_ids: base_ids,
                    target_clip_ids: target_ids,
                });
            }
        }

        let similarity_bps = if total_covered_ticks == 0 {
            10_000
        } else {
            let scaled = match u128::from(identical_ticks)
                .saturating_mul(10_000)
                .checked_div(u128::from(total_covered_ticks))
            {
                Some(v) => v,
                None => 0,
            };
            match u32::try_from(scaled) {
                Ok(v) => v,
                Err(_) => 10_000,
            }
        };

        let interval_diff_count = timeline_diffs
            .iter()
            .filter(|d| d.kind != IntervalDiffKind::Identical)
            .count();

        let summary = VersionDiffSummary {
            added_clips,
            removed_clips,
            modified_clips,
            unchanged_clips,
            total_covered_ticks,
            identical_ticks,
            diff_ticks,
            similarity_bps,
            interval_diff_count,
        };

        Ok(VersionDiffReport {
            track_id,
            base_version_id,
            target_version_id,
            clip_diffs,
            timeline_diffs,
            summary,
        })
    }

    pub fn diff_active_against(
        &self,
        track_id: TrackId,
        target_version_id: VersionId,
    ) -> Result<VersionDiffReport, TrackVersionError> {
        let track = self.track_state(track_id)?;
        self.diff_versions(track_id, track.active_version_id, target_version_id)
    }

    pub fn diff_group_versions(
        &self,
        group_id: GroupId,
        base_sync_key: &str,
        target_sync_key: &str,
    ) -> Result<GroupVersionDiffReport, TrackVersionError> {
        Self::validate_non_empty(base_sync_key, "基准编组同步键")?;
        Self::validate_non_empty(target_sync_key, "目标编组同步键")?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(TrackVersionError::GroupNotFound { group_id })?;
        let mut track_reports = BTreeMap::new();
        let mut missing_tracks = BTreeMap::new();
        for &track_id in &group.member_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            let base_opt = Self::find_version_by_sync_key(track, base_sync_key);
            let target_opt = Self::find_version_by_sync_key(track, target_sync_key);
            match (base_opt, target_opt) {
                (Some(base_id), Some(target_id)) => {
                    let report = self.diff_versions(track_id, base_id, target_id)?;
                    track_reports.insert(track_id, report);
                }
                (None, Some(_)) => {
                    missing_tracks.insert(
                        track_id,
                        format!("缺少基准同步键「{}」对应的版本", base_sync_key),
                    );
                }
                (Some(_), None) => {
                    missing_tracks.insert(
                        track_id,
                        format!("缺少目标同步键「{}」对应的版本", target_sync_key),
                    );
                }
                (None, None) => {
                    missing_tracks.insert(
                        track_id,
                        format!(
                            "同时缺少基准同步键「{}」与目标同步键「{}」对应的版本",
                            base_sync_key, target_sync_key
                        ),
                    );
                }
            }
        }
        Ok(GroupVersionDiffReport {
            group_id,
            base_sync_key: base_sync_key.to_string(),
            target_sync_key: target_sync_key.to_string(),
            track_reports,
            missing_tracks,
        })
    }

    fn resolve_cleanup_tracks(
        &self,
        scope: CleanupScope,
    ) -> Result<Vec<TrackId>, TrackVersionError> {
        match scope {
            CleanupScope::SingleTrack(track_id) => {
                if !self.tracks.contains_key(&track_id) {
                    return Err(TrackVersionError::TrackNotFound { track_id });
                }
                Ok(vec![track_id])
            }
            CleanupScope::Group(group_id) => {
                let group = self
                    .groups
                    .get(&group_id)
                    .ok_or(TrackVersionError::GroupNotFound { group_id })?;
                Ok(group.member_tracks.iter().copied().collect())
            }
            CleanupScope::AllTracks => Ok(self.tracks.keys().copied().collect()),
        }
    }

    pub fn audit_inactive_cleanup(
        &self,
        now_ms: u64,
        scope: CleanupScope,
        policy: &CleanupPolicy,
    ) -> Result<CleanupAuditPlan, TrackVersionError> {
        if let Some(0) = policy.max_delete_per_run {
            return Err(TrackVersionError::InvalidCleanupPolicy {
                detail: "单次清理数量上限若显式指定则必须大于零",
            });
        }
        let target_tracks = self.resolve_cleanup_tracks(scope)?;
        let mut raw_candidates: Vec<(u64, CleanupCandidate)> = Vec::new();
        let mut retained: Vec<CleanupRetained> = Vec::new();

        for track_id in target_tracks {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(TrackVersionError::TrackNotFound { track_id })?;
            let active_id = track.active_version_id;
            let active_parent_id = track
                .versions
                .get(&active_id)
                .and_then(|v| v.parent_version_id);
            let in_active_group = match self
                .track_to_group
                .get(&track_id)
                .and_then(|gid| self.groups.get(gid))
            {
                Some(g) => g.sync_enabled,
                None => false,
            };

            let mut inactive_order: Vec<(u64, VersionId)> = track
                .versions
                .values()
                .filter(|v| v.version_id != active_id)
                .map(|v| (v.updated_at_ms, v.version_id))
                .collect();
            inactive_order.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
            let quota_protected: BTreeSet<VersionId> = inactive_order
                .iter()
                .take(policy.min_keep_inactive_per_track)
                .map(|(_, vid)| *vid)
                .collect();

            for version in track.versions.values() {
                let mut reasons = BTreeSet::new();
                if version.version_id == active_id {
                    reasons.insert(RetentionReason::ActiveVersion);
                }
                if version.locked {
                    reasons.insert(RetentionReason::ReadOnlyLocked);
                }
                if policy.protect_parent_of_active && active_parent_id == Some(version.version_id) {
                    reasons.insert(RetentionReason::ParentOfActiveVersion);
                }
                if policy.protect_group_synced
                    && in_active_group
                    && version.group_sync_key.is_some()
                {
                    reasons.insert(RetentionReason::GroupSyncProtected);
                }
                let age_ms = now_ms.saturating_sub(version.updated_at_ms);
                if version.version_id != active_id && age_ms < policy.min_age_ms {
                    reasons.insert(RetentionReason::WithinMinAgeWindow);
                }
                if quota_protected.contains(&version.version_id) {
                    reasons.insert(RetentionReason::KeepRecentInactiveQuota);
                }

                if reasons.is_empty() {
                    raw_candidates.push((
                        version.updated_at_ms,
                        CleanupCandidate {
                            track_id,
                            version_id: version.version_id,
                            version_name: version.name.clone(),
                            clip_count: version.clips.len(),
                            age_ms,
                        },
                    ));
                } else {
                    retained.push(CleanupRetained {
                        track_id,
                        version_id: version.version_id,
                        version_name: version.name.clone(),
                        reasons,
                    });
                }
            }
        }

        raw_candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.track_id.cmp(&b.1.track_id))
                .then_with(|| a.1.version_id.cmp(&b.1.version_id))
        });

        let mut candidates = Vec::new();
        for (idx, (_, candidate)) in raw_candidates.into_iter().enumerate() {
            let within_limit = match policy.max_delete_per_run {
                Some(limit) => idx < limit,
                None => true,
            };
            if within_limit {
                candidates.push(candidate);
            } else {
                let mut reasons = BTreeSet::new();
                reasons.insert(RetentionReason::ExceededMaxDeletePerRun);
                retained.push(CleanupRetained {
                    track_id: candidate.track_id,
                    version_id: candidate.version_id,
                    version_name: candidate.version_name,
                    reasons,
                });
            }
        }

        let reclaimable_versions = candidates.len();
        let reclaimable_clips = candidates.iter().map(|c| c.clip_count).sum();

        Ok(CleanupAuditPlan {
            audited_at_ms: now_ms,
            candidates,
            retained,
            reclaimable_versions,
            reclaimable_clips,
        })
    }

    pub fn execute_inactive_cleanup(
        &mut self,
        now_ms: u64,
        scope: CleanupScope,
        policy: &CleanupPolicy,
    ) -> Result<CleanupAuditRecord, TrackVersionError> {
        let plan = self.audit_inactive_cleanup(now_ms, scope, policy)?;
        let mut deleted_versions = Vec::new();
        let mut reclaimed_clips = 0usize;
        for candidate in plan.candidates {
            let removed = self.delete_version(candidate.track_id, candidate.version_id)?;
            reclaimed_clips = reclaimed_clips.saturating_add(removed.clips.len());
            deleted_versions.push(candidate);
        }
        let audit_seq = self.allocate_cleanup_seq();
        let record = CleanupAuditRecord {
            audit_seq,
            executed_at_ms: now_ms,
            deleted_versions,
            retained_count: plan.retained.len(),
            reclaimed_clips,
        };
        self.cleanup_audit_log.push(record.clone());
        Ok(record)
    }

    pub fn switch_audit_log(&self) -> &[SwitchAuditEntry] {
        &self.switch_audit_log
    }

    pub fn cleanup_audit_log(&self) -> &[CleanupAuditRecord] {
        &self.cleanup_audit_log
    }
}

#[cfg(test)]
mod tests;
