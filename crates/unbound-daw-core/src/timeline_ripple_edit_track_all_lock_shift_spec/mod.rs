use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RippleMode {
    Off,
    PerTrack,
    AllTracks,
}

impl RippleMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::PerTrack => "单轨波纹",
            Self::AllTracks => "全轨波纹",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipEdge {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockPolicy {
    SkipLockedTracksAndEntities,
    SkipLockedTracksOnly,
    RejectIfLockedAffected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ZeroClampPolicy {
    ClampToZero,
    RejectNegative,
    LimitDeltaToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerRipplePolicy {
    FollowScope,
    GlobalOnlyInAllTracks,
    NeverShift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    Cue,
    Section,
    LoopStart,
    LoopEnd,
    TempoAnchor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleConfig {
    pub mode: RippleMode,
    pub lock_policy: LockPolicy,
    pub zero_clamp_policy: ZeroClampPolicy,
    pub marker_policy: MarkerRipplePolicy,
    pub min_clip_duration: i64,
    pub max_undo_depth: usize,
    pub shift_automation: bool,
    pub include_boundary_items: bool,
}

impl Default for RippleConfig {
    fn default() -> Self {
        Self {
            mode: RippleMode::PerTrack,
            lock_policy: LockPolicy::SkipLockedTracksAndEntities,
            zero_clamp_policy: ZeroClampPolicy::ClampToZero,
            marker_policy: MarkerRipplePolicy::FollowScope,
            min_clip_duration: 1,
            max_undo_depth: 128,
            shift_automation: true,
            include_boundary_items: true,
        }
    }
}

impl RippleConfig {
    pub fn validate(&self) -> Result<(), RippleError> {
        if self.min_clip_duration <= 0 {
            return Err(RippleError::InvalidConfig(String::from(
                "最小片段时长必须大于零",
            )));
        }
        if self.max_undo_depth == 0 {
            return Err(RippleError::InvalidConfig(String::from(
                "最大撤销栈深度必须大于零",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineTrack {
    pub id: TrackId,
    pub name: String,
    pub order_index: usize,
    pub locked: bool,
    pub ripple_exempt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub name: String,
    pub start: i64,
    pub duration: i64,
    pub source_offset: i64,
    pub locked: bool,
}

impl TimelineClip {
    pub fn end(&self) -> i64 {
        self.start.saturating_add(self.duration)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub track_id: TrackId,
    pub lane_id: LaneId,
    pub position: i64,
    pub value_bps: i64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub position: i64,
    pub label: String,
    pub kind: MarkerKind,
    pub track_scope: Option<TrackId>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleEditOp {
    InsertGap {
        anchor_track: TrackId,
        position: i64,
        length: i64,
    },
    DeleteRange {
        anchor_track: TrackId,
        start: i64,
        end: i64,
        remove_fully_inside: bool,
    },
    TrimEdge {
        anchor_track: TrackId,
        clip_id: ClipId,
        edge: ClipEdge,
        new_position: i64,
    },
    ShiftDownstream {
        anchor_track: TrackId,
        pivot: i64,
        delta: i64,
    },
}

impl RippleEditOp {
    pub fn kind_label_zh(&self) -> &'static str {
        match self {
            Self::InsertGap { .. } => "插入空白",
            Self::DeleteRange { .. } => "删除区间",
            Self::TrimEdge { .. } => "修剪边界",
            Self::ShiftDownstream { .. } => "连锁平移",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleError {
    InvalidConfig(String),
    TrackAlreadyExists(TrackId),
    TrackNotFound(TrackId),
    ClipAlreadyExists(ClipId),
    ClipNotFound(ClipId),
    AutomationPointAlreadyExists(AutomationPointId),
    MarkerAlreadyExists(MarkerId),
    InvalidPosition(String),
    InvalidRange(String),
    InvalidDuration(String),
    ArithmeticOverflow(String),
    LockedProtected(String),
    NegativeTimelineBlocked(String),
    ClipTrackMismatch(String),
    EmptyUndoStack,
    EmptyRedoStack,
    SnapshotMismatch(String),
}

impl fmt::Display for RippleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "波纹配置无效：{msg}"),
            Self::TrackAlreadyExists(id) => write!(f, "轨道编号已存在：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到轨道：{}", id.0),
            Self::ClipAlreadyExists(id) => write!(f, "片段编号已存在：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到片段：{}", id.0),
            Self::AutomationPointAlreadyExists(id) => write!(f, "自动化点编号已存在：{}", id.0),
            Self::MarkerAlreadyExists(id) => write!(f, "标记点编号已存在：{}", id.0),
            Self::InvalidPosition(msg) => write!(f, "时间线位置无效：{msg}"),
            Self::InvalidRange(msg) => write!(f, "时间线区间无效：{msg}"),
            Self::InvalidDuration(msg) => write!(f, "时长参数无效：{msg}"),
            Self::ArithmeticOverflow(msg) => write!(f, "时间线计算溢出：{msg}"),
            Self::LockedProtected(msg) => write!(f, "锁定保护阻止操作：{msg}"),
            Self::NegativeTimelineBlocked(msg) => write!(f, "负时间线零点保护阻止操作：{msg}"),
            Self::ClipTrackMismatch(msg) => write!(f, "片段与目标轨道不匹配：{msg}"),
            Self::EmptyUndoStack => write!(f, "撤销栈为空，无法执行撤销"),
            Self::EmptyRedoStack => write!(f, "重做栈为空，无法执行重做"),
            Self::SnapshotMismatch(msg) => write!(f, "撤销快照与当前状态不一致：{msg}"),
        }
    }
}

impl std::error::Error for RippleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipDelta {
    Shifted {
        id: ClipId,
        before_start: i64,
        after_start: i64,
    },
    Resized {
        before: TimelineClip,
        after: TimelineClip,
    },
    Removed {
        snapshot: TimelineClip,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationDelta {
    Shifted {
        id: AutomationPointId,
        before_position: i64,
        after_position: i64,
    },
    Removed {
        snapshot: AutomationPoint,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerDelta {
    Shifted {
        id: MarkerId,
        before_position: i64,
        after_position: i64,
    },
    Removed {
        snapshot: TimelineMarker,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClampEvent {
    pub entity_kind: &'static str,
    pub entity_id: u64,
    pub original_position: i64,
    pub requested_delta: i64,
    pub clamped_position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockSkipEvent {
    pub entity_kind: &'static str,
    pub entity_id: u64,
    pub track_id: Option<TrackId>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleUndoSnapshot {
    pub sequence_no: u64,
    pub mode: RippleMode,
    pub op_label: String,
    pub anchor_track: TrackId,
    pub pivot_position: i64,
    pub requested_delta: i64,
    pub effective_delta: i64,
    pub before_fingerprint: String,
    pub after_fingerprint: String,
    pub clip_deltas: Vec<ClipDelta>,
    pub automation_deltas: Vec<AutomationDelta>,
    pub marker_deltas: Vec<MarkerDelta>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub lock_skips: Vec<LockSkipEvent>,
    pub clamp_events: Vec<ClampEvent>,
}

impl RippleUndoSnapshot {
    pub fn total_changes(&self) -> usize {
        self.clip_deltas.len() + self.automation_deltas.len() + self.marker_deltas.len()
    }

    pub fn is_noop(&self) -> bool {
        self.clip_deltas.is_empty()
            && self.automation_deltas.is_empty()
            && self.marker_deltas.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleApplyReport {
    pub snapshot: RippleUndoSnapshot,
    pub shifted_clips: usize,
    pub resized_clips: usize,
    pub removed_clips: usize,
    pub shifted_automation_points: usize,
    pub removed_automation_points: usize,
    pub shifted_markers: usize,
    pub removed_markers: usize,
    pub clamped_count: usize,
    pub skipped_locked_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleTimelineState {
    config: RippleConfig,
    tracks: BTreeMap<TrackId, TimelineTrack>,
    clips: BTreeMap<ClipId, TimelineClip>,
    automation_points: BTreeMap<AutomationPointId, AutomationPoint>,
    markers: BTreeMap<MarkerId, TimelineMarker>,
    undo_stack: Vec<RippleUndoSnapshot>,
    redo_stack: Vec<RippleUndoSnapshot>,
    next_sequence_no: u64,
}

impl RippleTimelineState {
    pub fn new(config: RippleConfig) -> Result<Self, RippleError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            automation_points: BTreeMap::new(),
            markers: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_sequence_no: 1,
        })
    }

    pub fn config(&self) -> &RippleConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: RippleConfig) -> Result<(), RippleError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: RippleMode) {
        self.config.mode = mode;
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TimelineTrack> {
        &self.tracks
    }

    pub fn clips(&self) -> &BTreeMap<ClipId, TimelineClip> {
        &self.clips
    }

    pub fn automation_points(&self) -> &BTreeMap<AutomationPointId, AutomationPoint> {
        &self.automation_points
    }

    pub fn markers(&self) -> &BTreeMap<MarkerId, TimelineMarker> {
        &self.markers
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn last_undo_snapshot(&self) -> Option<&RippleUndoSnapshot> {
        self.undo_stack.last()
    }

    pub fn add_track(&mut self, track: TimelineTrack) -> Result<(), RippleError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RippleError::TrackAlreadyExists(track.id));
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn set_track_locked(&mut self, track_id: TrackId, locked: bool) -> Result<(), RippleError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_ripple_exempt(
        &mut self,
        track_id: TrackId,
        exempt: bool,
    ) -> Result<(), RippleError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleError::TrackNotFound(track_id))?;
        track.ripple_exempt = exempt;
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), RippleError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(RippleError::ClipAlreadyExists(clip.id));
        }
        if clip.start < 0 {
            return Err(RippleError::InvalidPosition(String::from(
                "片段起点不能为负数",
            )));
        }
        if clip.duration < self.config.min_clip_duration {
            return Err(RippleError::InvalidDuration(format!(
                "片段时长 {} 小于最小允许时长 {}",
                clip.duration, self.config.min_clip_duration
            )));
        }
        if clip.source_offset < 0 {
            return Err(RippleError::InvalidPosition(String::from(
                "片段素材偏移不能为负数",
            )));
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_automation_point(&mut self, point: AutomationPoint) -> Result<(), RippleError> {
        if !self.tracks.contains_key(&point.track_id) {
            return Err(RippleError::TrackNotFound(point.track_id));
        }
        if self.automation_points.contains_key(&point.id) {
            return Err(RippleError::AutomationPointAlreadyExists(point.id));
        }
        if point.position < 0 {
            return Err(RippleError::InvalidPosition(String::from(
                "自动化点位置不能为负数",
            )));
        }
        self.automation_points.insert(point.id, point);
        Ok(())
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleError> {
        if let Some(track_id) = marker.track_scope
            && !self.tracks.contains_key(&track_id)
        {
            return Err(RippleError::TrackNotFound(track_id));
        }
        if self.markers.contains_key(&marker.id) {
            return Err(RippleError::MarkerAlreadyExists(marker.id));
        }
        if marker.position < 0 {
            return Err(RippleError::InvalidPosition(String::from(
                "标记点位置不能为负数",
            )));
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn state_fingerprint(&self) -> String {
        let mut h: u64 = 0xcbf29ce484222325;
        fn feed(h: &mut u64, bytes: &[u8]) {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x100000001b3);
            }
        }
        feed(&mut h, b"tracks");
        for track in self.tracks.values() {
            feed(&mut h, &track.id.0.to_le_bytes());
            feed(&mut h, track.name.as_bytes());
            feed(&mut h, &(track.order_index as u64).to_le_bytes());
            feed(
                &mut h,
                &[u8::from(track.locked), u8::from(track.ripple_exempt)],
            );
        }
        feed(&mut h, b"clips");
        for clip in self.clips.values() {
            feed(&mut h, &clip.id.0.to_le_bytes());
            feed(&mut h, &clip.track_id.0.to_le_bytes());
            feed(&mut h, clip.name.as_bytes());
            feed(&mut h, &clip.start.to_le_bytes());
            feed(&mut h, &clip.duration.to_le_bytes());
            feed(&mut h, &clip.source_offset.to_le_bytes());
            feed(&mut h, &[u8::from(clip.locked)]);
        }
        feed(&mut h, b"auto");
        for pt in self.automation_points.values() {
            feed(&mut h, &pt.id.0.to_le_bytes());
            feed(&mut h, &pt.track_id.0.to_le_bytes());
            feed(&mut h, &pt.lane_id.0.to_le_bytes());
            feed(&mut h, &pt.position.to_le_bytes());
            feed(&mut h, &pt.value_bps.to_le_bytes());
            feed(&mut h, &[u8::from(pt.locked)]);
        }
        feed(&mut h, b"markers");
        for mk in self.markers.values() {
            feed(&mut h, &mk.id.0.to_le_bytes());
            feed(&mut h, &mk.position.to_le_bytes());
            feed(&mut h, mk.label.as_bytes());
            let scope_tag = match mk.track_scope {
                Some(t) => t.0,
                None => u64::MAX,
            };
            feed(&mut h, &scope_tag.to_le_bytes());
            feed(&mut h, &[u8::from(mk.locked)]);
        }
        format!("ripple-v1:{h:016x}")
    }

    pub fn apply_edit(&mut self, op: RippleEditOp) -> Result<RippleApplyReport, RippleError> {
        let before_fingerprint = self.state_fingerprint();
        let mut plan = self.build_plan(&op, &before_fingerprint)?;
        self.commit_deltas(&plan.snapshot)?;
        plan.snapshot.after_fingerprint = self.state_fingerprint();
        if !plan.snapshot.is_noop() {
            self.push_undo(plan.snapshot.clone());
            self.redo_stack.clear();
        }
        Ok(plan)
    }

    pub fn undo_last(&mut self) -> Result<RippleUndoSnapshot, RippleError> {
        let snapshot = self.undo_stack.pop().ok_or(RippleError::EmptyUndoStack)?;
        let current_fp = self.state_fingerprint();
        if current_fp != snapshot.after_fingerprint {
            self.undo_stack.push(snapshot);
            return Err(RippleError::SnapshotMismatch(String::from(
                "当前时间线指纹与待撤销快照的后置指纹不匹配",
            )));
        }
        self.revert_deltas(&snapshot)?;
        let restored_fp = self.state_fingerprint();
        if restored_fp != snapshot.before_fingerprint {
            let _ = self.commit_deltas(&snapshot);
            self.undo_stack.push(snapshot);
            return Err(RippleError::SnapshotMismatch(String::from(
                "撤销回滚后的时间线指纹与前置指纹不匹配",
            )));
        }
        self.redo_stack.push(snapshot.clone());
        Ok(snapshot)
    }

    pub fn redo_last(&mut self) -> Result<RippleUndoSnapshot, RippleError> {
        let snapshot = self.redo_stack.pop().ok_or(RippleError::EmptyRedoStack)?;
        let current_fp = self.state_fingerprint();
        if current_fp != snapshot.before_fingerprint {
            self.redo_stack.push(snapshot);
            return Err(RippleError::SnapshotMismatch(String::from(
                "当前时间线指纹与待重做快照的前置指纹不匹配",
            )));
        }
        self.commit_deltas(&snapshot)?;
        let after_fp = self.state_fingerprint();
        if after_fp != snapshot.after_fingerprint {
            let _ = self.revert_deltas(&snapshot);
            self.redo_stack.push(snapshot);
            return Err(RippleError::SnapshotMismatch(String::from(
                "重做应用后的时间线指纹与后置指纹不匹配",
            )));
        }
        self.undo_stack.push(snapshot.clone());
        Ok(snapshot)
    }

    pub fn is_track_in_ripple_scope(&self, anchor_track: TrackId, target_track: TrackId) -> bool {
        match self.config.mode {
            RippleMode::Off => false,
            RippleMode::PerTrack => target_track == anchor_track,
            RippleMode::AllTracks => true,
        }
    }

    pub fn track_has_overlapping_clips(&self, track_id: TrackId) -> Vec<(ClipId, ClipId)> {
        let mut list: Vec<&TimelineClip> = self
            .clips
            .values()
            .filter(|c| c.track_id == track_id)
            .collect();
        list.sort_by_key(|c| (c.start, c.id.0));
        let mut overlaps = Vec::new();
        for i in 0..list.len() {
            let a = list[i];
            let a_end = a.end();
            for b in list.iter().skip(i + 1) {
                if b.start < a_end {
                    overlaps.push((a.id, b.id));
                } else {
                    break;
                }
            }
        }
        overlaps
    }

    fn push_undo(&mut self, snapshot: RippleUndoSnapshot) {
        self.undo_stack.push(snapshot);
        while self.undo_stack.len() > self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
    }

    fn check_track_exists(&self, track_id: TrackId) -> Result<&TimelineTrack, RippleError> {
        self.tracks
            .get(&track_id)
            .ok_or(RippleError::TrackNotFound(track_id))
    }

    fn marker_in_scope(&self, anchor_track: TrackId, marker: &TimelineMarker) -> bool {
        match self.config.mode {
            RippleMode::Off => false,
            RippleMode::PerTrack => match self.config.marker_policy {
                MarkerRipplePolicy::FollowScope => marker.track_scope == Some(anchor_track),
                MarkerRipplePolicy::GlobalOnlyInAllTracks => false,
                MarkerRipplePolicy::NeverShift => false,
            },
            RippleMode::AllTracks => match self.config.marker_policy {
                MarkerRipplePolicy::FollowScope => true,
                MarkerRipplePolicy::GlobalOnlyInAllTracks => marker.track_scope.is_none(),
                MarkerRipplePolicy::NeverShift => false,
            },
        }
    }

    fn is_downstream(&self, position: i64, pivot: i64) -> bool {
        if self.config.include_boundary_items {
            position >= pivot
        } else {
            position > pivot
        }
    }

    fn should_skip_track(
        &self,
        track: &TimelineTrack,
        skipped_locked_tracks: &mut BTreeSet<TrackId>,
    ) -> Result<bool, RippleError> {
        if track.locked {
            if self.config.lock_policy == LockPolicy::RejectIfLockedAffected {
                return Err(RippleError::LockedProtected(format!(
                    "轨道 {}（编号 {}）已锁定，禁止波纹位移",
                    track.name, track.id.0
                )));
            }
            skipped_locked_tracks.insert(track.id);
            return Ok(true);
        }
        if track.ripple_exempt {
            return Ok(true);
        }
        Ok(false)
    }

    fn should_skip_entity_lock(
        &self,
        locked: bool,
        entity_kind: &'static str,
        entity_id: u64,
        track_id: Option<TrackId>,
        lock_skips: &mut Vec<LockSkipEvent>,
    ) -> Result<bool, RippleError> {
        if !locked {
            return Ok(false);
        }
        match self.config.lock_policy {
            LockPolicy::RejectIfLockedAffected => Err(RippleError::LockedProtected(format!(
                "{entity_kind}（编号 {entity_id}）已锁定，禁止波纹编辑"
            ))),
            LockPolicy::SkipLockedTracksAndEntities => {
                lock_skips.push(LockSkipEvent {
                    entity_kind,
                    entity_id,
                    track_id,
                    reason: String::from("对象已锁定，已豁免波纹位移"),
                });
                Ok(true)
            }
            LockPolicy::SkipLockedTracksOnly => Ok(false),
        }
    }

    fn resolve_shifted_pos(
        &self,
        entity_kind: &'static str,
        entity_id: u64,
        original_pos: i64,
        delta: i64,
        clamp_events: &mut Vec<ClampEvent>,
    ) -> Result<i64, RippleError> {
        let raw = original_pos
            .checked_add(delta)
            .ok_or_else(|| RippleError::ArithmeticOverflow(String::from("计算位移后位置溢出")))?;
        if raw >= 0 {
            return Ok(raw);
        }
        match self.config.zero_clamp_policy {
            ZeroClampPolicy::ClampToZero => {
                clamp_events.push(ClampEvent {
                    entity_kind,
                    entity_id,
                    original_position: original_pos,
                    requested_delta: delta,
                    clamped_position: 0,
                });
                Ok(0)
            }
            ZeroClampPolicy::RejectNegative => Err(RippleError::NegativeTimelineBlocked(format!(
                "{entity_kind}（编号 {entity_id}）位移后位置 {raw} 小于零点"
            ))),
            ZeroClampPolicy::LimitDeltaToZero => {
                clamp_events.push(ClampEvent {
                    entity_kind,
                    entity_id,
                    original_position: original_pos,
                    requested_delta: delta,
                    clamped_position: 0,
                });
                Ok(0)
            }
        }
    }

    fn compute_effective_delta(
        &self,
        anchor_track: TrackId,
        pivot: i64,
        requested_delta: i64,
        excluded_clip: Option<ClipId>,
    ) -> Result<i64, RippleError> {
        if requested_delta >= 0
            || self.config.zero_clamp_policy != ZeroClampPolicy::LimitDeltaToZero
        {
            return Ok(requested_delta);
        }
        let mut min_headroom: Option<i64> = None;
        for clip in self.clips.values() {
            if Some(clip.id) == excluded_clip {
                continue;
            }
            if !self.is_track_in_ripple_scope(anchor_track, clip.track_id) {
                continue;
            }
            let Some(track) = self.tracks.get(&clip.track_id) else {
                continue;
            };
            if track.locked || track.ripple_exempt {
                continue;
            }
            if self.config.lock_policy == LockPolicy::SkipLockedTracksAndEntities && clip.locked {
                continue;
            }
            if self.is_downstream(clip.start, pivot) {
                min_headroom = Some(match min_headroom {
                    Some(cur) => cur.min(clip.start),
                    None => clip.start,
                });
            }
        }
        if self.config.shift_automation {
            for pt in self.automation_points.values() {
                if !self.is_track_in_ripple_scope(anchor_track, pt.track_id) {
                    continue;
                }
                let Some(track) = self.tracks.get(&pt.track_id) else {
                    continue;
                };
                if track.locked || track.ripple_exempt {
                    continue;
                }
                if self.config.lock_policy == LockPolicy::SkipLockedTracksAndEntities && pt.locked {
                    continue;
                }
                if self.is_downstream(pt.position, pivot) {
                    min_headroom = Some(match min_headroom {
                        Some(cur) => cur.min(pt.position),
                        None => pt.position,
                    });
                }
            }
        }
        for mk in self.markers.values() {
            if !self.marker_in_scope(anchor_track, mk) {
                continue;
            }
            if let Some(tid) = mk.track_scope
                && let Some(track) = self.tracks.get(&tid)
                && (track.locked || track.ripple_exempt)
            {
                continue;
            }
            if self.config.lock_policy == LockPolicy::SkipLockedTracksAndEntities && mk.locked {
                continue;
            }
            if self.is_downstream(mk.position, pivot) {
                min_headroom = Some(match min_headroom {
                    Some(cur) => cur.min(mk.position),
                    None => mk.position,
                });
            }
        }
        match min_headroom {
            Some(headroom) => {
                let max_left = -headroom;
                if requested_delta < max_left {
                    Ok(max_left)
                } else {
                    Ok(requested_delta)
                }
            }
            None => Ok(requested_delta),
        }
    }

    fn build_plan(
        &self,
        op: &RippleEditOp,
        before_fingerprint: &str,
    ) -> Result<RippleApplyReport, RippleError> {
        let mut clip_deltas = Vec::new();
        let mut automation_deltas = Vec::new();
        let mut marker_deltas = Vec::new();
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut lock_skips = Vec::new();
        let mut clamp_events = Vec::new();
        let mut excluded_clips = BTreeSet::new();

        let (anchor_track, pivot, requested_delta) = match op {
            RippleEditOp::InsertGap {
                anchor_track,
                position,
                length,
            } => {
                let anchor = self.check_track_exists(*anchor_track)?;
                if *position < 0 {
                    return Err(RippleError::InvalidPosition(String::from(
                        "插入位置不能为负数",
                    )));
                }
                if *length <= 0 {
                    return Err(RippleError::InvalidDuration(String::from(
                        "插入空白长度必须大于零",
                    )));
                }
                if self.config.mode == RippleMode::PerTrack && anchor.locked {
                    return Err(RippleError::LockedProtected(format!(
                        "锚点轨道 {}（编号 {}）已锁定，无法插入空白",
                        anchor.name, anchor.id.0
                    )));
                }
                (*anchor_track, *position, *length)
            }
            RippleEditOp::DeleteRange {
                anchor_track,
                start,
                end,
                remove_fully_inside,
            } => {
                let anchor = self.check_track_exists(*anchor_track)?;
                if *start < 0 || *end < 0 {
                    return Err(RippleError::InvalidRange(String::from(
                        "删除区间起止点不能为负数",
                    )));
                }
                if *end <= *start {
                    return Err(RippleError::InvalidRange(String::from(
                        "删除区间结束位置必须大于起始位置",
                    )));
                }
                if self.config.mode == RippleMode::PerTrack && anchor.locked {
                    return Err(RippleError::LockedProtected(format!(
                        "锚点轨道 {}（编号 {}）已锁定，无法删除区间",
                        anchor.name, anchor.id.0
                    )));
                }
                let length = end.checked_sub(*start).ok_or_else(|| {
                    RippleError::ArithmeticOverflow(String::from("计算区间长度溢出"))
                })?;

                if *remove_fully_inside {
                    for clip in self.clips.values() {
                        let affected_track = match self.config.mode {
                            RippleMode::Off | RippleMode::PerTrack => {
                                clip.track_id == *anchor_track
                            }
                            RippleMode::AllTracks => true,
                        };
                        if !affected_track {
                            continue;
                        }
                        if clip.start >= *start && clip.end() <= *end {
                            let Some(track) = self.tracks.get(&clip.track_id) else {
                                continue;
                            };
                            if self.should_skip_track(track, &mut skipped_locked_tracks)? {
                                continue;
                            }
                            if self.should_skip_entity_lock(
                                clip.locked,
                                "片段",
                                clip.id.0,
                                Some(clip.track_id),
                                &mut lock_skips,
                            )? {
                                excluded_clips.insert(clip.id);
                                continue;
                            }
                            excluded_clips.insert(clip.id);
                            clip_deltas.push(ClipDelta::Removed {
                                snapshot: clip.clone(),
                            });
                        }
                    }
                    if self.config.shift_automation {
                        for pt in self.automation_points.values() {
                            let affected_track = match self.config.mode {
                                RippleMode::Off | RippleMode::PerTrack => {
                                    pt.track_id == *anchor_track
                                }
                                RippleMode::AllTracks => true,
                            };
                            if !affected_track {
                                continue;
                            }
                            if pt.position >= *start && pt.position < *end {
                                let Some(track) = self.tracks.get(&pt.track_id) else {
                                    continue;
                                };
                                if self.should_skip_track(track, &mut skipped_locked_tracks)? {
                                    continue;
                                }
                                if self.should_skip_entity_lock(
                                    pt.locked,
                                    "自动化点",
                                    pt.id.0,
                                    Some(pt.track_id),
                                    &mut lock_skips,
                                )? {
                                    continue;
                                }
                                automation_deltas.push(AutomationDelta::Removed {
                                    snapshot: pt.clone(),
                                });
                            }
                        }
                    }
                    for mk in self.markers.values() {
                        if !self.marker_in_scope(*anchor_track, mk) {
                            continue;
                        }
                        if mk.position >= *start && mk.position < *end {
                            if let Some(tid) = mk.track_scope
                                && let Some(track) = self.tracks.get(&tid)
                                && self.should_skip_track(track, &mut skipped_locked_tracks)?
                            {
                                continue;
                            }
                            if self.should_skip_entity_lock(
                                mk.locked,
                                "标记点",
                                mk.id.0,
                                mk.track_scope,
                                &mut lock_skips,
                            )? {
                                continue;
                            }
                            marker_deltas.push(MarkerDelta::Removed {
                                snapshot: mk.clone(),
                            });
                        }
                    }
                }
                (*anchor_track, *end, -length)
            }
            RippleEditOp::TrimEdge {
                anchor_track,
                clip_id,
                edge,
                new_position,
            } => {
                let anchor = self.check_track_exists(*anchor_track)?;
                if anchor.locked {
                    return Err(RippleError::LockedProtected(format!(
                        "轨道 {}（编号 {}）已锁定，无法修剪片段",
                        anchor.name, anchor.id.0
                    )));
                }
                if *new_position < 0 {
                    return Err(RippleError::InvalidPosition(String::from(
                        "修剪后的边界位置不能为负数",
                    )));
                }
                let clip = self
                    .clips
                    .get(clip_id)
                    .ok_or(RippleError::ClipNotFound(*clip_id))?;
                if clip.track_id != *anchor_track {
                    return Err(RippleError::ClipTrackMismatch(format!(
                        "片段 {} 属于轨道 {}，而非 {}",
                        clip.id.0, clip.track_id.0, anchor_track.0
                    )));
                }
                if clip.locked {
                    return Err(RippleError::LockedProtected(format!(
                        "片段 {}（编号 {}）已锁定，无法修剪边界",
                        clip.name, clip.id.0
                    )));
                }
                let old_start = clip.start;
                let old_end = clip.end();
                excluded_clips.insert(*clip_id);
                match edge {
                    ClipEdge::End => {
                        let new_duration =
                            new_position.checked_sub(old_start).ok_or_else(|| {
                                RippleError::ArithmeticOverflow(String::from("计算修剪后时长溢出"))
                            })?;
                        if new_duration < self.config.min_clip_duration {
                            return Err(RippleError::InvalidDuration(format!(
                                "修剪后片段时长 {new_duration} 小于最小允许时长 {}",
                                self.config.min_clip_duration
                            )));
                        }
                        let mut after = clip.clone();
                        after.duration = new_duration;
                        clip_deltas.push(ClipDelta::Resized {
                            before: clip.clone(),
                            after,
                        });
                        let delta = new_position.checked_sub(old_end).ok_or_else(|| {
                            RippleError::ArithmeticOverflow(String::from("计算修剪位移量溢出"))
                        })?;
                        (*anchor_track, old_end, delta)
                    }
                    ClipEdge::Start => {
                        let delta = new_position.checked_sub(old_start).ok_or_else(|| {
                            RippleError::ArithmeticOverflow(String::from("计算修剪位移量溢出"))
                        })?;
                        let new_duration = old_end.checked_sub(*new_position).ok_or_else(|| {
                            RippleError::ArithmeticOverflow(String::from("计算修剪后时长溢出"))
                        })?;
                        if new_duration < self.config.min_clip_duration {
                            return Err(RippleError::InvalidDuration(format!(
                                "修剪后片段时长 {new_duration} 小于最小允许时长 {}",
                                self.config.min_clip_duration
                            )));
                        }
                        let new_source_offset = clip
                            .source_offset
                            .checked_add(delta)
                            .ok_or_else(|| {
                                RippleError::ArithmeticOverflow(String::from(
                                    "计算修剪后素材偏移溢出",
                                ))
                            })?
                            .max(0);
                        let mut after = clip.clone();
                        after.start = *new_position;
                        after.duration = new_duration;
                        after.source_offset = new_source_offset;
                        clip_deltas.push(ClipDelta::Resized {
                            before: clip.clone(),
                            after,
                        });
                        (*anchor_track, old_end, 0)
                    }
                }
            }
            RippleEditOp::ShiftDownstream {
                anchor_track,
                pivot,
                delta,
            } => {
                let anchor = self.check_track_exists(*anchor_track)?;
                if *pivot < 0 {
                    return Err(RippleError::InvalidPosition(String::from(
                        "连锁平移基准点不能为负数",
                    )));
                }
                if self.config.mode == RippleMode::PerTrack && anchor.locked {
                    return Err(RippleError::LockedProtected(format!(
                        "锚点轨道 {}（编号 {}）已锁定，无法执行连锁平移",
                        anchor.name, anchor.id.0
                    )));
                }
                (*anchor_track, *pivot, *delta)
            }
        };

        let excluded_for_delta = if let RippleEditOp::TrimEdge { clip_id, .. } = op {
            Some(*clip_id)
        } else {
            None
        };
        let effective_delta = if self.config.mode == RippleMode::Off || requested_delta == 0 {
            0
        } else {
            self.compute_effective_delta(anchor_track, pivot, requested_delta, excluded_for_delta)?
        };

        if self.config.mode != RippleMode::Off && effective_delta != 0 {
            let removed_clip_ids: BTreeSet<ClipId> = clip_deltas
                .iter()
                .filter_map(|d| match d {
                    ClipDelta::Removed { snapshot } => Some(snapshot.id),
                    _ => None,
                })
                .collect();
            let removed_auto_ids: BTreeSet<AutomationPointId> = automation_deltas
                .iter()
                .filter_map(|d| match d {
                    AutomationDelta::Removed { snapshot } => Some(snapshot.id),
                    _ => None,
                })
                .collect();
            let removed_marker_ids: BTreeSet<MarkerId> = marker_deltas
                .iter()
                .filter_map(|d| match d {
                    MarkerDelta::Removed { snapshot } => Some(snapshot.id),
                    _ => None,
                })
                .collect();

            for clip in self.clips.values() {
                if excluded_clips.contains(&clip.id) || removed_clip_ids.contains(&clip.id) {
                    continue;
                }
                if !self.is_track_in_ripple_scope(anchor_track, clip.track_id) {
                    continue;
                }
                if !self.is_downstream(clip.start, pivot) {
                    continue;
                }
                let Some(track) = self.tracks.get(&clip.track_id) else {
                    continue;
                };
                if self.should_skip_track(track, &mut skipped_locked_tracks)? {
                    continue;
                }
                if self.should_skip_entity_lock(
                    clip.locked,
                    "片段",
                    clip.id.0,
                    Some(clip.track_id),
                    &mut lock_skips,
                )? {
                    continue;
                }
                let after_start = self.resolve_shifted_pos(
                    "片段",
                    clip.id.0,
                    clip.start,
                    effective_delta,
                    &mut clamp_events,
                )?;
                if after_start != clip.start {
                    clip_deltas.push(ClipDelta::Shifted {
                        id: clip.id,
                        before_start: clip.start,
                        after_start,
                    });
                }
            }

            if self.config.shift_automation {
                for pt in self.automation_points.values() {
                    if removed_auto_ids.contains(&pt.id) {
                        continue;
                    }
                    if !self.is_track_in_ripple_scope(anchor_track, pt.track_id) {
                        continue;
                    }
                    if !self.is_downstream(pt.position, pivot) {
                        continue;
                    }
                    let Some(track) = self.tracks.get(&pt.track_id) else {
                        continue;
                    };
                    if self.should_skip_track(track, &mut skipped_locked_tracks)? {
                        continue;
                    }
                    if self.should_skip_entity_lock(
                        pt.locked,
                        "自动化点",
                        pt.id.0,
                        Some(pt.track_id),
                        &mut lock_skips,
                    )? {
                        continue;
                    }
                    let after_position = self.resolve_shifted_pos(
                        "自动化点",
                        pt.id.0,
                        pt.position,
                        effective_delta,
                        &mut clamp_events,
                    )?;
                    if after_position != pt.position {
                        automation_deltas.push(AutomationDelta::Shifted {
                            id: pt.id,
                            before_position: pt.position,
                            after_position,
                        });
                    }
                }
            }

            for mk in self.markers.values() {
                if removed_marker_ids.contains(&mk.id) {
                    continue;
                }
                if !self.marker_in_scope(anchor_track, mk) {
                    continue;
                }
                if !self.is_downstream(mk.position, pivot) {
                    continue;
                }
                if let Some(tid) = mk.track_scope
                    && let Some(track) = self.tracks.get(&tid)
                    && self.should_skip_track(track, &mut skipped_locked_tracks)?
                {
                    continue;
                }
                if self.should_skip_entity_lock(
                    mk.locked,
                    "标记点",
                    mk.id.0,
                    mk.track_scope,
                    &mut lock_skips,
                )? {
                    continue;
                }
                let after_position = self.resolve_shifted_pos(
                    "标记点",
                    mk.id.0,
                    mk.position,
                    effective_delta,
                    &mut clamp_events,
                )?;
                if after_position != mk.position {
                    marker_deltas.push(MarkerDelta::Shifted {
                        id: mk.id,
                        before_position: mk.position,
                        after_position,
                    });
                }
            }
        }

        let mut shifted_clips = 0usize;
        let mut resized_clips = 0usize;
        let mut removed_clips = 0usize;
        for d in &clip_deltas {
            match d {
                ClipDelta::Shifted { .. } => shifted_clips += 1,
                ClipDelta::Resized { .. } => resized_clips += 1,
                ClipDelta::Removed { .. } => removed_clips += 1,
            }
        }
        let mut shifted_automation_points = 0usize;
        let mut removed_automation_points = 0usize;
        for d in &automation_deltas {
            match d {
                AutomationDelta::Shifted { .. } => shifted_automation_points += 1,
                AutomationDelta::Removed { .. } => removed_automation_points += 1,
            }
        }
        let mut shifted_markers = 0usize;
        let mut removed_markers = 0usize;
        for d in &marker_deltas {
            match d {
                MarkerDelta::Shifted { .. } => shifted_markers += 1,
                MarkerDelta::Removed { .. } => removed_markers += 1,
            }
        }

        let snapshot = RippleUndoSnapshot {
            sequence_no: self.next_sequence_no,
            mode: self.config.mode,
            op_label: String::from(op.kind_label_zh()),
            anchor_track,
            pivot_position: pivot,
            requested_delta,
            effective_delta,
            before_fingerprint: String::from(before_fingerprint),
            after_fingerprint: String::new(),
            clip_deltas,
            automation_deltas,
            marker_deltas,
            skipped_locked_tracks,
            lock_skips,
            clamp_events,
        };
        let clamped_count = snapshot.clamp_events.len();
        let skipped_locked_count = snapshot.skipped_locked_tracks.len() + snapshot.lock_skips.len();

        Ok(RippleApplyReport {
            snapshot,
            shifted_clips,
            resized_clips,
            removed_clips,
            shifted_automation_points,
            removed_automation_points,
            shifted_markers,
            removed_markers,
            clamped_count,
            skipped_locked_count,
        })
    }

    fn commit_deltas(&mut self, snapshot: &RippleUndoSnapshot) -> Result<(), RippleError> {
        for delta in &snapshot.clip_deltas {
            match delta {
                ClipDelta::Shifted {
                    id, after_start, ..
                } => {
                    let clip = self
                        .clips
                        .get_mut(id)
                        .ok_or(RippleError::ClipNotFound(*id))?;
                    clip.start = *after_start;
                }
                ClipDelta::Resized { after, .. } => {
                    self.clips.insert(after.id, after.clone());
                }
                ClipDelta::Removed { snapshot } => {
                    self.clips.remove(&snapshot.id);
                }
            }
        }
        for delta in &snapshot.automation_deltas {
            match delta {
                AutomationDelta::Shifted {
                    id, after_position, ..
                } => {
                    if let Some(pt) = self.automation_points.get_mut(id) {
                        pt.position = *after_position;
                    }
                }
                AutomationDelta::Removed { snapshot } => {
                    self.automation_points.remove(&snapshot.id);
                }
            }
        }
        for delta in &snapshot.marker_deltas {
            match delta {
                MarkerDelta::Shifted {
                    id, after_position, ..
                } => {
                    if let Some(mk) = self.markers.get_mut(id) {
                        mk.position = *after_position;
                    }
                }
                MarkerDelta::Removed { snapshot } => {
                    self.markers.remove(&snapshot.id);
                }
            }
        }
        if !snapshot.is_noop() {
            self.next_sequence_no = self
                .next_sequence_no
                .max(snapshot.sequence_no.saturating_add(1));
        }
        Ok(())
    }

    fn revert_deltas(&mut self, snapshot: &RippleUndoSnapshot) -> Result<(), RippleError> {
        for delta in snapshot.clip_deltas.iter().rev() {
            match delta {
                ClipDelta::Shifted {
                    id, before_start, ..
                } => {
                    let clip = self
                        .clips
                        .get_mut(id)
                        .ok_or(RippleError::ClipNotFound(*id))?;
                    clip.start = *before_start;
                }
                ClipDelta::Resized { before, .. } => {
                    self.clips.insert(before.id, before.clone());
                }
                ClipDelta::Removed { snapshot } => {
                    self.clips.insert(snapshot.id, snapshot.clone());
                }
            }
        }
        for delta in snapshot.automation_deltas.iter().rev() {
            match delta {
                AutomationDelta::Shifted {
                    id,
                    before_position,
                    ..
                } => {
                    if let Some(pt) = self.automation_points.get_mut(id) {
                        pt.position = *before_position;
                    }
                }
                AutomationDelta::Removed { snapshot } => {
                    self.automation_points.insert(snapshot.id, snapshot.clone());
                }
            }
        }
        for delta in snapshot.marker_deltas.iter().rev() {
            match delta {
                MarkerDelta::Shifted {
                    id,
                    before_position,
                    ..
                } => {
                    if let Some(mk) = self.markers.get_mut(id) {
                        mk.position = *before_position;
                    }
                }
                MarkerDelta::Removed { snapshot } => {
                    self.markers.insert(snapshot.id, snapshot.clone());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
