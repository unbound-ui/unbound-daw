use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const SCHEMA_TAG: &str = "playlist_snapshot_diff_model_v1";
pub const MAX_VERSIONS_PER_TRACK: usize = 32;
pub const MAX_CLIPS_PER_VERSION: usize = 2048;
pub const MAX_ROLLBACK_STACK_DEPTH: usize = 256;
pub const MIN_CROSSFADE_MS_X10: u32 = 20;
pub const MAX_CROSSFADE_MS_X10: u32 = 500;
pub const DEFAULT_CROSSFADE_MS_X10: u32 = 100;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotVersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RollbackTxId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl FadeCurveKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::EqualPower => 0,
            Self::Linear => 1,
            Self::SCurve => 2,
            Self::Logarithmic => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S型曲线",
            Self::Logarithmic => "对数曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipFadeSpec {
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub in_curve: FadeCurveKind,
    pub out_curve: FadeCurveKind,
    pub crossfade_ms_x10: u32,
    pub zero_cross_snap: bool,
}

impl Default for ClipFadeSpec {
    fn default() -> Self {
        Self {
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            in_curve: FadeCurveKind::EqualPower,
            out_curve: FadeCurveKind::EqualPower,
            crossfade_ms_x10: DEFAULT_CROSSFADE_MS_X10,
            zero_cross_snap: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotClipRecord {
    pub clip_id: SnapshotClipId,
    pub take_lane_id: u64,
    pub source_tag: String,
    pub start_tick: u64,
    pub len_tick: u64,
    pub source_offset_frames: u64,
    pub gain_millidb: i32,
    pub muted: bool,
    pub fade: ClipFadeSpec,
}

impl SnapshotClipRecord {
    pub fn end_tick(&self) -> Result<u64, SnapshotDiffError> {
        self.start_tick
            .checked_add(self.len_tick)
            .ok_or(SnapshotDiffError::TickOverflow)
    }

    pub fn validate(&self) -> Result<(), SnapshotDiffError> {
        if self.len_tick == 0 {
            return Err(SnapshotDiffError::InvalidClipLength(self.clip_id));
        }
        let _ = self.end_tick()?;
        validate_fade_spec(&self.fade, self.len_tick, self.clip_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSnapshotNode {
    pub version_id: SnapshotVersionId,
    pub parent_version: Option<SnapshotVersionId>,
    pub label_zh: String,
    pub pinned: bool,
    pub clips: BTreeMap<SnapshotClipId, SnapshotClipRecord>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionBranchDigest {
    pub version_id: SnapshotVersionId,
    pub parent_version: Option<SnapshotVersionId>,
    pub label_zh: String,
    pub pinned: bool,
    pub fingerprint: u64,
    pub fingerprint_hex: String,
    pub clip_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipFieldChangeFlags {
    pub take_lane_changed: bool,
    pub source_tag_changed: bool,
    pub span_changed: bool,
    pub source_offset_changed: bool,
    pub gain_changed: bool,
    pub mute_changed: bool,
    pub fade_in_changed: bool,
    pub fade_out_changed: bool,
    pub fade_curve_changed: bool,
    pub crossfade_changed: bool,
    pub zero_cross_changed: bool,
}

impl ClipFieldChangeFlags {
    pub fn has_any(&self) -> bool {
        self.take_lane_changed
            || self.source_tag_changed
            || self.span_changed
            || self.source_offset_changed
            || self.gain_changed
            || self.mute_changed
            || self.has_fade_change()
    }

    pub fn has_fade_change(&self) -> bool {
        self.fade_in_changed
            || self.fade_out_changed
            || self.fade_curve_changed
            || self.crossfade_changed
            || self.zero_cross_changed
    }

    pub fn is_fade_only(&self) -> bool {
        self.has_fade_change()
            && !self.take_lane_changed
            && !self.source_tag_changed
            && !self.span_changed
            && !self.source_offset_changed
            && !self.gain_changed
            && !self.mute_changed
    }

    pub fn is_metadata_only(&self) -> bool {
        !self.take_lane_changed
            && !self.source_tag_changed
            && !self.span_changed
            && !self.source_offset_changed
            && (self.gain_changed || self.mute_changed || self.has_fade_change())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeParameterDiff {
    pub before: ClipFadeSpec,
    pub after: ClipFadeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipDiffKind {
    Added,
    Removed,
    Modified { changes: ClipFieldChangeFlags },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffEntry {
    pub clip_id: SnapshotClipId,
    pub kind: ClipDiffKind,
    pub base_span: Option<(u64, u64)>,
    pub target_span: Option<(u64, u64)>,
    pub fade_diff: Option<FadeParameterDiff>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffReport {
    pub track_id: SnapshotTrackId,
    pub base_version: SnapshotVersionId,
    pub target_version: SnapshotVersionId,
    pub base_fingerprint: u64,
    pub target_fingerprint: u64,
    pub skipped_identical: bool,
    pub entries: Vec<ClipDiffEntry>,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub fade_modified_count: usize,
    pub changed_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreeWayConflictKind {
    BothModifiedSameClip,
    ModifyDeleteConflict,
    BothAddedDifferentContent,
}

impl ThreeWayConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BothModifiedSameClip => "两端均修改了同一片段",
            Self::ModifyDeleteConflict => "一端修改与另一端删除冲突",
            Self::BothAddedDifferentContent => "两端新增了同标识但内容不同的片段",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreeWayConflict {
    pub clip_id: SnapshotClipId,
    pub kind: ThreeWayConflictKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipAtomicDelta {
    pub clip_id: SnapshotClipId,
    pub before: Option<SnapshotClipRecord>,
    pub after: Option<SnapshotClipRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackEntry {
    pub tx_id: RollbackTxId,
    pub label_zh: String,
    pub target_version: SnapshotVersionId,
    pub active_before: SnapshotVersionId,
    pub active_after: SnapshotVersionId,
    pub fingerprint_before: u64,
    pub fingerprint_after: u64,
    pub clip_deltas: Vec<ClipAtomicDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotDiffError {
    EmptyVersionLabel,
    VersionLimitExceeded {
        limit: usize,
    },
    ClipLimitExceeded {
        limit: usize,
    },
    VersionNotFound(SnapshotVersionId),
    ClipNotFound(SnapshotClipId),
    CannotDeleteActiveVersion(SnapshotVersionId),
    CannotDeletePinnedVersion(SnapshotVersionId),
    CannotDeleteRootVersion(SnapshotVersionId),
    CannotDeleteVersionWithChildren(SnapshotVersionId),
    InvalidClipLength(SnapshotClipId),
    TickOverflow,
    InvalidFadeDuration {
        clip_id: SnapshotClipId,
        fade_ticks: u64,
        clip_len: u64,
    },
    InvalidCrossfadeDuration {
        clip_id: SnapshotClipId,
        crossfade_ms_x10: u32,
    },
    InvalidPromoteWindow,
    NothingToUndo,
    NothingToRedo,
    RollbackTargetNotFound(RollbackTxId),
    FingerprintMismatch {
        version_id: SnapshotVersionId,
        expected_hex: String,
        actual_hex: String,
    },
    DuplicateClipInBatch(SnapshotClipId),
    AncestorCycleDetected(SnapshotVersionId),
}

impl fmt::Display for SnapshotDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVersionLabel => write!(f, "版本快照名称不能为空"),
            Self::VersionLimitExceeded { limit } => {
                write!(f, "单轨版本快照数量已达上限（{}）", limit)
            }
            Self::ClipLimitExceeded { limit } => {
                write!(f, "单个版本片段数量已达上限（{}）", limit)
            }
            Self::VersionNotFound(id) => write!(f, "找不到指定的版本快照：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "找不到指定的片段：{}", id.0),
            Self::CannotDeleteActiveVersion(id) => {
                write!(f, "当前激活版本不可删除：{}", id.0)
            }
            Self::CannotDeletePinnedVersion(id) => {
                write!(f, "已固定的快照版本不可删除：{}", id.0)
            }
            Self::CannotDeleteRootVersion(id) => {
                write!(f, "根快照版本不可删除：{}", id.0)
            }
            Self::CannotDeleteVersionWithChildren(id) => {
                write!(f, "存在子分支的版本快照不可删除：{}", id.0)
            }
            Self::InvalidClipLength(id) => write!(f, "片段长度必须大于零：{}", id.0),
            Self::TickOverflow => write!(f, "时间轴位置发生正向溢出"),
            Self::InvalidFadeDuration {
                clip_id,
                fade_ticks,
                clip_len,
            } => write!(
                f,
                "片段 {} 的淡化长度（{}）超出片段总长度（{}）",
                clip_id.0, fade_ticks, clip_len
            ),
            Self::InvalidCrossfadeDuration {
                clip_id,
                crossfade_ms_x10,
            } => write!(
                f,
                "片段 {} 的交叉淡化时长（{}）超出允许范围（2.0 至 50.0 毫秒）",
                clip_id.0, crossfade_ms_x10
            ),
            Self::InvalidPromoteWindow => write!(f, "局部提升区间长度无效或发生溢出"),
            Self::NothingToUndo => write!(f, "回滚栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做操作"),
            Self::RollbackTargetNotFound(tx_id) => {
                write!(f, "在回滚栈中找不到指定事务：{}", tx_id.0)
            }
            Self::FingerprintMismatch {
                version_id,
                expected_hex,
                actual_hex,
            } => write!(
                f,
                "版本 {} 的指纹校验失败（预期 {}，实际 {}）",
                version_id.0, expected_hex, actual_hex
            ),
            Self::DuplicateClipInBatch(id) => {
                write!(f, "原子批次中存在重复的片段编号：{}", id.0)
            }
            Self::AncestorCycleDetected(id) => {
                write!(f, "版本快照树检测到异常父级环路：{}", id.0)
            }
        }
    }
}

impl Error for SnapshotDiffError {}

pub fn fnv1a_update_bytes(state: u64, bytes: &[u8]) -> u64 {
    let mut hash = state;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn fnv1a_update_u64(state: u64, value: u64) -> u64 {
    fnv1a_update_bytes(state, &value.to_le_bytes())
}

pub fn fnv1a_update_u32(state: u64, value: u32) -> u64 {
    fnv1a_update_bytes(state, &value.to_le_bytes())
}

pub fn fnv1a_update_i32(state: u64, value: i32) -> u64 {
    fnv1a_update_bytes(state, &value.to_le_bytes())
}

pub fn fnv1a_update_bool(state: u64, value: bool) -> u64 {
    let byte = if value { 1u8 } else { 0u8 };
    fnv1a_update_bytes(state, &[byte])
}

pub fn fnv1a_update_str(state: u64, value: &str) -> u64 {
    let with_len = fnv1a_update_u64(state, value.len() as u64);
    fnv1a_update_bytes(with_len, value.as_bytes())
}

pub fn format_fingerprint_hex(value: u64) -> String {
    format!("{value:016x}")
}

pub fn compute_clip_fingerprint(clip: &SnapshotClipRecord) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update_u64(hash, clip.clip_id.0);
    hash = fnv1a_update_u64(hash, clip.take_lane_id);
    hash = fnv1a_update_str(hash, &clip.source_tag);
    hash = fnv1a_update_u64(hash, clip.start_tick);
    hash = fnv1a_update_u64(hash, clip.len_tick);
    hash = fnv1a_update_u64(hash, clip.source_offset_frames);
    hash = fnv1a_update_i32(hash, clip.gain_millidb);
    hash = fnv1a_update_bool(hash, clip.muted);
    hash = fnv1a_update_u64(hash, clip.fade.fade_in_ticks);
    hash = fnv1a_update_u64(hash, clip.fade.fade_out_ticks);
    hash = fnv1a_update_bytes(hash, &[clip.fade.in_curve.as_code()]);
    hash = fnv1a_update_bytes(hash, &[clip.fade.out_curve.as_code()]);
    hash = fnv1a_update_u32(hash, clip.fade.crossfade_ms_x10);
    fnv1a_update_bool(hash, clip.fade.zero_cross_snap)
}

pub fn compute_snapshot_fingerprint(
    version_id: SnapshotVersionId,
    parent_version: Option<SnapshotVersionId>,
    label_zh: &str,
    pinned: bool,
    clips: &BTreeMap<SnapshotClipId, SnapshotClipRecord>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update_str(hash, SCHEMA_TAG);
    hash = fnv1a_update_u64(hash, version_id.0);
    match parent_version {
        Some(parent) => {
            hash = fnv1a_update_bool(hash, true);
            hash = fnv1a_update_u64(hash, parent.0);
        }
        None => {
            hash = fnv1a_update_bool(hash, false);
        }
    }
    hash = fnv1a_update_str(hash, label_zh);
    hash = fnv1a_update_bool(hash, pinned);
    hash = fnv1a_update_u64(hash, clips.len() as u64);
    for clip in clips.values() {
        hash = fnv1a_update_u64(hash, compute_clip_fingerprint(clip));
    }
    hash
}

fn validate_fade_spec(
    fade: &ClipFadeSpec,
    clip_len: u64,
    clip_id: SnapshotClipId,
) -> Result<(), SnapshotDiffError> {
    if fade.fade_in_ticks > clip_len {
        return Err(SnapshotDiffError::InvalidFadeDuration {
            clip_id,
            fade_ticks: fade.fade_in_ticks,
            clip_len,
        });
    }
    if fade.fade_out_ticks > clip_len {
        return Err(SnapshotDiffError::InvalidFadeDuration {
            clip_id,
            fade_ticks: fade.fade_out_ticks,
            clip_len,
        });
    }
    if fade.crossfade_ms_x10 != 0
        && (fade.crossfade_ms_x10 < MIN_CROSSFADE_MS_X10
            || fade.crossfade_ms_x10 > MAX_CROSSFADE_MS_X10)
    {
        return Err(SnapshotDiffError::InvalidCrossfadeDuration {
            clip_id,
            crossfade_ms_x10: fade.crossfade_ms_x10,
        });
    }
    Ok(())
}

fn compare_clip_fields(
    base: &SnapshotClipRecord,
    target: &SnapshotClipRecord,
) -> ClipFieldChangeFlags {
    ClipFieldChangeFlags {
        take_lane_changed: base.take_lane_id != target.take_lane_id,
        source_tag_changed: base.source_tag != target.source_tag,
        span_changed: base.start_tick != target.start_tick || base.len_tick != target.len_tick,
        source_offset_changed: base.source_offset_frames != target.source_offset_frames,
        gain_changed: base.gain_millidb != target.gain_millidb,
        mute_changed: base.muted != target.muted,
        fade_in_changed: base.fade.fade_in_ticks != target.fade.fade_in_ticks,
        fade_out_changed: base.fade.fade_out_ticks != target.fade.fade_out_ticks,
        fade_curve_changed: base.fade.in_curve != target.fade.in_curve
            || base.fade.out_curve != target.fade.out_curve,
        crossfade_changed: base.fade.crossfade_ms_x10 != target.fade.crossfade_ms_x10,
        zero_cross_changed: base.fade.zero_cross_snap != target.fade.zero_cross_snap,
    }
}

fn spans_overlap(start_a: u64, len_a: u64, start_b: u64, len_b: u64) -> bool {
    let end_a = start_a.saturating_add(len_a);
    let end_b = start_b.saturating_add(len_b);
    start_a < end_b && start_b < end_a
}

fn node_fingerprint(node: &PlaylistSnapshotNode) -> u64 {
    compute_snapshot_fingerprint(
        node.version_id,
        node.parent_version,
        &node.label_zh,
        node.pinned,
        &node.clips,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSnapshotTree {
    pub track_id: SnapshotTrackId,
    pub root_version: SnapshotVersionId,
    pub active_version: SnapshotVersionId,
    pub nodes: BTreeMap<SnapshotVersionId, PlaylistSnapshotNode>,
    pub next_version_seq: u64,
    pub next_tx_seq: u64,
    pub undo_stack: Vec<RollbackEntry>,
    pub redo_stack: Vec<RollbackEntry>,
}

impl PlaylistSnapshotTree {
    pub fn new(track_id: SnapshotTrackId, root_label_zh: &str) -> Result<Self, SnapshotDiffError> {
        let trimmed = root_label_zh.trim();
        if trimmed.is_empty() {
            return Err(SnapshotDiffError::EmptyVersionLabel);
        }
        let root_id = SnapshotVersionId(1);
        let clips = BTreeMap::new();
        let fingerprint = compute_snapshot_fingerprint(root_id, None, trimmed, true, &clips);
        let root_node = PlaylistSnapshotNode {
            version_id: root_id,
            parent_version: None,
            label_zh: trimmed.to_owned(),
            pinned: true,
            clips,
            fingerprint,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root_node);
        Ok(Self {
            track_id,
            root_version: root_id,
            active_version: root_id,
            nodes,
            next_version_seq: 2,
            next_tx_seq: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn node(
        &self,
        version_id: SnapshotVersionId,
    ) -> Result<&PlaylistSnapshotNode, SnapshotDiffError> {
        self.nodes
            .get(&version_id)
            .ok_or(SnapshotDiffError::VersionNotFound(version_id))
    }

    pub fn fork_version(
        &mut self,
        parent_id: SnapshotVersionId,
        label_zh: &str,
        pinned: bool,
    ) -> Result<SnapshotVersionId, SnapshotDiffError> {
        let trimmed = label_zh.trim();
        if trimmed.is_empty() {
            return Err(SnapshotDiffError::EmptyVersionLabel);
        }
        if self.nodes.len() >= MAX_VERSIONS_PER_TRACK {
            return Err(SnapshotDiffError::VersionLimitExceeded {
                limit: MAX_VERSIONS_PER_TRACK,
            });
        }
        let parent_clips = self.node(parent_id)?.clips.clone();
        let new_id = SnapshotVersionId(self.next_version_seq);
        self.next_version_seq = self
            .next_version_seq
            .checked_add(1)
            .ok_or(SnapshotDiffError::TickOverflow)?;
        let fingerprint =
            compute_snapshot_fingerprint(new_id, Some(parent_id), trimmed, pinned, &parent_clips);
        let node = PlaylistSnapshotNode {
            version_id: new_id,
            parent_version: Some(parent_id),
            label_zh: trimmed.to_owned(),
            pinned,
            clips: parent_clips,
            fingerprint,
        };
        self.nodes.insert(new_id, node);
        Ok(new_id)
    }

    pub fn fork_from_active(
        &mut self,
        label_zh: &str,
        pinned: bool,
    ) -> Result<SnapshotVersionId, SnapshotDiffError> {
        self.fork_version(self.active_version, label_zh, pinned)
    }

    pub fn set_pinned(
        &mut self,
        version_id: SnapshotVersionId,
        pinned: bool,
    ) -> Result<(), SnapshotDiffError> {
        let node = self
            .nodes
            .get_mut(&version_id)
            .ok_or(SnapshotDiffError::VersionNotFound(version_id))?;
        node.pinned = pinned;
        node.fingerprint = node_fingerprint(node);
        Ok(())
    }

    pub fn delete_version(
        &mut self,
        version_id: SnapshotVersionId,
    ) -> Result<(), SnapshotDiffError> {
        if version_id == self.active_version {
            return Err(SnapshotDiffError::CannotDeleteActiveVersion(version_id));
        }
        if version_id == self.root_version {
            return Err(SnapshotDiffError::CannotDeleteRootVersion(version_id));
        }
        let pinned = self.node(version_id)?.pinned;
        if pinned {
            return Err(SnapshotDiffError::CannotDeletePinnedVersion(version_id));
        }
        let has_children = self
            .nodes
            .values()
            .any(|item| item.parent_version == Some(version_id));
        if has_children {
            return Err(SnapshotDiffError::CannotDeleteVersionWithChildren(
                version_id,
            ));
        }
        self.nodes.remove(&version_id);
        Ok(())
    }

    pub fn children_of(&self, version_id: SnapshotVersionId) -> Vec<SnapshotVersionId> {
        self.nodes
            .values()
            .filter(|node| node.parent_version == Some(version_id))
            .map(|node| node.version_id)
            .collect()
    }

    pub fn ancestors_of(
        &self,
        version_id: SnapshotVersionId,
    ) -> Result<Vec<SnapshotVersionId>, SnapshotDiffError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(version_id);
        while let Some(id) = current {
            if !visited.insert(id) {
                return Err(SnapshotDiffError::AncestorCycleDetected(id));
            }
            let node = self.node(id)?;
            chain.push(id);
            current = node.parent_version;
        }
        Ok(chain)
    }

    pub fn lowest_common_ancestor(
        &self,
        left: SnapshotVersionId,
        right: SnapshotVersionId,
    ) -> Result<SnapshotVersionId, SnapshotDiffError> {
        let left_ancestors: BTreeSet<SnapshotVersionId> =
            self.ancestors_of(left)?.into_iter().collect();
        for id in self.ancestors_of(right)? {
            if left_ancestors.contains(&id) {
                return Ok(id);
            }
        }
        Ok(self.root_version)
    }

    pub fn branch_digest(
        &self,
        version_id: SnapshotVersionId,
    ) -> Result<VersionBranchDigest, SnapshotDiffError> {
        let node = self.node(version_id)?;
        Ok(VersionBranchDigest {
            version_id: node.version_id,
            parent_version: node.parent_version,
            label_zh: node.label_zh.clone(),
            pinned: node.pinned,
            fingerprint: node.fingerprint,
            fingerprint_hex: format_fingerprint_hex(node.fingerprint),
            clip_count: node.clips.len(),
        })
    }

    pub fn tree_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_str(hash, SCHEMA_TAG);
        hash = fnv1a_update_u64(hash, self.track_id.0);
        hash = fnv1a_update_u64(hash, self.root_version.0);
        hash = fnv1a_update_u64(hash, self.active_version.0);
        hash = fnv1a_update_u64(hash, self.nodes.len() as u64);
        for node in self.nodes.values() {
            hash = fnv1a_update_u64(hash, node.fingerprint);
        }
        hash
    }

    pub fn verify_version_integrity(
        &self,
        version_id: SnapshotVersionId,
    ) -> Result<(), SnapshotDiffError> {
        let node = self.node(version_id)?;
        let actual = node_fingerprint(node);
        if actual != node.fingerprint {
            return Err(SnapshotDiffError::FingerprintMismatch {
                version_id,
                expected_hex: format_fingerprint_hex(node.fingerprint),
                actual_hex: format_fingerprint_hex(actual),
            });
        }
        Ok(())
    }

    pub fn verify_all_integrity(&self) -> Result<(), SnapshotDiffError> {
        for version_id in self.nodes.keys() {
            self.verify_version_integrity(*version_id)?;
        }
        Ok(())
    }

    pub fn switch_active_version(
        &mut self,
        target_version: SnapshotVersionId,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        self.verify_version_integrity(target_version)?;
        let active_before = self.active_version;
        let fp = self.node(target_version)?.fingerprint;
        self.active_version = target_version;
        let entry = self.build_entry(
            "切换激活播放列表版本",
            target_version,
            active_before,
            target_version,
            fp,
            fp,
            Vec::new(),
        )?;
        self.push_undo(entry.clone());
        Ok(entry)
    }

    pub fn apply_clip_upsert(
        &mut self,
        version_id: SnapshotVersionId,
        clip: SnapshotClipRecord,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        self.apply_clip_batch(version_id, "新增或更新片段", vec![clip], Vec::new())
    }

    pub fn apply_clip_remove(
        &mut self,
        version_id: SnapshotVersionId,
        clip_id: SnapshotClipId,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        self.apply_clip_batch(version_id, "删除片段", Vec::new(), vec![clip_id])
    }

    pub fn apply_clip_fade_update(
        &mut self,
        version_id: SnapshotVersionId,
        clip_id: SnapshotClipId,
        fade: ClipFadeSpec,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        let mut updated = self
            .node(version_id)?
            .clips
            .get(&clip_id)
            .cloned()
            .ok_or(SnapshotDiffError::ClipNotFound(clip_id))?;
        validate_fade_spec(&fade, updated.len_tick, clip_id)?;
        updated.fade = fade;
        self.apply_clip_batch(version_id, "更新片段淡化参数", vec![updated], Vec::new())
    }

    pub fn apply_clip_batch(
        &mut self,
        version_id: SnapshotVersionId,
        label_zh: &str,
        upserts: Vec<SnapshotClipRecord>,
        removes: Vec<SnapshotClipId>,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        self.verify_version_integrity(version_id)?;
        let mut seen = BTreeSet::new();
        for clip in &upserts {
            clip.validate()?;
            if !seen.insert(clip.clip_id) {
                return Err(SnapshotDiffError::DuplicateClipInBatch(clip.clip_id));
            }
        }
        for clip_id in &removes {
            if !seen.insert(*clip_id) {
                return Err(SnapshotDiffError::DuplicateClipInBatch(*clip_id));
            }
        }

        let current_node = self.node(version_id)?;
        let fingerprint_before = current_node.fingerprint;
        let mut simulated_count = current_node.clips.len();
        let mut deltas = Vec::new();

        for clip_id in &removes {
            let before = current_node
                .clips
                .get(clip_id)
                .cloned()
                .ok_or(SnapshotDiffError::ClipNotFound(*clip_id))?;
            simulated_count = simulated_count.saturating_sub(1);
            deltas.push(ClipAtomicDelta {
                clip_id: *clip_id,
                before: Some(before),
                after: None,
            });
        }
        for clip in &upserts {
            let before = current_node.clips.get(&clip.clip_id).cloned();
            if before.is_none() {
                simulated_count = simulated_count.saturating_add(1);
            }
            deltas.push(ClipAtomicDelta {
                clip_id: clip.clip_id,
                before,
                after: Some(clip.clone()),
            });
        }
        if simulated_count > MAX_CLIPS_PER_VERSION {
            return Err(SnapshotDiffError::ClipLimitExceeded {
                limit: MAX_CLIPS_PER_VERSION,
            });
        }

        let active_before = self.active_version;
        let node = self
            .nodes
            .get_mut(&version_id)
            .ok_or(SnapshotDiffError::VersionNotFound(version_id))?;
        for delta in &deltas {
            match &delta.after {
                Some(clip) => {
                    node.clips.insert(delta.clip_id, clip.clone());
                }
                None => {
                    node.clips.remove(&delta.clip_id);
                }
            }
        }
        let fingerprint_after = node_fingerprint(node);
        node.fingerprint = fingerprint_after;

        let entry = self.build_entry(
            label_zh,
            version_id,
            active_before,
            self.active_version,
            fingerprint_before,
            fingerprint_after,
            deltas,
        )?;
        self.push_undo(entry.clone());
        Ok(entry)
    }

    pub fn promote_window(
        &mut self,
        from_version: SnapshotVersionId,
        to_version: SnapshotVersionId,
        window_start: u64,
        window_len: u64,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        if window_len == 0 || window_start.checked_add(window_len).is_none() {
            return Err(SnapshotDiffError::InvalidPromoteWindow);
        }
        self.verify_version_integrity(from_version)?;
        self.verify_version_integrity(to_version)?;

        let mut removes = Vec::new();
        let mut upserts = Vec::new();
        let target_clips = &self.node(to_version)?.clips;
        for clip in target_clips.values() {
            if spans_overlap(clip.start_tick, clip.len_tick, window_start, window_len) {
                removes.push(clip.clip_id);
            }
        }
        let source_clips = &self.node(from_version)?.clips;
        let mut remove_set: BTreeSet<SnapshotClipId> = removes.iter().copied().collect();
        for clip in source_clips.values() {
            if spans_overlap(clip.start_tick, clip.len_tick, window_start, window_len) {
                remove_set.remove(&clip.clip_id);
                upserts.push(clip.clone());
            }
        }
        let final_removes: Vec<SnapshotClipId> = remove_set.into_iter().collect();
        self.apply_clip_batch(to_version, "提升版本区间片段", upserts, final_removes)
    }

    pub fn diff_versions(
        &self,
        base_version: SnapshotVersionId,
        target_version: SnapshotVersionId,
    ) -> Result<SnapshotDiffReport, SnapshotDiffError> {
        let base = self.node(base_version)?;
        let target = self.node(target_version)?;
        self.verify_version_integrity(base_version)?;
        self.verify_version_integrity(target_version)?;

        if base.fingerprint == target.fingerprint {
            return Ok(SnapshotDiffReport {
                track_id: self.track_id,
                base_version,
                target_version,
                base_fingerprint: base.fingerprint,
                target_fingerprint: target.fingerprint,
                skipped_identical: true,
                entries: Vec::new(),
                added_count: 0,
                removed_count: 0,
                modified_count: 0,
                fade_modified_count: 0,
                changed_count: 0,
            });
        }

        let mut all_ids = BTreeSet::new();
        for id in base.clips.keys() {
            all_ids.insert(*id);
        }
        for id in target.clips.keys() {
            all_ids.insert(*id);
        }

        let mut entries = Vec::new();
        let mut added_count = 0usize;
        let mut removed_count = 0usize;
        let mut modified_count = 0usize;
        let mut fade_modified_count = 0usize;

        for clip_id in all_ids {
            match (base.clips.get(&clip_id), target.clips.get(&clip_id)) {
                (None, Some(after)) => {
                    added_count = added_count.saturating_add(1);
                    entries.push(ClipDiffEntry {
                        clip_id,
                        kind: ClipDiffKind::Added,
                        base_span: None,
                        target_span: Some((after.start_tick, after.len_tick)),
                        fade_diff: None,
                    });
                }
                (Some(before), None) => {
                    removed_count = removed_count.saturating_add(1);
                    entries.push(ClipDiffEntry {
                        clip_id,
                        kind: ClipDiffKind::Removed,
                        base_span: Some((before.start_tick, before.len_tick)),
                        target_span: None,
                        fade_diff: None,
                    });
                }
                (Some(before), Some(after)) => {
                    let changes = compare_clip_fields(before, after);
                    if changes.has_any() {
                        modified_count = modified_count.saturating_add(1);
                        let fade_diff = if changes.has_fade_change() {
                            fade_modified_count = fade_modified_count.saturating_add(1);
                            Some(FadeParameterDiff {
                                before: before.fade,
                                after: after.fade,
                            })
                        } else {
                            None
                        };
                        entries.push(ClipDiffEntry {
                            clip_id,
                            kind: ClipDiffKind::Modified { changes },
                            base_span: Some((before.start_tick, before.len_tick)),
                            target_span: Some((after.start_tick, after.len_tick)),
                            fade_diff,
                        });
                    }
                }
                (None, None) => {}
            }
        }

        let changed_count = entries.len();
        Ok(SnapshotDiffReport {
            track_id: self.track_id,
            base_version,
            target_version,
            base_fingerprint: base.fingerprint,
            target_fingerprint: target.fingerprint,
            skipped_identical: false,
            entries,
            added_count,
            removed_count,
            modified_count,
            fade_modified_count,
            changed_count,
        })
    }

    pub fn three_way_conflicts(
        &self,
        base_version: SnapshotVersionId,
        ours_version: SnapshotVersionId,
        theirs_version: SnapshotVersionId,
    ) -> Result<Vec<ThreeWayConflict>, SnapshotDiffError> {
        let base = self.node(base_version)?;
        let ours = self.node(ours_version)?;
        let theirs = self.node(theirs_version)?;

        let mut all_ids = BTreeSet::new();
        for id in base.clips.keys() {
            all_ids.insert(*id);
        }
        for id in ours.clips.keys() {
            all_ids.insert(*id);
        }
        for id in theirs.clips.keys() {
            all_ids.insert(*id);
        }

        let mut conflicts = Vec::new();
        for clip_id in all_ids {
            match (
                base.clips.get(&clip_id),
                ours.clips.get(&clip_id),
                theirs.clips.get(&clip_id),
            ) {
                (None, Some(our_clip), Some(their_clip)) => {
                    if our_clip != their_clip {
                        conflicts.push(ThreeWayConflict {
                            clip_id,
                            kind: ThreeWayConflictKind::BothAddedDifferentContent,
                        });
                    }
                }
                (Some(base_clip), Some(our_clip), None) => {
                    if base_clip != our_clip {
                        conflicts.push(ThreeWayConflict {
                            clip_id,
                            kind: ThreeWayConflictKind::ModifyDeleteConflict,
                        });
                    }
                }
                (Some(base_clip), None, Some(their_clip)) => {
                    if base_clip != their_clip {
                        conflicts.push(ThreeWayConflict {
                            clip_id,
                            kind: ThreeWayConflictKind::ModifyDeleteConflict,
                        });
                    }
                }
                (Some(base_clip), Some(our_clip), Some(their_clip)) => {
                    if base_clip != our_clip && base_clip != their_clip && our_clip != their_clip {
                        conflicts.push(ThreeWayConflict {
                            clip_id,
                            kind: ThreeWayConflictKind::BothModifiedSameClip,
                        });
                    }
                }
                _ => {}
            }
        }
        Ok(conflicts)
    }

    pub fn undo(&mut self) -> Result<RollbackEntry, SnapshotDiffError> {
        let entry = self
            .undo_stack
            .last()
            .cloned()
            .ok_or(SnapshotDiffError::NothingToUndo)?;
        self.apply_rollback_direction(&entry, false)?;
        self.undo_stack.pop();
        self.redo_stack.push(entry.clone());
        Ok(entry)
    }

    pub fn redo(&mut self) -> Result<RollbackEntry, SnapshotDiffError> {
        let entry = self
            .redo_stack
            .last()
            .cloned()
            .ok_or(SnapshotDiffError::NothingToRedo)?;
        self.apply_rollback_direction(&entry, true)?;
        self.redo_stack.pop();
        self.undo_stack.push(entry.clone());
        Ok(entry)
    }

    pub fn rollback_to_tx(
        &mut self,
        tx_id: RollbackTxId,
    ) -> Result<Vec<RollbackEntry>, SnapshotDiffError> {
        let pos = self
            .undo_stack
            .iter()
            .position(|entry| entry.tx_id == tx_id)
            .ok_or(SnapshotDiffError::RollbackTargetNotFound(tx_id))?;
        let steps_to_undo = self.undo_stack.len().saturating_sub(pos);
        let mut rolled_back = Vec::with_capacity(steps_to_undo);
        for _ in 0..steps_to_undo {
            rolled_back.push(self.undo()?);
        }
        Ok(rolled_back)
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    fn apply_rollback_direction(
        &mut self,
        entry: &RollbackEntry,
        forward: bool,
    ) -> Result<(), SnapshotDiffError> {
        let expected_before = if forward {
            entry.fingerprint_before
        } else {
            entry.fingerprint_after
        };
        let expected_after = if forward {
            entry.fingerprint_after
        } else {
            entry.fingerprint_before
        };

        let current_fp = self.node(entry.target_version)?.fingerprint;
        if current_fp != expected_before {
            return Err(SnapshotDiffError::FingerprintMismatch {
                version_id: entry.target_version,
                expected_hex: format_fingerprint_hex(expected_before),
                actual_hex: format_fingerprint_hex(current_fp),
            });
        }

        let mut candidate_clips = self.node(entry.target_version)?.clips.clone();
        if forward {
            for delta in &entry.clip_deltas {
                match &delta.after {
                    Some(clip) => {
                        candidate_clips.insert(delta.clip_id, clip.clone());
                    }
                    None => {
                        candidate_clips.remove(&delta.clip_id);
                    }
                }
            }
        } else {
            for delta in entry.clip_deltas.iter().rev() {
                match &delta.before {
                    Some(clip) => {
                        candidate_clips.insert(delta.clip_id, clip.clone());
                    }
                    None => {
                        candidate_clips.remove(&delta.clip_id);
                    }
                }
            }
        }

        let node_meta = self.node(entry.target_version)?;
        let computed_after = compute_snapshot_fingerprint(
            node_meta.version_id,
            node_meta.parent_version,
            &node_meta.label_zh,
            node_meta.pinned,
            &candidate_clips,
        );
        if computed_after != expected_after {
            return Err(SnapshotDiffError::FingerprintMismatch {
                version_id: entry.target_version,
                expected_hex: format_fingerprint_hex(expected_after),
                actual_hex: format_fingerprint_hex(computed_after),
            });
        }

        let node = self
            .nodes
            .get_mut(&entry.target_version)
            .ok_or(SnapshotDiffError::VersionNotFound(entry.target_version))?;
        node.clips = candidate_clips;
        node.fingerprint = computed_after;
        self.active_version = if forward {
            entry.active_after
        } else {
            entry.active_before
        };
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn build_entry(
        &mut self,
        label_zh: &str,
        target_version: SnapshotVersionId,
        active_before: SnapshotVersionId,
        active_after: SnapshotVersionId,
        fingerprint_before: u64,
        fingerprint_after: u64,
        clip_deltas: Vec<ClipAtomicDelta>,
    ) -> Result<RollbackEntry, SnapshotDiffError> {
        let tx_id = RollbackTxId(self.next_tx_seq);
        self.next_tx_seq = self
            .next_tx_seq
            .checked_add(1)
            .ok_or(SnapshotDiffError::TickOverflow)?;
        Ok(RollbackEntry {
            tx_id,
            label_zh: label_zh.to_owned(),
            target_version,
            active_before,
            active_after,
            fingerprint_before,
            fingerprint_after,
            clip_deltas,
        })
    }

    fn push_undo(&mut self, entry: RollbackEntry) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= MAX_ROLLBACK_STACK_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
    }
}

#[cfg(test)]
mod tests;
