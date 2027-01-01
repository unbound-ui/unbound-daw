use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaSourceId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditMode {
    Overwrite,
    RippleSingleTrack,
    RippleAllTracks,
    Slip,
    Slide,
    Shuffle,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CrossfadePolicy {
    pub default_duration_ticks: u64,
    pub max_duration_ticks: u64,
    pub default_curve: CrossfadeCurve,
    pub preserve_existing_on_edit: bool,
    pub auto_create_on_overlap: bool,
}

impl Default for CrossfadePolicy {
    fn default() -> Self {
        Self {
            default_duration_ticks: 120,
            max_duration_ticks: 2400,
            default_curve: CrossfadeCurve::EqualPower,
            preserve_existing_on_edit: true,
            auto_create_on_overlap: true,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapMode {
    Off,
    GridOnly,
    BoundariesOnly,
    GridAndBoundaries,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SnapConfig {
    pub mode: SnapMode,
    pub grid_interval_ticks: u64,
    pub magnetic_threshold_ticks: u64,
    pub snap_to_markers: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            mode: SnapMode::GridAndBoundaries,
            grid_interval_ticks: 480,
            magnetic_threshold_ticks: 60,
            snap_to_markers: true,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapKind {
    None,
    Grid,
    ClipStart(ClipId),
    ClipEnd(ClipId),
    Marker(MarkerId),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SnapResult {
    pub original_ticks: u64,
    pub snapped_ticks: u64,
    pub distance_ticks: u64,
    pub kind: SnapKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSpec {
    pub id: ClipId,
    pub track_id: TrackId,
    pub source_id: MediaSourceId,
    pub start_ticks: u64,
    pub duration_ticks: u64,
    pub source_offset_ticks: u64,
    pub source_total_ticks: u64,
    pub locked: bool,
}

impl ClipSpec {
    pub fn end_ticks(&self) -> Result<u64, EditError> {
        self.start_ticks
            .checked_add(self.duration_ticks)
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: format!("片段 {} 的时间线结束位置发生整数溢出", self.id.0),
            })
    }

    pub fn source_end_ticks(&self) -> Result<u64, EditError> {
        self.source_offset_ticks
            .checked_add(self.duration_ticks)
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: format!("片段 {} 的源媒体结束偏移发生整数溢出", self.id.0),
            })
    }

    pub fn validate(&self) -> Result<(), EditError> {
        if self.duration_ticks == 0 {
            return Err(EditError::InvalidDuration {
                message: format!("片段 {} 的时长必须大于 0", self.id.0),
            });
        }
        if self.source_total_ticks == 0 {
            return Err(EditError::SourceOffsetOutOfBounds {
                clip_id: self.id,
                message: format!("片段 {} 的源媒体总时长必须大于 0", self.id.0),
            });
        }
        let _ = self.end_ticks()?;
        let source_end = self.source_end_ticks()?;
        if source_end > self.source_total_ticks {
            return Err(EditError::SourceOffsetOutOfBounds {
                clip_id: self.id,
                message: format!(
                    "片段 {} 的源媒体范围 [{}..{}] 超出源总时长 {}",
                    self.id.0, self.source_offset_ticks, source_end, self.source_total_ticks
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub locked: bool,
    pub shuffle_anchored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub position_ticks: u64,
    pub label: String,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrossfadeKey {
    pub track_id: TrackId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossfadeSpec {
    pub track_id: TrackId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub start_ticks: u64,
    pub duration_ticks: u64,
    pub curve: CrossfadeCurve,
    pub preserved: bool,
}

impl CrossfadeSpec {
    pub fn key(&self) -> CrossfadeKey {
        CrossfadeKey {
            track_id: self.track_id,
            left_clip_id: self.left_clip_id,
            right_clip_id: self.right_clip_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    TrackNotFound {
        track_id: TrackId,
        message: String,
    },
    DuplicateTrackId {
        track_id: TrackId,
        message: String,
    },
    ClipNotFound {
        clip_id: ClipId,
        message: String,
    },
    DuplicateClipId {
        clip_id: ClipId,
        message: String,
    },
    DuplicateMarkerId {
        marker_id: MarkerId,
        message: String,
    },
    LockedTrackConflict {
        track_id: TrackId,
        message: String,
    },
    LockedClipConflict {
        clip_id: ClipId,
        track_id: TrackId,
        message: String,
    },
    InvalidDuration {
        message: String,
    },
    SourceOffsetOutOfBounds {
        clip_id: ClipId,
        message: String,
    },
    ArithmeticOverflow {
        message: String,
    },
    InvalidSlideNeighbor {
        clip_id: ClipId,
        message: String,
    },
    InvalidShuffleTarget {
        track_id: TrackId,
        target_index: usize,
        message: String,
    },
    InvalidCrossfade {
        message: String,
    },
    InvariantViolation {
        message: String,
    },
    HistoryEmpty {
        message: String,
    },
    RollbackVerificationFailed {
        message: String,
    },
}

impl EditError {
    pub fn message(&self) -> &str {
        match self {
            Self::TrackNotFound { message, .. }
            | Self::DuplicateTrackId { message, .. }
            | Self::ClipNotFound { message, .. }
            | Self::DuplicateClipId { message, .. }
            | Self::DuplicateMarkerId { message, .. }
            | Self::LockedTrackConflict { message, .. }
            | Self::LockedClipConflict { message, .. }
            | Self::InvalidDuration { message }
            | Self::SourceOffsetOutOfBounds { message, .. }
            | Self::ArithmeticOverflow { message }
            | Self::InvalidSlideNeighbor { message, .. }
            | Self::InvalidShuffleTarget { message, .. }
            | Self::InvalidCrossfade { message }
            | Self::InvariantViolation { message }
            | Self::HistoryEmpty { message }
            | Self::RollbackVerificationFailed { message } => message,
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for EditError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineState {
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub clips: BTreeMap<ClipId, ClipSpec>,
    pub markers: BTreeMap<MarkerId, TimelineMarker>,
    pub crossfades: BTreeMap<CrossfadeKey, CrossfadeSpec>,
    pub snap_config: SnapConfig,
    pub crossfade_policy: CrossfadePolicy,
}

impl TimelineState {
    pub fn new(snap_config: SnapConfig, crossfade_policy: CrossfadePolicy) -> Self {
        Self {
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            crossfades: BTreeMap::new(),
            snap_config,
            crossfade_policy,
        }
    }

    pub fn add_track(&mut self, track: TrackSpec) -> Result<(), EditError> {
        if self.tracks.contains_key(&track.id) {
            return Err(EditError::DuplicateTrackId {
                track_id: track.id,
                message: format!("轨道 {} 已存在，拒绝重复添加", track.id.0),
            });
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), EditError> {
        if self.markers.contains_key(&marker.id) {
            return Err(EditError::DuplicateMarkerId {
                marker_id: marker.id,
                message: format!("标记 {} 已存在，拒绝重复添加", marker.id.0),
            });
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn insert_initial_clip(&mut self, clip: ClipSpec) -> Result<(), EditError> {
        clip.validate()?;
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(EditError::TrackNotFound {
                track_id: clip.track_id,
                message: format!("目标轨道 {} 不存在", clip.track_id.0),
            });
        }
        if self.clips.contains_key(&clip.id) {
            return Err(EditError::DuplicateClipId {
                clip_id: clip.id,
                message: format!("片段 {} 标识冲突，拒绝插入", clip.id.0),
            });
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn set_track_locked(&mut self, track_id: TrackId, locked: bool) -> Result<(), EditError> {
        match self.tracks.get_mut(&track_id) {
            Some(track) => {
                track.locked = locked;
                Ok(())
            }
            None => Err(EditError::TrackNotFound {
                track_id,
                message: format!("目标轨道 {} 不存在，无法修改锁定状态", track_id.0),
            }),
        }
    }

    pub fn set_clip_locked(&mut self, clip_id: ClipId, locked: bool) -> Result<(), EditError> {
        match self.clips.get_mut(&clip_id) {
            Some(clip) => {
                clip.locked = locked;
                Ok(())
            }
            None => Err(EditError::ClipNotFound {
                clip_id,
                message: format!("目标片段 {} 不存在，无法修改锁定状态", clip_id.0),
            }),
        }
    }

    pub fn track_clips_sorted(&self, track_id: TrackId) -> Vec<ClipSpec> {
        let mut list: Vec<ClipSpec> = self
            .clips
            .values()
            .filter(|clip| clip.track_id == track_id)
            .cloned()
            .collect();
        list.sort_by_key(|clip| (clip.start_ticks, clip.id));
        list
    }

    pub fn validate_invariants(&self) -> Result<(), EditError> {
        for (key, track) in &self.tracks {
            if *key != track.id {
                return Err(EditError::InvariantViolation {
                    message: format!("轨道索引键 {} 与轨道标识 {} 不一致", key.0, track.id.0),
                });
            }
        }
        for (key, marker) in &self.markers {
            if *key != marker.id {
                return Err(EditError::InvariantViolation {
                    message: format!("标记索引键 {} 与标记标识 {} 不一致", key.0, marker.id.0),
                });
            }
        }
        let mut seen_clip_ids = BTreeSet::new();
        for (key, clip) in &self.clips {
            if *key != clip.id {
                return Err(EditError::InvariantViolation {
                    message: format!("片段索引键 {} 与片段标识 {} 不一致", key.0, clip.id.0),
                });
            }
            if !seen_clip_ids.insert(clip.id) {
                return Err(EditError::DuplicateClipId {
                    clip_id: clip.id,
                    message: format!("检测到重复的片段标识 {}", clip.id.0),
                });
            }
            if !self.tracks.contains_key(&clip.track_id) {
                return Err(EditError::InvariantViolation {
                    message: format!("片段 {} 引用了不存在的轨道 {}", clip.id.0, clip.track_id.0),
                });
            }
            clip.validate()?;
        }
        for (key, cf) in &self.crossfades {
            if *key != cf.key() {
                return Err(EditError::InvariantViolation {
                    message: "交叉淡入淡出索引键与记录内容不一致".to_string(),
                });
            }
            if cf.duration_ticks == 0 {
                return Err(EditError::InvalidCrossfade {
                    message: "交叉淡入淡出时长必须大于 0".to_string(),
                });
            }
            if cf.left_clip_id == cf.right_clip_id {
                return Err(EditError::InvalidCrossfade {
                    message: format!("片段 {} 不能与自身建立交叉淡入淡出", cf.left_clip_id.0),
                });
            }
            let left = match self.clips.get(&cf.left_clip_id) {
                Some(clip) => clip,
                None => {
                    return Err(EditError::InvalidCrossfade {
                        message: format!("交叉淡入淡出引用的左侧片段 {} 不存在", cf.left_clip_id.0),
                    });
                }
            };
            let right = match self.clips.get(&cf.right_clip_id) {
                Some(clip) => clip,
                None => {
                    return Err(EditError::InvalidCrossfade {
                        message: format!(
                            "交叉淡入淡出引用的右侧片段 {} 不存在",
                            cf.right_clip_id.0
                        ),
                    });
                }
            };
            if left.track_id != cf.track_id || right.track_id != cf.track_id {
                return Err(EditError::InvalidCrossfade {
                    message: format!("交叉淡入淡出的左右片段必须位于同一轨道 {}", cf.track_id.0),
                });
            }
            if left.start_ticks > right.start_ticks {
                return Err(EditError::InvalidCrossfade {
                    message: format!(
                        "交叉淡入淡出的左侧片段 {} 起始位置晚于右侧片段 {}",
                        left.id.0, right.id.0
                    ),
                });
            }
            let left_end = left.end_ticks()?;
            if right.start_ticks > left_end {
                return Err(EditError::InvalidCrossfade {
                    message: format!(
                        "交叉淡入淡出的片段 {} 与 {} 之间存在空隙，无法维持淡化",
                        left.id.0, right.id.0
                    ),
                });
            }
            if cf.duration_ticks > left.duration_ticks || cf.duration_ticks > right.duration_ticks {
                return Err(EditError::InvalidCrossfade {
                    message: format!(
                        "交叉淡入淡出时长 {} 超过相邻片段 {} 或 {} 的有效时长",
                        cf.duration_ticks, left.id.0, right.id.0
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h: u64 = 14_695_981_039_346_656_037;
        for track in self.tracks.values() {
            h = fnv_mix_u64(h, 1);
            h = fnv_mix_u64(h, track.id.0);
            h = fnv_mix_bytes(h, track.name.as_bytes());
            h = fnv_mix_u64(h, u64::from(track.locked));
            h = fnv_mix_u64(h, u64::from(track.shuffle_anchored));
        }
        for clip in self.clips.values() {
            h = fnv_mix_u64(h, 2);
            h = fnv_mix_u64(h, clip.id.0);
            h = fnv_mix_u64(h, clip.track_id.0);
            h = fnv_mix_u64(h, clip.source_id.0);
            h = fnv_mix_u64(h, clip.start_ticks);
            h = fnv_mix_u64(h, clip.duration_ticks);
            h = fnv_mix_u64(h, clip.source_offset_ticks);
            h = fnv_mix_u64(h, clip.source_total_ticks);
            h = fnv_mix_u64(h, u64::from(clip.locked));
        }
        for marker in self.markers.values() {
            h = fnv_mix_u64(h, 3);
            h = fnv_mix_u64(h, marker.id.0);
            h = fnv_mix_u64(h, marker.position_ticks);
            h = fnv_mix_bytes(h, marker.label.as_bytes());
        }
        for cf in self.crossfades.values() {
            h = fnv_mix_u64(h, 4);
            h = fnv_mix_u64(h, cf.track_id.0);
            h = fnv_mix_u64(h, cf.left_clip_id.0);
            h = fnv_mix_u64(h, cf.right_clip_id.0);
            h = fnv_mix_u64(h, cf.start_ticks);
            h = fnv_mix_u64(h, cf.duration_ticks);
            h = fnv_mix_u64(h, crossfade_curve_tag(cf.curve));
            h = fnv_mix_u64(h, u64::from(cf.preserved));
        }
        h
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditOperation {
    RippleInsert {
        clip: ClipSpec,
        all_tracks: bool,
        apply_snap: bool,
    },
    RippleDeleteRange {
        track_id: TrackId,
        start_ticks: u64,
        duration_ticks: u64,
        all_tracks: bool,
    },
    OverwriteInsert {
        clip: ClipSpec,
        apply_snap: bool,
    },
    SlipClip {
        clip_id: ClipId,
        delta_source_ticks: i64,
    },
    SlideClip {
        clip_id: ClipId,
        delta_timeline_ticks: i64,
        apply_snap: bool,
    },
    ShuffleReorder {
        track_id: TrackId,
        clip_id: ClipId,
        target_index: usize,
    },
    ShuffleInsert {
        clip: ClipSpec,
        target_index: usize,
    },
    ShuffleDelete {
        clip_id: ClipId,
    },
    SetCrossfade {
        track_id: TrackId,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        duration_ticks: u64,
        curve: CrossfadeCurve,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditOperationKind {
    RippleInsertSingleTrack,
    RippleInsertAllTracks,
    RippleDeleteSingleTrack,
    RippleDeleteAllTracks,
    OverwriteInsert,
    Slip,
    Slide,
    ShuffleReorder,
    ShuffleInsert,
    ShuffleDelete,
    CrossfadeUpdate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditTransaction {
    pub id: TransactionId,
    pub sequence: u64,
    pub kind: EditOperationKind,
    pub summary: String,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_clips: BTreeSet<ClipId>,
    pub snap_result: Option<SnapResult>,
    pub before_checksum: u64,
    pub after_checksum: u64,
    pub before_state: TimelineState,
    pub after_state: TimelineState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditOutcome {
    pub transaction_id: TransactionId,
    pub sequence: u64,
    pub kind: EditOperationKind,
    pub snap_result: Option<SnapResult>,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_clips: BTreeSet<ClipId>,
    pub crossfade_count: usize,
    pub before_checksum: u64,
    pub after_checksum: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RollbackAudit {
    pub transaction_id: TransactionId,
    pub restored_checksum: u64,
    pub target_checksum: u64,
    pub invariants_valid: bool,
    pub exact_match: bool,
}

#[derive(Clone, Debug)]
pub struct TimelineEditEngine {
    state: TimelineState,
    undo_log: Vec<EditTransaction>,
    redo_log: Vec<EditTransaction>,
    next_tx_id: u64,
    next_sequence: u64,
    next_split_clip_id: u64,
}

impl TimelineEditEngine {
    pub fn new(state: TimelineState) -> Result<Self, EditError> {
        state.validate_invariants()?;
        let max_clip_id = match state.clips.keys().next_back() {
            Some(id) => id.0,
            None => 0,
        };
        let next_split_clip_id = max_clip_id.saturating_add(100_000);
        Ok(Self {
            state,
            undo_log: Vec::new(),
            redo_log: Vec::new(),
            next_tx_id: 1,
            next_sequence: 1,
            next_split_clip_id,
        })
    }

    pub fn state(&self) -> &TimelineState {
        &self.state
    }

    pub fn state_mut_checked(&mut self) -> &mut TimelineState {
        &mut self.state
    }

    pub fn undo_log(&self) -> &[EditTransaction] {
        &self.undo_log
    }

    pub fn redo_log(&self) -> &[EditTransaction] {
        &self.redo_log
    }

    pub fn snap_position(
        &self,
        track_id: TrackId,
        raw_ticks: u64,
        ignore_clip: Option<ClipId>,
    ) -> SnapResult {
        compute_snap(&self.state, track_id, raw_ticks, ignore_clip)
    }

    pub fn apply(&mut self, operation: EditOperation) -> Result<EditOutcome, EditError> {
        self.state.validate_invariants()?;
        let before_state = self.state.clone();
        let before_checksum = before_state.compute_checksum();
        let mut candidate = self.state.clone();
        let mut split_counter = self.next_split_clip_id;
        let mut affected_tracks = BTreeSet::new();
        let mut affected_clips = BTreeSet::new();
        let mut snap_result = None;
        let kind: EditOperationKind;
        let summary: String;

        match operation {
            EditOperation::RippleInsert {
                mut clip,
                all_tracks,
                apply_snap,
            } => {
                clip.validate()?;
                ensure_track_exists(&candidate, clip.track_id)?;
                ensure_clip_id_unique(&candidate, clip.id)?;
                if apply_snap {
                    let snapped = compute_snap(&candidate, clip.track_id, clip.start_ticks, None);
                    clip.start_ticks = snapped.snapped_ticks;
                    snap_result = Some(snapped);
                }
                let insert_pos = clip.start_ticks;
                let shift_delta = clip.duration_ticks;
                let target_tracks = collect_ripple_tracks(&candidate, clip.track_id, all_tracks);
                for tid in &target_tracks {
                    ensure_ripple_track_unlocked(
                        &candidate,
                        *tid,
                        insert_pos,
                        *tid == clip.track_id,
                    )?;
                }
                for tid in &target_tracks {
                    let clips_on_track = candidate.track_clips_sorted(*tid);
                    for existing in clips_on_track {
                        let existing_end = existing.end_ticks()?;
                        if existing.start_ticks >= insert_pos {
                            let new_start = existing
                                .start_ticks
                                .checked_add(shift_delta)
                                .ok_or_else(|| EditError::ArithmeticOverflow {
                                    message: format!(
                                        "波纹插入平移片段 {} 时发生整数溢出",
                                        existing.id.0
                                    ),
                                })?;
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.start_ticks = new_start;
                            }
                            affected_tracks.insert(*tid);
                            affected_clips.insert(existing.id);
                        } else if existing_end > insert_pos {
                            let left_dur = insert_pos - existing.start_ticks;
                            let right_dur = existing_end - insert_pos;
                            let right_start =
                                insert_pos.checked_add(shift_delta).ok_or_else(|| {
                                    EditError::ArithmeticOverflow {
                                        message: format!(
                                            "波纹插入拆分片段 {} 时发生整数溢出",
                                            existing.id.0
                                        ),
                                    }
                                })?;
                            let right_offset = existing
                                .source_offset_ticks
                                .checked_add(left_dur)
                                .ok_or_else(|| EditError::ArithmeticOverflow {
                                message: format!(
                                    "波纹插入拆分片段 {} 计算源偏移时发生整数溢出",
                                    existing.id.0
                                ),
                            })?;
                            let right_id = allocate_clip_id(&candidate, &mut split_counter);
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.duration_ticks = left_dur;
                            }
                            let right_clip = ClipSpec {
                                id: right_id,
                                track_id: existing.track_id,
                                source_id: existing.source_id,
                                start_ticks: right_start,
                                duration_ticks: right_dur,
                                source_offset_ticks: right_offset,
                                source_total_ticks: existing.source_total_ticks,
                                locked: false,
                            };
                            right_clip.validate()?;
                            candidate.clips.insert(right_id, right_clip);
                            affected_tracks.insert(*tid);
                            affected_clips.insert(existing.id);
                            affected_clips.insert(right_id);
                        }
                    }
                }
                affected_tracks.insert(clip.track_id);
                affected_clips.insert(clip.id);
                candidate.clips.insert(clip.id, clip.clone());
                for tid in &affected_tracks {
                    recompute_track_crossfades(&mut candidate, *tid)?;
                }
                if all_tracks {
                    kind = EditOperationKind::RippleInsertAllTracks;
                    summary = format!("全轨波纹插入片段 {} 至位置 {}", clip.id.0, insert_pos);
                } else {
                    kind = EditOperationKind::RippleInsertSingleTrack;
                    summary = format!(
                        "单轨波纹插入片段 {} 至轨道 {} 位置 {}",
                        clip.id.0, clip.track_id.0, insert_pos
                    );
                }
            }
            EditOperation::RippleDeleteRange {
                track_id,
                start_ticks,
                duration_ticks,
                all_tracks,
            } => {
                if duration_ticks == 0 {
                    return Err(EditError::InvalidDuration {
                        message: "波纹删除区间时长必须大于 0".to_string(),
                    });
                }
                ensure_track_exists(&candidate, track_id)?;
                let range_end = start_ticks.checked_add(duration_ticks).ok_or_else(|| {
                    EditError::ArithmeticOverflow {
                        message: "波纹删除区间结束位置发生整数溢出".to_string(),
                    }
                })?;
                let target_tracks = collect_ripple_tracks(&candidate, track_id, all_tracks);
                for tid in &target_tracks {
                    ensure_ripple_track_unlocked(&candidate, *tid, start_ticks, *tid == track_id)?;
                }
                for tid in &target_tracks {
                    let clips_on_track = candidate.track_clips_sorted(*tid);
                    for existing in clips_on_track {
                        let existing_end = existing.end_ticks()?;
                        if existing_end <= start_ticks {
                            continue;
                        }
                        affected_tracks.insert(*tid);
                        affected_clips.insert(existing.id);
                        if existing.start_ticks >= range_end {
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.start_ticks -= duration_ticks;
                            }
                        } else if existing.start_ticks >= start_ticks && existing_end <= range_end {
                            candidate.clips.remove(&existing.id);
                        } else if existing.start_ticks < start_ticks && existing_end <= range_end {
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.duration_ticks = start_ticks - existing.start_ticks;
                            }
                        } else if existing.start_ticks >= start_ticks && existing_end > range_end {
                            let trim_head = range_end - existing.start_ticks;
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.start_ticks = start_ticks;
                                entry.source_offset_ticks = entry
                                    .source_offset_ticks
                                    .checked_add(trim_head)
                                    .ok_or_else(|| EditError::ArithmeticOverflow {
                                        message: format!(
                                            "波纹删除裁剪片段 {} 头部时发生源偏移溢出",
                                            existing.id.0
                                        ),
                                    })?;
                                entry.duration_ticks = existing_end - range_end;
                            }
                        } else {
                            let left_dur = start_ticks - existing.start_ticks;
                            let right_dur = existing_end - range_end;
                            let right_offset = existing
                                .source_offset_ticks
                                .checked_add(range_end - existing.start_ticks)
                                .ok_or_else(|| EditError::ArithmeticOverflow {
                                    message: format!(
                                        "波纹删除拆分片段 {} 时发生源偏移溢出",
                                        existing.id.0
                                    ),
                                })?;
                            let right_id = allocate_clip_id(&candidate, &mut split_counter);
                            if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                                entry.duration_ticks = left_dur;
                            }
                            let right_clip = ClipSpec {
                                id: right_id,
                                track_id: existing.track_id,
                                source_id: existing.source_id,
                                start_ticks,
                                duration_ticks: right_dur,
                                source_offset_ticks: right_offset,
                                source_total_ticks: existing.source_total_ticks,
                                locked: false,
                            };
                            right_clip.validate()?;
                            candidate.clips.insert(right_id, right_clip);
                            affected_clips.insert(right_id);
                        }
                    }
                }
                affected_tracks.insert(track_id);
                for tid in &affected_tracks {
                    recompute_track_crossfades(&mut candidate, *tid)?;
                }
                if all_tracks {
                    kind = EditOperationKind::RippleDeleteAllTracks;
                    summary = format!("全轨波纹删除区间 [{}..{}]", start_ticks, range_end);
                } else {
                    kind = EditOperationKind::RippleDeleteSingleTrack;
                    summary = format!(
                        "单轨波纹删除轨道 {} 区间 [{}..{}]",
                        track_id.0, start_ticks, range_end
                    );
                }
            }
            EditOperation::OverwriteInsert {
                mut clip,
                apply_snap,
            } => {
                clip.validate()?;
                ensure_track_exists(&candidate, clip.track_id)?;
                ensure_track_unlocked(&candidate, clip.track_id)?;
                ensure_clip_id_unique(&candidate, clip.id)?;
                if apply_snap {
                    let snapped = compute_snap(&candidate, clip.track_id, clip.start_ticks, None);
                    clip.start_ticks = snapped.snapped_ticks;
                    snap_result = Some(snapped);
                }
                let new_start = clip.start_ticks;
                let new_end = clip.end_ticks()?;
                let clips_on_track = candidate.track_clips_sorted(clip.track_id);
                for existing in &clips_on_track {
                    let existing_end = existing.end_ticks()?;
                    if existing.start_ticks < new_end && existing_end > new_start && existing.locked
                    {
                        return Err(EditError::LockedClipConflict {
                            clip_id: existing.id,
                            track_id: existing.track_id,
                            message: format!(
                                "覆盖插入与轨道 {} 上的锁定片段 {} 冲突",
                                existing.track_id.0, existing.id.0
                            ),
                        });
                    }
                }
                for existing in clips_on_track {
                    let existing_end = existing.end_ticks()?;
                    if existing.start_ticks >= new_end || existing_end <= new_start {
                        continue;
                    }
                    affected_clips.insert(existing.id);
                    if existing.start_ticks >= new_start && existing_end <= new_end {
                        candidate.clips.remove(&existing.id);
                    } else if existing.start_ticks < new_start && existing_end <= new_end {
                        if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                            entry.duration_ticks = new_start - existing.start_ticks;
                        }
                    } else if existing.start_ticks >= new_start && existing_end > new_end {
                        let cut = new_end - existing.start_ticks;
                        if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                            entry.start_ticks = new_end;
                            entry.source_offset_ticks = entry
                                .source_offset_ticks
                                .checked_add(cut)
                                .ok_or_else(|| EditError::ArithmeticOverflow {
                                    message: format!(
                                        "覆盖插入裁剪片段 {} 头部时发生源偏移溢出",
                                        existing.id.0
                                    ),
                                })?;
                            entry.duration_ticks = existing_end - new_end;
                        }
                    } else {
                        let left_dur = new_start - existing.start_ticks;
                        let right_dur = existing_end - new_end;
                        let right_offset = existing
                            .source_offset_ticks
                            .checked_add(new_end - existing.start_ticks)
                            .ok_or_else(|| EditError::ArithmeticOverflow {
                                message: format!(
                                    "覆盖插入拆分片段 {} 时发生源偏移溢出",
                                    existing.id.0
                                ),
                            })?;
                        let right_id = allocate_clip_id(&candidate, &mut split_counter);
                        if let Some(entry) = candidate.clips.get_mut(&existing.id) {
                            entry.duration_ticks = left_dur;
                        }
                        let right_clip = ClipSpec {
                            id: right_id,
                            track_id: existing.track_id,
                            source_id: existing.source_id,
                            start_ticks: new_end,
                            duration_ticks: right_dur,
                            source_offset_ticks: right_offset,
                            source_total_ticks: existing.source_total_ticks,
                            locked: false,
                        };
                        right_clip.validate()?;
                        candidate.clips.insert(right_id, right_clip);
                        affected_clips.insert(right_id);
                    }
                }
                affected_tracks.insert(clip.track_id);
                affected_clips.insert(clip.id);
                candidate.clips.insert(clip.id, clip.clone());
                recompute_track_crossfades(&mut candidate, clip.track_id)?;
                kind = EditOperationKind::OverwriteInsert;
                summary = format!(
                    "覆盖插入片段 {} 至轨道 {} 区间 [{}..{}]",
                    clip.id.0, clip.track_id.0, new_start, new_end
                );
            }
            EditOperation::SlipClip {
                clip_id,
                delta_source_ticks,
            } => {
                let existing = get_clip_cloned(&candidate, clip_id)?;
                ensure_track_unlocked(&candidate, existing.track_id)?;
                if existing.locked {
                    return Err(EditError::LockedClipConflict {
                        clip_id: existing.id,
                        track_id: existing.track_id,
                        message: format!("片段 {} 已锁定，禁止执行滑移编辑", existing.id.0),
                    });
                }
                let new_offset = apply_signed_delta_checked(
                    existing.source_offset_ticks,
                    delta_source_ticks,
                    &format!("片段 {} 滑移后的源偏移不能为负或溢出", existing.id.0),
                )
                .map_err(|_| EditError::SourceOffsetOutOfBounds {
                    clip_id: existing.id,
                    message: format!(
                        "片段 {} 滑移偏移量 {} 导致源偏移越界",
                        existing.id.0, delta_source_ticks
                    ),
                })?;
                let new_source_end =
                    new_offset
                        .checked_add(existing.duration_ticks)
                        .ok_or_else(|| EditError::ArithmeticOverflow {
                            message: format!("片段 {} 滑移后源媒体结束位置发生溢出", existing.id.0),
                        })?;
                if new_source_end > existing.source_total_ticks {
                    return Err(EditError::SourceOffsetOutOfBounds {
                        clip_id: existing.id,
                        message: format!(
                            "片段 {} 滑移后源范围 [{}..{}] 超出源总时长 {}",
                            existing.id.0, new_offset, new_source_end, existing.source_total_ticks
                        ),
                    });
                }
                if let Some(entry) = candidate.clips.get_mut(&clip_id) {
                    entry.source_offset_ticks = new_offset;
                }
                affected_tracks.insert(existing.track_id);
                affected_clips.insert(clip_id);
                kind = EditOperationKind::Slip;
                summary = format!(
                    "滑移片段 {}，源偏移由 {} 调整为 {}",
                    clip_id.0, existing.source_offset_ticks, new_offset
                );
            }
            EditOperation::SlideClip {
                clip_id,
                delta_timeline_ticks,
                apply_snap,
            } => {
                let target = get_clip_cloned(&candidate, clip_id)?;
                ensure_track_unlocked(&candidate, target.track_id)?;
                if target.locked {
                    return Err(EditError::LockedClipConflict {
                        clip_id: target.id,
                        track_id: target.track_id,
                        message: format!("片段 {} 已锁定，禁止执行滑行编辑", target.id.0),
                    });
                }
                let raw_new_start = apply_signed_delta_checked(
                    target.start_ticks,
                    delta_timeline_ticks,
                    &format!("片段 {} 滑行目标起始位置不能为负或溢出", target.id.0),
                )?;
                let final_new_start = if apply_snap {
                    let snapped =
                        compute_snap(&candidate, target.track_id, raw_new_start, Some(clip_id));
                    snap_result = Some(snapped);
                    snapped.snapped_ticks
                } else {
                    raw_new_start
                };
                let actual_delta = signed_diff_checked(
                    final_new_start,
                    target.start_ticks,
                    "滑行位移差值超出有符号整数范围",
                )?;
                let sorted = candidate.track_clips_sorted(target.track_id);
                let pos = sorted.iter().position(|c| c.id == clip_id).ok_or_else(|| {
                    EditError::ClipNotFound {
                        clip_id,
                        message: format!("轨道 {} 上未找到片段 {}", target.track_id.0, clip_id.0),
                    }
                })?;
                let prev_clip = if pos > 0 {
                    Some(sorted[pos - 1].clone())
                } else {
                    None
                };
                let next_clip = if pos + 1 < sorted.len() {
                    Some(sorted[pos + 1].clone())
                } else {
                    None
                };
                if actual_delta != 0 {
                    if let Some(prev) = &prev_clip {
                        if prev.locked {
                            return Err(EditError::LockedClipConflict {
                                clip_id: prev.id,
                                track_id: prev.track_id,
                                message: format!("滑行联动前序片段 {} 时遇到锁定冲突", prev.id.0),
                            });
                        }
                        let new_prev_dur = apply_signed_delta_checked(
                            prev.duration_ticks,
                            actual_delta,
                            &format!("滑行导致前序片段 {} 时长不足", prev.id.0),
                        )
                        .map_err(|_| EditError::InvalidSlideNeighbor {
                            clip_id: prev.id,
                            message: format!("滑行导致前序片段 {} 时长小于等于 0", prev.id.0),
                        })?;
                        if new_prev_dur == 0 {
                            return Err(EditError::InvalidSlideNeighbor {
                                clip_id: prev.id,
                                message: format!("滑行导致前序片段 {} 时长归零", prev.id.0),
                            });
                        }
                        let prev_src_end = prev
                            .source_offset_ticks
                            .checked_add(new_prev_dur)
                            .ok_or_else(|| EditError::ArithmeticOverflow {
                                message: format!("滑行扩展前序片段 {} 源范围时发生溢出", prev.id.0),
                            })?;
                        if prev_src_end > prev.source_total_ticks {
                            return Err(EditError::SourceOffsetOutOfBounds {
                                clip_id: prev.id,
                                message: format!(
                                    "滑行扩展前序片段 {} 超出源媒体总时长 {}",
                                    prev.id.0, prev.source_total_ticks
                                ),
                            });
                        }
                        if let Some(entry) = candidate.clips.get_mut(&prev.id) {
                            entry.duration_ticks = new_prev_dur;
                        }
                        affected_clips.insert(prev.id);
                    }
                    if let Some(next) = &next_clip {
                        if next.locked {
                            return Err(EditError::LockedClipConflict {
                                clip_id: next.id,
                                track_id: next.track_id,
                                message: format!("滑行联动后序片段 {} 时遇到锁定冲突", next.id.0),
                            });
                        }
                        let new_next_start = apply_signed_delta_checked(
                            next.start_ticks,
                            actual_delta,
                            &format!("滑行导致后序片段 {} 起始位置越界", next.id.0),
                        )?;
                        let neg_delta = actual_delta.checked_neg().ok_or_else(|| {
                            EditError::ArithmeticOverflow {
                                message: "滑行位移取反发生整数溢出".to_string(),
                            }
                        })?;
                        let new_next_dur = apply_signed_delta_checked(
                            next.duration_ticks,
                            neg_delta,
                            &format!("滑行导致后序片段 {} 时长不足", next.id.0),
                        )
                        .map_err(|_| EditError::InvalidSlideNeighbor {
                            clip_id: next.id,
                            message: format!("滑行导致后序片段 {} 时长小于等于 0", next.id.0),
                        })?;
                        if new_next_dur == 0 {
                            return Err(EditError::InvalidSlideNeighbor {
                                clip_id: next.id,
                                message: format!("滑行导致后序片段 {} 时长归零", next.id.0),
                            });
                        }
                        let new_next_offset = apply_signed_delta_checked(
                            next.source_offset_ticks,
                            actual_delta,
                            &format!("滑行导致后序片段 {} 源偏移小于 0", next.id.0),
                        )
                        .map_err(|_| {
                            EditError::SourceOffsetOutOfBounds {
                                clip_id: next.id,
                                message: format!("滑行导致后序片段 {} 源偏移下溢", next.id.0),
                            }
                        })?;
                        let next_src_end =
                            new_next_offset.checked_add(new_next_dur).ok_or_else(|| {
                                EditError::ArithmeticOverflow {
                                    message: format!(
                                        "滑行调整后序片段 {} 源范围时发生溢出",
                                        next.id.0
                                    ),
                                }
                            })?;
                        if next_src_end > next.source_total_ticks {
                            return Err(EditError::SourceOffsetOutOfBounds {
                                clip_id: next.id,
                                message: format!(
                                    "滑行调整后序片段 {} 超出源媒体总时长 {}",
                                    next.id.0, next.source_total_ticks
                                ),
                            });
                        }
                        if let Some(entry) = candidate.clips.get_mut(&next.id) {
                            entry.start_ticks = new_next_start;
                            entry.source_offset_ticks = new_next_offset;
                            entry.duration_ticks = new_next_dur;
                        }
                        affected_clips.insert(next.id);
                    }
                    if let Some(entry) = candidate.clips.get_mut(&clip_id) {
                        entry.start_ticks = final_new_start;
                    }
                }
                affected_tracks.insert(target.track_id);
                affected_clips.insert(clip_id);
                recompute_track_crossfades(&mut candidate, target.track_id)?;
                kind = EditOperationKind::Slide;
                summary = format!(
                    "滑行片段 {}，起始位置由 {} 调整为 {}",
                    clip_id.0, target.start_ticks, final_new_start
                );
            }
            EditOperation::ShuffleReorder {
                track_id,
                clip_id,
                target_index,
            } => {
                ensure_track_exists(&candidate, track_id)?;
                ensure_track_unlocked(&candidate, track_id)?;
                let mut sorted = candidate.track_clips_sorted(track_id);
                let current_index =
                    sorted.iter().position(|c| c.id == clip_id).ok_or_else(|| {
                        EditError::ClipNotFound {
                            clip_id,
                            message: format!("轨道 {} 上未找到片段 {}", track_id.0, clip_id.0),
                        }
                    })?;
                if target_index >= sorted.len() {
                    return Err(EditError::InvalidShuffleTarget {
                        track_id,
                        target_index,
                        message: format!(
                            "重排目标序号 {} 超出轨道 {} 片段数量 {}",
                            target_index,
                            track_id.0,
                            sorted.len()
                        ),
                    });
                }
                let moving = sorted.remove(current_index);
                sorted.insert(target_index, moving);
                pack_shuffle_track(&mut candidate, track_id, &sorted, &mut affected_clips)?;
                affected_tracks.insert(track_id);
                recompute_track_crossfades(&mut candidate, track_id)?;
                kind = EditOperationKind::ShuffleReorder;
                summary = format!(
                    "无缝重排轨道 {} 片段 {} 至序号 {}",
                    track_id.0, clip_id.0, target_index
                );
            }
            EditOperation::ShuffleInsert { clip, target_index } => {
                clip.validate()?;
                ensure_track_exists(&candidate, clip.track_id)?;
                ensure_track_unlocked(&candidate, clip.track_id)?;
                ensure_clip_id_unique(&candidate, clip.id)?;
                let mut sorted = candidate.track_clips_sorted(clip.track_id);
                if target_index > sorted.len() {
                    return Err(EditError::InvalidShuffleTarget {
                        track_id: clip.track_id,
                        target_index,
                        message: format!(
                            "无缝插入目标序号 {} 超出轨道 {} 允许范围 0..={}",
                            target_index,
                            clip.track_id.0,
                            sorted.len()
                        ),
                    });
                }
                let track_id = clip.track_id;
                let inserted_id = clip.id;
                sorted.insert(target_index, clip.clone());
                candidate.clips.insert(inserted_id, clip);
                pack_shuffle_track(&mut candidate, track_id, &sorted, &mut affected_clips)?;
                affected_tracks.insert(track_id);
                affected_clips.insert(inserted_id);
                recompute_track_crossfades(&mut candidate, track_id)?;
                kind = EditOperationKind::ShuffleInsert;
                summary = format!(
                    "无缝重排插入片段 {} 至轨道 {} 序号 {}",
                    inserted_id.0, track_id.0, target_index
                );
            }
            EditOperation::ShuffleDelete { clip_id } => {
                let target = get_clip_cloned(&candidate, clip_id)?;
                ensure_track_unlocked(&candidate, target.track_id)?;
                if target.locked {
                    return Err(EditError::LockedClipConflict {
                        clip_id: target.id,
                        track_id: target.track_id,
                        message: format!("片段 {} 已锁定，禁止执行无缝删除", target.id.0),
                    });
                }
                let track_id = target.track_id;
                let mut sorted = candidate.track_clips_sorted(track_id);
                sorted.retain(|c| c.id != clip_id);
                candidate.clips.remove(&clip_id);
                pack_shuffle_track(&mut candidate, track_id, &sorted, &mut affected_clips)?;
                affected_tracks.insert(track_id);
                affected_clips.insert(clip_id);
                recompute_track_crossfades(&mut candidate, track_id)?;
                kind = EditOperationKind::ShuffleDelete;
                summary = format!("无缝删除轨道 {} 片段 {} 并消除空隙", track_id.0, clip_id.0);
            }
            EditOperation::SetCrossfade {
                track_id,
                left_clip_id,
                right_clip_id,
                duration_ticks,
                curve,
            } => {
                ensure_track_exists(&candidate, track_id)?;
                ensure_track_unlocked(&candidate, track_id)?;
                if duration_ticks == 0 {
                    return Err(EditError::InvalidCrossfade {
                        message: "交叉淡入淡出时长必须大于 0".to_string(),
                    });
                }
                let left = get_clip_cloned(&candidate, left_clip_id)?;
                let right = get_clip_cloned(&candidate, right_clip_id)?;
                if left.track_id != track_id || right.track_id != track_id {
                    return Err(EditError::InvalidCrossfade {
                        message: format!(
                            "片段 {} 与 {} 必须同时属于轨道 {}",
                            left_clip_id.0, right_clip_id.0, track_id.0
                        ),
                    });
                }
                if left.locked {
                    return Err(EditError::LockedClipConflict {
                        clip_id: left.id,
                        track_id,
                        message: format!("左侧片段 {} 已锁定，禁止修改交叉淡入淡出", left.id.0),
                    });
                }
                if right.locked {
                    return Err(EditError::LockedClipConflict {
                        clip_id: right.id,
                        track_id,
                        message: format!("右侧片段 {} 已锁定，禁止修改交叉淡入淡出", right.id.0),
                    });
                }
                let left_end = left.end_ticks()?;
                if right.start_ticks > left_end {
                    return Err(EditError::InvalidCrossfade {
                        message: format!(
                            "片段 {} 与 {} 未邻接或重叠，无法建立交叉淡入淡出",
                            left.id.0, right.id.0
                        ),
                    });
                }
                let max_dur = left
                    .duration_ticks
                    .min(right.duration_ticks)
                    .min(candidate.crossfade_policy.max_duration_ticks);
                let clamped = duration_ticks.min(max_dur);
                if clamped == 0 {
                    return Err(EditError::InvalidCrossfade {
                        message: "受策略上限限制，交叉淡入淡出有效时长为 0".to_string(),
                    });
                }
                let start_ticks = if right.start_ticks < left_end {
                    right.start_ticks
                } else {
                    left_end.saturating_sub(clamped / 2)
                };
                let spec = CrossfadeSpec {
                    track_id,
                    left_clip_id,
                    right_clip_id,
                    start_ticks,
                    duration_ticks: clamped,
                    curve,
                    preserved: true,
                };
                candidate.crossfades.insert(spec.key(), spec);
                affected_tracks.insert(track_id);
                affected_clips.insert(left_clip_id);
                affected_clips.insert(right_clip_id);
                kind = EditOperationKind::CrossfadeUpdate;
                summary = format!(
                    "设置轨道 {} 片段 {} 与 {} 交叉淡入淡出时长 {}",
                    track_id.0, left_clip_id.0, right_clip_id.0, clamped
                );
            }
        }

        candidate.validate_invariants()?;
        let after_checksum = candidate.compute_checksum();
        let tx_id = TransactionId(self.next_tx_id);
        let sequence = self.next_sequence;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.next_split_clip_id = split_counter;

        let tx = EditTransaction {
            id: tx_id,
            sequence,
            kind,
            summary,
            affected_tracks: affected_tracks.clone(),
            affected_clips: affected_clips.clone(),
            snap_result,
            before_checksum,
            after_checksum,
            before_state,
            after_state: candidate.clone(),
        };
        let crossfade_count = candidate.crossfades.len();
        self.state = candidate;
        self.undo_log.push(tx);
        self.redo_log.clear();

        Ok(EditOutcome {
            transaction_id: tx_id,
            sequence,
            kind,
            snap_result,
            affected_tracks,
            affected_clips,
            crossfade_count,
            before_checksum,
            after_checksum,
        })
    }

    pub fn undo(&mut self) -> Result<RollbackAudit, EditError> {
        let tx = match self.undo_log.pop() {
            Some(tx) => tx,
            None => {
                return Err(EditError::HistoryEmpty {
                    message: "撤销日志为空，没有可回滚的编辑事务".to_string(),
                });
            }
        };
        let current_checksum = self.state.compute_checksum();
        if current_checksum != tx.after_checksum {
            self.undo_log.push(tx);
            return Err(EditError::RollbackVerificationFailed {
                message: "当前时间线校验和与最近事务后置校验和不匹配，拒绝撤销".to_string(),
            });
        }
        let restored = tx.before_state.clone();
        restored.validate_invariants()?;
        let restored_checksum = restored.compute_checksum();
        if restored_checksum != tx.before_checksum {
            self.undo_log.push(tx);
            return Err(EditError::RollbackVerificationFailed {
                message: "撤销恢复后的时间线校验和与事务前置校验和不匹配".to_string(),
            });
        }
        let audit = RollbackAudit {
            transaction_id: tx.id,
            restored_checksum,
            target_checksum: tx.before_checksum,
            invariants_valid: true,
            exact_match: restored == tx.before_state,
        };
        self.state = restored;
        self.redo_log.push(tx);
        Ok(audit)
    }

    pub fn redo(&mut self) -> Result<RollbackAudit, EditError> {
        let tx = match self.redo_log.pop() {
            Some(tx) => tx,
            None => {
                return Err(EditError::HistoryEmpty {
                    message: "重做日志为空，没有可重放的编辑事务".to_string(),
                });
            }
        };
        let current_checksum = self.state.compute_checksum();
        if current_checksum != tx.before_checksum {
            self.redo_log.push(tx);
            return Err(EditError::RollbackVerificationFailed {
                message: "当前时间线校验和与重做事务前置校验和不匹配，拒绝重做".to_string(),
            });
        }
        let reapplied = tx.after_state.clone();
        reapplied.validate_invariants()?;
        let restored_checksum = reapplied.compute_checksum();
        if restored_checksum != tx.after_checksum {
            self.redo_log.push(tx);
            return Err(EditError::RollbackVerificationFailed {
                message: "重做恢复后的时间线校验和与事务后置校验和不匹配".to_string(),
            });
        }
        let audit = RollbackAudit {
            transaction_id: tx.id,
            restored_checksum,
            target_checksum: tx.after_checksum,
            invariants_valid: true,
            exact_match: reapplied == tx.after_state,
        };
        self.state = reapplied;
        self.undo_log.push(tx);
        Ok(audit)
    }

    pub fn verify_rollback_roundtrip(&mut self) -> Result<RollbackAudit, EditError> {
        let _ = self.undo()?;
        self.redo()
    }
}

fn compute_snap(
    state: &TimelineState,
    track_id: TrackId,
    raw_ticks: u64,
    ignore_clip: Option<ClipId>,
) -> SnapResult {
    let config = state.snap_config;
    if config.mode == SnapMode::Off {
        return SnapResult {
            original_ticks: raw_ticks,
            snapped_ticks: raw_ticks,
            distance_ticks: 0,
            kind: SnapKind::None,
        };
    }

    let mut best: Option<(u64, u64, SnapKind)> = None;
    let threshold = config.magnetic_threshold_ticks;

    let use_grid = matches!(
        config.mode,
        SnapMode::GridOnly | SnapMode::GridAndBoundaries
    );
    let use_boundaries = matches!(
        config.mode,
        SnapMode::BoundariesOnly | SnapMode::GridAndBoundaries
    );

    if use_grid && config.grid_interval_ticks > 0 {
        let interval = config.grid_interval_ticks;
        let lower = (raw_ticks / interval) * interval;
        let upper = lower.saturating_add(interval);
        consider_snap_candidate(&mut best, raw_ticks, lower, threshold, SnapKind::Grid);
        consider_snap_candidate(&mut best, raw_ticks, upper, threshold, SnapKind::Grid);
    }

    if use_boundaries {
        for clip in state.clips.values() {
            if Some(clip.id) == ignore_clip {
                continue;
            }
            if clip.track_id != track_id {
                continue;
            }
            consider_snap_candidate(
                &mut best,
                raw_ticks,
                clip.start_ticks,
                threshold,
                SnapKind::ClipStart(clip.id),
            );
            if let Ok(end_ticks) = clip.end_ticks() {
                consider_snap_candidate(
                    &mut best,
                    raw_ticks,
                    end_ticks,
                    threshold,
                    SnapKind::ClipEnd(clip.id),
                );
            }
        }
    }

    if config.snap_to_markers {
        for marker in state.markers.values() {
            consider_snap_candidate(
                &mut best,
                raw_ticks,
                marker.position_ticks,
                threshold,
                SnapKind::Marker(marker.id),
            );
        }
    }

    match best {
        Some((distance_ticks, snapped_ticks, kind)) => SnapResult {
            original_ticks: raw_ticks,
            snapped_ticks,
            distance_ticks,
            kind,
        },
        None => SnapResult {
            original_ticks: raw_ticks,
            snapped_ticks: raw_ticks,
            distance_ticks: 0,
            kind: SnapKind::None,
        },
    }
}

fn consider_snap_candidate(
    best: &mut Option<(u64, u64, SnapKind)>,
    raw_ticks: u64,
    candidate_ticks: u64,
    threshold: u64,
    kind: SnapKind,
) {
    let dist = raw_ticks.abs_diff(candidate_ticks);
    if dist > threshold {
        return;
    }
    let next = (dist, candidate_ticks, kind);
    match best {
        Some(current) => {
            if next < *current {
                *current = next;
            }
        }
        None => {
            *best = Some(next);
        }
    }
}

fn ensure_track_exists(state: &TimelineState, track_id: TrackId) -> Result<(), EditError> {
    if !state.tracks.contains_key(&track_id) {
        return Err(EditError::TrackNotFound {
            track_id,
            message: format!("目标轨道 {} 不存在", track_id.0),
        });
    }
    Ok(())
}

fn ensure_track_unlocked(state: &TimelineState, track_id: TrackId) -> Result<(), EditError> {
    match state.tracks.get(&track_id) {
        Some(track) if track.locked => Err(EditError::LockedTrackConflict {
            track_id,
            message: format!(
                "轨道 {}（{}）已锁定，拒绝执行编辑操作",
                track.id.0, track.name
            ),
        }),
        Some(_) => Ok(()),
        None => Err(EditError::TrackNotFound {
            track_id,
            message: format!("目标轨道 {} 不存在", track_id.0),
        }),
    }
}

fn ensure_clip_id_unique(state: &TimelineState, clip_id: ClipId) -> Result<(), EditError> {
    if state.clips.contains_key(&clip_id) {
        return Err(EditError::DuplicateClipId {
            clip_id,
            message: format!("片段标识 {} 已存在，拒绝重复插入", clip_id.0),
        });
    }
    Ok(())
}

fn get_clip_cloned(state: &TimelineState, clip_id: ClipId) -> Result<ClipSpec, EditError> {
    match state.clips.get(&clip_id) {
        Some(clip) => Ok(clip.clone()),
        None => Err(EditError::ClipNotFound {
            clip_id,
            message: format!("片段 {} 不存在", clip_id.0),
        }),
    }
}

fn collect_ripple_tracks(
    state: &TimelineState,
    primary_track: TrackId,
    all_tracks: bool,
) -> Vec<TrackId> {
    if all_tracks {
        state.tracks.keys().copied().collect()
    } else {
        vec![primary_track]
    }
}

fn ensure_ripple_track_unlocked(
    state: &TimelineState,
    track_id: TrackId,
    pivot_ticks: u64,
    is_primary: bool,
) -> Result<(), EditError> {
    let clips_on_track = state.track_clips_sorted(track_id);
    let mut has_affected_clip = false;
    for clip in &clips_on_track {
        let end = clip.end_ticks()?;
        if end > pivot_ticks {
            has_affected_clip = true;
            if clip.locked {
                return Err(EditError::LockedClipConflict {
                    clip_id: clip.id,
                    track_id,
                    message: format!("波纹编辑波及轨道 {} 上的锁定片段 {}", track_id.0, clip.id.0),
                });
            }
        }
    }
    if let Some(track) = state.tracks.get(&track_id)
        && track.locked
        && (is_primary || has_affected_clip)
    {
        return Err(EditError::LockedTrackConflict {
            track_id,
            message: format!("波纹编辑波及已锁定轨道 {}（{}）", track.id.0, track.name),
        });
    }
    Ok(())
}

fn pack_shuffle_track(
    state: &mut TimelineState,
    track_id: TrackId,
    ordered_clips: &[ClipSpec],
    affected_clips: &mut BTreeSet<ClipId>,
) -> Result<(), EditError> {
    let mut cursor: u64 = 0;
    for clip in ordered_clips {
        if clip.locked && clip.start_ticks != cursor {
            return Err(EditError::LockedClipConflict {
                clip_id: clip.id,
                track_id,
                message: format!(
                    "重排打包需移动轨道 {} 上的锁定片段 {}",
                    track_id.0, clip.id.0
                ),
            });
        }
        cursor = cursor.checked_add(clip.duration_ticks).ok_or_else(|| {
            EditError::ArithmeticOverflow {
                message: format!("无缝重排计算轨道 {} 累计时长时发生溢出", track_id.0),
            }
        })?;
    }
    let mut write_cursor: u64 = 0;
    for clip in ordered_clips {
        if let Some(entry) = state.clips.get_mut(&clip.id) {
            if entry.start_ticks != write_cursor {
                entry.start_ticks = write_cursor;
                affected_clips.insert(clip.id);
            }
        }
        write_cursor = write_cursor
            .checked_add(clip.duration_ticks)
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: format!("无缝重排更新轨道 {} 片段位置时发生溢出", track_id.0),
            })?;
    }
    Ok(())
}

fn recompute_track_crossfades(
    state: &mut TimelineState,
    track_id: TrackId,
) -> Result<(), EditError> {
    let policy = state.crossfade_policy;
    let existing_for_track: BTreeMap<CrossfadeKey, CrossfadeSpec> = state
        .crossfades
        .iter()
        .filter(|(k, _)| k.track_id == track_id)
        .map(|(k, v)| (*k, v.clone()))
        .collect();
    state.crossfades.retain(|k, _| k.track_id != track_id);

    let sorted = state.track_clips_sorted(track_id);
    if sorted.len() < 2 {
        return Ok(());
    }

    for pair in sorted.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        let left_end = left.end_ticks()?;
        let key = CrossfadeKey {
            track_id,
            left_clip_id: left.id,
            right_clip_id: right.id,
        };
        let max_dur = left
            .duration_ticks
            .min(right.duration_ticks)
            .min(policy.max_duration_ticks);
        if max_dur == 0 {
            continue;
        }
        if right.start_ticks < left_end {
            let overlap = left_end - right.start_ticks;
            if let Some(prev) = existing_for_track.get(&key)
                && policy.preserve_existing_on_edit
            {
                let duration_ticks = prev.duration_ticks.max(overlap).min(max_dur);
                if duration_ticks > 0 {
                    state.crossfades.insert(
                        key,
                        CrossfadeSpec {
                            track_id,
                            left_clip_id: left.id,
                            right_clip_id: right.id,
                            start_ticks: right.start_ticks,
                            duration_ticks,
                            curve: prev.curve,
                            preserved: true,
                        },
                    );
                }
            } else if policy.auto_create_on_overlap {
                let duration_ticks = overlap.min(max_dur);
                if duration_ticks > 0 {
                    state.crossfades.insert(
                        key,
                        CrossfadeSpec {
                            track_id,
                            left_clip_id: left.id,
                            right_clip_id: right.id,
                            start_ticks: right.start_ticks,
                            duration_ticks,
                            curve: policy.default_curve,
                            preserved: false,
                        },
                    );
                }
            }
        } else if right.start_ticks == left_end
            && let Some(prev) = existing_for_track.get(&key)
            && policy.preserve_existing_on_edit
        {
            let duration_ticks = prev.duration_ticks.min(max_dur);
            if duration_ticks > 0 {
                state.crossfades.insert(
                    key,
                    CrossfadeSpec {
                        track_id,
                        left_clip_id: left.id,
                        right_clip_id: right.id,
                        start_ticks: left_end.saturating_sub(duration_ticks / 2),
                        duration_ticks,
                        curve: prev.curve,
                        preserved: true,
                    },
                );
            }
        }
    }
    Ok(())
}

fn allocate_clip_id(state: &TimelineState, counter: &mut u64) -> ClipId {
    loop {
        let candidate = ClipId(*counter);
        *counter = counter.saturating_add(1);
        if !state.clips.contains_key(&candidate) {
            return candidate;
        }
    }
}

fn apply_signed_delta_checked(base: u64, delta: i64, err_msg: &str) -> Result<u64, EditError> {
    if delta >= 0 {
        let mag = delta.unsigned_abs();
        base.checked_add(mag)
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: err_msg.to_string(),
            })
    } else {
        let mag = delta.unsigned_abs();
        base.checked_sub(mag)
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: err_msg.to_string(),
            })
    }
}

fn signed_diff_checked(target: u64, origin: u64, err_msg: &str) -> Result<i64, EditError> {
    if target >= origin {
        let diff = target - origin;
        i64::try_from(diff).map_err(|_| EditError::ArithmeticOverflow {
            message: err_msg.to_string(),
        })
    } else {
        let diff = origin - target;
        let pos = i64::try_from(diff).map_err(|_| EditError::ArithmeticOverflow {
            message: err_msg.to_string(),
        })?;
        pos.checked_neg()
            .ok_or_else(|| EditError::ArithmeticOverflow {
                message: err_msg.to_string(),
            })
    }
}

fn fnv_mix_u64(hash: u64, value: u64) -> u64 {
    fnv_mix_bytes(hash, &value.to_le_bytes())
}

fn fnv_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn crossfade_curve_tag(curve: CrossfadeCurve) -> u64 {
    match curve {
        CrossfadeCurve::Linear => 1,
        CrossfadeCurve::EqualPower => 2,
        CrossfadeCurve::SCurve => 3,
        CrossfadeCurve::Exponential => 4,
    }
}
