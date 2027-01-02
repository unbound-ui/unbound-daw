use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MIN_DIM_DB: f64 = -96.0;
const MAX_DIM_DB: f64 = 0.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u64);

impl fmt::Display for BusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "总线#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusKind {
    AudioTrack,
    GroupBus,
    FxReturn,
    MasterBus,
}

impl BusKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音轨",
            Self::GroupBus => "编组总线",
            Self::FxReturn => "效果返回总线",
            Self::MasterBus => "主总线",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::AudioTrack => 1,
            Self::GroupBus => 2,
            Self::FxReturn => 3,
            Self::MasterBus => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::PreFader => 1,
            Self::PostFader => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloSelectionMode {
    Exclusive,
    Latch,
}

impl SoloSelectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exclusive => "单选互斥独奏",
            Self::Latch => "多选叠加独奏",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::Exclusive => 1,
            Self::Latch => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloListenMode {
    SoloInPlace,
    PreFaderListen,
    AfterFaderListen,
}

impl SoloListenMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoloInPlace => "原位独奏",
            Self::PreFaderListen => "推子前监听",
            Self::AfterFaderListen => "推子后监听",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::SoloInPlace => 1,
            Self::PreFaderListen => 2,
            Self::AfterFaderListen => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMutePriority {
    SoloOverridesExplicitMute,
    ExplicitMuteOverridesSolo,
}

impl SoloMutePriority {
    fn discriminant_code(self) -> u8 {
        match self {
            Self::SoloOverridesExplicitMute => 1,
            Self::ExplicitMuteOverridesSolo => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectiveMuteState {
    Audible,
    ExplicitlyMuted,
    ImplicitlyMutedBySolo,
    ExplicitAndImplicitMuted,
}

impl EffectiveMuteState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audible => "正常发声",
            Self::ExplicitlyMuted => "显式静音",
            Self::ImplicitlyMutedBySolo => "独奏隐式静音",
            Self::ExplicitAndImplicitMuted => "显式与隐式双重静音",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::Audible => 0,
            Self::ExplicitlyMuted => 1,
            Self::ImplicitlyMutedBySolo => 2,
            Self::ExplicitAndImplicitMuted => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SipPenetrationRole {
    None,
    DirectSolo,
    UpstreamFeeder,
    DownstreamReceiver,
    UpstreamAndDownstream,
    SoloSafeExempt,
    SoloSafeDownstream,
}

impl SipPenetrationRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无穿透豁免",
            Self::DirectSolo => "直接独奏源",
            Self::UpstreamFeeder => "上游供给穿透",
            Self::DownstreamReceiver => "下游承接穿透",
            Self::UpstreamAndDownstream => "上下游双向穿透",
            Self::SoloSafeExempt => "独奏安全豁免",
            Self::SoloSafeDownstream => "独奏安全下游承接",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::DirectSolo => 1,
            Self::UpstreamFeeder => 2,
            Self::DownstreamReceiver => 3,
            Self::UpstreamAndDownstream => 4,
            Self::SoloSafeExempt => 5,
            Self::SoloSafeDownstream => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DimTriggerSource {
    Inactive,
    ManualDim,
    AutoPflAflListen,
    ManualAndAutoListen,
}

impl DimTriggerSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Inactive => "未衰减",
            Self::ManualDim => "手动衰减",
            Self::AutoPflAflListen => "监听总线自动衰减",
            Self::ManualAndAutoListen => "手动与监听联动衰减",
        }
    }

    fn discriminant_code(self) -> u8 {
        match self {
            Self::Inactive => 0,
            Self::ManualDim => 1,
            Self::AutoPflAflListen => 2,
            Self::ManualAndAutoListen => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDimConfig {
    pub enabled: bool,
    pub dim_attenuation_db: f64,
    pub auto_dim_on_pfl_afl: bool,
    pub manual_dim_active: bool,
    pub exclusive_monitor_cue: bool,
}

impl Default for MonitorDimConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dim_attenuation_db: -20.0,
            auto_dim_on_pfl_afl: true,
            manual_dim_active: false,
            exclusive_monitor_cue: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusNodeSpec {
    pub id: BusId,
    pub name: String,
    pub kind: BusKind,
    pub explicit_mute: bool,
    pub solo_active: bool,
    pub solo_safe: bool,
    pub fader_gain_db: f64,
}

impl BusNodeSpec {
    pub fn new(id: BusId, name: impl Into<String>, kind: BusKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            explicit_mute: false,
            solo_active: false,
            solo_safe: false,
            fader_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEdge {
    pub source: BusId,
    pub target: BusId,
    pub tap_point: SendTapPoint,
    pub is_main_output: bool,
    pub send_gain_db: f64,
    pub enabled: bool,
}

impl RoutingEdge {
    pub fn main_output(source: BusId, target: BusId) -> Self {
        Self {
            source,
            target,
            tap_point: SendTapPoint::PostFader,
            is_main_output: true,
            send_gain_db: 0.0,
            enabled: true,
        }
    }

    pub fn aux_send(
        source: BusId,
        target: BusId,
        tap_point: SendTapPoint,
        send_gain_db: f64,
    ) -> Self {
        Self {
            source,
            target,
            tap_point,
            is_main_output: false,
            send_gain_db,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatrixSpecError {
    DuplicateBusId {
        bus_id: BusId,
    },
    EmptyBusName {
        bus_id: BusId,
    },
    BusNotFound {
        bus_id: BusId,
    },
    InvalidGainValue {
        bus_id: BusId,
        value: f64,
    },
    InvalidDimAttenuation {
        value: f64,
    },
    MultipleMasterBuses {
        existing_id: BusId,
        duplicate_id: BusId,
    },
    MasterBusOutgoingMainEdge {
        master_id: BusId,
        target_id: BusId,
    },
    DuplicateRoutingEdge {
        source: BusId,
        target: BusId,
        is_main_output: bool,
    },
    RoutingCycleDetected {
        cycle_path: Vec<BusId>,
    },
}

impl fmt::Display for MatrixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateBusId { bus_id } => {
                write!(f, "总线标识重复：{} 已存在于拓扑中", bus_id)
            }
            Self::EmptyBusName { bus_id } => {
                write!(f, "总线名称不能为空：{}", bus_id)
            }
            Self::BusNotFound { bus_id } => {
                write!(f, "未找到指定的总线节点：{}", bus_id)
            }
            Self::InvalidGainValue { bus_id, value } => {
                write!(f, "总线 {} 的增益数值无效：{}", bus_id, value)
            }
            Self::InvalidDimAttenuation { value } => {
                write!(
                    f,
                    "主输出衰减分贝值无效：{}（有效范围为 {:.1} 至 {:.1} 分贝）",
                    value, MIN_DIM_DB, MAX_DIM_DB
                )
            }
            Self::MultipleMasterBuses {
                existing_id,
                duplicate_id,
            } => {
                write!(
                    f,
                    "拓扑中仅允许存在一个主总线：已存在 {}，无法重复添加 {}",
                    existing_id, duplicate_id
                )
            }
            Self::MasterBusOutgoingMainEdge {
                master_id,
                target_id,
            } => {
                write!(
                    f,
                    "主总线 {} 不允许配置指向 {} 的主输出路由边",
                    master_id, target_id
                )
            }
            Self::DuplicateRoutingEdge {
                source,
                target,
                is_main_output,
            } => {
                let kind_label = if *is_main_output {
                    "主输出"
                } else {
                    "辅助发送"
                };
                write!(
                    f,
                    "检测到重复的{}路由边：{} -> {}",
                    kind_label, source, target
                )
            }
            Self::RoutingCycleDetected { cycle_path } => {
                let mut formatted = String::new();
                for (index, id) in cycle_path.iter().enumerate() {
                    if index > 0 {
                        formatted.push_str(" -> ");
                    }
                    formatted.push_str(&id.to_string());
                }
                write!(f, "检测到音频总线路由环路：{}", formatted)
            }
        }
    }
}

impl Error for MatrixSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloToggleOutcome {
    pub target: BusId,
    pub solo_active: bool,
    pub cleared_buses: BTreeSet<BusId>,
    pub active_solo_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusMuteSoloState {
    pub bus_id: BusId,
    pub kind: BusKind,
    pub explicit_mute: bool,
    pub implicit_mute: bool,
    pub solo_active: bool,
    pub solo_safe: bool,
    pub effective_muted: bool,
    pub mute_state: EffectiveMuteState,
    pub penetration_role: SipPenetrationRole,
    pub main_mix_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdgeFlowState {
    pub source: BusId,
    pub target: BusId,
    pub tap_point: SendTapPoint,
    pub is_main_output: bool,
    pub enabled: bool,
    pub signal_passing: bool,
    pub blocked_by_explicit_mute: bool,
    pub blocked_by_implicit_mute: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTapDetail {
    pub bus_id: BusId,
    pub tap_point: SendTapPoint,
    pub tap_gain_db: f64,
    pub bypasses_explicit_mute: bool,
    pub audible_in_monitor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBusRoutingState {
    pub listen_bus_active: bool,
    pub listen_mode: SoloListenMode,
    pub tapped_buses: BTreeMap<BusId, MonitorTapDetail>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MainOutputDimState {
    pub dim_active: bool,
    pub dim_source: DimTriggerSource,
    pub attenuation_db: f64,
    pub linear_gain_factor: f64,
    pub main_output_replaced_by_cue: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixEvaluationResult {
    pub topological_order: Vec<BusId>,
    pub bus_states: BTreeMap<BusId, BusMuteSoloState>,
    pub edge_states: Vec<EdgeFlowState>,
    pub active_solo_buses: BTreeSet<BusId>,
    pub solo_safe_buses: BTreeSet<BusId>,
    pub explicit_muted_buses: BTreeSet<BusId>,
    pub implicit_muted_buses: BTreeSet<BusId>,
    pub monitor_routing: MonitorBusRoutingState,
    pub main_dim_state: MainOutputDimState,
    pub state_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBusSoloMuteMatrix {
    nodes: BTreeMap<BusId, BusNodeSpec>,
    edges: Vec<RoutingEdge>,
    solo_selection_mode: SoloSelectionMode,
    global_listen_mode: SoloListenMode,
    solo_mute_priority: SoloMutePriority,
    pre_fader_muted_by_explicit_mute: bool,
    monitor_dim_config: MonitorDimConfig,
    master_bus_id: Option<BusId>,
}

impl Default for AudioBusSoloMuteMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioBusSoloMuteMatrix {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            solo_selection_mode: SoloSelectionMode::Latch,
            global_listen_mode: SoloListenMode::SoloInPlace,
            solo_mute_priority: SoloMutePriority::SoloOverridesExplicitMute,
            pre_fader_muted_by_explicit_mute: false,
            monitor_dim_config: MonitorDimConfig::default(),
            master_bus_id: None,
        }
    }

    pub fn add_bus(&mut self, node: BusNodeSpec) -> Result<(), MatrixSpecError> {
        if node.name.trim().is_empty() {
            return Err(MatrixSpecError::EmptyBusName { bus_id: node.id });
        }
        if !node.fader_gain_db.is_finite() {
            return Err(MatrixSpecError::InvalidGainValue {
                bus_id: node.id,
                value: node.fader_gain_db,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(MatrixSpecError::DuplicateBusId { bus_id: node.id });
        }
        if node.kind == BusKind::MasterBus {
            if let Some(existing_id) = self.master_bus_id {
                return Err(MatrixSpecError::MultipleMasterBuses {
                    existing_id,
                    duplicate_id: node.id,
                });
            }
            self.master_bus_id = Some(node.id);
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: RoutingEdge) -> Result<(), MatrixSpecError> {
        if !self.nodes.contains_key(&edge.source) {
            return Err(MatrixSpecError::BusNotFound {
                bus_id: edge.source,
            });
        }
        if !self.nodes.contains_key(&edge.target) {
            return Err(MatrixSpecError::BusNotFound {
                bus_id: edge.target,
            });
        }
        if !edge.send_gain_db.is_finite() {
            return Err(MatrixSpecError::InvalidGainValue {
                bus_id: edge.source,
                value: edge.send_gain_db,
            });
        }
        if edge.source == edge.target {
            return Err(MatrixSpecError::RoutingCycleDetected {
                cycle_path: vec![edge.source, edge.target],
            });
        }
        if edge.is_main_output
            && let Some(source_node) = self.nodes.get(&edge.source)
            && source_node.kind == BusKind::MasterBus
        {
            return Err(MatrixSpecError::MasterBusOutgoingMainEdge {
                master_id: edge.source,
                target_id: edge.target,
            });
        }
        let duplicate = self.edges.iter().any(|existing| {
            existing.source == edge.source
                && existing.target == edge.target
                && existing.is_main_output == edge.is_main_output
        });
        if duplicate {
            return Err(MatrixSpecError::DuplicateRoutingEdge {
                source: edge.source,
                target: edge.target,
                is_main_output: edge.is_main_output,
            });
        }
        self.edges.push(edge);
        if let Err(err) = self.detect_routing_cycle() {
            self.edges.pop();
            return Err(err);
        }
        Ok(())
    }

    pub fn set_solo_selection_mode(
        &mut self,
        mode: SoloSelectionMode,
        keep_solo_id: Option<BusId>,
    ) -> Result<BTreeSet<BusId>, MatrixSpecError> {
        if let Some(target_id) = keep_solo_id
            && !self.nodes.contains_key(&target_id)
        {
            return Err(MatrixSpecError::BusNotFound { bus_id: target_id });
        }
        self.solo_selection_mode = mode;
        let mut cleared = BTreeSet::new();
        if mode == SoloSelectionMode::Exclusive {
            let active_ids: Vec<BusId> = self
                .nodes
                .values()
                .filter(|node| node.solo_active)
                .map(|node| node.id)
                .collect();
            if active_ids.len() > 1 {
                let retained = match keep_solo_id {
                    Some(id) if active_ids.contains(&id) => Some(id),
                    _ => active_ids.first().copied(),
                };
                for id in active_ids {
                    if Some(id) != retained
                        && let Some(node) = self.nodes.get_mut(&id)
                    {
                        node.solo_active = false;
                        cleared.insert(id);
                    }
                }
            }
        }
        Ok(cleared)
    }

    pub fn solo_selection_mode(&self) -> SoloSelectionMode {
        self.solo_selection_mode
    }

    pub fn set_global_listen_mode(&mut self, mode: SoloListenMode) {
        self.global_listen_mode = mode;
    }

    pub fn global_listen_mode(&self) -> SoloListenMode {
        self.global_listen_mode
    }

    pub fn set_solo_mute_priority(&mut self, priority: SoloMutePriority) {
        self.solo_mute_priority = priority;
    }

    pub fn set_pre_fader_muted_by_explicit_mute(&mut self, muted: bool) {
        self.pre_fader_muted_by_explicit_mute = muted;
    }

    pub fn set_monitor_dim_config(
        &mut self,
        config: MonitorDimConfig,
    ) -> Result<(), MatrixSpecError> {
        if !config.dim_attenuation_db.is_finite()
            || config.dim_attenuation_db < MIN_DIM_DB
            || config.dim_attenuation_db > MAX_DIM_DB
        {
            return Err(MatrixSpecError::InvalidDimAttenuation {
                value: config.dim_attenuation_db,
            });
        }
        self.monitor_dim_config = config;
        Ok(())
    }

    pub fn set_explicit_mute(&mut self, bus_id: BusId, muted: bool) -> Result<(), MatrixSpecError> {
        let Some(node) = self.nodes.get_mut(&bus_id) else {
            return Err(MatrixSpecError::BusNotFound { bus_id });
        };
        node.explicit_mute = muted;
        Ok(())
    }

    pub fn set_solo_safe(&mut self, bus_id: BusId, safe: bool) -> Result<(), MatrixSpecError> {
        let Some(node) = self.nodes.get_mut(&bus_id) else {
            return Err(MatrixSpecError::BusNotFound { bus_id });
        };
        node.solo_safe = safe;
        Ok(())
    }

    pub fn set_fader_gain_db(
        &mut self,
        bus_id: BusId,
        gain_db: f64,
    ) -> Result<(), MatrixSpecError> {
        if !gain_db.is_finite() {
            return Err(MatrixSpecError::InvalidGainValue {
                bus_id,
                value: gain_db,
            });
        }
        let Some(node) = self.nodes.get_mut(&bus_id) else {
            return Err(MatrixSpecError::BusNotFound { bus_id });
        };
        node.fader_gain_db = gain_db;
        Ok(())
    }

    pub fn toggle_solo(
        &mut self,
        target: BusId,
        activate: bool,
    ) -> Result<SoloToggleOutcome, MatrixSpecError> {
        if !self.nodes.contains_key(&target) {
            return Err(MatrixSpecError::BusNotFound { bus_id: target });
        }
        let mut cleared_buses = BTreeSet::new();
        if activate && self.solo_selection_mode == SoloSelectionMode::Exclusive {
            for (id, node) in &mut self.nodes {
                if *id != target && node.solo_active {
                    node.solo_active = false;
                    cleared_buses.insert(*id);
                }
            }
        }
        if let Some(node) = self.nodes.get_mut(&target) {
            node.solo_active = activate;
        }
        let active_solo_count = self.nodes.values().filter(|node| node.solo_active).count();
        Ok(SoloToggleOutcome {
            target,
            solo_active: activate,
            cleared_buses,
            active_solo_count,
        })
    }

    pub fn solo_defeat_all(&mut self) -> BTreeSet<BusId> {
        let mut cleared = BTreeSet::new();
        for (id, node) in &mut self.nodes {
            if node.solo_active {
                node.solo_active = false;
                cleared.insert(*id);
            }
        }
        cleared
    }

    pub fn master_bus_id(&self) -> Option<BusId> {
        self.master_bus_id
    }

    pub fn bus_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn evaluate(&self) -> Result<MatrixEvaluationResult, MatrixSpecError> {
        self.detect_routing_cycle()?;
        let topological_order = self.compute_topological_order()?;

        let mut forward_adj: BTreeMap<BusId, BTreeSet<BusId>> = BTreeMap::new();
        let mut reverse_adj: BTreeMap<BusId, BTreeSet<BusId>> = BTreeMap::new();
        for id in self.nodes.keys() {
            forward_adj.insert(*id, BTreeSet::new());
            reverse_adj.insert(*id, BTreeSet::new());
        }
        for edge in &self.edges {
            if edge.enabled {
                if let Some(targets) = forward_adj.get_mut(&edge.source) {
                    targets.insert(edge.target);
                }
                if let Some(sources) = reverse_adj.get_mut(&edge.target) {
                    sources.insert(edge.source);
                }
            }
        }

        let mut active_solo_buses = BTreeSet::new();
        let mut solo_safe_buses = BTreeSet::new();
        let mut explicit_muted_buses = BTreeSet::new();
        for (id, node) in &self.nodes {
            if node.solo_active {
                active_solo_buses.insert(*id);
            }
            if node.solo_safe {
                solo_safe_buses.insert(*id);
            }
            if node.explicit_mute {
                explicit_muted_buses.insert(*id);
            }
        }

        let has_active_solo = !active_solo_buses.is_empty();
        let sip_active = has_active_solo && self.global_listen_mode == SoloListenMode::SoloInPlace;

        let upstream_of_solo = if sip_active {
            collect_reachable(&active_solo_buses, &reverse_adj)
        } else {
            BTreeSet::new()
        };
        let downstream_of_solo = if sip_active {
            collect_reachable(&active_solo_buses, &forward_adj)
        } else {
            BTreeSet::new()
        };
        let downstream_of_solo_safe = if sip_active {
            collect_reachable(&solo_safe_buses, &forward_adj)
        } else {
            BTreeSet::new()
        };

        let mut bus_states = BTreeMap::new();
        let mut implicit_muted_buses = BTreeSet::new();

        for (id, node) in &self.nodes {
            let penetration_role = if !sip_active {
                if node.solo_safe {
                    SipPenetrationRole::SoloSafeExempt
                } else {
                    SipPenetrationRole::None
                }
            } else if node.solo_active {
                SipPenetrationRole::DirectSolo
            } else {
                let is_up = upstream_of_solo.contains(id);
                let is_down = downstream_of_solo.contains(id);
                match (is_up, is_down) {
                    (true, true) => SipPenetrationRole::UpstreamAndDownstream,
                    (true, false) => SipPenetrationRole::UpstreamFeeder,
                    (false, true) => SipPenetrationRole::DownstreamReceiver,
                    (false, false) => {
                        if node.solo_safe {
                            SipPenetrationRole::SoloSafeExempt
                        } else if downstream_of_solo_safe.contains(id) {
                            SipPenetrationRole::SoloSafeDownstream
                        } else {
                            SipPenetrationRole::None
                        }
                    }
                }
            };

            let implicit_mute = sip_active && penetration_role == SipPenetrationRole::None;
            if implicit_mute {
                implicit_muted_buses.insert(*id);
            }

            let effective_explicit_mute = match self.solo_mute_priority {
                SoloMutePriority::SoloOverridesExplicitMute => {
                    node.explicit_mute && !node.solo_active
                }
                SoloMutePriority::ExplicitMuteOverridesSolo => node.explicit_mute,
            };

            let mute_state = match (effective_explicit_mute, implicit_mute) {
                (false, false) => EffectiveMuteState::Audible,
                (true, false) => EffectiveMuteState::ExplicitlyMuted,
                (false, true) => EffectiveMuteState::ImplicitlyMutedBySolo,
                (true, true) => EffectiveMuteState::ExplicitAndImplicitMuted,
            };
            let effective_muted = mute_state != EffectiveMuteState::Audible;

            bus_states.insert(
                *id,
                BusMuteSoloState {
                    bus_id: *id,
                    kind: node.kind,
                    explicit_mute: node.explicit_mute,
                    implicit_mute,
                    solo_active: node.solo_active,
                    solo_safe: node.solo_safe,
                    effective_muted,
                    mute_state,
                    penetration_role,
                    main_mix_gain_db: node.fader_gain_db,
                },
            );
        }

        let mut sorted_edges = self.edges.clone();
        sorted_edges.sort_by(|left, right| {
            left.source
                .cmp(&right.source)
                .then_with(|| left.target.cmp(&right.target))
                .then_with(|| left.is_main_output.cmp(&right.is_main_output))
        });

        let mut edge_states = Vec::with_capacity(sorted_edges.len());
        for edge in &sorted_edges {
            let source_state = bus_states.get(&edge.source);
            let (blocked_by_explicit_mute, blocked_by_implicit_mute) = match source_state {
                Some(state) => {
                    let effective_explicit = match self.solo_mute_priority {
                        SoloMutePriority::SoloOverridesExplicitMute => {
                            state.explicit_mute && !state.solo_active
                        }
                        SoloMutePriority::ExplicitMuteOverridesSolo => state.explicit_mute,
                    };
                    match edge.tap_point {
                        SendTapPoint::PostFader => (effective_explicit, state.implicit_mute),
                        SendTapPoint::PreFader => {
                            let pre_explicit =
                                effective_explicit && self.pre_fader_muted_by_explicit_mute;
                            (pre_explicit, false)
                        }
                    }
                }
                None => (true, true),
            };
            let signal_passing =
                edge.enabled && !blocked_by_explicit_mute && !blocked_by_implicit_mute;
            edge_states.push(EdgeFlowState {
                source: edge.source,
                target: edge.target,
                tap_point: edge.tap_point,
                is_main_output: edge.is_main_output,
                enabled: edge.enabled,
                signal_passing,
                blocked_by_explicit_mute,
                blocked_by_implicit_mute,
            });
        }

        let listen_bus_active =
            has_active_solo && self.global_listen_mode != SoloListenMode::SoloInPlace;
        let mut tapped_buses = BTreeMap::new();
        if listen_bus_active {
            for bus_id in &active_solo_buses {
                if let Some(node) = self.nodes.get(bus_id) {
                    let (tap_point, tap_gain_db, bypasses_explicit_mute, audible_in_monitor) =
                        match self.global_listen_mode {
                            SoloListenMode::PreFaderListen => {
                                (SendTapPoint::PreFader, 0.0, true, true)
                            }
                            SoloListenMode::AfterFaderListen => {
                                let bypassed = self.solo_mute_priority
                                    == SoloMutePriority::SoloOverridesExplicitMute;
                                let audible = !node.explicit_mute || bypassed;
                                (
                                    SendTapPoint::PostFader,
                                    node.fader_gain_db,
                                    bypassed,
                                    audible,
                                )
                            }
                            SoloListenMode::SoloInPlace => {
                                (SendTapPoint::PostFader, node.fader_gain_db, false, false)
                            }
                        };
                    tapped_buses.insert(
                        *bus_id,
                        MonitorTapDetail {
                            bus_id: *bus_id,
                            tap_point,
                            tap_gain_db,
                            bypasses_explicit_mute,
                            audible_in_monitor,
                        },
                    );
                }
            }
        }

        let monitor_routing = MonitorBusRoutingState {
            listen_bus_active,
            listen_mode: self.global_listen_mode,
            tapped_buses,
        };

        let auto_dim_triggered = listen_bus_active && self.monitor_dim_config.auto_dim_on_pfl_afl;
        let manual_dim_triggered = self.monitor_dim_config.manual_dim_active;
        let dim_source = if !self.monitor_dim_config.enabled {
            DimTriggerSource::Inactive
        } else {
            match (manual_dim_triggered, auto_dim_triggered) {
                (false, false) => DimTriggerSource::Inactive,
                (true, false) => DimTriggerSource::ManualDim,
                (false, true) => DimTriggerSource::AutoPflAflListen,
                (true, true) => DimTriggerSource::ManualAndAutoListen,
            }
        };
        let dim_active = dim_source != DimTriggerSource::Inactive;
        let attenuation_db = if dim_active {
            self.monitor_dim_config.dim_attenuation_db
        } else {
            0.0
        };
        let linear_gain_factor = 10.0_f64.powf(attenuation_db / 20.0);
        let main_output_replaced_by_cue =
            listen_bus_active && self.monitor_dim_config.exclusive_monitor_cue;

        let main_dim_state = MainOutputDimState {
            dim_active,
            dim_source,
            attenuation_db,
            linear_gain_factor,
            main_output_replaced_by_cue,
        };

        let state_digest = compute_state_digest(
            self.solo_selection_mode,
            self.global_listen_mode,
            self.solo_mute_priority,
            &topological_order,
            &bus_states,
            &edge_states,
            &monitor_routing,
            &main_dim_state,
        );

        Ok(MatrixEvaluationResult {
            topological_order,
            bus_states,
            edge_states,
            active_solo_buses,
            solo_safe_buses,
            explicit_muted_buses,
            implicit_muted_buses,
            monitor_routing,
            main_dim_state,
            state_digest,
        })
    }

    fn detect_routing_cycle(&self) -> Result<(), MatrixSpecError> {
        let mut adj: BTreeMap<BusId, BTreeSet<BusId>> = BTreeMap::new();
        for id in self.nodes.keys() {
            adj.insert(*id, BTreeSet::new());
        }
        for edge in &self.edges {
            if let Some(targets) = adj.get_mut(&edge.source) {
                targets.insert(edge.target);
            }
        }

        let mut color: BTreeMap<BusId, u8> = BTreeMap::new();
        let mut stack: Vec<BusId> = Vec::new();
        for start_id in self.nodes.keys().copied() {
            let start_color = match color.get(&start_id) {
                Some(val) => *val,
                None => 0,
            };
            if start_color == 0 {
                dfs_cycle_check(start_id, &adj, &mut color, &mut stack)?;
            }
        }
        Ok(())
    }

    fn compute_topological_order(&self) -> Result<Vec<BusId>, MatrixSpecError> {
        let mut indegree: BTreeMap<BusId, usize> = BTreeMap::new();
        let mut adj: BTreeMap<BusId, BTreeSet<BusId>> = BTreeMap::new();
        for id in self.nodes.keys() {
            indegree.insert(*id, 0);
            adj.insert(*id, BTreeSet::new());
        }
        for edge in &self.edges {
            let inserted = match adj.get_mut(&edge.source) {
                Some(targets) => targets.insert(edge.target),
                None => false,
            };
            if inserted && let Some(deg) = indegree.get_mut(&edge.target) {
                *deg += 1;
            }
        }

        let mut ready: BTreeSet<BusId> = BTreeSet::new();
        for (id, deg) in &indegree {
            if *deg == 0 {
                ready.insert(*id);
            }
        }

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(current) = ready.pop_first() {
            order.push(current);
            if let Some(neighbors) = adj.get(&current) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(*next);
                        }
                    }
                }
            }
        }

        if order.len() != self.nodes.len() {
            self.detect_routing_cycle()?;
        }
        Ok(order)
    }
}

fn dfs_cycle_check(
    node: BusId,
    adj: &BTreeMap<BusId, BTreeSet<BusId>>,
    color: &mut BTreeMap<BusId, u8>,
    stack: &mut Vec<BusId>,
) -> Result<(), MatrixSpecError> {
    color.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adj.get(&node) {
        for next in neighbors.iter().copied() {
            let state = match color.get(&next) {
                Some(val) => *val,
                None => 0,
            };
            if state == 1 {
                let mut cycle_path = Vec::new();
                if let Some(pos) = stack.iter().position(|id| *id == next) {
                    cycle_path.extend_from_slice(&stack[pos..]);
                }
                cycle_path.push(next);
                return Err(MatrixSpecError::RoutingCycleDetected { cycle_path });
            }
            if state == 0 {
                dfs_cycle_check(next, adj, color, stack)?;
            }
        }
    }

    stack.pop();
    color.insert(node, 2);
    Ok(())
}

fn collect_reachable(
    seeds: &BTreeSet<BusId>,
    adj: &BTreeMap<BusId, BTreeSet<BusId>>,
) -> BTreeSet<BusId> {
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    for seed in seeds {
        if let Some(neighbors) = adj.get(seed) {
            for next in neighbors {
                if visited.insert(*next) {
                    queue.push_back(*next);
                }
            }
        }
    }
    while let Some(current) = queue.pop_front() {
        if let Some(neighbors) = adj.get(&current) {
            for next in neighbors {
                if visited.insert(*next) {
                    queue.push_back(*next);
                }
            }
        }
    }
    visited
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(hash, normalized.to_bits());
}

#[allow(clippy::too_many_arguments)]
fn compute_state_digest(
    selection_mode: SoloSelectionMode,
    listen_mode: SoloListenMode,
    priority: SoloMutePriority,
    topological_order: &[BusId],
    bus_states: &BTreeMap<BusId, BusMuteSoloState>,
    edge_states: &[EdgeFlowState],
    monitor_routing: &MonitorBusRoutingState,
    main_dim_state: &MainOutputDimState,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_bytes(
        &mut hash,
        &[
            selection_mode.discriminant_code(),
            listen_mode.discriminant_code(),
            priority.discriminant_code(),
        ],
    );
    for id in topological_order {
        fnv1a_update_u64(&mut hash, id.0);
    }
    for state in bus_states.values() {
        fnv1a_update_u64(&mut hash, state.bus_id.0);
        fnv1a_update_bytes(
            &mut hash,
            &[
                state.kind.discriminant_code(),
                u8::from(state.explicit_mute),
                u8::from(state.implicit_mute),
                u8::from(state.solo_active),
                u8::from(state.solo_safe),
                u8::from(state.effective_muted),
                state.mute_state.discriminant_code(),
                state.penetration_role.discriminant_code(),
            ],
        );
        fnv1a_update_f64(&mut hash, state.main_mix_gain_db);
    }
    for edge in edge_states {
        fnv1a_update_u64(&mut hash, edge.source.0);
        fnv1a_update_u64(&mut hash, edge.target.0);
        fnv1a_update_bytes(
            &mut hash,
            &[
                edge.tap_point.discriminant_code(),
                u8::from(edge.is_main_output),
                u8::from(edge.enabled),
                u8::from(edge.signal_passing),
                u8::from(edge.blocked_by_explicit_mute),
                u8::from(edge.blocked_by_implicit_mute),
            ],
        );
    }
    fnv1a_update_bytes(
        &mut hash,
        &[
            u8::from(monitor_routing.listen_bus_active),
            monitor_routing.listen_mode.discriminant_code(),
        ],
    );
    for detail in monitor_routing.tapped_buses.values() {
        fnv1a_update_u64(&mut hash, detail.bus_id.0);
        fnv1a_update_bytes(
            &mut hash,
            &[
                detail.tap_point.discriminant_code(),
                u8::from(detail.bypasses_explicit_mute),
                u8::from(detail.audible_in_monitor),
            ],
        );
        fnv1a_update_f64(&mut hash, detail.tap_gain_db);
    }
    fnv1a_update_bytes(
        &mut hash,
        &[
            u8::from(main_dim_state.dim_active),
            main_dim_state.dim_source.discriminant_code(),
            u8::from(main_dim_state.main_output_replaced_by_cue),
        ],
    );
    fnv1a_update_f64(&mut hash, main_dim_state.attenuation_db);
    hash
}

#[cfg(test)]
mod tests;
