use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SamplePos(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleLen(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleDelta(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseLockMode {
    StrictLocked,
    TransientAnchored,
    FollowLeadOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimEdge {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditGroupError {
    InvalidGroupName,
    EmptyGroup,
    GroupNotFound(EditGroupId),
    GroupAlreadyExists(EditGroupId),
    LeadTrackNotInGroup {
        group_id: EditGroupId,
        lead_track: TrackId,
    },
    TrackAlreadyInOtherGroup {
        track_id: TrackId,
        existing_group: EditGroupId,
    },
    TrackNotInGroup {
        group_id: EditGroupId,
        track_id: TrackId,
    },
    ClipNotFound(ClipId),
    DuplicateClipId(ClipId),
    InvalidClipRange {
        clip_id: ClipId,
        start: SamplePos,
        len: SampleLen,
    },
    ClipOverlap {
        track_id: TrackId,
        first_clip: ClipId,
        second_clip: ClipId,
    },
    MissingSliceOnTrack {
        group_id: EditGroupId,
        track_id: TrackId,
        slice_id: SliceId,
    },
    SlicePointOutOfBounds {
        group_id: EditGroupId,
        cut_pos: SamplePos,
    },
    SliceCoverageIncomplete {
        group_id: EditGroupId,
        cut_pos: SamplePos,
        missing_tracks: Vec<TrackId>,
    },
    OffsetOverflow {
        clip_id: ClipId,
    },
    OffsetBelowZero {
        clip_id: ClipId,
        target_start: i64,
    },
    PhaseTearDetected {
        group_id: EditGroupId,
        track_id: TrackId,
        drift_samples: u64,
        max_drift_samples: u64,
    },
    SingleTrackBypassForbidden {
        group_id: EditGroupId,
        track_id: TrackId,
        mode: PhaseLockMode,
    },
    SnapshotNotFound(SnapshotId),
    MissingBaselineAnchor {
        group_id: EditGroupId,
        slice_id: SliceId,
    },
}

impl fmt::Display for EditGroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGroupName => write!(f, "编辑组名称不能为空"),
            Self::EmptyGroup => write!(f, "相位锁定编辑组至少需要包含一条轨道"),
            Self::GroupNotFound(id) => write!(f, "未找到编号为 {} 的相位锁定编辑组", id.0),
            Self::GroupAlreadyExists(id) => write!(f, "编辑组编号 {} 已存在", id.0),
            Self::LeadTrackNotInGroup {
                group_id,
                lead_track,
            } => write!(
                f,
                "引导轨 {} 不在编辑组 {} 的成员轨道集合内",
                lead_track.0, group_id.0
            ),
            Self::TrackAlreadyInOtherGroup {
                track_id,
                existing_group,
            } => write!(
                f,
                "轨道 {} 已锁定在编辑组 {} 中，禁止跨组重复绑定",
                track_id.0, existing_group.0
            ),
            Self::TrackNotInGroup { group_id, track_id } => {
                write!(f, "轨道 {} 不属于编辑组 {}", track_id.0, group_id.0)
            }
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {} 的片段", id.0),
            Self::DuplicateClipId(id) => write!(f, "片段编号 {} 重复注册", id.0),
            Self::InvalidClipRange {
                clip_id,
                start,
                len,
            } => write!(
                f,
                "片段 {} 时间区间非法（起点 {}，长度 {}）",
                clip_id.0, start.0, len.0
            ),
            Self::ClipOverlap {
                track_id,
                first_clip,
                second_clip,
            } => write!(
                f,
                "轨道 {} 上片段 {} 与片段 {} 时间区间重叠",
                track_id.0, first_clip.0, second_clip.0
            ),
            Self::MissingSliceOnTrack {
                group_id,
                track_id,
                slice_id,
            } => write!(
                f,
                "编辑组 {} 中轨道 {} 缺少切片 {} 对应片段",
                group_id.0, track_id.0, slice_id.0
            ),
            Self::SlicePointOutOfBounds { group_id, cut_pos } => {
                write!(
                    f,
                    "编辑组 {} 在采样位置 {} 处没有可切割的受锁片段",
                    group_id.0, cut_pos.0
                )
            }
            Self::SliceCoverageIncomplete {
                group_id,
                cut_pos,
                missing_tracks,
            } => write!(
                f,
                "编辑组 {} 在采样位置 {} 处覆盖不完整，缺少 {} 条轨道的片段",
                group_id.0,
                cut_pos.0,
                missing_tracks.len()
            ),
            Self::OffsetOverflow { clip_id } => {
                write!(f, "片段 {} 位移或长度计算发生整数溢出", clip_id.0)
            }
            Self::OffsetBelowZero {
                clip_id,
                target_start,
            } => write!(f, "片段 {} 计算后起点 {} 小于零", clip_id.0, target_start),
            Self::PhaseTearDetected {
                group_id,
                track_id,
                drift_samples,
                max_drift_samples,
            } => write!(
                f,
                "编辑组 {} 中轨道 {} 发生相位撕裂（偏移 {} 采样，容差 {} 采样）",
                group_id.0, track_id.0, drift_samples, max_drift_samples
            ),
            Self::SingleTrackBypassForbidden {
                group_id,
                track_id,
                mode,
            } => write!(
                f,
                "编辑组 {}（模式 {:?}）禁止绕过同步锁单独修改轨道 {}",
                group_id.0, mode, track_id.0
            ),
            Self::SnapshotNotFound(id) => write!(f, "未找到编号为 {} 的编辑组快照", id.0),
            Self::MissingBaselineAnchor { group_id, slice_id } => write!(
                f,
                "编辑组 {} 中切片 {} 尚未建立相位基准锚点",
                group_id.0, slice_id.0
            ),
        }
    }
}

impl std::error::Error for EditGroupError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub slice_id: SliceId,
    pub start: SamplePos,
    pub len: SampleLen,
    pub source_offset: u64,
    pub label: String,
}

impl GroupClip {
    pub fn end(&self) -> Result<SamplePos, EditGroupError> {
        let len_i64 = i64::try_from(self.len.0)
            .map_err(|_| EditGroupError::OffsetOverflow { clip_id: self.id })?;
        let end_pos = self
            .start
            .0
            .checked_add(len_i64)
            .ok_or(EditGroupError::OffsetOverflow { clip_id: self.id })?;
        Ok(SamplePos(end_pos))
    }

    pub fn contains_strict(&self, pos: SamplePos) -> Result<bool, EditGroupError> {
        let end = self.end()?;
        Ok(pos.0 > self.start.0 && pos.0 < end.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroupConfig {
    pub id: EditGroupId,
    pub name: String,
    pub mode: PhaseLockMode,
    pub lead_track: TrackId,
    pub max_drift_samples: u64,
    pub require_all_tracks_covered: bool,
    pub tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceEntry {
    pub track_id: TrackId,
    pub original_clip_id: ClipId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub left_len: SampleLen,
    pub right_len: SampleLen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlicePlan {
    pub group_id: EditGroupId,
    pub cut_pos: SamplePos,
    pub new_slice_id: SliceId,
    pub entries: Vec<SliceEntry>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveEntry {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub old_start: SamplePos,
    pub new_start: SamplePos,
    pub old_len: SampleLen,
    pub new_len: SampleLen,
    pub old_source_offset: u64,
    pub new_source_offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePlan {
    pub group_id: EditGroupId,
    pub slice_id: SliceId,
    pub delta: SampleDelta,
    pub entries: Vec<MoveEntry>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseTearReport {
    pub group_id: EditGroupId,
    pub slice_id: SliceId,
    pub lead_track: TrackId,
    pub max_observed_drift: u64,
    pub tolerated_drift: u64,
    pub torn_tracks: BTreeMap<TrackId, i64>,
    pub is_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSnapshot {
    pub id: SnapshotId,
    pub group_id: EditGroupId,
    pub clips: BTreeMap<ClipId, GroupClip>,
    pub track_clips: BTreeMap<TrackId, BTreeSet<ClipId>>,
    pub anchors: BTreeMap<SliceId, BTreeMap<TrackId, i64>>,
    pub next_clip_id: u64,
    pub next_slice_id: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PhaseLockedEditGroupEngine {
    groups: BTreeMap<EditGroupId, EditGroupConfig>,
    track_to_group: BTreeMap<TrackId, EditGroupId>,
    clips: BTreeMap<ClipId, GroupClip>,
    track_clips: BTreeMap<TrackId, BTreeSet<ClipId>>,
    anchors: BTreeMap<EditGroupId, BTreeMap<SliceId, BTreeMap<TrackId, i64>>>,
    snapshots: BTreeMap<SnapshotId, GroupSnapshot>,
    next_clip_id: u64,
    next_slice_id: u64,
    next_snapshot_id: u64,
    revision: u64,
}

impl PhaseLockedEditGroupEngine {
    pub fn new() -> Self {
        Self {
            groups: BTreeMap::new(),
            track_to_group: BTreeMap::new(),
            clips: BTreeMap::new(),
            track_clips: BTreeMap::new(),
            anchors: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            next_clip_id: 1000,
            next_slice_id: 1000,
            next_snapshot_id: 1,
            revision: 0,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn group_config(&self, group_id: EditGroupId) -> Option<&EditGroupConfig> {
        self.groups.get(&group_id)
    }

    pub fn group_for_track(&self, track_id: TrackId) -> Option<EditGroupId> {
        self.track_to_group.get(&track_id).copied()
    }

    pub fn clip(&self, clip_id: ClipId) -> Option<&GroupClip> {
        self.clips.get(&clip_id)
    }

    pub fn clips_on_track(&self, track_id: TrackId) -> Vec<GroupClip> {
        let Some(ids) = self.track_clips.get(&track_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for id in ids {
            if let Some(clip) = self.clips.get(id) {
                out.push(clip.clone());
            }
        }
        out.sort_by_key(|c| (c.start.0, c.id.0));
        out
    }

    pub fn create_group(&mut self, config: EditGroupConfig) -> Result<(), EditGroupError> {
        if config.name.trim().is_empty() {
            return Err(EditGroupError::InvalidGroupName);
        }
        if config.tracks.is_empty() {
            return Err(EditGroupError::EmptyGroup);
        }
        if self.groups.contains_key(&config.id) {
            return Err(EditGroupError::GroupAlreadyExists(config.id));
        }
        if !config.tracks.contains(&config.lead_track) {
            return Err(EditGroupError::LeadTrackNotInGroup {
                group_id: config.id,
                lead_track: config.lead_track,
            });
        }
        for track_id in &config.tracks {
            if let Some(existing_group) = self.track_to_group.get(track_id) {
                return Err(EditGroupError::TrackAlreadyInOtherGroup {
                    track_id: *track_id,
                    existing_group: *existing_group,
                });
            }
        }
        for track_id in &config.tracks {
            self.track_to_group.insert(*track_id, config.id);
        }
        self.anchors.insert(config.id, BTreeMap::new());
        self.groups.insert(config.id, config);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn disband_group(&mut self, group_id: EditGroupId) -> Result<(), EditGroupError> {
        let config = self
            .groups
            .remove(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?;
        for track_id in &config.tracks {
            self.track_to_group.remove(track_id);
        }
        self.anchors.remove(&group_id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_clip(&mut self, clip: GroupClip) -> Result<(), EditGroupError> {
        if self.clips.contains_key(&clip.id) {
            return Err(EditGroupError::DuplicateClipId(clip.id));
        }
        if clip.start.0 < 0 || clip.len.0 == 0 {
            return Err(EditGroupError::InvalidClipRange {
                clip_id: clip.id,
                start: clip.start,
                len: clip.len,
            });
        }
        let new_end = clip.end()?;
        let existing_ids = self
            .track_clips
            .get(&clip.track_id)
            .cloned()
            .unwrap_or_default();
        for existing_id in existing_ids {
            if let Some(existing) = self.clips.get(&existing_id) {
                let existing_end = existing.end()?;
                if intervals_overlap(clip.start.0, new_end.0, existing.start.0, existing_end.0) {
                    return Err(EditGroupError::ClipOverlap {
                        track_id: clip.track_id,
                        first_clip: existing.id,
                        second_clip: clip.id,
                    });
                }
            }
        }
        self.next_clip_id = self.next_clip_id.max(clip.id.0.saturating_add(1));
        self.next_slice_id = self.next_slice_id.max(clip.slice_id.0.saturating_add(1));
        self.track_clips
            .entry(clip.track_id)
            .or_default()
            .insert(clip.id);
        self.clips.insert(clip.id, clip);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn capture_phase_baseline(
        &mut self,
        group_id: EditGroupId,
        slice_id: SliceId,
    ) -> Result<(), EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?;
        let lead_clip = self.find_clip_by_track_and_slice(group_id, config.lead_track, slice_id)?;
        let mut baseline = BTreeMap::new();
        for track_id in &config.tracks {
            let clip = self.find_clip_by_track_and_slice(group_id, *track_id, slice_id)?;
            let rel = clip
                .start
                .0
                .checked_sub(lead_clip.start.0)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            baseline.insert(*track_id, rel);
        }
        self.anchors
            .entry(group_id)
            .or_default()
            .insert(slice_id, baseline);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn verify_phase_alignment(
        &self,
        group_id: EditGroupId,
        slice_id: SliceId,
    ) -> Result<PhaseTearReport, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?;
        let baseline = self
            .anchors
            .get(&group_id)
            .and_then(|m| m.get(&slice_id))
            .ok_or(EditGroupError::MissingBaselineAnchor { group_id, slice_id })?;
        let lead_clip = self.find_clip_by_track_and_slice(group_id, config.lead_track, slice_id)?;
        let mut max_observed_drift = 0_u64;
        let mut torn_tracks = BTreeMap::new();
        for track_id in &config.tracks {
            let clip = self.find_clip_by_track_and_slice(group_id, *track_id, slice_id)?;
            let actual_rel = clip
                .start
                .0
                .checked_sub(lead_clip.start.0)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let expected_rel = baseline.get(track_id).copied().unwrap_or(0);
            let diff = actual_rel
                .checked_sub(expected_rel)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let abs_diff = diff.unsigned_abs();
            if abs_diff > max_observed_drift {
                max_observed_drift = abs_diff;
            }
            if abs_diff > config.max_drift_samples {
                torn_tracks.insert(*track_id, diff);
            }
        }
        Ok(PhaseTearReport {
            group_id,
            slice_id,
            lead_track: config.lead_track,
            max_observed_drift,
            tolerated_drift: config.max_drift_samples,
            is_aligned: torn_tracks.is_empty(),
            torn_tracks,
        })
    }

    pub fn sync_slice_group(
        &mut self,
        group_id: EditGroupId,
        cut_pos: SamplePos,
    ) -> Result<SlicePlan, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?
            .clone();

        let mut matched: Vec<GroupClip> = Vec::new();
        let mut missing_tracks: Vec<TrackId> = Vec::new();

        for track_id in &config.tracks {
            let mut found = None;
            if let Some(ids) = self.track_clips.get(track_id) {
                for id in ids {
                    if let Some(clip) = self.clips.get(id)
                        && clip.contains_strict(cut_pos)?
                    {
                        found = Some(clip.clone());
                        break;
                    }
                }
            }
            match found {
                Some(clip) => matched.push(clip),
                None => missing_tracks.push(*track_id),
            }
        }

        if matched.is_empty() {
            return Err(EditGroupError::SlicePointOutOfBounds { group_id, cut_pos });
        }
        if config.require_all_tracks_covered && !missing_tracks.is_empty() {
            return Err(EditGroupError::SliceCoverageIncomplete {
                group_id,
                cut_pos,
                missing_tracks,
            });
        }

        let new_slice_id = SliceId(self.next_slice_id);
        self.next_slice_id = self.next_slice_id.saturating_add(1);

        let mut entries = Vec::new();
        let mut right_baseline_source: BTreeMap<TrackId, i64> = BTreeMap::new();
        let mut lead_right_start = cut_pos.0;

        for clip in matched {
            let left_len_i64 = cut_pos
                .0
                .checked_sub(clip.start.0)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let left_len = u64::try_from(left_len_i64)
                .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let right_len = clip
                .len
                .0
                .checked_sub(left_len)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            if left_len == 0 || right_len == 0 {
                return Err(EditGroupError::SlicePointOutOfBounds { group_id, cut_pos });
            }

            let right_clip_id = ClipId(self.next_clip_id);
            self.next_clip_id = self.next_clip_id.saturating_add(1);

            let right_source_offset = clip
                .source_offset
                .checked_add(left_len)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;

            if let Some(existing_left) = self.clips.get_mut(&clip.id) {
                existing_left.len = SampleLen(left_len);
            }

            let right_clip = GroupClip {
                id: right_clip_id,
                track_id: clip.track_id,
                slice_id: new_slice_id,
                start: cut_pos,
                len: SampleLen(right_len),
                source_offset: right_source_offset,
                label: clip.label.clone(),
            };
            if clip.track_id == config.lead_track {
                lead_right_start = right_clip.start.0;
            }
            right_baseline_source.insert(clip.track_id, right_clip.start.0);

            self.track_clips
                .entry(clip.track_id)
                .or_default()
                .insert(right_clip_id);
            self.clips.insert(right_clip_id, right_clip);

            entries.push(SliceEntry {
                track_id: clip.track_id,
                original_clip_id: clip.id,
                left_clip_id: clip.id,
                right_clip_id,
                left_len: SampleLen(left_len),
                right_len: SampleLen(right_len),
            });
        }

        if right_baseline_source.len() == config.tracks.len() {
            let mut normalized = BTreeMap::new();
            for (track_id, pos) in right_baseline_source {
                normalized.insert(track_id, pos.saturating_sub(lead_right_start));
            }
            self.anchors
                .entry(group_id)
                .or_default()
                .insert(new_slice_id, normalized);
        }

        self.revision = self.revision.saturating_add(1);
        Ok(SlicePlan {
            group_id,
            cut_pos,
            new_slice_id,
            entries,
            revision: self.revision,
        })
    }

    pub fn sync_move_group(
        &mut self,
        group_id: EditGroupId,
        slice_id: SliceId,
        delta: SampleDelta,
    ) -> Result<MovePlan, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?
            .clone();

        let mut planned: Vec<MoveEntry> = Vec::new();
        let mut target_clips: BTreeMap<ClipId, (TrackId, i64, i64)> = BTreeMap::new();

        for track_id in &config.tracks {
            let clip = self.find_clip_by_track_and_slice(group_id, *track_id, slice_id)?;
            let new_start_i64 = clip
                .start
                .0
                .checked_add(delta.0)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            if new_start_i64 < 0 {
                return Err(EditGroupError::OffsetBelowZero {
                    clip_id: clip.id,
                    target_start: new_start_i64,
                });
            }
            let len_i64 = i64::try_from(clip.len.0)
                .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let new_end_i64 = new_start_i64
                .checked_add(len_i64)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            target_clips.insert(clip.id, (*track_id, new_start_i64, new_end_i64));
            planned.push(MoveEntry {
                track_id: *track_id,
                clip_id: clip.id,
                old_start: clip.start,
                new_start: SamplePos(new_start_i64),
                old_len: clip.len,
                new_len: clip.len,
                old_source_offset: clip.source_offset,
                new_source_offset: clip.source_offset,
            });
        }

        self.validate_no_collisions_after_edit(&target_clips)?;

        for entry in &planned {
            if let Some(clip) = self.clips.get_mut(&entry.clip_id) {
                clip.start = entry.new_start;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(MovePlan {
            group_id,
            slice_id,
            delta,
            entries: planned,
            revision: self.revision,
        })
    }

    pub fn sync_trim_group(
        &mut self,
        group_id: EditGroupId,
        slice_id: SliceId,
        edge: TrimEdge,
        delta: SampleDelta,
    ) -> Result<MovePlan, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?
            .clone();

        let mut planned: Vec<MoveEntry> = Vec::new();
        let mut target_clips: BTreeMap<ClipId, (TrackId, i64, i64)> = BTreeMap::new();

        for track_id in &config.tracks {
            let clip = self.find_clip_by_track_and_slice(group_id, *track_id, slice_id)?;
            let (new_start_i64, new_len_u64, new_source_offset) = match edge {
                TrimEdge::Start => {
                    let candidate_start = clip
                        .start
                        .0
                        .checked_add(delta.0)
                        .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    if candidate_start < 0 {
                        return Err(EditGroupError::OffsetBelowZero {
                            clip_id: clip.id,
                            target_start: candidate_start,
                        });
                    }
                    let old_len_i64 = i64::try_from(clip.len.0)
                        .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    let candidate_len_i64 = old_len_i64
                        .checked_sub(delta.0)
                        .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    if candidate_len_i64 <= 0 {
                        return Err(EditGroupError::InvalidClipRange {
                            clip_id: clip.id,
                            start: SamplePos(candidate_start),
                            len: SampleLen(0),
                        });
                    }
                    let candidate_len = u64::try_from(candidate_len_i64)
                        .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    let candidate_source = if delta.0 >= 0 {
                        let d = u64::try_from(delta.0)
                            .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                        clip.source_offset
                            .checked_add(d)
                            .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?
                    } else {
                        let d = delta.0.unsigned_abs();
                        clip.source_offset.checked_sub(d).ok_or(
                            EditGroupError::OffsetBelowZero {
                                clip_id: clip.id,
                                target_start: candidate_start,
                            },
                        )?
                    };
                    (candidate_start, candidate_len, candidate_source)
                }
                TrimEdge::End => {
                    let old_len_i64 = i64::try_from(clip.len.0)
                        .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    let candidate_len_i64 = old_len_i64
                        .checked_add(delta.0)
                        .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    if candidate_len_i64 <= 0 {
                        return Err(EditGroupError::InvalidClipRange {
                            clip_id: clip.id,
                            start: clip.start,
                            len: SampleLen(0),
                        });
                    }
                    let candidate_len = u64::try_from(candidate_len_i64)
                        .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
                    (clip.start.0, candidate_len, clip.source_offset)
                }
            };

            let len_i64 = i64::try_from(new_len_u64)
                .map_err(|_| EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            let new_end_i64 = new_start_i64
                .checked_add(len_i64)
                .ok_or(EditGroupError::OffsetOverflow { clip_id: clip.id })?;
            target_clips.insert(clip.id, (*track_id, new_start_i64, new_end_i64));
            planned.push(MoveEntry {
                track_id: *track_id,
                clip_id: clip.id,
                old_start: clip.start,
                new_start: SamplePos(new_start_i64),
                old_len: clip.len,
                new_len: SampleLen(new_len_u64),
                old_source_offset: clip.source_offset,
                new_source_offset,
            });
        }

        self.validate_no_collisions_after_edit(&target_clips)?;

        for entry in &planned {
            if let Some(clip) = self.clips.get_mut(&entry.clip_id) {
                clip.start = entry.new_start;
                clip.len = entry.new_len;
                clip.source_offset = entry.new_source_offset;
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(MovePlan {
            group_id,
            slice_id,
            delta,
            entries: planned,
            revision: self.revision,
        })
    }

    pub fn attempt_single_track_move(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        delta: SampleDelta,
    ) -> Result<(), EditGroupError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(EditGroupError::ClipNotFound(clip_id))?
            .clone();
        if clip.track_id != track_id {
            return Err(EditGroupError::ClipNotFound(clip_id));
        }

        if let Some(group_id) = self.track_to_group.get(&track_id).copied() {
            let config = self
                .groups
                .get(&group_id)
                .ok_or(EditGroupError::GroupNotFound(group_id))?
                .clone();
            match config.mode {
                PhaseLockMode::StrictLocked => {
                    return Err(EditGroupError::SingleTrackBypassForbidden {
                        group_id,
                        track_id,
                        mode: config.mode,
                    });
                }
                PhaseLockMode::FollowLeadOnly => {
                    if track_id != config.lead_track {
                        return Err(EditGroupError::SingleTrackBypassForbidden {
                            group_id,
                            track_id,
                            mode: config.mode,
                        });
                    }
                    let slice_id = clip.slice_id;
                    self.sync_move_group(group_id, slice_id, delta)?;
                    return Ok(());
                }
                PhaseLockMode::TransientAnchored => {
                    let drift = delta.0.unsigned_abs();
                    if drift > config.max_drift_samples {
                        return Err(EditGroupError::PhaseTearDetected {
                            group_id,
                            track_id,
                            drift_samples: drift,
                            max_drift_samples: config.max_drift_samples,
                        });
                    }
                    let new_start_i64 = clip
                        .start
                        .0
                        .checked_add(delta.0)
                        .ok_or(EditGroupError::OffsetOverflow { clip_id })?;
                    if new_start_i64 < 0 {
                        return Err(EditGroupError::OffsetBelowZero {
                            clip_id,
                            target_start: new_start_i64,
                        });
                    }
                    let len_i64 = i64::try_from(clip.len.0)
                        .map_err(|_| EditGroupError::OffsetOverflow { clip_id })?;
                    let new_end_i64 = new_start_i64
                        .checked_add(len_i64)
                        .ok_or(EditGroupError::OffsetOverflow { clip_id })?;

                    let mut target = BTreeMap::new();
                    target.insert(clip_id, (track_id, new_start_i64, new_end_i64));
                    self.validate_no_collisions_after_edit(&target)?;

                    let old_start = clip.start;
                    if let Some(c) = self.clips.get_mut(&clip_id) {
                        c.start = SamplePos(new_start_i64);
                    }
                    if let Some(report_anchors) = self
                        .anchors
                        .get(&group_id)
                        .and_then(|m| m.get(&clip.slice_id))
                        && !report_anchors.is_empty()
                    {
                        let report = self.verify_phase_alignment(group_id, clip.slice_id)?;
                        if !report.is_aligned {
                            if let Some(c) = self.clips.get_mut(&clip_id) {
                                c.start = old_start;
                            }
                            return Err(EditGroupError::PhaseTearDetected {
                                group_id,
                                track_id,
                                drift_samples: report.max_observed_drift,
                                max_drift_samples: config.max_drift_samples,
                            });
                        }
                    }
                    self.revision = self.revision.saturating_add(1);
                    return Ok(());
                }
            }
        }

        let new_start_i64 = clip
            .start
            .0
            .checked_add(delta.0)
            .ok_or(EditGroupError::OffsetOverflow { clip_id })?;
        if new_start_i64 < 0 {
            return Err(EditGroupError::OffsetBelowZero {
                clip_id,
                target_start: new_start_i64,
            });
        }
        let len_i64 =
            i64::try_from(clip.len.0).map_err(|_| EditGroupError::OffsetOverflow { clip_id })?;
        let new_end_i64 = new_start_i64
            .checked_add(len_i64)
            .ok_or(EditGroupError::OffsetOverflow { clip_id })?;
        let mut target = BTreeMap::new();
        target.insert(clip_id, (track_id, new_start_i64, new_end_i64));
        self.validate_no_collisions_after_edit(&target)?;
        if let Some(c) = self.clips.get_mut(&clip_id) {
            c.start = SamplePos(new_start_i64);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn create_snapshot(&mut self, group_id: EditGroupId) -> Result<SnapshotId, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?;
        let mut group_clips = BTreeMap::new();
        let mut group_track_clips = BTreeMap::new();
        for track_id in &config.tracks {
            let ids = self.track_clips.get(track_id).cloned().unwrap_or_default();
            for id in &ids {
                if let Some(c) = self.clips.get(id) {
                    group_clips.insert(*id, c.clone());
                }
            }
            group_track_clips.insert(*track_id, ids);
        }
        let group_anchors = self.anchors.get(&group_id).cloned().unwrap_or_default();
        let snapshot_id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let snapshot = GroupSnapshot {
            id: snapshot_id,
            group_id,
            clips: group_clips,
            track_clips: group_track_clips,
            anchors: group_anchors,
            next_clip_id: self.next_clip_id,
            next_slice_id: self.next_slice_id,
            revision: self.revision,
        };
        self.snapshots.insert(snapshot_id, snapshot);
        Ok(snapshot_id)
    }

    pub fn rollback_snapshot(&mut self, snapshot_id: SnapshotId) -> Result<(), EditGroupError> {
        let snapshot = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(EditGroupError::SnapshotNotFound(snapshot_id))?;
        let config = self
            .groups
            .get(&snapshot.group_id)
            .ok_or(EditGroupError::GroupNotFound(snapshot.group_id))?
            .clone();
        for track_id in &config.tracks {
            if let Some(existing_ids) = self.track_clips.remove(track_id) {
                for id in existing_ids {
                    self.clips.remove(&id);
                }
            }
        }
        for (track_id, ids) in snapshot.track_clips {
            self.track_clips.insert(track_id, ids);
        }
        for (clip_id, clip) in snapshot.clips {
            self.clips.insert(clip_id, clip);
        }
        self.anchors.insert(snapshot.group_id, snapshot.anchors);
        self.next_clip_id = snapshot.next_clip_id;
        self.next_slice_id = snapshot.next_slice_id;
        self.revision = snapshot.revision;
        Ok(())
    }

    fn find_clip_by_track_and_slice(
        &self,
        group_id: EditGroupId,
        track_id: TrackId,
        slice_id: SliceId,
    ) -> Result<GroupClip, EditGroupError> {
        let config = self
            .groups
            .get(&group_id)
            .ok_or(EditGroupError::GroupNotFound(group_id))?;
        if !config.tracks.contains(&track_id) {
            return Err(EditGroupError::TrackNotInGroup { group_id, track_id });
        }
        if let Some(ids) = self.track_clips.get(&track_id) {
            for id in ids {
                if let Some(clip) = self.clips.get(id)
                    && clip.slice_id == slice_id
                {
                    return Ok(clip.clone());
                }
            }
        }
        Err(EditGroupError::MissingSliceOnTrack {
            group_id,
            track_id,
            slice_id,
        })
    }

    fn validate_no_collisions_after_edit(
        &self,
        edits: &BTreeMap<ClipId, (TrackId, i64, i64)>,
    ) -> Result<(), EditGroupError> {
        let mut affected_tracks = BTreeSet::new();
        for (track_id, _, _) in edits.values() {
            affected_tracks.insert(*track_id);
        }
        for track_id in affected_tracks {
            let mut spans: Vec<(i64, i64, ClipId)> = Vec::new();
            if let Some(ids) = self.track_clips.get(&track_id) {
                for id in ids {
                    if let Some((_, start, end)) = edits.get(id) {
                        spans.push((*start, *end, *id));
                    } else if let Some(clip) = self.clips.get(id) {
                        let end = clip.end()?.0;
                        spans.push((clip.start.0, end, *id));
                    }
                }
            }
            spans.sort_by_key(|item| (item.0, item.2.0));
            let mut idx = 1;
            while idx < spans.len() {
                let prev = spans[idx - 1];
                let curr = spans[idx];
                if intervals_overlap(prev.0, prev.1, curr.0, curr.1) {
                    return Err(EditGroupError::ClipOverlap {
                        track_id,
                        first_clip: prev.2,
                        second_clip: curr.2,
                    });
                }
                idx += 1;
            }
        }
        Ok(())
    }
}

fn intervals_overlap(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> bool {
    a_start < b_end && b_start < a_end
}

#[cfg(test)]
mod tests;
