use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TempoPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RippleScope {
    SingleTrack(TrackId),
    LockedGroup(EditGroupId),
    AllUnlockedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RippleOperationKind {
    Delete,
    Insert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RippleEditPhase {
    Idle,
    Applied,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkedShiftKind {
    Clip,
    Marker,
    TempoPoint,
}

impl LinkedShiftKind {
    pub fn rank(self) -> u8 {
        match self {
            Self::Clip => 0,
            Self::Marker => 1,
            Self::TempoPoint => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditError {
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    ZeroInsertDuration,
    TrackNotFound(TrackId),
    GroupNotFound(EditGroupId),
    GroupEmpty(EditGroupId),
    TargetTrackLocked(TrackId),
    TickUnderflow {
        entity_id: u64,
        tick: u64,
        delta: u64,
    },
    TickOverflow {
        entity_id: u64,
        tick: u64,
        delta: u64,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    InvalidClipRange {
        clip_id: ClipId,
    },
    InvalidTempoBpm {
        tempo_id: TempoPointId,
    },
    NoUnlockedTracks,
}

impl fmt::Display for RippleEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "波纹删除区间无效：起始时刻 {start_tick} 必须小于结束时刻 {end_tick}"
            ),
            Self::ZeroInsertDuration => write!(f, "波纹插入时长必须大于零"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到指定编辑编组：{}", id.0),
            Self::GroupEmpty(id) => write!(f, "编辑编组内无成员轨道：{}", id.0),
            Self::TargetTrackLocked(id) => {
                write!(f, "目标轨道已锁定或已冻结，无法执行波纹编辑：{}", id.0)
            }
            Self::TickUnderflow {
                entity_id,
                tick,
                delta,
            } => write!(
                f,
                "实体 {entity_id} 时间位置发生负向溢出（当前 {tick}，前移 {delta}），操作已回滚"
            ),
            Self::TickOverflow {
                entity_id,
                tick,
                delta,
            } => write!(
                f,
                "实体 {entity_id} 时间位置发生正向溢出（当前 {tick}，后移 {delta}），操作已回滚"
            ),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "编辑修订号冲突：预期 {expected}，实际 {actual}")
            }
            Self::InvalidClipRange { clip_id } => {
                write!(f, "片段区间无效，结束时刻必须大于起始时刻：{}", clip_id.0)
            }
            Self::InvalidTempoBpm { tempo_id } => {
                write!(f, "变速点速度值必须为正有限数值：{}", tempo_id.0)
            }
            Self::NoUnlockedTracks => write!(f, "当前范围内没有可编辑的未锁定轨道"),
        }
    }
}

impl Error for RippleEditError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub group_id: Option<EditGroupId>,
    pub locked: bool,
    pub frozen: bool,
    pub clips: BTreeMap<ClipId, TimelineClip>,
}

impl TimelineTrack {
    pub fn is_protected(&self) -> bool {
        self.locked || self.frozen
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoPoint {
    pub id: TempoPointId,
    pub tick: u64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroup {
    pub id: EditGroupId,
    pub name: String,
    pub ripple_linked: bool,
    pub member_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TimelineSnapshot {
    pub revision: u64,
    pub tracks: BTreeMap<TrackId, TimelineTrack>,
    pub groups: BTreeMap<EditGroupId, EditGroup>,
    pub markers: BTreeMap<MarkerId, TimelineMarker>,
    pub tempo_points: BTreeMap<TempoPointId, TempoPoint>,
}

impl TimelineSnapshot {
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            markers: BTreeMap::new(),
            tempo_points: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), RippleEditError> {
        for track in self.tracks.values() {
            for clip in track.clips.values() {
                if clip.end_tick <= clip.start_tick {
                    return Err(RippleEditError::InvalidClipRange { clip_id: clip.id });
                }
            }
        }
        for tempo in self.tempo_points.values() {
            if !tempo.bpm.is_finite() || tempo.bpm <= 0.0 {
                return Err(RippleEditError::InvalidTempoBpm { tempo_id: tempo.id });
            }
        }
        Ok(())
    }

    fn max_clip_id(&self) -> u64 {
        let mut current = 0u64;
        for track in self.tracks.values() {
            for clip_id in track.clips.keys() {
                if clip_id.0 > current {
                    current = clip_id.0;
                }
            }
        }
        current
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditRequest {
    pub expected_revision: u64,
    pub scope: RippleScope,
    pub kind: RippleOperationKind,
    pub anchor_tick: u64,
    pub duration_ticks: u64,
    pub shift_markers: bool,
    pub shift_tempo_points: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityShiftDelta {
    pub kind: LinkedShiftKind,
    pub entity_id: u64,
    pub track_id: Option<TrackId>,
    pub before_tick: u64,
    pub after_tick: u64,
    pub signed_delta: i128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTrimDelta {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub before_start: u64,
    pub before_end: u64,
    pub after_start: u64,
    pub after_end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleDiffSummary {
    pub base_revision: u64,
    pub next_revision: u64,
    pub phase: RippleEditPhase,
    pub scope: RippleScope,
    pub kind: RippleOperationKind,
    pub anchor_tick: u64,
    pub duration_ticks: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub removed_clips: BTreeSet<ClipId>,
    pub split_created_clips: BTreeSet<ClipId>,
    pub trimmed_clips: Vec<ClipTrimDelta>,
    pub shifted_entities: Vec<EntityShiftDelta>,
    pub shifted_clip_count: usize,
    pub shifted_marker_count: usize,
    pub shifted_tempo_count: usize,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleEditOutcome {
    pub snapshot: TimelineSnapshot,
    pub summary: RippleDiffSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleEditEngine {
    pub current: TimelineSnapshot,
    pub last_phase: RippleEditPhase,
    pub last_error: Option<RippleEditError>,
    pub history: Vec<RippleDiffSummary>,
}

impl RippleEditEngine {
    pub fn new(initial: TimelineSnapshot) -> Self {
        Self {
            current: initial,
            last_phase: RippleEditPhase::Idle,
            last_error: None,
            history: Vec::new(),
        }
    }

    pub fn execute(
        &mut self,
        request: &RippleEditRequest,
    ) -> Result<RippleDiffSummary, RippleEditError> {
        match apply_ripple_edit(&self.current, request) {
            Ok(outcome) => {
                self.current = outcome.snapshot;
                self.last_phase = RippleEditPhase::Applied;
                self.last_error = None;
                self.history.push(outcome.summary.clone());
                Ok(outcome.summary)
            }
            Err(err) => {
                self.last_phase = RippleEditPhase::RolledBack;
                self.last_error = Some(err.clone());
                Err(err)
            }
        }
    }
}

pub fn preview_ripple_edit(
    snapshot: &TimelineSnapshot,
    request: &RippleEditRequest,
) -> Result<RippleDiffSummary, RippleEditError> {
    let outcome = apply_ripple_edit(snapshot, request)?;
    Ok(outcome.summary)
}

pub fn apply_ripple_edit(
    snapshot: &TimelineSnapshot,
    request: &RippleEditRequest,
) -> Result<RippleEditOutcome, RippleEditError> {
    if request.expected_revision != snapshot.revision {
        return Err(RippleEditError::RevisionConflict {
            expected: request.expected_revision,
            actual: snapshot.revision,
        });
    }

    snapshot.validate()?;

    if request.duration_ticks == 0 {
        return match request.kind {
            RippleOperationKind::Delete => Err(RippleEditError::InvalidRange {
                start_tick: request.anchor_tick,
                end_tick: request.anchor_tick,
            }),
            RippleOperationKind::Insert => Err(RippleEditError::ZeroInsertDuration),
        };
    }

    let range_end = match request.kind {
        RippleOperationKind::Delete => request
            .anchor_tick
            .checked_add(request.duration_ticks)
            .ok_or(RippleEditError::TickOverflow {
                entity_id: 0,
                tick: request.anchor_tick,
                delta: request.duration_ticks,
            })?,
        RippleOperationKind::Insert => request.anchor_tick,
    };

    let (affected_tracks, skipped_locked_tracks) = resolve_scope(snapshot, request.scope)?;

    let mut next = snapshot.clone();
    let mut removed_clips = BTreeSet::new();
    let mut split_created_clips = BTreeSet::new();
    let mut trimmed_clips = Vec::new();
    let mut shifted_entities = Vec::new();
    let mut next_new_clip_id =
        snapshot
            .max_clip_id()
            .checked_add(1)
            .ok_or(RippleEditError::TickOverflow {
                entity_id: 0,
                tick: u64::MAX,
                delta: 1,
            })?;

    for track_id in &affected_tracks {
        let Some(track) = next.tracks.get_mut(track_id) else {
            return Err(RippleEditError::TrackNotFound(*track_id));
        };

        let existing_ids: Vec<ClipId> = track.clips.keys().copied().collect();
        let mut to_remove = Vec::new();
        let mut to_insert = Vec::new();

        for clip_id in existing_ids {
            let Some(clip) = track.clips.get_mut(&clip_id) else {
                continue;
            };
            match request.kind {
                RippleOperationKind::Delete => {
                    if clip.end_tick <= request.anchor_tick {
                        continue;
                    }
                    if clip.start_tick >= range_end {
                        let new_start = clip.start_tick.checked_sub(request.duration_ticks).ok_or(
                            RippleEditError::TickUnderflow {
                                entity_id: clip.id.0,
                                tick: clip.start_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        let new_end = clip.end_tick.checked_sub(request.duration_ticks).ok_or(
                            RippleEditError::TickUnderflow {
                                entity_id: clip.id.0,
                                tick: clip.end_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        if new_end <= new_start {
                            return Err(RippleEditError::InvalidClipRange { clip_id: clip.id });
                        }
                        let before_start = clip.start_tick;
                        clip.start_tick = new_start;
                        clip.end_tick = new_end;
                        shifted_entities.push(EntityShiftDelta {
                            kind: LinkedShiftKind::Clip,
                            entity_id: clip.id.0,
                            track_id: Some(*track_id),
                            before_tick: before_start,
                            after_tick: new_start,
                            signed_delta: -i128::from(request.duration_ticks),
                        });
                    } else if clip.start_tick >= request.anchor_tick && clip.end_tick <= range_end {
                        to_remove.push(clip.id);
                        removed_clips.insert(clip.id);
                    } else if clip.start_tick < request.anchor_tick && clip.end_tick <= range_end {
                        let before_start = clip.start_tick;
                        let before_end = clip.end_tick;
                        let new_end = request.anchor_tick;
                        if new_end <= before_start {
                            return Err(RippleEditError::InvalidClipRange { clip_id: clip.id });
                        }
                        clip.end_tick = new_end;
                        trimmed_clips.push(ClipTrimDelta {
                            track_id: *track_id,
                            clip_id: clip.id,
                            before_start,
                            before_end,
                            after_start: before_start,
                            after_end: new_end,
                        });
                    } else if clip.start_tick >= request.anchor_tick && clip.end_tick > range_end {
                        let before_start = clip.start_tick;
                        let before_end = clip.end_tick;
                        let new_start = request.anchor_tick;
                        let new_end = clip.end_tick.checked_sub(request.duration_ticks).ok_or(
                            RippleEditError::TickUnderflow {
                                entity_id: clip.id.0,
                                tick: clip.end_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        if new_end <= new_start {
                            return Err(RippleEditError::InvalidClipRange { clip_id: clip.id });
                        }
                        clip.start_tick = new_start;
                        clip.end_tick = new_end;
                        trimmed_clips.push(ClipTrimDelta {
                            track_id: *track_id,
                            clip_id: clip.id,
                            before_start,
                            before_end,
                            after_start: new_start,
                            after_end: new_end,
                        });
                    } else {
                        let before_start = clip.start_tick;
                        let before_end = clip.end_tick;
                        let new_end = clip.end_tick.checked_sub(request.duration_ticks).ok_or(
                            RippleEditError::TickUnderflow {
                                entity_id: clip.id.0,
                                tick: clip.end_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        if new_end <= before_start {
                            return Err(RippleEditError::InvalidClipRange { clip_id: clip.id });
                        }
                        clip.end_tick = new_end;
                        trimmed_clips.push(ClipTrimDelta {
                            track_id: *track_id,
                            clip_id: clip.id,
                            before_start,
                            before_end,
                            after_start: before_start,
                            after_end: new_end,
                        });
                    }
                }
                RippleOperationKind::Insert => {
                    if clip.end_tick <= request.anchor_tick {
                        continue;
                    }
                    if clip.start_tick >= request.anchor_tick {
                        let new_start = clip.start_tick.checked_add(request.duration_ticks).ok_or(
                            RippleEditError::TickOverflow {
                                entity_id: clip.id.0,
                                tick: clip.start_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        let new_end = clip.end_tick.checked_add(request.duration_ticks).ok_or(
                            RippleEditError::TickOverflow {
                                entity_id: clip.id.0,
                                tick: clip.end_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        let before_start = clip.start_tick;
                        clip.start_tick = new_start;
                        clip.end_tick = new_end;
                        shifted_entities.push(EntityShiftDelta {
                            kind: LinkedShiftKind::Clip,
                            entity_id: clip.id.0,
                            track_id: Some(*track_id),
                            before_tick: before_start,
                            after_tick: new_start,
                            signed_delta: i128::from(request.duration_ticks),
                        });
                    } else {
                        let before_start = clip.start_tick;
                        let before_end = clip.end_tick;
                        let right_start = request
                            .anchor_tick
                            .checked_add(request.duration_ticks)
                            .ok_or(RippleEditError::TickOverflow {
                            entity_id: clip.id.0,
                            tick: request.anchor_tick,
                            delta: request.duration_ticks,
                        })?;
                        let right_end = clip.end_tick.checked_add(request.duration_ticks).ok_or(
                            RippleEditError::TickOverflow {
                                entity_id: clip.id.0,
                                tick: clip.end_tick,
                                delta: request.duration_ticks,
                            },
                        )?;
                        let right_id = ClipId(next_new_clip_id);
                        next_new_clip_id = next_new_clip_id.checked_add(1).ok_or(
                            RippleEditError::TickOverflow {
                                entity_id: right_id.0,
                                tick: next_new_clip_id,
                                delta: 1,
                            },
                        )?;
                        let right_label = format!("{}-后段", clip.label);
                        clip.end_tick = request.anchor_tick;
                        trimmed_clips.push(ClipTrimDelta {
                            track_id: *track_id,
                            clip_id: clip.id,
                            before_start,
                            before_end,
                            after_start: before_start,
                            after_end: request.anchor_tick,
                        });
                        split_created_clips.insert(right_id);
                        shifted_entities.push(EntityShiftDelta {
                            kind: LinkedShiftKind::Clip,
                            entity_id: right_id.0,
                            track_id: Some(*track_id),
                            before_tick: request.anchor_tick,
                            after_tick: right_start,
                            signed_delta: i128::from(request.duration_ticks),
                        });
                        to_insert.push(TimelineClip {
                            id: right_id,
                            start_tick: right_start,
                            end_tick: right_end,
                            label: right_label,
                        });
                    }
                }
            }
        }

        for id in to_remove {
            track.clips.remove(&id);
        }
        for clip in to_insert {
            track.clips.insert(clip.id, clip);
        }
    }

    if request.shift_markers {
        for marker in next.markers.values_mut() {
            if let Some(after_tick) = compute_point_shift(
                marker.id.0,
                marker.tick,
                request.kind,
                request.anchor_tick,
                range_end,
                request.duration_ticks,
            )? {
                let before_tick = marker.tick;
                marker.tick = after_tick;
                shifted_entities.push(EntityShiftDelta {
                    kind: LinkedShiftKind::Marker,
                    entity_id: marker.id.0,
                    track_id: None,
                    before_tick,
                    after_tick,
                    signed_delta: i128::from(after_tick) - i128::from(before_tick),
                });
            }
        }
    }

    if request.shift_tempo_points {
        for tempo in next.tempo_points.values_mut() {
            if let Some(after_tick) = compute_point_shift(
                tempo.id.0,
                tempo.tick,
                request.kind,
                request.anchor_tick,
                range_end,
                request.duration_ticks,
            )? {
                let before_tick = tempo.tick;
                tempo.tick = after_tick;
                shifted_entities.push(EntityShiftDelta {
                    kind: LinkedShiftKind::TempoPoint,
                    entity_id: tempo.id.0,
                    track_id: None,
                    before_tick,
                    after_tick,
                    signed_delta: i128::from(after_tick) - i128::from(before_tick),
                });
            }
        }
    }

    next.revision = snapshot
        .revision
        .checked_add(1)
        .ok_or(RippleEditError::TickOverflow {
            entity_id: 0,
            tick: snapshot.revision,
            delta: 1,
        })?;

    trimmed_clips.sort_by_key(|item| (item.track_id, item.clip_id));
    shifted_entities.sort_by_key(|item| (item.kind.rank(), item.track_id, item.entity_id));

    let shifted_clip_count = shifted_entities
        .iter()
        .filter(|item| item.kind == LinkedShiftKind::Clip)
        .count();
    let shifted_marker_count = shifted_entities
        .iter()
        .filter(|item| item.kind == LinkedShiftKind::Marker)
        .count();
    let shifted_tempo_count = shifted_entities
        .iter()
        .filter(|item| item.kind == LinkedShiftKind::TempoPoint)
        .count();

    let mut summary = RippleDiffSummary {
        base_revision: snapshot.revision,
        next_revision: next.revision,
        phase: RippleEditPhase::Applied,
        scope: request.scope,
        kind: request.kind,
        anchor_tick: request.anchor_tick,
        duration_ticks: request.duration_ticks,
        affected_tracks,
        skipped_locked_tracks,
        removed_clips,
        split_created_clips,
        trimmed_clips,
        shifted_entities,
        shifted_clip_count,
        shifted_marker_count,
        shifted_tempo_count,
        digest_hex: String::new(),
    };
    summary.digest_hex = compute_summary_digest(&summary);

    Ok(RippleEditOutcome {
        snapshot: next,
        summary,
    })
}

fn resolve_scope(
    snapshot: &TimelineSnapshot,
    scope: RippleScope,
) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), RippleEditError> {
    let mut affected = BTreeSet::new();
    let mut skipped = BTreeSet::new();

    match scope {
        RippleScope::SingleTrack(track_id) => {
            let Some(track) = snapshot.tracks.get(&track_id) else {
                return Err(RippleEditError::TrackNotFound(track_id));
            };
            if track.is_protected() {
                return Err(RippleEditError::TargetTrackLocked(track_id));
            }
            affected.insert(track_id);
        }
        RippleScope::LockedGroup(group_id) => {
            let Some(group) = snapshot.groups.get(&group_id) else {
                return Err(RippleEditError::GroupNotFound(group_id));
            };
            if group.member_tracks.is_empty() {
                return Err(RippleEditError::GroupEmpty(group_id));
            }
            for track_id in &group.member_tracks {
                let Some(track) = snapshot.tracks.get(track_id) else {
                    return Err(RippleEditError::TrackNotFound(*track_id));
                };
                if track.is_protected() {
                    skipped.insert(*track_id);
                } else {
                    affected.insert(*track_id);
                }
            }
            if affected.is_empty() {
                return Err(RippleEditError::NoUnlockedTracks);
            }
        }
        RippleScope::AllUnlockedTracks => {
            for (track_id, track) in &snapshot.tracks {
                if track.is_protected() {
                    skipped.insert(*track_id);
                } else {
                    affected.insert(*track_id);
                }
            }
            if affected.is_empty() {
                return Err(RippleEditError::NoUnlockedTracks);
            }
        }
    }

    Ok((affected, skipped))
}

fn compute_point_shift(
    entity_id: u64,
    tick: u64,
    kind: RippleOperationKind,
    anchor_tick: u64,
    range_end: u64,
    duration_ticks: u64,
) -> Result<Option<u64>, RippleEditError> {
    match kind {
        RippleOperationKind::Insert => {
            if tick >= anchor_tick {
                let shifted =
                    tick.checked_add(duration_ticks)
                        .ok_or(RippleEditError::TickOverflow {
                            entity_id,
                            tick,
                            delta: duration_ticks,
                        })?;
                Ok(Some(shifted))
            } else {
                Ok(None)
            }
        }
        RippleOperationKind::Delete => {
            if tick >= range_end {
                let shifted =
                    tick.checked_sub(duration_ticks)
                        .ok_or(RippleEditError::TickUnderflow {
                            entity_id,
                            tick,
                            delta: duration_ticks,
                        })?;
                Ok(Some(shifted))
            } else if tick > anchor_tick {
                Ok(Some(anchor_tick))
            } else {
                Ok(None)
            }
        }
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_summary_digest(summary: &RippleDiffSummary) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, &summary.base_revision.to_le_bytes());
    fnv1a_update(&mut hash, &summary.next_revision.to_le_bytes());
    match summary.phase {
        RippleEditPhase::Idle => fnv1a_update(&mut hash, &[0]),
        RippleEditPhase::Applied => fnv1a_update(&mut hash, &[1]),
        RippleEditPhase::RolledBack => fnv1a_update(&mut hash, &[2]),
    }
    match summary.scope {
        RippleScope::SingleTrack(id) => {
            fnv1a_update(&mut hash, &[1]);
            fnv1a_update(&mut hash, &id.0.to_le_bytes());
        }
        RippleScope::LockedGroup(id) => {
            fnv1a_update(&mut hash, &[2]);
            fnv1a_update(&mut hash, &id.0.to_le_bytes());
        }
        RippleScope::AllUnlockedTracks => {
            fnv1a_update(&mut hash, &[3]);
        }
    }
    match summary.kind {
        RippleOperationKind::Delete => fnv1a_update(&mut hash, &[1]),
        RippleOperationKind::Insert => fnv1a_update(&mut hash, &[2]),
    }
    fnv1a_update(&mut hash, &summary.anchor_tick.to_le_bytes());
    fnv1a_update(&mut hash, &summary.duration_ticks.to_le_bytes());
    for id in &summary.affected_tracks {
        fnv1a_update(&mut hash, &[10]);
        fnv1a_update(&mut hash, &id.0.to_le_bytes());
    }
    for id in &summary.skipped_locked_tracks {
        fnv1a_update(&mut hash, &[11]);
        fnv1a_update(&mut hash, &id.0.to_le_bytes());
    }
    for id in &summary.removed_clips {
        fnv1a_update(&mut hash, &[12]);
        fnv1a_update(&mut hash, &id.0.to_le_bytes());
    }
    for id in &summary.split_created_clips {
        fnv1a_update(&mut hash, &[13]);
        fnv1a_update(&mut hash, &id.0.to_le_bytes());
    }
    for trim in &summary.trimmed_clips {
        fnv1a_update(&mut hash, &[14]);
        fnv1a_update(&mut hash, &trim.track_id.0.to_le_bytes());
        fnv1a_update(&mut hash, &trim.clip_id.0.to_le_bytes());
        fnv1a_update(&mut hash, &trim.before_start.to_le_bytes());
        fnv1a_update(&mut hash, &trim.before_end.to_le_bytes());
        fnv1a_update(&mut hash, &trim.after_start.to_le_bytes());
        fnv1a_update(&mut hash, &trim.after_end.to_le_bytes());
    }
    for shift in &summary.shifted_entities {
        fnv1a_update(&mut hash, &[15, shift.kind.rank()]);
        fnv1a_update(&mut hash, &shift.entity_id.to_le_bytes());
        match shift.track_id {
            Some(tid) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &tid.0.to_le_bytes());
            }
            None => fnv1a_update(&mut hash, &[0]),
        }
        fnv1a_update(&mut hash, &shift.before_tick.to_le_bytes());
        fnv1a_update(&mut hash, &shift.after_tick.to_le_bytes());
        fnv1a_update(&mut hash, &shift.signed_delta.to_le_bytes());
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
