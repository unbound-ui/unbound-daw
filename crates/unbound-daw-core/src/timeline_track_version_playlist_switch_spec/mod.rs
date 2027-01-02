use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackVersionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipSnapshotId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackVersionClipSnapshot {
    pub clip_id: ClipSnapshotId,
    pub start_tick: u64,
    pub duration_tick: u64,
    pub source_offset_tick: u64,
    pub gain_millidb: i32,
    pub muted: bool,
    pub fade_in_tick: u64,
    pub fade_out_tick: u64,
    pub label: String,
}

impl TrackVersionClipSnapshot {
    pub fn end_tick(&self) -> Result<u64, TrackVersionError> {
        self.start_tick
            .checked_add(self.duration_tick)
            .ok_or(TrackVersionError::ClipTickOverflow {
                clip_id: self.clip_id,
            })
    }

    pub fn overlaps(&self, other: &Self) -> Result<bool, TrackVersionError> {
        let self_end = self.end_tick()?;
        let other_end = other.end_tick()?;
        Ok(self.start_tick < other_end && other.start_tick < self_end)
    }

    pub fn validate(&self) -> Result<(), TrackVersionError> {
        if self.duration_tick == 0 {
            return Err(TrackVersionError::InvalidClipDuration {
                clip_id: self.clip_id,
            });
        }
        let _ = self.end_tick()?;
        let fade_sum = self.fade_in_tick.checked_add(self.fade_out_tick).ok_or(
            TrackVersionError::InvalidFadeRange {
                clip_id: self.clip_id,
                duration_tick: self.duration_tick,
                fade_sum_tick: u64::MAX,
            },
        )?;
        if fade_sum > self.duration_tick {
            return Err(TrackVersionError::InvalidFadeRange {
                clip_id: self.clip_id,
                duration_tick: self.duration_tick,
                fade_sum_tick: fade_sum,
            });
        }
        Ok(())
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        self.start_tick == other.start_tick
            && self.duration_tick == other.duration_tick
            && self.source_offset_tick == other.source_offset_tick
            && self.gain_millidb == other.gain_millidb
            && self.muted == other.muted
            && self.fade_in_tick == other.fade_in_tick
            && self.fade_out_tick == other.fade_out_tick
            && self.label == other.label
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackVersionEntry {
    pub id: TrackVersionId,
    pub name: String,
    pub normalized_name: String,
    pub parent_version_id: Option<TrackVersionId>,
    pub clips: BTreeMap<ClipSnapshotId, TrackVersionClipSnapshot>,
    pub locked: bool,
    pub revision: u64,
}

impl TrackVersionEntry {
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn total_duration_tick(&self) -> Result<u64, TrackVersionError> {
        let mut max_end = 0u64;
        for clip in self.clips.values() {
            let end = clip.end_tick()?;
            if end > max_end {
                max_end = end;
            }
        }
        Ok(max_end)
    }

    pub fn ordered_clips(&self) -> Vec<&TrackVersionClipSnapshot> {
        let mut items: Vec<&TrackVersionClipSnapshot> = self.clips.values().collect();
        items.sort_by_key(|clip| (clip.start_tick, clip.clip_id));
        items
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackVersionSwitchPolicy {
    pub allow_switch_when_playing: bool,
    pub preserve_playhead_context: bool,
    pub enforce_unique_names_case_insensitive: bool,
    pub max_versions_per_track: usize,
    pub max_clips_per_version: usize,
    pub max_name_chars: usize,
}

impl Default for TrackVersionSwitchPolicy {
    fn default() -> Self {
        Self {
            allow_switch_when_playing: true,
            preserve_playhead_context: true,
            enforce_unique_names_case_insensitive: true,
            max_versions_per_track: 64,
            max_clips_per_version: 2048,
            max_name_chars: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackVersionSwitchRequest {
    pub target_version_id: TrackVersionId,
    pub is_playing: bool,
    pub playhead_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackVersionSwitchRecord {
    pub from_version_id: TrackVersionId,
    pub to_version_id: TrackVersionId,
    pub playhead_tick: u64,
    pub switched_during_playback: bool,
    pub preserved_clip_count: usize,
    pub activated_clip_count: usize,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackVersionDiffSummary {
    pub left_id: TrackVersionId,
    pub right_id: TrackVersionId,
    pub left_clip_count: usize,
    pub right_clip_count: usize,
    pub left_total_duration_tick: u64,
    pub right_total_duration_tick: u64,
    pub same_layout: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackVersionError {
    EmptyVersionName,
    NameTooLong {
        max_chars: usize,
        actual_chars: usize,
    },
    DuplicateVersionName {
        name: String,
    },
    VersionNotFound {
        id: TrackVersionId,
    },
    ClipNotFound {
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
    },
    DuplicateClipSnapshot {
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
    },
    InvalidClipDuration {
        clip_id: ClipSnapshotId,
    },
    InvalidFadeRange {
        clip_id: ClipSnapshotId,
        duration_tick: u64,
        fade_sum_tick: u64,
    },
    ClipTickOverflow {
        clip_id: ClipSnapshotId,
    },
    MaxVersionsReached {
        max_versions: usize,
    },
    MaxClipsReached {
        version_id: TrackVersionId,
        max_clips: usize,
    },
    VersionLocked {
        id: TrackVersionId,
    },
    CannotDeleteActiveVersion {
        id: TrackVersionId,
    },
    CannotDeleteLastVersion {
        id: TrackVersionId,
    },
    SwitchBlockedDuringPlayback {
        target_id: TrackVersionId,
    },
    CrossVersionClipLeak {
        clip_id: ClipSnapshotId,
        first_version: TrackVersionId,
        second_version: TrackVersionId,
    },
    SelfSwitchNoOp {
        id: TrackVersionId,
    },
    NameIndexMismatch {
        name: String,
    },
}

impl fmt::Display for TrackVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVersionName => write!(f, "版本名称不能为空"),
            Self::NameTooLong {
                max_chars,
                actual_chars,
            } => write!(
                f,
                "版本名称长度超过上限：最大 {max_chars} 字符，实际 {actual_chars} 字符"
            ),
            Self::DuplicateVersionName { name } => {
                write!(f, "版本名称重复：{name}")
            }
            Self::VersionNotFound { id } => {
                write!(f, "未找到指定轨道版本：{}", id.0)
            }
            Self::ClipNotFound {
                version_id,
                clip_id,
            } => write!(f, "版本 {} 中未找到片段快照：{}", version_id.0, clip_id.0),
            Self::DuplicateClipSnapshot {
                version_id,
                clip_id,
            } => write!(
                f,
                "版本 {} 中存在重复片段快照标识：{}",
                version_id.0, clip_id.0
            ),
            Self::InvalidClipDuration { clip_id } => {
                write!(f, "片段快照 {} 的时长必须大于 0", clip_id.0)
            }
            Self::InvalidFadeRange {
                clip_id,
                duration_tick,
                fade_sum_tick,
            } => write!(
                f,
                "片段快照 {} 的淡入淡出总时长 {fade_sum_tick} 超过片段时长 {duration_tick}",
                clip_id.0
            ),
            Self::ClipTickOverflow { clip_id } => {
                write!(f, "片段快照 {} 的时间范围发生溢出", clip_id.0)
            }
            Self::MaxVersionsReached { max_versions } => {
                write!(f, "轨道版本数量已达上限：{max_versions}")
            }
            Self::MaxClipsReached {
                version_id,
                max_clips,
            } => write!(
                f,
                "版本 {} 的片段快照数量已达上限：{max_clips}",
                version_id.0
            ),
            Self::VersionLocked { id } => {
                write!(f, "轨道版本 {} 已锁定，禁止修改或删除", id.0)
            }
            Self::CannotDeleteActiveVersion { id } => {
                write!(f, "无法删除当前激活的轨道版本：{}", id.0)
            }
            Self::CannotDeleteLastVersion { id } => {
                write!(f, "无法删除最后一个轨道版本：{}", id.0)
            }
            Self::SwitchBlockedDuringPlayback { target_id } => {
                write!(f, "当前策略禁止在播放期间切换到版本：{}", target_id.0)
            }
            Self::CrossVersionClipLeak {
                clip_id,
                first_version,
                second_version,
            } => write!(
                f,
                "检测到跨版本片段快照共享泄漏：片段 {} 同时出现在版本 {} 与版本 {}",
                clip_id.0, first_version.0, second_version.0
            ),
            Self::SelfSwitchNoOp { id } => {
                write!(f, "目标版本 {} 已处于激活状态，无需切换", id.0)
            }
            Self::NameIndexMismatch { name } => {
                write!(f, "版本命名索引不一致：{name}")
            }
        }
    }
}

impl std::error::Error for TrackVersionError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackVersionPlaylist {
    track_id: TrackId,
    policy: TrackVersionSwitchPolicy,
    active_version_id: TrackVersionId,
    next_version_id: u64,
    next_clip_id: u64,
    next_switch_seq: u64,
    versions: BTreeMap<TrackVersionId, TrackVersionEntry>,
    name_index: BTreeMap<String, TrackVersionId>,
    switch_history: Vec<TrackVersionSwitchRecord>,
}

impl TrackVersionPlaylist {
    pub fn new(
        track_id: TrackId,
        initial_name: &str,
        policy: TrackVersionSwitchPolicy,
    ) -> Result<Self, TrackVersionError> {
        let trimmed = normalize_display_name(initial_name, policy.max_name_chars)?;
        let normalized =
            normalize_index_key(&trimmed, policy.enforce_unique_names_case_insensitive);
        let initial_id = TrackVersionId(1);
        let entry = TrackVersionEntry {
            id: initial_id,
            name: trimmed,
            normalized_name: normalized.clone(),
            parent_version_id: None,
            clips: BTreeMap::new(),
            locked: false,
            revision: 1,
        };
        let mut versions = BTreeMap::new();
        versions.insert(initial_id, entry);
        let mut name_index = BTreeMap::new();
        name_index.insert(normalized, initial_id);
        Ok(Self {
            track_id,
            policy,
            active_version_id: initial_id,
            next_version_id: 2,
            next_clip_id: 1,
            next_switch_seq: 1,
            versions,
            name_index,
            switch_history: Vec::new(),
        })
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn policy(&self) -> &TrackVersionSwitchPolicy {
        &self.policy
    }

    pub fn active_version_id(&self) -> TrackVersionId {
        self.active_version_id
    }

    pub fn active_version(&self) -> Result<&TrackVersionEntry, TrackVersionError> {
        self.versions
            .get(&self.active_version_id)
            .ok_or(TrackVersionError::VersionNotFound {
                id: self.active_version_id,
            })
    }

    pub fn version(&self, id: TrackVersionId) -> Option<&TrackVersionEntry> {
        self.versions.get(&id)
    }

    pub fn version_count(&self) -> usize {
        self.versions.len()
    }

    pub fn version_ids(&self) -> Vec<TrackVersionId> {
        self.versions.keys().copied().collect()
    }

    pub fn switch_history(&self) -> &[TrackVersionSwitchRecord] {
        &self.switch_history
    }

    pub fn find_version_by_name(&self, name: &str) -> Option<TrackVersionId> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let key = normalize_index_key(trimmed, self.policy.enforce_unique_names_case_insensitive);
        self.name_index.get(&key).copied()
    }

    pub fn deduplicate_name(&self, requested_name: &str) -> Result<String, TrackVersionError> {
        let base = normalize_display_name(requested_name, self.policy.max_name_chars)?;
        let base_key =
            normalize_index_key(&base, self.policy.enforce_unique_names_case_insensitive);
        if !self.name_index.contains_key(&base_key) {
            return Ok(base);
        }
        let mut suffix: usize = 2;
        loop {
            let suffix_str = format!(" ({suffix})");
            let suffix_chars = suffix_str.chars().count();
            if suffix_chars >= self.policy.max_name_chars {
                return Err(TrackVersionError::NameTooLong {
                    max_chars: self.policy.max_name_chars,
                    actual_chars: suffix_chars,
                });
            }
            let max_base_chars = self.policy.max_name_chars - suffix_chars;
            let truncated_base: String = base.chars().take(max_base_chars).collect();
            let candidate = format!("{}{suffix_str}", truncated_base.trim_end());
            let candidate_key = normalize_index_key(
                &candidate,
                self.policy.enforce_unique_names_case_insensitive,
            );
            if !self.name_index.contains_key(&candidate_key) {
                return Ok(candidate);
            }
            suffix = suffix.saturating_add(1);
        }
    }

    pub fn create_empty_version(
        &mut self,
        requested_name: &str,
    ) -> Result<TrackVersionId, TrackVersionError> {
        if self.versions.len() >= self.policy.max_versions_per_track {
            return Err(TrackVersionError::MaxVersionsReached {
                max_versions: self.policy.max_versions_per_track,
            });
        }
        let name = self.deduplicate_name(requested_name)?;
        let key = normalize_index_key(&name, self.policy.enforce_unique_names_case_insensitive);
        let id = TrackVersionId(self.next_version_id);
        self.next_version_id = self.next_version_id.saturating_add(1);
        let entry = TrackVersionEntry {
            id,
            name,
            normalized_name: key.clone(),
            parent_version_id: None,
            clips: BTreeMap::new(),
            locked: false,
            revision: 1,
        };
        self.versions.insert(id, entry);
        self.name_index.insert(key, id);
        Ok(id)
    }

    pub fn duplicate_version(
        &mut self,
        source_id: TrackVersionId,
        requested_name: Option<&str>,
    ) -> Result<TrackVersionId, TrackVersionError> {
        if self.versions.len() >= self.policy.max_versions_per_track {
            return Err(TrackVersionError::MaxVersionsReached {
                max_versions: self.policy.max_versions_per_track,
            });
        }
        let source = self
            .versions
            .get(&source_id)
            .ok_or(TrackVersionError::VersionNotFound { id: source_id })?
            .clone();
        let base_name = requested_name.unwrap_or(&source.name);
        let name = self.deduplicate_name(base_name)?;
        let key = normalize_index_key(&name, self.policy.enforce_unique_names_case_insensitive);
        let new_id = TrackVersionId(self.next_version_id);
        self.next_version_id = self.next_version_id.saturating_add(1);

        let mut cloned_clips = BTreeMap::new();
        for clip in source.clips.values() {
            let new_clip_id = ClipSnapshotId(self.next_clip_id);
            self.next_clip_id = self.next_clip_id.saturating_add(1);
            let mut isolated = clip.clone();
            isolated.clip_id = new_clip_id;
            cloned_clips.insert(new_clip_id, isolated);
        }

        let entry = TrackVersionEntry {
            id: new_id,
            name,
            normalized_name: key.clone(),
            parent_version_id: Some(source_id),
            clips: cloned_clips,
            locked: false,
            revision: 1,
        };
        self.versions.insert(new_id, entry);
        self.name_index.insert(key, new_id);
        Ok(new_id)
    }

    pub fn rename_version(
        &mut self,
        id: TrackVersionId,
        new_name: &str,
    ) -> Result<String, TrackVersionError> {
        let trimmed = normalize_display_name(new_name, self.policy.max_name_chars)?;
        let new_key =
            normalize_index_key(&trimmed, self.policy.enforce_unique_names_case_insensitive);
        let (old_key, locked) = {
            let entry = self
                .versions
                .get(&id)
                .ok_or(TrackVersionError::VersionNotFound { id })?;
            (entry.normalized_name.clone(), entry.locked)
        };
        if locked {
            return Err(TrackVersionError::VersionLocked { id });
        }
        if let Some(&existing_id) = self.name_index.get(&new_key)
            && existing_id != id
        {
            return Err(TrackVersionError::DuplicateVersionName { name: trimmed });
        }
        self.name_index.remove(&old_key);
        self.name_index.insert(new_key.clone(), id);
        if let Some(entry) = self.versions.get_mut(&id) {
            entry.name = trimmed.clone();
            entry.normalized_name = new_key;
            entry.revision = entry.revision.saturating_add(1);
        }
        Ok(trimmed)
    }

    pub fn set_version_locked(
        &mut self,
        id: TrackVersionId,
        locked: bool,
    ) -> Result<(), TrackVersionError> {
        let entry = self
            .versions
            .get_mut(&id)
            .ok_or(TrackVersionError::VersionNotFound { id })?;
        entry.locked = locked;
        entry.revision = entry.revision.saturating_add(1);
        Ok(())
    }

    pub fn insert_clip(
        &mut self,
        version_id: TrackVersionId,
        start_tick: u64,
        duration_tick: u64,
        source_offset_tick: u64,
        gain_millidb: i32,
        muted: bool,
        fade_in_tick: u64,
        fade_out_tick: u64,
        label: &str,
    ) -> Result<ClipSnapshotId, TrackVersionError> {
        let max_clips = self.policy.max_clips_per_version;
        let next_clip_id = self.next_clip_id;
        let candidate_id = ClipSnapshotId(next_clip_id);
        let snapshot = TrackVersionClipSnapshot {
            clip_id: candidate_id,
            start_tick,
            duration_tick,
            source_offset_tick,
            gain_millidb,
            muted,
            fade_in_tick,
            fade_out_tick,
            label: label.trim().to_string(),
        };
        snapshot.validate()?;

        let entry = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound { id: version_id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id: version_id });
        }
        if entry.clips.len() >= max_clips {
            return Err(TrackVersionError::MaxClipsReached {
                version_id,
                max_clips,
            });
        }
        if entry.clips.contains_key(&candidate_id) {
            return Err(TrackVersionError::DuplicateClipSnapshot {
                version_id,
                clip_id: candidate_id,
            });
        }
        entry.clips.insert(candidate_id, snapshot);
        entry.revision = entry.revision.saturating_add(1);
        self.next_clip_id = next_clip_id.saturating_add(1);
        Ok(candidate_id)
    }

    pub fn update_clip_gain(
        &mut self,
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
        gain_millidb: i32,
    ) -> Result<(), TrackVersionError> {
        let entry = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound { id: version_id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id: version_id });
        }
        let clip = entry
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound {
                version_id,
                clip_id,
            })?;
        clip.gain_millidb = gain_millidb;
        entry.revision = entry.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_clip_muted(
        &mut self,
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
        muted: bool,
    ) -> Result<(), TrackVersionError> {
        let entry = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound { id: version_id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id: version_id });
        }
        let clip = entry
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound {
                version_id,
                clip_id,
            })?;
        clip.muted = muted;
        entry.revision = entry.revision.saturating_add(1);
        Ok(())
    }

    pub fn move_clip(
        &mut self,
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
        new_start_tick: u64,
    ) -> Result<(), TrackVersionError> {
        let entry = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound { id: version_id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id: version_id });
        }
        let clip = entry
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound {
                version_id,
                clip_id,
            })?;
        let mut candidate = clip.clone();
        candidate.start_tick = new_start_tick;
        candidate.validate()?;
        clip.start_tick = new_start_tick;
        entry.revision = entry.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(
        &mut self,
        version_id: TrackVersionId,
        clip_id: ClipSnapshotId,
    ) -> Result<TrackVersionClipSnapshot, TrackVersionError> {
        let entry = self
            .versions
            .get_mut(&version_id)
            .ok_or(TrackVersionError::VersionNotFound { id: version_id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id: version_id });
        }
        let removed = entry
            .clips
            .remove(&clip_id)
            .ok_or(TrackVersionError::ClipNotFound {
                version_id,
                clip_id,
            })?;
        entry.revision = entry.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn switch_version(
        &mut self,
        req: TrackVersionSwitchRequest,
    ) -> Result<TrackVersionSwitchRecord, TrackVersionError> {
        if req.is_playing && !self.policy.allow_switch_when_playing {
            return Err(TrackVersionError::SwitchBlockedDuringPlayback {
                target_id: req.target_version_id,
            });
        }
        if req.target_version_id == self.active_version_id {
            return Err(TrackVersionError::SelfSwitchNoOp {
                id: req.target_version_id,
            });
        }
        let from_id = self.active_version_id;
        let preserved_clip_count = self
            .versions
            .get(&from_id)
            .ok_or(TrackVersionError::VersionNotFound { id: from_id })?
            .clip_count();
        let activated_clip_count = self
            .versions
            .get(&req.target_version_id)
            .ok_or(TrackVersionError::VersionNotFound {
                id: req.target_version_id,
            })?
            .clip_count();
        let recorded_playhead = if self.policy.preserve_playhead_context {
            req.playhead_tick
        } else {
            0
        };
        let record = TrackVersionSwitchRecord {
            from_version_id: from_id,
            to_version_id: req.target_version_id,
            playhead_tick: recorded_playhead,
            switched_during_playback: req.is_playing,
            preserved_clip_count,
            activated_clip_count,
            seq: self.next_switch_seq,
        };
        self.next_switch_seq = self.next_switch_seq.saturating_add(1);
        self.active_version_id = req.target_version_id;
        self.switch_history.push(record);
        Ok(record)
    }

    pub fn delete_version(
        &mut self,
        id: TrackVersionId,
    ) -> Result<TrackVersionEntry, TrackVersionError> {
        if self.versions.len() <= 1 {
            return Err(TrackVersionError::CannotDeleteLastVersion { id });
        }
        if id == self.active_version_id {
            return Err(TrackVersionError::CannotDeleteActiveVersion { id });
        }
        let entry = self
            .versions
            .get(&id)
            .ok_or(TrackVersionError::VersionNotFound { id })?;
        if entry.locked {
            return Err(TrackVersionError::VersionLocked { id });
        }
        let removed = self
            .versions
            .remove(&id)
            .ok_or(TrackVersionError::VersionNotFound { id })?;
        self.name_index.remove(&removed.normalized_name);
        Ok(removed)
    }

    pub fn compare_versions(
        &self,
        left_id: TrackVersionId,
        right_id: TrackVersionId,
    ) -> Result<TrackVersionDiffSummary, TrackVersionError> {
        let left = self
            .versions
            .get(&left_id)
            .ok_or(TrackVersionError::VersionNotFound { id: left_id })?;
        let right = self
            .versions
            .get(&right_id)
            .ok_or(TrackVersionError::VersionNotFound { id: right_id })?;
        let left_ordered = left.ordered_clips();
        let right_ordered = right.ordered_clips();
        let same_layout = left_ordered.len() == right_ordered.len()
            && left_ordered
                .iter()
                .zip(right_ordered.iter())
                .all(|(l, r)| l.same_layout(r));
        Ok(TrackVersionDiffSummary {
            left_id,
            right_id,
            left_clip_count: left.clip_count(),
            right_clip_count: right.clip_count(),
            left_total_duration_tick: left.total_duration_tick()?,
            right_total_duration_tick: right.total_duration_tick()?,
            same_layout,
        })
    }

    pub fn verify_snapshot_isolation(&self) -> Result<(), TrackVersionError> {
        let mut seen_clips: BTreeMap<ClipSnapshotId, TrackVersionId> = BTreeMap::new();
        let mut seen_names: BTreeSet<String> = BTreeSet::new();

        for (&version_id, entry) in &self.versions {
            let expected_key = normalize_index_key(
                &entry.name,
                self.policy.enforce_unique_names_case_insensitive,
            );
            if entry.normalized_name != expected_key {
                return Err(TrackVersionError::NameIndexMismatch {
                    name: entry.name.clone(),
                });
            }
            if !seen_names.insert(entry.normalized_name.clone()) {
                return Err(TrackVersionError::DuplicateVersionName {
                    name: entry.name.clone(),
                });
            }
            if self.name_index.get(&entry.normalized_name) != Some(&version_id) {
                return Err(TrackVersionError::NameIndexMismatch {
                    name: entry.name.clone(),
                });
            }
            for (&clip_key, clip) in &entry.clips {
                if clip_key != clip.clip_id {
                    return Err(TrackVersionError::DuplicateClipSnapshot {
                        version_id,
                        clip_id: clip.clip_id,
                    });
                }
                clip.validate()?;
                if let Some(&first_version) = seen_clips.get(&clip.clip_id) {
                    return Err(TrackVersionError::CrossVersionClipLeak {
                        clip_id: clip.clip_id,
                        first_version,
                        second_version: version_id,
                    });
                }
                seen_clips.insert(clip.clip_id, version_id);
            }
        }

        if self.name_index.len() != seen_names.len() {
            return Err(TrackVersionError::NameIndexMismatch {
                name: String::from("索引条目数量不匹配"),
            });
        }
        Ok(())
    }
}

fn normalize_display_name(raw: &str, max_chars: usize) -> Result<String, TrackVersionError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(TrackVersionError::EmptyVersionName);
    }
    let count = trimmed.chars().count();
    if count > max_chars {
        return Err(TrackVersionError::NameTooLong {
            max_chars,
            actual_chars: count,
        });
    }
    Ok(trimmed.to_string())
}

fn normalize_index_key(name: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        name.to_lowercase()
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests;
