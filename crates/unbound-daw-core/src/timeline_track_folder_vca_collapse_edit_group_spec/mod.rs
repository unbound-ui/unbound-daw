use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_NESTING_DEPTH: usize = 8;
const MAX_ALLOWED_NESTING_DEPTH: usize = 32;
const MIN_GAIN_CENTIDB: i32 = -14400;
const MAX_GAIN_CENTIDB: i32 = 2400;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackNodeId(pub u64);

impl fmt::Display for TrackNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "轨#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

impl fmt::Display for ClipId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "片段#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EditGroupId(pub u64);

impl fmt::Display for EditGroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "编辑组#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaGroupId(pub u64);

impl fmt::Display for VcaGroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VCA组#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickSpan {
    pub start: u64,
    pub length: u64,
}

impl TickSpan {
    pub fn new(start: u64, length: u64) -> Result<Self, FolderVcaEditSpecError> {
        if length == 0 || start.checked_add(length).is_none() {
            return Err(FolderVcaEditSpecError::InvalidClipSpan { start, length });
        }
        Ok(Self { start, length })
    }

    pub fn end(self) -> u64 {
        self.start.saturating_add(self.length)
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end() && other.start < self.end()
    }

    pub fn contains_tick_strictly(self, tick: u64) -> bool {
        tick > self.start && tick < self.end()
    }

    pub fn contains_tick_inclusive_start(self, tick: u64) -> bool {
        tick >= self.start && tick < self.end()
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let lo = self.start.max(other.start);
        let hi = self.end().min(other.end());
        if hi > lo {
            Some(Self {
                start: lo,
                length: hi - lo,
            })
        } else {
            None
        }
    }

    pub fn shifted(self, delta: i64, clip_id: ClipId) -> Result<Self, FolderVcaEditSpecError> {
        let next_start = if delta >= 0 {
            self.start
                .checked_add(delta as u64)
                .ok_or(FolderVcaEditSpecError::MoveUnderflow {
                    clip: clip_id,
                    start: self.start,
                    delta,
                })?
        } else {
            let abs = delta.unsigned_abs();
            self.start
                .checked_sub(abs)
                .ok_or(FolderVcaEditSpecError::MoveUnderflow {
                    clip: clip_id,
                    start: self.start,
                    delta,
                })?
        };
        if next_start.checked_add(self.length).is_none() {
            return Err(FolderVcaEditSpecError::InvalidClipSpan {
                start: next_start,
                length: self.length,
            });
        }
        Ok(Self {
            start: next_start,
            length: self.length,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackNodeKind {
    Audio,
    Midi,
    Instrument,
    Folder,
    BusFolder,
    VcaMaster,
}

impl TrackNodeKind {
    pub fn is_folder_container(self) -> bool {
        matches!(self, Self::Folder | Self::BusFolder)
    }

    pub fn is_leaf_track(self) -> bool {
        matches!(self, Self::Audio | Self::Midi | Self::Instrument)
    }

    pub fn is_vca_controller_capable(self) -> bool {
        matches!(self, Self::VcaMaster | Self::BusFolder)
    }

    pub fn is_record_eligible(self) -> bool {
        matches!(self, Self::Audio | Self::Midi | Self::Instrument)
    }

    pub fn carries_audio_bus_path(self) -> bool {
        matches!(self, Self::BusFolder)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::Folder => "组织文件夹",
            Self::BusFolder => "母线文件夹",
            Self::VcaMaster => "VCA主控轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FolderCollapseState {
    Expanded,
    Compact,
    Collapsed,
}

impl FolderCollapseState {
    pub fn hides_descendants(self) -> bool {
        matches!(self, Self::Collapsed)
    }

    pub fn shows_overview_lane(self) -> bool {
        matches!(self, Self::Collapsed | Self::Compact)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloModePolicy {
    SoloInPlace,
    SoloSafeExempt,
    ExclusiveSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordArmCascadePolicy {
    ExplicitOnly,
    CascadeToEligibleChildren,
    ExclusiveSingleArm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VcaLinkBehavior {
    GainAndMuteSolo,
    GainAndMuteOnly,
    GainOnly,
}

impl VcaLinkBehavior {
    pub fn cascades_mute(self) -> bool {
        matches!(self, Self::GainAndMuteSolo | Self::GainAndMuteOnly)
    }

    pub fn cascades_solo(self) -> bool {
        matches!(self, Self::GainAndMuteSolo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditGroupMemberScope {
    PhaseLockedSelection,
    TimeRangeLinked,
    TrackVisibilityAware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditGroupCapabilities {
    pub link_cut_split: bool,
    pub link_move_nudge: bool,
    pub link_trim_edges: bool,
    pub link_delete_ripple: bool,
    pub link_mute_solo: bool,
    pub link_record_arm: bool,
    pub link_folder_collapse: bool,
    pub suspended: bool,
}

impl Default for EditGroupCapabilities {
    fn default() -> Self {
        Self {
            link_cut_split: true,
            link_move_nudge: true,
            link_trim_edges: true,
            link_delete_ripple: true,
            link_mute_solo: true,
            link_record_arm: false,
            link_folder_collapse: true,
            suspended: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteOrigin {
    ExplicitSelf,
    AncestorFolder(TrackNodeId),
    VcaMaster(VcaGroupId),
    EditGroupPeer(EditGroupId),
    IndirectSoloDim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloOrigin {
    ExplicitSelf,
    AncestorFolder(TrackNodeId),
    VcaMaster(VcaGroupId),
    EditGroupPeer(EditGroupId),
    BusPassThroughForDescendant(TrackNodeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordArmOrigin {
    ExplicitSelf,
    AncestorFolder(TrackNodeId),
    EditGroupPeer(EditGroupId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderVcaEditSpecError {
    DuplicateNode(TrackNodeId),
    NodeNotFound(TrackNodeId),
    ParentNotFolder(TrackNodeId),
    SelfParentingForbidden(TrackNodeId),
    CycleDetected {
        child: TrackNodeId,
        ancestor: TrackNodeId,
    },
    MaxNestingDepthExceeded {
        node: TrackNodeId,
        depth: usize,
        limit: usize,
    },
    NonEmptyFolderRemovalForbidden(TrackNodeId),
    DuplicateClip(ClipId),
    ClipNotFound(ClipId),
    ClipTrackNotLeaf(TrackNodeId),
    InvalidClipSpan {
        start: u64,
        length: u64,
    },
    SplitPointOutOfRange {
        clip: ClipId,
        split_tick: u64,
        start: u64,
        end: u64,
    },
    MoveUnderflow {
        clip: ClipId,
        start: u64,
        delta: i64,
    },
    DuplicateEditGroup(EditGroupId),
    EditGroupNotFound(EditGroupId),
    DuplicateVcaGroup(VcaGroupId),
    VcaGroupNotFound(VcaGroupId),
    VcaMasterInvalidKind(TrackNodeId),
    VcaCycleDetected {
        vca_group: VcaGroupId,
        master: TrackNodeId,
        member: TrackNodeId,
    },
    VcaGainOutOfRange {
        vca_group: VcaGroupId,
        gain_centidb: i32,
    },
    TrackGainOutOfRange {
        node: TrackNodeId,
        gain_centidb: i32,
    },
    NodeLockedForEditing(TrackNodeId),
    FolderNotCollapsedForOverviewEdit(TrackNodeId),
    OverviewRangeInvalid {
        start: u64,
        end: u64,
    },
    EmptyNameForbidden,
    InvalidSpecConfig(String),
    RecordArmIneligibleNode(TrackNodeId),
    VcaGroupInactiveForCoalesce(VcaGroupId),
}

impl fmt::Display for FolderVcaEditSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNode(id) => write!(f, "轨道节点标识重复：{}", id),
            Self::NodeNotFound(id) => write!(f, "未找到指定的轨道节点：{}", id),
            Self::ParentNotFolder(id) => {
                write!(f, "父级节点 {} 不是文件夹容器，无法挂载子轨", id)
            }
            Self::SelfParentingForbidden(id) => {
                write!(f, "禁止将轨道节点 {} 设为自身的父级", id)
            }
            Self::CycleDetected { child, ancestor } => write!(
                f,
                "检测到轨道文件夹层级环路：无法将 {} 挂载至后代节点 {}",
                child, ancestor
            ),
            Self::MaxNestingDepthExceeded { node, depth, limit } => write!(
                f,
                "轨道节点 {} 的嵌套深度 {} 超过规范上限 {}",
                node, depth, limit
            ),
            Self::NonEmptyFolderRemovalForbidden(id) => {
                write!(f, "文件夹 {} 仍包含子轨道，禁止直接删除", id)
            }
            Self::DuplicateClip(id) => write!(f, "时间轴片段标识重复：{}", id),
            Self::ClipNotFound(id) => write!(f, "未找到指定的时间轴片段：{}", id),
            Self::ClipTrackNotLeaf(id) => {
                write!(f, "节点 {} 不是可承载片段的叶轨道", id)
            }
            Self::InvalidClipSpan { start, length } => write!(
                f,
                "时间轴片段区间非法：起点 {}、长度 {} 无效或发生溢出",
                start, length
            ),
            Self::SplitPointOutOfRange {
                clip,
                split_tick,
                start,
                end,
            } => write!(
                f,
                "片段 {} 的分割点 {} 不在有效内部区间 ({}, {}) 内",
                clip, split_tick, start, end
            ),
            Self::MoveUnderflow { clip, start, delta } => write!(
                f,
                "片段 {} 从起点 {} 平移 {} 刻后发生时间轴下溢或溢出",
                clip, start, delta
            ),
            Self::DuplicateEditGroup(id) => write!(f, "编辑组标识重复：{}", id),
            Self::EditGroupNotFound(id) => write!(f, "未找到指定的编辑组：{}", id),
            Self::DuplicateVcaGroup(id) => write!(f, "VCA 控制组标识重复：{}", id),
            Self::VcaGroupNotFound(id) => write!(f, "未找到指定的 VCA 控制组：{}", id),
            Self::VcaMasterInvalidKind(id) => {
                write!(f, "节点 {} 类型不支持作为 VCA 主控轨", id)
            }
            Self::VcaCycleDetected {
                vca_group,
                master,
                member,
            } => write!(
                f,
                "检测到 VCA 与文件夹联动环路：{} 主控 {} 无法受控或反向挂载成员 {}",
                vca_group, master, member
            ),
            Self::VcaGainOutOfRange {
                vca_group,
                gain_centidb,
            } => write!(
                f,
                "{} 增益偏移 {} 厘分贝超出允许范围 [{}, {}]",
                vca_group, gain_centidb, MIN_GAIN_CENTIDB, MAX_GAIN_CENTIDB
            ),
            Self::TrackGainOutOfRange { node, gain_centidb } => write!(
                f,
                "节点 {} 基础增益 {} 厘分贝超出允许范围 [{}, {}]",
                node, gain_centidb, MIN_GAIN_CENTIDB, MAX_GAIN_CENTIDB
            ),
            Self::NodeLockedForEditing(id) => {
                write!(f, "轨道节点 {} 已锁定，严格模式下拒绝联动编辑", id)
            }
            Self::FolderNotCollapsedForOverviewEdit(id) => {
                write!(
                    f,
                    "文件夹 {} 当前未处于折叠态，无法执行折叠概览联动编辑",
                    id
                )
            }
            Self::OverviewRangeInvalid { start, end } => {
                write!(
                    f,
                    "概览联动编辑区间非法：起点 {} 必须小于终点 {}",
                    start, end
                )
            }
            Self::EmptyNameForbidden => write!(f, "名称不能为空或仅包含空白字符"),
            Self::InvalidSpecConfig(reason) => write!(f, "规范配置参数非法：{}", reason),
            Self::RecordArmIneligibleNode(id) => {
                write!(f, "节点 {} 不具备录音预备资格", id)
            }
            Self::VcaGroupInactiveForCoalesce(id) => {
                write!(f, "{} 当前未激活，无法执行增益固化并轨", id)
            }
        }
    }
}

impl std::error::Error for FolderVcaEditSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderVcaEditSpecConfig {
    pub max_nesting_depth: usize,
    pub solo_mode: SoloModePolicy,
    pub record_arm_policy: RecordArmCascadePolicy,
    pub overview_merge_gap_ticks: u64,
    pub require_collapsed_for_overview_edit: bool,
    pub strict_lock_on_folder_edit: bool,
    pub min_clip_length_ticks: u64,
}

impl Default for FolderVcaEditSpecConfig {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            solo_mode: SoloModePolicy::SoloSafeExempt,
            record_arm_policy: RecordArmCascadePolicy::CascadeToEligibleChildren,
            overview_merge_gap_ticks: 0,
            require_collapsed_for_overview_edit: true,
            strict_lock_on_folder_edit: false,
            min_clip_length_ticks: 1,
        }
    }
}

impl FolderVcaEditSpecConfig {
    pub fn validate(&self) -> Result<(), FolderVcaEditSpecError> {
        if self.max_nesting_depth == 0 || self.max_nesting_depth > MAX_ALLOWED_NESTING_DEPTH {
            return Err(FolderVcaEditSpecError::InvalidSpecConfig(format!(
                "最大嵌套深度必须在 1 至 {} 之间",
                MAX_ALLOWED_NESTING_DEPTH
            )));
        }
        if self.min_clip_length_ticks == 0 {
            return Err(FolderVcaEditSpecError::InvalidSpecConfig(String::from(
                "最小片段长度必须大于 0 刻",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFolderNode {
    pub id: TrackNodeId,
    pub name: String,
    pub kind: TrackNodeKind,
    pub parent: Option<TrackNodeId>,
    pub children: Vec<TrackNodeId>,
    pub collapse_state: FolderCollapseState,
    pub locked: bool,
    pub explicit_mute: bool,
    pub explicit_solo: bool,
    pub solo_safe: bool,
    pub explicit_record_arm: bool,
    pub input_monitoring: bool,
    pub base_gain_centidb: i32,
    pub color_index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNodeCreateRequest {
    pub id: TrackNodeId,
    pub name: String,
    pub kind: TrackNodeKind,
    pub parent: Option<TrackNodeId>,
    pub base_gain_centidb: i32,
    pub solo_safe: bool,
    pub locked: bool,
    pub color_index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: ClipId,
    pub track_id: TrackNodeId,
    pub span: TickSpan,
    pub source_offset: u64,
    pub name: String,
    pub muted: bool,
    pub locked: bool,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroupSpec {
    pub id: EditGroupId,
    pub name: String,
    pub members: BTreeSet<TrackNodeId>,
    pub capabilities: EditGroupCapabilities,
    pub scope: EditGroupMemberScope,
    pub strict_lock_enforcement: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaGroupSpec {
    pub id: VcaGroupId,
    pub name: String,
    pub master_node: TrackNodeId,
    pub members: BTreeSet<TrackNodeId>,
    pub gain_offset_centidb: i32,
    pub behavior: VcaLinkBehavior,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTrackRow {
    pub node_id: TrackNodeId,
    pub kind: TrackNodeKind,
    pub nesting_depth: usize,
    pub collapse_state: FolderCollapseState,
    pub hidden_descendant_count: usize,
    pub shows_overview_lane: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewClipBlock {
    pub span: TickSpan,
    pub covered_clip_ids: BTreeSet<ClipId>,
    pub covered_track_ids: BTreeSet<TrackNodeId>,
    pub clip_count: usize,
    pub has_locked_clips: bool,
    pub has_muted_clips: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewLaneProjection {
    pub folder_id: TrackNodeId,
    pub collapse_state: FolderCollapseState,
    pub descendant_leaf_count: usize,
    pub total_clip_count: usize,
    pub blocks: Vec<OverviewClipBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewHitResult {
    pub folder_id: TrackNodeId,
    pub query_tick: u64,
    pub block_index: usize,
    pub block: OverviewClipBlock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitClipPair {
    pub original_clip: ClipId,
    pub right_clip: ClipId,
    pub track_id: TrackNodeId,
    pub split_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedEditResult {
    pub anchor_folder: TrackNodeId,
    pub triggered_edit_groups: BTreeSet<EditGroupId>,
    pub target_leaf_tracks: BTreeSet<TrackNodeId>,
    pub modified_clips: BTreeSet<ClipId>,
    pub created_clips: Vec<ClipId>,
    pub deleted_clips: BTreeSet<ClipId>,
    pub split_pairs: Vec<SplitClipPair>,
    pub skipped_locked_tracks: BTreeSet<TrackNodeId>,
    pub skipped_locked_clips: BTreeSet<ClipId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveTrackState {
    pub node_id: TrackNodeId,
    pub kind: TrackNodeKind,
    pub nesting_depth: usize,
    pub visible_in_timeline: bool,
    pub effective_muted: bool,
    pub indirectly_muted_by_solo: bool,
    pub effective_solo: bool,
    pub effective_audible: bool,
    pub effective_record_armed: bool,
    pub effective_input_monitoring: bool,
    pub effective_gain_centidb: i32,
    pub mute_origins: BTreeSet<MuteOrigin>,
    pub solo_origins: BTreeSet<SoloOrigin>,
    pub record_arm_origins: BTreeSet<RecordArmOrigin>,
    pub applied_vca_groups: BTreeSet<VcaGroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadeAuditReport {
    pub total_nodes: usize,
    pub folder_count: usize,
    pub leaf_track_count: usize,
    pub vca_group_count: usize,
    pub edit_group_count: usize,
    pub max_observed_depth: usize,
    pub any_solo_active: bool,
    pub audible_leaf_count: usize,
    pub muted_leaf_count: usize,
    pub armed_leaf_count: usize,
    pub armed_while_muted_tracks: BTreeSet<TrackNodeId>,
    pub state_fingerprint: u64,
    pub summary_zh: String,
    pub effective_states: BTreeMap<TrackNodeId, EffectiveTrackState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapseLayoutSnapshot {
    pub folder_states: BTreeMap<TrackNodeId, FolderCollapseState>,
    pub edit_group_suspended: BTreeMap<EditGroupId, bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRestoreSummary {
    pub restored_count: usize,
    pub skipped_missing_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeMixFlagsSnapshot {
    pub explicit_mute: bool,
    pub explicit_solo: bool,
    pub solo_safe: bool,
    pub explicit_record_arm: bool,
    pub input_monitoring: bool,
    pub base_gain_centidb: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixStateSnapshot {
    pub node_flags: BTreeMap<TrackNodeId, NodeMixFlagsSnapshot>,
    pub vca_offsets: BTreeMap<VcaGroupId, (i32, bool)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaCoalesceEntry {
    pub node_id: TrackNodeId,
    pub previous_gain_centidb: i32,
    pub next_gain_centidb: i32,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaCoalescePlan {
    pub vca_group_id: VcaGroupId,
    pub applied_offset_centidb: i32,
    pub entries: Vec<VcaCoalesceEntry>,
    pub clamped_node_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseLockAuditResult {
    pub edit_group_id: EditGroupId,
    pub member_leaf_tracks: BTreeSet<TrackNodeId>,
    pub tolerance_ticks: u64,
    pub is_phase_locked: bool,
    pub aligned_clip_count: usize,
    pub misaligned_clip_ids: BTreeSet<ClipId>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditActionKind {
    Split,
    Move,
    CutDelete,
    Trim,
}

#[derive(Debug, Clone)]
pub struct TrackFolderVcaCollapseEngine {
    config: FolderVcaEditSpecConfig,
    nodes: BTreeMap<TrackNodeId, TrackFolderNode>,
    root_order: Vec<TrackNodeId>,
    clips: BTreeMap<ClipId, TimelineClip>,
    edit_groups: BTreeMap<EditGroupId, EditGroupSpec>,
    vca_groups: BTreeMap<VcaGroupId, VcaGroupSpec>,
    next_generated_clip_id: u64,
}

impl TrackFolderVcaCollapseEngine {
    pub fn new(config: FolderVcaEditSpecConfig) -> Result<Self, FolderVcaEditSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            root_order: Vec::new(),
            clips: BTreeMap::new(),
            edit_groups: BTreeMap::new(),
            vca_groups: BTreeMap::new(),
            next_generated_clip_id: 1_000_000,
        })
    }

    pub fn config(&self) -> &FolderVcaEditSpecConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: FolderVcaEditSpecConfig,
    ) -> Result<(), FolderVcaEditSpecError> {
        config.validate()?;
        let observed = self.max_observed_depth();
        if observed > config.max_nesting_depth {
            return Err(FolderVcaEditSpecError::InvalidSpecConfig(format!(
                "当前轨道树深度 {} 超过新配置上限 {}",
                observed, config.max_nesting_depth
            )));
        }
        self.config = config;
        Ok(())
    }

    pub fn node(&self, id: TrackNodeId) -> Option<&TrackFolderNode> {
        self.nodes.get(&id)
    }

    pub fn clip(&self, id: ClipId) -> Option<&TimelineClip> {
        self.clips.get(&id)
    }

    pub fn edit_group(&self, id: EditGroupId) -> Option<&EditGroupSpec> {
        self.edit_groups.get(&id)
    }

    pub fn vca_group(&self, id: VcaGroupId) -> Option<&VcaGroupSpec> {
        self.vca_groups.get(&id)
    }

    pub fn all_clips(&self) -> &BTreeMap<ClipId, TimelineClip> {
        &self.clips
    }

    pub fn add_node(
        &mut self,
        request: TrackNodeCreateRequest,
    ) -> Result<(), FolderVcaEditSpecError> {
        if request.name.trim().is_empty() {
            return Err(FolderVcaEditSpecError::EmptyNameForbidden);
        }
        if self.nodes.contains_key(&request.id) {
            return Err(FolderVcaEditSpecError::DuplicateNode(request.id));
        }
        if request.base_gain_centidb < MIN_GAIN_CENTIDB
            || request.base_gain_centidb > MAX_GAIN_CENTIDB
        {
            return Err(FolderVcaEditSpecError::TrackGainOutOfRange {
                node: request.id,
                gain_centidb: request.base_gain_centidb,
            });
        }
        if let Some(parent_id) = request.parent {
            if parent_id == request.id {
                return Err(FolderVcaEditSpecError::SelfParentingForbidden(request.id));
            }
            let parent_node = self
                .nodes
                .get(&parent_id)
                .ok_or(FolderVcaEditSpecError::NodeNotFound(parent_id))?;
            if !parent_node.kind.is_folder_container() {
                return Err(FolderVcaEditSpecError::ParentNotFolder(parent_id));
            }
            let next_depth = self.node_depth(parent_id)? + 1;
            if next_depth > self.config.max_nesting_depth {
                return Err(FolderVcaEditSpecError::MaxNestingDepthExceeded {
                    node: request.id,
                    depth: next_depth,
                    limit: self.config.max_nesting_depth,
                });
            }
        }
        let node = TrackFolderNode {
            id: request.id,
            name: request.name,
            kind: request.kind,
            parent: request.parent,
            children: Vec::new(),
            collapse_state: FolderCollapseState::Expanded,
            locked: request.locked,
            explicit_mute: false,
            explicit_solo: false,
            solo_safe: request.solo_safe,
            explicit_record_arm: false,
            input_monitoring: false,
            base_gain_centidb: request.base_gain_centidb,
            color_index: request.color_index,
        };
        self.nodes.insert(request.id, node);
        if let Some(parent_id) = request.parent {
            if let Some(parent_node) = self.nodes.get_mut(&parent_id) {
                parent_node.children.push(request.id);
            }
        } else {
            self.root_order.push(request.id);
        }
        Ok(())
    }

    pub fn reparent_node(
        &mut self,
        node_id: TrackNodeId,
        new_parent: Option<TrackNodeId>,
    ) -> Result<(), FolderVcaEditSpecError> {
        let current_parent = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?
            .parent;
        if current_parent == new_parent {
            return Ok(());
        }
        if let Some(target_parent) = new_parent {
            if target_parent == node_id {
                return Err(FolderVcaEditSpecError::SelfParentingForbidden(node_id));
            }
            let target_node = self
                .nodes
                .get(&target_parent)
                .ok_or(FolderVcaEditSpecError::NodeNotFound(target_parent))?;
            if !target_node.kind.is_folder_container() {
                return Err(FolderVcaEditSpecError::ParentNotFolder(target_parent));
            }
            let subtree = self.subtree_nodes(node_id)?;
            if subtree.contains(&target_parent) {
                return Err(FolderVcaEditSpecError::CycleDetected {
                    child: node_id,
                    ancestor: target_parent,
                });
            }
            let target_depth = self.node_depth(target_parent)?;
            let height = self.subtree_height(node_id)?;
            let new_max_depth = target_depth + 1 + height;
            if new_max_depth > self.config.max_nesting_depth {
                return Err(FolderVcaEditSpecError::MaxNestingDepthExceeded {
                    node: node_id,
                    depth: new_max_depth,
                    limit: self.config.max_nesting_depth,
                });
            }
            self.check_vca_folder_cycle_after_reparent(node_id, target_parent)?;
        }
        if let Some(old_parent) = current_parent {
            if let Some(old_node) = self.nodes.get_mut(&old_parent) {
                old_node.children.retain(|id| *id != node_id);
            }
        } else {
            self.root_order.retain(|id| *id != node_id);
        }
        if let Some(target_parent) = new_parent {
            if let Some(target_node) = self.nodes.get_mut(&target_parent) {
                target_node.children.push(node_id);
            }
        } else {
            self.root_order.push(node_id);
        }
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.parent = new_parent;
        }
        Ok(())
    }

    pub fn remove_node(
        &mut self,
        node_id: TrackNodeId,
        recursive: bool,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        if !node.children.is_empty() && !recursive {
            return Err(FolderVcaEditSpecError::NonEmptyFolderRemovalForbidden(
                node_id,
            ));
        }
        let parent_id = node.parent;
        let removed = self.subtree_nodes(node_id)?;
        if let Some(pid) = parent_id {
            if let Some(parent_node) = self.nodes.get_mut(&pid) {
                parent_node.children.retain(|id| *id != node_id);
            }
        } else {
            self.root_order.retain(|id| *id != node_id);
        }
        for id in &removed {
            self.nodes.remove(id);
        }
        self.clips
            .retain(|_, clip| !removed.contains(&clip.track_id));
        for group in self.edit_groups.values_mut() {
            for id in &removed {
                group.members.remove(id);
            }
        }
        let invalid_vcas: Vec<VcaGroupId> = self
            .vca_groups
            .iter()
            .filter_map(|(gid, grp)| {
                if removed.contains(&grp.master_node) {
                    Some(*gid)
                } else {
                    None
                }
            })
            .collect();
        for gid in invalid_vcas {
            self.vca_groups.remove(&gid);
        }
        for vca in self.vca_groups.values_mut() {
            for id in &removed {
                vca.members.remove(id);
            }
        }
        Ok(removed)
    }

    pub fn set_node_locked(
        &mut self,
        node_id: TrackNodeId,
        locked: bool,
    ) -> Result<(), FolderVcaEditSpecError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        node.locked = locked;
        Ok(())
    }

    pub fn set_collapse_state(
        &mut self,
        folder_id: TrackNodeId,
        state: FolderCollapseState,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        let is_folder = self
            .nodes
            .get(&folder_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(folder_id))?
            .kind
            .is_folder_container();
        if !is_folder {
            return Err(FolderVcaEditSpecError::ParentNotFolder(folder_id));
        }
        let mut updated = BTreeSet::new();
        updated.insert(folder_id);
        let peers =
            self.collect_edit_group_linked_peers(folder_id, |caps| caps.link_folder_collapse);
        for peer_id in peers {
            if let Some(peer) = self.nodes.get(&peer_id)
                && peer.kind.is_folder_container()
            {
                updated.insert(peer_id);
            }
        }
        for id in &updated {
            if let Some(node) = self.nodes.get_mut(id) {
                node.collapse_state = state;
            }
        }
        Ok(updated)
    }

    pub fn collapse_all_folders(&mut self) -> usize {
        let mut changed = 0usize;
        for node in self.nodes.values_mut() {
            if node.kind.is_folder_container()
                && node.collapse_state != FolderCollapseState::Collapsed
            {
                node.collapse_state = FolderCollapseState::Collapsed;
                changed += 1;
            }
        }
        changed
    }

    pub fn expand_all_folders(&mut self) -> usize {
        let mut changed = 0usize;
        for node in self.nodes.values_mut() {
            if node.kind.is_folder_container()
                && node.collapse_state != FolderCollapseState::Expanded
            {
                node.collapse_state = FolderCollapseState::Expanded;
                changed += 1;
            }
        }
        changed
    }

    pub fn collapse_folders_beyond_depth(
        &mut self,
        max_expanded_depth: usize,
    ) -> Result<usize, FolderVcaEditSpecError> {
        let folder_ids: Vec<TrackNodeId> = self
            .nodes
            .iter()
            .filter_map(|(id, node)| {
                if node.kind.is_folder_container() {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        let mut target_states = BTreeMap::new();
        for fid in folder_ids {
            let depth = self.node_depth(fid)?;
            let desired = if depth >= max_expanded_depth {
                FolderCollapseState::Collapsed
            } else {
                FolderCollapseState::Expanded
            };
            target_states.insert(fid, desired);
        }
        let mut changed = 0usize;
        for (fid, desired) in target_states {
            if let Some(node) = self.nodes.get_mut(&fid)
                && node.collapse_state != desired
            {
                node.collapse_state = desired;
                changed += 1;
            }
        }
        Ok(changed)
    }

    pub fn capture_collapse_snapshot(&self) -> CollapseLayoutSnapshot {
        let mut folder_states = BTreeMap::new();
        for (&id, node) in &self.nodes {
            if node.kind.is_folder_container() {
                folder_states.insert(id, node.collapse_state);
            }
        }
        let mut edit_group_suspended = BTreeMap::new();
        for (&gid, group) in &self.edit_groups {
            edit_group_suspended.insert(gid, group.capabilities.suspended);
        }
        CollapseLayoutSnapshot {
            folder_states,
            edit_group_suspended,
        }
    }

    pub fn apply_collapse_snapshot(
        &mut self,
        snapshot: &CollapseLayoutSnapshot,
    ) -> SnapshotRestoreSummary {
        let mut restored_count = 0usize;
        let mut skipped_missing_count = 0usize;
        for (&fid, &state) in &snapshot.folder_states {
            if let Some(node) = self.nodes.get_mut(&fid)
                && node.kind.is_folder_container()
            {
                node.collapse_state = state;
                restored_count += 1;
            } else {
                skipped_missing_count += 1;
            }
        }
        for (&gid, &suspended) in &snapshot.edit_group_suspended {
            if let Some(group) = self.edit_groups.get_mut(&gid) {
                group.capabilities.suspended = suspended;
                restored_count += 1;
            } else {
                skipped_missing_count += 1;
            }
        }
        SnapshotRestoreSummary {
            restored_count,
            skipped_missing_count,
        }
    }

    pub fn expand_ancestors_for_node(
        &mut self,
        node_id: TrackNodeId,
    ) -> Result<Vec<TrackNodeId>, FolderVcaEditSpecError> {
        let ancestors = self.ancestor_chain(node_id)?;
        let mut expanded = Vec::new();
        for anc_id in ancestors {
            if let Some(node) = self.nodes.get_mut(&anc_id)
                && node.collapse_state != FolderCollapseState::Expanded
            {
                node.collapse_state = FolderCollapseState::Expanded;
                expanded.push(anc_id);
            }
        }
        Ok(expanded)
    }

    pub fn node_depth(&self, node_id: TrackNodeId) -> Result<usize, FolderVcaEditSpecError> {
        let ancestors = self.ancestor_chain(node_id)?;
        Ok(ancestors.len())
    }

    pub fn ancestor_chain(
        &self,
        node_id: TrackNodeId,
    ) -> Result<Vec<TrackNodeId>, FolderVcaEditSpecError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(FolderVcaEditSpecError::NodeNotFound(node_id));
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(node_id);
        let mut current = self.nodes.get(&node_id).and_then(|n| n.parent);
        while let Some(pid) = current {
            if !visited.insert(pid) {
                return Err(FolderVcaEditSpecError::CycleDetected {
                    child: node_id,
                    ancestor: pid,
                });
            }
            let parent_node = self
                .nodes
                .get(&pid)
                .ok_or(FolderVcaEditSpecError::NodeNotFound(pid))?;
            chain.push(pid);
            current = parent_node.parent;
        }
        Ok(chain)
    }

    pub fn subtree_nodes(
        &self,
        root_id: TrackNodeId,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        if !self.nodes.contains_key(&root_id) {
            return Err(FolderVcaEditSpecError::NodeNotFound(root_id));
        }
        let mut result = BTreeSet::new();
        let mut stack = vec![root_id];
        while let Some(cur) = stack.pop() {
            if !result.insert(cur) {
                return Err(FolderVcaEditSpecError::CycleDetected {
                    child: cur,
                    ancestor: root_id,
                });
            }
            if let Some(node) = self.nodes.get(&cur) {
                for child_id in &node.children {
                    stack.push(*child_id);
                }
            }
        }
        Ok(result)
    }

    pub fn descendant_leaf_tracks(
        &self,
        node_id: TrackNodeId,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        let subtree = self.subtree_nodes(node_id)?;
        let mut leaves = BTreeSet::new();
        for id in subtree {
            if let Some(node) = self.nodes.get(&id)
                && node.kind.is_leaf_track()
            {
                leaves.insert(id);
            }
        }
        Ok(leaves)
    }

    pub fn subtree_height(&self, root_id: TrackNodeId) -> Result<usize, FolderVcaEditSpecError> {
        let mut visited = BTreeSet::new();
        self.subtree_height_inner(root_id, &mut visited)
    }

    fn subtree_height_inner(
        &self,
        node_id: TrackNodeId,
        visited: &mut BTreeSet<TrackNodeId>,
    ) -> Result<usize, FolderVcaEditSpecError> {
        if !visited.insert(node_id) {
            return Err(FolderVcaEditSpecError::CycleDetected {
                child: node_id,
                ancestor: node_id,
            });
        }
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        let mut max_child_height = 0usize;
        for child_id in &node.children {
            let child_h = self.subtree_height_inner(*child_id, visited)? + 1;
            if child_h > max_child_height {
                max_child_height = child_h;
            }
        }
        visited.remove(&node_id);
        Ok(max_child_height)
    }

    pub fn max_observed_depth(&self) -> usize {
        let mut deepest = 0usize;
        for id in self.nodes.keys() {
            if let Ok(depth) = self.node_depth(*id)
                && depth > deepest
            {
                deepest = depth;
            }
        }
        deepest
    }

    pub fn is_node_visible(&self, node_id: TrackNodeId) -> Result<bool, FolderVcaEditSpecError> {
        let ancestors = self.ancestor_chain(node_id)?;
        for anc_id in ancestors {
            if let Some(anc) = self.nodes.get(&anc_id)
                && anc.collapse_state.hides_descendants()
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn visible_track_rows(&self) -> Result<Vec<VisibleTrackRow>, FolderVcaEditSpecError> {
        let mut rows = Vec::new();
        for root_id in &self.root_order {
            self.collect_visible_rows_dfs(*root_id, 0, &mut rows)?;
        }
        Ok(rows)
    }

    fn collect_visible_rows_dfs(
        &self,
        node_id: TrackNodeId,
        depth: usize,
        rows: &mut Vec<VisibleTrackRow>,
    ) -> Result<(), FolderVcaEditSpecError> {
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        let hides = node.collapse_state.hides_descendants();
        let hidden_descendant_count = if hides {
            let sub = self.subtree_nodes(node_id)?;
            sub.len().saturating_sub(1)
        } else {
            0
        };
        let shows_overview_lane =
            node.kind.is_folder_container() && node.collapse_state.shows_overview_lane();
        rows.push(VisibleTrackRow {
            node_id,
            kind: node.kind,
            nesting_depth: depth,
            collapse_state: node.collapse_state,
            hidden_descendant_count,
            shows_overview_lane,
        });
        if !hides {
            for child_id in &node.children {
                self.collect_visible_rows_dfs(*child_id, depth + 1, rows)?;
            }
        }
        Ok(())
    }

    pub fn add_clip(&mut self, clip: TimelineClip) -> Result<(), FolderVcaEditSpecError> {
        if clip.name.trim().is_empty() {
            return Err(FolderVcaEditSpecError::EmptyNameForbidden);
        }
        if self.clips.contains_key(&clip.id) {
            return Err(FolderVcaEditSpecError::DuplicateClip(clip.id));
        }
        if clip.span.length < self.config.min_clip_length_ticks
            || clip.span.start.checked_add(clip.span.length).is_none()
        {
            return Err(FolderVcaEditSpecError::InvalidClipSpan {
                start: clip.span.start,
                length: clip.span.length,
            });
        }
        let track = self
            .nodes
            .get(&clip.track_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(clip.track_id))?;
        if !track.kind.is_leaf_track() {
            return Err(FolderVcaEditSpecError::ClipTrackNotLeaf(clip.track_id));
        }
        if clip.id.0 >= self.next_generated_clip_id {
            self.next_generated_clip_id = clip.id.0.saturating_add(1);
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_edit_group(&mut self, group: EditGroupSpec) -> Result<(), FolderVcaEditSpecError> {
        if group.name.trim().is_empty() {
            return Err(FolderVcaEditSpecError::EmptyNameForbidden);
        }
        if self.edit_groups.contains_key(&group.id) {
            return Err(FolderVcaEditSpecError::DuplicateEditGroup(group.id));
        }
        for member in &group.members {
            if !self.nodes.contains_key(member) {
                return Err(FolderVcaEditSpecError::NodeNotFound(*member));
            }
        }
        self.edit_groups.insert(group.id, group);
        Ok(())
    }

    pub fn set_edit_group_suspended(
        &mut self,
        group_id: EditGroupId,
        suspended: bool,
    ) -> Result<(), FolderVcaEditSpecError> {
        let group = self
            .edit_groups
            .get_mut(&group_id)
            .ok_or(FolderVcaEditSpecError::EditGroupNotFound(group_id))?;
        group.capabilities.suspended = suspended;
        Ok(())
    }

    pub fn add_vca_group(&mut self, group: VcaGroupSpec) -> Result<(), FolderVcaEditSpecError> {
        if group.name.trim().is_empty() {
            return Err(FolderVcaEditSpecError::EmptyNameForbidden);
        }
        if self.vca_groups.contains_key(&group.id) {
            return Err(FolderVcaEditSpecError::DuplicateVcaGroup(group.id));
        }
        if group.gain_offset_centidb < MIN_GAIN_CENTIDB
            || group.gain_offset_centidb > MAX_GAIN_CENTIDB
        {
            return Err(FolderVcaEditSpecError::VcaGainOutOfRange {
                vca_group: group.id,
                gain_centidb: group.gain_offset_centidb,
            });
        }
        let master = self
            .nodes
            .get(&group.master_node)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(group.master_node))?;
        if !master.kind.is_vca_controller_capable() {
            return Err(FolderVcaEditSpecError::VcaMasterInvalidKind(
                group.master_node,
            ));
        }
        for member in &group.members {
            if !self.nodes.contains_key(member) {
                return Err(FolderVcaEditSpecError::NodeNotFound(*member));
            }
            if *member == group.master_node {
                return Err(FolderVcaEditSpecError::VcaCycleDetected {
                    vca_group: group.id,
                    master: group.master_node,
                    member: *member,
                });
            }
        }
        self.vca_groups.insert(group.id, group.clone());
        if let Err(err) = self.validate_combined_control_acyclic(group.id, group.master_node) {
            self.vca_groups.remove(&group.id);
            return Err(err);
        }
        Ok(())
    }

    pub fn set_vca_gain_offset(
        &mut self,
        vca_id: VcaGroupId,
        gain_centidb: i32,
    ) -> Result<(), FolderVcaEditSpecError> {
        if !(MIN_GAIN_CENTIDB..=MAX_GAIN_CENTIDB).contains(&gain_centidb) {
            return Err(FolderVcaEditSpecError::VcaGainOutOfRange {
                vca_group: vca_id,
                gain_centidb,
            });
        }
        let group = self
            .vca_groups
            .get_mut(&vca_id)
            .ok_or(FolderVcaEditSpecError::VcaGroupNotFound(vca_id))?;
        group.gain_offset_centidb = gain_centidb;
        Ok(())
    }

    pub fn add_vca_member(
        &mut self,
        vca_id: VcaGroupId,
        member: TrackNodeId,
    ) -> Result<(), FolderVcaEditSpecError> {
        if !self.nodes.contains_key(&member) {
            return Err(FolderVcaEditSpecError::NodeNotFound(member));
        }
        let master_node = self
            .vca_groups
            .get(&vca_id)
            .ok_or(FolderVcaEditSpecError::VcaGroupNotFound(vca_id))?
            .master_node;
        if member == master_node {
            return Err(FolderVcaEditSpecError::VcaCycleDetected {
                vca_group: vca_id,
                master: master_node,
                member,
            });
        }
        let inserted = if let Some(group) = self.vca_groups.get_mut(&vca_id) {
            group.members.insert(member)
        } else {
            return Err(FolderVcaEditSpecError::VcaGroupNotFound(vca_id));
        };
        if inserted && let Err(err) = self.validate_combined_control_acyclic(vca_id, master_node) {
            if let Some(group) = self.vca_groups.get_mut(&vca_id) {
                group.members.remove(&member);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn plan_vca_coalesce(
        &self,
        vca_id: VcaGroupId,
    ) -> Result<VcaCoalescePlan, FolderVcaEditSpecError> {
        let vca = self
            .vca_groups
            .get(&vca_id)
            .ok_or(FolderVcaEditSpecError::VcaGroupNotFound(vca_id))?;
        if !vca.active {
            return Err(FolderVcaEditSpecError::VcaGroupInactiveForCoalesce(vca_id));
        }
        let mut target_leaves = BTreeSet::new();
        for &member_id in &vca.members {
            let sub_leaves = self.descendant_leaf_tracks(member_id)?;
            target_leaves.extend(sub_leaves);
        }
        let offset = vca.gain_offset_centidb;
        let mut entries = Vec::new();
        let mut clamped_node_count = 0usize;
        for leaf_id in target_leaves {
            if let Some(node) = self.nodes.get(&leaf_id) {
                let raw = (node.base_gain_centidb as i64) + (offset as i64);
                let clamped_val =
                    raw.clamp(MIN_GAIN_CENTIDB as i64, MAX_GAIN_CENTIDB as i64) as i32;
                let clamped = (clamped_val as i64) != raw;
                if clamped {
                    clamped_node_count += 1;
                }
                entries.push(VcaCoalesceEntry {
                    node_id: leaf_id,
                    previous_gain_centidb: node.base_gain_centidb,
                    next_gain_centidb: clamped_val,
                    clamped,
                });
            }
        }
        Ok(VcaCoalescePlan {
            vca_group_id: vca_id,
            applied_offset_centidb: offset,
            entries,
            clamped_node_count,
        })
    }

    pub fn apply_vca_coalesce(
        &mut self,
        vca_id: VcaGroupId,
        deactivate_after: bool,
    ) -> Result<VcaCoalescePlan, FolderVcaEditSpecError> {
        let plan = self.plan_vca_coalesce(vca_id)?;
        for entry in &plan.entries {
            if let Some(node) = self.nodes.get_mut(&entry.node_id) {
                node.base_gain_centidb = entry.next_gain_centidb;
            }
        }
        if let Some(vca) = self.vca_groups.get_mut(&vca_id) {
            vca.gain_offset_centidb = 0;
            if deactivate_after {
                vca.active = false;
            }
        }
        Ok(plan)
    }

    fn build_combined_control_edges(&self) -> BTreeMap<TrackNodeId, BTreeSet<TrackNodeId>> {
        let mut adj: BTreeMap<TrackNodeId, BTreeSet<TrackNodeId>> = BTreeMap::new();
        for (id, node) in &self.nodes {
            let entry = adj.entry(*id).or_default();
            for child in &node.children {
                entry.insert(*child);
            }
        }
        for vca in self.vca_groups.values() {
            let entry = adj.entry(vca.master_node).or_default();
            for member in &vca.members {
                entry.insert(*member);
            }
        }
        adj
    }

    fn validate_combined_control_acyclic(
        &self,
        context_vca: VcaGroupId,
        context_master: TrackNodeId,
    ) -> Result<(), FolderVcaEditSpecError> {
        let adj = self.build_combined_control_edges();
        let mut state: BTreeMap<TrackNodeId, u8> = BTreeMap::new();
        for node_id in self.nodes.keys() {
            let visit_mark = state.get(node_id).copied().map_or(0, |v| v);
            if visit_mark == 0 {
                self.dfs_check_combined_cycle(
                    *node_id,
                    &adj,
                    &mut state,
                    context_vca,
                    context_master,
                )?;
            }
        }
        Ok(())
    }

    fn dfs_check_combined_cycle(
        &self,
        current: TrackNodeId,
        adj: &BTreeMap<TrackNodeId, BTreeSet<TrackNodeId>>,
        state: &mut BTreeMap<TrackNodeId, u8>,
        context_vca: VcaGroupId,
        context_master: TrackNodeId,
    ) -> Result<(), FolderVcaEditSpecError> {
        state.insert(current, 1);
        if let Some(neighbors) = adj.get(&current) {
            for next in neighbors {
                let next_mark = state.get(next).copied().map_or(0, |v| v);
                match next_mark {
                    1 => {
                        return Err(FolderVcaEditSpecError::VcaCycleDetected {
                            vca_group: context_vca,
                            master: context_master,
                            member: *next,
                        });
                    }
                    0 => {
                        self.dfs_check_combined_cycle(
                            *next,
                            adj,
                            state,
                            context_vca,
                            context_master,
                        )?;
                    }
                    _ => {}
                }
            }
        }
        state.insert(current, 2);
        Ok(())
    }

    fn check_vca_folder_cycle_after_reparent(
        &self,
        node_id: TrackNodeId,
        target_parent: TrackNodeId,
    ) -> Result<(), FolderVcaEditSpecError> {
        let mut adj = self.build_combined_control_edges();
        if let Some(old_parent) = self.nodes.get(&node_id).and_then(|n| n.parent)
            && let Some(edges) = adj.get_mut(&old_parent)
        {
            edges.remove(&node_id);
        }
        adj.entry(target_parent).or_default().insert(node_id);
        let mut state: BTreeMap<TrackNodeId, u8> = BTreeMap::new();
        for id in self.nodes.keys() {
            let visit_mark = state.get(id).copied().map_or(0, |v| v);
            if visit_mark == 0
                && self
                    .dfs_check_combined_cycle(*id, &adj, &mut state, VcaGroupId(0), target_parent)
                    .is_err()
            {
                return Err(FolderVcaEditSpecError::CycleDetected {
                    child: node_id,
                    ancestor: target_parent,
                });
            }
        }
        Ok(())
    }

    pub fn project_folder_overview(
        &self,
        folder_id: TrackNodeId,
    ) -> Result<OverviewLaneProjection, FolderVcaEditSpecError> {
        let folder = self
            .nodes
            .get(&folder_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(folder_id))?;
        if !folder.kind.is_folder_container() {
            return Err(FolderVcaEditSpecError::ParentNotFolder(folder_id));
        }
        let leaves = self.descendant_leaf_tracks(folder_id)?;
        let mut folder_clips: Vec<&TimelineClip> = self
            .clips
            .values()
            .filter(|clip| leaves.contains(&clip.track_id))
            .collect();
        folder_clips.sort_by(|a, b| {
            a.span
                .start
                .cmp(&b.span.start)
                .then_with(|| a.span.end().cmp(&b.span.end()))
                .then_with(|| a.track_id.cmp(&b.track_id))
                .then_with(|| a.id.cmp(&b.id))
        });
        let merge_gap = self.config.overview_merge_gap_ticks;
        let mut blocks: Vec<OverviewClipBlock> = Vec::new();
        for clip in &folder_clips {
            let can_merge = if let Some(last) = blocks.last() {
                clip.span.start <= last.span.end().saturating_add(merge_gap)
            } else {
                false
            };
            if can_merge {
                if let Some(last) = blocks.last_mut() {
                    let merged_end = last.span.end().max(clip.span.end());
                    last.span.length = merged_end.saturating_sub(last.span.start);
                    last.covered_clip_ids.insert(clip.id);
                    last.covered_track_ids.insert(clip.track_id);
                    last.clip_count += 1;
                    last.has_locked_clips |= clip.locked;
                    last.has_muted_clips |= clip.muted;
                }
            } else {
                let mut clip_ids = BTreeSet::new();
                clip_ids.insert(clip.id);
                let mut track_ids = BTreeSet::new();
                track_ids.insert(clip.track_id);
                blocks.push(OverviewClipBlock {
                    span: clip.span,
                    covered_clip_ids: clip_ids,
                    covered_track_ids: track_ids,
                    clip_count: 1,
                    has_locked_clips: clip.locked,
                    has_muted_clips: clip.muted,
                });
            }
        }
        Ok(OverviewLaneProjection {
            folder_id,
            collapse_state: folder.collapse_state,
            descendant_leaf_count: leaves.len(),
            total_clip_count: folder_clips.len(),
            blocks,
        })
    }

    pub fn hit_test_folder_overview_tick(
        &self,
        folder_id: TrackNodeId,
        tick: u64,
    ) -> Result<Option<OverviewHitResult>, FolderVcaEditSpecError> {
        let projection = self.project_folder_overview(folder_id)?;
        for (idx, block) in projection.blocks.into_iter().enumerate() {
            if block.span.contains_tick_inclusive_start(tick) {
                return Ok(Some(OverviewHitResult {
                    folder_id,
                    query_tick: tick,
                    block_index: idx,
                    block,
                }));
            }
        }
        Ok(None)
    }

    pub fn audit_edit_group_phase_alignment(
        &self,
        group_id: EditGroupId,
        tolerance_ticks: u64,
    ) -> Result<PhaseLockAuditResult, FolderVcaEditSpecError> {
        let group = self
            .edit_groups
            .get(&group_id)
            .ok_or(FolderVcaEditSpecError::EditGroupNotFound(group_id))?;
        let mut member_leaves = BTreeSet::new();
        for &member_id in &group.members {
            let sub = self.descendant_leaf_tracks(member_id)?;
            member_leaves.extend(sub);
        }
        let mut track_spans: BTreeMap<TrackNodeId, Vec<(ClipId, TickSpan)>> = BTreeMap::new();
        for &leaf in &member_leaves {
            let mut list: Vec<(ClipId, TickSpan)> = self
                .clips
                .values()
                .filter(|c| c.track_id == leaf)
                .map(|c| (c.id, c.span))
                .collect();
            list.sort_by(|a, b| a.1.start.cmp(&b.1.start).then_with(|| a.0.cmp(&b.0)));
            track_spans.insert(leaf, list);
        }
        let mut aligned_clip_count = 0usize;
        let mut misaligned_clip_ids = BTreeSet::new();
        let reference_spans: Vec<TickSpan> = match track_spans.values().next() {
            Some(first_list) => first_list.iter().map(|(_, s)| *s).collect(),
            None => Vec::new(),
        };
        for list in track_spans.values() {
            for (idx, (clip_id, span)) in list.iter().enumerate() {
                let matched = match reference_spans.get(idx) {
                    Some(ref_span) => {
                        let start_diff = span.start.abs_diff(ref_span.start);
                        let end_diff = span.end().abs_diff(ref_span.end());
                        start_diff <= tolerance_ticks && end_diff <= tolerance_ticks
                    }
                    None => false,
                };
                if matched {
                    aligned_clip_count += 1;
                } else {
                    misaligned_clip_ids.insert(*clip_id);
                }
            }
        }
        let is_phase_locked = misaligned_clip_ids.is_empty();
        let diagnostic_zh = if is_phase_locked {
            format!(
                "{} 相位锁定审计通过：{} 条叶轨共 {} 个片段边界在 {} 刻容差内完全对齐",
                group_id,
                member_leaves.len(),
                aligned_clip_count,
                tolerance_ticks
            )
        } else {
            format!(
                "{} 相位锁定审计发现偏移：{} 个片段超出 {} 刻边界容差",
                group_id,
                misaligned_clip_ids.len(),
                tolerance_ticks
            )
        };
        Ok(PhaseLockAuditResult {
            edit_group_id: group_id,
            member_leaf_tracks: member_leaves,
            tolerance_ticks,
            is_phase_locked,
            aligned_clip_count,
            misaligned_clip_ids,
            diagnostic_zh,
        })
    }

    fn collect_edit_group_linked_peers<F>(
        &self,
        anchor: TrackNodeId,
        capability_check: F,
    ) -> BTreeSet<TrackNodeId>
    where
        F: Fn(&EditGroupCapabilities) -> bool,
    {
        let mut peers = BTreeSet::new();
        for group in self.edit_groups.values() {
            if group.capabilities.suspended || !capability_check(&group.capabilities) {
                continue;
            }
            if group.members.contains(&anchor) {
                for member in &group.members {
                    if *member != anchor {
                        peers.insert(*member);
                    }
                }
            }
        }
        peers
    }

    fn resolve_linked_edit_targets(
        &self,
        anchor_folder: TrackNodeId,
        action: EditActionKind,
    ) -> Result<(BTreeSet<TrackNodeId>, BTreeSet<EditGroupId>, bool), FolderVcaEditSpecError> {
        let folder = self
            .nodes
            .get(&anchor_folder)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(anchor_folder))?;
        if !folder.kind.is_folder_container() {
            return Err(FolderVcaEditSpecError::ParentNotFolder(anchor_folder));
        }
        if self.config.require_collapsed_for_overview_edit
            && folder.collapse_state != FolderCollapseState::Collapsed
        {
            return Err(FolderVcaEditSpecError::FolderNotCollapsedForOverviewEdit(
                anchor_folder,
            ));
        }
        let anchor_subtree = self.subtree_nodes(anchor_folder)?;
        let mut seed_nodes = anchor_subtree.clone();
        let mut triggered_groups = BTreeSet::new();
        let mut strict_lock = self.config.strict_lock_on_folder_edit;
        let mut expanded = true;
        while expanded {
            expanded = false;
            for (gid, group) in &self.edit_groups {
                if group.capabilities.suspended {
                    continue;
                }
                let action_enabled = match action {
                    EditActionKind::Split => group.capabilities.link_cut_split,
                    EditActionKind::Move => group.capabilities.link_move_nudge,
                    EditActionKind::CutDelete => group.capabilities.link_delete_ripple,
                    EditActionKind::Trim => group.capabilities.link_trim_edges,
                };
                if !action_enabled {
                    continue;
                }
                let intersects = group.members.iter().any(|m| seed_nodes.contains(m));
                if intersects {
                    triggered_groups.insert(*gid);
                    if group.strict_lock_enforcement {
                        strict_lock = true;
                    }
                    for member in &group.members {
                        let member_sub = self.subtree_nodes(*member)?;
                        for sub_id in member_sub {
                            if group.scope == EditGroupMemberScope::TrackVisibilityAware
                                && !anchor_subtree.contains(&sub_id)
                                && !self.is_node_visible(sub_id)?
                            {
                                continue;
                            }
                            if seed_nodes.insert(sub_id) {
                                expanded = true;
                            }
                        }
                    }
                }
            }
        }
        let mut leaves = BTreeSet::new();
        for id in seed_nodes {
            if let Some(node) = self.nodes.get(&id)
                && node.kind.is_leaf_track()
            {
                leaves.insert(id);
            }
        }
        Ok((leaves, triggered_groups, strict_lock))
    }

    fn is_node_effectively_locked(
        &self,
        node_id: TrackNodeId,
    ) -> Result<bool, FolderVcaEditSpecError> {
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        if node.locked {
            return Ok(true);
        }
        for anc in self.ancestor_chain(node_id)? {
            if let Some(anc_node) = self.nodes.get(&anc)
                && anc_node.locked
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn split_collapsed_folder_at_tick(
        &mut self,
        folder_id: TrackNodeId,
        split_tick: u64,
    ) -> Result<LinkedEditResult, FolderVcaEditSpecError> {
        let (target_leaves, triggered_groups, strict_lock) =
            self.resolve_linked_edit_targets(folder_id, EditActionKind::Split)?;
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut skipped_locked_clips = BTreeSet::new();
        let mut candidate_clips = Vec::new();
        for track_id in &target_leaves {
            if self.is_node_effectively_locked(*track_id)? {
                if strict_lock {
                    return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                }
                skipped_locked_tracks.insert(*track_id);
                continue;
            }
            for clip in self.clips.values() {
                if clip.track_id != *track_id {
                    continue;
                }
                if !clip.span.contains_tick_strictly(split_tick) {
                    continue;
                }
                let left_len = split_tick - clip.span.start;
                let right_len = clip.span.end() - split_tick;
                if left_len < self.config.min_clip_length_ticks
                    || right_len < self.config.min_clip_length_ticks
                {
                    return Err(FolderVcaEditSpecError::SplitPointOutOfRange {
                        clip: clip.id,
                        split_tick,
                        start: clip.span.start,
                        end: clip.span.end(),
                    });
                }
                if clip.locked {
                    if strict_lock {
                        return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                    }
                    skipped_locked_clips.insert(clip.id);
                    continue;
                }
                candidate_clips.push(clip.id);
            }
        }
        candidate_clips.sort();
        let mut modified_clips = BTreeSet::new();
        let mut created_clips = Vec::new();
        let mut split_pairs = Vec::new();
        for clip_id in candidate_clips {
            let new_id = ClipId(self.next_generated_clip_id);
            self.next_generated_clip_id = self.next_generated_clip_id.saturating_add(1);
            let right_clip = if let Some(left) = self.clips.get_mut(&clip_id) {
                let left_len = split_tick - left.span.start;
                let right_len = left.span.end() - split_tick;
                let right_fade_out = left.fade_out_ticks.min(right_len);
                let left_fade_in = left.fade_in_ticks.min(left_len);
                let right = TimelineClip {
                    id: new_id,
                    track_id: left.track_id,
                    span: TickSpan {
                        start: split_tick,
                        length: right_len,
                    },
                    source_offset: left.source_offset.saturating_add(left_len),
                    name: format!("{}_右段", left.name),
                    muted: left.muted,
                    locked: left.locked,
                    fade_in_ticks: 0,
                    fade_out_ticks: right_fade_out,
                };
                left.span.length = left_len;
                left.fade_in_ticks = left_fade_in;
                left.fade_out_ticks = 0;
                Some(right)
            } else {
                None
            };
            if let Some(right) = right_clip {
                let track_id = right.track_id;
                self.clips.insert(new_id, right);
                modified_clips.insert(clip_id);
                created_clips.push(new_id);
                split_pairs.push(SplitClipPair {
                    original_clip: clip_id,
                    right_clip: new_id,
                    track_id,
                    split_tick,
                });
            }
        }
        Ok(LinkedEditResult {
            anchor_folder: folder_id,
            triggered_edit_groups: triggered_groups,
            target_leaf_tracks: target_leaves,
            modified_clips,
            created_clips,
            deleted_clips: BTreeSet::new(),
            split_pairs,
            skipped_locked_tracks,
            skipped_locked_clips,
        })
    }

    pub fn move_collapsed_folder_overview_range(
        &mut self,
        folder_id: TrackNodeId,
        range_start: u64,
        range_end: u64,
        delta_ticks: i64,
    ) -> Result<LinkedEditResult, FolderVcaEditSpecError> {
        if range_end <= range_start {
            return Err(FolderVcaEditSpecError::OverviewRangeInvalid {
                start: range_start,
                end: range_end,
            });
        }
        let window = TickSpan::new(range_start, range_end - range_start)?;
        let (target_leaves, triggered_groups, strict_lock) =
            self.resolve_linked_edit_targets(folder_id, EditActionKind::Move)?;
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut skipped_locked_clips = BTreeSet::new();
        let mut planned_moves: Vec<(ClipId, TickSpan)> = Vec::new();
        for track_id in &target_leaves {
            if self.is_node_effectively_locked(*track_id)? {
                if strict_lock {
                    return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                }
                skipped_locked_tracks.insert(*track_id);
                continue;
            }
            for clip in self.clips.values() {
                if clip.track_id != *track_id {
                    continue;
                }
                if !clip.span.overlaps(window) {
                    continue;
                }
                if clip.locked {
                    if strict_lock {
                        return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                    }
                    skipped_locked_clips.insert(clip.id);
                    continue;
                }
                let shifted = clip.span.shifted(delta_ticks, clip.id)?;
                planned_moves.push((clip.id, shifted));
            }
        }
        let mut modified_clips = BTreeSet::new();
        for (clip_id, next_span) in planned_moves {
            if let Some(clip) = self.clips.get_mut(&clip_id) {
                clip.span = next_span;
                modified_clips.insert(clip_id);
            }
        }
        Ok(LinkedEditResult {
            anchor_folder: folder_id,
            triggered_edit_groups: triggered_groups,
            target_leaf_tracks: target_leaves,
            modified_clips,
            created_clips: Vec::new(),
            deleted_clips: BTreeSet::new(),
            split_pairs: Vec::new(),
            skipped_locked_tracks,
            skipped_locked_clips,
        })
    }

    pub fn cut_collapsed_folder_overview_range(
        &mut self,
        folder_id: TrackNodeId,
        cut_start: u64,
        cut_end: u64,
        ripple: bool,
    ) -> Result<LinkedEditResult, FolderVcaEditSpecError> {
        if cut_end <= cut_start {
            return Err(FolderVcaEditSpecError::OverviewRangeInvalid {
                start: cut_start,
                end: cut_end,
            });
        }
        let cut_window = TickSpan::new(cut_start, cut_end - cut_start)?;
        let cut_len = cut_window.length;
        let (target_leaves, triggered_groups, strict_lock) =
            self.resolve_linked_edit_targets(folder_id, EditActionKind::CutDelete)?;
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut skipped_locked_clips = BTreeSet::new();
        let mut active_tracks = BTreeSet::new();
        for track_id in &target_leaves {
            if self.is_node_effectively_locked(*track_id)? {
                if strict_lock {
                    return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                }
                skipped_locked_tracks.insert(*track_id);
                continue;
            }
            active_tracks.insert(*track_id);
        }
        let mut clip_ids: Vec<ClipId> = self
            .clips
            .values()
            .filter(|c| active_tracks.contains(&c.track_id))
            .map(|c| c.id)
            .collect();
        clip_ids.sort();
        for clip_id in &clip_ids {
            if let Some(clip) = self.clips.get(clip_id)
                && (clip.span.overlaps(cut_window) || (ripple && clip.span.start >= cut_end))
                && clip.locked
                && strict_lock
            {
                return Err(FolderVcaEditSpecError::NodeLockedForEditing(clip.track_id));
            }
        }
        let mut modified_clips = BTreeSet::new();
        let mut created_clips = Vec::new();
        let mut deleted_clips = BTreeSet::new();
        let mut split_pairs = Vec::new();
        for clip_id in clip_ids {
            let clip_snapshot = match self.clips.get(&clip_id) {
                Some(c) => c.clone(),
                None => continue,
            };
            let overlaps = clip_snapshot.span.overlaps(cut_window);
            let after_cut = clip_snapshot.span.start >= cut_end;
            if !overlaps && !(ripple && after_cut) {
                continue;
            }
            if clip_snapshot.locked {
                skipped_locked_clips.insert(clip_id);
                continue;
            }
            if !overlaps {
                if ripple && after_cut {
                    if let Some(clip) = self.clips.get_mut(&clip_id) {
                        clip.span.start = clip.span.start.saturating_sub(cut_len);
                        modified_clips.insert(clip_id);
                    }
                }
                continue;
            }
            let c_start = clip_snapshot.span.start;
            let c_end = clip_snapshot.span.end();
            if c_start >= cut_start && c_end <= cut_end {
                self.clips.remove(&clip_id);
                deleted_clips.insert(clip_id);
            } else if c_start < cut_start && c_end > cut_end {
                let left_len = cut_start - c_start;
                let right_len = c_end - cut_end;
                let right_start = if ripple { cut_start } else { cut_end };
                let right_id = ClipId(self.next_generated_clip_id);
                self.next_generated_clip_id = self.next_generated_clip_id.saturating_add(1);
                if let Some(left) = self.clips.get_mut(&clip_id) {
                    left.span.length = left_len;
                    left.fade_in_ticks = left.fade_in_ticks.min(left_len);
                    left.fade_out_ticks = 0;
                }
                let right_clip = TimelineClip {
                    id: right_id,
                    track_id: clip_snapshot.track_id,
                    span: TickSpan {
                        start: right_start,
                        length: right_len,
                    },
                    source_offset: clip_snapshot
                        .source_offset
                        .saturating_add(cut_end - c_start),
                    name: format!("{}_续段", clip_snapshot.name),
                    muted: clip_snapshot.muted,
                    locked: false,
                    fade_in_ticks: 0,
                    fade_out_ticks: clip_snapshot.fade_out_ticks.min(right_len),
                };
                self.clips.insert(right_id, right_clip);
                modified_clips.insert(clip_id);
                created_clips.push(right_id);
                split_pairs.push(SplitClipPair {
                    original_clip: clip_id,
                    right_clip: right_id,
                    track_id: clip_snapshot.track_id,
                    split_tick: cut_start,
                });
            } else if c_start < cut_start {
                let new_len = cut_start - c_start;
                if let Some(clip) = self.clips.get_mut(&clip_id) {
                    clip.span.length = new_len;
                    clip.fade_in_ticks = clip.fade_in_ticks.min(new_len);
                    clip.fade_out_ticks = clip.fade_out_ticks.min(new_len);
                    modified_clips.insert(clip_id);
                }
            } else {
                let trim_delta = cut_end - c_start;
                let new_len = c_end - cut_end;
                let new_start = if ripple { cut_start } else { cut_end };
                if let Some(clip) = self.clips.get_mut(&clip_id) {
                    clip.span.start = new_start;
                    clip.span.length = new_len;
                    clip.source_offset = clip.source_offset.saturating_add(trim_delta);
                    clip.fade_in_ticks = clip.fade_in_ticks.min(new_len);
                    clip.fade_out_ticks = clip.fade_out_ticks.min(new_len);
                    modified_clips.insert(clip_id);
                }
            }
        }
        Ok(LinkedEditResult {
            anchor_folder: folder_id,
            triggered_edit_groups: triggered_groups,
            target_leaf_tracks: target_leaves,
            modified_clips,
            created_clips,
            deleted_clips,
            split_pairs,
            skipped_locked_tracks,
            skipped_locked_clips,
        })
    }

    pub fn trim_collapsed_folder_right_edge(
        &mut self,
        folder_id: TrackNodeId,
        target_end_tick: u64,
    ) -> Result<LinkedEditResult, FolderVcaEditSpecError> {
        let (target_leaves, triggered_groups, strict_lock) =
            self.resolve_linked_edit_targets(folder_id, EditActionKind::Trim)?;
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut skipped_locked_clips = BTreeSet::new();
        let mut planned_trims = Vec::new();
        for track_id in &target_leaves {
            if self.is_node_effectively_locked(*track_id)? {
                if strict_lock {
                    return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                }
                skipped_locked_tracks.insert(*track_id);
                continue;
            }
            for clip in self.clips.values() {
                if clip.track_id != *track_id {
                    continue;
                }
                if clip.span.start < target_end_tick && clip.span.end() > target_end_tick {
                    let next_len = target_end_tick - clip.span.start;
                    if next_len < self.config.min_clip_length_ticks {
                        return Err(FolderVcaEditSpecError::InvalidClipSpan {
                            start: clip.span.start,
                            length: next_len,
                        });
                    }
                    if clip.locked {
                        if strict_lock {
                            return Err(FolderVcaEditSpecError::NodeLockedForEditing(*track_id));
                        }
                        skipped_locked_clips.insert(clip.id);
                        continue;
                    }
                    planned_trims.push((clip.id, next_len));
                }
            }
        }
        let mut modified_clips = BTreeSet::new();
        for (clip_id, next_len) in planned_trims {
            if let Some(clip) = self.clips.get_mut(&clip_id) {
                clip.span.length = next_len;
                clip.fade_in_ticks = clip.fade_in_ticks.min(next_len);
                clip.fade_out_ticks = clip.fade_out_ticks.min(next_len);
                modified_clips.insert(clip_id);
            }
        }
        Ok(LinkedEditResult {
            anchor_folder: folder_id,
            triggered_edit_groups: triggered_groups,
            target_leaf_tracks: target_leaves,
            modified_clips,
            created_clips: Vec::new(),
            deleted_clips: BTreeSet::new(),
            split_pairs: Vec::new(),
            skipped_locked_tracks,
            skipped_locked_clips,
        })
    }

    pub fn set_explicit_mute(
        &mut self,
        node_id: TrackNodeId,
        muted: bool,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(FolderVcaEditSpecError::NodeNotFound(node_id));
        }
        let mut updated = BTreeSet::new();
        updated.insert(node_id);
        let peers = self.collect_edit_group_linked_peers(node_id, |caps| caps.link_mute_solo);
        updated.extend(peers);
        for id in &updated {
            if let Some(node) = self.nodes.get_mut(id) {
                node.explicit_mute = muted;
            }
        }
        Ok(updated)
    }

    pub fn set_explicit_solo(
        &mut self,
        node_id: TrackNodeId,
        soloed: bool,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(FolderVcaEditSpecError::NodeNotFound(node_id));
        }
        if soloed && self.config.solo_mode == SoloModePolicy::ExclusiveSolo {
            for node in self.nodes.values_mut() {
                node.explicit_solo = false;
            }
        }
        let mut updated = BTreeSet::new();
        updated.insert(node_id);
        if self.config.solo_mode != SoloModePolicy::ExclusiveSolo {
            let peers = self.collect_edit_group_linked_peers(node_id, |caps| caps.link_mute_solo);
            updated.extend(peers);
        }
        for id in &updated {
            if let Some(node) = self.nodes.get_mut(id) {
                node.explicit_solo = soloed;
            }
        }
        Ok(updated)
    }

    pub fn set_solo_safe(
        &mut self,
        node_id: TrackNodeId,
        solo_safe: bool,
    ) -> Result<(), FolderVcaEditSpecError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?;
        node.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_explicit_record_arm(
        &mut self,
        node_id: TrackNodeId,
        armed: bool,
        input_monitoring: bool,
    ) -> Result<BTreeSet<TrackNodeId>, FolderVcaEditSpecError> {
        let kind = self
            .nodes
            .get(&node_id)
            .ok_or(FolderVcaEditSpecError::NodeNotFound(node_id))?
            .kind;
        if !kind.is_record_eligible() && !kind.is_folder_container() {
            return Err(FolderVcaEditSpecError::RecordArmIneligibleNode(node_id));
        }
        if armed && self.config.record_arm_policy == RecordArmCascadePolicy::ExclusiveSingleArm {
            for node in self.nodes.values_mut() {
                node.explicit_record_arm = false;
                node.input_monitoring = false;
            }
        }
        let mut updated = BTreeSet::new();
        updated.insert(node_id);
        if self.config.record_arm_policy != RecordArmCascadePolicy::ExclusiveSingleArm {
            let peers = self.collect_edit_group_linked_peers(node_id, |caps| caps.link_record_arm);
            for peer_id in peers {
                if let Some(peer) = self.nodes.get(&peer_id)
                    && (peer.kind.is_record_eligible() || peer.kind.is_folder_container())
                {
                    updated.insert(peer_id);
                }
            }
        }
        for id in &updated {
            if let Some(node) = self.nodes.get_mut(id) {
                node.explicit_record_arm = armed;
                node.input_monitoring = armed && input_monitoring;
            }
        }
        Ok(updated)
    }

    pub fn clear_all_solos(&mut self) -> BTreeSet<TrackNodeId> {
        let mut cleared = BTreeSet::new();
        for (&id, node) in &mut self.nodes {
            if node.explicit_solo {
                node.explicit_solo = false;
                cleared.insert(id);
            }
        }
        cleared
    }

    pub fn clear_all_mutes(&mut self) -> BTreeSet<TrackNodeId> {
        let mut cleared = BTreeSet::new();
        for (&id, node) in &mut self.nodes {
            if node.explicit_mute {
                node.explicit_mute = false;
                cleared.insert(id);
            }
        }
        cleared
    }

    pub fn clear_all_record_arms(&mut self) -> BTreeSet<TrackNodeId> {
        let mut cleared = BTreeSet::new();
        for (&id, node) in &mut self.nodes {
            if node.explicit_record_arm || node.input_monitoring {
                node.explicit_record_arm = false;
                node.input_monitoring = false;
                cleared.insert(id);
            }
        }
        cleared
    }

    pub fn capture_mix_state_snapshot(&self) -> MixStateSnapshot {
        let mut node_flags = BTreeMap::new();
        for (&id, node) in &self.nodes {
            node_flags.insert(
                id,
                NodeMixFlagsSnapshot {
                    explicit_mute: node.explicit_mute,
                    explicit_solo: node.explicit_solo,
                    solo_safe: node.solo_safe,
                    explicit_record_arm: node.explicit_record_arm,
                    input_monitoring: node.input_monitoring,
                    base_gain_centidb: node.base_gain_centidb,
                },
            );
        }
        let mut vca_offsets = BTreeMap::new();
        for (&gid, vca) in &self.vca_groups {
            vca_offsets.insert(gid, (vca.gain_offset_centidb, vca.active));
        }
        MixStateSnapshot {
            node_flags,
            vca_offsets,
        }
    }

    pub fn restore_mix_state_snapshot(
        &mut self,
        snapshot: &MixStateSnapshot,
    ) -> SnapshotRestoreSummary {
        let mut restored_count = 0usize;
        let mut skipped_missing_count = 0usize;
        for (&id, flags) in &snapshot.node_flags {
            if let Some(node) = self.nodes.get_mut(&id) {
                node.explicit_mute = flags.explicit_mute;
                node.explicit_solo = flags.explicit_solo;
                node.solo_safe = flags.solo_safe;
                node.explicit_record_arm = flags.explicit_record_arm;
                node.input_monitoring = flags.input_monitoring;
                node.base_gain_centidb = flags.base_gain_centidb;
                restored_count += 1;
            } else {
                skipped_missing_count += 1;
            }
        }
        for (&gid, &(offset, active)) in &snapshot.vca_offsets {
            if let Some(vca) = self.vca_groups.get_mut(&gid) {
                vca.gain_offset_centidb = offset;
                vca.active = active;
                restored_count += 1;
            } else {
                skipped_missing_count += 1;
            }
        }
        SnapshotRestoreSummary {
            restored_count,
            skipped_missing_count,
        }
    }

    fn collect_controlling_vcas(&self, target: TrackNodeId) -> BTreeSet<VcaGroupId> {
        let mut controlling = BTreeSet::new();
        let mut frontier = vec![target];
        let mut visited_nodes = BTreeSet::new();
        visited_nodes.insert(target);
        if let Ok(ancestors) = self.ancestor_chain(target) {
            for anc in ancestors {
                if visited_nodes.insert(anc) {
                    frontier.push(anc);
                }
            }
        }
        while let Some(cur) = frontier.pop() {
            for (vca_id, vca) in &self.vca_groups {
                if !vca.active {
                    continue;
                }
                if vca.members.contains(&cur) {
                    controlling.insert(*vca_id);
                    if visited_nodes.insert(vca.master_node) {
                        frontier.push(vca.master_node);
                    }
                    if let Ok(master_ancs) = self.ancestor_chain(vca.master_node) {
                        for anc in master_ancs {
                            if visited_nodes.insert(anc) {
                                frontier.push(anc);
                            }
                        }
                    }
                }
            }
        }
        controlling
    }

    pub fn evaluate_cascade(&self) -> Result<CascadeAuditReport, FolderVcaEditSpecError> {
        self.validate_tree_invariants()?;
        let mut mute_origins_map: BTreeMap<TrackNodeId, BTreeSet<MuteOrigin>> = BTreeMap::new();
        let mut solo_origins_map: BTreeMap<TrackNodeId, BTreeSet<SoloOrigin>> = BTreeMap::new();
        let mut arm_origins_map: BTreeMap<TrackNodeId, BTreeSet<RecordArmOrigin>> = BTreeMap::new();
        let mut vca_map: BTreeMap<TrackNodeId, BTreeSet<VcaGroupId>> = BTreeMap::new();

        for (&node_id, node) in &self.nodes {
            let mut mutes = BTreeSet::new();
            let mut solos = BTreeSet::new();
            let mut arms = BTreeSet::new();
            if node.explicit_mute {
                mutes.insert(MuteOrigin::ExplicitSelf);
            }
            if node.explicit_solo {
                solos.insert(SoloOrigin::ExplicitSelf);
            }
            if node.explicit_record_arm && node.kind.is_record_eligible() {
                arms.insert(RecordArmOrigin::ExplicitSelf);
            }
            let ancestors = self.ancestor_chain(node_id)?;
            for anc_id in &ancestors {
                if let Some(anc) = self.nodes.get(anc_id) {
                    if anc.explicit_mute {
                        mutes.insert(MuteOrigin::AncestorFolder(*anc_id));
                    }
                    if anc.explicit_solo {
                        solos.insert(SoloOrigin::AncestorFolder(*anc_id));
                    }
                    if self.config.record_arm_policy
                        == RecordArmCascadePolicy::CascadeToEligibleChildren
                        && anc.explicit_record_arm
                        && node.kind.is_record_eligible()
                        && !node.locked
                    {
                        arms.insert(RecordArmOrigin::AncestorFolder(*anc_id));
                    }
                }
            }
            let controlling_vcas = self.collect_controlling_vcas(node_id);
            for vca_id in &controlling_vcas {
                if let Some(vca) = self.vca_groups.get(vca_id)
                    && let Some(master) = self.nodes.get(&vca.master_node)
                {
                    if vca.behavior.cascades_mute() && master.explicit_mute {
                        mutes.insert(MuteOrigin::VcaMaster(*vca_id));
                    }
                    if vca.behavior.cascades_solo() && master.explicit_solo {
                        solos.insert(SoloOrigin::VcaMaster(*vca_id));
                    }
                }
            }
            for (gid, group) in &self.edit_groups {
                if group.capabilities.suspended || !group.members.contains(&node_id) {
                    continue;
                }
                for peer_id in &group.members {
                    if *peer_id == node_id {
                        continue;
                    }
                    if let Some(peer) = self.nodes.get(peer_id) {
                        if group.capabilities.link_mute_solo {
                            if peer.explicit_mute {
                                mutes.insert(MuteOrigin::EditGroupPeer(*gid));
                            }
                            if peer.explicit_solo
                                && self.config.solo_mode != SoloModePolicy::ExclusiveSolo
                            {
                                solos.insert(SoloOrigin::EditGroupPeer(*gid));
                            }
                        }
                        if group.capabilities.link_record_arm
                            && peer.explicit_record_arm
                            && node.kind.is_record_eligible()
                            && !node.locked
                            && self.config.record_arm_policy
                                != RecordArmCascadePolicy::ExclusiveSingleArm
                        {
                            arms.insert(RecordArmOrigin::EditGroupPeer(*gid));
                        }
                    }
                }
            }
            mute_origins_map.insert(node_id, mutes);
            solo_origins_map.insert(node_id, solos);
            arm_origins_map.insert(node_id, arms);
            vca_map.insert(node_id, controlling_vcas);
        }

        let soloed_nodes: Vec<TrackNodeId> = solo_origins_map
            .iter()
            .filter_map(|(id, origins)| if !origins.is_empty() { Some(*id) } else { None })
            .collect();
        for solo_node in &soloed_nodes {
            let ancestors = self.ancestor_chain(*solo_node)?;
            for anc_id in ancestors {
                if let Some(anc) = self.nodes.get(&anc_id)
                    && anc.kind.carries_audio_bus_path()
                    && let Some(origins) = solo_origins_map.get_mut(&anc_id)
                {
                    origins.insert(SoloOrigin::BusPassThroughForDescendant(*solo_node));
                }
            }
        }

        let any_solo_active = !soloed_nodes.is_empty();
        let mut effective_states = BTreeMap::new();
        let mut folder_count = 0usize;
        let mut leaf_track_count = 0usize;
        let mut audible_leaf_count = 0usize;
        let mut muted_leaf_count = 0usize;
        let mut armed_leaf_count = 0usize;
        let mut armed_while_muted_tracks = BTreeSet::new();

        for (&node_id, node) in &self.nodes {
            if node.kind.is_folder_container() {
                folder_count += 1;
            }
            if node.kind.is_leaf_track() {
                leaf_track_count += 1;
            }
            let nesting_depth = self.node_depth(node_id)?;
            let visible_in_timeline = self.is_node_visible(node_id)?;
            let mut mute_origins = match mute_origins_map.remove(&node_id) {
                Some(set) => set,
                None => BTreeSet::new(),
            };
            let solo_origins = match solo_origins_map.remove(&node_id) {
                Some(set) => set,
                None => BTreeSet::new(),
            };
            let record_arm_origins = match arm_origins_map.remove(&node_id) {
                Some(set) => set,
                None => BTreeSet::new(),
            };
            let applied_vca_groups = match vca_map.remove(&node_id) {
                Some(set) => set,
                None => BTreeSet::new(),
            };

            let effective_solo = !solo_origins.is_empty();
            let solo_safe_exempt = node.solo_safe
                && matches!(
                    self.config.solo_mode,
                    SoloModePolicy::SoloSafeExempt | SoloModePolicy::SoloInPlace
                );
            let indirectly_muted_by_solo = any_solo_active && !effective_solo && !solo_safe_exempt;
            if indirectly_muted_by_solo {
                mute_origins.insert(MuteOrigin::IndirectSoloDim);
            }
            let explicit_or_cascade_muted = mute_origins
                .iter()
                .any(|origin| !matches!(origin, MuteOrigin::IndirectSoloDim));
            let effective_muted = explicit_or_cascade_muted || indirectly_muted_by_solo;
            let effective_audible = !effective_muted;
            let effective_record_armed = !record_arm_origins.is_empty();
            let effective_input_monitoring = effective_record_armed && node.input_monitoring;

            let mut total_gain = node.base_gain_centidb as i64;
            for vca_id in &applied_vca_groups {
                if let Some(vca) = self.vca_groups.get(vca_id) {
                    total_gain += vca.gain_offset_centidb as i64;
                }
            }
            let effective_gain_centidb =
                total_gain.clamp(MIN_GAIN_CENTIDB as i64, MAX_GAIN_CENTIDB as i64) as i32;

            if node.kind.is_leaf_track() {
                if effective_audible {
                    audible_leaf_count += 1;
                } else {
                    muted_leaf_count += 1;
                }
                if effective_record_armed {
                    armed_leaf_count += 1;
                    if effective_muted {
                        armed_while_muted_tracks.insert(node_id);
                    }
                }
            }

            effective_states.insert(
                node_id,
                EffectiveTrackState {
                    node_id,
                    kind: node.kind,
                    nesting_depth,
                    visible_in_timeline,
                    effective_muted,
                    indirectly_muted_by_solo,
                    effective_solo,
                    effective_audible,
                    effective_record_armed,
                    effective_input_monitoring,
                    effective_gain_centidb,
                    mute_origins,
                    solo_origins,
                    record_arm_origins,
                    applied_vca_groups,
                },
            );
        }

        let max_observed_depth = self.max_observed_depth();
        let state_fingerprint = self.compute_state_fingerprint(&effective_states);
        let summary_zh = format!(
            "共 {} 节点（文件夹 {} / 叶轨 {}），最大嵌套深度 {}，独奏激活={}，可闻叶轨 {} / 静音叶轨 {} / 录音预备 {}（静音冲突 {}）",
            self.nodes.len(),
            folder_count,
            leaf_track_count,
            max_observed_depth,
            if any_solo_active { "是" } else { "否" },
            audible_leaf_count,
            muted_leaf_count,
            armed_leaf_count,
            armed_while_muted_tracks.len()
        );

        Ok(CascadeAuditReport {
            total_nodes: self.nodes.len(),
            folder_count,
            leaf_track_count,
            vca_group_count: self.vca_groups.len(),
            edit_group_count: self.edit_groups.len(),
            max_observed_depth,
            any_solo_active,
            audible_leaf_count,
            muted_leaf_count,
            armed_leaf_count,
            armed_while_muted_tracks,
            state_fingerprint,
            summary_zh,
            effective_states,
        })
    }

    pub fn validate_tree_invariants(&self) -> Result<(), FolderVcaEditSpecError> {
        for (&id, node) in &self.nodes {
            if !node.kind.is_folder_container() && !node.children.is_empty() {
                return Err(FolderVcaEditSpecError::ParentNotFolder(id));
            }
            if let Some(pid) = node.parent {
                if pid == id {
                    return Err(FolderVcaEditSpecError::SelfParentingForbidden(id));
                }
                let parent = self
                    .nodes
                    .get(&pid)
                    .ok_or(FolderVcaEditSpecError::NodeNotFound(pid))?;
                if !parent.kind.is_folder_container() {
                    return Err(FolderVcaEditSpecError::ParentNotFolder(pid));
                }
                if !parent.children.contains(&id) {
                    return Err(FolderVcaEditSpecError::InvalidSpecConfig(format!(
                        "父节点 {} 的子列表缺少节点 {}",
                        pid, id
                    )));
                }
            }
            let depth = self.node_depth(id)?;
            if depth > self.config.max_nesting_depth {
                return Err(FolderVcaEditSpecError::MaxNestingDepthExceeded {
                    node: id,
                    depth,
                    limit: self.config.max_nesting_depth,
                });
            }
        }
        for (vca_id, vca) in &self.vca_groups {
            self.validate_combined_control_acyclic(*vca_id, vca.master_node)?;
        }
        Ok(())
    }

    fn compute_state_fingerprint(
        &self,
        states: &BTreeMap<TrackNodeId, EffectiveTrackState>,
    ) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (id, st) in states {
            hash = fnv1a_u64(hash, id.0);
            hash = fnv1a_u64(hash, st.nesting_depth as u64);
            let flags = (u64::from(st.visible_in_timeline))
                | (u64::from(st.effective_muted) << 1)
                | (u64::from(st.indirectly_muted_by_solo) << 2)
                | (u64::from(st.effective_solo) << 3)
                | (u64::from(st.effective_audible) << 4)
                | (u64::from(st.effective_record_armed) << 5)
                | (u64::from(st.effective_input_monitoring) << 6);
            hash = fnv1a_u64(hash, flags);
            hash = fnv1a_u64(hash, st.effective_gain_centidb as u32 as u64);
            for vca_id in &st.applied_vca_groups {
                hash = fnv1a_u64(hash, vca_id.0);
            }
        }
        for (clip_id, clip) in &self.clips {
            hash = fnv1a_u64(hash, clip_id.0);
            hash = fnv1a_u64(hash, clip.track_id.0);
            hash = fnv1a_u64(hash, clip.span.start);
            hash = fnv1a_u64(hash, clip.span.length);
            hash = fnv1a_u64(hash, clip.source_offset);
        }
        hash
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
