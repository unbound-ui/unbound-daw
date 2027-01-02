use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SidechainBusId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PluginInstanceId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RouteEdgeId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Surround51,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::MidSide => 2,
            Self::Surround51 => 6,
        }
    }

    pub fn is_compatible_with(self, other: Self, strict: bool) -> bool {
        if strict {
            self == other
        } else {
            self.channel_count() == other.channel_count()
                || self == Self::Mono
                || other == Self::Mono
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧声道",
            Self::Surround51 => "环绕声5.1",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BusLifecycleState {
    Active,
    IdleGrace,
    PendingDisconnect,
    Disconnected,
    Reclaimed,
}

impl BusLifecycleState {
    pub fn is_live(self) -> bool {
        matches!(
            self,
            Self::Active | Self::IdleGrace | Self::PendingDisconnect
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "活跃",
            Self::IdleGrace => "空闲宽限",
            Self::PendingDisconnect => "待断连",
            Self::Disconnected => "已断连",
            Self::Reclaimed => "已回收",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DisconnectReason {
    SourceRemoved,
    DestinationRemoved,
    DestinationBypassedTimeout,
    PluginCrashedOrUnloaded,
    PluginSidechainDisabled,
    IdleSilenceTimeout,
    CycleDetected,
    ManualDisconnect,
    ChannelLayoutMismatch,
    OrphanedBus,
}

impl DisconnectReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::SourceRemoved => "源轨道或源插件已移除",
            Self::DestinationRemoved => "目标插件已移除",
            Self::DestinationBypassedTimeout => "目标插件旁路超时",
            Self::PluginCrashedOrUnloaded => "插件已崩溃或卸载",
            Self::PluginSidechainDisabled => "目标插件已禁用侧链",
            Self::IdleSilenceTimeout => "侧链静音空闲超时",
            Self::CycleDetected => "检测到侧链环路依赖",
            Self::ManualDisconnect => "手动断开连接",
            Self::ChannelLayoutMismatch => "声道布局不兼容",
            Self::OrphanedBus => "孤立无引用侧链总线",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum GcTriggerKind {
    ExplicitUnbind,
    PluginLifecycleEvent,
    SilenceSweep,
    GraphTopologyAudit,
    ManualForceReclaim,
}

impl GcTriggerKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::ExplicitUnbind => "显式解绑",
            Self::PluginLifecycleEvent => "插件生命周期事件",
            Self::SilenceSweep => "静音空闲扫描",
            Self::GraphTopologyAudit => "拓扑环路审计",
            Self::ManualForceReclaim => "手动强制回收",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcPolicy {
    pub idle_grace_blocks: u64,
    pub orphan_reclaim_delay_blocks: u64,
    pub bypass_disconnect_delay_blocks: u64,
    pub auto_disconnect_on_source_remove: bool,
    pub auto_disconnect_on_dest_remove: bool,
    pub auto_disconnect_on_dest_bypass: bool,
    pub auto_disconnect_on_sidechain_disable: bool,
    pub auto_disconnect_on_cycle: bool,
    pub strict_channel_compatibility: bool,
    pub silence_threshold_mb: i32,
    pub max_history_entries: usize,
}

impl GcPolicy {
    pub fn default_studio() -> Self {
        Self {
            idle_grace_blocks: 16,
            orphan_reclaim_delay_blocks: 32,
            bypass_disconnect_delay_blocks: 24,
            auto_disconnect_on_source_remove: true,
            auto_disconnect_on_dest_remove: true,
            auto_disconnect_on_dest_bypass: true,
            auto_disconnect_on_sidechain_disable: true,
            auto_disconnect_on_cycle: true,
            strict_channel_compatibility: false,
            silence_threshold_mb: -9600,
            max_history_entries: 1024,
        }
    }

    pub fn aggressive_live() -> Self {
        Self {
            idle_grace_blocks: 4,
            orphan_reclaim_delay_blocks: 8,
            bypass_disconnect_delay_blocks: 6,
            auto_disconnect_on_source_remove: true,
            auto_disconnect_on_dest_remove: true,
            auto_disconnect_on_dest_bypass: true,
            auto_disconnect_on_sidechain_disable: true,
            auto_disconnect_on_cycle: true,
            strict_channel_compatibility: true,
            silence_threshold_mb: -7200,
            max_history_entries: 512,
        }
    }

    pub fn conservative_archival() -> Self {
        Self {
            idle_grace_blocks: 128,
            orphan_reclaim_delay_blocks: 256,
            bypass_disconnect_delay_blocks: 192,
            auto_disconnect_on_source_remove: true,
            auto_disconnect_on_dest_remove: true,
            auto_disconnect_on_dest_bypass: false,
            auto_disconnect_on_sidechain_disable: true,
            auto_disconnect_on_cycle: true,
            strict_channel_compatibility: false,
            silence_threshold_mb: -12000,
            max_history_entries: 2048,
        }
    }

    pub fn validate(&self) -> Result<(), SidechainGcError> {
        if self.idle_grace_blocks == 0 {
            return Err(SidechainGcError::InvalidPolicy(
                "空闲宽限块数必须大于零".to_string(),
            ));
        }
        if self.orphan_reclaim_delay_blocks == 0 {
            return Err(SidechainGcError::InvalidPolicy(
                "孤立总线回收延迟块数必须大于零".to_string(),
            ));
        }
        if self.bypass_disconnect_delay_blocks == 0 {
            return Err(SidechainGcError::InvalidPolicy(
                "旁路断连延迟块数必须大于零".to_string(),
            ));
        }
        if self.silence_threshold_mb > 0 || self.silence_threshold_mb < -19200 {
            return Err(SidechainGcError::InvalidPolicy(
                "静音阈值必须位于 -19200 到 0 毫分贝之间".to_string(),
            ));
        }
        if self.max_history_entries == 0 {
            return Err(SidechainGcError::InvalidPolicy(
                "历史记录上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SidechainGcError {
    InvalidPolicy(String),
    DuplicateTrack(TrackId),
    DuplicatePlugin(PluginInstanceId),
    DuplicateBus(SidechainBusId),
    DuplicateRoute(RouteEdgeId),
    TrackNotFound(TrackId),
    PluginNotFound(PluginInstanceId),
    BusNotFound(SidechainBusId),
    RouteNotFound(RouteEdgeId),
    TrackRemoved(TrackId),
    PluginRemoved(PluginInstanceId),
    SidechainDisabled(PluginInstanceId),
    ChannelLayoutMismatch {
        bus_layout: ChannelLayout,
        plugin_layout: ChannelLayout,
    },
    CycleIntroduced {
        source_track: TrackId,
        dest_track: TrackId,
    },
    NonMonotonicBlock {
        current: u64,
        requested: u64,
    },
    InvalidGainMb(i32),
    InvalidStateTransition {
        from: BusLifecycleState,
        to: BusLifecycleState,
    },
    BusNotReclaimable(SidechainBusId),
    BusAlreadyReclaimed(SidechainBusId),
    RouteAlreadyDisconnected(RouteEdgeId),
    EmptyName(String),
}

impl fmt::Display for SidechainGcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "回收策略无效：{}", msg),
            Self::DuplicateTrack(id) => write!(f, "轨道编号重复：{}", id.0),
            Self::DuplicatePlugin(id) => write!(f, "插件实例编号重复：{}", id.0),
            Self::DuplicateBus(id) => write!(f, "侧链总线编号重复：{}", id.0),
            Self::DuplicateRoute(id) => write!(f, "侧链路由编号重复：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id.0),
            Self::PluginNotFound(id) => write!(f, "未找到指定插件实例：{}", id.0),
            Self::BusNotFound(id) => write!(f, "未找到指定侧链总线：{}", id.0),
            Self::RouteNotFound(id) => write!(f, "未找到指定侧链路由：{}", id.0),
            Self::TrackRemoved(id) => write!(f, "轨道已被移除，无法继续绑定：{}", id.0),
            Self::PluginRemoved(id) => write!(f, "插件实例已被移除，无法继续绑定：{}", id.0),
            Self::SidechainDisabled(id) => write!(f, "目标插件未启用侧链输入：{}", id.0),
            Self::ChannelLayoutMismatch {
                bus_layout,
                plugin_layout,
            } => write!(
                f,
                "声道布局不兼容：总线为{}，插件为{}",
                bus_layout.label(),
                plugin_layout.label()
            ),
            Self::CycleIntroduced {
                source_track,
                dest_track,
            } => write!(
                f,
                "连接将引入侧链环路依赖：源轨道 {} -> 目标轨道 {}",
                source_track.0, dest_track.0
            ),
            Self::NonMonotonicBlock { current, requested } => write!(
                f,
                "音频块序号必须单调递增：当前 {}，请求 {}",
                current, requested
            ),
            Self::InvalidGainMb(gain_mb) => {
                write!(
                    f,
                    "侧链增益超出合法范围（-12000..=2400 毫分贝）：{}",
                    gain_mb
                )
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法总线状态迁移：{} -> {}", from.label(), to.label())
            }
            Self::BusNotReclaimable(id) => {
                write!(f, "侧链总线仍处于活跃或受保护状态，无法回收：{}", id.0)
            }
            Self::BusAlreadyReclaimed(id) => write!(f, "侧链总线已完成回收：{}", id.0),
            Self::RouteAlreadyDisconnected(id) => write!(f, "侧链路由已处于断连状态：{}", id.0),
            Self::EmptyName(kind) => write!(f, "{}名称不能为空", kind),
        }
    }
}

impl std::error::Error for SidechainGcError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackNodeState {
    pub track_id: TrackId,
    pub name: String,
    pub alive: bool,
    pub muted: bool,
    pub last_signal_block: u64,
    pub peak_level_mb: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginNodeState {
    pub plugin_id: PluginInstanceId,
    pub track_id: TrackId,
    pub name: String,
    pub alive: bool,
    pub bypassed: bool,
    pub sidechain_enabled: bool,
    pub supported_layout: ChannelLayout,
    pub bypass_since_block: Option<u64>,
    pub last_active_block: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SidechainRoute {
    pub edge_id: RouteEdgeId,
    pub bus_id: SidechainBusId,
    pub source_track: TrackId,
    pub source_plugin: Option<PluginInstanceId>,
    pub dest_track: TrackId,
    pub dest_plugin: PluginInstanceId,
    pub layout: ChannelLayout,
    pub gain_mb: i32,
    pub pre_fader: bool,
    pub pinned: bool,
    pub state: BusLifecycleState,
    pub created_block: u64,
    pub last_active_block: u64,
    pub idle_since_block: Option<u64>,
    pub disconnected_at_block: Option<u64>,
    pub reclaimed_at_block: Option<u64>,
    pub disconnect_reason: Option<DisconnectReason>,
    pub revision: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SidechainBusSlot {
    pub bus_id: SidechainBusId,
    pub layout: ChannelLayout,
    pub state: BusLifecycleState,
    pub bound_routes: BTreeSet<RouteEdgeId>,
    pub created_block: u64,
    pub last_active_block: u64,
    pub disconnected_at_block: Option<u64>,
    pub reclaimed_at_block: Option<u64>,
    pub revision: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcActionRecord {
    pub sequence: u64,
    pub block_index: u64,
    pub trigger: GcTriggerKind,
    pub bus_id: SidechainBusId,
    pub edge_id: Option<RouteEdgeId>,
    pub from_state: BusLifecycleState,
    pub to_state: BusLifecycleState,
    pub reason: Option<DisconnectReason>,
    pub detail: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcSweepReport {
    pub block_index: u64,
    pub trigger: GcTriggerKind,
    pub routes_moved_to_grace: usize,
    pub routes_restored_active: usize,
    pub routes_disconnected: usize,
    pub buses_disconnected: usize,
    pub buses_reclaimed: usize,
    pub cycles_broken: usize,
    pub actions: Vec<GcActionRecord>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GraphIntegrityReport {
    pub is_clean: bool,
    pub dangling_routes: Vec<RouteEdgeId>,
    pub orphaned_buses: Vec<SidechainBusId>,
    pub cycle_edges: Vec<RouteEdgeId>,
    pub layout_mismatches: Vec<RouteEdgeId>,
    pub fingerprint: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SidechainGcStats {
    pub total_buses_created: u64,
    pub total_routes_created: u64,
    pub active_buses: usize,
    pub idle_grace_buses: usize,
    pub pending_disconnect_buses: usize,
    pub disconnected_buses: usize,
    pub reclaimed_buses: u64,
    pub active_routes: usize,
    pub disconnected_routes: usize,
    pub cycles_broken: u64,
    pub history_entries: usize,
}

#[derive(Clone, Debug)]
pub struct SidechainBusGcManager {
    policy: GcPolicy,
    current_block: u64,
    next_sequence: u64,
    total_buses_created: u64,
    total_routes_created: u64,
    reclaimed_buses_total: u64,
    cycles_broken_total: u64,
    tracks: BTreeMap<TrackId, TrackNodeState>,
    plugins: BTreeMap<PluginInstanceId, PluginNodeState>,
    buses: BTreeMap<SidechainBusId, SidechainBusSlot>,
    routes: BTreeMap<RouteEdgeId, SidechainRoute>,
    history: Vec<GcActionRecord>,
}

impl SidechainBusGcManager {
    pub fn new(policy: GcPolicy) -> Result<Self, SidechainGcError> {
        policy.validate()?;
        Ok(Self {
            policy,
            current_block: 0,
            next_sequence: 1,
            total_buses_created: 0,
            total_routes_created: 0,
            reclaimed_buses_total: 0,
            cycles_broken_total: 0,
            tracks: BTreeMap::new(),
            plugins: BTreeMap::new(),
            buses: BTreeMap::new(),
            routes: BTreeMap::new(),
            history: Vec::new(),
        })
    }

    pub fn policy(&self) -> &GcPolicy {
        &self.policy
    }

    pub fn current_block(&self) -> u64 {
        self.current_block
    }

    pub fn set_policy(&mut self, policy: GcPolicy) -> Result<(), SidechainGcError> {
        policy.validate()?;
        self.policy = policy;
        self.trim_history();
        Ok(())
    }

    pub fn advance_block(&mut self, block_index: u64) -> Result<(), SidechainGcError> {
        if block_index < self.current_block {
            return Err(SidechainGcError::NonMonotonicBlock {
                current: self.current_block,
                requested: block_index,
            });
        }
        self.current_block = block_index;
        Ok(())
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        name: impl Into<String>,
    ) -> Result<(), SidechainGcError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(SidechainGcError::EmptyName("轨道".to_string()));
        }
        if self.tracks.contains_key(&track_id) {
            return Err(SidechainGcError::DuplicateTrack(track_id));
        }
        self.tracks.insert(
            track_id,
            TrackNodeState {
                track_id,
                name: name_str,
                alive: true,
                muted: false,
                last_signal_block: self.current_block,
                peak_level_mb: -14400,
            },
        );
        Ok(())
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: PluginInstanceId,
        track_id: TrackId,
        name: impl Into<String>,
        supported_layout: ChannelLayout,
        sidechain_enabled: bool,
    ) -> Result<(), SidechainGcError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(SidechainGcError::EmptyName("插件".to_string()));
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(SidechainGcError::TrackNotFound(track_id))?;
        if !track.alive {
            return Err(SidechainGcError::TrackRemoved(track_id));
        }
        if self.plugins.contains_key(&plugin_id) {
            return Err(SidechainGcError::DuplicatePlugin(plugin_id));
        }
        self.plugins.insert(
            plugin_id,
            PluginNodeState {
                plugin_id,
                track_id,
                name: name_str,
                alive: true,
                bypassed: false,
                sidechain_enabled,
                supported_layout,
                bypass_since_block: None,
                last_active_block: self.current_block,
            },
        );
        Ok(())
    }

    pub fn create_bus(
        &mut self,
        bus_id: SidechainBusId,
        layout: ChannelLayout,
    ) -> Result<(), SidechainGcError> {
        if self.buses.contains_key(&bus_id) {
            return Err(SidechainGcError::DuplicateBus(bus_id));
        }
        self.buses.insert(
            bus_id,
            SidechainBusSlot {
                bus_id,
                layout,
                state: BusLifecycleState::Active,
                bound_routes: BTreeSet::new(),
                created_block: self.current_block,
                last_active_block: self.current_block,
                disconnected_at_block: None,
                reclaimed_at_block: None,
                revision: 1,
            },
        );
        self.total_buses_created += 1;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn connect_route(
        &mut self,
        edge_id: RouteEdgeId,
        bus_id: SidechainBusId,
        source_track: TrackId,
        source_plugin: Option<PluginInstanceId>,
        dest_plugin: PluginInstanceId,
        gain_mb: i32,
        pre_fader: bool,
        pinned: bool,
    ) -> Result<(), SidechainGcError> {
        if !(-12000..=2400).contains(&gain_mb) {
            return Err(SidechainGcError::InvalidGainMb(gain_mb));
        }
        if self.routes.contains_key(&edge_id) {
            return Err(SidechainGcError::DuplicateRoute(edge_id));
        }
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(SidechainGcError::BusNotFound(bus_id))?;
        if bus.state == BusLifecycleState::Reclaimed {
            return Err(SidechainGcError::BusAlreadyReclaimed(bus_id));
        }
        let bus_layout = bus.layout;

        let src_track_state = self
            .tracks
            .get(&source_track)
            .ok_or(SidechainGcError::TrackNotFound(source_track))?;
        if !src_track_state.alive {
            return Err(SidechainGcError::TrackRemoved(source_track));
        }

        if let Some(sp_id) = source_plugin {
            let sp = self
                .plugins
                .get(&sp_id)
                .ok_or(SidechainGcError::PluginNotFound(sp_id))?;
            if !sp.alive {
                return Err(SidechainGcError::PluginRemoved(sp_id));
            }
            if sp.track_id != source_track {
                return Err(SidechainGcError::TrackNotFound(source_track));
            }
        }

        let dest = self
            .plugins
            .get(&dest_plugin)
            .ok_or(SidechainGcError::PluginNotFound(dest_plugin))?;
        if !dest.alive {
            return Err(SidechainGcError::PluginRemoved(dest_plugin));
        }
        if !dest.sidechain_enabled {
            return Err(SidechainGcError::SidechainDisabled(dest_plugin));
        }
        if !bus_layout.is_compatible_with(
            dest.supported_layout,
            self.policy.strict_channel_compatibility,
        ) {
            return Err(SidechainGcError::ChannelLayoutMismatch {
                bus_layout,
                plugin_layout: dest.supported_layout,
            });
        }
        let dest_track = dest.track_id;

        if source_track == dest_track || self.would_create_cycle(source_track, dest_track) {
            return Err(SidechainGcError::CycleIntroduced {
                source_track,
                dest_track,
            });
        }

        let route = SidechainRoute {
            edge_id,
            bus_id,
            source_track,
            source_plugin,
            dest_track,
            dest_plugin,
            layout: bus_layout,
            gain_mb,
            pre_fader,
            pinned,
            state: BusLifecycleState::Active,
            created_block: self.current_block,
            last_active_block: self.current_block,
            idle_since_block: None,
            disconnected_at_block: None,
            reclaimed_at_block: None,
            disconnect_reason: None,
            revision: 1,
        };
        self.routes.insert(edge_id, route);
        self.total_routes_created += 1;

        if let Some(slot) = self.buses.get_mut(&bus_id) {
            slot.bound_routes.insert(edge_id);
            slot.state = BusLifecycleState::Active;
            slot.last_active_block = self.current_block;
            slot.disconnected_at_block = None;
            slot.revision += 1;
        }
        Ok(())
    }

    pub fn set_track_signal(
        &mut self,
        track_id: TrackId,
        peak_level_mb: i32,
        muted: bool,
    ) -> Result<(), SidechainGcError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainGcError::TrackNotFound(track_id))?;
        if !track.alive {
            return Err(SidechainGcError::TrackRemoved(track_id));
        }
        track.peak_level_mb = peak_level_mb;
        track.muted = muted;
        if !muted && peak_level_mb > self.policy.silence_threshold_mb {
            track.last_signal_block = self.current_block;
        }
        Ok(())
    }

    pub fn touch_route_activity(&mut self, edge_id: RouteEdgeId) -> Result<(), SidechainGcError> {
        let bus_id = {
            let route = self
                .routes
                .get_mut(&edge_id)
                .ok_or(SidechainGcError::RouteNotFound(edge_id))?;
            if !route.state.is_live() {
                return Err(SidechainGcError::RouteAlreadyDisconnected(edge_id));
            }
            route.last_active_block = self.current_block;
            route.idle_since_block = None;
            route.state = BusLifecycleState::Active;
            route.revision += 1;
            route.bus_id
        };
        if let Some(bus) = self.buses.get_mut(&bus_id) {
            bus.last_active_block = self.current_block;
            bus.state = BusLifecycleState::Active;
            bus.revision += 1;
        }
        Ok(())
    }

    pub fn set_route_pinned(
        &mut self,
        edge_id: RouteEdgeId,
        pinned: bool,
    ) -> Result<(), SidechainGcError> {
        let route = self
            .routes
            .get_mut(&edge_id)
            .ok_or(SidechainGcError::RouteNotFound(edge_id))?;
        route.pinned = pinned;
        route.revision += 1;
        Ok(())
    }

    pub fn disconnect_route_manual(
        &mut self,
        edge_id: RouteEdgeId,
    ) -> Result<GcActionRecord, SidechainGcError> {
        let (bus_id, from_state) = {
            let route = self
                .routes
                .get(&edge_id)
                .ok_or(SidechainGcError::RouteNotFound(edge_id))?;
            if route.state == BusLifecycleState::Disconnected
                || route.state == BusLifecycleState::Reclaimed
            {
                return Err(SidechainGcError::RouteAlreadyDisconnected(edge_id));
            }
            (route.bus_id, route.state)
        };
        let record = self.apply_route_disconnect(
            edge_id,
            bus_id,
            from_state,
            GcTriggerKind::ExplicitUnbind,
            DisconnectReason::ManualDisconnect,
            "手动断开侧链路由".to_string(),
        );
        Ok(record)
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> Result<GcSweepReport, SidechainGcError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainGcError::TrackNotFound(track_id))?;
        if !track.alive {
            return Err(SidechainGcError::TrackRemoved(track_id));
        }
        track.alive = false;

        let affected_plugins: Vec<PluginInstanceId> = self
            .plugins
            .values()
            .filter(|p| p.track_id == track_id && p.alive)
            .map(|p| p.plugin_id)
            .collect();
        for pid in affected_plugins {
            if let Some(plugin) = self.plugins.get_mut(&pid) {
                plugin.alive = false;
            }
        }
        self.run_gc_sweep(GcTriggerKind::PluginLifecycleEvent)
    }

    pub fn remove_plugin(
        &mut self,
        plugin_id: PluginInstanceId,
        crashed: bool,
    ) -> Result<GcSweepReport, SidechainGcError> {
        let plugin = self
            .plugins
            .get_mut(&plugin_id)
            .ok_or(SidechainGcError::PluginNotFound(plugin_id))?;
        if !plugin.alive {
            return Err(SidechainGcError::PluginRemoved(plugin_id));
        }
        plugin.alive = false;
        if crashed {
            let affected: Vec<(RouteEdgeId, SidechainBusId, BusLifecycleState)> = self
                .routes
                .values()
                .filter(|r| {
                    r.state.is_live()
                        && (r.dest_plugin == plugin_id || r.source_plugin == Some(plugin_id))
                })
                .map(|r| (r.edge_id, r.bus_id, r.state))
                .collect();
            let mut actions = Vec::new();
            for (edge_id, bus_id, from_state) in affected {
                let rec = self.apply_route_disconnect(
                    edge_id,
                    bus_id,
                    from_state,
                    GcTriggerKind::PluginLifecycleEvent,
                    DisconnectReason::PluginCrashedOrUnloaded,
                    format!("插件 {} 崩溃或卸载，自动断开侧链", plugin_id.0),
                );
                actions.push(rec);
            }
            let (buses_disconnected, buses_reclaimed, mut bus_actions) =
                self.sweep_buses(GcTriggerKind::PluginLifecycleEvent);
            let routes_disconnected = actions.len();
            actions.append(&mut bus_actions);
            return Ok(GcSweepReport {
                block_index: self.current_block,
                trigger: GcTriggerKind::PluginLifecycleEvent,
                routes_moved_to_grace: 0,
                routes_restored_active: 0,
                routes_disconnected,
                buses_disconnected,
                buses_reclaimed,
                cycles_broken: 0,
                actions,
            });
        }
        self.run_gc_sweep(GcTriggerKind::PluginLifecycleEvent)
    }

    pub fn set_plugin_bypass(
        &mut self,
        plugin_id: PluginInstanceId,
        bypassed: bool,
    ) -> Result<(), SidechainGcError> {
        let plugin = self
            .plugins
            .get_mut(&plugin_id)
            .ok_or(SidechainGcError::PluginNotFound(plugin_id))?;
        if !plugin.alive {
            return Err(SidechainGcError::PluginRemoved(plugin_id));
        }
        if bypassed && !plugin.bypassed {
            plugin.bypass_since_block = Some(self.current_block);
        } else if !bypassed {
            plugin.bypass_since_block = None;
            plugin.last_active_block = self.current_block;
        }
        plugin.bypassed = bypassed;
        Ok(())
    }

    pub fn set_plugin_sidechain_enabled(
        &mut self,
        plugin_id: PluginInstanceId,
        enabled: bool,
    ) -> Result<(), SidechainGcError> {
        let plugin = self
            .plugins
            .get_mut(&plugin_id)
            .ok_or(SidechainGcError::PluginNotFound(plugin_id))?;
        if !plugin.alive {
            return Err(SidechainGcError::PluginRemoved(plugin_id));
        }
        plugin.sidechain_enabled = enabled;
        Ok(())
    }

    pub fn change_plugin_layout(
        &mut self,
        plugin_id: PluginInstanceId,
        layout: ChannelLayout,
    ) -> Result<(), SidechainGcError> {
        let plugin = self
            .plugins
            .get_mut(&plugin_id)
            .ok_or(SidechainGcError::PluginNotFound(plugin_id))?;
        if !plugin.alive {
            return Err(SidechainGcError::PluginRemoved(plugin_id));
        }
        plugin.supported_layout = layout;
        Ok(())
    }

    pub fn run_gc_sweep(
        &mut self,
        trigger: GcTriggerKind,
    ) -> Result<GcSweepReport, SidechainGcError> {
        let mut actions = Vec::new();
        let mut routes_moved_to_grace = 0usize;
        let mut routes_restored_active = 0usize;
        let mut routes_disconnected = 0usize;
        let mut cycles_broken = 0usize;

        let route_ids: Vec<RouteEdgeId> = self.routes.keys().copied().collect();
        for edge_id in route_ids {
            let Some(route_snapshot) = self.routes.get(&edge_id).cloned() else {
                continue;
            };
            if !route_snapshot.state.is_live() {
                continue;
            }

            if let Some((reason, detail)) = self.evaluate_immediate_disconnect(&route_snapshot) {
                let rec = self.apply_route_disconnect(
                    edge_id,
                    route_snapshot.bus_id,
                    route_snapshot.state,
                    trigger,
                    reason,
                    detail,
                );
                actions.push(rec);
                routes_disconnected += 1;
                continue;
            }

            if route_snapshot.pinned {
                if route_snapshot.state != BusLifecycleState::Active {
                    if let Some(r) = self.routes.get_mut(&edge_id) {
                        let from = r.state;
                        r.state = BusLifecycleState::Active;
                        r.idle_since_block = None;
                        r.last_active_block = self.current_block;
                        r.revision += 1;
                        actions.push(self.record_action(
                            trigger,
                            route_snapshot.bus_id,
                            Some(edge_id),
                            from,
                            BusLifecycleState::Active,
                            None,
                            "固定保护路由恢复为活跃状态".to_string(),
                        ));
                        routes_restored_active += 1;
                    }
                }
                continue;
            }

            let source_has_signal = self.route_has_recent_signal(&route_snapshot);
            if source_has_signal {
                if route_snapshot.state != BusLifecycleState::Active {
                    if let Some(r) = self.routes.get_mut(&edge_id) {
                        let from = r.state;
                        r.state = BusLifecycleState::Active;
                        r.idle_since_block = None;
                        r.last_active_block = self.current_block;
                        r.revision += 1;
                        actions.push(self.record_action(
                            trigger,
                            route_snapshot.bus_id,
                            Some(edge_id),
                            from,
                            BusLifecycleState::Active,
                            None,
                            "检测到新信号活动，路由恢复为活跃".to_string(),
                        ));
                        routes_restored_active += 1;
                    }
                }
                continue;
            }

            let idle_elapsed = self
                .current_block
                .saturating_sub(route_snapshot.last_active_block);
            if idle_elapsed >= self.policy.idle_grace_blocks {
                match route_snapshot.state {
                    BusLifecycleState::Active => {
                        if let Some(r) = self.routes.get_mut(&edge_id) {
                            r.state = BusLifecycleState::IdleGrace;
                            r.idle_since_block = Some(self.current_block);
                            r.revision += 1;
                        }
                        actions.push(self.record_action(
                            trigger,
                            route_snapshot.bus_id,
                            Some(edge_id),
                            BusLifecycleState::Active,
                            BusLifecycleState::IdleGrace,
                            Some(DisconnectReason::IdleSilenceTimeout),
                            "侧链持续静音，进入空闲宽限".to_string(),
                        ));
                        routes_moved_to_grace += 1;
                    }
                    BusLifecycleState::IdleGrace => {
                        let grace_since = match route_snapshot.idle_since_block {
                            Some(b) => b,
                            None => self.current_block,
                        };
                        let grace_elapsed = self.current_block.saturating_sub(grace_since);
                        if grace_elapsed >= self.policy.idle_grace_blocks {
                            let rec = self.apply_route_disconnect(
                                edge_id,
                                route_snapshot.bus_id,
                                BusLifecycleState::IdleGrace,
                                trigger,
                                DisconnectReason::IdleSilenceTimeout,
                                "空闲宽限期届满，自动断开侧链路由".to_string(),
                            );
                            actions.push(rec);
                            routes_disconnected += 1;
                        }
                    }
                    BusLifecycleState::PendingDisconnect => {
                        let rec = self.apply_route_disconnect(
                            edge_id,
                            route_snapshot.bus_id,
                            BusLifecycleState::PendingDisconnect,
                            trigger,
                            DisconnectReason::IdleSilenceTimeout,
                            "待断连路由执行断连".to_string(),
                        );
                        actions.push(rec);
                        routes_disconnected += 1;
                    }
                    BusLifecycleState::Disconnected | BusLifecycleState::Reclaimed => {}
                }
            }
        }

        if self.policy.auto_disconnect_on_cycle {
            let cycle_edges = self.detect_cycle_routes();
            for edge_id in cycle_edges {
                if let Some(route) = self.routes.get(&edge_id).cloned() {
                    if route.state.is_live() {
                        let rec = self.apply_route_disconnect(
                            edge_id,
                            route.bus_id,
                            route.state,
                            trigger,
                            DisconnectReason::CycleDetected,
                            "拓扑审计检测到环路，自动断开路由".to_string(),
                        );
                        actions.push(rec);
                        routes_disconnected += 1;
                        cycles_broken += 1;
                        self.cycles_broken_total += 1;
                    }
                }
            }
        }

        let (buses_disconnected, buses_reclaimed, mut bus_actions) = self.sweep_buses(trigger);
        actions.append(&mut bus_actions);

        Ok(GcSweepReport {
            block_index: self.current_block,
            trigger,
            routes_moved_to_grace,
            routes_restored_active,
            routes_disconnected,
            buses_disconnected,
            buses_reclaimed,
            cycles_broken,
            actions,
        })
    }

    pub fn reclaim_bus_now(
        &mut self,
        bus_id: SidechainBusId,
    ) -> Result<GcActionRecord, SidechainGcError> {
        let slot = self
            .buses
            .get(&bus_id)
            .ok_or(SidechainGcError::BusNotFound(bus_id))?;
        if slot.state == BusLifecycleState::Reclaimed {
            return Err(SidechainGcError::BusAlreadyReclaimed(bus_id));
        }
        let has_live_or_pinned = slot
            .bound_routes
            .iter()
            .any(|rid| match self.routes.get(rid) {
                Some(r) => r.state.is_live() || r.pinned,
                None => false,
            });
        if has_live_or_pinned {
            return Err(SidechainGcError::BusNotReclaimable(bus_id));
        }
        let from_state = slot.state;
        let bound: Vec<RouteEdgeId> = slot.bound_routes.iter().copied().collect();
        if let Some(mut_slot) = self.buses.get_mut(&bus_id) {
            mut_slot.state = BusLifecycleState::Reclaimed;
            mut_slot.reclaimed_at_block = Some(self.current_block);
            mut_slot.bound_routes.clear();
            mut_slot.revision += 1;
        }
        for rid in bound {
            if let Some(r) = self.routes.get_mut(&rid) {
                r.state = BusLifecycleState::Reclaimed;
                r.reclaimed_at_block = Some(self.current_block);
                r.revision += 1;
            }
        }
        self.reclaimed_buses_total += 1;
        Ok(self.record_action(
            GcTriggerKind::ManualForceReclaim,
            bus_id,
            None,
            from_state,
            BusLifecycleState::Reclaimed,
            Some(DisconnectReason::OrphanedBus),
            "手动强制回收侧链总线槽位".to_string(),
        ))
    }

    pub fn bus(&self, bus_id: SidechainBusId) -> Option<&SidechainBusSlot> {
        self.buses.get(&bus_id)
    }

    pub fn route(&self, edge_id: RouteEdgeId) -> Option<&SidechainRoute> {
        self.routes.get(&edge_id)
    }

    pub fn history(&self) -> &[GcActionRecord] {
        &self.history
    }

    pub fn detect_cycle_routes(&self) -> Vec<RouteEdgeId> {
        let mut adj: BTreeMap<TrackId, Vec<(TrackId, RouteEdgeId)>> = BTreeMap::new();
        for route in self.routes.values() {
            if route.state.is_live() {
                adj.entry(route.source_track)
                    .or_default()
                    .push((route.dest_track, route.edge_id));
            }
        }
        let mut color: BTreeMap<TrackId, u8> = BTreeMap::new();
        let mut cycle_edges = BTreeSet::new();
        let nodes: Vec<TrackId> = adj.keys().copied().collect();
        for node in nodes {
            if match color.get(&node).copied() {
                Some(c) => c,
                None => 0,
            } == 0
            {
                dfs_cycles(node, &adj, &mut color, &mut cycle_edges);
            }
        }
        cycle_edges.into_iter().collect()
    }

    pub fn audit_integrity(&self) -> GraphIntegrityReport {
        let mut dangling_routes = Vec::new();
        let mut layout_mismatches = Vec::new();

        for route in self.routes.values() {
            if !route.state.is_live() {
                continue;
            }
            let src_alive = match self.tracks.get(&route.source_track) {
                Some(t) => t.alive,
                None => false,
            };
            let sp_alive = match route.source_plugin {
                Some(sp_id) => match self.plugins.get(&sp_id) {
                    Some(p) => p.alive,
                    None => false,
                },
                None => true,
            };
            let dest_plugin = self.plugins.get(&route.dest_plugin);
            let dest_alive = match dest_plugin {
                Some(p) => p.alive,
                None => false,
            };
            if !src_alive || !sp_alive || !dest_alive {
                dangling_routes.push(route.edge_id);
            }
            if let Some(dp) = dest_plugin {
                if !route.layout.is_compatible_with(
                    dp.supported_layout,
                    self.policy.strict_channel_compatibility,
                ) {
                    layout_mismatches.push(route.edge_id);
                }
            }
        }

        let mut orphaned_buses = Vec::new();
        for bus in self.buses.values() {
            if bus.state.is_live() {
                let has_live = bus
                    .bound_routes
                    .iter()
                    .any(|rid| match self.routes.get(rid) {
                        Some(r) => r.state.is_live(),
                        None => false,
                    });
                if !has_live {
                    orphaned_buses.push(bus.bus_id);
                }
            }
        }

        let cycle_edges = self.detect_cycle_routes();
        let is_clean = dangling_routes.is_empty()
            && orphaned_buses.is_empty()
            && cycle_edges.is_empty()
            && layout_mismatches.is_empty();

        GraphIntegrityReport {
            is_clean,
            dangling_routes,
            orphaned_buses,
            cycle_edges,
            layout_mismatches,
            fingerprint: self.compute_fingerprint(),
        }
    }

    pub fn stats(&self) -> SidechainGcStats {
        let mut active_buses = 0usize;
        let mut idle_grace_buses = 0usize;
        let mut pending_disconnect_buses = 0usize;
        let mut disconnected_buses = 0usize;
        for bus in self.buses.values() {
            match bus.state {
                BusLifecycleState::Active => active_buses += 1,
                BusLifecycleState::IdleGrace => idle_grace_buses += 1,
                BusLifecycleState::PendingDisconnect => pending_disconnect_buses += 1,
                BusLifecycleState::Disconnected => disconnected_buses += 1,
                BusLifecycleState::Reclaimed => {}
            }
        }
        let mut active_routes = 0usize;
        let mut disconnected_routes = 0usize;
        for route in self.routes.values() {
            if route.state.is_live() {
                active_routes += 1;
            } else if route.state == BusLifecycleState::Disconnected {
                disconnected_routes += 1;
            }
        }
        SidechainGcStats {
            total_buses_created: self.total_buses_created,
            total_routes_created: self.total_routes_created,
            active_buses,
            idle_grace_buses,
            pending_disconnect_buses,
            disconnected_buses,
            reclaimed_buses: self.reclaimed_buses_total,
            active_routes,
            disconnected_routes,
            cycles_broken: self.cycles_broken_total,
            history_entries: self.history.len(),
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        fnv_mix_u64(&mut hash, self.current_block);
        fnv_mix_u64(&mut hash, self.reclaimed_buses_total);
        fnv_mix_u64(&mut hash, self.cycles_broken_total);
        for (bid, bus) in &self.buses {
            fnv_mix_u64(&mut hash, bid.0);
            fnv_mix_u64(&mut hash, state_code(bus.state));
            fnv_mix_u64(&mut hash, bus.revision);
        }
        for (rid, route) in &self.routes {
            fnv_mix_u64(&mut hash, rid.0);
            fnv_mix_u64(&mut hash, route.bus_id.0);
            fnv_mix_u64(&mut hash, state_code(route.state));
            fnv_mix_u64(&mut hash, route.revision);
        }
        hash
    }

    fn evaluate_immediate_disconnect(
        &self,
        route: &SidechainRoute,
    ) -> Option<(DisconnectReason, String)> {
        if self.policy.auto_disconnect_on_source_remove {
            let src_alive = match self.tracks.get(&route.source_track) {
                Some(t) => t.alive,
                None => false,
            };
            if !src_alive {
                return Some((
                    DisconnectReason::SourceRemoved,
                    format!("源轨道 {} 已移除", route.source_track.0),
                ));
            }
            if let Some(sp_id) = route.source_plugin {
                let sp_alive = match self.plugins.get(&sp_id) {
                    Some(p) => p.alive,
                    None => false,
                };
                if !sp_alive {
                    return Some((
                        DisconnectReason::SourceRemoved,
                        format!("源插件 {} 已移除", sp_id.0),
                    ));
                }
            }
        }

        if let Some(dest) = self.plugins.get(&route.dest_plugin) {
            if self.policy.auto_disconnect_on_dest_remove && !dest.alive {
                return Some((
                    DisconnectReason::DestinationRemoved,
                    format!("目标插件 {} 已移除", route.dest_plugin.0),
                ));
            }
            if self.policy.auto_disconnect_on_sidechain_disable && !dest.sidechain_enabled {
                return Some((
                    DisconnectReason::PluginSidechainDisabled,
                    format!("目标插件 {} 已禁用侧链", route.dest_plugin.0),
                ));
            }
            if !route.layout.is_compatible_with(
                dest.supported_layout,
                self.policy.strict_channel_compatibility,
            ) {
                return Some((
                    DisconnectReason::ChannelLayoutMismatch,
                    format!(
                        "目标插件 {} 声道布局变更为{}，与总线不兼容",
                        route.dest_plugin.0,
                        dest.supported_layout.label()
                    ),
                ));
            }
            if self.policy.auto_disconnect_on_dest_bypass && dest.bypassed {
                if let Some(since) = dest.bypass_since_block {
                    if self.current_block.saturating_sub(since)
                        >= self.policy.bypass_disconnect_delay_blocks
                    {
                        return Some((
                            DisconnectReason::DestinationBypassedTimeout,
                            format!("目标插件 {} 旁路持续超时", route.dest_plugin.0),
                        ));
                    }
                }
            }
        } else if self.policy.auto_disconnect_on_dest_remove {
            return Some((
                DisconnectReason::DestinationRemoved,
                format!("目标插件 {} 不存在", route.dest_plugin.0),
            ));
        }

        None
    }

    fn route_has_recent_signal(&self, route: &SidechainRoute) -> bool {
        if let Some(track) = self.tracks.get(&route.source_track) {
            if track.alive && !track.muted && track.peak_level_mb > self.policy.silence_threshold_mb
            {
                return true;
            }
        }
        false
    }

    fn sweep_buses(&mut self, trigger: GcTriggerKind) -> (usize, usize, Vec<GcActionRecord>) {
        let mut disconnected_count = 0usize;
        let mut reclaimed_count = 0usize;
        let mut actions = Vec::new();
        let bus_ids: Vec<SidechainBusId> = self.buses.keys().copied().collect();

        for bus_id in bus_ids {
            let Some(slot) = self.buses.get(&bus_id).cloned() else {
                continue;
            };
            if slot.state == BusLifecycleState::Reclaimed {
                continue;
            }

            let mut live_routes = 0usize;
            let mut has_active_route = false;
            let mut has_pinned_route = false;
            for rid in &slot.bound_routes {
                if let Some(r) = self.routes.get(rid) {
                    if r.state.is_live() {
                        live_routes += 1;
                        if r.state == BusLifecycleState::Active {
                            has_active_route = true;
                        }
                    }
                    if r.pinned {
                        has_pinned_route = true;
                    }
                }
            }

            if live_routes == 0 && slot.state.is_live() {
                if let Some(mut_slot) = self.buses.get_mut(&bus_id) {
                    mut_slot.state = BusLifecycleState::Disconnected;
                    mut_slot.disconnected_at_block = Some(self.current_block);
                    mut_slot.revision += 1;
                }
                actions.push(self.record_action(
                    trigger,
                    bus_id,
                    None,
                    slot.state,
                    BusLifecycleState::Disconnected,
                    Some(DisconnectReason::OrphanedBus),
                    "总线无活跃路由引用，转入已断连状态".to_string(),
                ));
                disconnected_count += 1;
                continue;
            }

            if live_routes > 0 {
                let target_state = if has_active_route {
                    BusLifecycleState::Active
                } else {
                    BusLifecycleState::IdleGrace
                };
                if slot.state != target_state {
                    if let Some(mut_slot) = self.buses.get_mut(&bus_id) {
                        mut_slot.state = target_state;
                        mut_slot.revision += 1;
                    }
                }
                continue;
            }

            if slot.state == BusLifecycleState::Disconnected && !has_pinned_route {
                let disconnected_at = match slot.disconnected_at_block {
                    Some(b) => b,
                    None => self.current_block,
                };
                if self.current_block.saturating_sub(disconnected_at)
                    >= self.policy.orphan_reclaim_delay_blocks
                {
                    let bound: Vec<RouteEdgeId> = slot.bound_routes.iter().copied().collect();
                    if let Some(mut_slot) = self.buses.get_mut(&bus_id) {
                        mut_slot.state = BusLifecycleState::Reclaimed;
                        mut_slot.reclaimed_at_block = Some(self.current_block);
                        mut_slot.bound_routes.clear();
                        mut_slot.revision += 1;
                    }
                    for rid in bound {
                        if let Some(r) = self.routes.get_mut(&rid) {
                            if r.state == BusLifecycleState::Disconnected {
                                r.state = BusLifecycleState::Reclaimed;
                                r.reclaimed_at_block = Some(self.current_block);
                                r.revision += 1;
                            }
                        }
                    }
                    self.reclaimed_buses_total += 1;
                    reclaimed_count += 1;
                    actions.push(self.record_action(
                        trigger,
                        bus_id,
                        None,
                        BusLifecycleState::Disconnected,
                        BusLifecycleState::Reclaimed,
                        Some(DisconnectReason::OrphanedBus),
                        "断连保留期届满，已回收侧链总线槽位".to_string(),
                    ));
                }
            }
        }

        (disconnected_count, reclaimed_count, actions)
    }

    fn apply_route_disconnect(
        &mut self,
        edge_id: RouteEdgeId,
        bus_id: SidechainBusId,
        from_state: BusLifecycleState,
        trigger: GcTriggerKind,
        reason: DisconnectReason,
        detail: String,
    ) -> GcActionRecord {
        if let Some(route) = self.routes.get_mut(&edge_id) {
            route.state = BusLifecycleState::Disconnected;
            route.disconnected_at_block = Some(self.current_block);
            route.disconnect_reason = Some(reason);
            route.revision += 1;
        }
        if let Some(bus) = self.buses.get_mut(&bus_id) {
            bus.revision += 1;
        }
        self.record_action(
            trigger,
            bus_id,
            Some(edge_id),
            from_state,
            BusLifecycleState::Disconnected,
            Some(reason),
            detail,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn record_action(
        &mut self,
        trigger: GcTriggerKind,
        bus_id: SidechainBusId,
        edge_id: Option<RouteEdgeId>,
        from_state: BusLifecycleState,
        to_state: BusLifecycleState,
        reason: Option<DisconnectReason>,
        detail: String,
    ) -> GcActionRecord {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        let record = GcActionRecord {
            sequence,
            block_index: self.current_block,
            trigger,
            bus_id,
            edge_id,
            from_state,
            to_state,
            reason,
            detail,
        };
        self.history.push(record.clone());
        self.trim_history();
        record
    }

    fn trim_history(&mut self) {
        if self.history.len() > self.policy.max_history_entries {
            let overflow = self.history.len() - self.policy.max_history_entries;
            self.history.drain(0..overflow);
        }
    }

    fn would_create_cycle(&self, source_track: TrackId, dest_track: TrackId) -> bool {
        let mut adj: BTreeMap<TrackId, Vec<TrackId>> = BTreeMap::new();
        for route in self.routes.values() {
            if route.state.is_live() {
                adj.entry(route.source_track)
                    .or_default()
                    .push(route.dest_track);
            }
        }
        let mut stack = vec![dest_track];
        let mut visited = BTreeSet::new();
        while let Some(curr) = stack.pop() {
            if curr == source_track {
                return true;
            }
            if visited.insert(curr) {
                if let Some(neighbors) = adj.get(&curr) {
                    for next in neighbors {
                        if !visited.contains(next) {
                            stack.push(*next);
                        }
                    }
                }
            }
        }
        false
    }
}

fn dfs_cycles(
    node: TrackId,
    adj: &BTreeMap<TrackId, Vec<(TrackId, RouteEdgeId)>>,
    color: &mut BTreeMap<TrackId, u8>,
    cycle_edges: &mut BTreeSet<RouteEdgeId>,
) {
    color.insert(node, 1);
    if let Some(neighbors) = adj.get(&node) {
        for &(next, edge_id) in neighbors {
            let state = match color.get(&next).copied() {
                Some(c) => c,
                None => 0,
            };
            if state == 1 {
                cycle_edges.insert(edge_id);
            } else if state == 0 {
                dfs_cycles(next, adj, color, cycle_edges);
            }
        }
    }
    color.insert(node, 2);
}

fn state_code(state: BusLifecycleState) -> u64 {
    match state {
        BusLifecycleState::Active => 1,
        BusLifecycleState::IdleGrace => 2,
        BusLifecycleState::PendingDisconnect => 3,
        BusLifecycleState::Disconnected => 4,
        BusLifecycleState::Reclaimed => 5,
    }
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[cfg(test)]
mod tests;
