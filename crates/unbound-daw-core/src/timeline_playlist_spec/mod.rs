use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const MAX_PLAYLISTS_PER_TRACK: usize = 32;
pub const MAX_CLIPS_PER_PLAYLIST: usize = 2048;
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistClipSnapshot {
    pub clip_id: ClipId,
    pub source_id: u64,
    pub label: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_offset_ticks: u64,
    pub gain_milli_db: i32,
    pub muted: bool,
    pub locked: bool,
}

impl PlaylistClipSnapshot {
    pub fn end_tick(&self) -> Result<u64, PlaylistSpecError> {
        self.start_tick.checked_add(self.duration_ticks).ok_or(
            PlaylistSpecError::TimeRangeOverflow {
                clip_id: self.clip_id,
            },
        )
    }

    pub fn overlaps_window(
        &self,
        window_start: u64,
        window_end: u64,
    ) -> Result<bool, PlaylistSpecError> {
        let clip_end = self.end_tick()?;
        Ok(self.start_tick < window_end && clip_end > window_start)
    }

    pub fn has_same_timing(&self, other: &Self) -> bool {
        self.start_tick == other.start_tick
            && self.duration_ticks == other.duration_ticks
            && self.source_offset_ticks == other.source_offset_ticks
    }

    pub fn has_same_metadata(&self, other: &Self) -> bool {
        self.source_id == other.source_id
            && self.label == other.label
            && self.gain_milli_db == other.gain_milli_db
            && self.muted == other.muted
            && self.locked == other.locked
    }

    pub fn has_same_content(&self, other: &Self) -> bool {
        self.clip_id == other.clip_id
            && self.has_same_timing(other)
            && self.has_same_metadata(other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistVersionSnapshot {
    pub playlist_id: PlaylistId,
    pub parent_id: Option<PlaylistId>,
    pub label: String,
    pub pinned: bool,
    pub revision: u64,
    pub clips: BTreeMap<ClipId, PlaylistClipSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipDiffKind {
    Added,
    Removed,
    Moved,
    Trimmed,
    MovedAndTrimmed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffEntry {
    pub clip_id: ClipId,
    pub kind: ClipDiffKind,
    pub moved: bool,
    pub trimmed: bool,
    pub metadata_changed: bool,
    pub before: Option<PlaylistClipSnapshot>,
    pub after: Option<PlaylistClipSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDiffReport {
    pub base_id: PlaylistId,
    pub target_id: PlaylistId,
    pub entries: Vec<ClipDiffEntry>,
    pub added_count: usize,
    pub removed_count: usize,
    pub moved_count: usize,
    pub trimmed_count: usize,
    pub modified_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    BothModifiedSameEntity,
    ModifyDeleteConflict,
    BothAddedDifferentContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepActive,
    TakeCandidate,
    ForkNewBranch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflict {
    pub clip_id: ClipId,
    pub kind: ConflictKind,
    pub base_clip: Option<PlaylistClipSnapshot>,
    pub ours_clip: Option<PlaylistClipSnapshot>,
    pub theirs_clip: Option<PlaylistClipSnapshot>,
    pub suggested_resolution: ConflictResolution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeAnalysis {
    pub base_id: PlaylistId,
    pub ours_id: PlaylistId,
    pub theirs_id: PlaylistId,
    pub clean_additions: Vec<PlaylistClipSnapshot>,
    pub clean_removals: Vec<ClipId>,
    pub clean_updates: Vec<PlaylistClipSnapshot>,
    pub conflicts: Vec<MergeConflict>,
}

impl MergeAnalysis {
    pub fn has_conflicts(&self) -> bool {
        !self.conflicts.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistSpecError {
    EmptyLabel,
    ZeroDurationClip {
        clip_id: ClipId,
    },
    TimeRangeOverflow {
        clip_id: ClipId,
    },
    InvalidWindow {
        start: u64,
        end: u64,
    },
    PlaylistLimitExceeded {
        limit: usize,
    },
    ClipLimitExceeded {
        playlist_id: PlaylistId,
        limit: usize,
    },
    DuplicatePlaylistId {
        playlist_id: PlaylistId,
    },
    PlaylistNotFound {
        playlist_id: PlaylistId,
    },
    ClipNotFound {
        playlist_id: PlaylistId,
        clip_id: ClipId,
    },
    ClipIdMismatch {
        key: ClipId,
        value: ClipId,
    },
    CannotDeleteActivePlaylist {
        playlist_id: PlaylistId,
    },
    CannotDeletePinnedPlaylist {
        playlist_id: PlaylistId,
    },
    ActivePlaylistMissing {
        playlist_id: PlaylistId,
    },
    ParentPlaylistMissing {
        playlist_id: PlaylistId,
        parent_id: PlaylistId,
    },
    ParentCycleDetected {
        playlist_id: PlaylistId,
    },
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    JsonParse {
        offset: usize,
        detail: String,
    },
    JsonSchema {
        detail: String,
    },
}

impl fmt::Display for PlaylistSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "名称不能为空"),
            Self::ZeroDurationClip { clip_id } => {
                write!(f, "片段 {} 的时长必须大于 0", clip_id.0)
            }
            Self::TimeRangeOverflow { clip_id } => {
                write!(f, "片段 {} 的时间范围溢出", clip_id.0)
            }
            Self::InvalidWindow { start, end } => {
                write!(f, "时间窗口无效：起点 {} 必须小于终点 {}", start, end)
            }
            Self::PlaylistLimitExceeded { limit } => {
                write!(f, "单轨播放列表数量已达上限 {}", limit)
            }
            Self::ClipLimitExceeded { playlist_id, limit } => {
                write!(f, "播放列表 {} 的片段数量已达上限 {}", playlist_id.0, limit)
            }
            Self::DuplicatePlaylistId { playlist_id } => {
                write!(f, "播放列表标识 {} 已存在", playlist_id.0)
            }
            Self::PlaylistNotFound { playlist_id } => {
                write!(f, "未找到播放列表 {}", playlist_id.0)
            }
            Self::ClipNotFound {
                playlist_id,
                clip_id,
            } => {
                write!(f, "播放列表 {} 中未找到片段 {}", playlist_id.0, clip_id.0)
            }
            Self::ClipIdMismatch { key, value } => {
                write!(f, "片段映射键 {} 与片段标识 {} 不一致", key.0, value.0)
            }
            Self::CannotDeleteActivePlaylist { playlist_id } => {
                write!(f, "不能直接删除当前激活的播放列表 {}", playlist_id.0)
            }
            Self::CannotDeletePinnedPlaylist { playlist_id } => {
                write!(f, "不能直接删除已固定的播放列表快照 {}", playlist_id.0)
            }
            Self::ActivePlaylistMissing { playlist_id } => {
                write!(f, "当前激活的播放列表 {} 不存在", playlist_id.0)
            }
            Self::ParentPlaylistMissing {
                playlist_id,
                parent_id,
            } => {
                write!(
                    f,
                    "播放列表 {} 的父版本 {} 不存在",
                    playlist_id.0, parent_id.0
                )
            }
            Self::ParentCycleDetected { playlist_id } => {
                write!(f, "播放列表 {} 的父子链存在循环引用", playlist_id.0)
            }
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "不支持的数据结构版本 {}，当前仅支持版本 {}",
                    found, expected
                )
            }
            Self::JsonParse { offset, detail } => {
                write!(f, "JSON 解析失败（位置 {}）：{}", offset, detail)
            }
            Self::JsonSchema { detail } => {
                write!(f, "JSON 结构校验失败：{}", detail)
            }
        }
    }
}

impl Error for PlaylistSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaylistBank {
    track_id: TrackId,
    active_playlist_id: PlaylistId,
    playlists: BTreeMap<PlaylistId, PlaylistVersionSnapshot>,
}

impl TrackPlaylistBank {
    pub fn new(
        track_id: TrackId,
        initial_id: PlaylistId,
        initial_label: &str,
    ) -> Result<Self, PlaylistSpecError> {
        validate_label(initial_label)?;
        let snapshot = PlaylistVersionSnapshot {
            playlist_id: initial_id,
            parent_id: None,
            label: initial_label.to_string(),
            pinned: false,
            revision: 1,
            clips: BTreeMap::new(),
        };
        let mut playlists = BTreeMap::new();
        playlists.insert(initial_id, snapshot);
        Ok(Self {
            track_id,
            active_playlist_id: initial_id,
            playlists,
        })
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn active_playlist_id(&self) -> PlaylistId {
        self.active_playlist_id
    }

    pub fn playlist_count(&self) -> usize {
        self.playlists.len()
    }

    pub fn playlists(&self) -> &BTreeMap<PlaylistId, PlaylistVersionSnapshot> {
        &self.playlists
    }

    pub fn get_playlist(
        &self,
        playlist_id: PlaylistId,
    ) -> Result<&PlaylistVersionSnapshot, PlaylistSpecError> {
        self.playlists
            .get(&playlist_id)
            .ok_or(PlaylistSpecError::PlaylistNotFound { playlist_id })
    }

    pub fn active_playlist(&self) -> Result<&PlaylistVersionSnapshot, PlaylistSpecError> {
        self.playlists.get(&self.active_playlist_id).ok_or(
            PlaylistSpecError::ActivePlaylistMissing {
                playlist_id: self.active_playlist_id,
            },
        )
    }

    pub fn create_playlist(
        &mut self,
        playlist_id: PlaylistId,
        parent_id: Option<PlaylistId>,
        label: &str,
    ) -> Result<(), PlaylistSpecError> {
        validate_label(label)?;
        if self.playlists.len() >= MAX_PLAYLISTS_PER_TRACK {
            return Err(PlaylistSpecError::PlaylistLimitExceeded {
                limit: MAX_PLAYLISTS_PER_TRACK,
            });
        }
        if self.playlists.contains_key(&playlist_id) {
            return Err(PlaylistSpecError::DuplicatePlaylistId { playlist_id });
        }
        if let Some(pid) = parent_id
            && !self.playlists.contains_key(&pid)
        {
            return Err(PlaylistSpecError::ParentPlaylistMissing {
                playlist_id,
                parent_id: pid,
            });
        }
        let snapshot = PlaylistVersionSnapshot {
            playlist_id,
            parent_id,
            label: label.to_string(),
            pinned: false,
            revision: 1,
            clips: BTreeMap::new(),
        };
        self.playlists.insert(playlist_id, snapshot);
        Ok(())
    }

    pub fn duplicate_playlist(
        &mut self,
        source_id: PlaylistId,
        new_id: PlaylistId,
        new_label: &str,
    ) -> Result<(), PlaylistSpecError> {
        validate_label(new_label)?;
        if self.playlists.len() >= MAX_PLAYLISTS_PER_TRACK {
            return Err(PlaylistSpecError::PlaylistLimitExceeded {
                limit: MAX_PLAYLISTS_PER_TRACK,
            });
        }
        if self.playlists.contains_key(&new_id) {
            return Err(PlaylistSpecError::DuplicatePlaylistId {
                playlist_id: new_id,
            });
        }
        let source = self.get_playlist(source_id)?;
        let cloned = PlaylistVersionSnapshot {
            playlist_id: new_id,
            parent_id: Some(source_id),
            label: new_label.to_string(),
            pinned: false,
            revision: 1,
            clips: source.clips.clone(),
        };
        self.playlists.insert(new_id, cloned);
        Ok(())
    }

    pub fn switch_active(&mut self, playlist_id: PlaylistId) -> Result<(), PlaylistSpecError> {
        if !self.playlists.contains_key(&playlist_id) {
            return Err(PlaylistSpecError::PlaylistNotFound { playlist_id });
        }
        self.active_playlist_id = playlist_id;
        Ok(())
    }

    pub fn rename_playlist(
        &mut self,
        playlist_id: PlaylistId,
        new_label: &str,
    ) -> Result<(), PlaylistSpecError> {
        validate_label(new_label)?;
        let playlist = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or(PlaylistSpecError::PlaylistNotFound { playlist_id })?;
        playlist.label = new_label.to_string();
        playlist.revision = playlist.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_pinned(
        &mut self,
        playlist_id: PlaylistId,
        pinned: bool,
    ) -> Result<(), PlaylistSpecError> {
        let playlist = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or(PlaylistSpecError::PlaylistNotFound { playlist_id })?;
        playlist.pinned = pinned;
        playlist.revision = playlist.revision.saturating_add(1);
        Ok(())
    }

    pub fn delete_playlist(&mut self, playlist_id: PlaylistId) -> Result<(), PlaylistSpecError> {
        let target = self.get_playlist(playlist_id)?;
        if playlist_id == self.active_playlist_id {
            return Err(PlaylistSpecError::CannotDeleteActivePlaylist { playlist_id });
        }
        if target.pinned {
            return Err(PlaylistSpecError::CannotDeletePinnedPlaylist { playlist_id });
        }
        let target_parent = target.parent_id;
        self.playlists.remove(&playlist_id);
        for playlist in self.playlists.values_mut() {
            if playlist.parent_id == Some(playlist_id) {
                playlist.parent_id = target_parent;
            }
        }
        Ok(())
    }

    pub fn upsert_clip(
        &mut self,
        playlist_id: PlaylistId,
        clip: PlaylistClipSnapshot,
    ) -> Result<(), PlaylistSpecError> {
        validate_clip(&clip)?;
        let playlist = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or(PlaylistSpecError::PlaylistNotFound { playlist_id })?;
        if !playlist.clips.contains_key(&clip.clip_id)
            && playlist.clips.len() >= MAX_CLIPS_PER_PLAYLIST
        {
            return Err(PlaylistSpecError::ClipLimitExceeded {
                playlist_id,
                limit: MAX_CLIPS_PER_PLAYLIST,
            });
        }
        playlist.clips.insert(clip.clip_id, clip);
        playlist.revision = playlist.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(
        &mut self,
        playlist_id: PlaylistId,
        clip_id: ClipId,
    ) -> Result<PlaylistClipSnapshot, PlaylistSpecError> {
        let playlist = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or(PlaylistSpecError::PlaylistNotFound { playlist_id })?;
        let removed = playlist
            .clips
            .remove(&clip_id)
            .ok_or(PlaylistSpecError::ClipNotFound {
                playlist_id,
                clip_id,
            })?;
        playlist.revision = playlist.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn promote_window(
        &mut self,
        source_id: PlaylistId,
        target_id: PlaylistId,
        window_start: u64,
        window_end: u64,
    ) -> Result<usize, PlaylistSpecError> {
        if window_start >= window_end {
            return Err(PlaylistSpecError::InvalidWindow {
                start: window_start,
                end: window_end,
            });
        }
        let source_clips = self.get_playlist(source_id)?.clips.clone();
        let target_clips = self.get_playlist(target_id)?.clips.clone();
        let mut merged = BTreeMap::new();
        for (clip_id, clip) in target_clips {
            if !clip.overlaps_window(window_start, window_end)? {
                merged.insert(clip_id, clip);
            }
        }
        let mut promoted_count = 0usize;
        for (clip_id, clip) in source_clips {
            if clip.overlaps_window(window_start, window_end)? {
                merged.insert(clip_id, clip);
                promoted_count += 1;
            }
        }
        if merged.len() > MAX_CLIPS_PER_PLAYLIST {
            return Err(PlaylistSpecError::ClipLimitExceeded {
                playlist_id: target_id,
                limit: MAX_CLIPS_PER_PLAYLIST,
            });
        }
        let target =
            self.playlists
                .get_mut(&target_id)
                .ok_or(PlaylistSpecError::PlaylistNotFound {
                    playlist_id: target_id,
                })?;
        target.clips = merged;
        target.revision = target.revision.saturating_add(1);
        Ok(promoted_count)
    }

    pub fn diff(
        &self,
        base_id: PlaylistId,
        target_id: PlaylistId,
    ) -> Result<PlaylistDiffReport, PlaylistSpecError> {
        let base = self.get_playlist(base_id)?;
        let target = self.get_playlist(target_id)?;
        Ok(diff_playlists(base, target))
    }

    pub fn detect_merge_conflicts(
        &self,
        base_id: PlaylistId,
        ours_id: PlaylistId,
        theirs_id: PlaylistId,
    ) -> Result<MergeAnalysis, PlaylistSpecError> {
        let base = self.get_playlist(base_id)?;
        let ours = self.get_playlist(ours_id)?;
        let theirs = self.get_playlist(theirs_id)?;
        Ok(detect_merge_conflicts(base, ours, theirs))
    }

    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\"active_playlist_id\":");
        push_u64(&mut out, self.active_playlist_id.0);
        out.push_str(",\"playlists\":[");
        let mut first_playlist = true;
        for playlist in self.playlists.values() {
            if !first_playlist {
                out.push(',');
            }
            first_playlist = false;
            out.push_str("{\"clips\":[");
            let mut first_clip = true;
            for clip in playlist.clips.values() {
                if !first_clip {
                    out.push(',');
                }
                first_clip = false;
                write_clip_json(&mut out, clip);
            }
            out.push_str("],\"label\":");
            push_json_string(&mut out, &playlist.label);
            out.push_str(",\"parent_id\":");
            match playlist.parent_id {
                Some(pid) => push_u64(&mut out, pid.0),
                None => out.push_str("null"),
            }
            out.push_str(",\"pinned\":");
            out.push_str(if playlist.pinned { "true" } else { "false" });
            out.push_str(",\"playlist_id\":");
            push_u64(&mut out, playlist.playlist_id.0);
            out.push_str(",\"revision\":");
            push_u64(&mut out, playlist.revision);
            out.push('}');
        }
        out.push_str("],\"schema_version\":");
        push_u64(&mut out, u64::from(SCHEMA_VERSION));
        out.push_str(",\"track_id\":");
        push_u64(&mut out, self.track_id.0);
        out.push('}');
        out
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, PlaylistSpecError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_value()?;
        parser.skip_whitespace();
        if !parser.is_eof() {
            return Err(PlaylistSpecError::JsonParse {
                offset: parser.pos,
                detail: "根对象之后存在多余字符".to_string(),
            });
        }
        let obj = expect_object(value, "根节点必须是 JSON 对象")?;
        expect_exact_keys(
            &obj,
            &[
                "active_playlist_id",
                "playlists",
                "schema_version",
                "track_id",
            ],
            "根节点",
        )?;
        let schema_version_u64 = expect_u64(
            lookup_field(&obj, "schema_version", "根节点")?,
            "schema_version 必须是非负整数",
        )?;
        let schema_version =
            u32::try_from(schema_version_u64).map_err(|_| PlaylistSpecError::JsonSchema {
                detail: "schema_version 超出范围".to_string(),
            })?;
        if schema_version != SCHEMA_VERSION {
            return Err(PlaylistSpecError::UnsupportedSchemaVersion {
                found: schema_version,
                expected: SCHEMA_VERSION,
            });
        }
        let track_id = TrackId(expect_u64(
            lookup_field(&obj, "track_id", "根节点")?,
            "track_id 必须是非负整数",
        )?);
        let active_playlist_id = PlaylistId(expect_u64(
            lookup_field(&obj, "active_playlist_id", "根节点")?,
            "active_playlist_id 必须是非负整数",
        )?);
        let playlists_arr = expect_array(
            lookup_field(&obj, "playlists", "根节点")?,
            "playlists 必须是 JSON 数组",
        )?;
        if playlists_arr.len() > MAX_PLAYLISTS_PER_TRACK {
            return Err(PlaylistSpecError::PlaylistLimitExceeded {
                limit: MAX_PLAYLISTS_PER_TRACK,
            });
        }
        let mut playlists = BTreeMap::new();
        for item in playlists_arr {
            let playlist = parse_playlist_snapshot(item)?;
            if playlists.contains_key(&playlist.playlist_id) {
                return Err(PlaylistSpecError::DuplicatePlaylistId {
                    playlist_id: playlist.playlist_id,
                });
            }
            playlists.insert(playlist.playlist_id, playlist);
        }
        let bank = Self {
            track_id,
            active_playlist_id,
            playlists,
        };
        bank.validate_invariants()?;
        Ok(bank)
    }

    fn validate_invariants(&self) -> Result<(), PlaylistSpecError> {
        if !self.playlists.contains_key(&self.active_playlist_id) {
            return Err(PlaylistSpecError::ActivePlaylistMissing {
                playlist_id: self.active_playlist_id,
            });
        }
        for (playlist_id, playlist) in &self.playlists {
            if playlist.playlist_id != *playlist_id {
                return Err(PlaylistSpecError::JsonSchema {
                    detail: format!(
                        "播放列表映射键 {} 与内部标识 {} 不一致",
                        playlist_id.0, playlist.playlist_id.0
                    ),
                });
            }
            validate_label(&playlist.label)?;
            if playlist.clips.len() > MAX_CLIPS_PER_PLAYLIST {
                return Err(PlaylistSpecError::ClipLimitExceeded {
                    playlist_id: *playlist_id,
                    limit: MAX_CLIPS_PER_PLAYLIST,
                });
            }
            for (clip_key, clip) in &playlist.clips {
                if *clip_key != clip.clip_id {
                    return Err(PlaylistSpecError::ClipIdMismatch {
                        key: *clip_key,
                        value: clip.clip_id,
                    });
                }
                validate_clip(clip)?;
            }
            if let Some(parent_id) = playlist.parent_id
                && !self.playlists.contains_key(&parent_id)
            {
                return Err(PlaylistSpecError::ParentPlaylistMissing {
                    playlist_id: *playlist_id,
                    parent_id,
                });
            }
            let mut visited = BTreeSet::new();
            let mut cursor = Some(*playlist_id);
            while let Some(current) = cursor {
                if !visited.insert(current) {
                    return Err(PlaylistSpecError::ParentCycleDetected {
                        playlist_id: *playlist_id,
                    });
                }
                cursor = self.playlists.get(&current).and_then(|p| p.parent_id);
            }
        }
        Ok(())
    }
}

pub fn diff_playlists(
    base: &PlaylistVersionSnapshot,
    target: &PlaylistVersionSnapshot,
) -> PlaylistDiffReport {
    let mut ids = BTreeSet::new();
    for clip_id in base.clips.keys() {
        ids.insert(*clip_id);
    }
    for clip_id in target.clips.keys() {
        ids.insert(*clip_id);
    }
    let mut entries = Vec::new();
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut moved_count = 0usize;
    let mut trimmed_count = 0usize;
    let mut modified_count = 0usize;
    for clip_id in ids {
        match (base.clips.get(&clip_id), target.clips.get(&clip_id)) {
            (None, Some(after)) => {
                added_count += 1;
                entries.push(ClipDiffEntry {
                    clip_id,
                    kind: ClipDiffKind::Added,
                    moved: false,
                    trimmed: false,
                    metadata_changed: false,
                    before: None,
                    after: Some(after.clone()),
                });
            }
            (Some(before), None) => {
                removed_count += 1;
                entries.push(ClipDiffEntry {
                    clip_id,
                    kind: ClipDiffKind::Removed,
                    moved: false,
                    trimmed: false,
                    metadata_changed: false,
                    before: Some(before.clone()),
                    after: None,
                });
            }
            (Some(before), Some(after)) => {
                if before.has_same_content(after) {
                    continue;
                }
                let moved = before.start_tick != after.start_tick;
                let trimmed = before.duration_ticks != after.duration_ticks
                    || before.source_offset_ticks != after.source_offset_ticks;
                let metadata_changed = !before.has_same_metadata(after);
                let kind = match (moved, trimmed, metadata_changed) {
                    (true, false, false) => {
                        moved_count += 1;
                        ClipDiffKind::Moved
                    }
                    (false, true, false) => {
                        trimmed_count += 1;
                        ClipDiffKind::Trimmed
                    }
                    (true, true, false) => {
                        moved_count += 1;
                        trimmed_count += 1;
                        ClipDiffKind::MovedAndTrimmed
                    }
                    _ => {
                        modified_count += 1;
                        if moved {
                            moved_count += 1;
                        }
                        if trimmed {
                            trimmed_count += 1;
                        }
                        ClipDiffKind::Modified
                    }
                };
                entries.push(ClipDiffEntry {
                    clip_id,
                    kind,
                    moved,
                    trimmed,
                    metadata_changed,
                    before: Some(before.clone()),
                    after: Some(after.clone()),
                });
            }
            (None, None) => {}
        }
    }
    PlaylistDiffReport {
        base_id: base.playlist_id,
        target_id: target.playlist_id,
        entries,
        added_count,
        removed_count,
        moved_count,
        trimmed_count,
        modified_count,
    }
}

pub fn detect_merge_conflicts(
    base: &PlaylistVersionSnapshot,
    ours: &PlaylistVersionSnapshot,
    theirs: &PlaylistVersionSnapshot,
) -> MergeAnalysis {
    let mut ids = BTreeSet::new();
    for clip_id in base.clips.keys() {
        ids.insert(*clip_id);
    }
    for clip_id in ours.clips.keys() {
        ids.insert(*clip_id);
    }
    for clip_id in theirs.clips.keys() {
        ids.insert(*clip_id);
    }
    let mut clean_additions = Vec::new();
    let mut clean_removals = Vec::new();
    let mut clean_updates = Vec::new();
    let mut conflicts = Vec::new();
    for clip_id in ids {
        let base_clip = base.clips.get(&clip_id);
        let ours_clip = ours.clips.get(&clip_id);
        let theirs_clip = theirs.clips.get(&clip_id);
        match (base_clip, ours_clip, theirs_clip) {
            (None, None, Some(t)) => {
                clean_additions.push(t.clone());
            }
            (None, Some(o), Some(t)) if o != t => {
                conflicts.push(MergeConflict {
                    clip_id,
                    kind: ConflictKind::BothAddedDifferentContent,
                    base_clip: None,
                    ours_clip: Some(o.clone()),
                    theirs_clip: Some(t.clone()),
                    suggested_resolution: ConflictResolution::ForkNewBranch,
                });
            }
            (Some(b), Some(o), None) => {
                if o == b {
                    clean_removals.push(clip_id);
                } else {
                    conflicts.push(MergeConflict {
                        clip_id,
                        kind: ConflictKind::ModifyDeleteConflict,
                        base_clip: Some(b.clone()),
                        ours_clip: Some(o.clone()),
                        theirs_clip: None,
                        suggested_resolution: ConflictResolution::KeepActive,
                    });
                }
            }
            (Some(b), None, Some(t)) => {
                if t != b {
                    conflicts.push(MergeConflict {
                        clip_id,
                        kind: ConflictKind::ModifyDeleteConflict,
                        base_clip: Some(b.clone()),
                        ours_clip: None,
                        theirs_clip: Some(t.clone()),
                        suggested_resolution: ConflictResolution::TakeCandidate,
                    });
                }
            }
            (Some(b), Some(o), Some(t)) => {
                if o == t {
                    continue;
                }
                if o == b && t != b {
                    clean_updates.push(t.clone());
                } else if o != b && t != b {
                    conflicts.push(MergeConflict {
                        clip_id,
                        kind: ConflictKind::BothModifiedSameEntity,
                        base_clip: Some(b.clone()),
                        ours_clip: Some(o.clone()),
                        theirs_clip: Some(t.clone()),
                        suggested_resolution: ConflictResolution::ForkNewBranch,
                    });
                }
            }
            _ => {}
        }
    }
    MergeAnalysis {
        base_id: base.playlist_id,
        ours_id: ours.playlist_id,
        theirs_id: theirs.playlist_id,
        clean_additions,
        clean_removals,
        clean_updates,
        conflicts,
    }
}

fn validate_label(label: &str) -> Result<(), PlaylistSpecError> {
    if label.trim().is_empty() {
        return Err(PlaylistSpecError::EmptyLabel);
    }
    Ok(())
}

fn validate_clip(clip: &PlaylistClipSnapshot) -> Result<(), PlaylistSpecError> {
    validate_label(&clip.label)?;
    if clip.duration_ticks == 0 {
        return Err(PlaylistSpecError::ZeroDurationClip {
            clip_id: clip.clip_id,
        });
    }
    let _ = clip.end_tick()?;
    Ok(())
}

fn write_clip_json(out: &mut String, clip: &PlaylistClipSnapshot) {
    out.push_str("{\"clip_id\":");
    push_u64(out, clip.clip_id.0);
    out.push_str(",\"duration_ticks\":");
    push_u64(out, clip.duration_ticks);
    out.push_str(",\"gain_milli_db\":");
    push_i32(out, clip.gain_milli_db);
    out.push_str(",\"label\":");
    push_json_string(out, &clip.label);
    out.push_str(",\"locked\":");
    out.push_str(if clip.locked { "true" } else { "false" });
    out.push_str(",\"muted\":");
    out.push_str(if clip.muted { "true" } else { "false" });
    out.push_str(",\"source_id\":");
    push_u64(out, clip.source_id);
    out.push_str(",\"source_offset_ticks\":");
    push_u64(out, clip.source_offset_ticks);
    out.push_str(",\"start_tick\":");
    push_u64(out, clip.start_tick);
    out.push('}');
}

fn push_u64(out: &mut String, value: u64) {
    out.push_str(&value.to_string());
}

fn push_i32(out: &mut String, value: i32) {
    out.push_str(&value.to_string());
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsonValue {
    Null,
    Bool(bool),
    Integer(i128),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, PlaylistSpecError> {
        self.skip_whitespace();
        let b = self.peek().ok_or_else(|| PlaylistSpecError::JsonParse {
            offset: self.pos,
            detail: "意外到达输入末尾".to_string(),
        })?;
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.parse_literal("true", JsonValue::Bool(true)),
            b'f' => self.parse_literal("false", JsonValue::Bool(false)),
            b'n' => self.parse_literal("null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_integer(),
            _ => Err(PlaylistSpecError::JsonParse {
                offset: self.pos,
                detail: format!("无法识别的字符 '{}'", b as char),
            }),
        }
    }

    fn parse_literal(
        &mut self,
        literal: &str,
        value: JsonValue,
    ) -> Result<JsonValue, PlaylistSpecError> {
        if self.input[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(PlaylistSpecError::JsonParse {
                offset: self.pos,
                detail: format!("期望字面量 {}", literal),
            })
        }
    }

    fn parse_integer(&mut self) -> Result<JsonValue, PlaylistSpecError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digits_start {
            return Err(PlaylistSpecError::JsonParse {
                offset: start,
                detail: "数字格式无效".to_string(),
            });
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(PlaylistSpecError::JsonParse {
                offset: self.pos,
                detail: "仅支持整数字段".to_string(),
            });
        }
        let slice = &self.input[start..self.pos];
        let parsed = slice
            .parse::<i128>()
            .map_err(|_| PlaylistSpecError::JsonParse {
                offset: start,
                detail: "整数超出解析范围".to_string(),
            })?;
        Ok(JsonValue::Integer(parsed))
    }

    fn parse_string(&mut self) -> Result<String, PlaylistSpecError> {
        let start = self.pos;
        self.pos += 1;
        let mut out = String::new();
        while !self.is_eof() {
            let rest = &self.input[self.pos..];
            let ch = rest
                .chars()
                .next()
                .ok_or_else(|| PlaylistSpecError::JsonParse {
                    offset: self.pos,
                    detail: "字符串编码无效".to_string(),
                })?;
            self.pos += ch.len_utf8();
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc_rest = &self.input[self.pos..];
                    let esc =
                        esc_rest
                            .chars()
                            .next()
                            .ok_or_else(|| PlaylistSpecError::JsonParse {
                                offset: self.pos,
                                detail: "字符串转义未结束".to_string(),
                            })?;
                    self.pos += esc.len_utf8();
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'b' => out.push('\u{08}'),
                        'f' => out.push('\u{0C}'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            let decoded = char::from_u32(code).ok_or_else(|| {
                                PlaylistSpecError::JsonParse {
                                    offset: self.pos,
                                    detail: "无效的 Unicode 转义字符".to_string(),
                                }
                            })?;
                            out.push(decoded);
                        }
                        _ => {
                            return Err(PlaylistSpecError::JsonParse {
                                offset: self.pos,
                                detail: format!("不支持的转义字符 '\\{}'", esc),
                            });
                        }
                    }
                }
                c if (c as u32) < 0x20 => {
                    return Err(PlaylistSpecError::JsonParse {
                        offset: self.pos,
                        detail: "字符串中不允许未转义的控制字符".to_string(),
                    });
                }
                c => out.push(c),
            }
        }
        Err(PlaylistSpecError::JsonParse {
            offset: start,
            detail: "字符串未闭合".to_string(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u32, PlaylistSpecError> {
        let start = self.pos;
        if self.pos + 4 > self.bytes.len() {
            return Err(PlaylistSpecError::JsonParse {
                offset: start,
                detail: "Unicode 转义长度不足".to_string(),
            });
        }
        let hex = &self.input[start..start + 4];
        self.pos += 4;
        u32::from_str_radix(hex, 16).map_err(|_| PlaylistSpecError::JsonParse {
            offset: start,
            detail: "Unicode 转义不是有效十六进制数".to_string(),
        })
    }

    fn parse_array(&mut self) -> Result<JsonValue, PlaylistSpecError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => {
                    return Err(PlaylistSpecError::JsonParse {
                        offset: self.pos,
                        detail: "数组元素后期望 ',' 或 ']'".to_string(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, PlaylistSpecError> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(PlaylistSpecError::JsonParse {
                    offset: self.pos,
                    detail: "对象键必须是字符串".to_string(),
                });
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(PlaylistSpecError::JsonParse {
                    offset: self.pos,
                    detail: "对象键后期望 ':'".to_string(),
                });
            }
            self.pos += 1;
            let value = self.parse_value()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(PlaylistSpecError::JsonParse {
                    offset: self.pos,
                    detail: format!("对象存在重复键 '{}'", key),
                });
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(PlaylistSpecError::JsonParse {
                        offset: self.pos,
                        detail: "对象字段后期望 ',' 或 '}'".to_string(),
                    });
                }
            }
        }
    }
}

fn parse_playlist_snapshot(value: JsonValue) -> Result<PlaylistVersionSnapshot, PlaylistSpecError> {
    let obj = expect_object(value, "播放列表条目必须是 JSON 对象")?;
    expect_exact_keys(
        &obj,
        &[
            "clips",
            "label",
            "parent_id",
            "pinned",
            "playlist_id",
            "revision",
        ],
        "播放列表条目",
    )?;
    let playlist_id = PlaylistId(expect_u64(
        lookup_field(&obj, "playlist_id", "播放列表条目")?,
        "playlist_id 必须是非负整数",
    )?);
    let parent_id = match lookup_field(&obj, "parent_id", "播放列表条目")? {
        JsonValue::Null => None,
        other => Some(PlaylistId(expect_u64(
            other,
            "parent_id 必须是非负整数或 null",
        )?)),
    };
    let label = expect_string(
        lookup_field(&obj, "label", "播放列表条目")?,
        "label 必须是字符串",
    )?;
    let pinned = expect_bool(
        lookup_field(&obj, "pinned", "播放列表条目")?,
        "pinned 必须是布尔值",
    )?;
    let revision = expect_u64(
        lookup_field(&obj, "revision", "播放列表条目")?,
        "revision 必须是非负整数",
    )?;
    let clips_arr = expect_array(
        lookup_field(&obj, "clips", "播放列表条目")?,
        "clips 必须是 JSON 数组",
    )?;
    if clips_arr.len() > MAX_CLIPS_PER_PLAYLIST {
        return Err(PlaylistSpecError::ClipLimitExceeded {
            playlist_id,
            limit: MAX_CLIPS_PER_PLAYLIST,
        });
    }
    let mut clips = BTreeMap::new();
    for item in clips_arr {
        let clip = parse_clip_snapshot(item)?;
        if clips.contains_key(&clip.clip_id) {
            return Err(PlaylistSpecError::JsonSchema {
                detail: format!(
                    "播放列表 {} 中存在重复片段标识 {}",
                    playlist_id.0, clip.clip_id.0
                ),
            });
        }
        clips.insert(clip.clip_id, clip);
    }
    Ok(PlaylistVersionSnapshot {
        playlist_id,
        parent_id,
        label,
        pinned,
        revision,
        clips,
    })
}

fn parse_clip_snapshot(value: JsonValue) -> Result<PlaylistClipSnapshot, PlaylistSpecError> {
    let obj = expect_object(value, "片段条目必须是 JSON 对象")?;
    expect_exact_keys(
        &obj,
        &[
            "clip_id",
            "duration_ticks",
            "gain_milli_db",
            "label",
            "locked",
            "muted",
            "source_id",
            "source_offset_ticks",
            "start_tick",
        ],
        "片段条目",
    )?;
    let clip_id = ClipId(expect_u64(
        lookup_field(&obj, "clip_id", "片段条目")?,
        "clip_id 必须是非负整数",
    )?);
    let source_id = expect_u64(
        lookup_field(&obj, "source_id", "片段条目")?,
        "source_id 必须是非负整数",
    )?;
    let label = expect_string(
        lookup_field(&obj, "label", "片段条目")?,
        "label 必须是字符串",
    )?;
    let start_tick = expect_u64(
        lookup_field(&obj, "start_tick", "片段条目")?,
        "start_tick 必须是非负整数",
    )?;
    let duration_ticks = expect_u64(
        lookup_field(&obj, "duration_ticks", "片段条目")?,
        "duration_ticks 必须是非负整数",
    )?;
    let source_offset_ticks = expect_u64(
        lookup_field(&obj, "source_offset_ticks", "片段条目")?,
        "source_offset_ticks 必须是非负整数",
    )?;
    let gain_milli_db = expect_i32(
        lookup_field(&obj, "gain_milli_db", "片段条目")?,
        "gain_milli_db 必须是 32 位整数",
    )?;
    let muted = expect_bool(
        lookup_field(&obj, "muted", "片段条目")?,
        "muted 必须是布尔值",
    )?;
    let locked = expect_bool(
        lookup_field(&obj, "locked", "片段条目")?,
        "locked 必须是布尔值",
    )?;
    Ok(PlaylistClipSnapshot {
        clip_id,
        source_id,
        label,
        start_tick,
        duration_ticks,
        source_offset_ticks,
        gain_milli_db,
        muted,
        locked,
    })
}

fn expect_object(
    value: JsonValue,
    detail: &str,
) -> Result<BTreeMap<String, JsonValue>, PlaylistSpecError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn expect_array(value: &JsonValue, detail: &str) -> Result<Vec<JsonValue>, PlaylistSpecError> {
    match value {
        JsonValue::Array(items) => Ok(items.clone()),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn expect_string(value: &JsonValue, detail: &str) -> Result<String, PlaylistSpecError> {
    match value {
        JsonValue::Str(s) => Ok(s.clone()),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn expect_bool(value: &JsonValue, detail: &str) -> Result<bool, PlaylistSpecError> {
    match value {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn expect_u64(value: &JsonValue, detail: &str) -> Result<u64, PlaylistSpecError> {
    match value {
        JsonValue::Integer(n) => u64::try_from(*n).map_err(|_| PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn expect_i32(value: &JsonValue, detail: &str) -> Result<i32, PlaylistSpecError> {
    match value {
        JsonValue::Integer(n) => i32::try_from(*n).map_err(|_| PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
        _ => Err(PlaylistSpecError::JsonSchema {
            detail: detail.to_string(),
        }),
    }
}

fn lookup_field<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
    context: &str,
) -> Result<&'a JsonValue, PlaylistSpecError> {
    obj.get(key).ok_or_else(|| PlaylistSpecError::JsonSchema {
        detail: format!("{} 缺少必需字段 '{}'", context, key),
    })
}

fn expect_exact_keys(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    context: &str,
) -> Result<(), PlaylistSpecError> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(PlaylistSpecError::JsonSchema {
                detail: format!("{} 包含未知字段 '{}'", context, key),
            });
        }
    }
    for req in allowed {
        if !obj.contains_key(*req) {
            return Err(PlaylistSpecError::JsonSchema {
                detail: format!("{} 缺少必需字段 '{}'", context, req),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
