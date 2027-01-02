use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_GAIN_DB: f64 = -144.0;
const DEFAULT_MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_MAX_FOLDER_DEPTH: usize = 16;
const DEFAULT_MAX_VCA_PER_TRACK: usize = 8;
const DEFAULT_HEADROOM_WARN_DB: f64 = 6.0;
const SILENCE_THRESHOLD_DB: f64 = -144.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaGroupId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GainDb(f64);

impl GainDb {
    pub fn new(db: f64) -> Result<Self, GainTreeError> {
        if !db.is_finite() {
            return Err(GainTreeError::InvalidGainValue { value: db });
        }
        if !(DEFAULT_MIN_GAIN_DB..=DEFAULT_MAX_GAIN_DB).contains(&db) {
            return Err(GainTreeError::GainOutOfRange {
                value: db,
                min: DEFAULT_MIN_GAIN_DB,
                max: DEFAULT_MAX_GAIN_DB,
            });
        }
        Ok(Self(db))
    }

    pub fn unity() -> Self {
        Self(0.0)
    }

    pub fn silence() -> Self {
        Self(SILENCE_THRESHOLD_DB)
    }

    pub fn as_f64(self) -> f64 {
        self.0
    }

    pub fn to_linear(self) -> f64 {
        if self.0 <= SILENCE_THRESHOLD_DB {
            0.0
        } else {
            10.0_f64.powf(self.0 / 20.0)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    AudioTrack,
    InstrumentTrack,
    FolderTrack,
    FolderBus,
    AuxBus,
    MasterBus,
}

impl NodeKind {
    pub fn can_contain_children(self) -> bool {
        matches!(self, Self::FolderTrack | Self::FolderBus)
    }

    pub fn can_receive_audio(self) -> bool {
        matches!(self, Self::FolderBus | Self::AuxBus | Self::MasterBus)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::FolderTrack => "文件夹轨",
            Self::FolderBus => "文件夹总线",
            Self::AuxBus => "辅助总线",
            Self::MasterBus => "主输出总线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuteState {
    Active,
    ExplicitMuted,
    ImplicitMuted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloMode {
    SoloClear,
    SoloInPlace,
    SoloSafe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpillScope {
    DirectMembersOnly,
    MembersWithFolderAncestors,
    MembersWithSubtree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpillLayoutMode {
    FocusedZone,
    InlineExpand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcaCoalescePolicy {
    AdditiveTrim,
    PreserveMemberCeiling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GainTreeConfig {
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub max_folder_depth: usize,
    pub max_vca_per_track: usize,
    pub headroom_warn_db: f64,
}

impl Default for GainTreeConfig {
    fn default() -> Self {
        Self {
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            max_folder_depth: DEFAULT_MAX_FOLDER_DEPTH,
            max_vca_per_track: DEFAULT_MAX_VCA_PER_TRACK,
            headroom_warn_db: DEFAULT_HEADROOM_WARN_DB,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaMasterSpec {
    pub id: VcaGroupId,
    pub label: String,
    pub fader_db: GainDb,
    pub muted: bool,
    pub soloed: bool,
    pub automation_trim_db: GainDb,
    pub spill_priority: u16,
    pub link_post_fader_sends: bool,
}

impl VcaMasterSpec {
    pub fn new(id: VcaGroupId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            fader_db: GainDb::unity(),
            muted: false,
            soloed: false,
            automation_trim_db: GainDb::unity(),
            spill_priority: 0,
            link_post_fader_sends: true,
        }
    }

    pub fn total_offset_db(&self) -> f64 {
        self.fader_db.as_f64() + self.automation_trim_db.as_f64()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackNodeSpec {
    pub id: NodeId,
    pub label: String,
    pub kind: NodeKind,
    pub parent_folder: Option<NodeId>,
    pub audio_bus_target: Option<NodeId>,
    pub fader_db: GainDb,
    pub trim_db: GainDb,
    pub muted: bool,
    pub solo_mode: SoloMode,
    pub folder_expanded: bool,
    pub vca_memberships: BTreeSet<VcaGroupId>,
    pub post_fader_send_db: BTreeMap<NodeId, GainDb>,
}

impl TrackNodeSpec {
    pub fn new(id: NodeId, label: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            label: label.into(),
            kind,
            parent_folder: None,
            audio_bus_target: None,
            fader_db: GainDb::unity(),
            trim_db: GainDb::unity(),
            muted: false,
            solo_mode: SoloMode::SoloClear,
            folder_expanded: true,
            vca_memberships: BTreeSet::new(),
            post_fader_send_db: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpillState {
    pub active_vca: Option<VcaGroupId>,
    pub scope: SpillScope,
    pub layout_mode: SpillLayoutMode,
    pub show_vca_master_pinned: bool,
    pub auto_unfold_hidden_folders: bool,
}

impl Default for SpillState {
    fn default() -> Self {
        Self {
            active_vca: None,
            scope: SpillScope::MembersWithFolderAncestors,
            layout_mode: SpillLayoutMode::FocusedZone,
            show_vca_master_pinned: true,
            auto_unfold_hidden_folders: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveNodeGain {
    pub node_id: NodeId,
    pub local_fader_db: f64,
    pub local_trim_db: f64,
    pub vca_offset_db: f64,
    pub effective_fader_db: f64,
    pub bus_chain_gain_db: f64,
    pub cumulative_output_db: f64,
    pub linear_gain: f64,
    pub mute_state: MuteState,
    pub effective_post_fader_sends_db: BTreeMap<NodeId, f64>,
    pub folder_depth: usize,
    pub bus_depth: usize,
    pub vca_ids: Vec<VcaGroupId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpillViewEntry {
    pub node_id: NodeId,
    pub folder_depth: usize,
    pub is_direct_vca_member: bool,
    pub is_auto_unfolded_ancestor: bool,
    pub is_subtree_descendant: bool,
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpillViewPlan {
    pub active_vca: Option<VcaGroupId>,
    pub layout_mode: SpillLayoutMode,
    pub pinned_vca_master: Option<VcaGroupId>,
    pub entries: Vec<SpillViewEntry>,
    pub auto_unfolded_folders: BTreeSet<NodeId>,
    pub visible_count: usize,
    pub hidden_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalesceResult {
    pub vca_id: VcaGroupId,
    pub updated_tracks: BTreeMap<NodeId, f64>,
    pub clamped_tracks: BTreeSet<NodeId>,
    pub residual_vca_db: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainTreeDiagnostic {
    pub severity: DiagnosticSeverity,
    pub node_id: Option<NodeId>,
    pub vca_id: Option<VcaGroupId>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GainTreeReport {
    pub effective_gains: BTreeMap<NodeId, EffectiveNodeGain>,
    pub topological_order: Vec<NodeId>,
    pub diagnostics: Vec<GainTreeDiagnostic>,
    pub total_nodes: usize,
    pub total_vcas: usize,
    pub active_solo_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GainTreeError {
    InvalidGainValue {
        value: f64,
    },
    GainOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidConfigRange {
        min: f64,
        max: f64,
    },
    EmptyLabel {
        context: String,
    },
    DuplicateNodeId(NodeId),
    DuplicateVcaId(VcaGroupId),
    UnknownNode(NodeId),
    MissingParentFolder {
        node: NodeId,
        parent: NodeId,
    },
    InvalidParentFolderKind {
        node: NodeId,
        parent: NodeId,
        kind: NodeKind,
    },
    MissingBusTarget {
        node: NodeId,
        target: NodeId,
    },
    InvalidBusTargetKind {
        node: NodeId,
        target: NodeId,
        kind: NodeKind,
    },
    MissingVcaGroup {
        node: NodeId,
        vca: VcaGroupId,
    },
    MissingSendTarget {
        node: NodeId,
        target: NodeId,
    },
    FolderHierarchyCycle {
        start: NodeId,
    },
    AudioBusCycle {
        start: NodeId,
    },
    FolderDepthExceeded {
        node: NodeId,
        depth: usize,
        limit: usize,
    },
    VcaMembershipLimitExceeded {
        node: NodeId,
        count: usize,
        limit: usize,
    },
    UnknownVca(VcaGroupId),
    NotAFolderNode {
        node: NodeId,
        kind: NodeKind,
    },
}

impl fmt::Display for GainTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGainValue { value } => {
                write!(f, "增益值无效：检测到非有限浮点数（{}）", value)
            }
            Self::GainOutOfRange { value, min, max } => {
                write!(
                    f,
                    "增益值 {:.2} dB 超出允许范围 [{:.2} dB, {:.2} dB]",
                    value, min, max
                )
            }
            Self::InvalidConfigRange { min, max } => {
                write!(
                    f,
                    "增益树配置范围无效：下限 {:.2} dB 不得大于或等于上限 {:.2} dB",
                    min, max
                )
            }
            Self::EmptyLabel { context } => {
                write!(f, "名称不能为空：{}", context)
            }
            Self::DuplicateNodeId(id) => {
                write!(f, "轨道或总线节点编号重复：{}", id.0)
            }
            Self::DuplicateVcaId(id) => {
                write!(f, "VCA 编组编号重复：{}", id.0)
            }
            Self::UnknownNode(id) => {
                write!(f, "未找到指定的轨道或总线节点：{}", id.0)
            }
            Self::MissingParentFolder { node, parent } => {
                write!(f, "节点 {} 引用的父级文件夹 {} 不存在", node.0, parent.0)
            }
            Self::InvalidParentFolderKind { node, parent, kind } => {
                write!(
                    f,
                    "节点 {} 的父级节点 {} 类型为{}，不能作为文件夹容器",
                    node.0,
                    parent.0,
                    kind.label_zh()
                )
            }
            Self::MissingBusTarget { node, target } => {
                write!(
                    f,
                    "节点 {} 引用的音频汇流目标总线 {} 不存在",
                    node.0, target.0
                )
            }
            Self::InvalidBusTargetKind { node, target, kind } => {
                write!(
                    f,
                    "节点 {} 的音频汇流目标 {} 类型为{}，不能接收总线汇流",
                    node.0,
                    target.0,
                    kind.label_zh()
                )
            }
            Self::MissingVcaGroup { node, vca } => {
                write!(f, "节点 {} 关联的 VCA 编组 {} 不存在", node.0, vca.0)
            }
            Self::MissingSendTarget { node, target } => {
                write!(f, "节点 {} 的推子后发送目标 {} 不存在", node.0, target.0)
            }
            Self::FolderHierarchyCycle { start } => {
                write!(f, "检测到文件夹层级循环引用，起始节点为 {}", start.0)
            }
            Self::AudioBusCycle { start } => {
                write!(f, "检测到音频总线路由环路，起始节点为 {}", start.0)
            }
            Self::FolderDepthExceeded { node, depth, limit } => {
                write!(
                    f,
                    "节点 {} 的文件夹嵌套深度为 {}，超过最大限制 {}",
                    node.0, depth, limit
                )
            }
            Self::VcaMembershipLimitExceeded { node, count, limit } => {
                write!(
                    f,
                    "节点 {} 关联了 {} 个 VCA 编组，超过单轨上限 {}",
                    node.0, count, limit
                )
            }
            Self::UnknownVca(id) => {
                write!(f, "未找到指定的 VCA 编组：{}", id.0)
            }
            Self::NotAFolderNode { node, kind } => {
                write!(
                    f,
                    "节点 {} 类型为{}，不支持文件夹展开或折叠操作",
                    node.0,
                    kind.label_zh()
                )
            }
        }
    }
}

impl Error for GainTreeError {}

#[derive(Clone, Debug)]
pub struct VcaFolderGainTreeSpec {
    config: GainTreeConfig,
    nodes: BTreeMap<NodeId, TrackNodeSpec>,
    vcas: BTreeMap<VcaGroupId, VcaMasterSpec>,
}

impl VcaFolderGainTreeSpec {
    pub fn new(config: GainTreeConfig) -> Result<Self, GainTreeError> {
        if !config.min_gain_db.is_finite()
            || !config.max_gain_db.is_finite()
            || !config.headroom_warn_db.is_finite()
            || config.min_gain_db >= config.max_gain_db
        {
            return Err(GainTreeError::InvalidConfigRange {
                min: config.min_gain_db,
                max: config.max_gain_db,
            });
        }
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            vcas: BTreeMap::new(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: GainTreeConfig::default(),
            nodes: BTreeMap::new(),
            vcas: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> &GainTreeConfig {
        &self.config
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, TrackNodeSpec> {
        &self.nodes
    }

    pub fn vcas(&self) -> &BTreeMap<VcaGroupId, VcaMasterSpec> {
        &self.vcas
    }

    pub fn register_vca(&mut self, spec: VcaMasterSpec) -> Result<(), GainTreeError> {
        if spec.label.trim().is_empty() {
            return Err(GainTreeError::EmptyLabel {
                context: format!("VCA 编组 {}", spec.id.0),
            });
        }
        if self.vcas.contains_key(&spec.id) {
            return Err(GainTreeError::DuplicateVcaId(spec.id));
        }
        self.vcas.insert(spec.id, spec);
        Ok(())
    }

    pub fn register_node(&mut self, spec: TrackNodeSpec) -> Result<(), GainTreeError> {
        if spec.label.trim().is_empty() {
            return Err(GainTreeError::EmptyLabel {
                context: format!("轨道节点 {}", spec.id.0),
            });
        }
        if self.nodes.contains_key(&spec.id) {
            return Err(GainTreeError::DuplicateNodeId(spec.id));
        }
        self.nodes.insert(spec.id, spec);
        Ok(())
    }

    pub fn assign_vca(&mut self, node_id: NodeId, vca_id: VcaGroupId) -> Result<(), GainTreeError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(GainTreeError::UnknownVca(vca_id));
        }
        let Some(node) = self.nodes.get_mut(&node_id) else {
            return Err(GainTreeError::UnknownNode(node_id));
        };
        if !node.vca_memberships.contains(&vca_id)
            && node.vca_memberships.len() >= self.config.max_vca_per_track
        {
            return Err(GainTreeError::VcaMembershipLimitExceeded {
                node: node_id,
                count: node.vca_memberships.len() + 1,
                limit: self.config.max_vca_per_track,
            });
        }
        node.vca_memberships.insert(vca_id);
        Ok(())
    }

    pub fn unassign_vca(
        &mut self,
        node_id: NodeId,
        vca_id: VcaGroupId,
    ) -> Result<(), GainTreeError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(GainTreeError::UnknownVca(vca_id));
        }
        let Some(node) = self.nodes.get_mut(&node_id) else {
            return Err(GainTreeError::UnknownNode(node_id));
        };
        node.vca_memberships.remove(&vca_id);
        Ok(())
    }

    pub fn set_vca_fader(
        &mut self,
        vca_id: VcaGroupId,
        fader_db: GainDb,
    ) -> Result<(), GainTreeError> {
        let Some(vca) = self.vcas.get_mut(&vca_id) else {
            return Err(GainTreeError::UnknownVca(vca_id));
        };
        vca.fader_db = fader_db;
        Ok(())
    }

    pub fn set_vca_mute(&mut self, vca_id: VcaGroupId, muted: bool) -> Result<(), GainTreeError> {
        let Some(vca) = self.vcas.get_mut(&vca_id) else {
            return Err(GainTreeError::UnknownVca(vca_id));
        };
        vca.muted = muted;
        Ok(())
    }

    pub fn set_vca_solo(&mut self, vca_id: VcaGroupId, soloed: bool) -> Result<(), GainTreeError> {
        let Some(vca) = self.vcas.get_mut(&vca_id) else {
            return Err(GainTreeError::UnknownVca(vca_id));
        };
        vca.soloed = soloed;
        Ok(())
    }

    pub fn set_folder_expanded(
        &mut self,
        folder_id: NodeId,
        expanded: bool,
    ) -> Result<(), GainTreeError> {
        let Some(node) = self.nodes.get_mut(&folder_id) else {
            return Err(GainTreeError::UnknownNode(folder_id));
        };
        if !node.kind.can_contain_children() {
            return Err(GainTreeError::NotAFolderNode {
                node: folder_id,
                kind: node.kind,
            });
        }
        node.folder_expanded = expanded;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GainTreeError> {
        for (node_id, node) in &self.nodes {
            if let Some(parent_id) = node.parent_folder {
                let Some(parent) = self.nodes.get(&parent_id) else {
                    return Err(GainTreeError::MissingParentFolder {
                        node: *node_id,
                        parent: parent_id,
                    });
                };
                if !parent.kind.can_contain_children() {
                    return Err(GainTreeError::InvalidParentFolderKind {
                        node: *node_id,
                        parent: parent_id,
                        kind: parent.kind,
                    });
                }
            }

            if let Some(target_id) = node.audio_bus_target {
                let Some(target) = self.nodes.get(&target_id) else {
                    return Err(GainTreeError::MissingBusTarget {
                        node: *node_id,
                        target: target_id,
                    });
                };
                if !target.kind.can_receive_audio() {
                    return Err(GainTreeError::InvalidBusTargetKind {
                        node: *node_id,
                        target: target_id,
                        kind: target.kind,
                    });
                }
            }

            if node.vca_memberships.len() > self.config.max_vca_per_track {
                return Err(GainTreeError::VcaMembershipLimitExceeded {
                    node: *node_id,
                    count: node.vca_memberships.len(),
                    limit: self.config.max_vca_per_track,
                });
            }

            for vca_id in &node.vca_memberships {
                if !self.vcas.contains_key(vca_id) {
                    return Err(GainTreeError::MissingVcaGroup {
                        node: *node_id,
                        vca: *vca_id,
                    });
                }
            }

            for send_target in node.post_fader_send_db.keys() {
                if !self.nodes.contains_key(send_target) {
                    return Err(GainTreeError::MissingSendTarget {
                        node: *node_id,
                        target: *send_target,
                    });
                }
            }
        }

        for node_id in self.nodes.keys() {
            let depth = self.folder_depth_checked(*node_id)?;
            if depth > self.config.max_folder_depth {
                return Err(GainTreeError::FolderDepthExceeded {
                    node: *node_id,
                    depth,
                    limit: self.config.max_folder_depth,
                });
            }
            let _ = self.bus_depth_checked(*node_id)?;
        }

        Ok(())
    }

    pub fn evaluate_gain_tree(&self) -> Result<GainTreeReport, GainTreeError> {
        self.validate()?;

        let topo_order = self.compute_bus_topological_order()?;
        let mut diagnostics = Vec::new();

        let mut directly_soloed: BTreeSet<NodeId> = BTreeSet::new();
        for (node_id, node) in &self.nodes {
            let vca_soloed = node
                .vca_memberships
                .iter()
                .any(|vid| self.vcas.get(vid).is_some_and(|v| v.soloed));
            if node.solo_mode == SoloMode::SoloInPlace || vca_soloed {
                directly_soloed.insert(*node_id);
            }
        }

        let mut effective_solo_nodes = directly_soloed.clone();
        for node_id in &directly_soloed {
            for desc in self.collect_folder_descendants(*node_id) {
                effective_solo_nodes.insert(desc);
            }
        }

        let any_solo_active = !effective_solo_nodes.is_empty();
        let mut solo_carrier_buses: BTreeSet<NodeId> = BTreeSet::new();
        if any_solo_active {
            for solo_node in &effective_solo_nodes {
                let mut cursor = self.nodes.get(solo_node).and_then(|n| n.audio_bus_target);
                while let Some(bus_id) = cursor {
                    solo_carrier_buses.insert(bus_id);
                    cursor = self.nodes.get(&bus_id).and_then(|n| n.audio_bus_target);
                }
            }
        }

        let mut effective_faders: BTreeMap<NodeId, f64> = BTreeMap::new();
        let mut vca_offsets: BTreeMap<NodeId, f64> = BTreeMap::new();
        let mut send_vca_offsets: BTreeMap<NodeId, f64> = BTreeMap::new();

        for (node_id, node) in &self.nodes {
            let mut vca_sum = 0.0_f64;
            let mut send_vca_sum = 0.0_f64;
            for vid in &node.vca_memberships {
                if let Some(vca) = self.vcas.get(vid) {
                    let delta = vca.total_offset_db();
                    vca_sum += delta;
                    if vca.link_post_fader_sends {
                        send_vca_sum += delta;
                    }
                }
            }
            let raw_fader = node.fader_db.as_f64() + node.trim_db.as_f64() + vca_sum;
            let clamped_fader = raw_fader.clamp(self.config.min_gain_db, self.config.max_gain_db);
            vca_offsets.insert(*node_id, vca_sum);
            send_vca_offsets.insert(*node_id, send_vca_sum);
            effective_faders.insert(*node_id, clamped_fader);
        }

        let mut vca_member_counts: BTreeMap<VcaGroupId, usize> = BTreeMap::new();
        for vid in self.vcas.keys() {
            vca_member_counts.insert(*vid, 0);
        }

        let mut effective_gains: BTreeMap<NodeId, EffectiveNodeGain> = BTreeMap::new();
        for (node_id, node) in &self.nodes {
            for vid in &node.vca_memberships {
                if let Some(cnt) = vca_member_counts.get_mut(vid) {
                    *cnt += 1;
                }
            }

            let vca_offset_db = vca_offsets.get(node_id).copied().map_or(0.0, |v| v);
            let effective_fader_db = effective_faders.get(node_id).copied().map_or(0.0, |v| v);
            let send_vca_delta = send_vca_offsets.get(node_id).copied().map_or(0.0, |v| v);

            let mut bus_chain_gain_db = 0.0_f64;
            let mut bus_cursor = node.audio_bus_target;
            while let Some(bus_id) = bus_cursor {
                if let Some(bus_fader) = effective_faders.get(&bus_id) {
                    bus_chain_gain_db += *bus_fader;
                }
                bus_cursor = self.nodes.get(&bus_id).and_then(|n| n.audio_bus_target);
            }

            let cumulative_output_db = (effective_fader_db + bus_chain_gain_db)
                .clamp(self.config.min_gain_db, self.config.max_gain_db);

            let mute_state = self.resolve_mute_state(
                *node_id,
                any_solo_active,
                &effective_solo_nodes,
                &solo_carrier_buses,
            );

            let linear_gain = if mute_state == MuteState::Active {
                if cumulative_output_db <= SILENCE_THRESHOLD_DB {
                    0.0
                } else {
                    10.0_f64.powf(cumulative_output_db / 20.0)
                }
            } else {
                0.0
            };

            let mut effective_post_fader_sends_db = BTreeMap::new();
            for (send_target, base_send) in &node.post_fader_send_db {
                let adj = (base_send.as_f64() + send_vca_delta)
                    .clamp(self.config.min_gain_db, self.config.max_gain_db);
                effective_post_fader_sends_db.insert(*send_target, adj);
            }

            let folder_depth = self.folder_depth_checked(*node_id)?;
            let bus_depth = self.bus_depth_checked(*node_id)?;
            let vca_ids: Vec<VcaGroupId> = node.vca_memberships.iter().copied().collect();

            if vca_ids.len() > 1 {
                diagnostics.push(GainTreeDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    node_id: Some(*node_id),
                    vca_id: None,
                    message: format!(
                        "轨道节点 {}（{}）同时受 {} 个 VCA 编组叠加联动，合计偏移 {:.2} dB",
                        node_id.0,
                        node.label,
                        vca_ids.len(),
                        vca_offset_db
                    ),
                });
            }

            if effective_fader_db > self.config.headroom_warn_db
                || cumulative_output_db > self.config.headroom_warn_db
            {
                diagnostics.push(GainTreeDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    node_id: Some(*node_id),
                    vca_id: None,
                    message: format!(
                        "轨道节点 {}（{}）等效输出 {:.2} dB 超过净空警戒线 {:.2} dB，建议检查 VCA 与总线增益分级",
                        node_id.0,
                        node.label,
                        cumulative_output_db,
                        self.config.headroom_warn_db
                    ),
                });
            }

            effective_gains.insert(
                *node_id,
                EffectiveNodeGain {
                    node_id: *node_id,
                    local_fader_db: node.fader_db.as_f64(),
                    local_trim_db: node.trim_db.as_f64(),
                    vca_offset_db,
                    effective_fader_db,
                    bus_chain_gain_db,
                    cumulative_output_db,
                    linear_gain,
                    mute_state,
                    effective_post_fader_sends_db,
                    folder_depth,
                    bus_depth,
                    vca_ids,
                },
            );
        }

        for (vid, count) in vca_member_counts {
            if count == 0 {
                if let Some(vca) = self.vcas.get(&vid) {
                    diagnostics.push(GainTreeDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        node_id: None,
                        vca_id: Some(vid),
                        message: format!(
                            "VCA 编组 {}（{}）当前未绑定任何成员轨道，Spill 展开将为空集",
                            vid.0, vca.label
                        ),
                    });
                }
            }
        }

        Ok(GainTreeReport {
            effective_gains,
            topological_order: topo_order,
            diagnostics,
            total_nodes: self.nodes.len(),
            total_vcas: self.vcas.len(),
            active_solo_count: effective_solo_nodes.len(),
        })
    }

    pub fn compute_spill_plan(&self, state: &SpillState) -> Result<SpillViewPlan, GainTreeError> {
        self.validate()?;

        let ordered_tree = self.canonical_folder_order();

        let Some(active_vca) = state.active_vca else {
            let mut entries = Vec::with_capacity(ordered_tree.len());
            let mut visible_count = 0usize;
            let mut hidden_count = 0usize;
            for (node_id, depth) in ordered_tree {
                let visible = self.is_normally_visible(node_id);
                if visible {
                    visible_count += 1;
                } else {
                    hidden_count += 1;
                }
                entries.push(SpillViewEntry {
                    node_id,
                    folder_depth: depth,
                    is_direct_vca_member: false,
                    is_auto_unfolded_ancestor: false,
                    is_subtree_descendant: false,
                    visible,
                });
            }
            return Ok(SpillViewPlan {
                active_vca: None,
                layout_mode: state.layout_mode,
                pinned_vca_master: None,
                entries,
                auto_unfolded_folders: BTreeSet::new(),
                visible_count,
                hidden_count,
            });
        };

        if !self.vcas.contains_key(&active_vca) {
            return Err(GainTreeError::UnknownVca(active_vca));
        }

        let mut direct_members = BTreeSet::new();
        for (node_id, node) in &self.nodes {
            if node.vca_memberships.contains(&active_vca) {
                direct_members.insert(*node_id);
            }
        }

        let mut subtree_descendants = BTreeSet::new();
        if state.scope == SpillScope::MembersWithSubtree {
            for member_id in &direct_members {
                for desc in self.collect_folder_descendants(*member_id) {
                    if !direct_members.contains(&desc) {
                        subtree_descendants.insert(desc);
                    }
                }
            }
        }

        let mut auto_unfolded_folders = BTreeSet::new();
        let mut ancestor_folders = BTreeSet::new();
        if state.scope != SpillScope::DirectMembersOnly || state.auto_unfold_hidden_folders {
            let mut seeds = direct_members.clone();
            seeds.extend(subtree_descendants.iter().copied());
            for seed in seeds {
                let mut cursor = self.nodes.get(&seed).and_then(|n| n.parent_folder);
                while let Some(folder_id) = cursor {
                    ancestor_folders.insert(folder_id);
                    if state.auto_unfold_hidden_folders {
                        if let Some(folder_node) = self.nodes.get(&folder_id) {
                            if !folder_node.folder_expanded {
                                auto_unfolded_folders.insert(folder_id);
                            }
                        }
                    }
                    cursor = self.nodes.get(&folder_id).and_then(|n| n.parent_folder);
                }
            }
        }

        let mut entries = Vec::with_capacity(ordered_tree.len());
        let mut visible_count = 0usize;
        let mut hidden_count = 0usize;

        for (node_id, depth) in ordered_tree {
            let is_direct = direct_members.contains(&node_id);
            let is_desc = subtree_descendants.contains(&node_id);
            let is_auto_ancestor = auto_unfolded_folders.contains(&node_id);
            let is_ancestor = ancestor_folders.contains(&node_id);

            let included_in_spill = match state.scope {
                SpillScope::DirectMembersOnly => is_direct,
                SpillScope::MembersWithFolderAncestors => is_direct || is_ancestor,
                SpillScope::MembersWithSubtree => is_direct || is_ancestor || is_desc,
            };

            let visible = match state.layout_mode {
                SpillLayoutMode::FocusedZone => included_in_spill,
                SpillLayoutMode::InlineExpand => {
                    included_in_spill
                        || self.is_visible_with_unfolded(node_id, &auto_unfolded_folders)
                }
            };

            if visible {
                visible_count += 1;
            } else {
                hidden_count += 1;
            }

            entries.push(SpillViewEntry {
                node_id,
                folder_depth: depth,
                is_direct_vca_member: is_direct,
                is_auto_unfolded_ancestor: is_auto_ancestor,
                is_subtree_descendant: is_desc,
                visible,
            });
        }

        let pinned_vca_master = if state.show_vca_master_pinned {
            Some(active_vca)
        } else {
            None
        };

        Ok(SpillViewPlan {
            active_vca: Some(active_vca),
            layout_mode: state.layout_mode,
            pinned_vca_master,
            entries,
            auto_unfolded_folders,
            visible_count,
            hidden_count,
        })
    }

    pub fn coalesce_vca_into_members(
        &mut self,
        vca_id: VcaGroupId,
        policy: VcaCoalescePolicy,
    ) -> Result<CoalesceResult, GainTreeError> {
        self.validate()?;

        let Some(vca_delta) = self.vcas.get(&vca_id).map(VcaMasterSpec::total_offset_db) else {
            return Err(GainTreeError::UnknownVca(vca_id));
        };

        let member_ids: Vec<NodeId> = self
            .nodes
            .iter()
            .filter_map(|(nid, node)| {
                if node.vca_memberships.contains(&vca_id) {
                    Some(*nid)
                } else {
                    None
                }
            })
            .collect();

        let applied_delta = match policy {
            VcaCoalescePolicy::AdditiveTrim => vca_delta,
            VcaCoalescePolicy::PreserveMemberCeiling => {
                if member_ids.is_empty() {
                    vca_delta
                } else if vca_delta > 0.0 {
                    let mut max_headroom = vca_delta;
                    for nid in &member_ids {
                        if let Some(node) = self.nodes.get(nid) {
                            let room = (self.config.max_gain_db - node.fader_db.as_f64()).max(0.0);
                            if room < max_headroom {
                                max_headroom = room;
                            }
                        }
                    }
                    max_headroom
                } else if vca_delta < 0.0 {
                    let mut min_drop = vca_delta;
                    for nid in &member_ids {
                        if let Some(node) = self.nodes.get(nid) {
                            let room = (self.config.min_gain_db - node.fader_db.as_f64()).min(0.0);
                            if room > min_drop {
                                min_drop = room;
                            }
                        }
                    }
                    min_drop
                } else {
                    0.0
                }
            }
        };

        let residual_vca_db = vca_delta - applied_delta;
        let mut updated_tracks = BTreeMap::new();
        let mut clamped_tracks = BTreeSet::new();

        for nid in member_ids {
            if let Some(node) = self.nodes.get_mut(&nid) {
                let raw = node.fader_db.as_f64() + applied_delta;
                let clamped = raw.clamp(self.config.min_gain_db, self.config.max_gain_db);
                if (clamped - raw).abs() > 1e-9 {
                    clamped_tracks.insert(nid);
                }
                node.fader_db = GainDb(clamped);
                updated_tracks.insert(nid, clamped);
            }
        }

        if let Some(vca) = self.vcas.get_mut(&vca_id) {
            let safe_residual =
                residual_vca_db.clamp(self.config.min_gain_db, self.config.max_gain_db);
            vca.fader_db = GainDb(safe_residual);
            vca.automation_trim_db = GainDb::unity();
        }

        Ok(CoalesceResult {
            vca_id,
            updated_tracks,
            clamped_tracks,
            residual_vca_db,
        })
    }

    fn folder_depth_checked(&self, start: NodeId) -> Result<usize, GainTreeError> {
        let mut visited = BTreeSet::new();
        let mut depth = 0usize;
        let mut cursor = Some(start);
        while let Some(curr) = cursor {
            if !visited.insert(curr) {
                return Err(GainTreeError::FolderHierarchyCycle { start });
            }
            if let Some(node) = self.nodes.get(&curr) {
                if let Some(parent) = node.parent_folder {
                    depth += 1;
                    cursor = Some(parent);
                } else {
                    cursor = None;
                }
            } else {
                cursor = None;
            }
        }
        Ok(depth)
    }

    fn bus_depth_checked(&self, start: NodeId) -> Result<usize, GainTreeError> {
        let mut visited = BTreeSet::new();
        let mut depth = 0usize;
        let mut cursor = Some(start);
        while let Some(curr) = cursor {
            if !visited.insert(curr) {
                return Err(GainTreeError::AudioBusCycle { start });
            }
            if let Some(node) = self.nodes.get(&curr) {
                if let Some(target) = node.audio_bus_target {
                    depth += 1;
                    cursor = Some(target);
                } else {
                    cursor = None;
                }
            } else {
                cursor = None;
            }
        }
        Ok(depth)
    }

    fn compute_bus_topological_order(&self) -> Result<Vec<NodeId>, GainTreeError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();

        for node_id in self.nodes.keys() {
            indegree.insert(*node_id, 0);
            outgoing.insert(*node_id, Vec::new());
        }

        for (node_id, node) in &self.nodes {
            if let Some(target) = node.audio_bus_target {
                if let Some(list) = outgoing.get_mut(node_id) {
                    list.push(target);
                }
                if let Some(deg) = indegree.get_mut(&target) {
                    *deg += 1;
                }
            }
        }

        let mut ready: BTreeSet<NodeId> = indegree
            .iter()
            .filter_map(|(nid, deg)| if *deg == 0 { Some(*nid) } else { None })
            .collect();

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(curr) = ready.pop_first() {
            order.push(curr);
            if let Some(targets) = outgoing.get(&curr) {
                for target in targets {
                    if let Some(deg) = indegree.get_mut(target) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(*target);
                        }
                    }
                }
            }
        }

        if order.len() != self.nodes.len() {
            let stuck = self
                .nodes
                .keys()
                .find(|nid| !order.contains(nid))
                .copied()
                .map_or(NodeId(0), |nid| nid);
            return Err(GainTreeError::AudioBusCycle { start: stuck });
        }

        Ok(order)
    }

    fn collect_folder_descendants(&self, root: NodeId) -> Vec<NodeId> {
        let mut children_map: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for (nid, node) in &self.nodes {
            if let Some(parent) = node.parent_folder {
                children_map.entry(parent).or_default().push(*nid);
            }
        }

        let mut result = Vec::new();
        let mut queue = VecDeque::new();
        queue.push_back(root);
        while let Some(curr) = queue.pop_front() {
            if let Some(children) = children_map.get(&curr) {
                for child in children {
                    result.push(*child);
                    queue.push_back(*child);
                }
            }
        }
        result
    }

    fn resolve_mute_state(
        &self,
        node_id: NodeId,
        any_solo_active: bool,
        effective_solo_nodes: &BTreeSet<NodeId>,
        solo_carrier_buses: &BTreeSet<NodeId>,
    ) -> MuteState {
        let Some(node) = self.nodes.get(&node_id) else {
            return MuteState::ExplicitMuted;
        };

        if node.muted {
            return MuteState::ExplicitMuted;
        }

        let vca_muted = node
            .vca_memberships
            .iter()
            .any(|vid| self.vcas.get(vid).is_some_and(|v| v.muted));
        if vca_muted {
            return MuteState::ImplicitMuted;
        }

        let mut folder_cursor = node.parent_folder;
        while let Some(folder_id) = folder_cursor {
            if let Some(folder_node) = self.nodes.get(&folder_id) {
                if folder_node.muted {
                    return MuteState::ImplicitMuted;
                }
                let folder_vca_muted = folder_node
                    .vca_memberships
                    .iter()
                    .any(|vid| self.vcas.get(vid).is_some_and(|v| v.muted));
                if folder_vca_muted {
                    return MuteState::ImplicitMuted;
                }
                folder_cursor = folder_node.parent_folder;
            } else {
                folder_cursor = None;
            }
        }

        if any_solo_active
            && node.solo_mode != SoloMode::SoloSafe
            && !effective_solo_nodes.contains(&node_id)
            && !solo_carrier_buses.contains(&node_id)
        {
            return MuteState::ImplicitMuted;
        }

        MuteState::Active
    }

    fn canonical_folder_order(&self) -> Vec<(NodeId, usize)> {
        let mut children_map: BTreeMap<Option<NodeId>, Vec<NodeId>> = BTreeMap::new();
        for (nid, node) in &self.nodes {
            children_map
                .entry(node.parent_folder)
                .or_default()
                .push(*nid);
        }

        let mut result = Vec::with_capacity(self.nodes.len());
        self.visit_folder_dfs(None, 0, &children_map, &mut result);
        result
    }

    fn visit_folder_dfs(
        &self,
        parent: Option<NodeId>,
        depth: usize,
        children_map: &BTreeMap<Option<NodeId>, Vec<NodeId>>,
        out: &mut Vec<(NodeId, usize)>,
    ) {
        if let Some(children) = children_map.get(&parent) {
            for child in children {
                out.push((*child, depth));
                self.visit_folder_dfs(Some(*child), depth + 1, children_map, out);
            }
        }
    }

    fn is_normally_visible(&self, node_id: NodeId) -> bool {
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        while let Some(folder_id) = cursor {
            if let Some(folder_node) = self.nodes.get(&folder_id) {
                if !folder_node.folder_expanded {
                    return false;
                }
                cursor = folder_node.parent_folder;
            } else {
                cursor = None;
            }
        }
        true
    }

    fn is_visible_with_unfolded(
        &self,
        node_id: NodeId,
        unfolded_override: &BTreeSet<NodeId>,
    ) -> bool {
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        while let Some(folder_id) = cursor {
            if let Some(folder_node) = self.nodes.get(&folder_id) {
                if !folder_node.folder_expanded && !unfolded_override.contains(&folder_id) {
                    return false;
                }
                cursor = folder_node.parent_folder;
            } else {
                cursor = None;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
