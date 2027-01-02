use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MAX_DIM_DB: f64 = 0.0;
const MIN_DIM_DB: f64 = -96.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxReturn,
    MasterBus,
    ControlRoomMonitor,
}

impl ChannelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::GroupBus => "编组总线",
            Self::AuxReturn => "效果返回总线",
            Self::MasterBus => "母带总线",
            Self::ControlRoomMonitor => "控制室监听总线",
        }
    }

    pub fn is_summing_bus(self) -> bool {
        matches!(self, Self::GroupBus | Self::AuxReturn | Self::MasterBus)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloListenMode {
    SoloInPlace,
    AfterFaderListen,
    PreFaderListen,
}

impl SoloListenMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoloInPlace => "就地独奏（SIP）",
            Self::AfterFaderListen => "推子后监听（AFL）",
            Self::PreFaderListen => "推子前监听（PFL）",
        }
    }

    pub fn is_non_destructive_to_main_mix(self) -> bool {
        matches!(self, Self::AfterFaderListen | Self::PreFaderListen)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloSelectionPolicy {
    Exclusive,
    Additive,
}

impl SoloSelectionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exclusive => "互斥独奏（Exclusive）",
            Self::Additive => "叠加独奏（Additive）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PreMutePreFader,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前发送（Pre-Fader）",
            Self::PostFader => "推子后发送（Post-Fader）",
            Self::PreMutePreFader => "静音前推子前发送（Pre-Mute/Pre-Fader）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreFaderSendSipPolicy {
    MuteOnSipCut,
    KeepActiveForSoloSafeAux,
    AlwaysPreserveOnSip,
}

impl PreFaderSendSipPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MuteOnSipCut => "源轨被 SIP 静音时同步切断推子前发送",
            Self::KeepActiveForSoloSafeAux => "仅对受 Solo-Safe 保护的目标保留推子前发送",
            Self::AlwaysPreserveOnSip => "推子前发送始终不受 SIP 切断影响",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloSafeOrigin {
    ExplicitUser,
    AutoMasterProtection,
    AutoUpstreamAncestor,
    AutoDownstreamReturn,
    AutoSoloSafeDependency,
}

impl SoloSafeOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExplicitUser => "用户显式防误静音",
            Self::AutoMasterProtection => "母带总线默认保护",
            Self::AutoUpstreamAncestor => "独奏通道主链路祖先总线自动保护",
            Self::AutoDownstreamReturn => "独奏通道激活发送的目标效果返回自动保护",
            Self::AutoSoloSafeDependency => "防误静音通道的下游主输出链路级联保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMuteReason {
    Active,
    ExplicitUserMute,
    SipMutedByOtherSolo,
    DownstreamBusBlocked,
}

impl ChannelMuteReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "正常出声",
            Self::ExplicitUserMute => "用户手动静音",
            Self::SipMutedByOtherSolo => "因其他通道就地独奏（SIP）被自动静音",
            Self::DownstreamBusBlocked => "下游目标主输出总线静音导致链路阻断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorFeedSource {
    MainMasterMix,
    AflSoloBus,
    PflSoloBus,
    SoloInFrontBlendAfl,
    SoloInFrontBlendPfl,
}

impl MonitorFeedSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainMasterMix => "主母带混音监听",
            Self::AflSoloBus => "推子后独奏监听总线（AFL）",
            Self::PflSoloBus => "推子前独奏监听总线（PFL）",
            Self::SoloInFrontBlendAfl => "前景独奏混合监听（AFL + 主混音衰减）",
            Self::SoloInFrontBlendPfl => "前景独奏混合监听（PFL + 主混音衰减）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloBusTapKind {
    PostFaderStereo,
    PreFaderMonoSum,
    PreFaderStereo,
}

impl SoloBusTapKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PostFaderStereo => "推子后立体声拾取（AFL）",
            Self::PreFaderMonoSum => "推子前单声道合束拾取（PFL）",
            Self::PreFaderStereo => "推子前立体声拾取（PFL）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendMuteVerdict {
    Active,
    MutedDisabled,
    MutedBySourceUserMute,
    MutedBySourceSipCut,
    MutedByDestinationCut,
    PreservedPreMute,
    PreservedPreFaderPolicy,
}

impl SendMuteVerdict {
    pub fn is_audible(self) -> bool {
        matches!(
            self,
            Self::Active | Self::PreservedPreMute | Self::PreservedPreFaderPolicy
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "发送正常激活",
            Self::MutedDisabled => "发送开关处于关闭状态",
            Self::MutedBySourceUserMute => "源通道手动静音导致发送静音",
            Self::MutedBySourceSipCut => "源通道被 SIP 切断导致发送静音",
            Self::MutedByDestinationCut => "目标总线静音或被 SIP 切断导致发送无效",
            Self::PreservedPreMute => "静音前推子前发送不受源轨手动静音影响，保持激活",
            Self::PreservedPreFaderPolicy => "按推子前 SIP 保护策略保持发送激活",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelNode {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub main_output: Option<ChannelId>,
    pub fader_db: f64,
    pub pan: f64,
    pub user_muted: bool,
    pub user_soloed: bool,
    pub explicit_solo_safe: bool,
}

impl ChannelNode {
    pub fn new(
        id: ChannelId,
        name: impl Into<String>,
        kind: ChannelKind,
        main_output: Option<ChannelId>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            main_output,
            fader_db: 0.0,
            pan: 0.0,
            user_muted: false,
            user_soloed: false,
            explicit_solo_safe: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRoute {
    pub id: SendId,
    pub source: ChannelId,
    pub destination: ChannelId,
    pub tap_point: SendTapPoint,
    pub level_db: f64,
    pub enabled: bool,
    pub follow_source_mute: bool,
}

impl SendRoute {
    pub fn new(
        id: SendId,
        source: ChannelId,
        destination: ChannelId,
        tap_point: SendTapPoint,
    ) -> Self {
        Self {
            id,
            source,
            destination,
            tap_point,
            level_db: -6.0,
            enabled: true,
            follow_source_mute: !matches!(tap_point, SendTapPoint::PreMutePreFader),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoloConsoleConfig {
    pub listen_mode: SoloListenMode,
    pub selection_policy: SoloSelectionPolicy,
    pub pre_fader_send_sip_policy: PreFaderSendSipPolicy,
    pub auto_solo_safe_master: bool,
    pub auto_solo_safe_ancestors: bool,
    pub auto_solo_safe_aux_from_soloed_sends: bool,
    pub propagate_solo_safe_to_main_ancestors: bool,
    pub pfl_mono_sum: bool,
    pub afl_pfl_dim_main_db: f64,
    pub solo_in_front_blend: bool,
    pub allow_master_solo: bool,
    pub allow_control_room_solo: bool,
}

impl Default for SoloConsoleConfig {
    fn default() -> Self {
        Self {
            listen_mode: SoloListenMode::SoloInPlace,
            selection_policy: SoloSelectionPolicy::Additive,
            pre_fader_send_sip_policy: PreFaderSendSipPolicy::KeepActiveForSoloSafeAux,
            auto_solo_safe_master: true,
            auto_solo_safe_ancestors: true,
            auto_solo_safe_aux_from_soloed_sends: true,
            propagate_solo_safe_to_main_ancestors: true,
            pfl_mono_sum: true,
            afl_pfl_dim_main_db: -18.0,
            solo_in_front_blend: false,
            allow_master_solo: false,
            allow_control_room_solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoloTopologyError {
    EmptyTopology,
    DuplicateChannelId(ChannelId),
    DuplicateSendId(SendId),
    MissingMasterBus,
    MultipleMasterBuses(Vec<ChannelId>),
    UnknownChannel {
        channel: ChannelId,
        context: String,
    },
    SelfRoutingNotAllowed(ChannelId),
    RoutingCycleDetected {
        cycle_path: Vec<ChannelId>,
    },
    InvalidMasterOutput {
        master: ChannelId,
        output: ChannelId,
    },
    InvalidControlRoomRouting {
        channel: ChannelId,
        detail: String,
    },
    InvalidSendTarget {
        send_id: SendId,
        destination: ChannelId,
        detail: String,
    },
    InvalidParameter {
        target: String,
        detail: String,
    },
    SoloOperationDisallowed {
        channel: ChannelId,
        detail: String,
    },
}

impl fmt::Display for SoloTopologyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "调音台拓扑为空，至少需要定义一个母带总线"),
            Self::DuplicateChannelId(id) => write!(f, "通道编号 {} 重复定义", id.0),
            Self::DuplicateSendId(id) => write!(f, "发送路由编号 {} 重复定义", id.0),
            Self::MissingMasterBus => write!(f, "拓扑中缺少母带总线（MasterBus）"),
            Self::MultipleMasterBuses(ids) => {
                let joined = format_channel_ids(ids);
                write!(
                    f,
                    "拓扑中存在多个母带总线，仅允许存在一个主母带：{}",
                    joined
                )
            }
            Self::UnknownChannel { channel, context } => {
                write!(f, "{} 引用了不存在的通道编号 {}", context, channel.0)
            }
            Self::SelfRoutingNotAllowed(id) => {
                write!(
                    f,
                    "通道 {} 禁止路由或发送至自身，避免形成零延迟反馈环",
                    id.0
                )
            }
            Self::RoutingCycleDetected { cycle_path } => {
                let joined = format_channel_ids(cycle_path);
                write!(f, "检测到非法总线或发送路由闭环：{}", joined)
            }
            Self::InvalidMasterOutput { master, output } => {
                write!(
                    f,
                    "母带总线 {} 必须为终端汇流节点，禁止再主输出至通道 {}",
                    master.0, output.0
                )
            }
            Self::InvalidControlRoomRouting { channel, detail } => {
                write!(f, "控制室监听通道 {} 路由配置非法：{}", channel.0, detail)
            }
            Self::InvalidSendTarget {
                send_id,
                destination,
                detail,
            } => {
                write!(
                    f,
                    "发送路由 {} 指向目标通道 {} 非法：{}",
                    send_id.0, destination.0, detail
                )
            }
            Self::InvalidParameter { target, detail } => {
                write!(f, "参数 {} 越界或非有限数值：{}", target, detail)
            }
            Self::SoloOperationDisallowed { channel, detail } => {
                write!(f, "通道 {} 不允许执行独奏操作：{}", channel.0, detail)
            }
        }
    }
}

impl Error for SoloTopologyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloToggleEvent {
    pub channel: ChannelId,
    pub activate: bool,
    pub override_policy: Option<SoloSelectionPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloStateTransition {
    pub previous_soloed: BTreeSet<ChannelId>,
    pub current_soloed: BTreeSet<ChannelId>,
    pub newly_soloed: BTreeSet<ChannelId>,
    pub cleared_solos: BTreeSet<ChannelId>,
    pub effective_policy: SoloSelectionPolicy,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloModeSwitchReport {
    pub previous_mode: SoloListenMode,
    pub current_mode: SoloListenMode,
    pub active_solo_count: usize,
    pub main_mix_muting_changed: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloSafePropagationEdge {
    pub from: Option<ChannelId>,
    pub to: ChannelId,
    pub origin: SoloSafeOrigin,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloSafeResolution {
    pub protected_channels: BTreeMap<ChannelId, BTreeSet<SoloSafeOrigin>>,
    pub propagation_edges: Vec<SoloSafePropagationEdge>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelResolvedState {
    pub channel_id: ChannelId,
    pub kind: ChannelKind,
    pub is_soloed: bool,
    pub is_solo_safe: bool,
    pub solo_safe_origins: BTreeSet<SoloSafeOrigin>,
    pub is_solo_contributor: bool,
    pub main_mix_audible: bool,
    pub main_mix_mute_reason: ChannelMuteReason,
    pub solo_bus_tap: Option<SoloBusTapKind>,
    pub effective_main_gain_db: Option<f64>,
    pub effective_solo_bus_gain_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBusState {
    pub feed_source: MonitorFeedSource,
    pub main_mix_dim_db: f64,
    pub solo_bus_active_channels: BTreeSet<ChannelId>,
    pub main_mix_affected_by_solo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendAuditEntry {
    pub send_id: SendId,
    pub source: ChannelId,
    pub destination: ChannelId,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub follow_source_mute: bool,
    pub source_user_muted: bool,
    pub source_sip_muted: bool,
    pub destination_solo_safe: bool,
    pub destination_audible: bool,
    pub send_passes_signal: bool,
    pub verdict: SendMuteVerdict,
    pub explanation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendTruthTableRow {
    pub listen_mode: SoloListenMode,
    pub tap_point: SendTapPoint,
    pub pre_fader_policy: PreFaderSendSipPolicy,
    pub enabled: bool,
    pub follow_source_mute: bool,
    pub source_user_muted: bool,
    pub source_sip_muted: bool,
    pub destination_solo_safe: bool,
    pub destination_audible: bool,
    pub send_passes_signal: bool,
    pub verdict: SendMuteVerdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthTableAuditSummary {
    pub total_rows: usize,
    pub audible_rows: usize,
    pub muted_rows: usize,
    pub invariants_passed: bool,
    pub violations_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloDiagnosticItem {
    pub severity: DiagnosticSeverity,
    pub channel: Option<ChannelId>,
    pub send: Option<SendId>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSoloResolution {
    pub listen_mode: SoloListenMode,
    pub selection_policy: SoloSelectionPolicy,
    pub master_bus_id: ChannelId,
    pub active_solos: BTreeSet<ChannelId>,
    pub solo_contributors: BTreeSet<ChannelId>,
    pub solo_safe: SoloSafeResolution,
    pub channels: BTreeMap<ChannelId, ChannelResolvedState>,
    pub sends: BTreeMap<SendId, SendAuditEntry>,
    pub monitor_bus: MonitorBusState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoloAuditReport {
    pub resolution: MixerSoloResolution,
    pub diagnostics: Vec<SoloDiagnosticItem>,
    pub truth_table_summary: TruthTableAuditSummary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSoloGraph {
    channels: BTreeMap<ChannelId, ChannelNode>,
    sends: BTreeMap<SendId, SendRoute>,
    config: SoloConsoleConfig,
}

impl MixerSoloGraph {
    pub fn new(config: SoloConsoleConfig) -> Self {
        Self {
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            config,
        }
    }

    pub fn config(&self) -> &SoloConsoleConfig {
        &self.config
    }

    pub fn channels(&self) -> &BTreeMap<ChannelId, ChannelNode> {
        &self.channels
    }

    pub fn sends(&self) -> &BTreeMap<SendId, SendRoute> {
        &self.sends
    }

    pub fn add_channel(&mut self, node: ChannelNode) -> Result<(), SoloTopologyError> {
        if self.channels.contains_key(&node.id) {
            return Err(SoloTopologyError::DuplicateChannelId(node.id));
        }
        validate_channel_params(&node)?;
        self.channels.insert(node.id, node);
        Ok(())
    }

    pub fn add_send(&mut self, route: SendRoute) -> Result<(), SoloTopologyError> {
        if self.sends.contains_key(&route.id) {
            return Err(SoloTopologyError::DuplicateSendId(route.id));
        }
        validate_send_params(&route)?;
        self.sends.insert(route.id, route);
        Ok(())
    }

    pub fn set_user_mute(
        &mut self,
        channel: ChannelId,
        muted: bool,
    ) -> Result<(), SoloTopologyError> {
        match self.channels.get_mut(&channel) {
            Some(node) => {
                node.user_muted = muted;
                Ok(())
            }
            None => Err(SoloTopologyError::UnknownChannel {
                channel,
                context: String::from("设置手动静音"),
            }),
        }
    }

    pub fn set_explicit_solo_safe(
        &mut self,
        channel: ChannelId,
        solo_safe: bool,
    ) -> Result<(), SoloTopologyError> {
        match self.channels.get_mut(&channel) {
            Some(node) => {
                node.explicit_solo_safe = solo_safe;
                Ok(())
            }
            None => Err(SoloTopologyError::UnknownChannel {
                channel,
                context: String::from("设置防误静音保护"),
            }),
        }
    }

    pub fn set_pre_fader_send_sip_policy(&mut self, policy: PreFaderSendSipPolicy) {
        self.config.pre_fader_send_sip_policy = policy;
    }

    pub fn active_solos(&self) -> BTreeSet<ChannelId> {
        self.channels
            .values()
            .filter(|ch| ch.user_soloed)
            .map(|ch| ch.id)
            .collect()
    }

    pub fn apply_solo_toggle(
        &mut self,
        event: SoloToggleEvent,
    ) -> Result<SoloStateTransition, SoloTopologyError> {
        let target_kind = match self.channels.get(&event.channel) {
            Some(ch) => ch.kind,
            None => {
                return Err(SoloTopologyError::UnknownChannel {
                    channel: event.channel,
                    context: String::from("切换独奏状态"),
                });
            }
        };

        if event.activate {
            if target_kind == ChannelKind::MasterBus && !self.config.allow_master_solo {
                return Err(SoloTopologyError::SoloOperationDisallowed {
                    channel: event.channel,
                    detail: String::from("当前控制台策略禁止直接独奏母带总线"),
                });
            }
            if target_kind == ChannelKind::ControlRoomMonitor
                && !self.config.allow_control_room_solo
            {
                return Err(SoloTopologyError::SoloOperationDisallowed {
                    channel: event.channel,
                    detail: String::from("当前控制台策略禁止直接独奏控制室监听总线"),
                });
            }
        }

        let effective_policy = match event.override_policy {
            Some(policy) => policy,
            None => self.config.selection_policy,
        };
        let previous_soloed = self.active_solos();

        if event.activate {
            match effective_policy {
                SoloSelectionPolicy::Exclusive => {
                    for ch in self.channels.values_mut() {
                        ch.user_soloed = ch.id == event.channel;
                    }
                }
                SoloSelectionPolicy::Additive => {
                    if let Some(ch) = self.channels.get_mut(&event.channel) {
                        ch.user_soloed = true;
                    }
                }
            }
        } else if let Some(ch) = self.channels.get_mut(&event.channel) {
            ch.user_soloed = false;
        }

        let current_soloed = self.active_solos();
        let newly_soloed: BTreeSet<ChannelId> = current_soloed
            .difference(&previous_soloed)
            .copied()
            .collect();
        let cleared_solos: BTreeSet<ChannelId> = previous_soloed
            .difference(&current_soloed)
            .copied()
            .collect();

        let summary_zh = if event.activate {
            format!(
                "按{}激活通道 {} 独奏：新增 {} 个，清除 {} 个，当前共 {} 个通道处于独奏状态",
                effective_policy.label_zh(),
                event.channel.0,
                newly_soloed.len(),
                cleared_solos.len(),
                current_soloed.len()
            )
        } else {
            format!(
                "取消通道 {} 独奏：清除 {} 个，当前剩余 {} 个通道处于独奏状态",
                event.channel.0,
                cleared_solos.len(),
                current_soloed.len()
            )
        };

        Ok(SoloStateTransition {
            previous_soloed,
            current_soloed,
            newly_soloed,
            cleared_solos,
            effective_policy,
            summary_zh,
        })
    }

    pub fn switch_selection_policy(
        &mut self,
        new_policy: SoloSelectionPolicy,
        keep_anchor: Option<ChannelId>,
    ) -> Result<SoloStateTransition, SoloTopologyError> {
        let previous_soloed = self.active_solos();

        if let Some(anchor) = keep_anchor
            && !self.channels.contains_key(&anchor)
        {
            return Err(SoloTopologyError::UnknownChannel {
                channel: anchor,
                context: String::from("切换独奏选择策略锚点"),
            });
        }

        self.config.selection_policy = new_policy;

        if new_policy == SoloSelectionPolicy::Exclusive && previous_soloed.len() > 1 {
            let retained = match keep_anchor {
                Some(anchor) if previous_soloed.contains(&anchor) => Some(anchor),
                _ => previous_soloed.iter().next().copied(),
            };
            for ch in self.channels.values_mut() {
                ch.user_soloed = Some(ch.id) == retained;
            }
        }

        let current_soloed = self.active_solos();
        let newly_soloed: BTreeSet<ChannelId> = current_soloed
            .difference(&previous_soloed)
            .copied()
            .collect();
        let cleared_solos: BTreeSet<ChannelId> = previous_soloed
            .difference(&current_soloed)
            .copied()
            .collect();

        let summary_zh = format!(
            "独奏选择模式切换为{}：保留 {} 个独奏通道，自动清除 {} 个多余独奏通道",
            new_policy.label_zh(),
            current_soloed.len(),
            cleared_solos.len()
        );

        Ok(SoloStateTransition {
            previous_soloed,
            current_soloed,
            newly_soloed,
            cleared_solos,
            effective_policy: new_policy,
            summary_zh,
        })
    }

    pub fn switch_listen_mode(&mut self, new_mode: SoloListenMode) -> SoloModeSwitchReport {
        let previous_mode = self.config.listen_mode;
        self.config.listen_mode = new_mode;
        let active_solo_count = self.active_solos().len();
        let main_mix_muting_changed = active_solo_count > 0
            && (previous_mode == SoloListenMode::SoloInPlace)
                != (new_mode == SoloListenMode::SoloInPlace);

        let summary_zh = if main_mix_muting_changed {
            if new_mode == SoloListenMode::SoloInPlace {
                format!(
                    "监听模式由{}切换为{}，当前存在 {} 个独奏通道，已立即对非独奏通道施加主混音就地静音",
                    previous_mode.label_zh(),
                    new_mode.label_zh(),
                    active_solo_count
                )
            } else {
                format!(
                    "监听模式由{}切换为{}，当前存在 {} 个独奏通道，已解除主混音就地静音并切至独立监听总线",
                    previous_mode.label_zh(),
                    new_mode.label_zh(),
                    active_solo_count
                )
            }
        } else {
            format!(
                "监听模式由{}切换为{}，主混音静音状态未发生破坏性变更",
                previous_mode.label_zh(),
                new_mode.label_zh()
            )
        };

        SoloModeSwitchReport {
            previous_mode,
            current_mode: new_mode,
            active_solo_count,
            main_mix_muting_changed,
            summary_zh,
        }
    }

    pub fn clear_all_solos(&mut self) -> SoloStateTransition {
        let previous_soloed = self.active_solos();
        for ch in self.channels.values_mut() {
            ch.user_soloed = false;
        }
        let current_soloed = BTreeSet::new();
        let cleared_solos = previous_soloed.clone();
        let summary_zh = format!("已一键清除全部 {} 个激活的独奏通道", cleared_solos.len());

        SoloStateTransition {
            previous_soloed,
            current_soloed,
            newly_soloed: BTreeSet::new(),
            cleared_solos,
            effective_policy: self.config.selection_policy,
            summary_zh,
        }
    }

    pub fn validate(&self) -> Result<ChannelId, SoloTopologyError> {
        validate_console_config(&self.config)?;

        if self.channels.is_empty() {
            return Err(SoloTopologyError::EmptyTopology);
        }

        let mut masters = Vec::new();
        for ch in self.channels.values() {
            validate_channel_params(ch)?;
            if ch.kind == ChannelKind::MasterBus {
                masters.push(ch.id);
                if let Some(output) = ch.main_output {
                    return Err(SoloTopologyError::InvalidMasterOutput {
                        master: ch.id,
                        output,
                    });
                }
            }
            if let Some(output) = ch.main_output {
                if output == ch.id {
                    return Err(SoloTopologyError::SelfRoutingNotAllowed(ch.id));
                }
                match self.channels.get(&output) {
                    Some(target) => {
                        if target.kind == ChannelKind::ControlRoomMonitor {
                            return Err(SoloTopologyError::InvalidControlRoomRouting {
                                channel: output,
                                detail: format!(
                                    "通道 {} 禁止将主输出直接连接至控制室监听总线",
                                    ch.id.0
                                ),
                            });
                        }
                        if ch.kind == ChannelKind::ControlRoomMonitor {
                            return Err(SoloTopologyError::InvalidControlRoomRouting {
                                channel: ch.id,
                                detail: String::from("控制室监听总线不能配置主输出至其他混音通道"),
                            });
                        }
                    }
                    None => {
                        return Err(SoloTopologyError::UnknownChannel {
                            channel: output,
                            context: format!("通道 {} 的主输出", ch.id.0),
                        });
                    }
                }
            }
        }

        if masters.is_empty() {
            return Err(SoloTopologyError::MissingMasterBus);
        }
        if masters.len() > 1 {
            return Err(SoloTopologyError::MultipleMasterBuses(masters));
        }

        for send in self.sends.values() {
            validate_send_params(send)?;
            if send.source == send.destination {
                return Err(SoloTopologyError::SelfRoutingNotAllowed(send.source));
            }
            match self.channels.get(&send.source) {
                Some(src) => {
                    if src.kind == ChannelKind::ControlRoomMonitor {
                        return Err(SoloTopologyError::InvalidControlRoomRouting {
                            channel: src.id,
                            detail: format!(
                                "控制室监听总线禁止作为发送路由 {} 的源通道",
                                send.id.0
                            ),
                        });
                    }
                }
                None => {
                    return Err(SoloTopologyError::UnknownChannel {
                        channel: send.source,
                        context: format!("发送路由 {} 的源通道", send.id.0),
                    });
                }
            }
            match self.channels.get(&send.destination) {
                Some(dst) => {
                    if !dst.kind.is_summing_bus() {
                        return Err(SoloTopologyError::InvalidSendTarget {
                            send_id: send.id,
                            destination: dst.id,
                            detail: format!(
                                "目标类型为{}，发送目标仅允许编组、效果返回或母带总线",
                                dst.kind.label_zh()
                            ),
                        });
                    }
                }
                None => {
                    return Err(SoloTopologyError::UnknownChannel {
                        channel: send.destination,
                        context: format!("发送路由 {} 的目标通道", send.id.0),
                    });
                }
            }
        }

        self.detect_routing_cycles()?;

        match masters.first().copied() {
            Some(master_id) => Ok(master_id),
            None => Err(SoloTopologyError::MissingMasterBus),
        }
    }

    fn detect_routing_cycles(&self) -> Result<(), SoloTopologyError> {
        let mut adjacency: BTreeMap<ChannelId, BTreeSet<ChannelId>> = BTreeMap::new();
        for ch in self.channels.values() {
            let entry = adjacency.entry(ch.id).or_default();
            if let Some(out) = ch.main_output {
                entry.insert(out);
            }
        }
        for send in self.sends.values() {
            adjacency
                .entry(send.source)
                .or_default()
                .insert(send.destination);
        }

        let mut visit_state: BTreeMap<ChannelId, u8> = BTreeMap::new();
        let mut stack: Vec<ChannelId> = Vec::new();

        for &node_id in self.channels.keys() {
            if visit_state.get(&node_id).copied() == Some(2) {
                continue;
            }
            dfs_check_cycle(node_id, &adjacency, &mut visit_state, &mut stack)?;
        }
        Ok(())
    }

    fn collect_main_ancestors(&self, start: ChannelId) -> Vec<ChannelId> {
        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = match self.channels.get(&start) {
            Some(ch) => ch.main_output,
            None => None,
        };
        while let Some(next_id) = current {
            if !visited.insert(next_id) {
                break;
            }
            result.push(next_id);
            current = match self.channels.get(&next_id) {
                Some(ch) => ch.main_output,
                None => None,
            };
        }
        result
    }

    fn collect_solo_contributors(&self, active_solos: &BTreeSet<ChannelId>) -> BTreeSet<ChannelId> {
        let mut reverse_main: BTreeMap<ChannelId, BTreeSet<ChannelId>> = BTreeMap::new();
        let mut reverse_sends: BTreeMap<ChannelId, BTreeSet<ChannelId>> = BTreeMap::new();

        for ch in self.channels.values() {
            if let Some(out) = ch.main_output {
                reverse_main.entry(out).or_default().insert(ch.id);
            }
        }
        for send in self.sends.values() {
            if send.enabled {
                reverse_sends
                    .entry(send.destination)
                    .or_default()
                    .insert(send.source);
            }
        }

        let mut contributors = BTreeSet::new();
        let mut queue: Vec<ChannelId> = Vec::new();

        for &solo_id in active_solos {
            if let Some(ch) = self.channels.get(&solo_id)
                && ch.kind.is_summing_bus()
            {
                queue.push(solo_id);
            }
        }

        while let Some(bus_id) = queue.pop() {
            if let Some(feeders) = reverse_main.get(&bus_id) {
                for &feeder in feeders {
                    if !active_solos.contains(&feeder) && contributors.insert(feeder) {
                        queue.push(feeder);
                    }
                }
            }
            if let Some(send_sources) = reverse_sends.get(&bus_id) {
                for &src in send_sources {
                    if !active_solos.contains(&src) && contributors.insert(src) {
                        queue.push(src);
                    }
                }
            }
        }

        contributors
    }

    fn resolve_solo_safe(
        &self,
        master_bus_id: ChannelId,
        active_solos: &BTreeSet<ChannelId>,
    ) -> SoloSafeResolution {
        let mut protected_channels: BTreeMap<ChannelId, BTreeSet<SoloSafeOrigin>> = BTreeMap::new();
        let mut propagation_edges: Vec<SoloSafePropagationEdge> = Vec::new();

        for ch in self.channels.values() {
            if ch.explicit_solo_safe {
                protected_channels
                    .entry(ch.id)
                    .or_default()
                    .insert(SoloSafeOrigin::ExplicitUser);
                propagation_edges.push(SoloSafePropagationEdge {
                    from: None,
                    to: ch.id,
                    origin: SoloSafeOrigin::ExplicitUser,
                    reason_zh: format!("通道 {} 由用户显式启用防误静音保护", ch.id.0),
                });
            }
        }

        if self.config.auto_solo_safe_master {
            protected_channels
                .entry(master_bus_id)
                .or_default()
                .insert(SoloSafeOrigin::AutoMasterProtection);
            propagation_edges.push(SoloSafePropagationEdge {
                from: None,
                to: master_bus_id,
                origin: SoloSafeOrigin::AutoMasterProtection,
                reason_zh: format!("母带总线 {} 自动启用默认防误静音保护", master_bus_id.0),
            });
        }

        if self.config.auto_solo_safe_ancestors {
            for &solo_id in active_solos {
                let ancestors = self.collect_main_ancestors(solo_id);
                let mut prev = solo_id;
                for anc in ancestors {
                    protected_channels
                        .entry(anc)
                        .or_default()
                        .insert(SoloSafeOrigin::AutoUpstreamAncestor);
                    propagation_edges.push(SoloSafePropagationEdge {
                        from: Some(prev),
                        to: anc,
                        origin: SoloSafeOrigin::AutoUpstreamAncestor,
                        reason_zh: format!(
                            "独奏通道 {} 经主输出链路向上游祖先总线 {} 传播防误静音保护",
                            solo_id.0, anc.0
                        ),
                    });
                    prev = anc;
                }
            }
        }

        if self.config.auto_solo_safe_aux_from_soloed_sends && !active_solos.is_empty() {
            let mut solo_chain_sources = active_solos.clone();
            if self.config.auto_solo_safe_ancestors {
                for &solo_id in active_solos {
                    for anc in self.collect_main_ancestors(solo_id) {
                        solo_chain_sources.insert(anc);
                    }
                }
            }

            let mut aux_queue: Vec<ChannelId> = Vec::new();
            let mut visited_aux: BTreeSet<ChannelId> = BTreeSet::new();

            for send in self.sends.values() {
                if !send.enabled || !solo_chain_sources.contains(&send.source) {
                    continue;
                }
                if let Some(dst) = self.channels.get(&send.destination)
                    && dst.kind == ChannelKind::AuxReturn
                {
                    protected_channels
                        .entry(dst.id)
                        .or_default()
                        .insert(SoloSafeOrigin::AutoDownstreamReturn);
                    propagation_edges.push(SoloSafePropagationEdge {
                        from: Some(send.source),
                        to: dst.id,
                        origin: SoloSafeOrigin::AutoDownstreamReturn,
                        reason_zh: format!(
                            "通道 {} 的激活发送 {} 馈送至效果返回总线 {}，自动保护该返回总线",
                            send.source.0, send.id.0, dst.id.0
                        ),
                    });
                    if visited_aux.insert(dst.id) {
                        aux_queue.push(dst.id);
                    }
                }
            }

            while let Some(aux_id) = aux_queue.pop() {
                let ancestors = self.collect_main_ancestors(aux_id);
                let mut prev = aux_id;
                for anc in ancestors {
                    protected_channels
                        .entry(anc)
                        .or_default()
                        .insert(SoloSafeOrigin::AutoSoloSafeDependency);
                    propagation_edges.push(SoloSafePropagationEdge {
                        from: Some(prev),
                        to: anc,
                        origin: SoloSafeOrigin::AutoSoloSafeDependency,
                        reason_zh: format!(
                            "受保护效果返回总线 {} 经主输出链路级联保护总线 {}",
                            aux_id.0, anc.0
                        ),
                    });
                    prev = anc;
                }
            }
        }

        if self.config.propagate_solo_safe_to_main_ancestors {
            let explicit_ids: Vec<ChannelId> = self
                .channels
                .values()
                .filter(|ch| ch.explicit_solo_safe)
                .map(|ch| ch.id)
                .collect();

            for safe_id in explicit_ids {
                let ancestors = self.collect_main_ancestors(safe_id);
                let mut prev = safe_id;
                for anc in ancestors {
                    protected_channels
                        .entry(anc)
                        .or_default()
                        .insert(SoloSafeOrigin::AutoSoloSafeDependency);
                    propagation_edges.push(SoloSafePropagationEdge {
                        from: Some(prev),
                        to: anc,
                        origin: SoloSafeOrigin::AutoSoloSafeDependency,
                        reason_zh: format!(
                            "显式防误静音通道 {} 经主输出链路级联保护下游总线 {}",
                            safe_id.0, anc.0
                        ),
                    });
                    prev = anc;
                }
            }
        }

        SoloSafeResolution {
            protected_channels,
            propagation_edges,
        }
    }

    pub fn resolve(&self) -> Result<MixerSoloResolution, SoloTopologyError> {
        let master_bus_id = self.validate()?;
        let active_solos = self.active_solos();
        let any_solo_active = !active_solos.is_empty();
        let solo_contributors = self.collect_solo_contributors(&active_solos);
        let solo_safe = self.resolve_solo_safe(master_bus_id, &active_solos);

        let mut base_audible: BTreeMap<ChannelId, (bool, ChannelMuteReason)> = BTreeMap::new();
        for ch in self.channels.values() {
            let is_soloed = ch.user_soloed;
            let is_solo_safe = solo_safe.protected_channels.contains_key(&ch.id);
            let is_contributor = solo_contributors.contains(&ch.id);

            let (audible, reason) = if ch.user_muted {
                (false, ChannelMuteReason::ExplicitUserMute)
            } else if any_solo_active
                && self.config.listen_mode == SoloListenMode::SoloInPlace
                && ch.kind != ChannelKind::ControlRoomMonitor
                && !is_soloed
                && !is_solo_safe
                && !is_contributor
            {
                (false, ChannelMuteReason::SipMutedByOtherSolo)
            } else {
                (true, ChannelMuteReason::Active)
            };
            base_audible.insert(ch.id, (audible, reason));
        }

        let mut resolved_channels: BTreeMap<ChannelId, ChannelResolvedState> = BTreeMap::new();
        let mut solo_bus_active_channels = BTreeSet::new();

        for ch in self.channels.values() {
            let (base_ok, base_reason) = match base_audible.get(&ch.id).copied() {
                Some(pair) => pair,
                None => (false, ChannelMuteReason::DownstreamBusBlocked),
            };

            let downstream_blocked = if base_ok {
                self.collect_main_ancestors(ch.id).into_iter().any(|anc| {
                    match base_audible.get(&anc) {
                        Some((anc_ok, _)) => !*anc_ok,
                        None => true,
                    }
                })
            } else {
                false
            };

            let (main_mix_audible, main_mix_mute_reason) = if !base_ok {
                (false, base_reason)
            } else if downstream_blocked {
                (false, ChannelMuteReason::DownstreamBusBlocked)
            } else {
                (true, ChannelMuteReason::Active)
            };

            let solo_safe_origins = match solo_safe.protected_channels.get(&ch.id) {
                Some(origins) => origins.clone(),
                None => BTreeSet::new(),
            };
            let is_solo_safe = !solo_safe_origins.is_empty();
            let is_solo_contributor = solo_contributors.contains(&ch.id);

            let (solo_bus_tap, effective_solo_bus_gain_db) = if ch.user_soloed {
                match self.config.listen_mode {
                    SoloListenMode::SoloInPlace => (None, None),
                    SoloListenMode::AfterFaderListen => {
                        if !ch.user_muted {
                            solo_bus_active_channels.insert(ch.id);
                            (Some(SoloBusTapKind::PostFaderStereo), Some(ch.fader_db))
                        } else {
                            (Some(SoloBusTapKind::PostFaderStereo), None)
                        }
                    }
                    SoloListenMode::PreFaderListen => {
                        solo_bus_active_channels.insert(ch.id);
                        let tap = if self.config.pfl_mono_sum {
                            SoloBusTapKind::PreFaderMonoSum
                        } else {
                            SoloBusTapKind::PreFaderStereo
                        };
                        (Some(tap), Some(0.0))
                    }
                }
            } else {
                (None, None)
            };

            let effective_main_gain_db = if main_mix_audible {
                Some(ch.fader_db)
            } else {
                None
            };

            resolved_channels.insert(
                ch.id,
                ChannelResolvedState {
                    channel_id: ch.id,
                    kind: ch.kind,
                    is_soloed: ch.user_soloed,
                    is_solo_safe,
                    solo_safe_origins,
                    is_solo_contributor,
                    main_mix_audible,
                    main_mix_mute_reason,
                    solo_bus_tap,
                    effective_main_gain_db,
                    effective_solo_bus_gain_db,
                },
            );
        }

        let mut resolved_sends: BTreeMap<SendId, SendAuditEntry> = BTreeMap::new();
        for send in self.sends.values() {
            let src_node = match self.channels.get(&send.source) {
                Some(node) => node,
                None => {
                    return Err(SoloTopologyError::UnknownChannel {
                        channel: send.source,
                        context: format!("解算发送路由 {} 源通道", send.id.0),
                    });
                }
            };
            let src_state = match resolved_channels.get(&send.source) {
                Some(st) => st,
                None => {
                    return Err(SoloTopologyError::UnknownChannel {
                        channel: send.source,
                        context: format!("解算发送路由 {} 源状态", send.id.0),
                    });
                }
            };
            let dst_state = match resolved_channels.get(&send.destination) {
                Some(st) => st,
                None => {
                    return Err(SoloTopologyError::UnknownChannel {
                        channel: send.destination,
                        context: format!("解算发送路由 {} 目标状态", send.id.0),
                    });
                }
            };

            let source_sip_muted =
                src_state.main_mix_mute_reason == ChannelMuteReason::SipMutedByOtherSolo;
            let verdict = evaluate_send_mute_verdict(
                self.config.listen_mode,
                send.tap_point,
                self.config.pre_fader_send_sip_policy,
                send.enabled,
                send.follow_source_mute,
                src_node.user_muted,
                source_sip_muted,
                dst_state.is_solo_safe,
                dst_state.main_mix_audible,
            );
            let send_passes_signal = verdict.is_audible();
            let explanation_zh = format!(
                "发送 {}（通道 {} -> 通道 {}，{}）：{}",
                send.id.0,
                send.source.0,
                send.destination.0,
                send.tap_point.label_zh(),
                verdict.label_zh()
            );

            resolved_sends.insert(
                send.id,
                SendAuditEntry {
                    send_id: send.id,
                    source: send.source,
                    destination: send.destination,
                    tap_point: send.tap_point,
                    enabled: send.enabled,
                    follow_source_mute: send.follow_source_mute,
                    source_user_muted: src_node.user_muted,
                    source_sip_muted,
                    destination_solo_safe: dst_state.is_solo_safe,
                    destination_audible: dst_state.main_mix_audible,
                    send_passes_signal,
                    verdict,
                    explanation_zh,
                },
            );
        }

        let (feed_source, main_mix_dim_db, main_mix_affected_by_solo) = if !any_solo_active {
            (MonitorFeedSource::MainMasterMix, 0.0, false)
        } else {
            match self.config.listen_mode {
                SoloListenMode::SoloInPlace => (MonitorFeedSource::MainMasterMix, 0.0, true),
                SoloListenMode::AfterFaderListen => {
                    if self.config.solo_in_front_blend {
                        (
                            MonitorFeedSource::SoloInFrontBlendAfl,
                            self.config.afl_pfl_dim_main_db,
                            false,
                        )
                    } else {
                        (MonitorFeedSource::AflSoloBus, MIN_GAIN_DB, false)
                    }
                }
                SoloListenMode::PreFaderListen => {
                    if self.config.solo_in_front_blend {
                        (
                            MonitorFeedSource::SoloInFrontBlendPfl,
                            self.config.afl_pfl_dim_main_db,
                            false,
                        )
                    } else {
                        (MonitorFeedSource::PflSoloBus, MIN_GAIN_DB, false)
                    }
                }
            }
        };

        let monitor_bus = MonitorBusState {
            feed_source,
            main_mix_dim_db,
            solo_bus_active_channels,
            main_mix_affected_by_solo,
        };

        Ok(MixerSoloResolution {
            listen_mode: self.config.listen_mode,
            selection_policy: self.config.selection_policy,
            master_bus_id,
            active_solos,
            solo_contributors,
            solo_safe,
            channels: resolved_channels,
            sends: resolved_sends,
            monitor_bus,
        })
    }

    pub fn audit(&self) -> Result<SoloAuditReport, SoloTopologyError> {
        let resolution = self.resolve()?;
        let mut diagnostics = Vec::new();

        for ch in self.channels.values() {
            if let Some(state) = resolution.channels.get(&ch.id) {
                if ch.user_soloed && ch.user_muted {
                    let message_zh = match self.config.listen_mode {
                        SoloListenMode::PreFaderListen => format!(
                            "通道 {} 同时处于手动静音与 PFL 独奏状态：主混音保持静音，但 PFL 推子前监听总线仍可听见信号",
                            ch.id.0
                        ),
                        _ => format!(
                            "通道 {} 同时处于手动静音与独奏状态：手动静音优先，当前在{}下无有效音频输出",
                            ch.id.0,
                            self.config.listen_mode.label_zh()
                        ),
                    };
                    diagnostics.push(SoloDiagnosticItem {
                        severity: DiagnosticSeverity::Warning,
                        channel: Some(ch.id),
                        send: None,
                        message_zh,
                    });
                }

                if ch.user_soloed
                    && !ch.user_muted
                    && state.main_mix_mute_reason == ChannelMuteReason::DownstreamBusBlocked
                {
                    diagnostics.push(SoloDiagnosticItem {
                        severity: DiagnosticSeverity::Error,
                        channel: Some(ch.id),
                        send: None,
                        message_zh: format!(
                            "通道 {} 已独奏但被下游总线阻断，请检查祖先编组是否被手动静音或关闭了自动祖先保护",
                            ch.id.0
                        ),
                    });
                }

                if ch.user_soloed && ch.kind == ChannelKind::GroupBus {
                    let has_audible_feeder = self.channels.values().any(|other| {
                        other.main_output == Some(ch.id)
                            && resolution
                                .channels
                                .get(&other.id)
                                .is_some_and(|st| st.main_mix_audible)
                    });
                    if !has_audible_feeder {
                        diagnostics.push(SoloDiagnosticItem {
                            severity: DiagnosticSeverity::Warning,
                            channel: Some(ch.id),
                            send: None,
                            message_zh: format!(
                                "编组总线 {} 处于独奏状态，但没有任何处于出声状态的上游输入通道",
                                ch.id.0
                            ),
                        });
                    }
                }
            }
        }

        for entry in resolution.sends.values() {
            if entry.enabled
                && resolution.active_solos.contains(&entry.source)
                && entry.verdict == SendMuteVerdict::MutedByDestinationCut
            {
                diagnostics.push(SoloDiagnosticItem {
                    severity: DiagnosticSeverity::Warning,
                    channel: Some(entry.destination),
                    send: Some(entry.send_id),
                    message_zh: format!(
                        "独奏通道 {} 的激活发送 {} 指向目标总线 {}，但目标总线当前未出声",
                        entry.source.0, entry.send_id.0, entry.destination.0
                    ),
                });
            }
        }

        if !resolution.active_solos.is_empty()
            && self.config.listen_mode.is_non_destructive_to_main_mix()
        {
            diagnostics.push(SoloDiagnosticItem {
                severity: DiagnosticSeverity::Info,
                channel: Some(resolution.master_bus_id),
                send: None,
                message_zh: format!(
                    "当前处于{}非破坏性监听模式，主母带混音未因独奏而发生静音切换",
                    self.config.listen_mode.label_zh()
                ),
            });
        }

        let (_, truth_table_summary) = audit_send_mute_truth_table();

        Ok(SoloAuditReport {
            resolution,
            diagnostics,
            truth_table_summary,
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_send_mute_verdict(
    listen_mode: SoloListenMode,
    tap_point: SendTapPoint,
    pre_fader_policy: PreFaderSendSipPolicy,
    enabled: bool,
    follow_source_mute: bool,
    source_user_muted: bool,
    source_sip_muted: bool,
    destination_solo_safe: bool,
    destination_audible: bool,
) -> SendMuteVerdict {
    if !enabled {
        return SendMuteVerdict::MutedDisabled;
    }

    if !destination_audible {
        return SendMuteVerdict::MutedByDestinationCut;
    }

    if source_user_muted {
        match tap_point {
            SendTapPoint::PostFader => return SendMuteVerdict::MutedBySourceUserMute,
            SendTapPoint::PreFader => {
                if follow_source_mute {
                    return SendMuteVerdict::MutedBySourceUserMute;
                }
            }
            SendTapPoint::PreMutePreFader => {
                if follow_source_mute {
                    return SendMuteVerdict::MutedBySourceUserMute;
                }
            }
        }
    }

    let effective_sip_cut = listen_mode == SoloListenMode::SoloInPlace && source_sip_muted;
    if effective_sip_cut {
        match tap_point {
            SendTapPoint::PostFader => return SendMuteVerdict::MutedBySourceSipCut,
            SendTapPoint::PreFader | SendTapPoint::PreMutePreFader => match pre_fader_policy {
                PreFaderSendSipPolicy::MuteOnSipCut => {
                    return SendMuteVerdict::MutedBySourceSipCut;
                }
                PreFaderSendSipPolicy::KeepActiveForSoloSafeAux => {
                    if destination_solo_safe {
                        return SendMuteVerdict::PreservedPreFaderPolicy;
                    }
                    return SendMuteVerdict::MutedBySourceSipCut;
                }
                PreFaderSendSipPolicy::AlwaysPreserveOnSip => {
                    return SendMuteVerdict::PreservedPreFaderPolicy;
                }
            },
        }
    }

    if source_user_muted && tap_point == SendTapPoint::PreMutePreFader && !follow_source_mute {
        return SendMuteVerdict::PreservedPreMute;
    }

    SendMuteVerdict::Active
}

pub fn audit_send_mute_truth_table() -> (Vec<SendTruthTableRow>, TruthTableAuditSummary) {
    let modes = [
        SoloListenMode::SoloInPlace,
        SoloListenMode::AfterFaderListen,
        SoloListenMode::PreFaderListen,
    ];
    let taps = [
        SendTapPoint::PreFader,
        SendTapPoint::PostFader,
        SendTapPoint::PreMutePreFader,
    ];
    let policies = [
        PreFaderSendSipPolicy::MuteOnSipCut,
        PreFaderSendSipPolicy::KeepActiveForSoloSafeAux,
        PreFaderSendSipPolicy::AlwaysPreserveOnSip,
    ];
    let flags = [false, true];

    let mut rows = Vec::new();
    let mut violations_zh = Vec::new();
    let mut audible_rows = 0usize;
    let mut muted_rows = 0usize;

    for &listen_mode in &modes {
        for &tap_point in &taps {
            for &pre_fader_policy in &policies {
                for &enabled in &flags {
                    for &follow_source_mute in &flags {
                        for &source_user_muted in &flags {
                            for &source_sip_muted in &flags {
                                for &destination_solo_safe in &flags {
                                    for &destination_audible in &flags {
                                        let verdict = evaluate_send_mute_verdict(
                                            listen_mode,
                                            tap_point,
                                            pre_fader_policy,
                                            enabled,
                                            follow_source_mute,
                                            source_user_muted,
                                            source_sip_muted,
                                            destination_solo_safe,
                                            destination_audible,
                                        );
                                        let send_passes_signal = verdict.is_audible();
                                        if send_passes_signal {
                                            audible_rows += 1;
                                        } else {
                                            muted_rows += 1;
                                        }

                                        if !enabled && send_passes_signal {
                                            violations_zh.push(String::from(
                                                "真值表违规：关闭状态的发送不应导通信号",
                                            ));
                                        }
                                        if !destination_audible && send_passes_signal {
                                            violations_zh.push(String::from(
                                                "真值表违规：目标总线静音时发送不应导通信号",
                                            ));
                                        }
                                        if tap_point == SendTapPoint::PostFader
                                            && source_user_muted
                                            && send_passes_signal
                                        {
                                            violations_zh.push(String::from(
                                                "真值表违规：推子后发送在源轨手动静音时必须静音",
                                            ));
                                        }
                                        if listen_mode == SoloListenMode::SoloInPlace
                                            && tap_point == SendTapPoint::PostFader
                                            && source_sip_muted
                                            && send_passes_signal
                                        {
                                            violations_zh.push(String::from(
                                                "真值表违规：SIP 模式下推子后发送在源轨被切断时必须静音",
                                            ));
                                        }
                                        if listen_mode.is_non_destructive_to_main_mix()
                                            && verdict == SendMuteVerdict::MutedBySourceSipCut
                                        {
                                            violations_zh.push(String::from(
                                                "真值表违规：AFL/PFL 非破坏性模式下不应产生 SIP 发送切断",
                                            ));
                                        }

                                        rows.push(SendTruthTableRow {
                                            listen_mode,
                                            tap_point,
                                            pre_fader_policy,
                                            enabled,
                                            follow_source_mute,
                                            source_user_muted,
                                            source_sip_muted,
                                            destination_solo_safe,
                                            destination_audible,
                                            send_passes_signal,
                                            verdict,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let summary = TruthTableAuditSummary {
        total_rows: rows.len(),
        audible_rows,
        muted_rows,
        invariants_passed: violations_zh.is_empty(),
        violations_zh,
    };

    (rows, summary)
}

fn validate_channel_params(node: &ChannelNode) -> Result<(), SoloTopologyError> {
    if node.name.trim().is_empty() {
        return Err(SoloTopologyError::InvalidParameter {
            target: format!("通道 {}", node.id.0),
            detail: String::from("通道名称不能为空"),
        });
    }
    if !node.fader_db.is_finite() || node.fader_db < MIN_GAIN_DB || node.fader_db > MAX_GAIN_DB {
        return Err(SoloTopologyError::InvalidParameter {
            target: format!("通道 {} 推子增益", node.id.0),
            detail: format!("必须在 {} dB 至 {} dB 之间", MIN_GAIN_DB, MAX_GAIN_DB),
        });
    }
    if !node.pan.is_finite() || node.pan < MIN_PAN || node.pan > MAX_PAN {
        return Err(SoloTopologyError::InvalidParameter {
            target: format!("通道 {} 声像", node.id.0),
            detail: format!("必须在 {} 至 {} 之间", MIN_PAN, MAX_PAN),
        });
    }
    Ok(())
}

fn validate_send_params(route: &SendRoute) -> Result<(), SoloTopologyError> {
    if !route.level_db.is_finite() || route.level_db < MIN_GAIN_DB || route.level_db > MAX_GAIN_DB {
        return Err(SoloTopologyError::InvalidParameter {
            target: format!("发送路由 {} 增益", route.id.0),
            detail: format!("必须在 {} dB 至 {} dB 之间", MIN_GAIN_DB, MAX_GAIN_DB),
        });
    }
    Ok(())
}

fn validate_console_config(config: &SoloConsoleConfig) -> Result<(), SoloTopologyError> {
    if !config.afl_pfl_dim_main_db.is_finite()
        || config.afl_pfl_dim_main_db < MIN_DIM_DB
        || config.afl_pfl_dim_main_db > MAX_DIM_DB
    {
        return Err(SoloTopologyError::InvalidParameter {
            target: String::from("监听衰减量"),
            detail: format!("必须在 {} dB 至 {} dB 之间", MIN_DIM_DB, MAX_DIM_DB),
        });
    }
    Ok(())
}

fn dfs_check_cycle(
    node: ChannelId,
    adjacency: &BTreeMap<ChannelId, BTreeSet<ChannelId>>,
    visit_state: &mut BTreeMap<ChannelId, u8>,
    stack: &mut Vec<ChannelId>,
) -> Result<(), SoloTopologyError> {
    visit_state.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for &next in neighbors {
            match visit_state.get(&next).copied() {
                Some(1) => {
                    let pos = stack.iter().position(|&id| id == next);
                    let mut cycle_path = match pos {
                        Some(idx) => stack[idx..].to_vec(),
                        None => vec![node],
                    };
                    cycle_path.push(next);
                    return Err(SoloTopologyError::RoutingCycleDetected { cycle_path });
                }
                Some(2) => {}
                _ => {
                    dfs_check_cycle(next, adjacency, visit_state, stack)?;
                }
            }
        }
    }

    stack.pop();
    visit_state.insert(node, 2);
    Ok(())
}

fn format_channel_ids(ids: &[ChannelId]) -> String {
    let parts: Vec<String> = ids.iter().map(|id| format!("#{}", id.0)).collect();
    parts.join(" -> ")
}

#[cfg(test)]
mod tests;
