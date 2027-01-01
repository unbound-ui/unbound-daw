use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_LEDGER_DEPTH: usize = 256;
const MIN_TEMPO_MILLIBPM: u32 = 20_000;
const MAX_TEMPO_MILLIBPM: u32 = 999_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LedgerEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack(TrackId),
    EditGroup(EditGroupId),
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossingClipPolicy {
    #[default]
    BlockOnCrossing,
    SkipCrossing,
    ShiftCrossing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CollisionPolicy {
    #[default]
    RejectOverlap,
    TrimStaticTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalSyncPolicy {
    pub sync_markers: bool,
    pub sync_tempo_nodes: bool,
    pub protect_origin_tempo_node: bool,
}

impl Default for GlobalSyncPolicy {
    fn default() -> Self {
        Self {
            sync_markers: true,
            sync_tempo_nodes: true,
            protect_origin_tempo_node: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftEntityKind {
    Clip,
    Marker,
    TempoNode,
}

impl ShiftEntityKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clip => "片段",
            Self::Marker => "时间线标记点",
            Self::TempoNode => "速度节点",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: TrackId,
    pub name: String,
    pub locked: bool,
    pub frozen: bool,
    pub edit_group: Option<EditGroupId>,
}

impl TrackSpec {
    pub fn is_immune(&self) -> bool {
        self.locked || self.frozen
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_offset_ticks: u64,
    pub pinned: bool,
}

impl TimelineClip {
    pub fn end_tick(&self) -> Result<u64, RippleLedgerError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(RippleLedgerError::ClipRangeOverflow(self.id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub label: String,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoNode {
    pub id: TempoNodeId,
    pub tick: u64,
    pub bpm_millibpm: u32,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleShiftRequest {
    pub label_zh: String,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub scope: RippleScope,
    pub crossing_policy: CrossingClipPolicy,
    pub collision_policy: CollisionPolicy,
    pub global_sync: GlobalSyncPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityShiftDelta<Id> {
    pub id: Id,
    pub before_tick: u64,
    pub after_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipShiftDelta {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub before_start_tick: u64,
    pub after_start_tick: u64,
    pub before_duration_ticks: u64,
    pub after_duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionDiagnostic {
    pub track_id: TrackId,
    pub moving_clip_id: ClipId,
    pub blocking_clip_id: ClipId,
    pub overlap_start_tick: u64,
    pub overlap_end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleShiftPreview {
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub immune_locked_tracks: BTreeSet<TrackId>,
    pub skipped_crossing_clips: BTreeSet<ClipId>,
    pub skipped_pinned_clips: BTreeSet<ClipId>,
    pub clip_deltas: Vec<ClipShiftDelta>,
    pub marker_deltas: Vec<EntityShiftDelta<MarkerId>>,
    pub tempo_node_deltas: Vec<EntityShiftDelta<TempoNodeId>>,
    pub collisions: Vec<CollisionDiagnostic>,
    pub can_commit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleLedgerEntry {
    pub entry_id: LedgerEntryId,
    pub base_revision: u64,
    pub next_revision: u64,
    pub label_zh: String,
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub scope: RippleScope,
    pub immune_locked_tracks: BTreeSet<TrackId>,
    pub clip_deltas: Vec<ClipShiftDelta>,
    pub marker_deltas: Vec<EntityShiftDelta<MarkerId>>,
    pub tempo_node_deltas: Vec<EntityShiftDelta<TempoNodeId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineStateSnapshot {
    pub tracks: BTreeMap<TrackId, TrackSpec>,
    pub clips: BTreeMap<ClipId, TimelineClip>,
    pub markers: BTreeMap<MarkerId, TimelineMarker>,
    pub tempo_nodes: BTreeMap<TempoNodeId, TempoNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleLedgerError {
    ZeroDeltaNotAllowed,
    EmptyLabel,
    InvalidLedgerDepth,
    DuplicateTrack(TrackId),
    TrackNotFound(TrackId),
    TargetTrackProtected(TrackId),
    DuplicateClip(ClipId),
    InvalidClipDuration(ClipId),
    ClipRangeOverflow(ClipId),
    ClipOverlapOnInsert {
        track_id: TrackId,
        existing_clip_id: ClipId,
        incoming_clip_id: ClipId,
    },
    DuplicateMarker(MarkerId),
    DuplicateTempoNode(TempoNodeId),
    DuplicateTempoTick(u64),
    InvalidTempoBpm(u32),
    TickUnderflow {
        entity_kind: ShiftEntityKind,
        entity_id: u64,
    },
    TickOverflow {
        entity_kind: ShiftEntityKind,
        entity_id: u64,
    },
    CrossingClipBlocked {
        track_id: TrackId,
        clip_id: ClipId,
    },
    CollisionBlocked(CollisionDiagnostic),
    TrimWouldEliminateClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    TempoNodeTickCollision {
        tick: u64,
    },
    NothingToUndo,
    NothingToRedo,
    LedgerEntryNotFound(LedgerEntryId),
    StateIntegrityMismatch,
}

impl fmt::Display for RippleLedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDeltaNotAllowed => write!(f, "波纹位移增量不能为零"),
            Self::EmptyLabel => write!(f, "波纹账本操作标签不能为空"),
            Self::InvalidLedgerDepth => write!(f, "账本最大深度必须大于零"),
            Self::DuplicateTrack(id) => write!(f, "轨道编号已存在：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "找不到指定的轨道：{}", id.0),
            Self::TargetTrackProtected(id) => {
                write!(
                    f,
                    "目标轨道已锁定或已冻结，禁止作为波纹主轨执行位移：{}",
                    id.0
                )
            }
            Self::DuplicateClip(id) => write!(f, "片段编号已存在：{}", id.0),
            Self::InvalidClipDuration(id) => write!(f, "片段时长必须大于零：{}", id.0),
            Self::ClipRangeOverflow(id) => write!(f, "片段时间范围发生正向溢出：{}", id.0),
            Self::ClipOverlapOnInsert {
                track_id,
                existing_clip_id,
                incoming_clip_id,
            } => write!(
                f,
                "轨道 {} 内新插入片段 {} 与既有片段 {} 存在时间重叠",
                track_id.0, incoming_clip_id.0, existing_clip_id.0
            ),
            Self::DuplicateMarker(id) => write!(f, "时间线标记点编号已存在：{}", id.0),
            Self::DuplicateTempoNode(id) => write!(f, "速度节点编号已存在：{}", id.0),
            Self::DuplicateTempoTick(tick) => {
                write!(f, "同一时间刻不允许存在重复的速度节点：{}", tick)
            }
            Self::InvalidTempoBpm(bpm) => {
                write!(f, "速度节点毫拍速数值超出有效范围：{}", bpm)
            }
            Self::TickUnderflow {
                entity_kind,
                entity_id,
            } => write!(
                f,
                "波纹前移导致{}（编号 {}）时间刻发生负向下溢",
                entity_kind.label_zh(),
                entity_id
            ),
            Self::TickOverflow {
                entity_kind,
                entity_id,
            } => write!(
                f,
                "波纹后移导致{}（编号 {}）时间刻发生正向溢出",
                entity_kind.label_zh(),
                entity_id
            ),
            Self::CrossingClipBlocked { track_id, clip_id } => write!(
                f,
                "轨道 {} 存在跨越波纹锚点的片段 {}，已按策略拦截",
                track_id.0, clip_id.0
            ),
            Self::CollisionBlocked(diag) => write!(
                f,
                "轨道 {} 内移动片段 {} 与静态片段 {} 在区间 [{}, {}) 发生碰撞重叠，已拦截提交",
                diag.track_id.0,
                diag.moving_clip_id.0,
                diag.blocking_clip_id.0,
                diag.overlap_start_tick,
                diag.overlap_end_tick
            ),
            Self::TrimWouldEliminateClip { track_id, clip_id } => write!(
                f,
                "轨道 {} 内裁剪前方静态片段 {} 会导致其时长归零，已拦截提交",
                track_id.0, clip_id.0
            ),
            Self::TempoNodeTickCollision { tick } => {
                write!(f, "速度节点同步偏移后在时间刻 {} 发生位置冲突", tick)
            }
            Self::NothingToUndo => write!(f, "波纹位移账本为空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "重做账本为空，无可重做记录"),
            Self::LedgerEntryNotFound(id) => {
                write!(f, "在撤销账本中找不到指定的记录编号：{}", id.0)
            }
            Self::StateIntegrityMismatch => {
                write!(f, "账本回滚或重做时检测到时间线状态完整性不一致")
            }
        }
    }
}

impl Error for RippleLedgerError {}

#[derive(Debug, Clone)]
struct PlannedRippleShift {
    preview: RippleShiftPreview,
    clip_deltas: Vec<ClipShiftDelta>,
    marker_deltas: Vec<EntityShiftDelta<MarkerId>>,
    tempo_node_deltas: Vec<EntityShiftDelta<TempoNodeId>>,
}

#[derive(Debug, Clone)]
pub struct RippleTimelineEngine {
    revision: u64,
    next_entry_id: u64,
    max_ledger_depth: usize,
    tracks: BTreeMap<TrackId, TrackSpec>,
    clips: BTreeMap<ClipId, TimelineClip>,
    markers: BTreeMap<MarkerId, TimelineMarker>,
    tempo_nodes: BTreeMap<TempoNodeId, TempoNode>,
    undo_ledger: Vec<RippleLedgerEntry>,
    redo_ledger: Vec<RippleLedgerEntry>,
}

impl Default for RippleTimelineEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl RippleTimelineEngine {
    pub fn new() -> Self {
        Self {
            revision: 0,
            next_entry_id: 1,
            max_ledger_depth: DEFAULT_MAX_LEDGER_DEPTH,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            markers: BTreeMap::new(),
            tempo_nodes: BTreeMap::new(),
            undo_ledger: Vec::new(),
            redo_ledger: Vec::new(),
        }
    }

    pub fn with_max_ledger_depth(depth: usize) -> Result<Self, RippleLedgerError> {
        if depth == 0 {
            return Err(RippleLedgerError::InvalidLedgerDepth);
        }
        let mut instance = Self::new();
        instance.max_ledger_depth = depth;
        Ok(instance)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_ledger.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_ledger.len()
    }

    pub fn undo_entries(&self) -> &[RippleLedgerEntry] {
        &self.undo_ledger
    }

    pub fn redo_entries(&self) -> &[RippleLedgerEntry] {
        &self.redo_ledger
    }

    pub fn track(&self, id: TrackId) -> Option<&TrackSpec> {
        self.tracks.get(&id)
    }

    pub fn clip(&self, id: ClipId) -> Option<&TimelineClip> {
        self.clips.get(&id)
    }

    pub fn marker(&self, id: MarkerId) -> Option<&TimelineMarker> {
        self.markers.get(&id)
    }

    pub fn tempo_node(&self, id: TempoNodeId) -> Option<&TempoNode> {
        self.tempo_nodes.get(&id)
    }

    pub fn snapshot(&self) -> TimelineStateSnapshot {
        TimelineStateSnapshot {
            tracks: self.tracks.clone(),
            clips: self.clips.clone(),
            markers: self.markers.clone(),
            tempo_nodes: self.tempo_nodes.clone(),
        }
    }

    pub fn register_track(&mut self, track: TrackSpec) -> Result<(), RippleLedgerError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RippleLedgerError::DuplicateTrack(track.id));
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), RippleLedgerError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleLedgerError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_frozen(
        &mut self,
        track_id: TrackId,
        frozen: bool,
    ) -> Result<(), RippleLedgerError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleLedgerError::TrackNotFound(track_id))?;
        track.frozen = frozen;
        Ok(())
    }

    pub fn set_track_edit_group(
        &mut self,
        track_id: TrackId,
        edit_group: Option<EditGroupId>,
    ) -> Result<(), RippleLedgerError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RippleLedgerError::TrackNotFound(track_id))?;
        track.edit_group = edit_group;
        Ok(())
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), RippleLedgerError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(RippleLedgerError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(RippleLedgerError::DuplicateClip(clip.id));
        }
        if clip.duration_ticks == 0 {
            return Err(RippleLedgerError::InvalidClipDuration(clip.id));
        }
        let incoming_end = clip.end_tick()?;
        for existing in self.clips.values().filter(|c| c.track_id == clip.track_id) {
            let existing_end = existing.end_tick()?;
            if clip.start_tick < existing_end && existing.start_tick < incoming_end {
                return Err(RippleLedgerError::ClipOverlapOnInsert {
                    track_id: clip.track_id,
                    existing_clip_id: existing.id,
                    incoming_clip_id: clip.id,
                });
            }
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn insert_marker(&mut self, marker: TimelineMarker) -> Result<(), RippleLedgerError> {
        if self.markers.contains_key(&marker.id) {
            return Err(RippleLedgerError::DuplicateMarker(marker.id));
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn insert_tempo_node(&mut self, node: TempoNode) -> Result<(), RippleLedgerError> {
        if self.tempo_nodes.contains_key(&node.id) {
            return Err(RippleLedgerError::DuplicateTempoNode(node.id));
        }
        if node.bpm_millibpm < MIN_TEMPO_MILLIBPM || node.bpm_millibpm > MAX_TEMPO_MILLIBPM {
            return Err(RippleLedgerError::InvalidTempoBpm(node.bpm_millibpm));
        }
        if self.tempo_nodes.values().any(|n| n.tick == node.tick) {
            return Err(RippleLedgerError::DuplicateTempoTick(node.tick));
        }
        self.tempo_nodes.insert(node.id, node);
        Ok(())
    }

    pub fn preview_ripple_shift(
        &self,
        request: &RippleShiftRequest,
    ) -> Result<RippleShiftPreview, RippleLedgerError> {
        let planned = self.plan_ripple_shift(request, false)?;
        Ok(planned.preview)
    }

    pub fn commit_ripple_shift(
        &mut self,
        request: &RippleShiftRequest,
    ) -> Result<RippleLedgerEntry, RippleLedgerError> {
        let planned = self.plan_ripple_shift(request, true)?;

        for delta in &planned.clip_deltas {
            let clip = self
                .clips
                .get_mut(&delta.clip_id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            clip.start_tick = delta.after_start_tick;
            clip.duration_ticks = delta.after_duration_ticks;
        }

        for delta in &planned.marker_deltas {
            let marker = self
                .markers
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            marker.tick = delta.after_tick;
        }

        for delta in &planned.tempo_node_deltas {
            let node = self
                .tempo_nodes
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            node.tick = delta.after_tick;
        }

        let base_revision = self.revision;
        let next_revision = base_revision.saturating_add(1);
        self.revision = next_revision;

        let entry_id = LedgerEntryId(self.next_entry_id);
        self.next_entry_id = self.next_entry_id.saturating_add(1);

        let entry = RippleLedgerEntry {
            entry_id,
            base_revision,
            next_revision,
            label_zh: request.label_zh.clone(),
            anchor_tick: request.anchor_tick,
            delta_ticks: request.delta_ticks,
            scope: request.scope,
            immune_locked_tracks: planned.preview.immune_locked_tracks,
            clip_deltas: planned.clip_deltas,
            marker_deltas: planned.marker_deltas,
            tempo_node_deltas: planned.tempo_node_deltas,
        };

        if self.undo_ledger.len() >= self.max_ledger_depth {
            self.undo_ledger.remove(0);
        }
        self.undo_ledger.push(entry.clone());
        self.redo_ledger.clear();

        Ok(entry)
    }

    pub fn undo_last_shift(&mut self) -> Result<RippleLedgerEntry, RippleLedgerError> {
        let entry = self
            .undo_ledger
            .last()
            .cloned()
            .ok_or(RippleLedgerError::NothingToUndo)?;

        self.verify_entry_matches_current(&entry, true)?;

        for delta in entry.clip_deltas.iter().rev() {
            let clip = self
                .clips
                .get_mut(&delta.clip_id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            clip.start_tick = delta.before_start_tick;
            clip.duration_ticks = delta.before_duration_ticks;
        }

        for delta in entry.marker_deltas.iter().rev() {
            let marker = self
                .markers
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            marker.tick = delta.before_tick;
        }

        for delta in entry.tempo_node_deltas.iter().rev() {
            let node = self
                .tempo_nodes
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            node.tick = delta.before_tick;
        }

        self.undo_ledger.pop();
        self.redo_ledger.push(entry.clone());
        self.revision = self.revision.saturating_add(1);

        Ok(entry)
    }

    pub fn redo_last_shift(&mut self) -> Result<RippleLedgerEntry, RippleLedgerError> {
        let entry = self
            .redo_ledger
            .last()
            .cloned()
            .ok_or(RippleLedgerError::NothingToRedo)?;

        self.verify_entry_matches_current(&entry, false)?;

        for delta in &entry.clip_deltas {
            let clip = self
                .clips
                .get_mut(&delta.clip_id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            clip.start_tick = delta.after_start_tick;
            clip.duration_ticks = delta.after_duration_ticks;
        }

        for delta in &entry.marker_deltas {
            let marker = self
                .markers
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            marker.tick = delta.after_tick;
        }

        for delta in &entry.tempo_node_deltas {
            let node = self
                .tempo_nodes
                .get_mut(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            node.tick = delta.after_tick;
        }

        self.redo_ledger.pop();
        self.undo_ledger.push(entry.clone());
        self.revision = self.revision.saturating_add(1);

        Ok(entry)
    }

    pub fn rollback_through_entry(
        &mut self,
        target_entry_id: LedgerEntryId,
    ) -> Result<Vec<RippleLedgerEntry>, RippleLedgerError> {
        let pos = self
            .undo_ledger
            .iter()
            .position(|e| e.entry_id == target_entry_id)
            .ok_or(RippleLedgerError::LedgerEntryNotFound(target_entry_id))?;

        let count = self.undo_ledger.len() - pos;
        let mut rolled_back = Vec::with_capacity(count);
        for _ in 0..count {
            let undone = self.undo_last_shift()?;
            rolled_back.push(undone);
        }
        Ok(rolled_back)
    }

    fn verify_entry_matches_current(
        &self,
        entry: &RippleLedgerEntry,
        expect_after: bool,
    ) -> Result<(), RippleLedgerError> {
        for delta in &entry.clip_deltas {
            let clip = self
                .clips
                .get(&delta.clip_id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            let (expected_start, expected_duration) = if expect_after {
                (delta.after_start_tick, delta.after_duration_ticks)
            } else {
                (delta.before_start_tick, delta.before_duration_ticks)
            };
            if clip.start_tick != expected_start || clip.duration_ticks != expected_duration {
                return Err(RippleLedgerError::StateIntegrityMismatch);
            }
        }

        for delta in &entry.marker_deltas {
            let marker = self
                .markers
                .get(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            let expected_tick = if expect_after {
                delta.after_tick
            } else {
                delta.before_tick
            };
            if marker.tick != expected_tick {
                return Err(RippleLedgerError::StateIntegrityMismatch);
            }
        }

        for delta in &entry.tempo_node_deltas {
            let node = self
                .tempo_nodes
                .get(&delta.id)
                .ok_or(RippleLedgerError::StateIntegrityMismatch)?;
            let expected_tick = if expect_after {
                delta.after_tick
            } else {
                delta.before_tick
            };
            if node.tick != expected_tick {
                return Err(RippleLedgerError::StateIntegrityMismatch);
            }
        }

        Ok(())
    }

    fn resolve_scope_tracks(
        &self,
        scope: RippleScope,
    ) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), RippleLedgerError> {
        let mut active_tracks = BTreeSet::new();
        let mut immune_tracks = BTreeSet::new();

        match scope {
            RippleScope::SingleTrack(track_id) => {
                let track = self
                    .tracks
                    .get(&track_id)
                    .ok_or(RippleLedgerError::TrackNotFound(track_id))?;
                if track.is_immune() {
                    return Err(RippleLedgerError::TargetTrackProtected(track_id));
                }
                active_tracks.insert(track_id);
            }
            RippleScope::EditGroup(group_id) => {
                for track in self.tracks.values() {
                    if track.edit_group == Some(group_id) {
                        if track.is_immune() {
                            immune_tracks.insert(track.id);
                        } else {
                            active_tracks.insert(track.id);
                        }
                    }
                }
            }
            RippleScope::AllTracks => {
                for track in self.tracks.values() {
                    if track.is_immune() {
                        immune_tracks.insert(track.id);
                    } else {
                        active_tracks.insert(track.id);
                    }
                }
            }
        }

        Ok((active_tracks, immune_tracks))
    }

    fn plan_ripple_shift(
        &self,
        request: &RippleShiftRequest,
        fail_fast_on_collision: bool,
    ) -> Result<PlannedRippleShift, RippleLedgerError> {
        if request.label_zh.trim().is_empty() {
            return Err(RippleLedgerError::EmptyLabel);
        }
        if request.delta_ticks == 0 {
            return Err(RippleLedgerError::ZeroDeltaNotAllowed);
        }

        let (active_tracks, immune_locked_tracks) = self.resolve_scope_tracks(request.scope)?;

        let mut affected_tracks = BTreeSet::new();
        let mut skipped_crossing_clips = BTreeSet::new();
        let mut skipped_pinned_clips = BTreeSet::new();
        let mut clip_delta_map: BTreeMap<ClipId, ClipShiftDelta> = BTreeMap::new();
        let mut collisions = Vec::new();

        for &track_id in &active_tracks {
            let mut track_clips: Vec<&TimelineClip> = self
                .clips
                .values()
                .filter(|c| c.track_id == track_id)
                .collect();
            track_clips.sort_by_key(|c| (c.start_tick, c.id));

            let mut moving_clips: Vec<(ClipId, u64, u64, u64)> = Vec::new();
            let mut stationary_clips: Vec<(ClipId, u64, u64)> = Vec::new();

            for clip in track_clips {
                let end_tick = clip.end_tick()?;
                let starts_at_or_after = clip.start_tick >= request.anchor_tick;
                let crosses_anchor =
                    clip.start_tick < request.anchor_tick && end_tick > request.anchor_tick;

                if clip.pinned && (starts_at_or_after || crosses_anchor) {
                    skipped_pinned_clips.insert(clip.id);
                    stationary_clips.push((clip.id, clip.start_tick, clip.duration_ticks));
                    continue;
                }

                if crosses_anchor {
                    match request.crossing_policy {
                        CrossingClipPolicy::BlockOnCrossing => {
                            return Err(RippleLedgerError::CrossingClipBlocked {
                                track_id,
                                clip_id: clip.id,
                            });
                        }
                        CrossingClipPolicy::SkipCrossing => {
                            skipped_crossing_clips.insert(clip.id);
                            stationary_clips.push((clip.id, clip.start_tick, clip.duration_ticks));
                            continue;
                        }
                        CrossingClipPolicy::ShiftCrossing => {
                            let new_start = apply_tick_delta(
                                clip.start_tick,
                                request.delta_ticks,
                                ShiftEntityKind::Clip,
                                clip.id.0,
                            )?;
                            ensure_end_tick_valid(new_start, clip.duration_ticks, clip.id)?;
                            moving_clips.push((
                                clip.id,
                                clip.start_tick,
                                new_start,
                                clip.duration_ticks,
                            ));
                        }
                    }
                } else if starts_at_or_after {
                    let new_start = apply_tick_delta(
                        clip.start_tick,
                        request.delta_ticks,
                        ShiftEntityKind::Clip,
                        clip.id.0,
                    )?;
                    ensure_end_tick_valid(new_start, clip.duration_ticks, clip.id)?;
                    moving_clips.push((clip.id, clip.start_tick, new_start, clip.duration_ticks));
                } else {
                    stationary_clips.push((clip.id, clip.start_tick, clip.duration_ticks));
                }
            }

            let mut trimmed_stationary: BTreeMap<ClipId, (u64, u64, u64)> = BTreeMap::new();

            for &(moving_id, _old_start, new_start, moving_dur) in &moving_clips {
                let moving_end = new_start
                    .checked_add(moving_dur)
                    .ok_or(RippleLedgerError::ClipRangeOverflow(moving_id))?;

                for &(static_id, static_start, static_orig_dur) in &stationary_clips {
                    let current_static_dur = trimmed_stationary
                        .get(&static_id)
                        .map(|entry| entry.2)
                        .unwrap_or(static_orig_dur);
                    let static_end = static_start
                        .checked_add(current_static_dur)
                        .ok_or(RippleLedgerError::ClipRangeOverflow(static_id))?;

                    if new_start < static_end && static_start < moving_end {
                        let overlap_start = new_start.max(static_start);
                        let overlap_end = moving_end.min(static_end);
                        let diag = CollisionDiagnostic {
                            track_id,
                            moving_clip_id: moving_id,
                            blocking_clip_id: static_id,
                            overlap_start_tick: overlap_start,
                            overlap_end_tick: overlap_end,
                        };

                        match request.collision_policy {
                            CollisionPolicy::RejectOverlap => {
                                if fail_fast_on_collision {
                                    return Err(RippleLedgerError::CollisionBlocked(diag));
                                }
                                collisions.push(diag);
                            }
                            CollisionPolicy::TrimStaticTail => {
                                if static_start < new_start && request.delta_ticks < 0 {
                                    let trimmed_dur = new_start - static_start;
                                    trimmed_stationary.insert(
                                        static_id,
                                        (static_start, static_orig_dur, trimmed_dur),
                                    );
                                } else if static_start >= new_start && request.delta_ticks < 0 {
                                    if fail_fast_on_collision {
                                        return Err(RippleLedgerError::TrimWouldEliminateClip {
                                            track_id,
                                            clip_id: static_id,
                                        });
                                    }
                                    collisions.push(diag);
                                } else {
                                    if fail_fast_on_collision {
                                        return Err(RippleLedgerError::CollisionBlocked(diag));
                                    }
                                    collisions.push(diag);
                                }
                            }
                        }
                    }
                }
            }

            for (moving_id, old_start, new_start, dur) in moving_clips {
                affected_tracks.insert(track_id);
                clip_delta_map.insert(
                    moving_id,
                    ClipShiftDelta {
                        clip_id: moving_id,
                        track_id,
                        before_start_tick: old_start,
                        after_start_tick: new_start,
                        before_duration_ticks: dur,
                        after_duration_ticks: dur,
                    },
                );
            }

            for (static_id, static_start, orig_dur, new_dur) in trimmed_stationary
                .into_iter()
                .map(|(id, (s, od, nd))| (id, s, od, nd))
            {
                affected_tracks.insert(track_id);
                clip_delta_map.insert(
                    static_id,
                    ClipShiftDelta {
                        clip_id: static_id,
                        track_id,
                        before_start_tick: static_start,
                        after_start_tick: static_start,
                        before_duration_ticks: orig_dur,
                        after_duration_ticks: new_dur,
                    },
                );
            }
        }

        let mut marker_deltas = Vec::new();
        if request.global_sync.sync_markers {
            for marker in self.markers.values() {
                if !marker.locked && marker.tick >= request.anchor_tick {
                    let after_tick = apply_tick_delta(
                        marker.tick,
                        request.delta_ticks,
                        ShiftEntityKind::Marker,
                        marker.id.0,
                    )?;
                    marker_deltas.push(EntityShiftDelta {
                        id: marker.id,
                        before_tick: marker.tick,
                        after_tick,
                    });
                }
            }
        }

        let mut tempo_node_deltas = Vec::new();
        if request.global_sync.sync_tempo_nodes {
            let mut resulting_tempo_ticks = BTreeSet::new();
            for node in self.tempo_nodes.values() {
                let protected_origin =
                    request.global_sync.protect_origin_tempo_node && node.tick == 0;
                let should_shift =
                    !node.locked && !protected_origin && node.tick >= request.anchor_tick;
                let final_tick = if should_shift {
                    let shifted = apply_tick_delta(
                        node.tick,
                        request.delta_ticks,
                        ShiftEntityKind::TempoNode,
                        node.id.0,
                    )?;
                    tempo_node_deltas.push(EntityShiftDelta {
                        id: node.id,
                        before_tick: node.tick,
                        after_tick: shifted,
                    });
                    shifted
                } else {
                    node.tick
                };

                if !resulting_tempo_ticks.insert(final_tick) {
                    return Err(RippleLedgerError::TempoNodeTickCollision { tick: final_tick });
                }
            }
        }

        let clip_deltas: Vec<ClipShiftDelta> = clip_delta_map.into_values().collect();
        let can_commit = collisions.is_empty();

        let preview = RippleShiftPreview {
            anchor_tick: request.anchor_tick,
            delta_ticks: request.delta_ticks,
            affected_tracks,
            immune_locked_tracks,
            skipped_crossing_clips,
            skipped_pinned_clips,
            clip_deltas: clip_deltas.clone(),
            marker_deltas: marker_deltas.clone(),
            tempo_node_deltas: tempo_node_deltas.clone(),
            collisions,
            can_commit,
        };

        Ok(PlannedRippleShift {
            preview,
            clip_deltas,
            marker_deltas,
            tempo_node_deltas,
        })
    }
}

fn apply_tick_delta(
    base_tick: u64,
    delta_ticks: i64,
    entity_kind: ShiftEntityKind,
    entity_id: u64,
) -> Result<u64, RippleLedgerError> {
    if delta_ticks >= 0 {
        let step = delta_ticks as u64;
        base_tick
            .checked_add(step)
            .ok_or(RippleLedgerError::TickOverflow {
                entity_kind,
                entity_id,
            })
    } else {
        let step = delta_ticks.unsigned_abs();
        base_tick
            .checked_sub(step)
            .ok_or(RippleLedgerError::TickUnderflow {
                entity_kind,
                entity_id,
            })
    }
}

fn ensure_end_tick_valid(
    start_tick: u64,
    duration_ticks: u64,
    clip_id: ClipId,
) -> Result<(), RippleLedgerError> {
    start_tick
        .checked_add(duration_ticks)
        .map(|_| ())
        .ok_or(RippleLedgerError::ClipRangeOverflow(clip_id))
}

#[cfg(test)]
mod tests;
