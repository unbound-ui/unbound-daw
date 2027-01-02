use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const DEFAULT_MAX_NESTING_DEPTH: usize = 8;
const DEFAULT_MAX_BUS_CHAIN_DEPTH: usize = 6;
const DEFAULT_MAX_TRACKS_PER_FOLDER: usize = 128;
const DEFAULT_SOLO_DIM_DB_TENTHS: i32 = -180;
const MIN_SOLO_DIM_DB_TENTHS: i32 = -600;
const MAX_SOLO_DIM_DB_TENTHS: i32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    Audio,
    Instrument,
    Folder,
    Vca,
    AuxReturn,
    Master,
}

impl TrackKind {
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder)
    }

    pub fn is_master(self) -> bool {
        matches!(self, Self::Master)
    }

    fn tag(self) -> u8 {
        match self {
            Self::Audio => 1,
            Self::Instrument => 2,
            Self::Folder => 3,
            Self::Vca => 4,
            Self::AuxReturn => 5,
            Self::Master => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderMode {
    GroupOnly,
    SummingBus(BusId),
    RoutedFolder { bus_id: BusId, auto_sum: bool },
}

impl FolderMode {
    pub fn bound_bus(self) -> Option<BusId> {
        match self {
            Self::GroupOnly => None,
            Self::SummingBus(bus_id) => Some(bus_id),
            Self::RoutedFolder { bus_id, .. } => Some(bus_id),
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::GroupOnly => 0,
            Self::SummingBus(_) => 1,
            Self::RoutedFolder {
                auto_sum: false, ..
            } => 2,
            Self::RoutedFolder { auto_sum: true, .. } => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloMode {
    SoloInPlace,
    PreFaderListen,
    AfterFaderListen,
    Exclusive,
}

impl SoloMode {
    fn tag(self) -> u8 {
        match self {
            Self::SoloInPlace => 0,
            Self::PreFaderListen => 1,
            Self::AfterFaderListen => 2,
            Self::Exclusive => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CascadePolicy {
    StandardDaw,
    ParentOverridesChildren,
    PreserveManualStates,
}

impl CascadePolicy {
    fn tag(self) -> u8 {
        match self {
            Self::StandardDaw => 0,
            Self::ParentOverridesChildren => 1,
            Self::PreserveManualStates => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuteOrigin {
    Manual,
    CascadeFromParent,
    CascadeFromChildEmpty,
    SoloDimmed,
    ExclusiveSoloCleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloOrigin {
    Manual,
    CascadeFromParent,
    CascadeFromChild,
    SoloSafePinned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardError {
    EmptyTrackName,
    EmptyBusName,
    DuplicateTrackId(u64),
    DuplicateBusId(u64),
    TrackNotFound(u64),
    ParentNotFound(u64),
    ParentNotFolder(u64),
    SelfParenting(u64),
    MasterCannotHaveParent(u64),
    DepthLimitExceeded {
        track_id: u64,
        computed_depth: usize,
        max_depth: usize,
    },
    FolderChildLimitExceeded {
        folder_id: u64,
        current_count: usize,
        max_allowed: usize,
    },
    HierarchyCycleDetected {
        start_id: u64,
        cycle_path: Vec<u64>,
    },
    SubtreeHasChildren(u64),
    InvalidMaxDepth(usize),
    InvalidMaxBusChainDepth(usize),
    InvalidMaxTracksPerFolder(usize),
    InvalidSoloDimDb(i32),
    BusNotFound(u64),
    BusFeedbackCycle(Vec<u64>),
    BusChainDepthExceeded {
        bus_id: u64,
        depth: usize,
        max_depth: usize,
    },
    InvalidOperationOnMaster(u64),
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::EmptyBusName => write!(f, "总线名称不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "轨道编号重复：{}", id),
            Self::DuplicateBusId(id) => write!(f, "总线编号重复：{}", id),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id),
            Self::ParentNotFound(id) => write!(f, "未找到指定父级文件夹轨道：{}", id),
            Self::ParentNotFolder(id) => write!(f, "目标父轨道不是文件夹类型：{}", id),
            Self::SelfParenting(id) => write!(f, "禁止将轨道设为自身的父级：{}", id),
            Self::MasterCannotHaveParent(id) => write!(f, "主输出轨禁止挂载到文件夹下：{}", id),
            Self::DepthLimitExceeded {
                track_id,
                computed_depth,
                max_depth,
            } => write!(
                f,
                "轨道 {} 嵌套深度 {} 超过上限 {}",
                track_id, computed_depth, max_depth
            ),
            Self::FolderChildLimitExceeded {
                folder_id,
                current_count,
                max_allowed,
            } => write!(
                f,
                "文件夹 {} 子轨道数量 {} 达到上限 {}",
                folder_id, current_count, max_allowed
            ),
            Self::HierarchyCycleDetected {
                start_id,
                cycle_path,
            } => write!(
                f,
                "检测到轨道层级环路（起点 {}，路径 {:?}）",
                start_id, cycle_path
            ),
            Self::SubtreeHasChildren(id) => {
                write!(f, "文件夹轨道 {} 仍包含子轨道，禁止非级联删除", id)
            }
            Self::InvalidMaxDepth(depth) => {
                write!(
                    f,
                    "非法最大嵌套深度配置：{}（须为大于等于 1 的整数）",
                    depth
                )
            }
            Self::InvalidMaxBusChainDepth(depth) => {
                write!(
                    f,
                    "非法最大总线级联深度配置：{}（须为大于等于 1 的整数）",
                    depth
                )
            }
            Self::InvalidMaxTracksPerFolder(count) => {
                write!(
                    f,
                    "非法单文件夹子轨道上限配置：{}（须为大于等于 1 的整数）",
                    count
                )
            }
            Self::InvalidSoloDimDb(db_tenths) => {
                write!(
                    f,
                    "非法独奏衰减分贝值：{}（合法范围 -600 至 0，单位为 0.1 dB）",
                    db_tenths
                )
            }
            Self::BusNotFound(id) => write!(f, "未找到指定总线：{}", id),
            Self::BusFeedbackCycle(path) => write!(f, "检测到总线反馈环路：{:?}", path),
            Self::BusChainDepthExceeded {
                bus_id,
                depth,
                max_depth,
            } => write!(
                f,
                "总线 {} 级联深度 {} 超过上限 {}",
                bus_id, depth, max_depth
            ),
            Self::InvalidOperationOnMaster(id) => {
                write!(f, "不允许对主输出轨 {} 执行该操作", id)
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配（预期 {:016x}，实际 {:016x}）",
                    expected, actual
                )
            }
        }
    }
}

impl std::error::Error for GuardError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NestingGuardConfig {
    pub max_nesting_depth: usize,
    pub max_bus_chain_depth: usize,
    pub max_tracks_per_folder: usize,
    pub solo_mode: SoloMode,
    pub cascade_policy: CascadePolicy,
    pub solo_dim_db_tenths: i32,
    pub solo_defeat_protects_ancestors: bool,
    pub auto_collapse_empty_folder_mute: bool,
    pub allow_non_folder_parent: bool,
    pub strict_bus_feedback_guard: bool,
}

impl Default for NestingGuardConfig {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            max_bus_chain_depth: DEFAULT_MAX_BUS_CHAIN_DEPTH,
            max_tracks_per_folder: DEFAULT_MAX_TRACKS_PER_FOLDER,
            solo_mode: SoloMode::SoloInPlace,
            cascade_policy: CascadePolicy::StandardDaw,
            solo_dim_db_tenths: DEFAULT_SOLO_DIM_DB_TENTHS,
            solo_defeat_protects_ancestors: true,
            auto_collapse_empty_folder_mute: false,
            allow_non_folder_parent: false,
            strict_bus_feedback_guard: true,
        }
    }
}

impl NestingGuardConfig {
    pub fn validate(&self) -> Result<(), GuardError> {
        if self.max_nesting_depth == 0 {
            return Err(GuardError::InvalidMaxDepth(self.max_nesting_depth));
        }
        if self.max_bus_chain_depth == 0 {
            return Err(GuardError::InvalidMaxBusChainDepth(
                self.max_bus_chain_depth,
            ));
        }
        if self.max_tracks_per_folder == 0 {
            return Err(GuardError::InvalidMaxTracksPerFolder(
                self.max_tracks_per_folder,
            ));
        }
        if self.solo_dim_db_tenths < MIN_SOLO_DIM_DB_TENTHS
            || self.solo_dim_db_tenths > MAX_SOLO_DIM_DB_TENTHS
        {
            return Err(GuardError::InvalidSoloDimDb(self.solo_dim_db_tenths));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusNode {
    pub id: BusId,
    pub name: String,
    pub output_bus: Option<BusId>,
    pub solo_safe: bool,
    pub manual_mute: bool,
    pub manual_solo: bool,
}

impl BusNode {
    pub fn new(id: BusId, name: &str) -> Self {
        Self {
            id,
            name: String::from(name),
            output_bus: None,
            solo_safe: false,
            manual_mute: false,
            manual_solo: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_id: Option<TrackId>,
    pub folder_mode: FolderMode,
    pub output_bus: Option<BusId>,
    pub manual_mute: bool,
    pub manual_solo: bool,
    pub solo_safe: bool,
    pub collapsed: bool,
    pub order_index: u32,
}

impl TrackNode {
    pub fn new(id: TrackId, name: &str, kind: TrackKind) -> Self {
        Self {
            id,
            name: String::from(name),
            kind,
            parent_id: None,
            folder_mode: FolderMode::GroupOnly,
            output_bus: None,
            manual_mute: false,
            manual_solo: false,
            solo_safe: false,
            collapsed: false,
            order_index: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveTrackState {
    pub track_id: TrackId,
    pub depth: usize,
    pub effective_muted: bool,
    pub effective_soloed: bool,
    pub effective_dimmed: bool,
    pub is_audible: bool,
    pub mute_origin: Option<MuteOrigin>,
    pub solo_origin: Option<SoloOrigin>,
    pub gain_attenuation_db_tenths: i32,
    pub ancestor_chain: Vec<TrackId>,
    pub child_count: usize,
    pub descendant_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveBusState {
    pub bus_id: BusId,
    pub chain_depth: usize,
    pub effective_muted: bool,
    pub effective_soloed: bool,
    pub is_audible: bool,
    pub upstream_track_ids: Vec<TrackId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadeTransition {
    pub track_id: TrackId,
    pub prev_muted: bool,
    pub next_muted: bool,
    pub prev_soloed: bool,
    pub next_soloed: bool,
    pub prev_audible: bool,
    pub next_audible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadeDiffReport {
    pub transitions: Vec<CascadeTransition>,
    pub audible_before: usize,
    pub audible_after: usize,
    pub muted_delta: isize,
    pub soloed_delta: isize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepthAuditEntry {
    pub track_id: TrackId,
    pub depth: usize,
    pub subtree_height: usize,
    pub bus_chain_depth: usize,
    pub within_limit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HierarchyAuditReport {
    pub total_tracks: usize,
    pub total_folders: usize,
    pub total_buses: usize,
    pub max_observed_depth: usize,
    pub max_observed_bus_depth: usize,
    pub violations: Vec<String>,
    pub entries: Vec<DepthAuditEntry>,
    pub compliance_bps: u32,
    pub checksum: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardSnapshot {
    pub config: NestingGuardConfig,
    pub tracks: BTreeMap<TrackId, TrackNode>,
    pub buses: BTreeMap<BusId, BusNode>,
    pub revision: u64,
    pub checksum: u64,
}

#[derive(Clone, Debug)]
pub struct TrackFolderBusGraph {
    config: NestingGuardConfig,
    tracks: BTreeMap<TrackId, TrackNode>,
    buses: BTreeMap<BusId, BusNode>,
    revision: u64,
}

impl TrackFolderBusGraph {
    pub fn new(config: NestingGuardConfig) -> Result<Self, GuardError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: NestingGuardConfig::default(),
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            revision: 0,
        }
    }

    pub fn config(&self) -> &NestingGuardConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackNode> {
        self.tracks.get(&track_id)
    }

    pub fn bus(&self, bus_id: BusId) -> Option<&BusNode> {
        self.buses.get(&bus_id)
    }

    pub fn add_bus(&mut self, bus: BusNode) -> Result<(), GuardError> {
        if bus.name.trim().is_empty() {
            return Err(GuardError::EmptyBusName);
        }
        if self.buses.contains_key(&bus.id) {
            return Err(GuardError::DuplicateBusId(bus.id.0));
        }
        if let Some(target_bus) = bus.output_bus {
            if target_bus == bus.id {
                return Err(GuardError::BusFeedbackCycle(vec![bus.id.0, target_bus.0]));
            }
            if !self.buses.contains_key(&target_bus) {
                return Err(GuardError::BusNotFound(target_bus.0));
            }
        }
        let id = bus.id;
        self.buses.insert(id, bus);
        if self.config.strict_bus_feedback_guard {
            if let Some(cycle) = self.detect_bus_cycle(id) {
                self.buses.remove(&id);
                return Err(GuardError::BusFeedbackCycle(cycle));
            }
        }
        match self.bus_chain_depth(id) {
            Ok(depth) if depth > self.config.max_bus_chain_depth => {
                self.buses.remove(&id);
                Err(GuardError::BusChainDepthExceeded {
                    bus_id: id.0,
                    depth,
                    max_depth: self.config.max_bus_chain_depth,
                })
            }
            Ok(_) => {
                self.revision = self.revision.saturating_add(1);
                Ok(())
            }
            Err(err) => {
                self.buses.remove(&id);
                Err(err)
            }
        }
    }

    pub fn set_bus_output(
        &mut self,
        bus_id: BusId,
        output_bus: Option<BusId>,
    ) -> Result<(), GuardError> {
        let prev_output = match self.buses.get(&bus_id) {
            Some(node) => node.output_bus,
            None => return Err(GuardError::BusNotFound(bus_id.0)),
        };
        if let Some(target) = output_bus {
            if target == bus_id {
                return Err(GuardError::BusFeedbackCycle(vec![bus_id.0, target.0]));
            }
            if !self.buses.contains_key(&target) {
                return Err(GuardError::BusNotFound(target.0));
            }
        }
        if let Some(node) = self.buses.get_mut(&bus_id) {
            node.output_bus = output_bus;
        }
        if self.config.strict_bus_feedback_guard {
            if let Some(cycle) = self.detect_bus_cycle(bus_id) {
                if let Some(node) = self.buses.get_mut(&bus_id) {
                    node.output_bus = prev_output;
                }
                return Err(GuardError::BusFeedbackCycle(cycle));
            }
        }
        let all_bus_ids: Vec<BusId> = self.buses.keys().copied().collect();
        for check_id in all_bus_ids {
            match self.bus_chain_depth(check_id) {
                Ok(depth) if depth > self.config.max_bus_chain_depth => {
                    if let Some(node) = self.buses.get_mut(&bus_id) {
                        node.output_bus = prev_output;
                    }
                    return Err(GuardError::BusChainDepthExceeded {
                        bus_id: check_id.0,
                        depth,
                        max_depth: self.config.max_bus_chain_depth,
                    });
                }
                Ok(_) => {}
                Err(err) => {
                    if let Some(node) = self.buses.get_mut(&bus_id) {
                        node.output_bus = prev_output;
                    }
                    return Err(err);
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn detect_bus_cycle(&self, start_bus: BusId) -> Option<Vec<u64>> {
        let mut path = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(start_bus);
        while let Some(id) = current {
            if !visited.insert(id) {
                path.push(id.0);
                return Some(path);
            }
            path.push(id.0);
            current = self.buses.get(&id).and_then(|node| node.output_bus);
        }
        None
    }

    pub fn bus_chain_depth(&self, bus_id: BusId) -> Result<usize, GuardError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(GuardError::BusNotFound(bus_id.0));
        }
        let mut depth = 0usize;
        let mut visited = BTreeSet::new();
        let mut path = Vec::new();
        let mut current = Some(bus_id);
        while let Some(id) = current {
            if !visited.insert(id) {
                path.push(id.0);
                return Err(GuardError::BusFeedbackCycle(path));
            }
            path.push(id.0);
            let node = match self.buses.get(&id) {
                Some(n) => n,
                None => return Err(GuardError::BusNotFound(id.0)),
            };
            if node.output_bus.is_some() {
                depth = depth.saturating_add(1);
            }
            current = node.output_bus;
        }
        Ok(depth)
    }

    pub fn add_track(&mut self, node: TrackNode) -> Result<(), GuardError> {
        if node.name.trim().is_empty() {
            return Err(GuardError::EmptyTrackName);
        }
        if self.tracks.contains_key(&node.id) {
            return Err(GuardError::DuplicateTrackId(node.id.0));
        }
        if let Some(bus_id) = node.output_bus {
            if !self.buses.contains_key(&bus_id) {
                return Err(GuardError::BusNotFound(bus_id.0));
            }
        }
        if let Some(bus_id) = node.folder_mode.bound_bus() {
            if !self.buses.contains_key(&bus_id) {
                return Err(GuardError::BusNotFound(bus_id.0));
            }
        }
        if let Some(parent_id) = node.parent_id {
            if node.kind.is_master() {
                return Err(GuardError::MasterCannotHaveParent(node.id.0));
            }
            if parent_id == node.id {
                return Err(GuardError::SelfParenting(node.id.0));
            }
            let parent = match self.tracks.get(&parent_id) {
                Some(p) => p,
                None => return Err(GuardError::ParentNotFound(parent_id.0)),
            };
            if !self.config.allow_non_folder_parent && !parent.kind.is_folder() {
                return Err(GuardError::ParentNotFolder(parent_id.0));
            }
            let current_children = self.children_of(parent_id).len();
            if current_children >= self.config.max_tracks_per_folder {
                return Err(GuardError::FolderChildLimitExceeded {
                    folder_id: parent_id.0,
                    current_count: current_children,
                    max_allowed: self.config.max_tracks_per_folder,
                });
            }
            let parent_depth = self.track_depth(parent_id)?;
            let computed_depth = parent_depth.saturating_add(1);
            if computed_depth > self.config.max_nesting_depth {
                return Err(GuardError::DepthLimitExceeded {
                    track_id: node.id.0,
                    computed_depth,
                    max_depth: self.config.max_nesting_depth,
                });
            }
        }
        self.tracks.insert(node.id, node);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_track(
        &mut self,
        track_id: TrackId,
        cascade_children: bool,
    ) -> Result<Vec<TrackId>, GuardError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(GuardError::TrackNotFound(track_id.0));
        }
        let direct_children = self.children_of(track_id);
        if !direct_children.is_empty() && !cascade_children {
            return Err(GuardError::SubtreeHasChildren(track_id.0));
        }
        let mut removed = Vec::new();
        if cascade_children {
            let descendants = self.descendants_of(track_id);
            for desc_id in descendants {
                if self.tracks.remove(&desc_id).is_some() {
                    removed.push(desc_id);
                }
            }
        }
        if self.tracks.remove(&track_id).is_some() {
            removed.push(track_id);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn can_reparent(
        &self,
        track_id: TrackId,
        new_parent: Option<TrackId>,
    ) -> Result<usize, GuardError> {
        let node = match self.tracks.get(&track_id) {
            Some(n) => n,
            None => return Err(GuardError::TrackNotFound(track_id.0)),
        };
        let parent_id = match new_parent {
            Some(pid) => pid,
            None => return Ok(0),
        };
        if node.kind.is_master() {
            return Err(GuardError::MasterCannotHaveParent(track_id.0));
        }
        if parent_id == track_id {
            return Err(GuardError::SelfParenting(track_id.0));
        }
        let parent = match self.tracks.get(&parent_id) {
            Some(p) => p,
            None => return Err(GuardError::ParentNotFound(parent_id.0)),
        };
        if !self.config.allow_non_folder_parent && !parent.kind.is_folder() {
            return Err(GuardError::ParentNotFolder(parent_id.0));
        }
        let ancestors_of_parent = self.ancestors_of(parent_id)?;
        if ancestors_of_parent.contains(&track_id) {
            let mut cycle_path = vec![track_id.0, parent_id.0];
            for anc in ancestors_of_parent {
                cycle_path.push(anc.0);
                if anc == track_id {
                    break;
                }
            }
            return Err(GuardError::HierarchyCycleDetected {
                start_id: track_id.0,
                cycle_path,
            });
        }
        if node.parent_id != Some(parent_id) {
            let current_children = self.children_of(parent_id).len();
            if current_children >= self.config.max_tracks_per_folder {
                return Err(GuardError::FolderChildLimitExceeded {
                    folder_id: parent_id.0,
                    current_count: current_children,
                    max_allowed: self.config.max_tracks_per_folder,
                });
            }
        }
        let parent_depth = self.track_depth(parent_id)?;
        let height = self.subtree_height(track_id)?;
        let new_root_depth = parent_depth.saturating_add(1);
        let deepest = new_root_depth.saturating_add(height);
        if deepest > self.config.max_nesting_depth {
            return Err(GuardError::DepthLimitExceeded {
                track_id: track_id.0,
                computed_depth: deepest,
                max_depth: self.config.max_nesting_depth,
            });
        }
        Ok(deepest)
    }

    pub fn reparent_track(
        &mut self,
        track_id: TrackId,
        new_parent: Option<TrackId>,
    ) -> Result<usize, GuardError> {
        let deepest = self.can_reparent(track_id, new_parent)?;
        if let Some(node) = self.tracks.get_mut(&track_id) {
            node.parent_id = new_parent;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(deepest)
    }

    pub fn set_track_output_bus(
        &mut self,
        track_id: TrackId,
        bus_id: Option<BusId>,
    ) -> Result<(), GuardError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(GuardError::TrackNotFound(track_id.0));
        }
        if let Some(bid) = bus_id {
            if !self.buses.contains_key(&bid) {
                return Err(GuardError::BusNotFound(bid.0));
            }
        }
        if let Some(node) = self.tracks.get_mut(&track_id) {
            node.output_bus = bus_id;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_mute(&mut self, track_id: TrackId, muted: bool) -> Result<(), GuardError> {
        let node = match self.tracks.get_mut(&track_id) {
            Some(n) => n,
            None => return Err(GuardError::TrackNotFound(track_id.0)),
        };
        node.manual_mute = muted;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_solo(&mut self, track_id: TrackId, soloed: bool) -> Result<(), GuardError> {
        let is_master = match self.tracks.get(&track_id) {
            Some(n) => n.kind.is_master(),
            None => return Err(GuardError::TrackNotFound(track_id.0)),
        };
        if is_master && soloed {
            return Err(GuardError::InvalidOperationOnMaster(track_id.0));
        }
        if soloed && matches!(self.config.solo_mode, SoloMode::Exclusive) {
            for node in self.tracks.values_mut() {
                node.manual_solo = node.id == track_id;
            }
        } else if let Some(node) = self.tracks.get_mut(&track_id) {
            node.manual_solo = soloed;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_solo_safe(&mut self, track_id: TrackId, safe: bool) -> Result<(), GuardError> {
        let node = match self.tracks.get_mut(&track_id) {
            Some(n) => n,
            None => return Err(GuardError::TrackNotFound(track_id.0)),
        };
        node.solo_safe = safe;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn clear_all_solo(&mut self) {
        for node in self.tracks.values_mut() {
            node.manual_solo = false;
        }
        self.revision = self.revision.saturating_add(1);
    }

    pub fn clear_all_mute(&mut self) {
        for node in self.tracks.values_mut() {
            node.manual_mute = false;
        }
        self.revision = self.revision.saturating_add(1);
    }

    pub fn toggle_folder_collapse(&mut self, folder_id: TrackId) -> Result<bool, GuardError> {
        let node = match self.tracks.get_mut(&folder_id) {
            Some(n) => n,
            None => return Err(GuardError::TrackNotFound(folder_id.0)),
        };
        if !node.kind.is_folder() {
            return Err(GuardError::ParentNotFolder(folder_id.0));
        }
        node.collapsed = !node.collapsed;
        let state = node.collapsed;
        self.revision = self.revision.saturating_add(1);
        Ok(state)
    }

    pub fn batch_set_folder_mute(
        &mut self,
        folder_id: TrackId,
        muted: bool,
        include_descendants: bool,
    ) -> Result<usize, GuardError> {
        let kind = match self.tracks.get(&folder_id) {
            Some(n) => n.kind,
            None => return Err(GuardError::TrackNotFound(folder_id.0)),
        };
        if !kind.is_folder() {
            return Err(GuardError::ParentNotFolder(folder_id.0));
        }
        let mut updated = 0usize;
        if let Some(node) = self.tracks.get_mut(&folder_id) {
            node.manual_mute = muted;
            updated = updated.saturating_add(1);
        }
        if include_descendants {
            let desc = self.descendants_of(folder_id);
            for id in desc {
                if let Some(node) = self.tracks.get_mut(&id) {
                    node.manual_mute = muted;
                    updated = updated.saturating_add(1);
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(updated)
    }

    pub fn children_of(&self, track_id: TrackId) -> Vec<TrackId> {
        let mut list: Vec<(u32, TrackId)> = self
            .tracks
            .values()
            .filter(|node| node.parent_id == Some(track_id))
            .map(|node| (node.order_index, node.id))
            .collect();
        list.sort();
        list.into_iter().map(|(_, id)| id).collect()
    }

    pub fn descendants_of(&self, track_id: TrackId) -> Vec<TrackId> {
        let mut result = Vec::new();
        let mut stack = self.children_of(track_id);
        let mut seen = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            result.push(id);
            for child in self.children_of(id) {
                stack.push(child);
            }
        }
        result.sort();
        result
    }

    pub fn ancestors_of(&self, track_id: TrackId) -> Result<Vec<TrackId>, GuardError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(GuardError::TrackNotFound(track_id.0));
        }
        let mut ancestors: Vec<TrackId> = Vec::new();
        let mut seen = BTreeSet::new();
        seen.insert(track_id);
        let mut current = self.tracks.get(&track_id).and_then(|n| n.parent_id);
        while let Some(pid) = current {
            if !seen.insert(pid) {
                let mut cycle_path = vec![track_id.0];
                for a in &ancestors {
                    cycle_path.push(a.0);
                }
                cycle_path.push(pid.0);
                return Err(GuardError::HierarchyCycleDetected {
                    start_id: track_id.0,
                    cycle_path,
                });
            }
            let parent = match self.tracks.get(&pid) {
                Some(p) => p,
                None => return Err(GuardError::ParentNotFound(pid.0)),
            };
            ancestors.push(pid);
            current = parent.parent_id;
        }
        Ok(ancestors)
    }

    pub fn track_depth(&self, track_id: TrackId) -> Result<usize, GuardError> {
        Ok(self.ancestors_of(track_id)?.len())
    }

    pub fn subtree_height(&self, track_id: TrackId) -> Result<usize, GuardError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(GuardError::TrackNotFound(track_id.0));
        }
        let mut visiting = BTreeSet::new();
        self.subtree_height_inner(track_id, &mut visiting)
    }

    fn subtree_height_inner(
        &self,
        track_id: TrackId,
        visiting: &mut BTreeSet<TrackId>,
    ) -> Result<usize, GuardError> {
        if !visiting.insert(track_id) {
            return Err(GuardError::HierarchyCycleDetected {
                start_id: track_id.0,
                cycle_path: visiting.iter().map(|id| id.0).collect(),
            });
        }
        let mut max_child_height = 0usize;
        let children = self.children_of(track_id);
        for child_id in children {
            let h = self.subtree_height_inner(child_id, visiting)?;
            let candidate = h.saturating_add(1);
            if candidate > max_child_height {
                max_child_height = candidate;
            }
        }
        visiting.remove(&track_id);
        Ok(max_child_height)
    }

    pub fn topological_order(&self) -> Result<Vec<TrackId>, GuardError> {
        let mut pairs = Vec::with_capacity(self.tracks.len());
        for &id in self.tracks.keys() {
            let depth = self.track_depth(id)?;
            let order = self.tracks.get(&id).map(|n| n.order_index).unwrap_or(0);
            pairs.push((depth, order, id));
        }
        pairs.sort();
        Ok(pairs.into_iter().map(|(_, _, id)| id).collect())
    }

    pub fn resolve_effective_states(&self) -> BTreeMap<TrackId, EffectiveTrackState> {
        let mut ancestor_map: BTreeMap<TrackId, Vec<TrackId>> = BTreeMap::new();
        let mut child_count_map: BTreeMap<TrackId, usize> = BTreeMap::new();
        let mut desc_count_map: BTreeMap<TrackId, usize> = BTreeMap::new();

        for &id in self.tracks.keys() {
            let ancestors = self.ancestors_of(id).unwrap_or_default();
            ancestor_map.insert(id, ancestors);
            child_count_map.insert(id, self.children_of(id).len());
            desc_count_map.insert(id, self.descendants_of(id).len());
        }

        let any_manual_solo = self.tracks.values().any(|n| n.manual_solo);
        let mut lifted_ancestors: BTreeSet<TrackId> = BTreeSet::new();
        if any_manual_solo && self.config.solo_defeat_protects_ancestors {
            for node in self.tracks.values() {
                if node.manual_solo {
                    if let Some(ancestors) = ancestor_map.get(&node.id) {
                        for &anc_id in ancestors {
                            lifted_ancestors.insert(anc_id);
                        }
                    }
                }
            }
        }

        let mut states = BTreeMap::new();
        for (&id, node) in &self.tracks {
            let ancestors = ancestor_map.get(&id).cloned().unwrap_or_default();
            let depth = ancestors.len();
            let child_count = child_count_map.get(&id).copied().unwrap_or(0);
            let descendant_count = desc_count_map.get(&id).copied().unwrap_or(0);

            let ancestor_soloed = ancestors
                .iter()
                .any(|anc| self.tracks.get(anc).map(|n| n.manual_solo).unwrap_or(false));
            let ancestor_muted = ancestors
                .iter()
                .any(|anc| self.tracks.get(anc).map(|n| n.manual_mute).unwrap_or(false));
            let lifted_by_child = lifted_ancestors.contains(&id);

            let (effective_soloed, solo_origin) = if node.manual_solo {
                (true, Some(SoloOrigin::Manual))
            } else if lifted_by_child {
                (true, Some(SoloOrigin::CascadeFromChild))
            } else if ancestor_soloed
                && !matches!(
                    self.config.cascade_policy,
                    CascadePolicy::PreserveManualStates
                )
            {
                (true, Some(SoloOrigin::CascadeFromParent))
            } else if any_manual_solo && (node.solo_safe || node.kind.is_master()) {
                (false, Some(SoloOrigin::SoloSafePinned))
            } else {
                (false, None)
            };

            let empty_folder_muted = self.config.auto_collapse_empty_folder_mute
                && node.kind.is_folder()
                && child_count == 0;

            let (effective_muted, effective_dimmed, mute_origin) = match self.config.cascade_policy
            {
                CascadePolicy::ParentOverridesChildren => {
                    if ancestor_muted {
                        (true, false, Some(MuteOrigin::CascadeFromParent))
                    } else if node.manual_mute {
                        (true, false, Some(MuteOrigin::Manual))
                    } else if empty_folder_muted {
                        (true, false, Some(MuteOrigin::CascadeFromChildEmpty))
                    } else {
                        self.apply_solo_mute_rule(node, any_manual_solo, effective_soloed)
                    }
                }
                CascadePolicy::StandardDaw => {
                    if node.manual_mute {
                        (true, false, Some(MuteOrigin::Manual))
                    } else if ancestor_muted {
                        (true, false, Some(MuteOrigin::CascadeFromParent))
                    } else if empty_folder_muted {
                        (true, false, Some(MuteOrigin::CascadeFromChildEmpty))
                    } else {
                        self.apply_solo_mute_rule(node, any_manual_solo, effective_soloed)
                    }
                }
                CascadePolicy::PreserveManualStates => {
                    if node.manual_mute {
                        (true, false, Some(MuteOrigin::Manual))
                    } else if empty_folder_muted {
                        (true, false, Some(MuteOrigin::CascadeFromChildEmpty))
                    } else {
                        self.apply_solo_mute_rule(node, any_manual_solo, effective_soloed)
                    }
                }
            };

            let is_audible = !effective_muted;
            let gain_attenuation_db_tenths = if effective_dimmed {
                self.config.solo_dim_db_tenths
            } else {
                0
            };

            states.insert(
                id,
                EffectiveTrackState {
                    track_id: id,
                    depth,
                    effective_muted,
                    effective_soloed,
                    effective_dimmed,
                    is_audible,
                    mute_origin,
                    solo_origin,
                    gain_attenuation_db_tenths,
                    ancestor_chain: ancestors,
                    child_count,
                    descendant_count,
                },
            );
        }
        states
    }

    fn apply_solo_mute_rule(
        &self,
        node: &TrackNode,
        any_manual_solo: bool,
        effective_soloed: bool,
    ) -> (bool, bool, Option<MuteOrigin>) {
        if !any_manual_solo || effective_soloed || node.solo_safe || node.kind.is_master() {
            return (false, false, None);
        }
        match self.config.solo_mode {
            SoloMode::SoloInPlace | SoloMode::Exclusive => {
                (true, false, Some(MuteOrigin::SoloDimmed))
            }
            SoloMode::PreFaderListen | SoloMode::AfterFaderListen => {
                (false, true, Some(MuteOrigin::SoloDimmed))
            }
        }
    }

    pub fn resolve_effective_bus_states(&self) -> BTreeMap<BusId, EffectiveBusState> {
        let track_states = self.resolve_effective_states();
        let any_solo = self.tracks.values().any(|n| n.manual_solo)
            || self.buses.values().any(|b| b.manual_solo);
        let mut result = BTreeMap::new();
        for (&bus_id, bus) in &self.buses {
            let chain_depth = self.bus_chain_depth(bus_id).unwrap_or(0);
            let mut upstream_track_ids = Vec::new();
            let mut any_upstream_solo = false;
            for node in self.tracks.values() {
                let feeds_bus =
                    node.output_bus == Some(bus_id) || node.folder_mode.bound_bus() == Some(bus_id);
                if feeds_bus {
                    upstream_track_ids.push(node.id);
                    if let Some(st) = track_states.get(&node.id) {
                        if st.effective_soloed {
                            any_upstream_solo = true;
                        }
                    }
                }
            }
            let effective_soloed = bus.manual_solo || any_upstream_solo;
            let effective_muted = if bus.manual_mute {
                true
            } else if any_solo && !effective_soloed && !bus.solo_safe {
                true
            } else {
                false
            };
            result.insert(
                bus_id,
                EffectiveBusState {
                    bus_id,
                    chain_depth,
                    effective_muted,
                    effective_soloed,
                    is_audible: !effective_muted,
                    upstream_track_ids,
                },
            );
        }
        result
    }

    pub fn evaluate_solo_change_diff(
        &self,
        track_id: TrackId,
        next_solo: bool,
    ) -> Result<CascadeDiffReport, GuardError> {
        let before = self.resolve_effective_states();
        let mut cloned = self.clone();
        cloned.set_track_solo(track_id, next_solo)?;
        let after = cloned.resolve_effective_states();
        Ok(diff_effective_states(&before, &after))
    }

    pub fn evaluate_mute_change_diff(
        &self,
        track_id: TrackId,
        next_mute: bool,
    ) -> Result<CascadeDiffReport, GuardError> {
        let before = self.resolve_effective_states();
        let mut cloned = self.clone();
        cloned.set_track_mute(track_id, next_mute)?;
        let after = cloned.resolve_effective_states();
        Ok(diff_effective_states(&before, &after))
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_u64(hash, self.config.max_nesting_depth as u64);
        hash = fnv_u64(hash, self.config.max_bus_chain_depth as u64);
        hash = fnv_u64(hash, self.config.max_tracks_per_folder as u64);
        hash = fnv_u8(hash, self.config.solo_mode.tag());
        hash = fnv_u8(hash, self.config.cascade_policy.tag());
        hash = fnv_u64(hash, self.config.solo_dim_db_tenths as u32 as u64);
        hash = fnv_u8(hash, self.config.solo_defeat_protects_ancestors as u8);
        hash = fnv_u8(hash, self.config.auto_collapse_empty_folder_mute as u8);
        hash = fnv_u8(hash, self.config.allow_non_folder_parent as u8);
        hash = fnv_u8(hash, self.config.strict_bus_feedback_guard as u8);
        hash = fnv_u64(hash, self.revision);

        for (id, bus) in &self.buses {
            hash = fnv_u64(hash, id.0);
            hash = fnv_bytes(hash, bus.name.as_bytes());
            hash = fnv_u64(hash, bus.output_bus.map(|b| b.0).unwrap_or(0));
            hash = fnv_u8(hash, bus.output_bus.is_some() as u8);
            hash = fnv_u8(hash, bus.solo_safe as u8);
            hash = fnv_u8(hash, bus.manual_mute as u8);
            hash = fnv_u8(hash, bus.manual_solo as u8);
        }

        for (id, track) in &self.tracks {
            hash = fnv_u64(hash, id.0);
            hash = fnv_bytes(hash, track.name.as_bytes());
            hash = fnv_u8(hash, track.kind.tag());
            hash = fnv_u8(hash, track.parent_id.is_some() as u8);
            hash = fnv_u64(hash, track.parent_id.map(|p| p.0).unwrap_or(0));
            hash = fnv_u8(hash, track.folder_mode.tag());
            hash = fnv_u64(
                hash,
                track.folder_mode.bound_bus().map(|b| b.0).unwrap_or(0),
            );
            hash = fnv_u8(hash, track.output_bus.is_some() as u8);
            hash = fnv_u64(hash, track.output_bus.map(|b| b.0).unwrap_or(0));
            hash = fnv_u8(hash, track.manual_mute as u8);
            hash = fnv_u8(hash, track.manual_solo as u8);
            hash = fnv_u8(hash, track.solo_safe as u8);
            hash = fnv_u8(hash, track.collapsed as u8);
            hash = fnv_u64(hash, track.order_index as u64);
        }
        hash
    }

    pub fn snapshot(&self) -> GuardSnapshot {
        GuardSnapshot {
            config: self.config.clone(),
            tracks: self.tracks.clone(),
            buses: self.buses.clone(),
            revision: self.revision,
            checksum: self.compute_checksum(),
        }
    }

    pub fn verify_snapshot(&self, snapshot: &GuardSnapshot) -> Result<(), GuardError> {
        let probe = Self {
            config: snapshot.config.clone(),
            tracks: snapshot.tracks.clone(),
            buses: snapshot.buses.clone(),
            revision: snapshot.revision,
        };
        let actual = probe.compute_checksum();
        if actual != snapshot.checksum {
            return Err(GuardError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn restore_snapshot(&mut self, snapshot: &GuardSnapshot) -> Result<(), GuardError> {
        snapshot.config.validate()?;
        self.verify_snapshot(snapshot)?;
        self.config = snapshot.config.clone();
        self.tracks = snapshot.tracks.clone();
        self.buses = snapshot.buses.clone();
        self.revision = snapshot.revision;
        Ok(())
    }

    pub fn audit(&self) -> HierarchyAuditReport {
        let mut violations = Vec::new();
        let mut entries = Vec::with_capacity(self.tracks.len());
        let mut max_observed_depth = 0usize;
        let mut max_observed_bus_depth = 0usize;
        let mut total_folders = 0usize;
        let mut compliant = 0usize;

        for &bus_id in self.buses.keys() {
            match self.bus_chain_depth(bus_id) {
                Ok(d) => {
                    if d > max_observed_bus_depth {
                        max_observed_bus_depth = d;
                    }
                    if d > self.config.max_bus_chain_depth {
                        violations.push(format!(
                            "总线 {} 级联深度 {} 超过上限 {}",
                            bus_id.0, d, self.config.max_bus_chain_depth
                        ));
                    }
                }
                Err(err) => violations.push(err.to_string()),
            }
        }

        for (&id, node) in &self.tracks {
            if node.kind.is_folder() {
                total_folders = total_folders.saturating_add(1);
            }
            let depth = match self.track_depth(id) {
                Ok(d) => d,
                Err(err) => {
                    violations.push(err.to_string());
                    0
                }
            };
            let subtree_height = match self.subtree_height(id) {
                Ok(h) => h,
                Err(err) => {
                    violations.push(err.to_string());
                    0
                }
            };
            let bus_chain_depth = node
                .output_bus
                .or_else(|| node.folder_mode.bound_bus())
                .and_then(|bid| self.bus_chain_depth(bid).ok())
                .unwrap_or(0);
            if depth > max_observed_depth {
                max_observed_depth = depth;
            }
            let depth_ok = depth <= self.config.max_nesting_depth;
            let bus_ok = bus_chain_depth <= self.config.max_bus_chain_depth;
            let within_limit = depth_ok && bus_ok;
            if within_limit {
                compliant = compliant.saturating_add(1);
            } else if !depth_ok {
                violations.push(format!(
                    "轨道 {} 深度 {} 超过上限 {}",
                    id.0, depth, self.config.max_nesting_depth
                ));
            }
            entries.push(DepthAuditEntry {
                track_id: id,
                depth,
                subtree_height,
                bus_chain_depth,
                within_limit,
            });
        }

        let total_tracks = self.tracks.len();
        let total_buses = self.buses.len();
        let compliance_bps = if total_tracks == 0 {
            10000
        } else {
            ((compliant as u64).saturating_mul(10000) / (total_tracks as u64)) as u32
        };
        let checksum = self.compute_checksum();
        let summary_zh = format!(
            "轨道 {} 条，文件夹 {} 个，总线 {} 条，最大嵌套深度 {}，最大总线深度 {}，违规 {} 项，合规率 {} bps",
            total_tracks,
            total_folders,
            total_buses,
            max_observed_depth,
            max_observed_bus_depth,
            violations.len(),
            compliance_bps
        );

        HierarchyAuditReport {
            total_tracks,
            total_folders,
            total_buses,
            max_observed_depth,
            max_observed_bus_depth,
            violations,
            entries,
            compliance_bps,
            checksum,
            summary_zh,
        }
    }
}

fn diff_effective_states(
    before: &BTreeMap<TrackId, EffectiveTrackState>,
    after: &BTreeMap<TrackId, EffectiveTrackState>,
) -> CascadeDiffReport {
    let mut transitions = Vec::new();
    let mut audible_before = 0usize;
    let mut audible_after = 0usize;
    let mut muted_before = 0isize;
    let mut muted_after = 0isize;
    let mut soloed_before = 0isize;
    let mut soloed_after = 0isize;

    for (&id, prev) in before {
        if prev.is_audible {
            audible_before = audible_before.saturating_add(1);
        }
        if prev.effective_muted {
            muted_before = muted_before.saturating_add(1);
        }
        if prev.effective_soloed {
            soloed_before = soloed_before.saturating_add(1);
        }
        if let Some(next) = after.get(&id) {
            if next.is_audible {
                audible_after = audible_after.saturating_add(1);
            }
            if next.effective_muted {
                muted_after = muted_after.saturating_add(1);
            }
            if next.effective_soloed {
                soloed_after = soloed_after.saturating_add(1);
            }
            if prev.effective_muted != next.effective_muted
                || prev.effective_soloed != next.effective_soloed
                || prev.is_audible != next.is_audible
            {
                transitions.push(CascadeTransition {
                    track_id: id,
                    prev_muted: prev.effective_muted,
                    next_muted: next.effective_muted,
                    prev_soloed: prev.effective_soloed,
                    next_soloed: next.effective_soloed,
                    prev_audible: prev.is_audible,
                    next_audible: next.is_audible,
                });
            }
        }
    }

    CascadeDiffReport {
        transitions,
        audible_before,
        audible_after,
        muted_delta: muted_after.saturating_sub(muted_before),
        soloed_delta: soloed_after.saturating_sub(soloed_before),
    }
}

fn fnv_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv_u64(hash: u64, value: u64) -> u64 {
    fnv_bytes(hash, &value.to_le_bytes())
}

fn fnv_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv_u8(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
