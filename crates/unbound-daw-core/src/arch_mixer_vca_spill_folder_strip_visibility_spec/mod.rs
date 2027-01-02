use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StripId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VcaGroupId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FolderId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StripKind {
    Audio,
    Instrument,
    Midi,
    AuxBus,
    Folder,
    VcaMaster,
    MasterOut,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockZone {
    LeftPinned,
    MainScroll,
    RightPinned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpillMode {
    Off,
    ExclusiveSingle(VcaGroupId),
    MultiOverlay,
    InPlaceExpand,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpillMemberPolicy {
    DirectMembersOnly,
    RecursiveNestedVca,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FolderVisibilityRule {
    RespectFolderFold,
    AutoExpandSpilledMembers,
    ExpandContainingFolders,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HideReason {
    UserExplicitHidden,
    FolderCollapsed(FolderId),
    StripKindFiltered(StripKind),
    ExcludedByVcaSpill,
    SearchFilterMismatch,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VisibilityOrigin {
    NormalVisible,
    PinnedOverride,
    VcaSpillMaster,
    VcaSpillMember,
    SpillAutoRevealedFromFolder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripDescriptor {
    pub id: StripId,
    pub name: String,
    pub kind: StripKind,
    pub order_index: u32,
    pub parent_folder: Option<FolderId>,
    pub owned_folder: Option<FolderId>,
    pub owned_vca: Option<VcaGroupId>,
    pub dock_zone: DockZone,
    pub explicit_hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcaGroupSpec {
    pub id: VcaGroupId,
    pub master_strip: StripId,
    pub member_strips: BTreeSet<StripId>,
    pub nested_vcas: BTreeSet<VcaGroupId>,
    pub spill_priority: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderNodeSpec {
    pub id: FolderId,
    pub header_strip: StripId,
    pub parent_folder: Option<FolderId>,
    pub collapsed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibilityFilter {
    pub allowed_kinds: BTreeSet<StripKind>,
    pub hide_explicitly_hidden: bool,
    pub name_contains: Option<String>,
    pub preserve_pinned_in_spill: bool,
    pub preserve_master_in_spill: bool,
}

impl Default for VisibilityFilter {
    fn default() -> Self {
        Self {
            allowed_kinds: BTreeSet::new(),
            hide_explicitly_hidden: true,
            name_contains: None,
            preserve_pinned_in_spill: true,
            preserve_master_in_spill: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpillConfig {
    pub member_policy: SpillMemberPolicy,
    pub folder_rule: FolderVisibilityRule,
    pub max_nested_vca_depth: usize,
    pub max_folder_depth: usize,
    pub max_active_spill_groups: usize,
    pub max_visible_bank_width: usize,
}

impl Default for SpillConfig {
    fn default() -> Self {
        Self {
            member_policy: SpillMemberPolicy::RecursiveNestedVca,
            folder_rule: FolderVisibilityRule::ExpandContainingFolders,
            max_nested_vca_depth: 8,
            max_folder_depth: 16,
            max_active_spill_groups: 8,
            max_visible_bank_width: 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixerSpillVisibilityError {
    EmptyStripName {
        strip_id: StripId,
    },
    DuplicateStripId(StripId),
    DuplicateVcaGroupId(VcaGroupId),
    DuplicateFolderId(FolderId),
    StripNotFound(StripId),
    VcaGroupNotFound(VcaGroupId),
    FolderNotFound(FolderId),
    InvalidVcaMasterStrip {
        vca_id: VcaGroupId,
        strip_id: StripId,
    },
    InvalidFolderHeaderStrip {
        folder_id: FolderId,
        strip_id: StripId,
    },
    FolderCycleDetected {
        folder_id: FolderId,
    },
    FolderDepthExceeded {
        folder_id: FolderId,
        depth: usize,
        limit: usize,
    },
    VcaCycleDetected {
        vca_id: VcaGroupId,
    },
    VcaNestingDepthExceeded {
        vca_id: VcaGroupId,
        depth: usize,
        limit: usize,
    },
    ActiveSpillLimitExceeded {
        current: usize,
        limit: usize,
    },
    InvalidBankOffset {
        offset: usize,
        total_visible: usize,
    },
    InvalidConfig {
        detail: String,
    },
    EmptySnapshotStack,
}

impl fmt::Display for MixerSpillVisibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyStripName { strip_id } => {
                write!(f, "通道条 {} 的名称不能为空", strip_id.0)
            }
            Self::DuplicateStripId(id) => {
                write!(f, "通道条标识 {} 重复注册", id.0)
            }
            Self::DuplicateVcaGroupId(id) => {
                write!(f, "VCA 编组标识 {} 重复注册", id.0)
            }
            Self::DuplicateFolderId(id) => {
                write!(f, "文件夹轨道标识 {} 重复注册", id.0)
            }
            Self::StripNotFound(id) => {
                write!(f, "未找到标识为 {} 的通道条", id.0)
            }
            Self::VcaGroupNotFound(id) => {
                write!(f, "未找到标识为 {} 的 VCA 编组", id.0)
            }
            Self::FolderNotFound(id) => {
                write!(f, "未找到标识为 {} 的文件夹轨道", id.0)
            }
            Self::InvalidVcaMasterStrip { vca_id, strip_id } => {
                write!(
                    f,
                    "VCA 编组 {} 的主控通道条 {} 类型不合法或归属不匹配",
                    vca_id.0, strip_id.0
                )
            }
            Self::InvalidFolderHeaderStrip {
                folder_id,
                strip_id,
            } => {
                write!(
                    f,
                    "文件夹轨道 {} 的头通道条 {} 类型不合法或归属不匹配",
                    folder_id.0, strip_id.0
                )
            }
            Self::FolderCycleDetected { folder_id } => {
                write!(f, "文件夹轨道 {} 存在循环嵌套关系", folder_id.0)
            }
            Self::FolderDepthExceeded {
                folder_id,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "文件夹轨道 {} 嵌套层级 {} 超过上限 {}",
                    folder_id.0, depth, limit
                )
            }
            Self::VcaCycleDetected { vca_id } => {
                write!(f, "VCA 编组 {} 存在循环嵌套引用", vca_id.0)
            }
            Self::VcaNestingDepthExceeded {
                vca_id,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "VCA 编组 {} 嵌套层级 {} 超过上限 {}",
                    vca_id.0, depth, limit
                )
            }
            Self::ActiveSpillLimitExceeded { current, limit } => {
                write!(f, "同时展开的 VCA 编组数量 {} 超过上限 {}", current, limit)
            }
            Self::InvalidBankOffset {
                offset,
                total_visible,
            } => {
                write!(
                    f,
                    "推子库偏移量 {} 超出当前可滚动通道数量 {}",
                    offset, total_visible
                )
            }
            Self::InvalidConfig { detail } => {
                write!(f, "控台可见性配置无效：{}", detail)
            }
            Self::EmptySnapshotStack => {
                write!(f, "当前没有可恢复的可见性快照")
            }
        }
    }
}

impl Error for MixerSpillVisibilityError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripVisibilityEntry {
    pub strip_id: StripId,
    pub dock_zone: DockZone,
    pub visible: bool,
    pub origin: Option<VisibilityOrigin>,
    pub hide_reasons: Vec<HideReason>,
    pub effective_folder_depth: usize,
    pub temporarily_expanded: bool,
    pub matched_vca_groups: BTreeSet<VcaGroupId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibilityProjection {
    pub revision: u64,
    pub spill_mode: SpillMode,
    pub active_vca_groups: BTreeSet<VcaGroupId>,
    pub left_pinned_visible: Vec<StripId>,
    pub main_scroll_visible: Vec<StripId>,
    pub right_pinned_visible: Vec<StripId>,
    pub all_visible_ordered: Vec<StripId>,
    pub entries: BTreeMap<StripId, StripVisibilityEntry>,
    pub temporarily_expanded_folders: BTreeSet<FolderId>,
    pub hidden_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceBankWindow {
    pub bank_offset: usize,
    pub bank_width: usize,
    pub total_scrollable: usize,
    pub mapped_strips: Vec<StripId>,
    pub has_prev_bank: bool,
    pub has_next_bank: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisibilitySnapshot {
    pub spill_mode: SpillMode,
    pub active_vca_groups: BTreeSet<VcaGroupId>,
    pub folder_collapsed_state: BTreeMap<FolderId, bool>,
    pub explicit_hidden_state: BTreeMap<StripId, bool>,
    pub bank_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixerSpillAction {
    ToggleVcaSpillExclusive(VcaGroupId),
    EnterVcaSpillOverlay(VcaGroupId),
    ExitVcaSpillOverlay(VcaGroupId),
    SetInPlaceVcaSpill(BTreeSet<VcaGroupId>),
    ClearAllSpill {
        restore_snapshot: bool,
    },
    SetFolderCollapsed {
        folder_id: FolderId,
        collapsed: bool,
    },
    ToggleFolderCollapsed(FolderId),
    SetStripExplicitHidden {
        strip_id: StripId,
        hidden: bool,
    },
    SetStripDockZone {
        strip_id: StripId,
        zone: DockZone,
    },
    UpdateFilter(VisibilityFilter),
    SetBankOffset(usize),
    NudgeBank {
        delta: isize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionAudit {
    pub previous_revision: u64,
    pub next_revision: u64,
    pub visibility_delta_shown: Vec<StripId>,
    pub visibility_delta_hidden: Vec<StripId>,
    pub snapshot_pushed: bool,
    pub snapshot_restored: bool,
}

#[derive(Clone, Debug)]
pub struct MixerVcaSpillVisibilityMachine {
    config: SpillConfig,
    filter: VisibilityFilter,
    strips: BTreeMap<StripId, StripDescriptor>,
    folders: BTreeMap<FolderId, FolderNodeSpec>,
    vca_groups: BTreeMap<VcaGroupId, VcaGroupSpec>,
    spill_mode: SpillMode,
    active_vca_groups: BTreeSet<VcaGroupId>,
    snapshots: Vec<VisibilitySnapshot>,
    bank_offset: usize,
    revision: u64,
}

impl MixerVcaSpillVisibilityMachine {
    pub fn new(config: SpillConfig) -> Result<Self, MixerSpillVisibilityError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            filter: VisibilityFilter::default(),
            strips: BTreeMap::new(),
            folders: BTreeMap::new(),
            vca_groups: BTreeMap::new(),
            spill_mode: SpillMode::Off,
            active_vca_groups: BTreeSet::new(),
            snapshots: Vec::new(),
            bank_offset: 0,
            revision: 0,
        })
    }

    pub fn config(&self) -> &SpillConfig {
        &self.config
    }

    pub fn filter(&self) -> &VisibilityFilter {
        &self.filter
    }

    pub fn spill_mode(&self) -> &SpillMode {
        &self.spill_mode
    }

    pub fn active_vca_groups(&self) -> &BTreeSet<VcaGroupId> {
        &self.active_vca_groups
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn snapshot_depth(&self) -> usize {
        self.snapshots.len()
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn register_strip(
        &mut self,
        descriptor: StripDescriptor,
    ) -> Result<(), MixerSpillVisibilityError> {
        if descriptor.name.trim().is_empty() {
            return Err(MixerSpillVisibilityError::EmptyStripName {
                strip_id: descriptor.id,
            });
        }
        if self.strips.contains_key(&descriptor.id) {
            return Err(MixerSpillVisibilityError::DuplicateStripId(descriptor.id));
        }
        self.strips.insert(descriptor.id, descriptor);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_folder(
        &mut self,
        folder: FolderNodeSpec,
    ) -> Result<(), MixerSpillVisibilityError> {
        if self.folders.contains_key(&folder.id) {
            return Err(MixerSpillVisibilityError::DuplicateFolderId(folder.id));
        }
        let header = self.strips.get(&folder.header_strip).ok_or(
            MixerSpillVisibilityError::StripNotFound(folder.header_strip),
        )?;
        if header.kind != StripKind::Folder || header.owned_folder != Some(folder.id) {
            return Err(MixerSpillVisibilityError::InvalidFolderHeaderStrip {
                folder_id: folder.id,
                strip_id: folder.header_strip,
            });
        }
        let folder_id = folder.id;
        self.folders.insert(folder_id, folder);
        if let Err(err) = self.validate_all_folders() {
            self.folders.remove(&folder_id);
            return Err(err);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_vca_group(
        &mut self,
        vca: VcaGroupSpec,
    ) -> Result<(), MixerSpillVisibilityError> {
        if self.vca_groups.contains_key(&vca.id) {
            return Err(MixerSpillVisibilityError::DuplicateVcaGroupId(vca.id));
        }
        let master = self
            .strips
            .get(&vca.master_strip)
            .ok_or(MixerSpillVisibilityError::StripNotFound(vca.master_strip))?;
        if master.kind != StripKind::VcaMaster || master.owned_vca != Some(vca.id) {
            return Err(MixerSpillVisibilityError::InvalidVcaMasterStrip {
                vca_id: vca.id,
                strip_id: vca.master_strip,
            });
        }
        for member_id in &vca.member_strips {
            if !self.strips.contains_key(member_id) {
                return Err(MixerSpillVisibilityError::StripNotFound(*member_id));
            }
        }
        let vca_id = vca.id;
        self.vca_groups.insert(vca_id, vca);
        if let Err(err) = self.validate_vca_graph_for_existing() {
            self.vca_groups.remove(&vca_id);
            return Err(err);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn validate_topology(&self) -> Result<(), MixerSpillVisibilityError> {
        for strip in self.strips.values() {
            if let Some(folder_id) = strip.parent_folder {
                if !self.folders.contains_key(&folder_id) {
                    return Err(MixerSpillVisibilityError::FolderNotFound(folder_id));
                }
            }
        }
        self.validate_all_folders()?;
        for vca in self.vca_groups.values() {
            for nested_id in &vca.nested_vcas {
                if !self.vca_groups.contains_key(nested_id) {
                    return Err(MixerSpillVisibilityError::VcaGroupNotFound(*nested_id));
                }
            }
            for member_id in &vca.member_strips {
                if !self.strips.contains_key(member_id) {
                    return Err(MixerSpillVisibilityError::StripNotFound(*member_id));
                }
            }
        }
        self.validate_vca_graph_for_existing()?;
        Ok(())
    }

    pub fn folder_ancestors(
        &self,
        folder_id: FolderId,
    ) -> Result<Vec<FolderId>, MixerSpillVisibilityError> {
        if !self.folders.contains_key(&folder_id) {
            return Err(MixerSpillVisibilityError::FolderNotFound(folder_id));
        }
        let mut ancestors = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(folder_id);
        while let Some(fid) = current {
            if !visited.insert(fid) {
                return Err(MixerSpillVisibilityError::FolderCycleDetected { folder_id: fid });
            }
            let node = self
                .folders
                .get(&fid)
                .ok_or(MixerSpillVisibilityError::FolderNotFound(fid))?;
            ancestors.push(fid);
            if ancestors.len() > self.config.max_folder_depth {
                return Err(MixerSpillVisibilityError::FolderDepthExceeded {
                    folder_id: fid,
                    depth: ancestors.len(),
                    limit: self.config.max_folder_depth,
                });
            }
            current = node.parent_folder;
        }
        Ok(ancestors)
    }

    pub fn resolve_vca_members(
        &self,
        vca_id: VcaGroupId,
    ) -> Result<BTreeSet<StripId>, MixerSpillVisibilityError> {
        let root = self
            .vca_groups
            .get(&vca_id)
            .ok_or(MixerSpillVisibilityError::VcaGroupNotFound(vca_id))?;
        let mut members = BTreeSet::new();
        for strip_id in &root.member_strips {
            members.insert(*strip_id);
        }
        if self.config.member_policy == SpillMemberPolicy::DirectMembersOnly {
            return Ok(members);
        }
        let mut path = BTreeSet::new();
        path.insert(vca_id);
        self.collect_nested_vca_members(vca_id, 1, &mut path, &mut members)?;
        Ok(members)
    }

    pub fn apply_action(
        &mut self,
        action: MixerSpillAction,
    ) -> Result<TransitionAudit, MixerSpillVisibilityError> {
        self.validate_topology()?;
        let previous_revision = self.revision;
        let before_visible = self.visible_id_set()?;
        let mut snapshot_pushed = false;
        let mut snapshot_restored = false;

        match action {
            MixerSpillAction::ToggleVcaSpillExclusive(vca_id) => {
                if !self.vca_groups.contains_key(&vca_id) {
                    return Err(MixerSpillVisibilityError::VcaGroupNotFound(vca_id));
                }
                if self.spill_mode == SpillMode::ExclusiveSingle(vca_id) {
                    if let Some(snap) = self.snapshots.pop() {
                        self.restore_snapshot_data(snap);
                        snapshot_restored = true;
                    } else {
                        self.spill_mode = SpillMode::Off;
                        self.active_vca_groups.clear();
                    }
                } else {
                    if self.spill_mode == SpillMode::Off {
                        self.snapshots.push(self.capture_snapshot());
                        snapshot_pushed = true;
                    }
                    self.spill_mode = SpillMode::ExclusiveSingle(vca_id);
                    self.active_vca_groups.clear();
                    self.active_vca_groups.insert(vca_id);
                    self.bank_offset = 0;
                }
            }
            MixerSpillAction::EnterVcaSpillOverlay(vca_id) => {
                if !self.vca_groups.contains_key(&vca_id) {
                    return Err(MixerSpillVisibilityError::VcaGroupNotFound(vca_id));
                }
                let next_count = if self.active_vca_groups.contains(&vca_id) {
                    self.active_vca_groups.len()
                } else {
                    self.active_vca_groups.len() + 1
                };
                if next_count > self.config.max_active_spill_groups {
                    return Err(MixerSpillVisibilityError::ActiveSpillLimitExceeded {
                        current: next_count,
                        limit: self.config.max_active_spill_groups,
                    });
                }
                if self.spill_mode == SpillMode::Off {
                    self.snapshots.push(self.capture_snapshot());
                    snapshot_pushed = true;
                }
                self.spill_mode = SpillMode::MultiOverlay;
                self.active_vca_groups.insert(vca_id);
                self.bank_offset = 0;
            }
            MixerSpillAction::ExitVcaSpillOverlay(vca_id) => {
                if !self.vca_groups.contains_key(&vca_id) {
                    return Err(MixerSpillVisibilityError::VcaGroupNotFound(vca_id));
                }
                self.active_vca_groups.remove(&vca_id);
                if self.active_vca_groups.is_empty() {
                    if let Some(snap) = self.snapshots.pop() {
                        self.restore_snapshot_data(snap);
                        snapshot_restored = true;
                    } else {
                        self.spill_mode = SpillMode::Off;
                    }
                }
            }
            MixerSpillAction::SetInPlaceVcaSpill(group_ids) => {
                if group_ids.len() > self.config.max_active_spill_groups {
                    return Err(MixerSpillVisibilityError::ActiveSpillLimitExceeded {
                        current: group_ids.len(),
                        limit: self.config.max_active_spill_groups,
                    });
                }
                for gid in &group_ids {
                    if !self.vca_groups.contains_key(gid) {
                        return Err(MixerSpillVisibilityError::VcaGroupNotFound(*gid));
                    }
                }
                if group_ids.is_empty() {
                    if let Some(snap) = self.snapshots.pop() {
                        self.restore_snapshot_data(snap);
                        snapshot_restored = true;
                    } else {
                        self.spill_mode = SpillMode::Off;
                        self.active_vca_groups.clear();
                    }
                } else {
                    if self.spill_mode == SpillMode::Off {
                        self.snapshots.push(self.capture_snapshot());
                        snapshot_pushed = true;
                    }
                    self.spill_mode = SpillMode::InPlaceExpand;
                    self.active_vca_groups = group_ids;
                }
            }
            MixerSpillAction::ClearAllSpill { restore_snapshot } => {
                if restore_snapshot {
                    let snap = self
                        .snapshots
                        .pop()
                        .ok_or(MixerSpillVisibilityError::EmptySnapshotStack)?;
                    self.restore_snapshot_data(snap);
                    snapshot_restored = true;
                } else {
                    self.spill_mode = SpillMode::Off;
                    self.active_vca_groups.clear();
                    self.snapshots.clear();
                }
            }
            MixerSpillAction::SetFolderCollapsed {
                folder_id,
                collapsed,
            } => {
                let folder = self
                    .folders
                    .get_mut(&folder_id)
                    .ok_or(MixerSpillVisibilityError::FolderNotFound(folder_id))?;
                folder.collapsed = collapsed;
            }
            MixerSpillAction::ToggleFolderCollapsed(folder_id) => {
                let folder = self
                    .folders
                    .get_mut(&folder_id)
                    .ok_or(MixerSpillVisibilityError::FolderNotFound(folder_id))?;
                folder.collapsed = !folder.collapsed;
            }
            MixerSpillAction::SetStripExplicitHidden { strip_id, hidden } => {
                let strip = self
                    .strips
                    .get_mut(&strip_id)
                    .ok_or(MixerSpillVisibilityError::StripNotFound(strip_id))?;
                strip.explicit_hidden = hidden;
            }
            MixerSpillAction::SetStripDockZone { strip_id, zone } => {
                let strip = self
                    .strips
                    .get_mut(&strip_id)
                    .ok_or(MixerSpillVisibilityError::StripNotFound(strip_id))?;
                strip.dock_zone = zone;
            }
            MixerSpillAction::UpdateFilter(next_filter) => {
                self.filter = next_filter;
                self.bank_offset = 0;
            }
            MixerSpillAction::SetBankOffset(offset) => {
                let projection = self.project()?;
                let total = projection.main_scroll_visible.len();
                if total == 0 && offset > 0 {
                    return Err(MixerSpillVisibilityError::InvalidBankOffset {
                        offset,
                        total_visible: 0,
                    });
                }
                if total > 0 && offset >= total {
                    return Err(MixerSpillVisibilityError::InvalidBankOffset {
                        offset,
                        total_visible: total,
                    });
                }
                self.bank_offset = offset;
            }
            MixerSpillAction::NudgeBank { delta } => {
                let projection = self.project()?;
                let total = projection.main_scroll_visible.len();
                if total == 0 {
                    self.bank_offset = 0;
                } else {
                    let max_offset = total.saturating_sub(1);
                    let next = if delta >= 0 {
                        self.bank_offset
                            .saturating_add(delta as usize)
                            .min(max_offset)
                    } else {
                        self.bank_offset.saturating_sub(delta.unsigned_abs())
                    };
                    self.bank_offset = next;
                }
            }
        }

        self.revision = self.revision.saturating_add(1);
        let after_visible = self.visible_id_set()?;
        let mut visibility_delta_shown = Vec::new();
        let mut visibility_delta_hidden = Vec::new();
        for id in &after_visible {
            if !before_visible.contains(id) {
                visibility_delta_shown.push(*id);
            }
        }
        for id in &before_visible {
            if !after_visible.contains(id) {
                visibility_delta_hidden.push(*id);
            }
        }
        Ok(TransitionAudit {
            previous_revision,
            next_revision: self.revision,
            visibility_delta_shown,
            visibility_delta_hidden,
            snapshot_pushed,
            snapshot_restored,
        })
    }

    pub fn project(&self) -> Result<VisibilityProjection, MixerSpillVisibilityError> {
        self.validate_topology()?;

        let mut spill_masters = BTreeSet::new();
        let mut strip_to_active_vcas: BTreeMap<StripId, BTreeSet<VcaGroupId>> = BTreeMap::new();
        for vca_id in &self.active_vca_groups {
            let vca = self
                .vca_groups
                .get(vca_id)
                .ok_or(MixerSpillVisibilityError::VcaGroupNotFound(*vca_id))?;
            spill_masters.insert(vca.master_strip);
            strip_to_active_vcas
                .entry(vca.master_strip)
                .or_default()
                .insert(*vca_id);
            let members = self.resolve_vca_members(*vca_id)?;
            for member_id in members {
                strip_to_active_vcas
                    .entry(member_id)
                    .or_default()
                    .insert(*vca_id);
            }
        }

        let spill_is_restrictive = matches!(
            self.spill_mode,
            SpillMode::ExclusiveSingle(_) | SpillMode::MultiOverlay
        );
        let spill_is_active = self.spill_mode != SpillMode::Off;

        let mut temporarily_expanded_folders = BTreeSet::new();
        if spill_is_active
            && self.config.folder_rule == FolderVisibilityRule::ExpandContainingFolders
        {
            for strip_id in strip_to_active_vcas.keys() {
                if let Some(strip) = self.strips.get(strip_id) {
                    if let Some(parent_fid) = strip.parent_folder {
                        let ancestors = self.folder_ancestors(parent_fid)?;
                        for fid in ancestors {
                            if let Some(folder_node) = self.folders.get(&fid) {
                                if folder_node.collapsed {
                                    temporarily_expanded_folders.insert(fid);
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut ordered_strips: Vec<&StripDescriptor> = self.strips.values().collect();
        ordered_strips.sort_by_key(|s| (s.order_index, s.id));

        let mut entries = BTreeMap::new();
        let mut left_pinned_visible = Vec::new();
        let mut main_scroll_visible = Vec::new();
        let mut right_pinned_visible = Vec::new();
        let mut hidden_count = 0usize;

        for strip in ordered_strips {
            let mut hide_reasons = Vec::new();
            let matched_vca_groups = match strip_to_active_vcas.get(&strip.id) {
                Some(set) => set.clone(),
                None => BTreeSet::new(),
            };
            let is_spill_master = spill_masters.contains(&strip.id);
            let is_spill_hit = !matched_vca_groups.is_empty();
            let is_pinned = strip.dock_zone != DockZone::MainScroll;
            let is_master_out = strip.kind == StripKind::MasterOut;

            let mut effective_folder_depth = 0usize;
            let mut collapsed_ancestor = None;
            if let Some(parent_fid) = strip.parent_folder {
                let ancestors = self.folder_ancestors(parent_fid)?;
                effective_folder_depth = ancestors.len();
                for fid in ancestors {
                    if let Some(node) = self.folders.get(&fid) {
                        if node.collapsed && !temporarily_expanded_folders.contains(&fid) {
                            collapsed_ancestor = Some(fid);
                            break;
                        }
                    }
                }
            }

            let auto_revealed_from_folder = spill_is_active
                && is_spill_hit
                && collapsed_ancestor.is_some()
                && self.config.folder_rule == FolderVisibilityRule::AutoExpandSpilledMembers;

            let is_temp_expanded_header = strip
                .owned_folder
                .is_some_and(|fid| temporarily_expanded_folders.contains(&fid));

            if strip.explicit_hidden && self.filter.hide_explicitly_hidden && !is_spill_hit {
                hide_reasons.push(HideReason::UserExplicitHidden);
            }

            if let Some(fid) = collapsed_ancestor {
                if !auto_revealed_from_folder {
                    hide_reasons.push(HideReason::FolderCollapsed(fid));
                }
            }

            if !self.filter.allowed_kinds.is_empty()
                && !self.filter.allowed_kinds.contains(&strip.kind)
                && !is_spill_master
                && !(is_master_out && self.filter.preserve_master_in_spill)
            {
                hide_reasons.push(HideReason::StripKindFiltered(strip.kind));
            }

            if let Some(query) = &self.filter.name_contains {
                let trimmed = query.trim();
                if !trimmed.is_empty()
                    && !strip.name.to_lowercase().contains(&trimmed.to_lowercase())
                    && !is_spill_master
                {
                    hide_reasons.push(HideReason::SearchFilterMismatch);
                }
            }

            if spill_is_restrictive && !is_spill_hit && !is_temp_expanded_header {
                let preserve_by_pin = is_pinned && self.filter.preserve_pinned_in_spill;
                let preserve_by_master = is_master_out && self.filter.preserve_master_in_spill;
                if !preserve_by_pin && !preserve_by_master {
                    hide_reasons.push(HideReason::ExcludedByVcaSpill);
                }
            }

            let visible = hide_reasons.is_empty();
            let origin = if !visible {
                hidden_count += 1;
                None
            } else if is_spill_master {
                Some(VisibilityOrigin::VcaSpillMaster)
            } else if auto_revealed_from_folder {
                Some(VisibilityOrigin::SpillAutoRevealedFromFolder)
            } else if is_spill_hit {
                Some(VisibilityOrigin::VcaSpillMember)
            } else if spill_is_restrictive && (is_pinned || is_master_out) {
                Some(VisibilityOrigin::PinnedOverride)
            } else {
                Some(VisibilityOrigin::NormalVisible)
            };

            if visible {
                match strip.dock_zone {
                    DockZone::LeftPinned => left_pinned_visible.push(strip.id),
                    DockZone::MainScroll => main_scroll_visible.push(strip.id),
                    DockZone::RightPinned => right_pinned_visible.push(strip.id),
                }
            }

            entries.insert(
                strip.id,
                StripVisibilityEntry {
                    strip_id: strip.id,
                    dock_zone: strip.dock_zone,
                    visible,
                    origin,
                    hide_reasons,
                    effective_folder_depth,
                    temporarily_expanded: is_temp_expanded_header || auto_revealed_from_folder,
                    matched_vca_groups,
                },
            );
        }

        let mut all_visible_ordered = Vec::with_capacity(
            left_pinned_visible.len() + main_scroll_visible.len() + right_pinned_visible.len(),
        );
        all_visible_ordered.extend(left_pinned_visible.iter().copied());
        all_visible_ordered.extend(main_scroll_visible.iter().copied());
        all_visible_ordered.extend(right_pinned_visible.iter().copied());

        Ok(VisibilityProjection {
            revision: self.revision,
            spill_mode: self.spill_mode.clone(),
            active_vca_groups: self.active_vca_groups.clone(),
            left_pinned_visible,
            main_scroll_visible,
            right_pinned_visible,
            all_visible_ordered,
            entries,
            temporarily_expanded_folders,
            hidden_count,
        })
    }

    pub fn project_bank_window(&self) -> Result<SurfaceBankWindow, MixerSpillVisibilityError> {
        let projection = self.project()?;
        let total = projection.main_scroll_visible.len();
        let width = self.config.max_visible_bank_width;
        let clamped_offset = if total == 0 {
            0
        } else {
            self.bank_offset.min(total.saturating_sub(1))
        };
        let end = clamped_offset.saturating_add(width).min(total);
        let mapped_strips = if clamped_offset < end {
            projection.main_scroll_visible[clamped_offset..end].to_vec()
        } else {
            Vec::new()
        };
        Ok(SurfaceBankWindow {
            bank_offset: clamped_offset,
            bank_width: width,
            total_scrollable: total,
            mapped_strips,
            has_prev_bank: clamped_offset > 0,
            has_next_bank: end < total,
        })
    }

    fn visible_id_set(&self) -> Result<BTreeSet<StripId>, MixerSpillVisibilityError> {
        let projection = self.project()?;
        Ok(projection.all_visible_ordered.into_iter().collect())
    }

    fn capture_snapshot(&self) -> VisibilitySnapshot {
        let folder_collapsed_state = self
            .folders
            .iter()
            .map(|(id, node)| (*id, node.collapsed))
            .collect();
        let explicit_hidden_state = self
            .strips
            .iter()
            .map(|(id, strip)| (*id, strip.explicit_hidden))
            .collect();
        VisibilitySnapshot {
            spill_mode: self.spill_mode.clone(),
            active_vca_groups: self.active_vca_groups.clone(),
            folder_collapsed_state,
            explicit_hidden_state,
            bank_offset: self.bank_offset,
        }
    }

    fn restore_snapshot_data(&mut self, snap: VisibilitySnapshot) {
        self.spill_mode = snap.spill_mode;
        self.active_vca_groups = snap.active_vca_groups;
        self.bank_offset = snap.bank_offset;
        for (fid, collapsed) in snap.folder_collapsed_state {
            if let Some(node) = self.folders.get_mut(&fid) {
                node.collapsed = collapsed;
            }
        }
        for (sid, hidden) in snap.explicit_hidden_state {
            if let Some(strip) = self.strips.get_mut(&sid) {
                strip.explicit_hidden = hidden;
            }
        }
    }

    fn validate_all_folders(&self) -> Result<(), MixerSpillVisibilityError> {
        for fid in self.folders.keys() {
            let mut visited = BTreeSet::new();
            let mut current = Some(*fid);
            let mut depth = 0usize;
            while let Some(id) = current {
                if !visited.insert(id) {
                    return Err(MixerSpillVisibilityError::FolderCycleDetected { folder_id: id });
                }
                depth += 1;
                if depth > self.config.max_folder_depth {
                    return Err(MixerSpillVisibilityError::FolderDepthExceeded {
                        folder_id: id,
                        depth,
                        limit: self.config.max_folder_depth,
                    });
                }
                current = self.folders.get(&id).and_then(|n| n.parent_folder);
            }
        }
        Ok(())
    }

    fn validate_vca_graph_for_existing(&self) -> Result<(), MixerSpillVisibilityError> {
        for root_id in self.vca_groups.keys() {
            let mut path = BTreeSet::new();
            path.insert(*root_id);
            let mut sink = BTreeSet::new();
            self.collect_nested_vca_members_existing(*root_id, 1, &mut path, &mut sink)?;
        }
        Ok(())
    }

    fn collect_nested_vca_members(
        &self,
        current_id: VcaGroupId,
        depth: usize,
        path: &mut BTreeSet<VcaGroupId>,
        out_members: &mut BTreeSet<StripId>,
    ) -> Result<(), MixerSpillVisibilityError> {
        let current = self
            .vca_groups
            .get(&current_id)
            .ok_or(MixerSpillVisibilityError::VcaGroupNotFound(current_id))?;
        for nested_id in &current.nested_vcas {
            if !path.insert(*nested_id) {
                return Err(MixerSpillVisibilityError::VcaCycleDetected { vca_id: *nested_id });
            }
            if depth > self.config.max_nested_vca_depth {
                return Err(MixerSpillVisibilityError::VcaNestingDepthExceeded {
                    vca_id: *nested_id,
                    depth,
                    limit: self.config.max_nested_vca_depth,
                });
            }
            let nested = self
                .vca_groups
                .get(nested_id)
                .ok_or(MixerSpillVisibilityError::VcaGroupNotFound(*nested_id))?;
            out_members.insert(nested.master_strip);
            for strip_id in &nested.member_strips {
                out_members.insert(*strip_id);
            }
            self.collect_nested_vca_members(*nested_id, depth + 1, path, out_members)?;
            path.remove(nested_id);
        }
        Ok(())
    }

    fn collect_nested_vca_members_existing(
        &self,
        current_id: VcaGroupId,
        depth: usize,
        path: &mut BTreeSet<VcaGroupId>,
        out_members: &mut BTreeSet<StripId>,
    ) -> Result<(), MixerSpillVisibilityError> {
        let Some(current) = self.vca_groups.get(&current_id) else {
            return Ok(());
        };
        for nested_id in &current.nested_vcas {
            if !self.vca_groups.contains_key(nested_id) {
                continue;
            }
            if !path.insert(*nested_id) {
                return Err(MixerSpillVisibilityError::VcaCycleDetected { vca_id: *nested_id });
            }
            if depth > self.config.max_nested_vca_depth {
                return Err(MixerSpillVisibilityError::VcaNestingDepthExceeded {
                    vca_id: *nested_id,
                    depth,
                    limit: self.config.max_nested_vca_depth,
                });
            }
            if let Some(nested) = self.vca_groups.get(nested_id) {
                out_members.insert(nested.master_strip);
                for strip_id in &nested.member_strips {
                    out_members.insert(*strip_id);
                }
            }
            self.collect_nested_vca_members_existing(*nested_id, depth + 1, path, out_members)?;
            path.remove(nested_id);
        }
        Ok(())
    }
}

fn validate_config(config: &SpillConfig) -> Result<(), MixerSpillVisibilityError> {
    if config.max_nested_vca_depth == 0 {
        return Err(MixerSpillVisibilityError::InvalidConfig {
            detail: String::from("最大 VCA 嵌套深度必须大于 0"),
        });
    }
    if config.max_folder_depth == 0 {
        return Err(MixerSpillVisibilityError::InvalidConfig {
            detail: String::from("最大文件夹嵌套深度必须大于 0"),
        });
    }
    if config.max_active_spill_groups == 0 {
        return Err(MixerSpillVisibilityError::InvalidConfig {
            detail: String::from("最大同时展开 VCA 编组数必须大于 0"),
        });
    }
    if config.max_visible_bank_width == 0 {
        return Err(MixerSpillVisibilityError::InvalidConfig {
            detail: String::from("推子库可见宽度必须大于 0"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
