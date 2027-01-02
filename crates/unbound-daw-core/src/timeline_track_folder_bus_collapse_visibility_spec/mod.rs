use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RevisionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderBusError {
    InvalidInput(String),
    NotFound(String),
    DuplicateId(String),
    CycleDetected(String),
    MaxDepthExceeded(String),
    ConstraintViolation(String),
    StateConflict(String),
    ChecksumMismatch(String),
    CodecError(String),
}

impl fmt::Display for FolderBusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "参数无效：{}", msg),
            Self::NotFound(msg) => write!(f, "未找到目标：{}", msg),
            Self::DuplicateId(msg) => write!(f, "标识重复：{}", msg),
            Self::CycleDetected(msg) => write!(f, "检测到循环嵌套：{}", msg),
            Self::MaxDepthExceeded(msg) => write!(f, "超出最大嵌套深度：{}", msg),
            Self::ConstraintViolation(msg) => write!(f, "违反层级约束：{}", msg),
            Self::StateConflict(msg) => write!(f, "状态冲突：{}", msg),
            Self::ChecksumMismatch(msg) => write!(f, "校验和不匹配：{}", msg),
            Self::CodecError(msg) => write!(f, "编解码失败：{}", msg),
        }
    }
}

impl std::error::Error for FolderBusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    FolderBus,
    Vca,
    AuxReturn,
    Master,
    Marker,
}

impl TrackKind {
    pub fn can_contain_children(self) -> bool {
        matches!(self, Self::FolderBus)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Midi => "midi",
            Self::Instrument => "instrument",
            Self::FolderBus => "folder_bus",
            Self::Vca => "vca",
            Self::AuxReturn => "aux_return",
            Self::Master => "master",
            Self::Marker => "marker",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, FolderBusError> {
        match s {
            "audio" => Ok(Self::Audio),
            "midi" => Ok(Self::Midi),
            "instrument" => Ok(Self::Instrument),
            "folder_bus" => Ok(Self::FolderBus),
            "vca" => Ok(Self::Vca),
            "aux_return" => Ok(Self::AuxReturn),
            "master" => Ok(Self::Master),
            "marker" => Ok(Self::Marker),
            other => Err(FolderBusError::CodecError(format!(
                "无法识别的轨道类型：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollapseState {
    Expanded,
    CollapsedSummary,
    CollapsedCompact,
    HiddenChildren,
}

impl CollapseState {
    pub fn hides_children(self) -> bool {
        !matches!(self, Self::Expanded)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Expanded => "expanded",
            Self::CollapsedSummary => "collapsed_summary",
            Self::CollapsedCompact => "collapsed_compact",
            Self::HiddenChildren => "hidden_children",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, FolderBusError> {
        match s {
            "expanded" => Ok(Self::Expanded),
            "collapsed_summary" => Ok(Self::CollapsedSummary),
            "collapsed_compact" => Ok(Self::CollapsedCompact),
            "hidden_children" => Ok(Self::HiddenChildren),
            other => Err(FolderBusError::CodecError(format!(
                "无法识别的折叠状态：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackColorTag {
    Slate,
    Coral,
    Amber,
    Emerald,
    Cyan,
    Cobalt,
    Violet,
    Rose,
}

impl TrackColorTag {
    pub fn code(self) -> &'static str {
        match self {
            Self::Slate => "slate",
            Self::Coral => "coral",
            Self::Amber => "amber",
            Self::Emerald => "emerald",
            Self::Cyan => "cyan",
            Self::Cobalt => "cobalt",
            Self::Violet => "violet",
            Self::Rose => "rose",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, FolderBusError> {
        match s {
            "slate" => Ok(Self::Slate),
            "coral" => Ok(Self::Coral),
            "amber" => Ok(Self::Amber),
            "emerald" => Ok(Self::Emerald),
            "cyan" => Ok(Self::Cyan),
            "cobalt" => Ok(Self::Cobalt),
            "violet" => Ok(Self::Violet),
            "rose" => Ok(Self::Rose),
            other => Err(FolderBusError::CodecError(format!(
                "无法识别的颜色标签：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackFlags {
    pub muted: bool,
    pub soloed: bool,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub frozen: bool,
    pub locked: bool,
    pub pinned: bool,
    pub archived: bool,
    pub excluded_from_export: bool,
}

impl TrackFlags {
    pub fn clear() -> Self {
        Self {
            muted: false,
            soloed: false,
            record_armed: false,
            input_monitoring: false,
            frozen: false,
            locked: false,
            pinned: false,
            archived: false,
            excluded_from_export: false,
        }
    }

    pub fn encode_bits(self) -> u16 {
        let mut bits = 0u16;
        if self.muted {
            bits |= 1 << 0;
        }
        if self.soloed {
            bits |= 1 << 1;
        }
        if self.record_armed {
            bits |= 1 << 2;
        }
        if self.input_monitoring {
            bits |= 1 << 3;
        }
        if self.frozen {
            bits |= 1 << 4;
        }
        if self.locked {
            bits |= 1 << 5;
        }
        if self.pinned {
            bits |= 1 << 6;
        }
        if self.archived {
            bits |= 1 << 7;
        }
        if self.excluded_from_export {
            bits |= 1 << 8;
        }
        bits
    }

    pub fn decode_bits(bits: u16) -> Result<Self, FolderBusError> {
        if bits & !0x01FF != 0 {
            return Err(FolderBusError::CodecError(format!(
                "轨道标志位包含未知位：{}",
                bits
            )));
        }
        Ok(Self {
            muted: bits & (1 << 0) != 0,
            soloed: bits & (1 << 1) != 0,
            record_armed: bits & (1 << 2) != 0,
            input_monitoring: bits & (1 << 3) != 0,
            frozen: bits & (1 << 4) != 0,
            locked: bits & (1 << 5) != 0,
            pinned: bits & (1 << 6) != 0,
            archived: bits & (1 << 7) != 0,
            excluded_from_export: bits & (1 << 8) != 0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackHeightSpec {
    pub min_px: u32,
    pub default_px: u32,
    pub collapsed_px: u32,
    pub current_px: u32,
    pub summary_lane_px: u32,
}

impl TrackHeightSpec {
    pub fn standard() -> Self {
        Self {
            min_px: 28,
            default_px: 72,
            collapsed_px: 28,
            current_px: 72,
            summary_lane_px: 44,
        }
    }

    pub fn folder_standard() -> Self {
        Self {
            min_px: 32,
            default_px: 48,
            collapsed_px: 32,
            current_px: 48,
            summary_lane_px: 48,
        }
    }

    pub fn validate(&self) -> Result<(), FolderBusError> {
        if self.min_px == 0 {
            return Err(FolderBusError::InvalidInput(
                "轨道最小高度必须大于 0 像素".to_string(),
            ));
        }
        if self.default_px < self.min_px {
            return Err(FolderBusError::InvalidInput(
                "轨道默认高度不得小于最小高度".to_string(),
            ));
        }
        if self.current_px < self.min_px {
            return Err(FolderBusError::InvalidInput(
                "轨道当前高度不得小于最小高度".to_string(),
            ));
        }
        if self.collapsed_px == 0 {
            return Err(FolderBusError::InvalidInput(
                "轨道折叠高度必须大于 0 像素".to_string(),
            ));
        }
        if self.summary_lane_px == 0 {
            return Err(FolderBusError::InvalidInput(
                "文件夹汇总泳道高度必须大于 0 像素".to_string(),
            ));
        }
        Ok(())
    }

    pub fn clamped(&self, requested_px: u32) -> u32 {
        requested_px.max(self.min_px).min(512)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_folder: Option<TrackId>,
    pub order_index: u32,
    pub color: TrackColorTag,
    pub flags: TrackFlags,
    pub collapse_state: CollapseState,
    pub height: TrackHeightSpec,
    pub bus_routing_target: Option<TrackId>,
    pub link_groups: BTreeSet<LinkGroupId>,
    pub tags: BTreeSet<String>,
    pub clip_count: u32,
    pub automation_lane_count: u32,
    pub revision: RevisionId,
}

impl TrackNode {
    pub fn new(id: TrackId, name: &str, kind: TrackKind) -> Result<Self, FolderBusError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FolderBusError::InvalidInput("轨道名称不能为空".to_string()));
        }
        let height = if kind.can_contain_children() {
            TrackHeightSpec::folder_standard()
        } else {
            TrackHeightSpec::standard()
        };
        Ok(Self {
            id,
            name: trimmed.to_string(),
            kind,
            parent_folder: None,
            order_index: 0,
            color: TrackColorTag::Slate,
            flags: TrackFlags::clear(),
            collapse_state: CollapseState::Expanded,
            height,
            bus_routing_target: None,
            link_groups: BTreeSet::new(),
            tags: BTreeSet::new(),
            clip_count: 0,
            automation_lane_count: 0,
            revision: RevisionId(1),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HierarchyPolicy {
    pub max_nesting_depth: usize,
    pub max_tracks: usize,
    pub allow_folder_in_folder: bool,
    pub allow_master_as_child: bool,
    pub auto_collapse_empty_folders: bool,
    pub summary_lane_when_collapsed: bool,
}

impl HierarchyPolicy {
    pub fn standard() -> Self {
        Self {
            max_nesting_depth: 8,
            max_tracks: 4096,
            allow_folder_in_folder: true,
            allow_master_as_child: false,
            auto_collapse_empty_folders: false,
            summary_lane_when_collapsed: true,
        }
    }

    pub fn validate(&self) -> Result<(), FolderBusError> {
        if self.max_nesting_depth == 0 {
            return Err(FolderBusError::InvalidInput(
                "最大嵌套深度必须大于 0".to_string(),
            ));
        }
        if self.max_tracks == 0 {
            return Err(FolderBusError::InvalidInput(
                "最大轨道数量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveFolderStrategy {
    PromoteChildren,
    CascadeRemove,
    RejectIfNonEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilityMode {
    Visible,
    Hidden,
    FoldedByAncestor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTrackRow {
    pub id: TrackId,
    pub indent_level: usize,
    pub effective_height_px: u32,
    pub is_folder_summary: bool,
    pub has_hidden_children: bool,
    pub hidden_descendant_count: usize,
    pub effective_muted: bool,
    pub effective_soloed: bool,
    pub effective_locked: bool,
    pub mode: VisibilityMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummaryMetrics {
    pub folder_id: TrackId,
    pub total_descendants: usize,
    pub visible_descendants: usize,
    pub hidden_descendants: usize,
    pub muted_count: usize,
    pub soloed_count: usize,
    pub armed_count: usize,
    pub locked_count: usize,
    pub clip_count: u64,
    pub automation_lane_count: u64,
    pub height_saved_px: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityFilterRule {
    pub include_kinds: BTreeSet<TrackKind>,
    pub exclude_kinds: BTreeSet<TrackKind>,
    pub required_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub only_muted: bool,
    pub only_soloed: bool,
    pub only_armed: bool,
    pub only_with_clips: bool,
    pub only_with_automation: bool,
    pub exclude_archived: bool,
    pub name_contains: Option<String>,
}

impl VisibilityFilterRule {
    pub fn match_all() -> Self {
        Self {
            include_kinds: BTreeSet::new(),
            exclude_kinds: BTreeSet::new(),
            required_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            only_muted: false,
            only_soloed: false,
            only_armed: false,
            only_with_clips: false,
            only_with_automation: false,
            exclude_archived: false,
            name_contains: None,
        }
    }

    pub fn matches(&self, node: &TrackNode) -> bool {
        if !self.include_kinds.is_empty() && !self.include_kinds.contains(&node.kind) {
            return false;
        }
        if self.exclude_kinds.contains(&node.kind) {
            return false;
        }
        for req in &self.required_tags {
            if !node.tags.contains(req) {
                return false;
            }
        }
        for ex in &self.excluded_tags {
            if node.tags.contains(ex) {
                return false;
            }
        }
        if self.only_muted && !node.flags.muted {
            return false;
        }
        if self.only_soloed && !node.flags.soloed {
            return false;
        }
        if self.only_armed && !node.flags.record_armed {
            return false;
        }
        if self.only_with_clips && node.clip_count == 0 {
            return false;
        }
        if self.only_with_automation && node.automation_lane_count == 0 {
            return false;
        }
        if self.exclude_archived && node.flags.archived {
            return false;
        }
        if let Some(needle) = &self.name_contains {
            let trimmed = needle.trim();
            if !trimmed.is_empty() && !node.name.to_lowercase().contains(&trimmed.to_lowercase()) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityPreset {
    pub id: PresetId,
    pub name: String,
    pub description: String,
    pub explicit_hidden: BTreeSet<TrackId>,
    pub explicit_visible: BTreeSet<TrackId>,
    pub folder_collapse_overrides: BTreeMap<TrackId, CollapseState>,
    pub pinned_tracks: BTreeSet<TrackId>,
    pub filter_rule: Option<VisibilityFilterRule>,
    pub show_parent_context_for_matches: bool,
    pub revision: RevisionId,
}

impl VisibilityPreset {
    pub fn new(id: PresetId, name: &str, description: &str) -> Result<Self, FolderBusError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FolderBusError::InvalidInput(
                "可见性预设名称不能为空".to_string(),
            ));
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            description: description.trim().to_string(),
            explicit_hidden: BTreeSet::new(),
            explicit_visible: BTreeSet::new(),
            folder_collapse_overrides: BTreeMap::new(),
            pinned_tracks: BTreeSet::new(),
            filter_rule: None,
            show_parent_context_for_matches: true,
            revision: RevisionId(1),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityDiff {
    pub newly_hidden: BTreeSet<TrackId>,
    pub newly_shown: BTreeSet<TrackId>,
    pub collapse_changed: BTreeMap<TrackId, (CollapseState, CollapseState)>,
    pub pin_added: BTreeSet<TrackId>,
    pub pin_removed: BTreeSet<TrackId>,
}

impl VisibilityDiff {
    pub fn is_empty(&self) -> bool {
        self.newly_hidden.is_empty()
            && self.newly_shown.is_empty()
            && self.collapse_changed.is_empty()
            && self.pin_added.is_empty()
            && self.pin_removed.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkAttribute {
    Mute,
    Solo,
    RecordArm,
    Lock,
    Collapse,
    Color,
    Height,
    Visibility,
    InputMonitoring,
}

impl LinkAttribute {
    pub fn code(self) -> &'static str {
        match self {
            Self::Mute => "mute",
            Self::Solo => "solo",
            Self::RecordArm => "record_arm",
            Self::Lock => "lock",
            Self::Collapse => "collapse",
            Self::Color => "color",
            Self::Height => "height",
            Self::Visibility => "visibility",
            Self::InputMonitoring => "input_monitoring",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, FolderBusError> {
        match s {
            "mute" => Ok(Self::Mute),
            "solo" => Ok(Self::Solo),
            "record_arm" => Ok(Self::RecordArm),
            "lock" => Ok(Self::Lock),
            "collapse" => Ok(Self::Collapse),
            "color" => Ok(Self::Color),
            "height" => Ok(Self::Height),
            "visibility" => Ok(Self::Visibility),
            "input_monitoring" => Ok(Self::InputMonitoring),
            other => Err(FolderBusError::CodecError(format!(
                "无法识别的联动属性：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkPropagationScope {
    DirectChildren,
    AllDescendants,
    LinkGroupPeers,
    FolderAndDescendants,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkConflictPolicy {
    GroupOverridesMember,
    MemberLockedBlocksGroup,
    PartialApplySkipLocked,
}

impl LinkConflictPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::GroupOverridesMember => "group_overrides_member",
            Self::MemberLockedBlocksGroup => "member_locked_blocks_group",
            Self::PartialApplySkipLocked => "partial_apply_skip_locked",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, FolderBusError> {
        match s {
            "group_overrides_member" => Ok(Self::GroupOverridesMember),
            "member_locked_blocks_group" => Ok(Self::MemberLockedBlocksGroup),
            "partial_apply_skip_locked" => Ok(Self::PartialApplySkipLocked),
            other => Err(FolderBusError::CodecError(format!(
                "无法识别的联动冲突策略：{}",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkGroupSpec {
    pub id: LinkGroupId,
    pub name: String,
    pub enabled: bool,
    pub members: BTreeSet<TrackId>,
    pub linked_attributes: BTreeSet<LinkAttribute>,
    pub conflict_policy: LinkConflictPolicy,
}

impl LinkGroupSpec {
    pub fn new(
        id: LinkGroupId,
        name: &str,
        conflict_policy: LinkConflictPolicy,
    ) -> Result<Self, FolderBusError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FolderBusError::InvalidInput(
                "联动编辑组名称不能为空".to_string(),
            ));
        }
        Ok(Self {
            id,
            name: trimmed.to_string(),
            enabled: true,
            members: BTreeSet::new(),
            linked_attributes: BTreeSet::new(),
            conflict_policy,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedEditCommand {
    SetMute(bool),
    SetSolo(bool),
    SetRecordArm(bool),
    SetLock(bool),
    SetCollapsed(CollapseState),
    SetColor(TrackColorTag),
    SetHeightPx(u32),
    SetVisibility(bool),
    SetInputMonitoring(bool),
}

impl LinkedEditCommand {
    pub fn attribute(self) -> LinkAttribute {
        match self {
            Self::SetMute(_) => LinkAttribute::Mute,
            Self::SetSolo(_) => LinkAttribute::Solo,
            Self::SetRecordArm(_) => LinkAttribute::RecordArm,
            Self::SetLock(_) => LinkAttribute::Lock,
            Self::SetCollapsed(_) => LinkAttribute::Collapse,
            Self::SetColor(_) => LinkAttribute::Color,
            Self::SetHeightPx(_) => LinkAttribute::Height,
            Self::SetVisibility(_) => LinkAttribute::Visibility,
            Self::SetInputMonitoring(_) => LinkAttribute::InputMonitoring,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedEditStep {
    pub track_id: TrackId,
    pub command: LinkedEditCommand,
    pub will_apply: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedEditPlan {
    pub source_track: TrackId,
    pub command: LinkedEditCommand,
    pub scope: LinkPropagationScope,
    pub conflict_policy: LinkConflictPolicy,
    pub steps: Vec<LinkedEditStep>,
    pub blocked_by_lock: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedEditOutcome {
    pub applied_tracks: BTreeSet<TrackId>,
    pub skipped_tracks: BTreeMap<TrackId, String>,
    pub new_revision: RevisionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub track_id: Option<TrackId>,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyAuditReport {
    pub total_tracks: usize,
    pub total_folders: usize,
    pub visible_tracks: usize,
    pub hidden_tracks: usize,
    pub max_depth_observed: usize,
    pub findings: Vec<AuditFinding>,
    pub checksum: u64,
}

impl HierarchyAuditReport {
    pub fn has_errors(&self) -> bool {
        self.findings
            .iter()
            .any(|f| matches!(f.severity, AuditSeverity::Error))
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| matches!(f.severity, AuditSeverity::Warning))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VisibilityUndoSnapshot {
    hidden_tracks: BTreeSet<TrackId>,
    collapse_states: BTreeMap<TrackId, CollapseState>,
    pinned_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderBusWorkspace {
    pub policy: HierarchyPolicy,
    pub tracks: BTreeMap<TrackId, TrackNode>,
    pub hidden_tracks: BTreeSet<TrackId>,
    pub presets: BTreeMap<PresetId, VisibilityPreset>,
    pub link_groups: BTreeMap<LinkGroupId, LinkGroupSpec>,
    pub active_preset: Option<PresetId>,
    pub workspace_revision: RevisionId,
    visibility_undo_stack: Vec<VisibilityUndoSnapshot>,
    max_undo_depth: usize,
}

impl FolderBusWorkspace {
    pub fn new(policy: HierarchyPolicy) -> Result<Self, FolderBusError> {
        policy.validate()?;
        Ok(Self {
            policy,
            tracks: BTreeMap::new(),
            hidden_tracks: BTreeSet::new(),
            presets: BTreeMap::new(),
            link_groups: BTreeMap::new(),
            active_preset: None,
            workspace_revision: RevisionId(1),
            visibility_undo_stack: Vec::new(),
            max_undo_depth: 64,
        })
    }

    fn bump_revision(&mut self) -> RevisionId {
        let next = self.workspace_revision.0.saturating_add(1);
        self.workspace_revision = RevisionId(next);
        self.workspace_revision
    }

    fn push_visibility_undo(&mut self) {
        let mut collapse_states = BTreeMap::new();
        let mut pinned_tracks = BTreeSet::new();
        for (id, node) in &self.tracks {
            if node.kind.can_contain_children() {
                collapse_states.insert(*id, node.collapse_state);
            }
            if node.flags.pinned {
                pinned_tracks.insert(*id);
            }
        }
        let snapshot = VisibilityUndoSnapshot {
            hidden_tracks: self.hidden_tracks.clone(),
            collapse_states,
            pinned_tracks,
        };
        if self.visibility_undo_stack.len() >= self.max_undo_depth {
            self.visibility_undo_stack.remove(0);
        }
        self.visibility_undo_stack.push(snapshot);
    }

    pub fn undo_visibility(&mut self) -> Result<RevisionId, FolderBusError> {
        let Some(snapshot) = self.visibility_undo_stack.pop() else {
            return Err(FolderBusError::StateConflict(
                "没有可撤销的可见性历史记录".to_string(),
            ));
        };
        self.hidden_tracks = snapshot
            .hidden_tracks
            .into_iter()
            .filter(|id| self.tracks.contains_key(id))
            .collect();
        for (id, node) in &mut self.tracks {
            if let Some(state) = snapshot.collapse_states.get(id) {
                node.collapse_state = *state;
            }
            node.flags.pinned = snapshot.pinned_tracks.contains(id);
        }
        Ok(self.bump_revision())
    }

    pub fn add_track(&mut self, mut node: TrackNode) -> Result<(), FolderBusError> {
        if self.tracks.len() >= self.policy.max_tracks {
            return Err(FolderBusError::ConstraintViolation(format!(
                "轨道数量已达上限：{}",
                self.policy.max_tracks
            )));
        }
        if self.tracks.contains_key(&node.id) {
            return Err(FolderBusError::DuplicateId(format!(
                "轨道标识 {} 已存在",
                node.id.0
            )));
        }
        node.height.validate()?;
        if node.name.trim().is_empty() {
            return Err(FolderBusError::InvalidInput("轨道名称不能为空".to_string()));
        }
        if let Some(parent_id) = node.parent_folder {
            self.validate_parent_assignment(node.id, node.kind, parent_id)?;
        }
        if let Some(target_id) = node.bus_routing_target {
            if target_id == node.id {
                return Err(FolderBusError::ConstraintViolation(
                    "轨道总线路由不能指向自身".to_string(),
                ));
            }
            if !self.tracks.contains_key(&target_id) {
                return Err(FolderBusError::NotFound(format!(
                    "总线路由目标轨道 {} 不存在",
                    target_id.0
                )));
            }
        }
        let next_order = self.direct_children_of(node.parent_folder).len() as u32;
        if node.order_index == 0 && next_order > 0 {
            node.order_index = next_order;
        }
        node.revision = self.bump_revision();
        self.tracks.insert(node.id, node);
        Ok(())
    }

    fn validate_parent_assignment(
        &self,
        child_id: TrackId,
        child_kind: TrackKind,
        parent_id: TrackId,
    ) -> Result<(), FolderBusError> {
        if child_id == parent_id {
            return Err(FolderBusError::CycleDetected(format!(
                "轨道 {} 不能作为自身的父文件夹",
                child_id.0
            )));
        }
        if child_kind == TrackKind::Master && !self.policy.allow_master_as_child {
            return Err(FolderBusError::ConstraintViolation(
                "主控轨 Master 不允许嵌套进文件夹编组轨".to_string(),
            ));
        }
        let Some(parent) = self.tracks.get(&parent_id) else {
            return Err(FolderBusError::NotFound(format!(
                "父文件夹轨道 {} 不存在",
                parent_id.0
            )));
        };
        if !parent.kind.can_contain_children() {
            return Err(FolderBusError::ConstraintViolation(format!(
                "目标轨道 {} 不是文件夹编组轨，不能容纳子轨",
                parent_id.0
            )));
        }
        if child_kind.can_contain_children() && !self.policy.allow_folder_in_folder {
            return Err(FolderBusError::ConstraintViolation(
                "当前策略禁止文件夹编组轨多级嵌套".to_string(),
            ));
        }
        let mut cursor = Some(parent_id);
        let mut depth = 1usize;
        let mut visited = BTreeSet::new();
        while let Some(cur_id) = cursor {
            if cur_id == child_id {
                return Err(FolderBusError::CycleDetected(format!(
                    "将轨道 {} 移动到 {} 会形成循环引用",
                    child_id.0, parent_id.0
                )));
            }
            if !visited.insert(cur_id) {
                return Err(FolderBusError::CycleDetected(format!(
                    "既有层级中检测到循环节点 {}",
                    cur_id.0
                )));
            }
            cursor = self.tracks.get(&cur_id).and_then(|n| n.parent_folder);
            if cursor.is_some() {
                depth = depth.saturating_add(1);
            }
        }
        let subtree_height = self.subtree_folder_depth(child_id);
        let total_depth = depth.saturating_add(subtree_height);
        if total_depth > self.policy.max_nesting_depth {
            return Err(FolderBusError::MaxDepthExceeded(format!(
                "移动后嵌套深度为 {}，超出上限 {}",
                total_depth, self.policy.max_nesting_depth
            )));
        }
        Ok(())
    }

    fn subtree_folder_depth(&self, root_id: TrackId) -> usize {
        if !self.tracks.contains_key(&root_id) {
            return 0;
        }
        let mut max_sub = 0usize;
        for child_id in self.direct_children_of(Some(root_id)) {
            if let Some(child) = self.tracks.get(&child_id) {
                let d = if child.kind.can_contain_children() {
                    1usize.saturating_add(self.subtree_folder_depth(child_id))
                } else {
                    0
                };
                if d > max_sub {
                    max_sub = d;
                }
            }
        }
        max_sub
    }

    pub fn move_track(
        &mut self,
        track_id: TrackId,
        new_parent: Option<TrackId>,
        new_order_index: u32,
    ) -> Result<RevisionId, FolderBusError> {
        let (kind, old_parent) = {
            let Some(node) = self.tracks.get(&track_id) else {
                return Err(FolderBusError::NotFound(format!(
                    "轨道 {} 不存在",
                    track_id.0
                )));
            };
            (node.kind, node.parent_folder)
        };
        if let Some(parent_id) = new_parent {
            self.validate_parent_assignment(track_id, kind, parent_id)?;
        }
        if let Some(node) = self.tracks.get_mut(&track_id) {
            node.parent_folder = new_parent;
            node.order_index = new_order_index;
        }
        self.reindex_siblings(old_parent);
        if old_parent != new_parent {
            self.reindex_siblings(new_parent);
        }
        let rev = self.bump_revision();
        if let Some(node) = self.tracks.get_mut(&track_id) {
            node.revision = rev;
        }
        Ok(rev)
    }

    fn reindex_siblings(&mut self, parent: Option<TrackId>) {
        let mut siblings: Vec<(u32, TrackId)> = self
            .tracks
            .values()
            .filter(|n| n.parent_folder == parent)
            .map(|n| (n.order_index, n.id))
            .collect();
        siblings.sort();
        for (idx, (_, id)) in siblings.into_iter().enumerate() {
            if let Some(node) = self.tracks.get_mut(&id) {
                node.order_index = idx as u32;
            }
        }
    }

    pub fn remove_track(
        &mut self,
        track_id: TrackId,
        strategy: RemoveFolderStrategy,
    ) -> Result<BTreeSet<TrackId>, FolderBusError> {
        let Some(node) = self.tracks.get(&track_id).cloned() else {
            return Err(FolderBusError::NotFound(format!(
                "轨道 {} 不存在",
                track_id.0
            )));
        };
        let children = self.direct_children_of(Some(track_id));
        let mut removed = BTreeSet::new();
        if !children.is_empty() {
            match strategy {
                RemoveFolderStrategy::RejectIfNonEmpty => {
                    return Err(FolderBusError::StateConflict(format!(
                        "文件夹轨道 {} 仍包含 {} 个子轨，拒绝删除",
                        track_id.0,
                        children.len()
                    )));
                }
                RemoveFolderStrategy::PromoteChildren => {
                    for child_id in children {
                        if let Some(child) = self.tracks.get_mut(&child_id) {
                            child.parent_folder = node.parent_folder;
                        }
                    }
                    self.tracks.remove(&track_id);
                    removed.insert(track_id);
                    self.reindex_siblings(node.parent_folder);
                }
                RemoveFolderStrategy::CascadeRemove => {
                    let descendants = self.descendants_of(track_id);
                    for d in descendants {
                        self.tracks.remove(&d);
                        removed.insert(d);
                    }
                    self.tracks.remove(&track_id);
                    removed.insert(track_id);
                    self.reindex_siblings(node.parent_folder);
                }
            }
        } else {
            self.tracks.remove(&track_id);
            removed.insert(track_id);
            self.reindex_siblings(node.parent_folder);
        }
        for rem in &removed {
            self.hidden_tracks.remove(rem);
            for preset in self.presets.values_mut() {
                preset.explicit_hidden.remove(rem);
                preset.explicit_visible.remove(rem);
                preset.folder_collapse_overrides.remove(rem);
                preset.pinned_tracks.remove(rem);
            }
            for group in self.link_groups.values_mut() {
                group.members.remove(rem);
            }
        }
        for track in self.tracks.values_mut() {
            if let Some(target) = track.bus_routing_target
                && removed.contains(&target)
            {
                track.bus_routing_target = None;
            }
        }
        self.bump_revision();
        Ok(removed)
    }

    pub fn depth_of(&self, track_id: TrackId) -> Result<usize, FolderBusError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(FolderBusError::NotFound(format!(
                "轨道 {} 不存在",
                track_id.0
            )));
        }
        let mut depth = 0usize;
        let mut cursor = self.tracks.get(&track_id).and_then(|n| n.parent_folder);
        let mut visited = BTreeSet::new();
        visited.insert(track_id);
        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id) {
                return Err(FolderBusError::CycleDetected(format!(
                    "计算轨道 {} 深度时发现循环引用",
                    track_id.0
                )));
            }
            depth = depth.saturating_add(1);
            cursor = self.tracks.get(&parent_id).and_then(|n| n.parent_folder);
        }
        Ok(depth)
    }

    pub fn ancestors_of(&self, track_id: TrackId) -> Result<Vec<TrackId>, FolderBusError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(FolderBusError::NotFound(format!(
                "轨道 {} 不存在",
                track_id.0
            )));
        }
        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(track_id);
        let mut cursor = self.tracks.get(&track_id).and_then(|n| n.parent_folder);
        while let Some(parent_id) = cursor {
            if !visited.insert(parent_id) {
                return Err(FolderBusError::CycleDetected(format!(
                    "查询轨道 {} 祖先链时发现循环引用",
                    track_id.0
                )));
            }
            result.push(parent_id);
            cursor = self.tracks.get(&parent_id).and_then(|n| n.parent_folder);
        }
        Ok(result)
    }

    pub fn direct_children_of(&self, parent: Option<TrackId>) -> Vec<TrackId> {
        let mut items: Vec<(u32, TrackId)> = self
            .tracks
            .values()
            .filter(|n| n.parent_folder == parent)
            .map(|n| (n.order_index, n.id))
            .collect();
        items.sort();
        items.into_iter().map(|(_, id)| id).collect()
    }

    pub fn descendants_of(&self, folder_id: TrackId) -> Vec<TrackId> {
        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(folder_id);
        let mut stack = self.direct_children_of(Some(folder_id));
        stack.reverse();
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur) {
                continue;
            }
            result.push(cur);
            let mut kids = self.direct_children_of(Some(cur));
            kids.reverse();
            stack.extend(kids);
        }
        result
    }

    pub fn is_ancestor(&self, possible_ancestor: TrackId, target: TrackId) -> bool {
        match self.ancestors_of(target) {
            Ok(list) => list.contains(&possible_ancestor),
            Err(_) => false,
        }
    }

    pub fn set_folder_collapse(
        &mut self,
        folder_id: TrackId,
        state: CollapseState,
    ) -> Result<RevisionId, FolderBusError> {
        let Some(node) = self.tracks.get(&folder_id) else {
            return Err(FolderBusError::NotFound(format!(
                "文件夹轨道 {} 不存在",
                folder_id.0
            )));
        };
        if !node.kind.can_contain_children() {
            return Err(FolderBusError::ConstraintViolation(format!(
                "轨道 {} 不是文件夹编组轨，不支持折叠操作",
                folder_id.0
            )));
        }
        if node.collapse_state == state {
            return Ok(self.workspace_revision);
        }
        self.push_visibility_undo();
        let rev = self.bump_revision();
        if let Some(node_mut) = self.tracks.get_mut(&folder_id) {
            node_mut.collapse_state = state;
            node_mut.revision = rev;
        }
        Ok(rev)
    }

    pub fn toggle_folder_collapse(
        &mut self,
        folder_id: TrackId,
    ) -> Result<CollapseState, FolderBusError> {
        let Some(node) = self.tracks.get(&folder_id) else {
            return Err(FolderBusError::NotFound(format!(
                "文件夹轨道 {} 不存在",
                folder_id.0
            )));
        };
        if !node.kind.can_contain_children() {
            return Err(FolderBusError::ConstraintViolation(format!(
                "轨道 {} 不是文件夹编组轨，不支持切换折叠",
                folder_id.0
            )));
        }
        let next = if node.collapse_state.hides_children() {
            CollapseState::Expanded
        } else if self.policy.summary_lane_when_collapsed {
            CollapseState::CollapsedSummary
        } else {
            CollapseState::CollapsedCompact
        };
        self.set_folder_collapse(folder_id, next)?;
        Ok(next)
    }

    pub fn collapse_all_folders(&mut self, state: CollapseState) -> RevisionId {
        self.push_visibility_undo();
        let rev = self.bump_revision();
        for node in self.tracks.values_mut() {
            if node.kind.can_contain_children() {
                node.collapse_state = state;
                node.revision = rev;
            }
        }
        rev
    }

    pub fn expand_all_folders(&mut self) -> RevisionId {
        self.collapse_all_folders(CollapseState::Expanded)
    }

    pub fn collapse_to_depth(&mut self, max_expanded_depth: usize) -> RevisionId {
        self.push_visibility_undo();
        let folder_ids: Vec<TrackId> = self
            .tracks
            .values()
            .filter(|n| n.kind.can_contain_children())
            .map(|n| n.id)
            .collect();
        let collapsed_target = if self.policy.summary_lane_when_collapsed {
            CollapseState::CollapsedSummary
        } else {
            CollapseState::CollapsedCompact
        };
        let rev = self.bump_revision();
        for id in folder_ids {
            let depth = self.depth_of(id).unwrap_or(0);
            let target = if depth < max_expanded_depth {
                CollapseState::Expanded
            } else {
                collapsed_target
            };
            if let Some(node) = self.tracks.get_mut(&id) {
                node.collapse_state = target;
                node.revision = rev;
            }
        }
        rev
    }

    pub fn reveal_track(&mut self, track_id: TrackId) -> Result<Vec<TrackId>, FolderBusError> {
        let ancestors = self.ancestors_of(track_id)?;
        let mut expanded = Vec::new();
        let mut changed = false;
        if self.hidden_tracks.contains(&track_id) {
            self.push_visibility_undo();
            changed = true;
            self.hidden_tracks.remove(&track_id);
        }
        for anc_id in ancestors {
            let needs_expand = self
                .tracks
                .get(&anc_id)
                .map(|n| n.collapse_state.hides_children())
                .unwrap_or(false);
            let needs_unhide = self.hidden_tracks.contains(&anc_id);
            if needs_expand || needs_unhide {
                if !changed {
                    self.push_visibility_undo();
                    changed = true;
                }
                self.hidden_tracks.remove(&anc_id);
                if let Some(anc) = self.tracks.get_mut(&anc_id) {
                    anc.collapse_state = CollapseState::Expanded;
                }
                expanded.push(anc_id);
            }
        }
        if changed {
            self.bump_revision();
        }
        Ok(expanded)
    }

    pub fn effective_visibility_mode(
        &self,
        track_id: TrackId,
    ) -> Result<VisibilityMode, FolderBusError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(FolderBusError::NotFound(format!(
                "轨道 {} 不存在",
                track_id.0
            )));
        }
        if self.hidden_tracks.contains(&track_id) {
            return Ok(VisibilityMode::Hidden);
        }
        for anc_id in self.ancestors_of(track_id)? {
            if self.hidden_tracks.contains(&anc_id) {
                return Ok(VisibilityMode::FoldedByAncestor);
            }
            if let Some(anc) = self.tracks.get(&anc_id)
                && anc.collapse_state.hides_children()
            {
                return Ok(VisibilityMode::FoldedByAncestor);
            }
        }
        Ok(VisibilityMode::Visible)
    }

    pub fn flatten_visible_order(&self) -> Vec<VisibleTrackRow> {
        let mut rows = Vec::new();
        let any_solo = self.tracks.values().any(|n| n.flags.soloed);
        self.collect_rows(None, 0, false, false, false, false, any_solo, &mut rows);
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_rows(
        &self,
        parent: Option<TrackId>,
        indent: usize,
        ancestor_folded: bool,
        ancestor_hidden: bool,
        ancestor_muted: bool,
        ancestor_locked: bool,
        any_solo: bool,
        out: &mut Vec<VisibleTrackRow>,
    ) {
        let children = self.direct_children_of(parent);
        for id in children {
            let Some(node) = self.tracks.get(&id) else {
                continue;
            };
            let self_hidden = self.hidden_tracks.contains(&id);
            let mode = if self_hidden {
                VisibilityMode::Hidden
            } else if ancestor_hidden || ancestor_folded {
                VisibilityMode::FoldedByAncestor
            } else {
                VisibilityMode::Visible
            };
            let eff_muted = ancestor_muted || node.flags.muted;
            let eff_locked = ancestor_locked || node.flags.locked;
            let eff_soloed = if any_solo {
                node.flags.soloed || self.has_soloed_descendant(id)
            } else {
                false
            };
            let descendants = if node.kind.can_contain_children() {
                self.descendants_of(id)
            } else {
                Vec::new()
            };
            let hidden_desc_count = if node.kind.can_contain_children() {
                descendants
                    .iter()
                    .filter(|d| {
                        self.hidden_tracks.contains(d) || node.collapse_state.hides_children()
                    })
                    .count()
            } else {
                0
            };
            let is_summary = node.kind.can_contain_children()
                && matches!(node.collapse_state, CollapseState::CollapsedSummary);
            let effective_height_px = if matches!(mode, VisibilityMode::Visible) {
                match node.collapse_state {
                    CollapseState::Expanded => node.height.current_px,
                    CollapseState::CollapsedSummary => node.height.summary_lane_px,
                    CollapseState::CollapsedCompact => node.height.collapsed_px,
                    CollapseState::HiddenChildren => node.height.current_px,
                }
            } else {
                0
            };
            if matches!(mode, VisibilityMode::Visible) {
                out.push(VisibleTrackRow {
                    id,
                    indent_level: indent,
                    effective_height_px,
                    is_folder_summary: is_summary,
                    has_hidden_children: hidden_desc_count > 0,
                    hidden_descendant_count: hidden_desc_count,
                    effective_muted: eff_muted,
                    effective_soloed: eff_soloed,
                    effective_locked: eff_locked,
                    mode,
                });
            }
            if node.kind.can_contain_children() {
                let next_folded = ancestor_folded || node.collapse_state.hides_children();
                let next_hidden = ancestor_hidden || self_hidden;
                self.collect_rows(
                    Some(id),
                    indent.saturating_add(1),
                    next_folded,
                    next_hidden,
                    eff_muted,
                    eff_locked,
                    any_solo,
                    out,
                );
            }
        }
    }

    fn has_soloed_descendant(&self, folder_id: TrackId) -> bool {
        for d in self.descendants_of(folder_id) {
            if let Some(node) = self.tracks.get(&d)
                && node.flags.soloed
            {
                return true;
            }
        }
        false
    }

    pub fn folder_summary_metrics(
        &self,
        folder_id: TrackId,
    ) -> Result<FolderSummaryMetrics, FolderBusError> {
        let Some(folder) = self.tracks.get(&folder_id) else {
            return Err(FolderBusError::NotFound(format!(
                "文件夹轨道 {} 不存在",
                folder_id.0
            )));
        };
        if !folder.kind.can_contain_children() {
            return Err(FolderBusError::ConstraintViolation(format!(
                "轨道 {} 不是文件夹编组轨",
                folder_id.0
            )));
        }
        let descendants = self.descendants_of(folder_id);
        let mut visible_descendants = 0usize;
        let mut hidden_descendants = 0usize;
        let mut muted_count = 0usize;
        let mut soloed_count = 0usize;
        let mut armed_count = 0usize;
        let mut locked_count = 0usize;
        let mut clip_count = 0u64;
        let mut automation_lane_count = 0u64;
        let mut height_saved_px = 0u64;
        for d in &descendants {
            let Some(node) = self.tracks.get(d) else {
                continue;
            };
            let mode = self.effective_visibility_mode(*d)?;
            if matches!(mode, VisibilityMode::Visible) {
                visible_descendants = visible_descendants.saturating_add(1);
            } else {
                hidden_descendants = hidden_descendants.saturating_add(1);
                height_saved_px = height_saved_px.saturating_add(u64::from(node.height.current_px));
            }
            if node.flags.muted {
                muted_count = muted_count.saturating_add(1);
            }
            if node.flags.soloed {
                soloed_count = soloed_count.saturating_add(1);
            }
            if node.flags.record_armed {
                armed_count = armed_count.saturating_add(1);
            }
            if node.flags.locked {
                locked_count = locked_count.saturating_add(1);
            }
            clip_count = clip_count.saturating_add(u64::from(node.clip_count));
            automation_lane_count =
                automation_lane_count.saturating_add(u64::from(node.automation_lane_count));
        }
        Ok(FolderSummaryMetrics {
            folder_id,
            total_descendants: descendants.len(),
            visible_descendants,
            hidden_descendants,
            muted_count,
            soloed_count,
            armed_count,
            locked_count,
            clip_count,
            automation_lane_count,
            height_saved_px,
        })
    }

    pub fn save_preset(&mut self, preset: VisibilityPreset) -> Result<(), FolderBusError> {
        if preset.name.trim().is_empty() {
            return Err(FolderBusError::InvalidInput(
                "可见性预设名称不能为空".to_string(),
            ));
        }
        for id in preset
            .explicit_hidden
            .iter()
            .chain(preset.explicit_visible.iter())
        {
            if !self.tracks.contains_key(id) {
                return Err(FolderBusError::NotFound(format!(
                    "预设引用的轨道 {} 不存在",
                    id.0
                )));
            }
        }
        self.presets.insert(preset.id, preset);
        self.bump_revision();
        Ok(())
    }

    pub fn capture_current_preset(
        &self,
        id: PresetId,
        name: &str,
        description: &str,
    ) -> Result<VisibilityPreset, FolderBusError> {
        let mut preset = VisibilityPreset::new(id, name, description)?;
        for (tid, node) in &self.tracks {
            if self.hidden_tracks.contains(tid) {
                preset.explicit_hidden.insert(*tid);
            } else {
                preset.explicit_visible.insert(*tid);
            }
            if node.kind.can_contain_children() {
                preset
                    .folder_collapse_overrides
                    .insert(*tid, node.collapse_state);
            }
            if node.flags.pinned {
                preset.pinned_tracks.insert(*tid);
            }
        }
        Ok(preset)
    }

    pub fn apply_preset(&mut self, preset_id: PresetId) -> Result<VisibilityDiff, FolderBusError> {
        let Some(preset) = self.presets.get(&preset_id).cloned() else {
            return Err(FolderBusError::NotFound(format!(
                "可见性预设 {} 不存在",
                preset_id.0
            )));
        };
        let prev_hidden = self.hidden_tracks.clone();
        let prev_collapse: BTreeMap<TrackId, CollapseState> = self
            .tracks
            .iter()
            .filter(|(_, n)| n.kind.can_contain_children())
            .map(|(id, n)| (*id, n.collapse_state))
            .collect();
        let prev_pinned: BTreeSet<TrackId> = self
            .tracks
            .iter()
            .filter(|(_, n)| n.flags.pinned)
            .map(|(id, _)| *id)
            .collect();

        let mut next_hidden = BTreeSet::new();
        if let Some(rule) = &preset.filter_rule {
            let mut matched_ids = BTreeSet::new();
            for (tid, node) in &self.tracks {
                if rule.matches(node) {
                    matched_ids.insert(*tid);
                }
            }
            if preset.show_parent_context_for_matches {
                let mut ancestors_to_show = BTreeSet::new();
                for tid in &matched_ids {
                    if let Ok(ancs) = self.ancestors_of(*tid) {
                        ancestors_to_show.extend(ancs);
                    }
                }
                matched_ids.extend(ancestors_to_show);
            }
            for tid in self.tracks.keys() {
                if !matched_ids.contains(tid) {
                    next_hidden.insert(*tid);
                }
            }
        }
        for tid in &preset.explicit_hidden {
            if self.tracks.contains_key(tid) {
                next_hidden.insert(*tid);
            }
        }
        for tid in &preset.explicit_visible {
            next_hidden.remove(tid);
        }

        self.push_visibility_undo();
        self.hidden_tracks = next_hidden.clone();
        let mut collapse_changed = BTreeMap::new();
        for (fid, new_state) in &preset.folder_collapse_overrides {
            if let Some(node) = self.tracks.get_mut(fid)
                && node.kind.can_contain_children()
            {
                let old_state = prev_collapse
                    .get(fid)
                    .copied()
                    .unwrap_or(node.collapse_state);
                if old_state != *new_state {
                    collapse_changed.insert(*fid, (old_state, *new_state));
                }
                node.collapse_state = *new_state;
            }
        }
        let mut next_pinned = BTreeSet::new();
        for (tid, node) in &mut self.tracks {
            let should_pin = preset.pinned_tracks.contains(tid);
            node.flags.pinned = should_pin;
            if should_pin {
                next_pinned.insert(*tid);
            }
        }
        self.active_preset = Some(preset_id);
        self.bump_revision();

        let newly_hidden = next_hidden.difference(&prev_hidden).copied().collect();
        let newly_shown = prev_hidden.difference(&next_hidden).copied().collect();
        let pin_added = next_pinned.difference(&prev_pinned).copied().collect();
        let pin_removed = prev_pinned.difference(&next_pinned).copied().collect();

        Ok(VisibilityDiff {
            newly_hidden,
            newly_shown,
            collapse_changed,
            pin_added,
            pin_removed,
        })
    }

    pub fn diff_presets(
        &self,
        from_id: PresetId,
        to_id: PresetId,
    ) -> Result<VisibilityDiff, FolderBusError> {
        let Some(from_p) = self.presets.get(&from_id) else {
            return Err(FolderBusError::NotFound(format!(
                "源可见性预设 {} 不存在",
                from_id.0
            )));
        };
        let Some(to_p) = self.presets.get(&to_id) else {
            return Err(FolderBusError::NotFound(format!(
                "目标可见性预设 {} 不存在",
                to_id.0
            )));
        };
        let mut collapse_changed = BTreeMap::new();
        let mut all_folders = BTreeSet::new();
        all_folders.extend(from_p.folder_collapse_overrides.keys().copied());
        all_folders.extend(to_p.folder_collapse_overrides.keys().copied());
        for fid in all_folders {
            let a = from_p
                .folder_collapse_overrides
                .get(&fid)
                .copied()
                .unwrap_or(CollapseState::Expanded);
            let b = to_p
                .folder_collapse_overrides
                .get(&fid)
                .copied()
                .unwrap_or(CollapseState::Expanded);
            if a != b {
                collapse_changed.insert(fid, (a, b));
            }
        }
        Ok(VisibilityDiff {
            newly_hidden: to_p
                .explicit_hidden
                .difference(&from_p.explicit_hidden)
                .copied()
                .collect(),
            newly_shown: from_p
                .explicit_hidden
                .difference(&to_p.explicit_hidden)
                .copied()
                .collect(),
            collapse_changed,
            pin_added: to_p
                .pinned_tracks
                .difference(&from_p.pinned_tracks)
                .copied()
                .collect(),
            pin_removed: from_p
                .pinned_tracks
                .difference(&to_p.pinned_tracks)
                .copied()
                .collect(),
        })
    }

    pub fn register_link_group(&mut self, group: LinkGroupSpec) -> Result<(), FolderBusError> {
        if self.link_groups.contains_key(&group.id) {
            return Err(FolderBusError::DuplicateId(format!(
                "联动编辑组 {} 已存在",
                group.id.0
            )));
        }
        for tid in &group.members {
            if !self.tracks.contains_key(tid) {
                return Err(FolderBusError::NotFound(format!(
                    "联动编辑组引用的轨道 {} 不存在",
                    tid.0
                )));
            }
        }
        for tid in &group.members {
            if let Some(node) = self.tracks.get_mut(tid) {
                node.link_groups.insert(group.id);
            }
        }
        self.link_groups.insert(group.id, group);
        self.bump_revision();
        Ok(())
    }

    pub fn plan_linked_edit(
        &self,
        source_track: TrackId,
        command: LinkedEditCommand,
        scope: LinkPropagationScope,
        conflict_policy: LinkConflictPolicy,
    ) -> Result<LinkedEditPlan, FolderBusError> {
        if !self.tracks.contains_key(&source_track) {
            return Err(FolderBusError::NotFound(format!(
                "源轨道 {} 不存在",
                source_track.0
            )));
        }
        let attr = command.attribute();
        let mut targets = BTreeSet::new();
        match scope {
            LinkPropagationScope::DirectChildren => {
                targets.insert(source_track);
                targets.extend(self.direct_children_of(Some(source_track)));
            }
            LinkPropagationScope::AllDescendants => {
                targets.extend(self.descendants_of(source_track));
            }
            LinkPropagationScope::FolderAndDescendants => {
                targets.insert(source_track);
                targets.extend(self.descendants_of(source_track));
            }
            LinkPropagationScope::LinkGroupPeers => {
                targets.insert(source_track);
                if let Some(node) = self.tracks.get(&source_track) {
                    for gid in &node.link_groups {
                        if let Some(group) = self.link_groups.get(gid)
                            && group.enabled
                            && group.linked_attributes.contains(&attr)
                        {
                            targets.extend(group.members.iter().copied());
                        }
                    }
                }
            }
        }

        let mut steps = Vec::new();
        let mut blocked_by_lock = BTreeSet::new();
        for tid in targets {
            let Some(node) = self.tracks.get(&tid) else {
                continue;
            };
            if matches!(command, LinkedEditCommand::SetCollapsed(_))
                && !node.kind.can_contain_children()
            {
                steps.push(LinkedEditStep {
                    track_id: tid,
                    command,
                    will_apply: false,
                    reason: "非文件夹编组轨，跳过折叠属性".to_string(),
                });
                continue;
            }
            let is_lock_cmd = matches!(command, LinkedEditCommand::SetLock(_));
            if node.flags.locked && !is_lock_cmd {
                match conflict_policy {
                    LinkConflictPolicy::GroupOverridesMember => {
                        steps.push(LinkedEditStep {
                            track_id: tid,
                            command,
                            will_apply: true,
                            reason: "编组策略强制覆盖已锁定轨道".to_string(),
                        });
                    }
                    LinkConflictPolicy::MemberLockedBlocksGroup => {
                        blocked_by_lock.insert(tid);
                        steps.push(LinkedEditStep {
                            track_id: tid,
                            command,
                            will_apply: false,
                            reason: "目标轨道已锁定，阻断整组联动".to_string(),
                        });
                    }
                    LinkConflictPolicy::PartialApplySkipLocked => {
                        steps.push(LinkedEditStep {
                            track_id: tid,
                            command,
                            will_apply: false,
                            reason: "目标轨道已锁定，部分应用时跳过".to_string(),
                        });
                    }
                }
            } else {
                steps.push(LinkedEditStep {
                    track_id: tid,
                    command,
                    will_apply: true,
                    reason: "允许执行联动编辑".to_string(),
                });
            }
        }

        Ok(LinkedEditPlan {
            source_track,
            command,
            scope,
            conflict_policy,
            steps,
            blocked_by_lock,
        })
    }

    pub fn execute_linked_edit(
        &mut self,
        plan: &LinkedEditPlan,
    ) -> Result<LinkedEditOutcome, FolderBusError> {
        if matches!(
            plan.conflict_policy,
            LinkConflictPolicy::MemberLockedBlocksGroup
        ) && !plan.blocked_by_lock.is_empty()
        {
            return Err(FolderBusError::StateConflict(format!(
                "存在 {} 条已锁定轨道，整组联动已阻断",
                plan.blocked_by_lock.len()
            )));
        }
        let mut applied_tracks = BTreeSet::new();
        let mut skipped_tracks = BTreeMap::new();
        let needs_vis_undo = matches!(
            plan.command,
            LinkedEditCommand::SetVisibility(_) | LinkedEditCommand::SetCollapsed(_)
        );
        if needs_vis_undo {
            self.push_visibility_undo();
        }
        let rev = self.bump_revision();
        for step in &plan.steps {
            if !step.will_apply {
                skipped_tracks.insert(step.track_id, step.reason.clone());
                continue;
            }
            if !self.tracks.contains_key(&step.track_id) {
                skipped_tracks.insert(step.track_id, "目标轨道已不存在".to_string());
                continue;
            }
            match step.command {
                LinkedEditCommand::SetMute(val) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.flags.muted = val;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetSolo(val) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.flags.soloed = val;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetRecordArm(val) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.flags.record_armed = val;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetLock(val) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.flags.locked = val;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetCollapsed(state) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id)
                        && n.kind.can_contain_children()
                    {
                        n.collapse_state = state;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetColor(color) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.color = color;
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetHeightPx(px) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.height.current_px = n.height.clamped(px);
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetVisibility(visible) => {
                    if visible {
                        self.hidden_tracks.remove(&step.track_id);
                    } else {
                        self.hidden_tracks.insert(step.track_id);
                    }
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.revision = rev;
                    }
                }
                LinkedEditCommand::SetInputMonitoring(val) => {
                    if let Some(n) = self.tracks.get_mut(&step.track_id) {
                        n.flags.input_monitoring = val;
                        n.revision = rev;
                    }
                }
            }
            applied_tracks.insert(step.track_id);
        }
        Ok(LinkedEditOutcome {
            applied_tracks,
            skipped_tracks,
            new_revision: rev,
        })
    }

    pub fn audit_hierarchy(&self) -> HierarchyAuditReport {
        let mut findings = Vec::new();
        let mut total_folders = 0usize;
        let mut visible_tracks = 0usize;
        let mut hidden_tracks = 0usize;
        let mut max_depth_observed = 0usize;

        for (id, node) in &self.tracks {
            if node.kind.can_contain_children() {
                total_folders = total_folders.saturating_add(1);
                if self.direct_children_of(Some(*id)).is_empty() {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Info,
                        track_id: Some(*id),
                        code: "EMPTY_FOLDER".to_string(),
                        message: format!("文件夹编组轨 {} 当前为空", id.0),
                    });
                }
            }
            match self.depth_of(*id) {
                Ok(d) => {
                    if d > max_depth_observed {
                        max_depth_observed = d;
                    }
                    if d > self.policy.max_nesting_depth {
                        findings.push(AuditFinding {
                            severity: AuditSeverity::Error,
                            track_id: Some(*id),
                            code: "DEPTH_EXCEEDED".to_string(),
                            message: format!(
                                "轨道 {} 嵌套深度 {} 超出上限 {}",
                                id.0, d, self.policy.max_nesting_depth
                            ),
                        });
                    }
                }
                Err(err) => {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Error,
                        track_id: Some(*id),
                        code: "CYCLE".to_string(),
                        message: err.to_string(),
                    });
                }
            }
            if let Some(pid) = node.parent_folder {
                match self.tracks.get(&pid) {
                    None => findings.push(AuditFinding {
                        severity: AuditSeverity::Error,
                        track_id: Some(*id),
                        code: "ORPHAN_PARENT".to_string(),
                        message: format!("轨道 {} 指向不存在的父文件夹 {}", id.0, pid.0),
                    }),
                    Some(parent) => {
                        if !parent.kind.can_contain_children() {
                            findings.push(AuditFinding {
                                severity: AuditSeverity::Error,
                                track_id: Some(*id),
                                code: "INVALID_PARENT_KIND".to_string(),
                                message: format!(
                                    "轨道 {} 的父节点 {} 不是文件夹编组轨",
                                    id.0, pid.0
                                ),
                            });
                        }
                    }
                }
            }
            if let Some(target) = node.bus_routing_target
                && !self.tracks.contains_key(&target)
            {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    track_id: Some(*id),
                    code: "BROKEN_BUS_ROUTE".to_string(),
                    message: format!("轨道 {} 的总线路由目标 {} 不存在", id.0, target.0),
                });
            }
            match self.effective_visibility_mode(*id) {
                Ok(VisibilityMode::Visible) => {
                    visible_tracks = visible_tracks.saturating_add(1);
                }
                Ok(_) => {
                    hidden_tracks = hidden_tracks.saturating_add(1);
                    if node.flags.record_armed {
                        findings.push(AuditFinding {
                            severity: AuditSeverity::Warning,
                            track_id: Some(*id),
                            code: "HIDDEN_ARMED_TRACK".to_string(),
                            message: format!("轨道 {} 处于隐藏或折叠状态但已开启录音预备", id.0),
                        });
                    }
                    if node.flags.soloed {
                        findings.push(AuditFinding {
                            severity: AuditSeverity::Warning,
                            track_id: Some(*id),
                            code: "HIDDEN_SOLOED_TRACK".to_string(),
                            message: format!("轨道 {} 处于隐藏或折叠状态但仍处于独奏状态", id.0),
                        });
                    }
                }
                Err(_) => {}
            }
        }

        HierarchyAuditReport {
            total_tracks: self.tracks.len(),
            total_folders,
            visible_tracks,
            hidden_tracks,
            max_depth_observed,
            findings,
            checksum: self.compute_checksum(),
        }
    }

    pub fn compute_checksum(&self) -> u64 {
        let payload = self.encode_body_text();
        fnv1a_64(payload.as_bytes())
    }

    fn encode_body_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "POLICY|{}|{}|{}|{}|{}|{}",
            self.policy.max_nesting_depth,
            self.policy.max_tracks,
            bool_code(self.policy.allow_folder_in_folder),
            bool_code(self.policy.allow_master_as_child),
            bool_code(self.policy.auto_collapse_empty_folders),
            bool_code(self.policy.summary_lane_when_collapsed),
        ));
        lines.push(format!("REV|{}", self.workspace_revision.0));
        for node in self.tracks.values() {
            let parent_s = node
                .parent_folder
                .map(|p| p.0.to_string())
                .unwrap_or_else(|| "-".to_string());
            let bus_s = node
                .bus_routing_target
                .map(|b| b.0.to_string())
                .unwrap_or_else(|| "-".to_string());
            let hidden_flag = bool_code(self.hidden_tracks.contains(&node.id));
            let tags_s = node
                .tags
                .iter()
                .map(|t| escape_field(t))
                .collect::<Vec<String>>()
                .join(",");
            lines.push(format!(
                "TRACK|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                node.id.0,
                escape_field(&node.name),
                node.kind.code(),
                parent_s,
                node.order_index,
                node.color.code(),
                node.flags.encode_bits(),
                node.collapse_state.code(),
                node.height.min_px,
                node.height.default_px,
                node.height.collapsed_px,
                node.height.current_px,
                node.height.summary_lane_px,
                bus_s,
                node.clip_count,
                node.automation_lane_count,
                hidden_flag,
                tags_s,
            ));
        }
        lines.join("\n")
    }

    pub fn encode_snapshot_text(&self) -> String {
        let body = self.encode_body_text();
        let sum = fnv1a_64(body.as_bytes());
        format!("TRACK_FOLDER_BUS_V1\n{}\nCHECKSUM|{:016x}", body, sum)
    }

    pub fn decode_snapshot_text(text: &str) -> Result<Self, FolderBusError> {
        let mut lines: Vec<&str> = text.lines().collect();
        if lines.len() < 3 {
            return Err(FolderBusError::CodecError(
                "快照文本行数不足，无法解码".to_string(),
            ));
        }
        let header = lines.remove(0);
        if header != "TRACK_FOLDER_BUS_V1" {
            return Err(FolderBusError::CodecError(format!(
                "快照头标识无效：{}",
                header
            )));
        }
        let footer = lines
            .pop()
            .ok_or_else(|| FolderBusError::CodecError("快照缺少校验行".to_string()))?;
        let Some(hex_sum) = footer.strip_prefix("CHECKSUM|") else {
            return Err(FolderBusError::CodecError("快照校验行格式错误".to_string()));
        };
        let expected_sum = u64::from_str_radix(hex_sum, 16).map_err(|_| {
            FolderBusError::CodecError("快照校验和不是合法的十六进制数".to_string())
        })?;
        let body = lines.join("\n");
        let actual_sum = fnv1a_64(body.as_bytes());
        if expected_sum != actual_sum {
            return Err(FolderBusError::ChecksumMismatch(format!(
                "期望 {:016x}，实际 {:016x}",
                expected_sum, actual_sum
            )));
        }

        let mut policy = HierarchyPolicy::standard();
        let mut rev = RevisionId(1);
        let mut pending_tracks = Vec::new();
        let mut hidden = BTreeSet::new();

        for line in lines {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.is_empty() {
                continue;
            }
            match parts[0] {
                "POLICY" => {
                    if parts.len() != 7 {
                        return Err(FolderBusError::CodecError(
                            "POLICY 记录字段数量错误".to_string(),
                        ));
                    }
                    policy = HierarchyPolicy {
                        max_nesting_depth: parse_usize(parts[1], "max_nesting_depth")?,
                        max_tracks: parse_usize(parts[2], "max_tracks")?,
                        allow_folder_in_folder: parse_bool(parts[3])?,
                        allow_master_as_child: parse_bool(parts[4])?,
                        auto_collapse_empty_folders: parse_bool(parts[5])?,
                        summary_lane_when_collapsed: parse_bool(parts[6])?,
                    };
                    policy.validate()?;
                }
                "REV" => {
                    if parts.len() != 2 {
                        return Err(FolderBusError::CodecError(
                            "REV 记录字段数量错误".to_string(),
                        ));
                    }
                    rev = RevisionId(parse_u64(parts[1], "revision")?);
                }
                "TRACK" => {
                    if parts.len() != 19 {
                        return Err(FolderBusError::CodecError(format!(
                            "TRACK 记录字段数量错误：{}",
                            parts.len()
                        )));
                    }
                    let id = TrackId(parse_u64(parts[1], "track_id")?);
                    let name = unescape_field(parts[2])?;
                    let kind = TrackKind::from_code(parts[3])?;
                    let parent_folder = if parts[4] == "-" {
                        None
                    } else {
                        Some(TrackId(parse_u64(parts[4], "parent_folder")?))
                    };
                    let order_index = parse_u32(parts[5], "order_index")?;
                    let color = TrackColorTag::from_code(parts[6])?;
                    let flag_bits = parse_u16(parts[7], "flags")?;
                    let flags = TrackFlags::decode_bits(flag_bits)?;
                    let collapse_state = CollapseState::from_code(parts[8])?;
                    let height = TrackHeightSpec {
                        min_px: parse_u32(parts[9], "min_px")?,
                        default_px: parse_u32(parts[10], "default_px")?,
                        collapsed_px: parse_u32(parts[11], "collapsed_px")?,
                        current_px: parse_u32(parts[12], "current_px")?,
                        summary_lane_px: parse_u32(parts[13], "summary_lane_px")?,
                    };
                    height.validate()?;
                    let bus_routing_target = if parts[14] == "-" {
                        None
                    } else {
                        Some(TrackId(parse_u64(parts[14], "bus_routing_target")?))
                    };
                    let clip_count = parse_u32(parts[15], "clip_count")?;
                    let automation_lane_count = parse_u32(parts[16], "automation_lane_count")?;
                    let is_hidden = parse_bool(parts[17])?;
                    let mut tags = BTreeSet::new();
                    if !parts[18].is_empty() {
                        for raw_tag in parts[18].split(',') {
                            tags.insert(unescape_field(raw_tag)?);
                        }
                    }
                    if is_hidden {
                        hidden.insert(id);
                    }
                    pending_tracks.push(TrackNode {
                        id,
                        name,
                        kind,
                        parent_folder,
                        order_index,
                        color,
                        flags,
                        collapse_state,
                        height,
                        bus_routing_target,
                        link_groups: BTreeSet::new(),
                        tags,
                        clip_count,
                        automation_lane_count,
                        revision: rev,
                    });
                }
                other => {
                    return Err(FolderBusError::CodecError(format!(
                        "未知快照记录类型：{}",
                        other
                    )));
                }
            }
        }

        let mut ws = Self::new(policy)?;
        ws.hidden_tracks = hidden;
        ws.workspace_revision = rev;
        for node in pending_tracks {
            if ws.tracks.contains_key(&node.id) {
                return Err(FolderBusError::DuplicateId(format!(
                    "快照中存在重复轨道标识：{}",
                    node.id.0
                )));
            }
            ws.tracks.insert(node.id, node);
        }
        let audit = ws.audit_hierarchy();
        if audit.has_errors() {
            return Err(FolderBusError::ConstraintViolation(
                "解码后的快照未通过层级完整性校验".to_string(),
            ));
        }
        Ok(ws)
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn bool_code(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn parse_bool(s: &str) -> Result<bool, FolderBusError> {
    match s {
        "1" => Ok(true),
        "0" => Ok(false),
        other => Err(FolderBusError::CodecError(format!(
            "布尔字段值非法：{}",
            other
        ))),
    }
}

fn parse_u64(s: &str, field: &str) -> Result<u64, FolderBusError> {
    s.parse::<u64>()
        .map_err(|_| FolderBusError::CodecError(format!("字段 {} 无法解析为整数", field)))
}

fn parse_u32(s: &str, field: &str) -> Result<u32, FolderBusError> {
    s.parse::<u32>()
        .map_err(|_| FolderBusError::CodecError(format!("字段 {} 无法解析为整数", field)))
}

fn parse_u16(s: &str, field: &str) -> Result<u16, FolderBusError> {
    s.parse::<u16>()
        .map_err(|_| FolderBusError::CodecError(format!("字段 {} 无法解析为整数", field)))
}

fn parse_usize(s: &str, field: &str) -> Result<usize, FolderBusError> {
    s.parse::<usize>()
        .map_err(|_| FolderBusError::CodecError(format!("字段 {} 无法解析为长度值", field)))
}

fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '|' => out.push_str("%7C"),
            ',' => out.push_str("%2C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(s: &str) -> Result<String, FolderBusError> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let h1 = chars
                .next()
                .ok_or_else(|| FolderBusError::CodecError("转义序列不完整".to_string()))?;
            let h2 = chars
                .next()
                .ok_or_else(|| FolderBusError::CodecError("转义序列不完整".to_string()))?;
            let code = format!("{}{}", h1, h2);
            match code.as_str() {
                "25" => out.push('%'),
                "7C" => out.push('|'),
                "2C" => out.push(','),
                "0A" => out.push('\n'),
                "0D" => out.push('\r'),
                other => {
                    return Err(FolderBusError::CodecError(format!(
                        "未知转义序列：%{}",
                        other
                    )));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
