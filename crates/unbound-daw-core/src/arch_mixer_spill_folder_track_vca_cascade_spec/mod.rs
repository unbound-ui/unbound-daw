use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SPEC_CODE: &str = "ARCH-W321";
const SCHEMA_VERSION: &str = "ARCH_MIXER_SPILL_VCA_CASCADE_SPEC_V1";
const MAX_FOLDER_DEPTH: usize = 16;
const MAX_VCA_CASCADE_DEPTH: usize = 8;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const SILENCE_THRESHOLD_DB: f64 = -144.0;
const MAX_SPILL_HISTORY: usize = 64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MixerNodeId(pub u64);

impl fmt::Display for MixerNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "N{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecMetadata {
    pub spec_code: String,
    pub schema_version: String,
    pub max_folder_depth: usize,
    pub max_vca_cascade_depth: usize,
    pub min_gain_db_millidb: i64,
    pub max_gain_db_millidb: i64,
}

impl SpecMetadata {
    pub fn current() -> Self {
        Self {
            spec_code: String::from(SPEC_CODE),
            schema_version: String::from(SCHEMA_VERSION),
            max_folder_depth: MAX_FOLDER_DEPTH,
            max_vca_cascade_depth: MAX_VCA_CASCADE_DEPTH,
            min_gain_db_millidb: (MIN_GAIN_DB * 1000.0) as i64,
            max_gain_db_millidb: (MAX_GAIN_DB * 1000.0) as i64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    Audio,
    Instrument,
    Aux,
    Bus,
    Folder,
    FolderBus,
    VcaMaster,
    MasterOut,
}

impl ChannelKind {
    pub fn is_folder_kind(self) -> bool {
        matches!(self, Self::Folder | Self::FolderBus)
    }

    pub fn is_vca_kind(self) -> bool {
        matches!(self, Self::VcaMaster)
    }

    pub fn can_be_vca_slave(self) -> bool {
        !matches!(self, Self::MasterOut)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Aux => "辅助轨",
            Self::Bus => "总线轨",
            Self::Folder => "纯文件夹轨",
            Self::FolderBus => "总线文件夹轨",
            Self::VcaMaster => "VCA 主控轨",
            Self::MasterOut => "主输出轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMode {
    SoloInPlace,
    PreFaderListen,
    AfterFaderListen,
}

impl SoloMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoloInPlace => "就地独奏",
            Self::PreFaderListen => "推子前监听",
            Self::AfterFaderListen => "推子后监听",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpillMode {
    NormalHierarchy,
    ExclusiveVcaSpill,
    ExclusiveFolderSpill,
    SplitZoneSpill,
    PinnedAndSpill,
}

impl SpillMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalHierarchy => "常规层级视图",
            Self::ExclusiveVcaSpill => "独占 VCA 展开视图",
            Self::ExclusiveFolderSpill => "独占文件夹展开视图",
            Self::SplitZoneSpill => "分区联动展开视图",
            Self::PinnedAndSpill => "置顶与展开混合视图",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpillZone {
    Left,
    Center,
    Right,
}

impl SpillZone {
    pub fn complement(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Center => Self::Left,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BankScrollPolicy {
    ClampToBounds,
    FocusFollowSpill,
    PageStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteSource {
    ExplicitChannel,
    FolderAncestor,
    VcaMasterCascade,
    SoloInPlaceDim,
}

impl MuteSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExplicitChannel => "轨道手动静音",
            Self::FolderAncestor => "父级文件夹静音继承",
            Self::VcaMasterCascade => "VCA 级联静音继承",
            Self::SoloInPlaceDim => "就地独奏非目标压制",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MixerSpillVcaError {
    DuplicateNodeId(MixerNodeId),
    NodeNotFound(MixerNodeId),
    EmptyNodeName(MixerNodeId),
    InvalidNodeKind {
        node_id: MixerNodeId,
        expected_zh: &'static str,
        actual: ChannelKind,
    },
    FolderCycleDetected {
        child_id: MixerNodeId,
        folder_id: MixerNodeId,
    },
    FolderDepthExceeded {
        node_id: MixerNodeId,
        depth: usize,
        limit: usize,
    },
    VcaCycleDetected {
        vca_id: MixerNodeId,
        member_id: MixerNodeId,
    },
    VcaCascadeDepthExceeded {
        node_id: MixerNodeId,
        depth: usize,
        limit: usize,
    },
    VcaSlaveNotAllowed {
        member_id: MixerNodeId,
        kind: ChannelKind,
    },
    NonFiniteGain {
        value_debug: String,
    },
    GainOutOfRange {
        db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidBankConfiguration {
        bank_size: usize,
        reserved_slots: usize,
    },
    SpillHistoryEmpty,
    CoalesceNoMembers(MixerNodeId),
    SnapshotVerificationFailed {
        expected_fingerprint: String,
        actual_fingerprint: String,
    },
    SnapshotSchemaMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for MixerSpillVcaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNodeId(id) => write!(f, "调音台节点标识重复：{}", id),
            Self::NodeNotFound(id) => write!(f, "未找到指定的调音台节点：{}", id),
            Self::EmptyNodeName(id) => write!(f, "调音台节点名称不能为空：{}", id),
            Self::InvalidNodeKind {
                node_id,
                expected_zh,
                actual,
            } => write!(
                f,
                "调音台节点 {} 类型不匹配：期望{}，实际为{}",
                node_id,
                expected_zh,
                actual.label_zh()
            ),
            Self::FolderCycleDetected {
                child_id,
                folder_id,
            } => write!(
                f,
                "检测到文件夹轨道层级循环：节点 {} 无法挂载到文件夹 {}",
                child_id, folder_id
            ),
            Self::FolderDepthExceeded {
                node_id,
                depth,
                limit,
            } => write!(
                f,
                "文件夹轨道嵌套深度超限：节点 {} 深度为 {}，最大允许 {}",
                node_id, depth, limit
            ),
            Self::VcaCycleDetected { vca_id, member_id } => write!(
                f,
                "检测到 VCA 级联图循环：VCA {} 无法将节点 {} 设为成员",
                vca_id, member_id
            ),
            Self::VcaCascadeDepthExceeded {
                node_id,
                depth,
                limit,
            } => write!(
                f,
                "VCA 级联深度超限：节点 {} 级联深度为 {}，最大允许 {}",
                node_id, depth, limit
            ),
            Self::VcaSlaveNotAllowed { member_id, kind } => write!(
                f,
                "节点 {}（{}）不允许作为 VCA 受控成员",
                member_id,
                kind.label_zh()
            ),
            Self::NonFiniteGain { value_debug } => {
                write!(
                    f,
                    "增益数值非法，必须为有限数值或负无穷静音：{}",
                    value_debug
                )
            }
            Self::GainOutOfRange { db, min_db, max_db } => write!(
                f,
                "增益值 {:.2} dB 超出允许范围 [{:.1}, {:.1}] dB",
                db, min_db, max_db
            ),
            Self::InvalidBankConfiguration {
                bank_size,
                reserved_slots,
            } => write!(
                f,
                "硬件推子库配置无效：总槽位数 {} 必须大于保留主控槽位数 {} 且至少为 1",
                bank_size, reserved_slots
            ),
            Self::SpillHistoryEmpty => write!(f, "展开视图历史栈为空，无法执行回退操作"),
            Self::CoalesceNoMembers(vca_id) => {
                write!(f, "VCA 主控 {} 当前没有可合并的直接受控成员", vca_id)
            }
            Self::SnapshotVerificationFailed {
                expected_fingerprint,
                actual_fingerprint,
            } => write!(
                f,
                "控台状态快照完整性校验失败：期望指纹 {}，实际计算指纹 {}",
                expected_fingerprint, actual_fingerprint
            ),
            Self::SnapshotSchemaMismatch { expected, actual } => write!(
                f,
                "控台状态快照协议版本不匹配：期望 {}，实际为 {}",
                expected, actual
            ),
        }
    }
}

impl std::error::Error for MixerSpillVcaError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainDb {
    db: f64,
}

impl GainDb {
    pub fn unity() -> Self {
        Self { db: 0.0 }
    }

    pub fn silence() -> Self {
        Self {
            db: f64::NEG_INFINITY,
        }
    }

    pub fn from_db(db: f64) -> Result<Self, MixerSpillVcaError> {
        if db.is_nan() || db == f64::INFINITY {
            return Err(MixerSpillVcaError::NonFiniteGain {
                value_debug: format!("{:?}", db),
            });
        }
        if db == f64::NEG_INFINITY || db <= SILENCE_THRESHOLD_DB {
            return Ok(Self::silence());
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
            return Err(MixerSpillVcaError::GainOutOfRange {
                db,
                min_db: MIN_GAIN_DB,
                max_db: MAX_GAIN_DB,
            });
        }
        let normalized = if db == 0.0 { 0.0 } else { db };
        Ok(Self { db: normalized })
    }

    pub fn is_silence(self) -> bool {
        self.db == f64::NEG_INFINITY || self.db <= SILENCE_THRESHOLD_DB
    }

    pub fn as_db(self) -> f64 {
        self.db
    }

    pub fn to_millidb_i64(self) -> i64 {
        if self.is_silence() {
            i64::MIN
        } else {
            (self.db * 1000.0).round() as i64
        }
    }

    pub fn linear_amplitude(self) -> f64 {
        if self.is_silence() {
            0.0
        } else {
            10.0_f64.powf(self.db / 20.0)
        }
    }

    pub fn combine_cascade(self, other: Self) -> (Self, bool) {
        if self.is_silence() || other.is_silence() {
            return (Self::silence(), false);
        }
        let sum = self.db + other.db;
        if sum <= SILENCE_THRESHOLD_DB {
            (Self::silence(), true)
        } else if sum > MAX_GAIN_DB {
            (Self { db: MAX_GAIN_DB }, true)
        } else {
            let normalized = if sum.abs() < 1e-12 { 0.0 } else { sum };
            (Self { db: normalized }, false)
        }
    }

    pub fn canonical_bits(self) -> u64 {
        if self.is_silence() {
            f64::NEG_INFINITY.to_bits()
        } else {
            let rounded = (self.db * 1000.0).round() / 1000.0;
            let normalized = if rounded == 0.0 { 0.0 } else { rounded };
            normalized.to_bits()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripNode {
    pub id: MixerNodeId,
    pub name: String,
    pub kind: ChannelKind,
    pub order_index: u32,
    pub parent_folder: Option<MixerNodeId>,
    pub base_gain: GainDb,
    pub automation_trim: GainDb,
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub pinned: bool,
    pub vca_masters: BTreeSet<MixerNodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderState {
    pub expanded: bool,
    pub mute_propagates: bool,
    pub solo_propagates: bool,
    pub spill_priority: u16,
    pub children: BTreeSet<MixerNodeId>,
}

impl FolderState {
    fn new_default() -> Self {
        Self {
            expanded: true,
            mute_propagates: true,
            solo_propagates: true,
            spill_priority: 100,
            children: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaState {
    pub cascade_gain: GainDb,
    pub trim_offset: GainDb,
    pub muted: bool,
    pub soloed: bool,
    pub spill_open: bool,
    pub parent_vcas: BTreeSet<MixerNodeId>,
    pub direct_members: BTreeSet<MixerNodeId>,
}

impl VcaState {
    fn new_default() -> Self {
        Self {
            cascade_gain: GainDb::unity(),
            trim_offset: GainDb::unity(),
            muted: false,
            soloed: false,
            spill_open: false,
            parent_vcas: BTreeSet::new(),
            direct_members: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillViewState {
    pub mode: SpillMode,
    pub active_target: Option<MixerNodeId>,
    pub split_zone: SpillZone,
    pub include_nested_descendants: bool,
    pub keep_pinned_visible: bool,
    pub bank_offset: usize,
}

impl SpillViewState {
    pub fn normal_default() -> Self {
        Self {
            mode: SpillMode::NormalHierarchy,
            active_target: None,
            split_zone: SpillZone::Left,
            include_nested_descendants: true,
            keep_pinned_visible: true,
            bank_offset: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareBankConfig {
    pub bank_size: usize,
    pub reserved_master_slots: usize,
    pub scroll_policy: BankScrollPolicy,
}

impl HardwareBankConfig {
    pub fn default_16_channel() -> Self {
        Self {
            bank_size: 16,
            reserved_master_slots: 1,
            scroll_policy: BankScrollPolicy::FocusFollowSpill,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaContribution {
    pub vca_id: MixerNodeId,
    pub cascade_depth: usize,
    pub master_gain: GainDb,
    pub trim_offset: GainDb,
    pub muted: bool,
    pub soloed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveChannelState {
    pub node_id: MixerNodeId,
    pub base_gain: GainDb,
    pub automation_trim: GainDb,
    pub vca_cascade_gain: GainDb,
    pub effective_gain: GainDb,
    pub effective_linear: f64,
    pub gain_clamped: bool,
    pub is_effectively_muted: bool,
    pub mute_sources: BTreeSet<MuteSource>,
    pub is_effectively_soloed: bool,
    pub is_audible: bool,
    pub contributing_vcas: Vec<VcaContribution>,
    pub ancestor_folders: Vec<MixerNodeId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaCoalesceEntry {
    pub member_id: MixerNodeId,
    pub member_kind: ChannelKind,
    pub previous_gain: GainDb,
    pub coalesced_gain: GainDb,
    pub gain_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaCoalescePlan {
    pub vca_id: MixerNodeId,
    pub vca_total_offset: GainDb,
    pub entries: Vec<VcaCoalesceEntry>,
    pub any_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleStrip {
    pub node_id: MixerNodeId,
    pub display_slot: usize,
    pub zone: SpillZone,
    pub indent_depth: usize,
    pub is_pinned: bool,
    pub is_spill_root: bool,
    pub is_spill_member: bool,
    pub is_folder_header: bool,
    pub is_folder_expanded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillLayoutResult {
    pub mode: SpillMode,
    pub active_target: Option<MixerNodeId>,
    pub strips: Vec<VisibleStrip>,
    pub hidden_count: usize,
    pub total_nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSlotAssignment {
    pub fader_index: usize,
    pub node_id: Option<MixerNodeId>,
    pub is_reserved_master_slot: bool,
    pub zone: SpillZone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaderBankSnapshot {
    pub bank_size: usize,
    pub bank_offset: usize,
    pub total_scrollable_strips: usize,
    pub assignments: Vec<BankSlotAssignment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub node_id: Option<MixerNodeId>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyAuditReport {
    pub total_nodes: usize,
    pub folder_count: usize,
    pub vca_count: usize,
    pub max_observed_folder_depth: usize,
    pub max_observed_vca_depth: usize,
    pub diamond_vca_member_count: usize,
    pub findings: Vec<AuditFinding>,
    pub is_clean: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleSnapshot {
    pub spec_code: String,
    pub schema_version: String,
    pub node_count: usize,
    pub folder_count: usize,
    pub vca_count: usize,
    pub active_spill_mode: SpillMode,
    pub active_spill_target: Option<MixerNodeId>,
    pub visible_strip_ids: Vec<MixerNodeId>,
    pub effective_gains_millidb: BTreeMap<MixerNodeId, i64>,
    pub fingerprint_hex: String,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct MixerConsoleEngine {
    nodes: BTreeMap<MixerNodeId, ChannelStripNode>,
    folders: BTreeMap<MixerNodeId, FolderState>,
    vcas: BTreeMap<MixerNodeId, VcaState>,
    solo_mode: SoloMode,
    spill_state: SpillViewState,
    spill_history: Vec<SpillViewState>,
    bank_config: HardwareBankConfig,
}

impl MixerConsoleEngine {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            folders: BTreeMap::new(),
            vcas: BTreeMap::new(),
            solo_mode: SoloMode::SoloInPlace,
            spill_state: SpillViewState::normal_default(),
            spill_history: Vec::new(),
            bank_config: HardwareBankConfig::default_16_channel(),
        }
    }

    pub fn metadata(&self) -> SpecMetadata {
        SpecMetadata::current()
    }

    pub fn solo_mode(&self) -> SoloMode {
        self.solo_mode
    }

    pub fn set_solo_mode(&mut self, mode: SoloMode) {
        self.solo_mode = mode;
    }

    pub fn spill_state(&self) -> &SpillViewState {
        &self.spill_state
    }

    pub fn spill_history_len(&self) -> usize {
        self.spill_history.len()
    }

    pub fn bank_config(&self) -> HardwareBankConfig {
        self.bank_config
    }

    pub fn get_node(&self, node_id: MixerNodeId) -> Option<&ChannelStripNode> {
        self.nodes.get(&node_id)
    }

    pub fn get_folder_state(&self, folder_id: MixerNodeId) -> Option<&FolderState> {
        self.folders.get(&folder_id)
    }

    pub fn get_vca_state(&self, vca_id: MixerNodeId) -> Option<&VcaState> {
        self.vcas.get(&vca_id)
    }

    pub fn register_channel(
        &mut self,
        id: MixerNodeId,
        name: &str,
        kind: ChannelKind,
        order_index: u32,
    ) -> Result<(), MixerSpillVcaError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MixerSpillVcaError::EmptyNodeName(id));
        }
        if self.nodes.contains_key(&id) {
            return Err(MixerSpillVcaError::DuplicateNodeId(id));
        }
        let node = ChannelStripNode {
            id,
            name: String::from(trimmed),
            kind,
            order_index,
            parent_folder: None,
            base_gain: GainDb::unity(),
            automation_trim: GainDb::unity(),
            muted: false,
            soloed: false,
            solo_safe: matches!(kind, ChannelKind::MasterOut),
            pinned: matches!(kind, ChannelKind::MasterOut),
            vca_masters: BTreeSet::new(),
        };
        self.nodes.insert(id, node);
        if kind.is_folder_kind() {
            self.folders.insert(id, FolderState::new_default());
        }
        if kind.is_vca_kind() {
            self.vcas.insert(id, VcaState::new_default());
        }
        Ok(())
    }

    pub fn attach_to_folder(
        &mut self,
        child_id: MixerNodeId,
        folder_id: MixerNodeId,
    ) -> Result<(), MixerSpillVcaError> {
        let child_kind = self
            .nodes
            .get(&child_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(child_id))?
            .kind;
        if matches!(child_kind, ChannelKind::MasterOut) {
            return Err(MixerSpillVcaError::InvalidNodeKind {
                node_id: child_id,
                expected_zh: "非主输出轨道",
                actual: child_kind,
            });
        }
        let folder_kind = self
            .nodes
            .get(&folder_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(folder_id))?
            .kind;
        if !folder_kind.is_folder_kind() {
            return Err(MixerSpillVcaError::InvalidNodeKind {
                node_id: folder_id,
                expected_zh: "文件夹轨道",
                actual: folder_kind,
            });
        }
        if child_id == folder_id {
            return Err(MixerSpillVcaError::FolderCycleDetected {
                child_id,
                folder_id,
            });
        }

        let mut cursor = Some(folder_id);
        let mut ancestor_depth = 1usize;
        let mut visited = BTreeSet::new();
        while let Some(curr) = cursor {
            if curr == child_id {
                return Err(MixerSpillVcaError::FolderCycleDetected {
                    child_id,
                    folder_id,
                });
            }
            if !visited.insert(curr) {
                return Err(MixerSpillVcaError::FolderCycleDetected {
                    child_id,
                    folder_id,
                });
            }
            if let Some(node) = self.nodes.get(&curr) {
                cursor = node.parent_folder;
                if cursor.is_some() {
                    ancestor_depth += 1;
                }
            } else {
                cursor = None;
            }
        }

        let child_subtree_height = self.folder_subtree_height(child_id);
        let resulting_depth = ancestor_depth + child_subtree_height;
        if resulting_depth > MAX_FOLDER_DEPTH {
            return Err(MixerSpillVcaError::FolderDepthExceeded {
                node_id: child_id,
                depth: resulting_depth,
                limit: MAX_FOLDER_DEPTH,
            });
        }

        let old_parent = self.nodes.get(&child_id).and_then(|n| n.parent_folder);
        if let Some(prev_folder) = old_parent {
            if let Some(state) = self.folders.get_mut(&prev_folder) {
                state.children.remove(&child_id);
            }
        }
        if let Some(node) = self.nodes.get_mut(&child_id) {
            node.parent_folder = Some(folder_id);
        }
        if let Some(folder_state) = self.folders.get_mut(&folder_id) {
            folder_state.children.insert(child_id);
        }
        Ok(())
    }

    pub fn detach_from_folder(&mut self, child_id: MixerNodeId) -> Result<(), MixerSpillVcaError> {
        let old_parent = self
            .nodes
            .get(&child_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(child_id))?
            .parent_folder;
        if let Some(prev_folder) = old_parent {
            if let Some(state) = self.folders.get_mut(&prev_folder) {
                state.children.remove(&child_id);
            }
            if let Some(node) = self.nodes.get_mut(&child_id) {
                node.parent_folder = None;
            }
        }
        Ok(())
    }

    pub fn attach_vca_member(
        &mut self,
        vca_id: MixerNodeId,
        member_id: MixerNodeId,
    ) -> Result<(), MixerSpillVcaError> {
        let vca_kind = self
            .nodes
            .get(&vca_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(vca_id))?
            .kind;
        if !vca_kind.is_vca_kind() {
            return Err(MixerSpillVcaError::InvalidNodeKind {
                node_id: vca_id,
                expected_zh: "VCA 主控轨",
                actual: vca_kind,
            });
        }
        let member_kind = self
            .nodes
            .get(&member_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(member_id))?
            .kind;
        if !member_kind.can_be_vca_slave() {
            return Err(MixerSpillVcaError::VcaSlaveNotAllowed {
                member_id,
                kind: member_kind,
            });
        }
        if vca_id == member_id {
            return Err(MixerSpillVcaError::VcaCycleDetected { vca_id, member_id });
        }

        if member_kind.is_vca_kind() && self.is_vca_ancestor(member_id, vca_id) {
            return Err(MixerSpillVcaError::VcaCycleDetected { vca_id, member_id });
        }

        let upstream_depth = self.vca_upstream_depth(vca_id);
        let downstream_depth = if member_kind.is_vca_kind() {
            self.vca_downstream_depth(member_id)
        } else {
            0
        };
        let total_cascade_depth = upstream_depth + 1 + downstream_depth;
        if total_cascade_depth > MAX_VCA_CASCADE_DEPTH {
            return Err(MixerSpillVcaError::VcaCascadeDepthExceeded {
                node_id: member_id,
                depth: total_cascade_depth,
                limit: MAX_VCA_CASCADE_DEPTH,
            });
        }

        if let Some(vca_state) = self.vcas.get_mut(&vca_id) {
            vca_state.direct_members.insert(member_id);
        }
        if let Some(member_node) = self.nodes.get_mut(&member_id) {
            member_node.vca_masters.insert(vca_id);
        }
        if member_kind.is_vca_kind() {
            if let Some(child_vca) = self.vcas.get_mut(&member_id) {
                child_vca.parent_vcas.insert(vca_id);
            }
        }
        Ok(())
    }

    pub fn detach_vca_member(
        &mut self,
        vca_id: MixerNodeId,
        member_id: MixerNodeId,
    ) -> Result<(), MixerSpillVcaError> {
        if !self.nodes.contains_key(&vca_id) {
            return Err(MixerSpillVcaError::NodeNotFound(vca_id));
        }
        if !self.nodes.contains_key(&member_id) {
            return Err(MixerSpillVcaError::NodeNotFound(member_id));
        }
        if let Some(vca_state) = self.vcas.get_mut(&vca_id) {
            vca_state.direct_members.remove(&member_id);
        }
        if let Some(member_node) = self.nodes.get_mut(&member_id) {
            member_node.vca_masters.remove(&vca_id);
        }
        if let Some(child_vca) = self.vcas.get_mut(&member_id) {
            child_vca.parent_vcas.remove(&vca_id);
        }
        Ok(())
    }

    pub fn set_channel_gain(
        &mut self,
        node_id: MixerNodeId,
        gain: GainDb,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.base_gain = gain;
        if node.kind.is_vca_kind() {
            if let Some(vca) = self.vcas.get_mut(&node_id) {
                vca.cascade_gain = gain;
            }
        }
        Ok(())
    }

    pub fn set_channel_trim(
        &mut self,
        node_id: MixerNodeId,
        trim: GainDb,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.automation_trim = trim;
        if node.kind.is_vca_kind() {
            if let Some(vca) = self.vcas.get_mut(&node_id) {
                vca.trim_offset = trim;
            }
        }
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        node_id: MixerNodeId,
        muted: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.muted = muted;
        if node.kind.is_vca_kind() {
            if let Some(vca) = self.vcas.get_mut(&node_id) {
                vca.muted = muted;
            }
        }
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        node_id: MixerNodeId,
        soloed: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.soloed = soloed;
        if node.kind.is_vca_kind() {
            if let Some(vca) = self.vcas.get_mut(&node_id) {
                vca.soloed = soloed;
            }
        }
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        node_id: MixerNodeId,
        solo_safe: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_channel_pinned(
        &mut self,
        node_id: MixerNodeId,
        pinned: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;
        node.pinned = pinned;
        Ok(())
    }

    pub fn set_folder_propagation(
        &mut self,
        folder_id: MixerNodeId,
        mute_propagates: bool,
        solo_propagates: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let folder =
            self.folders
                .get_mut(&folder_id)
                .ok_or_else(|| match self.nodes.get(&folder_id) {
                    Some(n) => MixerSpillVcaError::InvalidNodeKind {
                        node_id: folder_id,
                        expected_zh: "文件夹轨道",
                        actual: n.kind,
                    },
                    None => MixerSpillVcaError::NodeNotFound(folder_id),
                })?;
        folder.mute_propagates = mute_propagates;
        folder.solo_propagates = solo_propagates;
        Ok(())
    }

    pub fn set_folder_expanded(
        &mut self,
        folder_id: MixerNodeId,
        expanded: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let folder =
            self.folders
                .get_mut(&folder_id)
                .ok_or_else(|| match self.nodes.get(&folder_id) {
                    Some(n) => MixerSpillVcaError::InvalidNodeKind {
                        node_id: folder_id,
                        expected_zh: "文件夹轨道",
                        actual: n.kind,
                    },
                    None => MixerSpillVcaError::NodeNotFound(folder_id),
                })?;
        folder.expanded = expanded;
        Ok(())
    }

    pub fn toggle_folder_expanded(
        &mut self,
        folder_id: MixerNodeId,
    ) -> Result<bool, MixerSpillVcaError> {
        let folder =
            self.folders
                .get_mut(&folder_id)
                .ok_or_else(|| match self.nodes.get(&folder_id) {
                    Some(n) => MixerSpillVcaError::InvalidNodeKind {
                        node_id: folder_id,
                        expected_zh: "文件夹轨道",
                        actual: n.kind,
                    },
                    None => MixerSpillVcaError::NodeNotFound(folder_id),
                })?;
        folder.expanded = !folder.expanded;
        Ok(folder.expanded)
    }

    pub fn set_folder_expanded_recursive(
        &mut self,
        folder_id: MixerNodeId,
        expanded: bool,
    ) -> Result<usize, MixerSpillVcaError> {
        if !self.folders.contains_key(&folder_id) {
            return match self.nodes.get(&folder_id) {
                Some(n) => Err(MixerSpillVcaError::InvalidNodeKind {
                    node_id: folder_id,
                    expected_zh: "文件夹轨道",
                    actual: n.kind,
                }),
                None => Err(MixerSpillVcaError::NodeNotFound(folder_id)),
            };
        }
        let mut stack = vec![folder_id];
        let mut visited = BTreeSet::new();
        let mut updated = 0usize;
        while let Some(curr) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            if let Some(folder) = self.folders.get_mut(&curr) {
                folder.expanded = expanded;
                updated += 1;
                let children: Vec<MixerNodeId> = folder.children.iter().copied().collect();
                for child in children {
                    if self.folders.contains_key(&child) {
                        stack.push(child);
                    }
                }
            }
        }
        Ok(updated)
    }

    pub fn enter_vca_spill(
        &mut self,
        vca_id: MixerNodeId,
        mode: SpillMode,
        split_zone: SpillZone,
        include_nested_descendants: bool,
        keep_pinned_visible: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get(&vca_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(vca_id))?;
        if !node.kind.is_vca_kind() {
            return Err(MixerSpillVcaError::InvalidNodeKind {
                node_id: vca_id,
                expected_zh: "VCA 主控轨",
                actual: node.kind,
            });
        }
        self.push_spill_history();
        for (id, vca) in self.vcas.iter_mut() {
            vca.spill_open = *id == vca_id;
        }
        let effective_mode = match mode {
            SpillMode::NormalHierarchy | SpillMode::ExclusiveFolderSpill => {
                SpillMode::ExclusiveVcaSpill
            }
            other => other,
        };
        self.spill_state = SpillViewState {
            mode: effective_mode,
            active_target: Some(vca_id),
            split_zone,
            include_nested_descendants,
            keep_pinned_visible,
            bank_offset: 0,
        };
        Ok(())
    }

    pub fn enter_folder_spill(
        &mut self,
        folder_id: MixerNodeId,
        mode: SpillMode,
        split_zone: SpillZone,
        include_nested_descendants: bool,
        keep_pinned_visible: bool,
    ) -> Result<(), MixerSpillVcaError> {
        let node = self
            .nodes
            .get(&folder_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(folder_id))?;
        if !node.kind.is_folder_kind() {
            return Err(MixerSpillVcaError::InvalidNodeKind {
                node_id: folder_id,
                expected_zh: "文件夹轨道",
                actual: node.kind,
            });
        }
        self.push_spill_history();
        for vca in self.vcas.values_mut() {
            vca.spill_open = false;
        }
        if let Some(folder) = self.folders.get_mut(&folder_id) {
            folder.expanded = true;
        }
        let effective_mode = match mode {
            SpillMode::NormalHierarchy | SpillMode::ExclusiveVcaSpill => {
                SpillMode::ExclusiveFolderSpill
            }
            other => other,
        };
        self.spill_state = SpillViewState {
            mode: effective_mode,
            active_target: Some(folder_id),
            split_zone,
            include_nested_descendants,
            keep_pinned_visible,
            bank_offset: 0,
        };
        Ok(())
    }

    pub fn exit_spill(&mut self) -> Result<SpillViewState, MixerSpillVcaError> {
        let prev = self
            .spill_history
            .pop()
            .ok_or(MixerSpillVcaError::SpillHistoryEmpty)?;
        self.spill_state = prev.clone();
        self.sync_vca_spill_open_flags();
        Ok(prev)
    }

    pub fn reset_to_normal_hierarchy(&mut self) {
        self.spill_history.clear();
        self.spill_state = SpillViewState::normal_default();
        self.sync_vca_spill_open_flags();
    }

    pub fn configure_bank(
        &mut self,
        bank_size: usize,
        reserved_master_slots: usize,
        scroll_policy: BankScrollPolicy,
    ) -> Result<(), MixerSpillVcaError> {
        if bank_size == 0 || reserved_master_slots >= bank_size {
            return Err(MixerSpillVcaError::InvalidBankConfiguration {
                bank_size,
                reserved_slots: reserved_master_slots,
            });
        }
        self.bank_config = HardwareBankConfig {
            bank_size,
            reserved_master_slots,
            scroll_policy,
        };
        Ok(())
    }

    pub fn scroll_bank_to(&mut self, offset: usize) {
        self.spill_state.bank_offset = offset;
    }

    pub fn scroll_bank_by(&mut self, delta: isize) {
        if delta < 0 {
            let step = delta.unsigned_abs();
            self.spill_state.bank_offset = self.spill_state.bank_offset.saturating_sub(step);
        } else {
            self.spill_state.bank_offset =
                self.spill_state.bank_offset.saturating_add(delta as usize);
        }
    }

    pub fn evaluate_channel(
        &self,
        node_id: MixerNodeId,
    ) -> Result<EffectiveChannelState, MixerSpillVcaError> {
        let any_solo_active = self.any_effective_solo_active();
        self.evaluate_channel_with_solo_flag(node_id, any_solo_active)
    }

    pub fn evaluate_all_channels(
        &self,
    ) -> Result<BTreeMap<MixerNodeId, EffectiveChannelState>, MixerSpillVcaError> {
        let any_solo_active = self.any_effective_solo_active();
        let mut results = BTreeMap::new();
        for &node_id in self.nodes.keys() {
            let state = self.evaluate_channel_with_solo_flag(node_id, any_solo_active)?;
            results.insert(node_id, state);
        }
        Ok(results)
    }

    pub fn plan_vca_coalesce(
        &self,
        vca_id: MixerNodeId,
    ) -> Result<VcaCoalescePlan, MixerSpillVcaError> {
        let vca_state = self
            .vcas
            .get(&vca_id)
            .ok_or_else(|| match self.nodes.get(&vca_id) {
                Some(n) => MixerSpillVcaError::InvalidNodeKind {
                    node_id: vca_id,
                    expected_zh: "VCA 主控轨",
                    actual: n.kind,
                },
                None => MixerSpillVcaError::NodeNotFound(vca_id),
            })?;
        if vca_state.direct_members.is_empty() {
            return Err(MixerSpillVcaError::CoalesceNoMembers(vca_id));
        }

        let (vca_total_offset, _) = vca_state
            .cascade_gain
            .combine_cascade(vca_state.trim_offset);
        let mut entries = Vec::new();
        let mut any_clamped = false;

        let mut ordered_members: Vec<&ChannelStripNode> = vca_state
            .direct_members
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect();
        ordered_members.sort_by_key(|n| (n.order_index, n.id));

        for member in ordered_members {
            let previous_gain = member.base_gain;
            let (coalesced_gain, clamped) = previous_gain.combine_cascade(vca_total_offset);
            if clamped {
                any_clamped = true;
            }
            entries.push(VcaCoalesceEntry {
                member_id: member.id,
                member_kind: member.kind,
                previous_gain,
                coalesced_gain,
                gain_clamped: clamped,
            });
        }

        Ok(VcaCoalescePlan {
            vca_id,
            vca_total_offset,
            entries,
            any_clamped,
        })
    }

    pub fn execute_vca_coalesce(
        &mut self,
        vca_id: MixerNodeId,
    ) -> Result<VcaCoalescePlan, MixerSpillVcaError> {
        let plan = self.plan_vca_coalesce(vca_id)?;
        for entry in &plan.entries {
            if let Some(member_node) = self.nodes.get_mut(&entry.member_id) {
                member_node.base_gain = entry.coalesced_gain;
            }
            if entry.member_kind.is_vca_kind() {
                if let Some(child_vca) = self.vcas.get_mut(&entry.member_id) {
                    child_vca.cascade_gain = entry.coalesced_gain;
                }
            }
        }
        if let Some(vca_node) = self.nodes.get_mut(&vca_id) {
            vca_node.base_gain = GainDb::unity();
            vca_node.automation_trim = GainDb::unity();
        }
        if let Some(vca_state) = self.vcas.get_mut(&vca_id) {
            vca_state.cascade_gain = GainDb::unity();
            vca_state.trim_offset = GainDb::unity();
        }
        Ok(plan)
    }

    pub fn resolve_visible_strips(&self) -> Result<SpillLayoutResult, MixerSpillVcaError> {
        let total_nodes = self.nodes.len();
        let mut strips = Vec::new();

        match self.spill_state.mode {
            SpillMode::NormalHierarchy => {
                let ordered = self.collect_normal_hierarchy_strips();
                for (slot, (node_id, depth)) in ordered.into_iter().enumerate() {
                    if let Some(node) = self.nodes.get(&node_id) {
                        strips.push(self.build_visible_strip(
                            node,
                            slot,
                            SpillZone::Left,
                            depth,
                            false,
                            false,
                        ));
                    }
                }
            }
            SpillMode::ExclusiveVcaSpill => {
                let target_id = self
                    .spill_state
                    .active_target
                    .ok_or(MixerSpillVcaError::NodeNotFound(MixerNodeId(0)))?;
                let member_ids = self.collect_vca_spill_members(
                    target_id,
                    self.spill_state.include_nested_descendants,
                )?;
                let mut included = BTreeSet::new();
                let mut ordered_entries: Vec<(MixerNodeId, usize, bool, bool)> = Vec::new();

                if included.insert(target_id) {
                    ordered_entries.push((target_id, 0, true, false));
                }
                for (member_id, depth) in member_ids {
                    if included.insert(member_id) {
                        ordered_entries.push((member_id, depth, false, true));
                    }
                }
                if self.spill_state.keep_pinned_visible {
                    for node in self.ordered_pinned_nodes() {
                        if included.insert(node.id) {
                            ordered_entries.push((node.id, 0, false, false));
                        }
                    }
                }
                for (slot, (node_id, depth, is_root, is_member)) in
                    ordered_entries.into_iter().enumerate()
                {
                    if let Some(node) = self.nodes.get(&node_id) {
                        strips.push(self.build_visible_strip(
                            node,
                            slot,
                            self.spill_state.split_zone,
                            depth,
                            is_root,
                            is_member,
                        ));
                    }
                }
            }
            SpillMode::ExclusiveFolderSpill => {
                let target_id = self
                    .spill_state
                    .active_target
                    .ok_or(MixerSpillVcaError::NodeNotFound(MixerNodeId(0)))?;
                let member_ids = self.collect_folder_spill_members(
                    target_id,
                    self.spill_state.include_nested_descendants,
                )?;
                let mut included = BTreeSet::new();
                let mut ordered_entries: Vec<(MixerNodeId, usize, bool, bool)> = Vec::new();

                if included.insert(target_id) {
                    ordered_entries.push((target_id, 0, true, false));
                }
                for (member_id, depth) in member_ids {
                    if included.insert(member_id) {
                        ordered_entries.push((member_id, depth, false, true));
                    }
                }
                if self.spill_state.keep_pinned_visible {
                    for node in self.ordered_pinned_nodes() {
                        if included.insert(node.id) {
                            ordered_entries.push((node.id, 0, false, false));
                        }
                    }
                }
                for (slot, (node_id, depth, is_root, is_member)) in
                    ordered_entries.into_iter().enumerate()
                {
                    if let Some(node) = self.nodes.get(&node_id) {
                        strips.push(self.build_visible_strip(
                            node,
                            slot,
                            self.spill_state.split_zone,
                            depth,
                            is_root,
                            is_member,
                        ));
                    }
                }
            }
            SpillMode::SplitZoneSpill => {
                let target_id = self
                    .spill_state
                    .active_target
                    .ok_or(MixerSpillVcaError::NodeNotFound(MixerNodeId(0)))?;
                let target_kind = self
                    .nodes
                    .get(&target_id)
                    .ok_or(MixerSpillVcaError::NodeNotFound(target_id))?
                    .kind;
                let spill_members = if target_kind.is_vca_kind() {
                    self.collect_vca_spill_members(
                        target_id,
                        self.spill_state.include_nested_descendants,
                    )?
                } else if target_kind.is_folder_kind() {
                    self.collect_folder_spill_members(
                        target_id,
                        self.spill_state.include_nested_descendants,
                    )?
                } else {
                    return Err(MixerSpillVcaError::InvalidNodeKind {
                        node_id: target_id,
                        expected_zh: "VCA 主控轨或文件夹轨道",
                        actual: target_kind,
                    });
                };

                let mut spill_set = BTreeSet::new();
                spill_set.insert(target_id);
                for (m_id, _) in &spill_members {
                    spill_set.insert(*m_id);
                }

                let mut slot = 0usize;
                if let Some(root_node) = self.nodes.get(&target_id) {
                    strips.push(self.build_visible_strip(
                        root_node,
                        slot,
                        self.spill_state.split_zone,
                        0,
                        true,
                        false,
                    ));
                    slot += 1;
                }
                for (m_id, depth) in spill_members {
                    if let Some(node) = self.nodes.get(&m_id) {
                        strips.push(self.build_visible_strip(
                            node,
                            slot,
                            self.spill_state.split_zone,
                            depth,
                            false,
                            true,
                        ));
                        slot += 1;
                    }
                }
                let other_zone = self.spill_state.split_zone.complement();
                for (node_id, depth) in self.collect_normal_hierarchy_strips() {
                    if !spill_set.contains(&node_id) {
                        if let Some(node) = self.nodes.get(&node_id) {
                            strips.push(
                                self.build_visible_strip(
                                    node, slot, other_zone, depth, false, false,
                                ),
                            );
                            slot += 1;
                        }
                    }
                }
            }
            SpillMode::PinnedAndSpill => {
                let target_id = self
                    .spill_state
                    .active_target
                    .ok_or(MixerSpillVcaError::NodeNotFound(MixerNodeId(0)))?;
                let target_kind = self
                    .nodes
                    .get(&target_id)
                    .ok_or(MixerSpillVcaError::NodeNotFound(target_id))?
                    .kind;
                let spill_members = if target_kind.is_vca_kind() {
                    self.collect_vca_spill_members(
                        target_id,
                        self.spill_state.include_nested_descendants,
                    )?
                } else if target_kind.is_folder_kind() {
                    self.collect_folder_spill_members(
                        target_id,
                        self.spill_state.include_nested_descendants,
                    )?
                } else {
                    return Err(MixerSpillVcaError::InvalidNodeKind {
                        node_id: target_id,
                        expected_zh: "VCA 主控轨或文件夹轨道",
                        actual: target_kind,
                    });
                };

                let mut included = BTreeSet::new();
                let mut slot = 0usize;
                for node in self.ordered_pinned_nodes() {
                    if included.insert(node.id) {
                        strips.push(self.build_visible_strip(
                            node,
                            slot,
                            SpillZone::Left,
                            0,
                            node.id == target_id,
                            false,
                        ));
                        slot += 1;
                    }
                }
                if included.insert(target_id) {
                    if let Some(root_node) = self.nodes.get(&target_id) {
                        strips.push(self.build_visible_strip(
                            root_node,
                            slot,
                            self.spill_state.split_zone,
                            0,
                            true,
                            false,
                        ));
                        slot += 1;
                    }
                }
                for (m_id, depth) in spill_members {
                    if included.insert(m_id) {
                        if let Some(node) = self.nodes.get(&m_id) {
                            strips.push(self.build_visible_strip(
                                node,
                                slot,
                                self.spill_state.split_zone,
                                depth,
                                false,
                                true,
                            ));
                            slot += 1;
                        }
                    }
                }
            }
        }

        let hidden_count = total_nodes.saturating_sub(strips.len());
        Ok(SpillLayoutResult {
            mode: self.spill_state.mode,
            active_target: self.spill_state.active_target,
            strips,
            hidden_count,
            total_nodes,
        })
    }

    pub fn map_hardware_fader_bank(&self) -> Result<FaderBankSnapshot, MixerSpillVcaError> {
        let layout = self.resolve_visible_strips()?;
        let scrollable_slots = self
            .bank_config
            .bank_size
            .saturating_sub(self.bank_config.reserved_master_slots);

        let mut reserved_candidates: Vec<&VisibleStrip> = layout
            .strips
            .iter()
            .filter(|s| {
                self.nodes
                    .get(&s.node_id)
                    .map(|n| matches!(n.kind, ChannelKind::MasterOut) || n.pinned)
                    .unwrap_or(false)
            })
            .collect();
        reserved_candidates.sort_by_key(|s| {
            let is_master = self
                .nodes
                .get(&s.node_id)
                .map(|n| matches!(n.kind, ChannelKind::MasterOut))
                .unwrap_or(false);
            (!is_master, s.display_slot)
        });

        let mut reserved_ids = BTreeSet::new();
        let mut reserved_strips = Vec::new();
        for strip in reserved_candidates
            .into_iter()
            .take(self.bank_config.reserved_master_slots)
        {
            reserved_ids.insert(strip.node_id);
            reserved_strips.push(strip.clone());
        }

        let scrollable_strips: Vec<VisibleStrip> = layout
            .strips
            .into_iter()
            .filter(|s| !reserved_ids.contains(&s.node_id))
            .collect();

        let total_scrollable = scrollable_strips.len();
        let max_offset = total_scrollable.saturating_sub(scrollable_slots);
        let mut effective_offset = match self.bank_config.scroll_policy {
            BankScrollPolicy::ClampToBounds => self.spill_state.bank_offset.min(max_offset),
            BankScrollPolicy::PageStep => {
                if scrollable_slots == 0 {
                    0
                } else {
                    let page = self.spill_state.bank_offset / scrollable_slots;
                    (page * scrollable_slots).min(max_offset)
                }
            }
            BankScrollPolicy::FocusFollowSpill => {
                let mut offset = self.spill_state.bank_offset.min(max_offset);
                if let Some(root_idx) = scrollable_strips.iter().position(|s| s.is_spill_root) {
                    if root_idx < offset || root_idx >= offset + scrollable_slots {
                        offset = root_idx.min(max_offset);
                    }
                }
                offset
            }
        };
        if total_scrollable <= scrollable_slots {
            effective_offset = 0;
        }

        let mut assignments = Vec::with_capacity(self.bank_config.bank_size);
        for slot_idx in 0..scrollable_slots {
            let strip_opt = scrollable_strips.get(effective_offset + slot_idx);
            assignments.push(BankSlotAssignment {
                fader_index: slot_idx,
                node_id: strip_opt.map(|s| s.node_id),
                is_reserved_master_slot: false,
                zone: strip_opt.map(|s| s.zone).unwrap_or(SpillZone::Left),
            });
        }
        for res_idx in 0..self.bank_config.reserved_master_slots {
            let strip_opt = reserved_strips.get(res_idx);
            assignments.push(BankSlotAssignment {
                fader_index: scrollable_slots + res_idx,
                node_id: strip_opt.map(|s| s.node_id),
                is_reserved_master_slot: true,
                zone: SpillZone::Right,
            });
        }

        Ok(FaderBankSnapshot {
            bank_size: self.bank_config.bank_size,
            bank_offset: effective_offset,
            total_scrollable_strips: total_scrollable,
            assignments,
        })
    }

    pub fn audit_topology(&self) -> TopologyAuditReport {
        let mut findings = Vec::new();
        let mut max_folder_depth = 0usize;
        let mut max_vca_depth = 0usize;
        let mut diamond_vca_member_count = 0usize;

        for (&node_id, node) in &self.nodes {
            let ancestors = self.collect_ancestor_folders(node_id);
            if ancestors.len() > max_folder_depth {
                max_folder_depth = ancestors.len();
            }
            if ancestors.len() > MAX_FOLDER_DEPTH {
                findings.push(AuditFinding {
                    code: String::from("FOLDER_DEPTH_OVERFLOW"),
                    node_id: Some(node_id),
                    detail_zh: format!(
                        "节点 {} 的文件夹嵌套深度为 {}，超过规范上限 {}",
                        node_id,
                        ancestors.len(),
                        MAX_FOLDER_DEPTH
                    ),
                });
            }
            if let Some(parent_id) = node.parent_folder {
                match self.folders.get(&parent_id) {
                    Some(f) if f.children.contains(&node_id) => {}
                    _ => {
                        findings.push(AuditFinding {
                            code: String::from("FOLDER_LINK_ASYMMETRY"),
                            node_id: Some(node_id),
                            detail_zh: format!(
                                "节点 {} 指向父文件夹 {}，但父文件夹成员表缺少反向记录",
                                node_id, parent_id
                            ),
                        });
                    }
                }
            }

            let (contribs, has_diamond) = self.collect_unique_vca_contributions(node_id);
            if has_diamond {
                diamond_vca_member_count += 1;
            }
            for c in &contribs {
                if c.cascade_depth > max_vca_depth {
                    max_vca_depth = c.cascade_depth;
                }
                if c.cascade_depth > MAX_VCA_CASCADE_DEPTH {
                    findings.push(AuditFinding {
                        code: String::from("VCA_DEPTH_OVERFLOW"),
                        node_id: Some(node_id),
                        detail_zh: format!(
                            "节点 {} 存在 VCA 级联深度 {}，超过规范上限 {}",
                            node_id, c.cascade_depth, MAX_VCA_CASCADE_DEPTH
                        ),
                    });
                }
            }
        }

        let is_clean = findings.is_empty();
        let summary_zh = if is_clean {
            format!(
                "调音台拓扑审计通过：共 {} 条轨道（文件夹 {} 个，VCA 主控 {} 个），最大文件夹深度 {}，最大 VCA 级联深度 {}，菱形 VCA 去重节点 {} 个。",
                self.nodes.len(),
                self.folders.len(),
                self.vcas.len(),
                max_folder_depth,
                max_vca_depth,
                diamond_vca_member_count
            )
        } else {
            format!(
                "调音台拓扑审计发现 {} 项异常：共 {} 条轨道（文件夹 {} 个，VCA 主控 {} 个）。",
                findings.len(),
                self.nodes.len(),
                self.folders.len(),
                self.vcas.len()
            )
        };

        TopologyAuditReport {
            total_nodes: self.nodes.len(),
            folder_count: self.folders.len(),
            vca_count: self.vcas.len(),
            max_observed_folder_depth: max_folder_depth,
            max_observed_vca_depth: max_vca_depth,
            diamond_vca_member_count,
            findings,
            is_clean,
            summary_zh,
        }
    }

    pub fn export_snapshot(&self) -> Result<ConsoleSnapshot, MixerSpillVcaError> {
        let layout = self.resolve_visible_strips()?;
        let evaluated = self.evaluate_all_channels()?;

        let visible_strip_ids: Vec<MixerNodeId> = layout.strips.iter().map(|s| s.node_id).collect();
        let mut effective_gains_millidb = BTreeMap::new();
        for (id, eff) in &evaluated {
            effective_gains_millidb.insert(*id, eff.effective_gain.to_millidb_i64());
        }

        let fingerprint_hex = compute_snapshot_fingerprint(
            SPEC_CODE,
            SCHEMA_VERSION,
            self.nodes.len(),
            self.folders.len(),
            self.vcas.len(),
            self.spill_state.mode,
            self.spill_state.active_target,
            &visible_strip_ids,
            &effective_gains_millidb,
        );

        let summary_zh = format!(
            "[{}] 控台快照已生成：模式={}，节点={}，可见轨道={}，独奏模式={}，指纹={}",
            SPEC_CODE,
            self.spill_state.mode.label_zh(),
            self.nodes.len(),
            visible_strip_ids.len(),
            self.solo_mode.label_zh(),
            fingerprint_hex
        );

        Ok(ConsoleSnapshot {
            spec_code: String::from(SPEC_CODE),
            schema_version: String::from(SCHEMA_VERSION),
            node_count: self.nodes.len(),
            folder_count: self.folders.len(),
            vca_count: self.vcas.len(),
            active_spill_mode: self.spill_state.mode,
            active_spill_target: self.spill_state.active_target,
            visible_strip_ids,
            effective_gains_millidb,
            fingerprint_hex,
            summary_zh,
        })
    }

    pub fn verify_snapshot(snapshot: &ConsoleSnapshot) -> Result<(), MixerSpillVcaError> {
        if snapshot.schema_version != SCHEMA_VERSION {
            return Err(MixerSpillVcaError::SnapshotSchemaMismatch {
                expected: String::from(SCHEMA_VERSION),
                actual: snapshot.schema_version.clone(),
            });
        }
        let recomputed = compute_snapshot_fingerprint(
            &snapshot.spec_code,
            &snapshot.schema_version,
            snapshot.node_count,
            snapshot.folder_count,
            snapshot.vca_count,
            snapshot.active_spill_mode,
            snapshot.active_spill_target,
            &snapshot.visible_strip_ids,
            &snapshot.effective_gains_millidb,
        );
        if recomputed != snapshot.fingerprint_hex {
            return Err(MixerSpillVcaError::SnapshotVerificationFailed {
                expected_fingerprint: snapshot.fingerprint_hex.clone(),
                actual_fingerprint: recomputed,
            });
        }
        Ok(())
    }

    fn push_spill_history(&mut self) {
        if self.spill_history.len() >= MAX_SPILL_HISTORY {
            self.spill_history.remove(0);
        }
        self.spill_history.push(self.spill_state.clone());
    }

    fn sync_vca_spill_open_flags(&mut self) {
        let active_target = self.spill_state.active_target;
        let is_vca_spill = matches!(
            self.spill_state.mode,
            SpillMode::ExclusiveVcaSpill | SpillMode::SplitZoneSpill | SpillMode::PinnedAndSpill
        );
        for (id, vca) in self.vcas.iter_mut() {
            vca.spill_open = is_vca_spill && active_target == Some(*id);
        }
    }

    fn folder_subtree_height(&self, root_id: MixerNodeId) -> usize {
        let mut max_h = 0usize;
        let mut stack = vec![(root_id, 0usize)];
        let mut visited = BTreeSet::new();
        while let Some((curr, h)) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            if h > max_h {
                max_h = h;
            }
            if let Some(folder) = self.folders.get(&curr) {
                for &child in &folder.children {
                    stack.push((child, h + 1));
                }
            }
        }
        max_h
    }

    fn is_vca_ancestor(&self, candidate_ancestor: MixerNodeId, node_id: MixerNodeId) -> bool {
        let mut stack = vec![node_id];
        let mut visited = BTreeSet::new();
        while let Some(curr) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            if let Some(vca) = self.vcas.get(&curr) {
                for &parent in &vca.parent_vcas {
                    if parent == candidate_ancestor {
                        return true;
                    }
                    stack.push(parent);
                }
            }
        }
        false
    }

    fn vca_upstream_depth(&self, vca_id: MixerNodeId) -> usize {
        let mut max_depth = 0usize;
        let mut stack = vec![(vca_id, 0usize)];
        let mut best_seen: BTreeMap<MixerNodeId, usize> = BTreeMap::new();
        while let Some((curr, d)) = stack.pop() {
            if let Some(&prev) = best_seen.get(&curr) {
                if d <= prev {
                    continue;
                }
            }
            best_seen.insert(curr, d);
            if d > max_depth {
                max_depth = d;
            }
            if let Some(vca) = self.vcas.get(&curr) {
                for &parent in &vca.parent_vcas {
                    stack.push((parent, d + 1));
                }
            }
        }
        max_depth
    }

    fn vca_downstream_depth(&self, vca_id: MixerNodeId) -> usize {
        let mut max_depth = 0usize;
        let mut stack = vec![(vca_id, 0usize)];
        let mut best_seen: BTreeMap<MixerNodeId, usize> = BTreeMap::new();
        while let Some((curr, d)) = stack.pop() {
            if let Some(&prev) = best_seen.get(&curr) {
                if d <= prev {
                    continue;
                }
            }
            best_seen.insert(curr, d);
            if d > max_depth {
                max_depth = d;
            }
            if let Some(vca) = self.vcas.get(&curr) {
                for &member in &vca.direct_members {
                    if self.vcas.contains_key(&member) {
                        stack.push((member, d + 1));
                    } else if d + 1 > max_depth {
                        max_depth = d + 1;
                    }
                }
            }
        }
        max_depth
    }

    fn collect_ancestor_folders(&self, node_id: MixerNodeId) -> Vec<MixerNodeId> {
        let mut ancestors = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = self.nodes.get(&node_id).and_then(|n| n.parent_folder);
        while let Some(folder_id) = cursor {
            if !visited.insert(folder_id) {
                break;
            }
            ancestors.push(folder_id);
            cursor = self.nodes.get(&folder_id).and_then(|n| n.parent_folder);
        }
        ancestors
    }

    fn collect_unique_vca_contributions(
        &self,
        node_id: MixerNodeId,
    ) -> (Vec<VcaContribution>, bool) {
        let mut vca_min_depth: BTreeMap<MixerNodeId, usize> = BTreeMap::new();
        let mut visit_counts: BTreeMap<MixerNodeId, usize> = BTreeMap::new();
        let mut queue: Vec<(MixerNodeId, usize)> = Vec::new();

        if let Some(node) = self.nodes.get(&node_id) {
            for &vca_id in &node.vca_masters {
                queue.push((vca_id, 1));
            }
        }

        let mut head = 0usize;
        while head < queue.len() {
            let (curr_vca, depth) = queue[head];
            head += 1;
            let count = visit_counts.entry(curr_vca).or_insert(0);
            *count += 1;

            let should_expand = match vca_min_depth.get(&curr_vca) {
                Some(&existing) => {
                    if depth < existing {
                        vca_min_depth.insert(curr_vca, depth);
                        true
                    } else {
                        false
                    }
                }
                None => {
                    vca_min_depth.insert(curr_vca, depth);
                    true
                }
            };

            if should_expand {
                if let Some(vca_state) = self.vcas.get(&curr_vca) {
                    for &parent_vca in &vca_state.parent_vcas {
                        queue.push((parent_vca, depth + 1));
                    }
                }
            }
        }

        let has_diamond = visit_counts.values().any(|&c| c > 1);
        let mut contribs = Vec::new();
        for (vca_id, depth) in vca_min_depth {
            if let Some(vca_state) = self.vcas.get(&vca_id) {
                contribs.push(VcaContribution {
                    vca_id,
                    cascade_depth: depth,
                    master_gain: vca_state.cascade_gain,
                    trim_offset: vca_state.trim_offset,
                    muted: vca_state.muted,
                    soloed: vca_state.soloed,
                });
            }
        }
        contribs.sort_by_key(|c| (c.cascade_depth, c.vca_id));
        (contribs, has_diamond)
    }

    fn any_effective_solo_active(&self) -> bool {
        self.nodes.values().any(|n| n.soloed) || self.vcas.values().any(|v| v.soloed)
    }

    fn evaluate_channel_with_solo_flag(
        &self,
        node_id: MixerNodeId,
        any_solo_active: bool,
    ) -> Result<EffectiveChannelState, MixerSpillVcaError> {
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(MixerSpillVcaError::NodeNotFound(node_id))?;

        let ancestor_folders = self.collect_ancestor_folders(node_id);
        let (contributing_vcas, _) = self.collect_unique_vca_contributions(node_id);

        let mut vca_cascade_gain = GainDb::unity();
        let mut gain_clamped = false;
        let mut mute_sources = BTreeSet::new();

        if node.muted {
            mute_sources.insert(MuteSource::ExplicitChannel);
        }

        let mut folder_soloed = false;
        for &folder_id in &ancestor_folders {
            if let (Some(folder_node), Some(folder_state)) =
                (self.nodes.get(&folder_id), self.folders.get(&folder_id))
            {
                if folder_node.muted && folder_state.mute_propagates {
                    mute_sources.insert(MuteSource::FolderAncestor);
                }
                if folder_node.soloed && folder_state.solo_propagates {
                    folder_soloed = true;
                }
            }
        }

        let mut vca_soloed = false;
        for contrib in &contributing_vcas {
            let (single_vca_total, c1) = contrib.master_gain.combine_cascade(contrib.trim_offset);
            let (next_cascade, c2) = vca_cascade_gain.combine_cascade(single_vca_total);
            vca_cascade_gain = next_cascade;
            if c1 || c2 {
                gain_clamped = true;
            }
            if contrib.muted {
                mute_sources.insert(MuteSource::VcaMasterCascade);
            }
            if contrib.soloed {
                vca_soloed = true;
            }
        }

        let (base_with_trim, c3) = node.base_gain.combine_cascade(node.automation_trim);
        let (effective_gain, c4) = base_with_trim.combine_cascade(vca_cascade_gain);
        if c3 || c4 {
            gain_clamped = true;
        }

        let is_effectively_soloed = node.soloed || folder_soloed || vca_soloed;
        if any_solo_active
            && matches!(self.solo_mode, SoloMode::SoloInPlace)
            && !is_effectively_soloed
            && !node.solo_safe
            && !node.kind.is_vca_kind()
        {
            mute_sources.insert(MuteSource::SoloInPlaceDim);
        }

        let is_effectively_muted = !mute_sources.is_empty();
        let is_audible = !is_effectively_muted && !effective_gain.is_silence();
        let effective_linear = if is_audible {
            effective_gain.linear_amplitude()
        } else {
            0.0
        };

        Ok(EffectiveChannelState {
            node_id,
            base_gain: node.base_gain,
            automation_trim: node.automation_trim,
            vca_cascade_gain,
            effective_gain,
            effective_linear,
            gain_clamped,
            is_effectively_muted,
            mute_sources,
            is_effectively_soloed,
            is_audible,
            contributing_vcas,
            ancestor_folders,
        })
    }

    fn ordered_pinned_nodes(&self) -> Vec<&ChannelStripNode> {
        let mut pinned: Vec<&ChannelStripNode> = self.nodes.values().filter(|n| n.pinned).collect();
        pinned.sort_by_key(|n| (n.order_index, n.id));
        pinned
    }

    fn collect_normal_hierarchy_strips(&self) -> Vec<(MixerNodeId, usize)> {
        let mut roots: Vec<&ChannelStripNode> = self
            .nodes
            .values()
            .filter(|n| n.parent_folder.is_none())
            .collect();
        roots.sort_by_key(|n| (n.order_index, n.id));

        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        for root in roots {
            self.walk_folder_tree(root.id, 0, true, &mut visited, &mut result);
        }
        result
    }

    fn walk_folder_tree(
        &self,
        node_id: MixerNodeId,
        depth: usize,
        ancestors_expanded: bool,
        visited: &mut BTreeSet<MixerNodeId>,
        out: &mut Vec<(MixerNodeId, usize)>,
    ) {
        if !visited.insert(node_id) {
            return;
        }
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };
        if ancestors_expanded || (self.spill_state.keep_pinned_visible && node.pinned) {
            out.push((node_id, depth));
        }
        if let Some(folder_state) = self.folders.get(&node_id) {
            let next_expanded = ancestors_expanded && folder_state.expanded;
            let mut children: Vec<&ChannelStripNode> = folder_state
                .children
                .iter()
                .filter_map(|id| self.nodes.get(id))
                .collect();
            children.sort_by_key(|n| (n.order_index, n.id));
            for child in children {
                self.walk_folder_tree(child.id, depth + 1, next_expanded, visited, out);
            }
        }
    }

    fn collect_vca_spill_members(
        &self,
        vca_id: MixerNodeId,
        include_nested: bool,
    ) -> Result<Vec<(MixerNodeId, usize)>, MixerSpillVcaError> {
        if !self.vcas.contains_key(&vca_id) {
            return match self.nodes.get(&vca_id) {
                Some(n) => Err(MixerSpillVcaError::InvalidNodeKind {
                    node_id: vca_id,
                    expected_zh: "VCA 主控轨",
                    actual: n.kind,
                }),
                None => Err(MixerSpillVcaError::NodeNotFound(vca_id)),
            };
        }
        let mut out = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(vca_id);
        self.walk_vca_members(vca_id, 1, include_nested, &mut visited, &mut out);
        Ok(out)
    }

    fn walk_vca_members(
        &self,
        vca_id: MixerNodeId,
        depth: usize,
        include_nested: bool,
        visited: &mut BTreeSet<MixerNodeId>,
        out: &mut Vec<(MixerNodeId, usize)>,
    ) {
        let Some(vca_state) = self.vcas.get(&vca_id) else {
            return;
        };
        let mut members: Vec<&ChannelStripNode> = vca_state
            .direct_members
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect();
        members.sort_by_key(|n| (n.order_index, n.id));

        for member in members {
            if !visited.insert(member.id) {
                continue;
            }
            out.push((member.id, depth));
            if include_nested && member.kind.is_vca_kind() {
                self.walk_vca_members(member.id, depth + 1, true, visited, out);
            }
        }
    }

    fn collect_folder_spill_members(
        &self,
        folder_id: MixerNodeId,
        include_nested: bool,
    ) -> Result<Vec<(MixerNodeId, usize)>, MixerSpillVcaError> {
        if !self.folders.contains_key(&folder_id) {
            return match self.nodes.get(&folder_id) {
                Some(n) => Err(MixerSpillVcaError::InvalidNodeKind {
                    node_id: folder_id,
                    expected_zh: "文件夹轨道",
                    actual: n.kind,
                }),
                None => Err(MixerSpillVcaError::NodeNotFound(folder_id)),
            };
        }
        let mut out = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(folder_id);
        self.walk_folder_spill_members(folder_id, 1, include_nested, &mut visited, &mut out);
        Ok(out)
    }

    fn walk_folder_spill_members(
        &self,
        folder_id: MixerNodeId,
        depth: usize,
        include_nested: bool,
        visited: &mut BTreeSet<MixerNodeId>,
        out: &mut Vec<(MixerNodeId, usize)>,
    ) {
        let Some(folder_state) = self.folders.get(&folder_id) else {
            return;
        };
        let mut children: Vec<&ChannelStripNode> = folder_state
            .children
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect();
        children.sort_by_key(|n| (n.order_index, n.id));

        for child in children {
            if !visited.insert(child.id) {
                continue;
            }
            out.push((child.id, depth));
            if include_nested && child.kind.is_folder_kind() {
                self.walk_folder_spill_members(child.id, depth + 1, true, visited, out);
            }
        }
    }

    fn build_visible_strip(
        &self,
        node: &ChannelStripNode,
        display_slot: usize,
        zone: SpillZone,
        indent_depth: usize,
        is_spill_root: bool,
        is_spill_member: bool,
    ) -> VisibleStrip {
        let is_folder_header = node.kind.is_folder_kind();
        let is_folder_expanded = self
            .folders
            .get(&node.id)
            .map(|f| f.expanded)
            .unwrap_or(false);
        VisibleStrip {
            node_id: node.id,
            display_slot,
            zone,
            indent_depth,
            is_pinned: node.pinned,
            is_spill_root,
            is_spill_member,
            is_folder_header,
            is_folder_expanded,
        }
    }
}

impl Default for MixerConsoleEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn spill_mode_tag(mode: SpillMode) -> u8 {
    match mode {
        SpillMode::NormalHierarchy => 1,
        SpillMode::ExclusiveVcaSpill => 2,
        SpillMode::ExclusiveFolderSpill => 3,
        SpillMode::SplitZoneSpill => 4,
        SpillMode::PinnedAndSpill => 5,
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_snapshot_fingerprint(
    spec_code: &str,
    schema_version: &str,
    node_count: usize,
    folder_count: usize,
    vca_count: usize,
    active_spill_mode: SpillMode,
    active_spill_target: Option<MixerNodeId>,
    visible_strip_ids: &[MixerNodeId],
    effective_gains_millidb: &BTreeMap<MixerNodeId, i64>,
) -> String {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, spec_code.as_bytes());
    h = fnv1a_update(h, &[0xff]);
    h = fnv1a_update(h, schema_version.as_bytes());
    h = fnv1a_update(h, &(node_count as u64).to_le_bytes());
    h = fnv1a_update(h, &(folder_count as u64).to_le_bytes());
    h = fnv1a_update(h, &(vca_count as u64).to_le_bytes());
    h = fnv1a_update(h, &[spill_mode_tag(active_spill_mode)]);
    match active_spill_target {
        Some(id) => {
            h = fnv1a_update(h, &[1]);
            h = fnv1a_update(h, &id.0.to_le_bytes());
        }
        None => {
            h = fnv1a_update(h, &[0]);
        }
    }
    h = fnv1a_update(h, &(visible_strip_ids.len() as u64).to_le_bytes());
    for id in visible_strip_ids {
        h = fnv1a_update(h, &id.0.to_le_bytes());
    }
    h = fnv1a_update(h, &(effective_gains_millidb.len() as u64).to_le_bytes());
    for (id, millidb) in effective_gains_millidb {
        h = fnv1a_update(h, &id.0.to_le_bytes());
        h = fnv1a_update(h, &millidb.to_le_bytes());
    }
    format!("{:016x}", h)
}

#[cfg(test)]
mod tests;
