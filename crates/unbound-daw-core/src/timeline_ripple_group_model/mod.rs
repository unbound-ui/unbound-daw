use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const TIMELINE_RIPPLE_GROUP_SCHEMA: &str = "timeline_ripple_group_model_v1";
pub const MAX_TRANSACTION_SNAPSHOT_DEPTH: usize = 256;
pub const MAX_CROSSFADE_RATIO_DENOMINATOR: u64 = 2;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrossfadeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleTargetScope {
    AllTracks,
    SelectedTracks,
    Group(EditGroupId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleEditOperation {
    ShiftFromAnchor { anchor_tick: u64, delta_ticks: i128 },
    InsertGap { at_tick: u64, gap_ticks: u64 },
    DeleteRange { start_tick: u64, end_tick: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineRippleGroupError {
    TrackNotFound(TrackId),
    ClipNotFound(ClipId),
    DuplicateTrack(TrackId),
    DuplicateClip(ClipId),
    GroupNotFound(EditGroupId),
    DuplicateGroup(EditGroupId),
    GroupWriteProtected(EditGroupId),
    GroupUnlinked(EditGroupId),
    TrackProtected(TrackId),
    CrossfadeNotFound(CrossfadeId),
    DuplicateCrossfade(CrossfadeId),
    CrossfadeAnchorProtected(CrossfadeId),
    CrossfadeClipMissing(CrossfadeId, ClipId),
    CrossfadeTrackMismatch(CrossfadeId),
    CrossfadeDurationZero(CrossfadeId),
    InvalidClipDuration(ClipId),
    InvalidRange { start_tick: u64, end_tick: u64 },
    EmptySelection,
    TickUnderflow,
    TickOverflow,
    NothingToUndo,
    NothingToRedo,
    RevisionConflict { expected: u64, actual: u64 },
}

impl fmt::Display for TimelineRippleGroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：{}", id.0),
            Self::DuplicateTrack(id) => write!(f, "轨道编号已存在：{}", id.0),
            Self::DuplicateClip(id) => write!(f, "片段编号已存在：{}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到指定编辑组：{}", id.0),
            Self::DuplicateGroup(id) => write!(f, "编辑组编号已存在：{}", id.0),
            Self::GroupWriteProtected(id) => {
                write!(f, "编辑组已启用只读保护，无法执行修改：{}", id.0)
            }
            Self::GroupUnlinked(id) => write!(f, "编辑组当前未处于联动锁定状态：{}", id.0),
            Self::TrackProtected(id) => write!(f, "目标轨道已锁定或已冻结，无法执行编辑：{}", id.0),
            Self::CrossfadeNotFound(id) => write!(f, "未找到指定交叉淡化锚点：{}", id.0),
            Self::DuplicateCrossfade(id) => write!(f, "交叉淡化锚点编号已存在：{}", id.0),
            Self::CrossfadeAnchorProtected(id) => {
                write!(
                    f,
                    "交叉淡化锚点受保护，当前波纹操作将破坏接缝关系：{}",
                    id.0
                )
            }
            Self::CrossfadeClipMissing(fade_id, clip_id) => {
                write!(
                    f,
                    "交叉淡化锚点 {} 引用的片段不存在：{}",
                    fade_id.0, clip_id.0
                )
            }
            Self::CrossfadeTrackMismatch(id) => {
                write!(f, "交叉淡化锚点关联片段与所属轨道不一致：{}", id.0)
            }
            Self::CrossfadeDurationZero(id) => {
                write!(f, "交叉淡化时长必须大于零：{}", id.0)
            }
            Self::InvalidClipDuration(id) => {
                write!(f, "片段时长必须大于零：{}", id.0)
            }
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(f, "时间区间无效：起始 {start_tick}，结束 {end_tick}"),
            Self::EmptySelection => write!(f, "当前未选中任何轨道，无法执行选中轨波纹编辑"),
            Self::TickUnderflow => write!(f, "时间刻度发生负向溢出"),
            Self::TickOverflow => write!(f, "时间刻度发生正向溢出"),
            Self::NothingToUndo => write!(f, "撤销栈为空，无可撤销的事务快照"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做的事务快照"),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "事务修订号冲突：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for TimelineRippleGroupError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupLinkFlags {
    pub link_edit: bool,
    pub link_selection: bool,
    pub link_crossfade: bool,
}

impl Default for GroupLinkFlags {
    fn default() -> Self {
        Self {
            link_edit: true,
            link_selection: true,
            link_crossfade: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroup {
    pub group_id: EditGroupId,
    pub label_zh: String,
    pub linked: bool,
    pub write_protected: bool,
    pub member_tracks: BTreeSet<TrackId>,
    pub link_flags: GroupLinkFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRecord {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_offset_ticks: u64,
    pub locked: bool,
    pub label_zh: String,
}

impl ClipRecord {
    pub fn end_tick(&self) -> Result<u64, TimelineRippleGroupError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(TimelineRippleGroupError::TickOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRecord {
    pub track_id: TrackId,
    pub label_zh: String,
    pub selected: bool,
    pub locked: bool,
    pub frozen: bool,
    pub clips: BTreeMap<ClipId, ClipRecord>,
}

impl TrackRecord {
    pub fn is_protected(&self) -> bool {
        self.locked || self.frozen
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeAnchor {
    pub crossfade_id: CrossfadeId,
    pub track_id: TrackId,
    pub outgoing_clip_id: ClipId,
    pub incoming_clip_id: ClipId,
    pub anchor_tick: u64,
    pub duration_ticks: u64,
    pub curve: CrossfadeCurveKind,
    pub protected: bool,
    pub zero_cross_snap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleSnapshot {
    pub revision: u64,
    pub tracks: BTreeMap<TrackId, TrackRecord>,
    pub groups: BTreeMap<EditGroupId, EditGroup>,
    pub crossfades: BTreeMap<CrossfadeId, CrossfadeAnchor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleImpactPreview {
    pub scope: RippleTargetScope,
    pub base_revision: u64,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_protected_tracks: BTreeSet<TrackId>,
    pub shifted_clip_count: usize,
    pub removed_clip_count: usize,
    pub trimmed_clip_count: usize,
    pub shifted_crossfade_count: usize,
    pub clamped_crossfade_count: usize,
    pub protected_crossfade_count: usize,
    pub before_digest_hex: String,
    pub after_digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionRecord {
    pub tx_id: TransactionId,
    pub label_zh: String,
    pub scope: RippleTargetScope,
    pub base_revision: u64,
    pub next_revision: u64,
    pub before_digest_hex: String,
    pub after_digest_hex: String,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_protected_tracks: BTreeSet<TrackId>,
    pub shifted_clip_count: usize,
    pub removed_clip_count: usize,
    pub trimmed_clip_count: usize,
    pub shifted_crossfade_count: usize,
    pub clamped_crossfade_count: usize,
    pub before_snapshot: RippleSnapshot,
    pub after_snapshot: RippleSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleModelDigest {
    pub schema: &'static str,
    pub revision: u64,
    pub track_count: usize,
    pub clip_count: usize,
    pub group_count: usize,
    pub linked_group_count: usize,
    pub crossfade_count: usize,
    pub protected_crossfade_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub state_hash: u64,
    pub state_hash_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlannedRippleState {
    next_tracks: BTreeMap<TrackId, TrackRecord>,
    next_crossfades: BTreeMap<CrossfadeId, CrossfadeAnchor>,
    affected_tracks: BTreeSet<TrackId>,
    skipped_protected_tracks: BTreeSet<TrackId>,
    shifted_clip_count: usize,
    removed_clip_count: usize,
    trimmed_clip_count: usize,
    shifted_crossfade_count: usize,
    clamped_crossfade_count: usize,
    protected_crossfade_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimelineRippleGroupModel {
    revision: u64,
    next_tx_id: u64,
    tracks: BTreeMap<TrackId, TrackRecord>,
    groups: BTreeMap<EditGroupId, EditGroup>,
    crossfades: BTreeMap<CrossfadeId, CrossfadeAnchor>,
    undo_stack: Vec<TransactionRecord>,
    redo_stack: Vec<TransactionRecord>,
}

struct CanonicalHasher {
    hash: u64,
}

impl CanonicalHasher {
    fn new() -> Self {
        Self {
            hash: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.hash ^= u64::from(byte);
            self.hash = self.hash.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_bool(&mut self, value: bool) {
        self.write_bytes(&[u8::from(value)]);
    }

    fn write_str(&mut self, value: &str) {
        let bytes = value.as_bytes();
        self.write_usize(bytes.len());
        self.write_bytes(bytes);
    }

    fn finish(self) -> u64 {
        self.hash
    }
}

fn format_hash_hex(hash: u64) -> String {
    format!("{hash:016x}")
}

fn compute_snapshot_hash(
    revision: u64,
    tracks: &BTreeMap<TrackId, TrackRecord>,
    groups: &BTreeMap<EditGroupId, EditGroup>,
    crossfades: &BTreeMap<CrossfadeId, CrossfadeAnchor>,
) -> u64 {
    let mut hasher = CanonicalHasher::new();
    hasher.write_str(TIMELINE_RIPPLE_GROUP_SCHEMA);
    hasher.write_u64(revision);
    hasher.write_usize(tracks.len());
    for (track_id, track) in tracks {
        hasher.write_u64(track_id.0);
        hasher.write_str(&track.label_zh);
        hasher.write_bool(track.selected);
        hasher.write_bool(track.locked);
        hasher.write_bool(track.frozen);
        hasher.write_usize(track.clips.len());
        for (clip_id, clip) in &track.clips {
            hasher.write_u64(clip_id.0);
            hasher.write_u64(clip.track_id.0);
            hasher.write_u64(clip.start_tick);
            hasher.write_u64(clip.duration_ticks);
            hasher.write_u64(clip.source_offset_ticks);
            hasher.write_bool(clip.locked);
            hasher.write_str(&clip.label_zh);
        }
    }
    hasher.write_usize(groups.len());
    for (group_id, group) in groups {
        hasher.write_u32(group_id.0);
        hasher.write_str(&group.label_zh);
        hasher.write_bool(group.linked);
        hasher.write_bool(group.write_protected);
        hasher.write_bool(group.link_flags.link_edit);
        hasher.write_bool(group.link_flags.link_selection);
        hasher.write_bool(group.link_flags.link_crossfade);
        hasher.write_usize(group.member_tracks.len());
        for track_id in &group.member_tracks {
            hasher.write_u64(track_id.0);
        }
    }
    hasher.write_usize(crossfades.len());
    for (fade_id, fade) in crossfades {
        hasher.write_u64(fade_id.0);
        hasher.write_u64(fade.track_id.0);
        hasher.write_u64(fade.outgoing_clip_id.0);
        hasher.write_u64(fade.incoming_clip_id.0);
        hasher.write_u64(fade.anchor_tick);
        hasher.write_u64(fade.duration_ticks);
        let curve_code: u8 = match fade.curve {
            CrossfadeCurveKind::EqualPower => 0,
            CrossfadeCurveKind::Linear => 1,
            CrossfadeCurveKind::SCurve => 2,
            CrossfadeCurveKind::Logarithmic => 3,
        };
        hasher.write_bytes(&[curve_code]);
        hasher.write_bool(fade.protected);
        hasher.write_bool(fade.zero_cross_snap);
    }
    hasher.finish()
}

fn shift_tick_checked(
    start_tick: u64,
    duration_ticks: u64,
    delta_ticks: i128,
) -> Result<u64, TimelineRippleGroupError> {
    let shifted = i128::from(start_tick)
        .checked_add(delta_ticks)
        .ok_or(TimelineRippleGroupError::TickOverflow)?;
    if shifted < 0 {
        return Err(TimelineRippleGroupError::TickUnderflow);
    }
    let next_start = u64::try_from(shifted).map_err(|_| TimelineRippleGroupError::TickOverflow)?;
    let _ = next_start
        .checked_add(duration_ticks)
        .ok_or(TimelineRippleGroupError::TickOverflow)?;
    Ok(next_start)
}

fn find_clip<'a>(
    tracks: &'a BTreeMap<TrackId, TrackRecord>,
    track_id: TrackId,
    clip_id: ClipId,
) -> Option<&'a ClipRecord> {
    tracks.get(&track_id).and_then(|t| t.clips.get(&clip_id))
}

impl TimelineRippleGroupModel {
    pub fn new() -> Self {
        Self {
            revision: 0,
            next_tx_id: 1,
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            crossfades: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TrackRecord> {
        &self.tracks
    }

    pub fn groups(&self) -> &BTreeMap<EditGroupId, EditGroup> {
        &self.groups
    }

    pub fn crossfades(&self) -> &BTreeMap<CrossfadeId, CrossfadeAnchor> {
        &self.crossfades
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn snapshot(&self) -> RippleSnapshot {
        RippleSnapshot {
            revision: self.revision,
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
            crossfades: self.crossfades.clone(),
        }
    }

    pub fn digest(&self) -> RippleModelDigest {
        let clip_count: usize = self.tracks.values().map(|t| t.clips.len()).sum();
        let linked_group_count = self.groups.values().filter(|g| g.linked).count();
        let protected_crossfade_count = self.crossfades.values().filter(|c| c.protected).count();
        let state_hash =
            compute_snapshot_hash(self.revision, &self.tracks, &self.groups, &self.crossfades);
        RippleModelDigest {
            schema: TIMELINE_RIPPLE_GROUP_SCHEMA,
            revision: self.revision,
            track_count: self.tracks.len(),
            clip_count,
            group_count: self.groups.len(),
            linked_group_count,
            crossfade_count: self.crossfades.len(),
            protected_crossfade_count,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            state_hash,
            state_hash_hex: format_hash_hex(state_hash),
        }
    }

    pub fn add_track(
        &mut self,
        track_id: TrackId,
        label_zh: impl Into<String>,
    ) -> Result<(), TimelineRippleGroupError> {
        if self.tracks.contains_key(&track_id) {
            return Err(TimelineRippleGroupError::DuplicateTrack(track_id));
        }
        self.tracks.insert(
            track_id,
            TrackRecord {
                track_id,
                label_zh: label_zh.into(),
                selected: false,
                locked: false,
                frozen: false,
                clips: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn set_track_selected(
        &mut self,
        track_id: TrackId,
        selected: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TimelineRippleGroupError::TrackNotFound(track_id))?;
        track.selected = selected;
        Ok(())
    }

    pub fn set_track_protection(
        &mut self,
        track_id: TrackId,
        locked: bool,
        frozen: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TimelineRippleGroupError::TrackNotFound(track_id))?;
        track.locked = locked;
        track.frozen = frozen;
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipRecord) -> Result<(), TimelineRippleGroupError> {
        if clip.duration_ticks == 0 {
            return Err(TimelineRippleGroupError::InvalidClipDuration(clip.clip_id));
        }
        let _ = clip.end_tick()?;
        for track in self.tracks.values() {
            if track.clips.contains_key(&clip.clip_id) {
                return Err(TimelineRippleGroupError::DuplicateClip(clip.clip_id));
            }
        }
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(TimelineRippleGroupError::TrackNotFound(clip.track_id))?;
        track.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn create_edit_group(
        &mut self,
        group_id: EditGroupId,
        label_zh: impl Into<String>,
        member_tracks: BTreeSet<TrackId>,
        link_flags: GroupLinkFlags,
    ) -> Result<(), TimelineRippleGroupError> {
        if self.groups.contains_key(&group_id) {
            return Err(TimelineRippleGroupError::DuplicateGroup(group_id));
        }
        for track_id in &member_tracks {
            if !self.tracks.contains_key(track_id) {
                return Err(TimelineRippleGroupError::TrackNotFound(*track_id));
            }
        }
        self.groups.insert(
            group_id,
            EditGroup {
                group_id,
                label_zh: label_zh.into(),
                linked: true,
                write_protected: false,
                member_tracks,
                link_flags,
            },
        );
        Ok(())
    }

    pub fn set_group_linked(
        &mut self,
        group_id: EditGroupId,
        linked: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(TimelineRippleGroupError::GroupNotFound(group_id))?;
        group.linked = linked;
        Ok(())
    }

    pub fn set_group_write_protected(
        &mut self,
        group_id: EditGroupId,
        write_protected: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(TimelineRippleGroupError::GroupNotFound(group_id))?;
        group.write_protected = write_protected;
        Ok(())
    }

    pub fn set_group_member(
        &mut self,
        group_id: EditGroupId,
        track_id: TrackId,
        present: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(TimelineRippleGroupError::TrackNotFound(track_id));
        }
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(TimelineRippleGroupError::GroupNotFound(group_id))?;
        if present {
            group.member_tracks.insert(track_id);
        } else {
            group.member_tracks.remove(&track_id);
        }
        Ok(())
    }

    pub fn register_crossfade(
        &mut self,
        anchor: CrossfadeAnchor,
    ) -> Result<(), TimelineRippleGroupError> {
        if self.crossfades.contains_key(&anchor.crossfade_id) {
            return Err(TimelineRippleGroupError::DuplicateCrossfade(
                anchor.crossfade_id,
            ));
        }
        if anchor.duration_ticks == 0 {
            return Err(TimelineRippleGroupError::CrossfadeDurationZero(
                anchor.crossfade_id,
            ));
        }
        let track = self
            .tracks
            .get(&anchor.track_id)
            .ok_or(TimelineRippleGroupError::TrackNotFound(anchor.track_id))?;
        if !track.clips.contains_key(&anchor.outgoing_clip_id) {
            return Err(TimelineRippleGroupError::CrossfadeClipMissing(
                anchor.crossfade_id,
                anchor.outgoing_clip_id,
            ));
        }
        if !track.clips.contains_key(&anchor.incoming_clip_id) {
            return Err(TimelineRippleGroupError::CrossfadeClipMissing(
                anchor.crossfade_id,
                anchor.incoming_clip_id,
            ));
        }
        let _ = anchor
            .anchor_tick
            .checked_add(anchor.duration_ticks)
            .ok_or(TimelineRippleGroupError::TickOverflow)?;
        self.crossfades.insert(anchor.crossfade_id, anchor);
        Ok(())
    }

    pub fn set_crossfade_protected(
        &mut self,
        crossfade_id: CrossfadeId,
        protected: bool,
    ) -> Result<(), TimelineRippleGroupError> {
        let fade = self
            .crossfades
            .get_mut(&crossfade_id)
            .ok_or(TimelineRippleGroupError::CrossfadeNotFound(crossfade_id))?;
        fade.protected = protected;
        Ok(())
    }

    pub fn resolve_scope_tracks(
        &self,
        scope: RippleTargetScope,
    ) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>), TimelineRippleGroupError> {
        let mut candidate_tracks = BTreeSet::new();
        match scope {
            RippleTargetScope::AllTracks => {
                for track_id in self.tracks.keys() {
                    candidate_tracks.insert(*track_id);
                }
            }
            RippleTargetScope::SelectedTracks => {
                for (track_id, track) in &self.tracks {
                    if track.selected {
                        candidate_tracks.insert(*track_id);
                    }
                }
                if candidate_tracks.is_empty() {
                    return Err(TimelineRippleGroupError::EmptySelection);
                }
                let mut expanded = candidate_tracks.clone();
                for group in self.groups.values() {
                    if group.linked && group.link_flags.link_edit {
                        let intersects = group
                            .member_tracks
                            .iter()
                            .any(|tid| candidate_tracks.contains(tid));
                        if intersects {
                            if group.write_protected {
                                return Err(TimelineRippleGroupError::GroupWriteProtected(
                                    group.group_id,
                                ));
                            }
                            for tid in &group.member_tracks {
                                expanded.insert(*tid);
                            }
                        }
                    }
                }
                candidate_tracks = expanded;
            }
            RippleTargetScope::Group(group_id) => {
                let group = self
                    .groups
                    .get(&group_id)
                    .ok_or(TimelineRippleGroupError::GroupNotFound(group_id))?;
                if !group.linked {
                    return Err(TimelineRippleGroupError::GroupUnlinked(group_id));
                }
                if group.write_protected {
                    return Err(TimelineRippleGroupError::GroupWriteProtected(group_id));
                }
                for tid in &group.member_tracks {
                    if !self.tracks.contains_key(tid) {
                        return Err(TimelineRippleGroupError::TrackNotFound(*tid));
                    }
                    candidate_tracks.insert(*tid);
                }
            }
        }

        let mut affected = BTreeSet::new();
        let mut skipped_protected = BTreeSet::new();
        for tid in candidate_tracks {
            if let Some(track) = self.tracks.get(&tid) {
                if track.is_protected() {
                    skipped_protected.insert(tid);
                } else {
                    affected.insert(tid);
                }
            }
        }
        Ok((affected, skipped_protected))
    }

    fn plan_ripple(
        &self,
        scope: RippleTargetScope,
        operation: RippleEditOperation,
    ) -> Result<PlannedRippleState, TimelineRippleGroupError> {
        let (affected_tracks, skipped_protected_tracks) = self.resolve_scope_tracks(scope)?;
        let mut next_tracks = self.tracks.clone();
        let mut next_crossfades = self.crossfades.clone();

        let mut shifted_clip_count = 0usize;
        let mut removed_clip_count = 0usize;
        let mut trimmed_clip_count = 0usize;
        let mut shifted_crossfade_count = 0usize;
        let mut clamped_crossfade_count = 0usize;
        let mut protected_crossfade_count = 0usize;

        let mut clip_deltas: BTreeMap<ClipId, i128> = BTreeMap::new();
        let mut removed_clips: BTreeSet<ClipId> = BTreeSet::new();
        let mut trimmed_clips: BTreeSet<ClipId> = BTreeSet::new();

        match operation {
            RippleEditOperation::ShiftFromAnchor {
                anchor_tick,
                delta_ticks,
            } => {
                for tid in &affected_tracks {
                    if let Some(track) = next_tracks.get_mut(tid) {
                        for clip in track.clips.values_mut() {
                            if clip.start_tick >= anchor_tick {
                                if clip.locked {
                                    return Err(TimelineRippleGroupError::TrackProtected(*tid));
                                }
                                if delta_ticks != 0 {
                                    let next_start = shift_tick_checked(
                                        clip.start_tick,
                                        clip.duration_ticks,
                                        delta_ticks,
                                    )?;
                                    clip.start_tick = next_start;
                                    clip_deltas.insert(clip.clip_id, delta_ticks);
                                    shifted_clip_count += 1;
                                }
                            }
                        }
                    }
                }
            }
            RippleEditOperation::InsertGap { at_tick, gap_ticks } => {
                if gap_ticks == 0 {
                    return Err(TimelineRippleGroupError::InvalidRange {
                        start_tick: at_tick,
                        end_tick: at_tick,
                    });
                }
                let _ = at_tick
                    .checked_add(gap_ticks)
                    .ok_or(TimelineRippleGroupError::TickOverflow)?;
                let delta = i128::from(gap_ticks);
                for tid in &affected_tracks {
                    if let Some(track) = next_tracks.get_mut(tid) {
                        for clip in track.clips.values_mut() {
                            if clip.start_tick >= at_tick {
                                if clip.locked {
                                    return Err(TimelineRippleGroupError::TrackProtected(*tid));
                                }
                                let next_start = shift_tick_checked(
                                    clip.start_tick,
                                    clip.duration_ticks,
                                    delta,
                                )?;
                                clip.start_tick = next_start;
                                clip_deltas.insert(clip.clip_id, delta);
                                shifted_clip_count += 1;
                            }
                        }
                    }
                }
            }
            RippleEditOperation::DeleteRange {
                start_tick,
                end_tick,
            } => {
                if end_tick <= start_tick {
                    return Err(TimelineRippleGroupError::InvalidRange {
                        start_tick,
                        end_tick,
                    });
                }
                let range_len = end_tick - start_tick;
                let neg_delta = -i128::from(range_len);
                for tid in &affected_tracks {
                    if let Some(track) = next_tracks.get_mut(tid) {
                        let mut to_remove = Vec::new();
                        for clip in track.clips.values_mut() {
                            let clip_start = clip.start_tick;
                            let clip_end = clip.end_tick()?;
                            if clip_end <= start_tick {
                                continue;
                            }
                            if clip.locked {
                                return Err(TimelineRippleGroupError::TrackProtected(*tid));
                            }
                            if clip_start >= end_tick {
                                let next_start =
                                    shift_tick_checked(clip_start, clip.duration_ticks, neg_delta)?;
                                clip.start_tick = next_start;
                                clip_deltas.insert(clip.clip_id, neg_delta);
                                shifted_clip_count += 1;
                            } else if clip_start >= start_tick && clip_end <= end_tick {
                                to_remove.push(clip.clip_id);
                            } else if clip_start < start_tick && clip_end > end_tick {
                                clip.duration_ticks -= range_len;
                                trimmed_clips.insert(clip.clip_id);
                                trimmed_clip_count += 1;
                            } else if clip_start < start_tick {
                                clip.duration_ticks = start_tick - clip_start;
                                trimmed_clips.insert(clip.clip_id);
                                trimmed_clip_count += 1;
                            } else {
                                let consumed_head = end_tick - clip_start;
                                clip.start_tick = start_tick;
                                clip.duration_ticks = clip_end - end_tick;
                                clip.source_offset_ticks = clip
                                    .source_offset_ticks
                                    .checked_add(consumed_head)
                                    .ok_or(TimelineRippleGroupError::TickOverflow)?;
                                clip_deltas.insert(
                                    clip.clip_id,
                                    i128::from(start_tick) - i128::from(clip_start),
                                );
                                trimmed_clips.insert(clip.clip_id);
                                trimmed_clip_count += 1;
                            }
                        }
                        for clip_id in to_remove {
                            track.clips.remove(&clip_id);
                            removed_clips.insert(clip_id);
                            removed_clip_count += 1;
                        }
                    }
                }
            }
        }

        let mut fades_to_remove = Vec::new();
        for (fade_id, fade) in next_crossfades.iter_mut() {
            let out_removed = removed_clips.contains(&fade.outgoing_clip_id);
            let in_removed = removed_clips.contains(&fade.incoming_clip_id);
            let out_delta = clip_deltas
                .get(&fade.outgoing_clip_id)
                .copied()
                .unwrap_or(0);
            let in_delta = clip_deltas
                .get(&fade.incoming_clip_id)
                .copied()
                .unwrap_or(0);
            let out_trimmed = trimmed_clips.contains(&fade.outgoing_clip_id);
            let in_trimmed = trimmed_clips.contains(&fade.incoming_clip_id);

            let range_hits_protected_anchor = match operation {
                RippleEditOperation::DeleteRange {
                    start_tick,
                    end_tick,
                } => {
                    let fade_end = fade
                        .anchor_tick
                        .checked_add(fade.duration_ticks)
                        .ok_or(TimelineRippleGroupError::TickOverflow)?;
                    affected_tracks.contains(&fade.track_id)
                        && fade.anchor_tick < end_tick
                        && fade_end > start_tick
                }
                RippleEditOperation::InsertGap { at_tick, .. } => {
                    let fade_end = fade
                        .anchor_tick
                        .checked_add(fade.duration_ticks)
                        .ok_or(TimelineRippleGroupError::TickOverflow)?;
                    affected_tracks.contains(&fade.track_id)
                        && at_tick > fade.anchor_tick
                        && at_tick < fade_end
                }
                RippleEditOperation::ShiftFromAnchor { .. } => false,
            };

            if fade.protected {
                protected_crossfade_count += 1;
                if out_removed || in_removed || out_delta != in_delta || range_hits_protected_anchor
                {
                    return Err(TimelineRippleGroupError::CrossfadeAnchorProtected(*fade_id));
                }
            }

            if out_removed || in_removed {
                fades_to_remove.push(*fade_id);
                continue;
            }

            if out_delta != 0 && out_delta == in_delta {
                fade.anchor_tick =
                    shift_tick_checked(fade.anchor_tick, fade.duration_ticks, out_delta)?;
                shifted_crossfade_count += 1;
            } else if out_trimmed || in_trimmed {
                if let (Some(out_clip), Some(in_clip)) = (
                    find_clip(&next_tracks, fade.track_id, fade.outgoing_clip_id),
                    find_clip(&next_tracks, fade.track_id, fade.incoming_clip_id),
                ) {
                    let shorter = out_clip.duration_ticks.min(in_clip.duration_ticks);
                    let max_allowed = (shorter / MAX_CROSSFADE_RATIO_DENOMINATOR).max(1);
                    if fade.duration_ticks > max_allowed {
                        if fade.protected {
                            return Err(TimelineRippleGroupError::CrossfadeAnchorProtected(
                                *fade_id,
                            ));
                        }
                        fade.duration_ticks = max_allowed;
                        clamped_crossfade_count += 1;
                    }
                }
            }
        }

        for fade_id in fades_to_remove {
            next_crossfades.remove(&fade_id);
        }

        Ok(PlannedRippleState {
            next_tracks,
            next_crossfades,
            affected_tracks,
            skipped_protected_tracks,
            shifted_clip_count,
            removed_clip_count,
            trimmed_clip_count,
            shifted_crossfade_count,
            clamped_crossfade_count,
            protected_crossfade_count,
        })
    }

    pub fn preview_ripple(
        &self,
        scope: RippleTargetScope,
        operation: RippleEditOperation,
    ) -> Result<RippleImpactPreview, TimelineRippleGroupError> {
        let before_hash =
            compute_snapshot_hash(self.revision, &self.tracks, &self.groups, &self.crossfades);
        let plan = self.plan_ripple(scope, operation)?;
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(TimelineRippleGroupError::TickOverflow)?;
        let after_hash = compute_snapshot_hash(
            next_revision,
            &plan.next_tracks,
            &self.groups,
            &plan.next_crossfades,
        );
        Ok(RippleImpactPreview {
            scope,
            base_revision: self.revision,
            affected_tracks: plan.affected_tracks,
            skipped_protected_tracks: plan.skipped_protected_tracks,
            shifted_clip_count: plan.shifted_clip_count,
            removed_clip_count: plan.removed_clip_count,
            trimmed_clip_count: plan.trimmed_clip_count,
            shifted_crossfade_count: plan.shifted_crossfade_count,
            clamped_crossfade_count: plan.clamped_crossfade_count,
            protected_crossfade_count: plan.protected_crossfade_count,
            before_digest_hex: format_hash_hex(before_hash),
            after_digest_hex: format_hash_hex(after_hash),
        })
    }

    pub fn apply_ripple(
        &mut self,
        label_zh: impl Into<String>,
        scope: RippleTargetScope,
        operation: RippleEditOperation,
        expected_revision: Option<u64>,
    ) -> Result<TransactionRecord, TimelineRippleGroupError> {
        if let Some(expected) = expected_revision
            && expected != self.revision
        {
            return Err(TimelineRippleGroupError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }

        let before_snapshot = self.snapshot();
        let before_hash = compute_snapshot_hash(
            before_snapshot.revision,
            &before_snapshot.tracks,
            &before_snapshot.groups,
            &before_snapshot.crossfades,
        );
        let plan = self.plan_ripple(scope, operation)?;
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(TimelineRippleGroupError::TickOverflow)?;
        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self
            .next_tx_id
            .checked_add(1)
            .ok_or(TimelineRippleGroupError::TickOverflow)?;

        self.revision = next_revision;
        self.tracks = plan.next_tracks;
        self.crossfades = plan.next_crossfades;

        let after_snapshot = self.snapshot();
        let after_hash = compute_snapshot_hash(
            after_snapshot.revision,
            &after_snapshot.tracks,
            &after_snapshot.groups,
            &after_snapshot.crossfades,
        );

        let record = TransactionRecord {
            tx_id,
            label_zh: label_zh.into(),
            scope,
            base_revision: before_snapshot.revision,
            next_revision,
            before_digest_hex: format_hash_hex(before_hash),
            after_digest_hex: format_hash_hex(after_hash),
            affected_tracks: plan.affected_tracks,
            skipped_protected_tracks: plan.skipped_protected_tracks,
            shifted_clip_count: plan.shifted_clip_count,
            removed_clip_count: plan.removed_clip_count,
            trimmed_clip_count: plan.trimmed_clip_count,
            shifted_crossfade_count: plan.shifted_crossfade_count,
            clamped_crossfade_count: plan.clamped_crossfade_count,
            before_snapshot,
            after_snapshot,
        };

        if self.undo_stack.len() >= MAX_TRANSACTION_SNAPSHOT_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(&mut self) -> Result<TransactionRecord, TimelineRippleGroupError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(TimelineRippleGroupError::NothingToUndo)?;
        self.revision = record.before_snapshot.revision;
        self.tracks = record.before_snapshot.tracks.clone();
        self.groups = record.before_snapshot.groups.clone();
        self.crossfades = record.before_snapshot.crossfades.clone();
        self.redo_stack.push(record.clone());
        Ok(record)
    }

    pub fn redo(&mut self) -> Result<TransactionRecord, TimelineRippleGroupError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(TimelineRippleGroupError::NothingToRedo)?;
        self.revision = record.after_snapshot.revision;
        self.tracks = record.after_snapshot.tracks.clone();
        self.groups = record.after_snapshot.groups.clone();
        self.crossfades = record.after_snapshot.crossfades.clone();
        self.undo_stack.push(record.clone());
        Ok(record)
    }

    pub fn verify_crossfade_invariants(&self) -> Result<(), TimelineRippleGroupError> {
        for (fade_id, fade) in &self.crossfades {
            let track = self
                .tracks
                .get(&fade.track_id)
                .ok_or(TimelineRippleGroupError::TrackNotFound(fade.track_id))?;
            let out_clip = track.clips.get(&fade.outgoing_clip_id).ok_or(
                TimelineRippleGroupError::CrossfadeClipMissing(*fade_id, fade.outgoing_clip_id),
            )?;
            let in_clip = track.clips.get(&fade.incoming_clip_id).ok_or(
                TimelineRippleGroupError::CrossfadeClipMissing(*fade_id, fade.incoming_clip_id),
            )?;
            if out_clip.track_id != fade.track_id || in_clip.track_id != fade.track_id {
                return Err(TimelineRippleGroupError::CrossfadeTrackMismatch(*fade_id));
            }
            if fade.duration_ticks == 0 {
                return Err(TimelineRippleGroupError::CrossfadeDurationZero(*fade_id));
            }
        }
        Ok(())
    }
}
