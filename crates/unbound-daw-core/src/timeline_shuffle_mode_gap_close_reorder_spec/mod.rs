use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShuffleMode {
    Disabled,
    Enabled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShuffleClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub label: String,
    pub start_samples: u64,
    pub length_samples: u64,
    pub locked: bool,
}

impl ShuffleClip {
    pub fn new(
        id: ClipId,
        track_id: TrackId,
        label: impl Into<String>,
        start_samples: u64,
        length_samples: u64,
        locked: bool,
    ) -> Self {
        Self {
            id,
            track_id,
            label: label.into(),
            start_samples,
            length_samples,
            locked,
        }
    }

    pub fn end_samples(&self) -> Result<u64, ShuffleSpecError> {
        self.start_samples.checked_add(self.length_samples).ok_or(
            ShuffleSpecError::PositionOverflow {
                clip_id: self.id,
                start_samples: self.start_samples,
                length_samples: self.length_samples,
            },
        )
    }

    pub fn contains_sample(&self, sample: u64) -> Result<bool, ShuffleSpecError> {
        let end = self.end_samples()?;
        Ok(sample >= self.start_samples && sample < end)
    }

    pub fn midpoint_samples(&self) -> u64 {
        self.start_samples.saturating_add(self.length_samples / 2)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShuffleTrack {
    pub id: TrackId,
    pub mode: ShuffleMode,
    pub clips: Vec<ShuffleClip>,
}

impl ShuffleTrack {
    pub fn new(id: TrackId, mode: ShuffleMode, clips: Vec<ShuffleClip>) -> Self {
        Self { id, mode, clips }
    }

    pub fn clip_index(&self, clip_id: ClipId) -> Option<usize> {
        self.clips.iter().position(|clip| clip.id == clip_id)
    }

    pub fn total_duration_samples(&self) -> Result<u64, ShuffleSpecError> {
        let mut max_end = 0_u64;
        for clip in &self.clips {
            let end = clip.end_samples()?;
            if end > max_end {
                max_end = end;
            }
        }
        Ok(max_end)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShuffleTimeline {
    pub tracks: BTreeMap<TrackId, ShuffleTrack>,
}

impl ShuffleTimeline {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn insert_track(&mut self, track: ShuffleTrack) -> Result<(), ShuffleSpecError> {
        let id = track.id;
        if self.tracks.contains_key(&id) {
            return Err(ShuffleSpecError::DuplicateTrack(id));
        }
        self.tracks.insert(id, track);
        Ok(())
    }

    pub fn track(&self, track_id: TrackId) -> Result<&ShuffleTrack, ShuffleSpecError> {
        self.tracks
            .get(&track_id)
            .ok_or(ShuffleSpecError::TrackNotFound(track_id))
    }

    pub fn track_mut(&mut self, track_id: TrackId) -> Result<&mut ShuffleTrack, ShuffleSpecError> {
        self.tracks
            .get_mut(&track_id)
            .ok_or(ShuffleSpecError::TrackNotFound(track_id))
    }
}

impl Default for ShuffleTimeline {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShuffleSpecError {
    EmptyTrackSet,
    TrackNotFound(TrackId),
    ClipNotFound {
        track_id: TrackId,
        clip_id: ClipId,
    },
    DuplicateTrack(TrackId),
    DuplicateClip(ClipId),
    CrossTrackClipMismatch {
        owner_track: TrackId,
        actual_track: TrackId,
        clip_id: ClipId,
    },
    ZeroLengthClip(ClipId),
    PositionOverflow {
        clip_id: ClipId,
        start_samples: u64,
        length_samples: u64,
    },
    LockedClipImmutable {
        track_id: TrackId,
        clip_id: ClipId,
    },
    ShuffleModeDisabled(TrackId),
    NonContiguousGap {
        track_id: TrackId,
        clip_id: ClipId,
        required_start: u64,
        actual_start: u64,
    },
    ClipOverlap {
        track_id: TrackId,
        previous_clip: ClipId,
        next_clip: ClipId,
        previous_end: u64,
        next_start: u64,
    },
    InvalidInsertIndex {
        track_id: TrackId,
        index: usize,
        max_index: usize,
    },
    UnrelatedTrackMutated {
        track_id: TrackId,
    },
    TrackSetChanged,
}

impl fmt::Display for ShuffleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackSet => write!(f, "时间线轨道集合为空"),
            Self::TrackNotFound(id) => write!(f, "未找到目标轨道 {}", id.0),
            Self::ClipNotFound { track_id, clip_id } => {
                write!(f, "轨道 {} 中未找到片段 {}", track_id.0, clip_id.0)
            }
            Self::DuplicateTrack(id) => write!(f, "存在重复轨道标识 {}", id.0),
            Self::DuplicateClip(id) => write!(f, "存在重复片段标识 {}", id.0),
            Self::CrossTrackClipMismatch {
                owner_track,
                actual_track,
                clip_id,
            } => write!(
                f,
                "片段 {} 归属轨道不匹配：所属轨道 {}，实际标记轨道 {}",
                clip_id.0, owner_track.0, actual_track.0
            ),
            Self::ZeroLengthClip(id) => write!(f, "片段 {} 长度必须大于零", id.0),
            Self::PositionOverflow {
                clip_id,
                start_samples,
                length_samples,
            } => write!(
                f,
                "片段 {} 时间范围溢出：起点 {}，长度 {}",
                clip_id.0, start_samples, length_samples
            ),
            Self::LockedClipImmutable { track_id, clip_id } => {
                write!(
                    f,
                    "轨道 {} 中的片段 {} 已锁定，禁止变更",
                    track_id.0, clip_id.0
                )
            }
            Self::ShuffleModeDisabled(id) => {
                write!(f, "轨道 {} 未启用 Shuffle 模式", id.0)
            }
            Self::NonContiguousGap {
                track_id,
                clip_id,
                required_start,
                actual_start,
            } => write!(
                f,
                "轨道 {} 片段 {} 存在未闭合空隙：应始于 {}，实际始于 {}",
                track_id.0, clip_id.0, required_start, actual_start
            ),
            Self::ClipOverlap {
                track_id,
                previous_clip,
                next_clip,
                previous_end,
                next_start,
            } => write!(
                f,
                "轨道 {} 片段 {} 与 {} 发生重叠：前片结束 {}，后片开始 {}",
                track_id.0, previous_clip.0, next_clip.0, previous_end, next_start
            ),
            Self::InvalidInsertIndex {
                track_id,
                index,
                max_index,
            } => write!(
                f,
                "轨道 {} 插队目标索引 {} 越界，最大允许索引为 {}",
                track_id.0, index, max_index
            ),
            Self::UnrelatedTrackMutated { track_id } => {
                write!(
                    f,
                    "非目标轨道 {} 状态被意外修改，违反轨间独立隔离约束",
                    track_id.0
                )
            }
            Self::TrackSetChanged => write!(f, "操作前后时间线轨道集合不一致"),
        }
    }
}

impl std::error::Error for ShuffleSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GapCloseReport {
    pub track_id: TrackId,
    pub removed_clip_id: ClipId,
    pub removed_length_samples: u64,
    pub shifted_clip_ids: Vec<ClipId>,
    pub new_total_duration_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderReport {
    pub track_id: TrackId,
    pub moved_clip_id: ClipId,
    pub from_index: usize,
    pub to_index: usize,
    pub affected_clip_ids: Vec<ClipId>,
    pub new_total_duration_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackIsolationSnapshot {
    entries: BTreeMap<TrackId, (ShuffleMode, Vec<(ClipId, u64, u64, bool)>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackIsolationReport {
    pub target_track_id: TrackId,
    pub verified_tracks: BTreeSet<TrackId>,
    pub unchanged_tracks: BTreeSet<TrackId>,
}

pub fn capture_isolation_snapshot(timeline: &ShuffleTimeline) -> TrackIsolationSnapshot {
    let mut entries = BTreeMap::new();
    for (&track_id, track) in &timeline.tracks {
        let clips = track
            .clips
            .iter()
            .map(|clip| {
                (
                    clip.id,
                    clip.start_samples,
                    clip.length_samples,
                    clip.locked,
                )
            })
            .collect();
        entries.insert(track_id, (track.mode, clips));
    }
    TrackIsolationSnapshot { entries }
}

pub fn verify_track_isolation(
    before: &TrackIsolationSnapshot,
    after: &ShuffleTimeline,
    target_track_id: TrackId,
) -> Result<TrackIsolationReport, ShuffleSpecError> {
    if before.entries.len() != after.tracks.len() {
        return Err(ShuffleSpecError::TrackSetChanged);
    }

    let mut verified_tracks = BTreeSet::new();
    let mut unchanged_tracks = BTreeSet::new();

    for (&track_id, (before_mode, before_clips)) in &before.entries {
        let track = after
            .tracks
            .get(&track_id)
            .ok_or(ShuffleSpecError::TrackSetChanged)?;
        verified_tracks.insert(track_id);

        if track_id == target_track_id {
            continue;
        }

        if track.mode != *before_mode || track.clips.len() != before_clips.len() {
            return Err(ShuffleSpecError::UnrelatedTrackMutated { track_id });
        }

        for (clip, before_item) in track.clips.iter().zip(before_clips.iter()) {
            let after_item = (
                clip.id,
                clip.start_samples,
                clip.length_samples,
                clip.locked,
            );
            if after_item != *before_item {
                return Err(ShuffleSpecError::UnrelatedTrackMutated { track_id });
            }
        }
        unchanged_tracks.insert(track_id);
    }

    Ok(TrackIsolationReport {
        target_track_id,
        verified_tracks,
        unchanged_tracks,
    })
}

pub fn validate_shuffle_track_contiguity(track: &ShuffleTrack) -> Result<u64, ShuffleSpecError> {
    let mut cursor = 0_u64;
    let mut previous_clip_id: Option<ClipId> = None;

    for clip in &track.clips {
        if clip.track_id != track.id {
            return Err(ShuffleSpecError::CrossTrackClipMismatch {
                owner_track: track.id,
                actual_track: clip.track_id,
                clip_id: clip.id,
            });
        }
        if clip.length_samples == 0 {
            return Err(ShuffleSpecError::ZeroLengthClip(clip.id));
        }

        let end = clip.end_samples()?;

        match track.mode {
            ShuffleMode::Enabled => {
                if clip.start_samples < cursor {
                    let prev_id = match previous_clip_id {
                        Some(id) => id,
                        None => clip.id,
                    };
                    return Err(ShuffleSpecError::ClipOverlap {
                        track_id: track.id,
                        previous_clip: prev_id,
                        next_clip: clip.id,
                        previous_end: cursor,
                        next_start: clip.start_samples,
                    });
                }
                if clip.start_samples > cursor {
                    return Err(ShuffleSpecError::NonContiguousGap {
                        track_id: track.id,
                        clip_id: clip.id,
                        required_start: cursor,
                        actual_start: clip.start_samples,
                    });
                }
            }
            ShuffleMode::Disabled => {
                if let Some(prev_id) = previous_clip_id
                    && clip.start_samples < cursor
                {
                    return Err(ShuffleSpecError::ClipOverlap {
                        track_id: track.id,
                        previous_clip: prev_id,
                        next_clip: clip.id,
                        previous_end: cursor,
                        next_start: clip.start_samples,
                    });
                }
            }
        }

        cursor = end;
        previous_clip_id = Some(clip.id);
    }

    Ok(cursor)
}

pub fn validate_timeline_integrity(timeline: &ShuffleTimeline) -> Result<(), ShuffleSpecError> {
    if timeline.tracks.is_empty() {
        return Err(ShuffleSpecError::EmptyTrackSet);
    }

    let mut seen_clips = BTreeSet::new();
    for (&track_id, track) in &timeline.tracks {
        if track.id != track_id {
            return Err(ShuffleSpecError::TrackNotFound(track_id));
        }
        for clip in &track.clips {
            if !seen_clips.insert(clip.id) {
                return Err(ShuffleSpecError::DuplicateClip(clip.id));
            }
        }
        validate_shuffle_track_contiguity(track)?;
    }

    Ok(())
}

pub fn compact_track_from_origin(track: &mut ShuffleTrack) -> Result<u64, ShuffleSpecError> {
    let mut cursor = 0_u64;
    for clip in &mut track.clips {
        if clip.track_id != track.id {
            return Err(ShuffleSpecError::CrossTrackClipMismatch {
                owner_track: track.id,
                actual_track: clip.track_id,
                clip_id: clip.id,
            });
        }
        if clip.length_samples == 0 {
            return Err(ShuffleSpecError::ZeroLengthClip(clip.id));
        }
        let next_cursor =
            cursor
                .checked_add(clip.length_samples)
                .ok_or(ShuffleSpecError::PositionOverflow {
                    clip_id: clip.id,
                    start_samples: cursor,
                    length_samples: clip.length_samples,
                })?;
        clip.start_samples = cursor;
        cursor = next_cursor;
    }
    Ok(cursor)
}

pub fn compute_insert_index_for_sample(
    track: &ShuffleTrack,
    drop_sample: u64,
) -> Result<usize, ShuffleSpecError> {
    if track.mode != ShuffleMode::Enabled {
        return Err(ShuffleSpecError::ShuffleModeDisabled(track.id));
    }
    validate_shuffle_track_contiguity(track)?;
    if track.clips.is_empty() {
        return Ok(0);
    }
    for (idx, clip) in track.clips.iter().enumerate() {
        if drop_sample < clip.midpoint_samples() {
            return Ok(idx);
        }
    }
    Ok(track.clips.len() - 1)
}

pub fn delete_clip_and_close_gap(
    timeline: &mut ShuffleTimeline,
    track_id: TrackId,
    clip_id: ClipId,
) -> Result<GapCloseReport, ShuffleSpecError> {
    validate_timeline_integrity(timeline)?;
    let before = capture_isolation_snapshot(timeline);

    let track = timeline.track_mut(track_id)?;
    if track.mode != ShuffleMode::Enabled {
        return Err(ShuffleSpecError::ShuffleModeDisabled(track_id));
    }

    let remove_index = track
        .clip_index(clip_id)
        .ok_or(ShuffleSpecError::ClipNotFound { track_id, clip_id })?;

    if track.clips[remove_index].locked {
        return Err(ShuffleSpecError::LockedClipImmutable { track_id, clip_id });
    }

    for clip in &track.clips[remove_index + 1..] {
        if clip.locked {
            return Err(ShuffleSpecError::LockedClipImmutable {
                track_id,
                clip_id: clip.id,
            });
        }
    }

    let removed = track.clips.remove(remove_index);
    let shifted_clip_ids = track.clips[remove_index..]
        .iter()
        .map(|clip| clip.id)
        .collect();
    let new_total_duration_samples = compact_track_from_origin(track)?;

    verify_track_isolation(&before, timeline, track_id)?;

    Ok(GapCloseReport {
        track_id,
        removed_clip_id: removed.id,
        removed_length_samples: removed.length_samples,
        shifted_clip_ids,
        new_total_duration_samples,
    })
}

pub fn reorder_clip_by_insert(
    timeline: &mut ShuffleTimeline,
    track_id: TrackId,
    clip_id: ClipId,
    target_index: usize,
) -> Result<ReorderReport, ShuffleSpecError> {
    validate_timeline_integrity(timeline)?;
    let before = capture_isolation_snapshot(timeline);

    let track = timeline.track_mut(track_id)?;
    if track.mode != ShuffleMode::Enabled {
        return Err(ShuffleSpecError::ShuffleModeDisabled(track_id));
    }
    if track.clips.is_empty() {
        return Err(ShuffleSpecError::ClipNotFound { track_id, clip_id });
    }

    let max_index = track.clips.len() - 1;
    if target_index > max_index {
        return Err(ShuffleSpecError::InvalidInsertIndex {
            track_id,
            index: target_index,
            max_index,
        });
    }

    let from_index = track
        .clip_index(clip_id)
        .ok_or(ShuffleSpecError::ClipNotFound { track_id, clip_id })?;

    let range_start = if from_index < target_index {
        from_index
    } else {
        target_index
    };
    let range_end = if from_index > target_index {
        from_index
    } else {
        target_index
    };

    for clip in &track.clips[range_start..=range_end] {
        if clip.locked {
            return Err(ShuffleSpecError::LockedClipImmutable {
                track_id,
                clip_id: clip.id,
            });
        }
    }

    let moved = track.clips.remove(from_index);
    track.clips.insert(target_index, moved);
    let affected_clip_ids = track.clips[range_start..=range_end]
        .iter()
        .map(|clip| clip.id)
        .collect();
    let new_total_duration_samples = compact_track_from_origin(track)?;

    verify_track_isolation(&before, timeline, track_id)?;

    Ok(ReorderReport {
        track_id,
        moved_clip_id: clip_id,
        from_index,
        to_index: target_index,
        affected_clip_ids,
        new_total_duration_samples,
    })
}

pub fn apply_batch_shuffle_deletes(
    timeline: &mut ShuffleTimeline,
    track_id: TrackId,
    clip_ids: &[ClipId],
) -> Result<Vec<GapCloseReport>, ShuffleSpecError> {
    validate_timeline_integrity(timeline)?;
    let before = capture_isolation_snapshot(timeline);
    let mut reports = Vec::with_capacity(clip_ids.len());

    for &clip_id in clip_ids {
        let report = delete_clip_and_close_gap(timeline, track_id, clip_id)?;
        reports.push(report);
    }

    verify_track_isolation(&before, timeline, track_id)?;
    Ok(reports)
}

#[cfg(test)]
mod tests;
