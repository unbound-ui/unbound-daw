use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_VERSIONS_PER_TRACK: usize = 32;
const MAX_CLIPS_PER_VERSION: usize = 2048;
const MAX_AUDIT_HISTORY: usize = 256;
const MAX_NAME_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackVersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuditEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, TrackVersionError> {
        if start_tick >= end_tick {
            return Err(TrackVersionError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration_ticks(&self) -> u64 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipKind {
    Audio,
    Midi,
    Automation,
}

impl ClipKind {
    fn tag(self) -> u8 {
        match self {
            Self::Audio => 1,
            Self::Midi => 2,
            Self::Automation => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistClipRecord {
    pub clip_id: PlaylistClipId,
    pub kind: ClipKind,
    pub range: TickRange,
    pub source_asset_id: u64,
    pub source_offset_frames: u64,
    pub gain_mb: i32,
    pub muted: bool,
    pub locked: bool,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub label: String,
}

impl PlaylistClipRecord {
    pub fn validate(&self) -> Result<(), TrackVersionError> {
        validate_label(&self.label)?;
        if self.range.start_tick >= self.range.end_tick {
            return Err(TrackVersionError::InvalidTickRange {
                start_tick: self.range.start_tick,
                end_tick: self.range.end_tick,
            });
        }
        let duration = self.range.duration_ticks();
        if self.fade_in_ticks.saturating_add(self.fade_out_ticks) > duration {
            return Err(TrackVersionError::InvalidFadeRange {
                clip_id: self.clip_id,
            });
        }
        Ok(())
    }

    fn metadata_equal(&self, other: &Self) -> bool {
        self.gain_mb == other.gain_mb
            && self.muted == other.muted
            && self.locked == other.locked
            && self.fade_in_ticks == other.fade_in_ticks
            && self.fade_out_ticks == other.fade_out_ticks
            && self.label == other.label
    }

    fn source_equal(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.source_asset_id == other.source_asset_id
            && self.source_offset_frames == other.source_offset_frames
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVersionSnapshot {
    pub version_id: TrackVersionId,
    pub name: String,
    pub parent_version_id: Option<TrackVersionId>,
    pub created_revision: u64,
    pub pinned: bool,
    pub archived: bool,
    pub clips: BTreeMap<PlaylistClipId, PlaylistClipRecord>,
    pub digest_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipChangeKind {
    Added,
    Removed,
    TimingMoved,
    TimingResized,
    MetadataChanged,
    SourceChanged,
    MultipleChanged,
}

impl ClipChangeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Added => "新增片段",
            Self::Removed => "移除片段",
            Self::TimingMoved => "时间平移",
            Self::TimingResized => "时长调整",
            Self::MetadataChanged => "元数据变更",
            Self::SourceChanged => "源素材变更",
            Self::MultipleChanged => "多项属性变更",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffRecord {
    pub clip_id: PlaylistClipId,
    pub change_kind: ClipChangeKind,
    pub before_range: Option<TickRange>,
    pub after_range: Option<TickRange>,
    pub overlap_with_window: Option<TickRange>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapConflictKind {
    BothOccupiedOverlap,
    PartialBoundaryOverlap,
    LockedClipProtected,
    ActiveClipReplaced,
}

impl OverlapConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BothOccupiedOverlap => "双版本区间重叠占用",
            Self::PartialBoundaryOverlap => "片段边界部分重叠",
            Self::LockedClipProtected => "锁定片段受保护",
            Self::ActiveClipReplaced => "当前激活片段被替换",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapAuditEntry {
    pub clip_id: PlaylistClipId,
    pub other_clip_id: Option<PlaylistClipId>,
    pub overlap_range: TickRange,
    pub kind: OverlapConflictKind,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDiffReport {
    pub track_id: TimelineTrackId,
    pub from_version_id: TrackVersionId,
    pub to_version_id: TrackVersionId,
    pub window: Option<TickRange>,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub unchanged_count: usize,
    pub changes: Vec<ClipDiffRecord>,
    pub overlaps: Vec<OverlapAuditEntry>,
    pub from_digest_hex: String,
    pub to_digest_hex: String,
    pub is_identical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwitchPolicy {
    StrictRejectOverlap,
    #[default]
    AllowWithAudit,
    PreserveLockedClips,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackMode {
    FullSnapshot,
    WindowOnly(TickRange),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchAuditRecord {
    pub audit_id: AuditEntryId,
    pub revision: u64,
    pub from_version_id: TrackVersionId,
    pub to_version_id: TrackVersionId,
    pub policy: SwitchPolicy,
    pub overlap_count: usize,
    pub protected_kept_count: usize,
    pub action_label_zh: String,
    pub snapshot_digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackPlan {
    pub track_id: TimelineTrackId,
    pub current_version_id: TrackVersionId,
    pub target_version_id: TrackVersionId,
    pub mode: RollbackMode,
    pub preserved_clip_ids: BTreeSet<PlaylistClipId>,
    pub restored_clip_ids: BTreeSet<PlaylistClipId>,
    pub removed_clip_ids: BTreeSet<PlaylistClipId>,
    pub overlap_audits: Vec<OverlapAuditEntry>,
    pub can_apply: bool,
    pub blocking_reason_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackVersionError {
    EmptyVersionName,
    NameTooLong { max_bytes: usize },
    DuplicateVersionName(String),
    VersionNotFound(TrackVersionId),
    ClipNotFound(PlaylistClipId),
    VersionLimitReached { max_versions: usize },
    ClipLimitReached { max_clips: usize },
    CannotDeleteActiveVersion(TrackVersionId),
    CannotDeletePinnedVersion(TrackVersionId),
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    InvalidFadeRange { clip_id: PlaylistClipId },
    ClipLocked(PlaylistClipId),
    OverlapRejected { overlap_count: usize },
    NothingToUndo,
    NothingToRedo,
    RevisionOverflow,
}

impl fmt::Display for TrackVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVersionName => write!(f, "版本快照名称不能为空"),
            Self::NameTooLong { max_bytes } => {
                write!(f, "版本或片段名称超过最大长度（{max_bytes} 字节）")
            }
            Self::DuplicateVersionName(name) => write!(f, "已存在同名版本快照：{name}"),
            Self::VersionNotFound(id) => write!(f, "未找到指定音轨版本编号：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段编号：{}", id.0),
            Self::VersionLimitReached { max_versions } => {
                write!(f, "单轨版本快照数量已达上限（{max_versions} 个）")
            }
            Self::ClipLimitReached { max_clips } => {
                write!(f, "单个版本快照片段数量已达上限（{max_clips} 个）")
            }
            Self::CannotDeleteActiveVersion(id) => {
                write!(f, "无法删除当前激活的版本快照：{}", id.0)
            }
            Self::CannotDeletePinnedVersion(id) => {
                write!(f, "无法删除已固定的受保护版本快照：{}", id.0)
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的时间刻度区间：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::InvalidFadeRange { clip_id } => {
                write!(f, "片段 {} 的淡入与淡出总长度超过片段时长", clip_id.0)
            }
            Self::ClipLocked(id) => write!(f, "片段 {} 已锁定，禁止覆盖或移除", id.0),
            Self::OverlapRejected { overlap_count } => {
                write!(
                    f,
                    "严格模式下检测到 {overlap_count} 处区间重叠冲突，已拒绝切换"
                )
            }
            Self::NothingToUndo => write!(f, "切换历史栈为空，无可撤销的版本切换"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做的版本切换"),
            Self::RevisionOverflow => write!(f, "修订号已达最大值，无法继续递增"),
        }
    }
}

impl std::error::Error for TrackVersionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVersionBank {
    track_id: TimelineTrackId,
    active_version_id: TrackVersionId,
    next_version_id: u64,
    next_audit_id: u64,
    revision: u64,
    versions: BTreeMap<TrackVersionId, TrackVersionSnapshot>,
    audit_log: Vec<SwitchAuditRecord>,
    undo_stack: Vec<TrackVersionId>,
    redo_stack: Vec<TrackVersionId>,
}

impl TrackVersionBank {
    pub fn new(track_id: TimelineTrackId, initial_name: &str) -> Result<Self, TrackVersionError> {
        validate_label(initial_name)?;
        let initial_id = TrackVersionId(1);
        let clips = BTreeMap::new();
        let digest_hex = compute_snapshot_digest(&clips);
        let snapshot = TrackVersionSnapshot {
            version_id: initial_id,
            name: initial_name.to_owned(),
            parent_version_id: None,
            created_revision: 1,
            pinned: true,
            archived: false,
            clips,
            digest_hex,
        };
        let mut versions = BTreeMap::new();
        versions.insert(initial_id, snapshot);
        Ok(Self {
            track_id,
            active_version_id: initial_id,
            next_version_id: 2,
            next_audit_id: 1,
            revision: 1,
            versions,
            audit_log: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn track_id(&self) -> TimelineTrackId {
        self.track_id
    }

    pub fn active_version_id(&self) -> TrackVersionId {
        self.active_version_id
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_version(&self) -> Option<&TrackVersionSnapshot> {
        self.versions.get(&self.active_version_id)
    }

    pub fn get_version(&self, version_id: TrackVersionId) -> Option<&TrackVersionSnapshot> {
        self.versions.get(&version_id)
    }

    pub fn list_versions(&self) -> Vec<&TrackVersionSnapshot> {
        self.versions.values().collect()
    }

    pub fn audit_log(&self) -> &[SwitchAuditRecord] {
        &self.audit_log
    }

    pub fn create_named_snapshot(
        &mut self,
        name: &str,
        parent_id: Option<TrackVersionId>,
        pinned: bool,
    ) -> Result<TrackVersionId, TrackVersionError> {
        validate_label(name)?;
        if self.versions.len() >= MAX_VERSIONS_PER_TRACK {
            return Err(TrackVersionError::VersionLimitReached {
                max_versions: MAX_VERSIONS_PER_TRACK,
            });
        }
        self.ensure_unique_name(name, None)?;
        let source_id = parent_id.unwrap_or(self.active_version_id);
        let source = self
            .versions
            .get(&source_id)
            .ok_or(TrackVersionError::VersionNotFound(source_id))?;
        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        let new_id = TrackVersionId(self.next_version_id);
        let clips = source.clips.clone();
        let digest_hex = compute_snapshot_digest(&clips);
        let snapshot = TrackVersionSnapshot {
            version_id: new_id,
            name: name.to_owned(),
            parent_version_id: Some(source_id),
            created_revision: next_rev,
            pinned,
            archived: false,
            clips,
            digest_hex,
        };
        self.next_version_id = self.next_version_id.saturating_add(1);
        self.revision = next_rev;
        self.versions.insert(new_id, snapshot);
        Ok(new_id)
    }

    pub fn rename_version(
        &mut self,
        version_id: TrackVersionId,
        new_name: &str,
    ) -> Result<(), TrackVersionError> {
        validate_label(new_name)?;
        if !self.versions.contains_key(&version_id) {
            return Err(TrackVersionError::VersionNotFound(version_id));
        }
        self.ensure_unique_name(new_name, Some(version_id))?;
        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        if let Some(version) = self.versions.get_mut(&version_id) {
            version.name = new_name.to_owned();
        }
        self.revision = next_rev;
        Ok(())
    }

    pub fn set_pinned(
        &mut self,
        version_id: TrackVersionId,
        pinned: bool,
    ) -> Result<(), TrackVersionError> {
        let version = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound(version_id))?;
        version.pinned = pinned;
        Ok(())
    }

    pub fn delete_version(&mut self, version_id: TrackVersionId) -> Result<(), TrackVersionError> {
        if version_id == self.active_version_id {
            return Err(TrackVersionError::CannotDeleteActiveVersion(version_id));
        }
        let version = self
            .versions
            .get(&version_id)
            .ok_or(TrackVersionError::VersionNotFound(version_id))?;
        if version.pinned {
            return Err(TrackVersionError::CannotDeletePinnedVersion(version_id));
        }
        self.versions.remove(&version_id);
        self.undo_stack.retain(|id| *id != version_id);
        self.redo_stack.retain(|id| *id != version_id);
        Ok(())
    }

    pub fn upsert_clip(
        &mut self,
        version_id: TrackVersionId,
        clip: PlaylistClipRecord,
    ) -> Result<(), TrackVersionError> {
        clip.validate()?;
        let version = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound(version_id))?;
        if let Some(existing) = version.clips.get(&clip.clip_id) {
            if existing.locked {
                return Err(TrackVersionError::ClipLocked(clip.clip_id));
            }
        } else if version.clips.len() >= MAX_CLIPS_PER_VERSION {
            return Err(TrackVersionError::ClipLimitReached {
                max_clips: MAX_CLIPS_PER_VERSION,
            });
        }
        version.clips.insert(clip.clip_id, clip);
        version.digest_hex = compute_snapshot_digest(&version.clips);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(
        &mut self,
        version_id: TrackVersionId,
        clip_id: PlaylistClipId,
    ) -> Result<PlaylistClipRecord, TrackVersionError> {
        let version = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound(version_id))?;
        let existing = version
            .clips
            .get(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound(clip_id))?;
        if existing.locked {
            return Err(TrackVersionError::ClipLocked(clip_id));
        }
        let removed = version
            .clips
            .remove(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound(clip_id))?;
        version.digest_hex = compute_snapshot_digest(&version.clips);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn audit_diff(
        &self,
        from_version_id: TrackVersionId,
        to_version_id: TrackVersionId,
        window: Option<TickRange>,
    ) -> Result<VersionDiffReport, TrackVersionError> {
        let from_snap = self
            .versions
            .get(&from_version_id)
            .ok_or(TrackVersionError::VersionNotFound(from_version_id))?;
        let to_snap = self
            .versions
            .get(&to_version_id)
            .ok_or(TrackVersionError::VersionNotFound(to_version_id))?;

        let mut all_ids = BTreeSet::new();
        for id in from_snap.clips.keys() {
            all_ids.insert(*id);
        }
        for id in to_snap.clips.keys() {
            all_ids.insert(*id);
        }

        let mut changes = Vec::new();
        let mut added_count = 0usize;
        let mut removed_count = 0usize;
        let mut modified_count = 0usize;
        let mut unchanged_count = 0usize;

        for clip_id in all_ids {
            let before = from_snap.clips.get(&clip_id);
            let after = to_snap.clips.get(&clip_id);
            match (before, after) {
                (None, Some(new_clip)) => {
                    if let Some(win) = window
                        && !new_clip.range.overlaps(&win)
                    {
                        continue;
                    }
                    added_count += 1;
                    changes.push(ClipDiffRecord {
                        clip_id,
                        change_kind: ClipChangeKind::Added,
                        before_range: None,
                        after_range: Some(new_clip.range),
                        overlap_with_window: window
                            .and_then(|win| new_clip.range.intersection(&win)),
                        detail_zh: format!("目标版本新增片段 {}", new_clip.label),
                    });
                }
                (Some(old_clip), None) => {
                    if let Some(win) = window
                        && !old_clip.range.overlaps(&win)
                    {
                        continue;
                    }
                    removed_count += 1;
                    changes.push(ClipDiffRecord {
                        clip_id,
                        change_kind: ClipChangeKind::Removed,
                        before_range: Some(old_clip.range),
                        after_range: None,
                        overlap_with_window: window
                            .and_then(|win| old_clip.range.intersection(&win)),
                        detail_zh: format!("目标版本移除片段 {}", old_clip.label),
                    });
                }
                (Some(old_clip), Some(new_clip)) => {
                    if let Some(win) = window
                        && !old_clip.range.overlaps(&win)
                        && !new_clip.range.overlaps(&win)
                    {
                        continue;
                    }
                    if old_clip == new_clip {
                        unchanged_count += 1;
                        continue;
                    }
                    let kind = classify_clip_change(old_clip, new_clip);
                    modified_count += 1;
                    let overlap_with_window = window.and_then(|win| {
                        new_clip
                            .range
                            .intersection(&win)
                            .or_else(|| old_clip.range.intersection(&win))
                    });
                    changes.push(ClipDiffRecord {
                        clip_id,
                        change_kind: kind,
                        before_range: Some(old_clip.range),
                        after_range: Some(new_clip.range),
                        overlap_with_window,
                        detail_zh: format!("片段 {} 发生{}", new_clip.label, kind.label_zh()),
                    });
                }
                (None, None) => {}
            }
        }

        let overlaps = collect_overlap_audits(&from_snap.clips, &to_snap.clips, window);
        let is_identical = added_count == 0
            && removed_count == 0
            && modified_count == 0
            && (window.is_some() || from_snap.digest_hex == to_snap.digest_hex);

        Ok(VersionDiffReport {
            track_id: self.track_id,
            from_version_id,
            to_version_id,
            window,
            added_count,
            removed_count,
            modified_count,
            unchanged_count,
            changes,
            overlaps,
            from_digest_hex: from_snap.digest_hex.clone(),
            to_digest_hex: to_snap.digest_hex.clone(),
            is_identical,
        })
    }

    pub fn switch_version(
        &mut self,
        target_version_id: TrackVersionId,
        policy: SwitchPolicy,
    ) -> Result<SwitchAuditRecord, TrackVersionError> {
        let from_id = self.active_version_id;
        let from_snap = self
            .versions
            .get(&from_id)
            .ok_or(TrackVersionError::VersionNotFound(from_id))?;
        let to_snap = self
            .versions
            .get(&target_version_id)
            .ok_or(TrackVersionError::VersionNotFound(target_version_id))?;

        let overlaps = collect_overlap_audits(&from_snap.clips, &to_snap.clips, None);
        let protected_kept_count = match policy {
            SwitchPolicy::StrictRejectOverlap => {
                if !overlaps.is_empty() {
                    return Err(TrackVersionError::OverlapRejected {
                        overlap_count: overlaps.len(),
                    });
                }
                0
            }
            SwitchPolicy::AllowWithAudit => 0,
            SwitchPolicy::PreserveLockedClips => {
                from_snap.clips.values().filter(|clip| clip.locked).count()
            }
        };

        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        let digest_hex = to_snap.digest_hex.clone();
        self.active_version_id = target_version_id;
        self.revision = next_rev;
        if from_id != target_version_id {
            self.undo_stack.push(from_id);
            self.redo_stack.clear();
        }
        let record = self.push_audit_record(
            next_rev,
            from_id,
            target_version_id,
            policy,
            overlaps.len(),
            protected_kept_count,
            "切换激活版本".to_owned(),
            digest_hex,
        );
        Ok(record)
    }

    pub fn plan_rollback(
        &self,
        target_version_id: TrackVersionId,
        mode: RollbackMode,
        policy: SwitchPolicy,
    ) -> Result<RollbackPlan, TrackVersionError> {
        let current_id = self.active_version_id;
        let current_snap = self
            .versions
            .get(&current_id)
            .ok_or(TrackVersionError::VersionNotFound(current_id))?;
        let target_snap = self
            .versions
            .get(&target_version_id)
            .ok_or(TrackVersionError::VersionNotFound(target_version_id))?;

        let window = match mode {
            RollbackMode::FullSnapshot => None,
            RollbackMode::WindowOnly(win) => Some(win),
        };

        let mut preserved_clip_ids = BTreeSet::new();
        let mut restored_clip_ids = BTreeSet::new();
        let mut removed_clip_ids = BTreeSet::new();

        for (id, clip) in &current_snap.clips {
            let in_window = window.is_none_or(|win| clip.range.overlaps(&win));
            let protect_locked = matches!(policy, SwitchPolicy::PreserveLockedClips) && clip.locked;
            if !in_window || protect_locked {
                preserved_clip_ids.insert(*id);
            } else if !target_snap.clips.contains_key(id) {
                removed_clip_ids.insert(*id);
            }
        }

        for (id, clip) in &target_snap.clips {
            let in_window = window.is_none_or(|win| clip.range.overlaps(&win));
            if in_window && !preserved_clip_ids.contains(id) {
                restored_clip_ids.insert(*id);
            }
        }

        let overlap_audits =
            collect_overlap_audits(&current_snap.clips, &target_snap.clips, window);
        let (can_apply, blocking_reason_zh) =
            if matches!(policy, SwitchPolicy::StrictRejectOverlap) && !overlap_audits.is_empty() {
                (
                    false,
                    Some(format!(
                        "严格模式下存在 {} 处区间重叠冲突，无法直接回滚",
                        overlap_audits.len()
                    )),
                )
            } else {
                (true, None)
            };

        Ok(RollbackPlan {
            track_id: self.track_id,
            current_version_id: current_id,
            target_version_id,
            mode,
            preserved_clip_ids,
            restored_clip_ids,
            removed_clip_ids,
            overlap_audits,
            can_apply,
            blocking_reason_zh,
        })
    }

    pub fn apply_rollback(
        &mut self,
        target_version_id: TrackVersionId,
        mode: RollbackMode,
        policy: SwitchPolicy,
        rollback_snapshot_name: &str,
    ) -> Result<TrackVersionId, TrackVersionError> {
        validate_label(rollback_snapshot_name)?;
        if self.versions.len() >= MAX_VERSIONS_PER_TRACK {
            return Err(TrackVersionError::VersionLimitReached {
                max_versions: MAX_VERSIONS_PER_TRACK,
            });
        }
        self.ensure_unique_name(rollback_snapshot_name, None)?;
        let plan = self.plan_rollback(target_version_id, mode, policy)?;
        if !plan.can_apply {
            return Err(TrackVersionError::OverlapRejected {
                overlap_count: plan.overlap_audits.len(),
            });
        }

        let current_id = self.active_version_id;
        let current_snap = self
            .versions
            .get(&current_id)
            .ok_or(TrackVersionError::VersionNotFound(current_id))?;
        let target_snap = self
            .versions
            .get(&target_version_id)
            .ok_or(TrackVersionError::VersionNotFound(target_version_id))?;

        let mut merged_clips = BTreeMap::new();
        for id in &plan.preserved_clip_ids {
            if let Some(clip) = current_snap.clips.get(id) {
                merged_clips.insert(*id, clip.clone());
            }
        }
        for id in &plan.restored_clip_ids {
            if let Some(clip) = target_snap.clips.get(id) {
                merged_clips.insert(*id, clip.clone());
            }
        }

        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        let new_id = TrackVersionId(self.next_version_id);
        let digest_hex = compute_snapshot_digest(&merged_clips);
        let new_snapshot = TrackVersionSnapshot {
            version_id: new_id,
            name: rollback_snapshot_name.to_owned(),
            parent_version_id: Some(current_id),
            created_revision: next_rev,
            pinned: false,
            archived: false,
            clips: merged_clips,
            digest_hex: digest_hex.clone(),
        };

        self.next_version_id = self.next_version_id.saturating_add(1);
        self.revision = next_rev;
        self.versions.insert(new_id, new_snapshot);
        self.undo_stack.push(current_id);
        self.redo_stack.clear();
        self.active_version_id = new_id;
        let protected_kept_count = plan.preserved_clip_ids.len();
        self.push_audit_record(
            next_rev,
            current_id,
            new_id,
            policy,
            plan.overlap_audits.len(),
            protected_kept_count,
            "执行非破坏性回滚快照".to_owned(),
            digest_hex,
        );
        Ok(new_id)
    }

    pub fn undo_switch(&mut self) -> Result<SwitchAuditRecord, TrackVersionError> {
        let prev_id = self
            .undo_stack
            .pop()
            .ok_or(TrackVersionError::NothingToUndo)?;
        let current_id = self.active_version_id;
        let target_snap = self
            .versions
            .get(&prev_id)
            .ok_or(TrackVersionError::VersionNotFound(prev_id))?;
        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        let digest_hex = target_snap.digest_hex.clone();
        self.redo_stack.push(current_id);
        self.active_version_id = prev_id;
        self.revision = next_rev;
        let record = self.push_audit_record(
            next_rev,
            current_id,
            prev_id,
            SwitchPolicy::AllowWithAudit,
            0,
            0,
            "撤销版本切换".to_owned(),
            digest_hex,
        );
        Ok(record)
    }

    pub fn redo_switch(&mut self) -> Result<SwitchAuditRecord, TrackVersionError> {
        let next_id = self
            .redo_stack
            .pop()
            .ok_or(TrackVersionError::NothingToRedo)?;
        let current_id = self.active_version_id;
        let target_snap = self
            .versions
            .get(&next_id)
            .ok_or(TrackVersionError::VersionNotFound(next_id))?;
        let next_rev = self
            .revision
            .checked_add(1)
            .ok_or(TrackVersionError::RevisionOverflow)?;
        let digest_hex = target_snap.digest_hex.clone();
        self.undo_stack.push(current_id);
        self.active_version_id = next_id;
        self.revision = next_rev;
        let record = self.push_audit_record(
            next_rev,
            current_id,
            next_id,
            SwitchPolicy::AllowWithAudit,
            0,
            0,
            "重做版本切换".to_owned(),
            digest_hex,
        );
        Ok(record)
    }

    pub fn verify_integrity(&self, version_id: TrackVersionId) -> Result<bool, TrackVersionError> {
        let snap = self
            .versions
            .get(&version_id)
            .ok_or(TrackVersionError::VersionNotFound(version_id))?;
        Ok(compute_snapshot_digest(&snap.clips) == snap.digest_hex)
    }

    fn ensure_unique_name(
        &self,
        name: &str,
        ignore_id: Option<TrackVersionId>,
    ) -> Result<(), TrackVersionError> {
        for (id, snap) in &self.versions {
            if ignore_id == Some(*id) {
                continue;
            }
            if snap.name == name {
                return Err(TrackVersionError::DuplicateVersionName(name.to_owned()));
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn push_audit_record(
        &mut self,
        revision: u64,
        from_version_id: TrackVersionId,
        to_version_id: TrackVersionId,
        policy: SwitchPolicy,
        overlap_count: usize,
        protected_kept_count: usize,
        action_label_zh: String,
        snapshot_digest_hex: String,
    ) -> SwitchAuditRecord {
        let record = SwitchAuditRecord {
            audit_id: AuditEntryId(self.next_audit_id),
            revision,
            from_version_id,
            to_version_id,
            policy,
            overlap_count,
            protected_kept_count,
            action_label_zh,
            snapshot_digest_hex,
        };
        self.next_audit_id = self.next_audit_id.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_HISTORY {
            self.audit_log.remove(0);
        }
        self.audit_log.push(record.clone());
        record
    }
}

fn validate_label(name: &str) -> Result<(), TrackVersionError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(TrackVersionError::EmptyVersionName);
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(TrackVersionError::NameTooLong {
            max_bytes: MAX_NAME_BYTES,
        });
    }
    Ok(())
}

fn classify_clip_change(
    old_clip: &PlaylistClipRecord,
    new_clip: &PlaylistClipRecord,
) -> ClipChangeKind {
    let timing_changed = old_clip.range != new_clip.range;
    let moved_only = timing_changed
        && old_clip.range.duration_ticks() == new_clip.range.duration_ticks()
        && old_clip.range.start_tick != new_clip.range.start_tick;
    let resized_only = timing_changed && !moved_only;
    let meta_changed = !old_clip.metadata_equal(new_clip);
    let source_changed = !old_clip.source_equal(new_clip);

    let changed_axes = u8::from(timing_changed) + u8::from(meta_changed) + u8::from(source_changed);
    if changed_axes > 1 {
        ClipChangeKind::MultipleChanged
    } else if moved_only {
        ClipChangeKind::TimingMoved
    } else if resized_only {
        ClipChangeKind::TimingResized
    } else if source_changed {
        ClipChangeKind::SourceChanged
    } else {
        ClipChangeKind::MetadataChanged
    }
}

fn collect_overlap_audits(
    from_clips: &BTreeMap<PlaylistClipId, PlaylistClipRecord>,
    to_clips: &BTreeMap<PlaylistClipId, PlaylistClipRecord>,
    window: Option<TickRange>,
) -> Vec<OverlapAuditEntry> {
    let mut entries = Vec::new();
    for (from_id, from_clip) in from_clips {
        if let Some(win) = window
            && !from_clip.range.overlaps(&win)
        {
            continue;
        }
        for (to_id, to_clip) in to_clips {
            if let Some(win) = window
                && !to_clip.range.overlaps(&win)
            {
                continue;
            }
            let Some(overlap_range) = from_clip.range.intersection(&to_clip.range) else {
                continue;
            };
            let overlap_range = match window {
                Some(win) => match overlap_range.intersection(&win) {
                    Some(clipped) => clipped,
                    None => continue,
                },
                None => overlap_range,
            };
            if from_id == to_id && from_clip == to_clip {
                continue;
            }
            let kind = if from_clip.locked {
                OverlapConflictKind::LockedClipProtected
            } else if from_id == to_id {
                OverlapConflictKind::ActiveClipReplaced
            } else if from_clip.range == to_clip.range {
                OverlapConflictKind::BothOccupiedOverlap
            } else {
                OverlapConflictKind::PartialBoundaryOverlap
            };
            entries.push(OverlapAuditEntry {
                clip_id: *from_id,
                other_clip_id: Some(*to_id),
                overlap_range,
                kind,
                summary_zh: format!(
                    "片段 {} 与 {} 在 [{}, {}) 存在{}",
                    from_id.0,
                    to_id.0,
                    overlap_range.start_tick,
                    overlap_range.end_tick,
                    kind.label_zh()
                ),
            });
        }
    }
    entries
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_snapshot_digest(clips: &BTreeMap<PlaylistClipId, PlaylistClipRecord>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, &(clips.len() as u64).to_le_bytes());
    for (id, clip) in clips {
        fnv1a_update(&mut hash, &id.0.to_le_bytes());
        fnv1a_update(&mut hash, &[clip.kind.tag()]);
        fnv1a_update(&mut hash, &clip.range.start_tick.to_le_bytes());
        fnv1a_update(&mut hash, &clip.range.end_tick.to_le_bytes());
        fnv1a_update(&mut hash, &clip.source_asset_id.to_le_bytes());
        fnv1a_update(&mut hash, &clip.source_offset_frames.to_le_bytes());
        fnv1a_update(&mut hash, &clip.gain_mb.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(clip.muted), u8::from(clip.locked)]);
        fnv1a_update(&mut hash, &clip.fade_in_ticks.to_le_bytes());
        fnv1a_update(&mut hash, &clip.fade_out_ticks.to_le_bytes());
        fnv1a_update(&mut hash, &(clip.label.len() as u64).to_le_bytes());
        fnv1a_update(&mut hash, clip.label.as_bytes());
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
