use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

fn min_gain_db() -> f64 {
    -60.0
}

fn max_gain_db() -> f64 {
    12.0
}

fn max_dim_db() -> f64 {
    0.0
}

fn min_pan() -> f64 {
    -1.0
}

fn max_pan() -> f64 {
    1.0
}

fn max_audit_capacity_limit() -> usize {
    10_000
}

fn fnv1a_offset_basis() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0000_0100_0000_01b3
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    FxReturn,
    VcaMaster,
    MasterBus,
    ControlRoomBus,
}

impl ChannelRole {
    pub fn can_solo(self) -> bool {
        match self {
            Self::AudioTrack
            | Self::InstrumentTrack
            | Self::GroupBus
            | Self::FxReturn
            | Self::VcaMaster => true,
            Self::MasterBus | Self::ControlRoomBus => false,
        }
    }

    pub fn is_default_solo_defeat(self) -> bool {
        matches!(self, Self::MasterBus | Self::ControlRoomBus)
    }

    pub fn can_receive_send(self) -> bool {
        matches!(self, Self::FxReturn | Self::GroupBus)
    }

    pub fn can_be_output_bus(self) -> bool {
        matches!(
            self,
            Self::GroupBus | Self::MasterBus | Self::ControlRoomBus
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::InstrumentTrack => "乐器轨",
            Self::GroupBus => "编组总线",
            Self::FxReturn => "效果返回轨",
            Self::VcaMaster => "VCA 主控",
            Self::MasterBus => "主输出总线",
            Self::ControlRoomBus => "控制室监听总线",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::AudioTrack => "audio_track",
            Self::InstrumentTrack => "instrument_track",
            Self::GroupBus => "group_bus",
            Self::FxReturn => "fx_return",
            Self::VcaMaster => "vca_master",
            Self::MasterBus => "master_bus",
            Self::ControlRoomBus => "control_room_bus",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloBusMode {
    SoloInPlace,
    AfterFaderListen,
    PreFaderListen,
}

impl SoloBusMode {
    pub fn affects_main_mix(self) -> bool {
        matches!(self, Self::SoloInPlace)
    }

    pub fn uses_dedicated_monitor_bus(self) -> bool {
        matches!(self, Self::AfterFaderListen | Self::PreFaderListen)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoloInPlace => "就地独奏（SIP）",
            Self::AfterFaderListen => "推子后监听（AFL）",
            Self::PreFaderListen => "推子前监听（PFL）",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::SoloInPlace => "sip",
            Self::AfterFaderListen => "afl",
            Self::PreFaderListen => "pfl",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloSelectionMode {
    Exclusive,
    Additive,
}

impl SoloSelectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exclusive => "排他独奏",
            Self::Additive => "累加独奏",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::Exclusive => "exclusive",
            Self::Additive => "additive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前发送",
            Self::PostFader => "推子后发送",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::PreFader => "pre_fader",
            Self::PostFader => "post_fader",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorTapPoint {
    None,
    MainMix,
    AfterFader,
    PreFader,
}

impl MonitorTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "未接入监听",
            Self::MainMix => "主混音输出",
            Self::AfterFader => "推子后监听点",
            Self::PreFader => "推子前监听点",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::MainMix => "main_mix",
            Self::AfterFader => "after_fader",
            Self::PreFader => "pre_fader",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffectiveMuteReason {
    NotMuted,
    UserMuted,
    SoloInPlaceMuted,
    UserAndSoloMuted,
}

impl EffectiveMuteReason {
    pub fn is_muted(self) -> bool {
        !matches!(self, Self::NotMuted)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotMuted => "正常发声",
            Self::UserMuted => "手动静音",
            Self::SoloInPlaceMuted => "因就地独奏被静音",
            Self::UserAndSoloMuted => "手动静音且因就地独奏被静音",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::NotMuted => "not_muted",
            Self::UserMuted => "user_muted",
            Self::SoloInPlaceMuted => "sip_muted",
            Self::UserAndSoloMuted => "user_and_sip_muted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloIndicatorState {
    Off,
    SoloActive,
    SoloDefeatProtected,
    SoloInPlaceMuted,
    AutoUnmutedFxReturn,
    AutoUnmutedDownstreamBus,
    AutoUnmutedUpstreamMember,
    AflMonitoring,
    PflMonitoring,
}

impl SoloIndicatorState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "未独奏",
            Self::SoloActive => "独奏激活",
            Self::SoloDefeatProtected => "独奏保护免疫静音",
            Self::SoloInPlaceMuted => "就地独奏隐式静音",
            Self::AutoUnmutedFxReturn => "关联效果返回自动解静音",
            Self::AutoUnmutedDownstreamBus => "下游总线自动解静音",
            Self::AutoUnmutedUpstreamMember => "编组上游成员自动解静音",
            Self::AflMonitoring => "AFL 监听总线激活",
            Self::PflMonitoring => "PFL 监听总线激活",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::SoloActive => "solo_active",
            Self::SoloDefeatProtected => "solo_defeat",
            Self::SoloInPlaceMuted => "sip_muted",
            Self::AutoUnmutedFxReturn => "auto_fx_return",
            Self::AutoUnmutedDownstreamBus => "auto_downstream_bus",
            Self::AutoUnmutedUpstreamMember => "auto_upstream_member",
            Self::AflMonitoring => "afl_monitoring",
            Self::PflMonitoring => "pfl_monitoring",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClearSoloFsmState {
    Idle,
    SoloActive,
    ClearedRecallReady,
    Suspended,
}

impl ClearSoloFsmState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲无独奏",
            Self::SoloActive => "独奏激活中",
            Self::ClearedRecallReady => "已全局清除（可恢复上次独奏）",
            Self::Suspended => "独奏已临时挂起",
        }
    }

    fn code_tag(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::SoloActive => "solo_active",
            Self::ClearedRecallReady => "cleared_recall_ready",
            Self::Suspended => "suspended",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloMuteInteractionPolicy {
    SoloOverridesUserMute,
    UserMutePreservedUnderSolo,
}

impl SoloMuteInteractionPolicy {
    fn code_tag(self) -> &'static str {
        match self {
            Self::SoloOverridesUserMute => "solo_overrides_user_mute",
            Self::UserMutePreservedUnderSolo => "user_mute_preserved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FxReturnLinkPolicy {
    Disabled,
    DirectSendsOnly,
    TransitiveSendGraph,
}

impl FxReturnLinkPolicy {
    fn code_tag(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::DirectSendsOnly => "direct_sends_only",
            Self::TransitiveSendGraph => "transitive_send_graph",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloAuditAction {
    ChannelRegistered,
    ChannelRemoved,
    SendRegistered,
    SendUpdated,
    SendRemoved,
    SoloEnabled,
    SoloDisabled,
    SoloBatchUpdated,
    SoloModeChanged,
    SelectionModeChanged,
    SoloDefeatEnabled,
    SoloDefeatDisabled,
    UserMuteChanged,
    ClearAllSolos,
    RecallLastSolos,
    RecallDiscarded,
    SoloSuspended,
    SoloResumed,
    SnapshotRestored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MixerSoloError {
    EmptyChannelId,
    EmptyChannelName {
        channel_id: String,
    },
    DuplicateChannel {
        channel_id: String,
    },
    ChannelNotFound {
        channel_id: String,
    },
    InvalidOutputBus {
        channel_id: String,
        output_bus_id: String,
    },
    OutputTargetNotBus {
        channel_id: String,
        output_bus_id: String,
    },
    SelfRoutingNotAllowed {
        channel_id: String,
    },
    RoutingCycleDetected {
        channel_id: String,
        target_id: String,
    },
    EmptySendId,
    DuplicateSend {
        send_id: String,
    },
    SendNotFound {
        send_id: String,
    },
    InvalidSendEndpoints {
        send_id: String,
        source_id: String,
        target_id: String,
    },
    SendTargetNotFxOrBus {
        send_id: String,
        target_id: String,
    },
    SendCycleDetected {
        send_id: String,
        source_id: String,
        target_id: String,
    },
    SoloNotAllowedForRole {
        channel_id: String,
        role: ChannelRole,
    },
    SoloDefeatLocked {
        channel_id: String,
    },
    NonFiniteParameter {
        field: String,
    },
    GainDbOutOfRange {
        field: String,
        min_db: i32,
        max_db: i32,
    },
    PanOutOfRange {
        channel_id: String,
    },
    InvalidAuditCapacity {
        max_entries: usize,
    },
    NoSoloRecallAvailable,
    SnapshotChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for MixerSoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::EmptyChannelName { channel_id } => {
                write!(f, "通道「{}」的显示名称不能为空", channel_id)
            }
            Self::DuplicateChannel { channel_id } => {
                write!(f, "通道「{}」已存在，禁止重复注册", channel_id)
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到指定通道「{}」", channel_id)
            }
            Self::InvalidOutputBus {
                channel_id,
                output_bus_id,
            } => write!(
                f,
                "通道「{}」指向的输出总线「{}」不存在",
                channel_id, output_bus_id
            ),
            Self::OutputTargetNotBus {
                channel_id,
                output_bus_id,
            } => write!(
                f,
                "通道「{}」的输出目标「{}」不是有效的总线类型",
                channel_id, output_bus_id
            ),
            Self::SelfRoutingNotAllowed { channel_id } => {
                write!(f, "通道「{}」禁止将输出或发送路由回自身", channel_id)
            }
            Self::RoutingCycleDetected {
                channel_id,
                target_id,
            } => write!(
                f,
                "通道「{}」路由到「{}」会形成总线环路，已拒绝",
                channel_id, target_id
            ),
            Self::EmptySendId => write!(f, "发送路由标识不能为空"),
            Self::DuplicateSend { send_id } => {
                write!(f, "发送路由「{}」已存在，禁止重复注册", send_id)
            }
            Self::SendNotFound { send_id } => {
                write!(f, "未找到指定发送路由「{}」", send_id)
            }
            Self::InvalidSendEndpoints {
                send_id,
                source_id,
                target_id,
            } => write!(
                f,
                "发送路由「{}」的源通道「{}」或目标通道「{}」不存在",
                send_id, source_id, target_id
            ),
            Self::SendTargetNotFxOrBus { send_id, target_id } => write!(
                f,
                "发送路由「{}」的目标通道「{}」必须为效果返回轨或编组总线",
                send_id, target_id
            ),
            Self::SendCycleDetected {
                send_id,
                source_id,
                target_id,
            } => write!(
                f,
                "发送路由「{}」（{} -> {}）会形成效果发送环路，已拒绝",
                send_id, source_id, target_id
            ),
            Self::SoloNotAllowedForRole { channel_id, role } => write!(
                f,
                "通道「{}」属于{}，不支持直接启用独奏",
                channel_id,
                role.label_zh()
            ),
            Self::SoloDefeatLocked { channel_id } => {
                write!(f, "通道「{}」已锁定独奏保护，无法解除", channel_id)
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{}」必须为有限实数", field)
            }
            Self::GainDbOutOfRange {
                field,
                min_db,
                max_db,
            } => write!(
                f,
                "参数「{}」超出允许分贝范围（{} dB 至 {} dB）",
                field, min_db, max_db
            ),
            Self::PanOutOfRange { channel_id } => {
                write!(f, "通道「{}」声像值超出范围（-1.0 至 1.0）", channel_id)
            }
            Self::InvalidAuditCapacity { max_entries } => write!(
                f,
                "审计日志容量「{}」无效，必须在 1 至 {} 之间",
                max_entries,
                max_audit_capacity_limit()
            ),
            Self::NoSoloRecallAvailable => {
                write!(f, "当前没有可恢复的历史独奏快照")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => write!(
                f,
                "独奏状态快照校验失败：期望「{}」，实际「{}」",
                expected, actual
            ),
        }
    }
}

impl std::error::Error for MixerSoloError {}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSoloConfig {
    pub solo_bus_mode: SoloBusMode,
    pub selection_mode: SoloSelectionMode,
    pub mute_interaction: SoloMuteInteractionPolicy,
    pub fx_return_link: FxReturnLinkPolicy,
    pub auto_unmute_downstream_buses: bool,
    pub auto_unmute_upstream_group_members: bool,
    pub include_pre_fader_sends_for_fx_link: bool,
    pub monitor_bus_trim_db: f64,
    pub pfl_dim_main_mix_db: f64,
    pub pfl_mono_sum: bool,
    pub max_audit_entries: usize,
}

impl Default for MixerSoloConfig {
    fn default() -> Self {
        Self {
            solo_bus_mode: SoloBusMode::SoloInPlace,
            selection_mode: SoloSelectionMode::Additive,
            mute_interaction: SoloMuteInteractionPolicy::SoloOverridesUserMute,
            fx_return_link: FxReturnLinkPolicy::TransitiveSendGraph,
            auto_unmute_downstream_buses: true,
            auto_unmute_upstream_group_members: true,
            include_pre_fader_sends_for_fx_link: true,
            monitor_bus_trim_db: 0.0,
            pfl_dim_main_mix_db: -20.0,
            pfl_mono_sum: false,
            max_audit_entries: 256,
        }
    }
}

impl MixerSoloConfig {
    pub fn validate(&self) -> Result<(), MixerSoloError> {
        validate_gain_range(
            "监听总线微调增益",
            self.monitor_bus_trim_db,
            min_gain_db(),
            max_gain_db(),
        )?;
        validate_gain_range(
            "监听模式主混音衰减量",
            self.pfl_dim_main_mix_db,
            min_gain_db(),
            max_dim_db(),
        )?;
        if self.max_audit_entries == 0 || self.max_audit_entries > max_audit_capacity_limit() {
            return Err(MixerSoloError::InvalidAuditCapacity {
                max_entries: self.max_audit_entries,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerChannelDescriptor {
    pub channel_id: String,
    pub display_name: String,
    pub role: ChannelRole,
    pub output_bus_id: Option<String>,
    pub user_muted: bool,
    pub fader_db: f64,
    pub pan: f64,
    pub solo_defeat_locked: bool,
}

impl MixerChannelDescriptor {
    pub fn new(channel_id: &str, display_name: &str, role: ChannelRole) -> Self {
        Self {
            channel_id: channel_id.to_string(),
            display_name: display_name.to_string(),
            role,
            output_bus_id: None,
            user_muted: false,
            fader_db: 0.0,
            pan: 0.0,
            solo_defeat_locked: role.is_default_solo_defeat(),
        }
    }

    pub fn with_output_bus(mut self, bus_id: &str) -> Self {
        self.output_bus_id = Some(bus_id.to_string());
        self
    }

    pub fn with_fader_db(mut self, fader_db: f64) -> Self {
        self.fader_db = fader_db;
        self
    }

    pub fn with_pan(mut self, pan: f64) -> Self {
        self.pan = pan;
        self
    }

    pub fn with_user_muted(mut self, muted: bool) -> Self {
        self.user_muted = muted;
        self
    }

    pub fn with_solo_defeat_locked(mut self, locked: bool) -> Self {
        self.solo_defeat_locked = locked;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRoute {
    pub send_id: String,
    pub source_channel_id: String,
    pub target_channel_id: String,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub send_level_db: f64,
}

impl SendRoute {
    pub fn new(
        send_id: &str,
        source_channel_id: &str,
        target_channel_id: &str,
        tap_point: SendTapPoint,
    ) -> Self {
        Self {
            send_id: send_id.to_string(),
            source_channel_id: source_channel_id.to_string(),
            target_channel_id: target_channel_id.to_string(),
            tap_point,
            enabled: true,
            send_level_db: 0.0,
        }
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_send_level_db(mut self, level_db: f64) -> Self {
        self.send_level_db = level_db;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSoloEvalState {
    pub channel_id: String,
    pub role: ChannelRole,
    pub explicitly_soloed: bool,
    pub solo_defeat_active: bool,
    pub user_muted: bool,
    pub auto_unmuted_fx_return: bool,
    pub auto_unmuted_downstream_bus: bool,
    pub auto_unmuted_upstream_member: bool,
    pub audible_on_main_mix: bool,
    pub routed_to_solo_bus: bool,
    pub monitor_tap_point: MonitorTapPoint,
    pub effective_mute_reason: EffectiveMuteReason,
    pub indicator_state: SoloIndicatorState,
    pub linked_send_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBusTapEntry {
    pub channel_id: String,
    pub tap_point: MonitorTapPoint,
    pub effective_gain_db: f64,
    pub mono_sum: bool,
    pub via_fx_link: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBusSummary {
    pub mode: SoloBusMode,
    pub active_solo_bus_monitoring: bool,
    pub main_mix_dim_db: f64,
    pub solo_bus_trim_db: f64,
    pub pfl_mono_sum: bool,
    pub tapped_channels: Vec<MonitorBusTapEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSoloRoutingSnapshot {
    pub fsm_state: ClearSoloFsmState,
    pub solo_bus_mode: SoloBusMode,
    pub selection_mode: SoloSelectionMode,
    pub active_solo_channels: BTreeSet<String>,
    pub solo_defeat_channels: BTreeSet<String>,
    pub auto_unmuted_fx_returns: BTreeSet<String>,
    pub auto_unmuted_buses: BTreeSet<String>,
    pub auto_unmuted_upstream_members: BTreeSet<String>,
    pub recall_solo_channels: BTreeSet<String>,
    pub channels: BTreeMap<String, ChannelSoloEvalState>,
    pub monitor_bus: MonitorBusSummary,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloAuditEntry {
    pub sequence: u64,
    pub action: SoloAuditAction,
    pub detail_zh: String,
    pub active_solo_count: usize,
    pub fsm_state: ClearSoloFsmState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSoloSnapshot {
    pub config: MixerSoloConfig,
    pub channels: BTreeMap<String, MixerChannelDescriptor>,
    pub sends: BTreeMap<String, SendRoute>,
    pub solo_channels: BTreeSet<String>,
    pub solo_defeat_channels: BTreeSet<String>,
    pub recall_solo_channels: BTreeSet<String>,
    pub suspended_solo_channels: BTreeSet<String>,
    pub fsm_state: ClearSoloFsmState,
    pub checksum: String,
}

#[derive(Debug, Clone)]
pub struct MixerSoloEngine {
    config: MixerSoloConfig,
    channels: BTreeMap<String, MixerChannelDescriptor>,
    sends: BTreeMap<String, SendRoute>,
    solo_channels: BTreeSet<String>,
    solo_defeat_channels: BTreeSet<String>,
    recall_solo_channels: BTreeSet<String>,
    suspended_solo_channels: BTreeSet<String>,
    fsm_state: ClearSoloFsmState,
    audit_log: VecDeque<SoloAuditEntry>,
    next_audit_seq: u64,
}

impl MixerSoloEngine {
    pub fn new(config: MixerSoloConfig) -> Result<Self, MixerSoloError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            solo_channels: BTreeSet::new(),
            solo_defeat_channels: BTreeSet::new(),
            recall_solo_channels: BTreeSet::new(),
            suspended_solo_channels: BTreeSet::new(),
            fsm_state: ClearSoloFsmState::Idle,
            audit_log: VecDeque::new(),
            next_audit_seq: 1,
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: MixerSoloConfig::default(),
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            solo_channels: BTreeSet::new(),
            solo_defeat_channels: BTreeSet::new(),
            recall_solo_channels: BTreeSet::new(),
            suspended_solo_channels: BTreeSet::new(),
            fsm_state: ClearSoloFsmState::Idle,
            audit_log: VecDeque::new(),
            next_audit_seq: 1,
        }
    }

    pub fn config(&self) -> &MixerSoloConfig {
        &self.config
    }

    pub fn fsm_state(&self) -> ClearSoloFsmState {
        self.fsm_state
    }

    pub fn channels(&self) -> &BTreeMap<String, MixerChannelDescriptor> {
        &self.channels
    }

    pub fn sends(&self) -> &BTreeMap<String, SendRoute> {
        &self.sends
    }

    pub fn active_solo_channels(&self) -> &BTreeSet<String> {
        &self.solo_channels
    }

    pub fn solo_defeat_channels(&self) -> &BTreeSet<String> {
        &self.solo_defeat_channels
    }

    pub fn recall_solo_channels(&self) -> &BTreeSet<String> {
        &self.recall_solo_channels
    }

    pub fn suspended_solo_channels(&self) -> &BTreeSet<String> {
        &self.suspended_solo_channels
    }

    pub fn audit_log(&self) -> &VecDeque<SoloAuditEntry> {
        &self.audit_log
    }

    pub fn register_channel(
        &mut self,
        descriptor: MixerChannelDescriptor,
    ) -> Result<(), MixerSoloError> {
        if descriptor.channel_id.trim().is_empty() {
            return Err(MixerSoloError::EmptyChannelId);
        }
        if descriptor.display_name.trim().is_empty() {
            return Err(MixerSoloError::EmptyChannelName {
                channel_id: descriptor.channel_id,
            });
        }
        if self.channels.contains_key(&descriptor.channel_id) {
            return Err(MixerSoloError::DuplicateChannel {
                channel_id: descriptor.channel_id,
            });
        }
        validate_gain_range(
            "通道推子电平",
            descriptor.fader_db,
            min_gain_db(),
            max_gain_db(),
        )?;
        if !descriptor.pan.is_finite() {
            return Err(MixerSoloError::NonFiniteParameter {
                field: "通道声像".to_string(),
            });
        }
        if descriptor.pan < min_pan() || descriptor.pan > max_pan() {
            return Err(MixerSoloError::PanOutOfRange {
                channel_id: descriptor.channel_id,
            });
        }
        if let Some(bus_id) = descriptor.output_bus_id.as_ref() {
            if bus_id == &descriptor.channel_id {
                return Err(MixerSoloError::SelfRoutingNotAllowed {
                    channel_id: descriptor.channel_id,
                });
            }
            let target =
                self.channels
                    .get(bus_id)
                    .ok_or_else(|| MixerSoloError::InvalidOutputBus {
                        channel_id: descriptor.channel_id.clone(),
                        output_bus_id: bus_id.clone(),
                    })?;
            if !target.role.can_be_output_bus() {
                return Err(MixerSoloError::OutputTargetNotBus {
                    channel_id: descriptor.channel_id.clone(),
                    output_bus_id: bus_id.clone(),
                });
            }
            if self.output_bus_reaches(bus_id, &descriptor.channel_id) {
                return Err(MixerSoloError::RoutingCycleDetected {
                    channel_id: descriptor.channel_id,
                    target_id: bus_id.clone(),
                });
            }
        }

        let channel_id = descriptor.channel_id.clone();
        let auto_defeat = descriptor.role.is_default_solo_defeat() || descriptor.solo_defeat_locked;
        let role_label = descriptor.role.label_zh();
        self.channels.insert(channel_id.clone(), descriptor);
        if auto_defeat {
            self.solo_defeat_channels.insert(channel_id.clone());
        }
        self.record_audit(
            SoloAuditAction::ChannelRegistered,
            format!("已注册{}「{}」", role_label, channel_id),
        );
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: &str) -> Result<(), MixerSoloError> {
        if !self.channels.contains_key(channel_id) {
            return Err(MixerSoloError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            });
        }
        self.channels.remove(channel_id);
        for channel in self.channels.values_mut() {
            if channel.output_bus_id.as_deref() == Some(channel_id) {
                channel.output_bus_id = None;
            }
        }
        let orphan_sends: Vec<String> = self
            .sends
            .iter()
            .filter(|(_, route)| {
                route.source_channel_id == channel_id || route.target_channel_id == channel_id
            })
            .map(|(id, _)| id.clone())
            .collect();
        for send_id in orphan_sends {
            self.sends.remove(&send_id);
        }
        self.solo_channels.remove(channel_id);
        self.solo_defeat_channels.remove(channel_id);
        self.recall_solo_channels.remove(channel_id);
        self.suspended_solo_channels.remove(channel_id);
        self.reconcile_fsm_state();
        self.record_audit(
            SoloAuditAction::ChannelRemoved,
            format!("已移除通道「{}」及其关联发送", channel_id),
        );
        Ok(())
    }

    pub fn register_send(&mut self, route: SendRoute) -> Result<(), MixerSoloError> {
        if route.send_id.trim().is_empty() {
            return Err(MixerSoloError::EmptySendId);
        }
        if self.sends.contains_key(&route.send_id) {
            return Err(MixerSoloError::DuplicateSend {
                send_id: route.send_id,
            });
        }
        validate_gain_range(
            "发送电平",
            route.send_level_db,
            min_gain_db(),
            max_gain_db(),
        )?;
        if route.source_channel_id == route.target_channel_id {
            return Err(MixerSoloError::SelfRoutingNotAllowed {
                channel_id: route.source_channel_id,
            });
        }
        if !self.channels.contains_key(&route.source_channel_id) {
            return Err(MixerSoloError::InvalidSendEndpoints {
                send_id: route.send_id,
                source_id: route.source_channel_id,
                target_id: route.target_channel_id,
            });
        }
        let target = self.channels.get(&route.target_channel_id).ok_or_else(|| {
            MixerSoloError::InvalidSendEndpoints {
                send_id: route.send_id.clone(),
                source_id: route.source_channel_id.clone(),
                target_id: route.target_channel_id.clone(),
            }
        })?;
        if !target.role.can_receive_send() {
            return Err(MixerSoloError::SendTargetNotFxOrBus {
                send_id: route.send_id,
                target_id: route.target_channel_id,
            });
        }
        if self.send_graph_reaches(&route.target_channel_id, &route.source_channel_id) {
            return Err(MixerSoloError::SendCycleDetected {
                send_id: route.send_id,
                source_id: route.source_channel_id,
                target_id: route.target_channel_id,
            });
        }
        let detail = format!(
            "已注册发送「{}」（{} -> {}，{}）",
            route.send_id,
            route.source_channel_id,
            route.target_channel_id,
            route.tap_point.label_zh()
        );
        self.sends.insert(route.send_id.clone(), route);
        self.record_audit(SoloAuditAction::SendRegistered, detail);
        Ok(())
    }

    pub fn set_send_enabled(
        &mut self,
        send_id: &str,
        enabled: bool,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        let route = self
            .sends
            .get_mut(send_id)
            .ok_or_else(|| MixerSoloError::SendNotFound {
                send_id: send_id.to_string(),
            })?;
        route.enabled = enabled;
        self.record_audit(
            SoloAuditAction::SendUpdated,
            format!(
                "发送路由「{}」已{}",
                send_id,
                if enabled { "启用" } else { "旁通关闭" }
            ),
        );
        Ok(self.evaluate_routing())
    }

    pub fn remove_send(
        &mut self,
        send_id: &str,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        if self.sends.remove(send_id).is_none() {
            return Err(MixerSoloError::SendNotFound {
                send_id: send_id.to_string(),
            });
        }
        self.record_audit(
            SoloAuditAction::SendRemoved,
            format!("已移除发送路由「{}」", send_id),
        );
        Ok(self.evaluate_routing())
    }

    pub fn set_solo_bus_mode(&mut self, mode: SoloBusMode) -> MixerSoloRoutingSnapshot {
        self.config.solo_bus_mode = mode;
        self.record_audit(
            SoloAuditAction::SoloModeChanged,
            format!("独奏监听模式已切换为{}", mode.label_zh()),
        );
        self.evaluate_routing()
    }

    pub fn set_selection_mode(&mut self, mode: SoloSelectionMode) {
        self.config.selection_mode = mode;
        self.record_audit(
            SoloAuditAction::SelectionModeChanged,
            format!("独奏选择模式已切换为{}", mode.label_zh()),
        );
    }

    pub fn set_fx_return_link_policy(&mut self, policy: FxReturnLinkPolicy) {
        self.config.fx_return_link = policy;
    }

    pub fn set_mute_interaction_policy(&mut self, policy: SoloMuteInteractionPolicy) {
        self.config.mute_interaction = policy;
    }

    pub fn set_user_mute(
        &mut self,
        channel_id: &str,
        muted: bool,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        let channel =
            self.channels
                .get_mut(channel_id)
                .ok_or_else(|| MixerSoloError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        channel.user_muted = muted;
        self.record_audit(
            SoloAuditAction::UserMuteChanged,
            format!(
                "通道「{}」手动静音已{}",
                channel_id,
                if muted { "开启" } else { "关闭" }
            ),
        );
        Ok(self.evaluate_routing())
    }

    pub fn set_solo_defeat(
        &mut self,
        channel_id: &str,
        enabled: bool,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        let channel =
            self.channels
                .get(channel_id)
                .ok_or_else(|| MixerSoloError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        if !enabled && channel.solo_defeat_locked {
            return Err(MixerSoloError::SoloDefeatLocked {
                channel_id: channel_id.to_string(),
            });
        }
        if enabled {
            self.solo_defeat_channels.insert(channel_id.to_string());
            self.record_audit(
                SoloAuditAction::SoloDefeatEnabled,
                format!("通道「{}」已开启独奏保护", channel_id),
            );
        } else {
            self.solo_defeat_channels.remove(channel_id);
            self.record_audit(
                SoloAuditAction::SoloDefeatDisabled,
                format!("通道「{}」已关闭独奏保护", channel_id),
            );
        }
        Ok(self.evaluate_routing())
    }

    pub fn solo_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        let mode = self.config.selection_mode;
        self.solo_channel_with_mode(channel_id, mode)
    }

    pub fn solo_channel_with_mode(
        &mut self,
        channel_id: &str,
        override_mode: SoloSelectionMode,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        self.ensure_channel_soloable(channel_id)?;
        if self.fsm_state == ClearSoloFsmState::Suspended {
            self.suspended_solo_channels.clear();
        }
        if override_mode == SoloSelectionMode::Exclusive {
            self.solo_channels.clear();
        }
        self.solo_channels.insert(channel_id.to_string());
        self.reconcile_fsm_state();
        self.record_audit(
            SoloAuditAction::SoloEnabled,
            format!(
                "已以{}模式独奏通道「{}」",
                override_mode.label_zh(),
                channel_id
            ),
        );
        Ok(self.evaluate_routing())
    }

    pub fn unsolo_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        if !self.channels.contains_key(channel_id) {
            return Err(MixerSoloError::ChannelNotFound {
                channel_id: channel_id.to_string(),
            });
        }
        self.solo_channels.remove(channel_id);
        self.reconcile_fsm_state();
        self.record_audit(
            SoloAuditAction::SoloDisabled,
            format!("已取消通道「{}」的独奏状态", channel_id),
        );
        Ok(self.evaluate_routing())
    }

    pub fn toggle_solo(
        &mut self,
        channel_id: &str,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        self.ensure_channel_soloable(channel_id)?;
        if self.solo_channels.contains(channel_id) {
            if self.config.selection_mode == SoloSelectionMode::Exclusive
                && self.solo_channels.len() > 1
            {
                self.solo_channel_with_mode(channel_id, SoloSelectionMode::Exclusive)
            } else {
                self.unsolo_channel(channel_id)
            }
        } else {
            self.solo_channel(channel_id)
        }
    }

    pub fn batch_set_solos(
        &mut self,
        channel_ids: &[&str],
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        let mut validated = BTreeSet::new();
        for channel_id in channel_ids {
            self.ensure_channel_soloable(channel_id)?;
            validated.insert((*channel_id).to_string());
        }
        self.suspended_solo_channels.clear();
        self.solo_channels = validated;
        self.reconcile_fsm_state();
        self.record_audit(
            SoloAuditAction::SoloBatchUpdated,
            format!("已原子批量设置 {} 个独奏通道", self.solo_channels.len()),
        );
        Ok(self.evaluate_routing())
    }

    pub fn clear_all_solos(&mut self) -> MixerSoloRoutingSnapshot {
        if !self.solo_channels.is_empty() {
            self.recall_solo_channels = self.solo_channels.clone();
            self.solo_channels.clear();
            self.suspended_solo_channels.clear();
            self.fsm_state = ClearSoloFsmState::ClearedRecallReady;
            self.record_audit(
                SoloAuditAction::ClearAllSolos,
                format!(
                    "已全局清除 {} 个独奏通道并保存恢复快照",
                    self.recall_solo_channels.len()
                ),
            );
        } else if self.fsm_state == ClearSoloFsmState::Suspended
            && !self.suspended_solo_channels.is_empty()
        {
            self.recall_solo_channels = self.suspended_solo_channels.clone();
            self.suspended_solo_channels.clear();
            self.fsm_state = ClearSoloFsmState::ClearedRecallReady;
            self.record_audit(
                SoloAuditAction::ClearAllSolos,
                format!(
                    "已清除挂起中的 {} 个独奏通道并保存恢复快照",
                    self.recall_solo_channels.len()
                ),
            );
        }
        self.evaluate_routing()
    }

    pub fn recall_last_solos(&mut self) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        if self.recall_solo_channels.is_empty() {
            return Err(MixerSoloError::NoSoloRecallAvailable);
        }
        let mut restored = BTreeSet::new();
        for channel_id in &self.recall_solo_channels {
            if let Some(desc) = self.channels.get(channel_id)
                && desc.role.can_solo()
            {
                restored.insert(channel_id.clone());
            }
        }
        if restored.is_empty() {
            self.recall_solo_channels.clear();
            self.reconcile_fsm_state();
            return Err(MixerSoloError::NoSoloRecallAvailable);
        }
        self.solo_channels = restored;
        self.suspended_solo_channels.clear();
        self.fsm_state = ClearSoloFsmState::SoloActive;
        self.record_audit(
            SoloAuditAction::RecallLastSolos,
            format!("已恢复上次清除前的 {} 个独奏通道", self.solo_channels.len()),
        );
        Ok(self.evaluate_routing())
    }

    pub fn discard_solo_recall(&mut self) {
        self.recall_solo_channels.clear();
        if self.fsm_state == ClearSoloFsmState::ClearedRecallReady {
            self.fsm_state = ClearSoloFsmState::Idle;
        }
        self.record_audit(
            SoloAuditAction::RecallDiscarded,
            "已丢弃上次清除独奏的恢复快照".to_string(),
        );
    }

    pub fn suspend_solo_mode(&mut self) -> MixerSoloRoutingSnapshot {
        if !self.solo_channels.is_empty() {
            self.suspended_solo_channels = self.solo_channels.clone();
            self.solo_channels.clear();
            self.fsm_state = ClearSoloFsmState::Suspended;
            self.record_audit(
                SoloAuditAction::SoloSuspended,
                format!(
                    "已临时挂起 {} 个独奏通道",
                    self.suspended_solo_channels.len()
                ),
            );
        }
        self.evaluate_routing()
    }

    pub fn resume_solo_mode(&mut self) -> MixerSoloRoutingSnapshot {
        if self.fsm_state == ClearSoloFsmState::Suspended {
            let mut restored = BTreeSet::new();
            for channel_id in &self.suspended_solo_channels {
                if let Some(desc) = self.channels.get(channel_id)
                    && desc.role.can_solo()
                {
                    restored.insert(channel_id.clone());
                }
            }
            self.suspended_solo_channels.clear();
            self.solo_channels = restored;
            self.reconcile_fsm_state();
            self.record_audit(
                SoloAuditAction::SoloResumed,
                format!("已恢复挂起的 {} 个独奏通道", self.solo_channels.len()),
            );
        }
        self.evaluate_routing()
    }

    pub fn evaluate_routing(&self) -> MixerSoloRoutingSnapshot {
        let any_solo_active = !self.solo_channels.is_empty();
        let upstream_members = if any_solo_active && self.config.auto_unmute_upstream_group_members
        {
            self.collect_upstream_group_members()
        } else {
            BTreeSet::new()
        };

        let (auto_fx_returns, fx_linked_sends) = if any_solo_active {
            self.collect_linked_fx_returns(&upstream_members)
        } else {
            (BTreeSet::new(), BTreeMap::new())
        };

        let auto_downstream_buses = if any_solo_active && self.config.auto_unmute_downstream_buses {
            self.collect_downstream_buses(&auto_fx_returns)
        } else {
            BTreeSet::new()
        };

        let mut evaluated = BTreeMap::new();
        let mut monitor_taps = Vec::new();

        for (channel_id, desc) in &self.channels {
            let explicitly_soloed = self.solo_channels.contains(channel_id);
            let solo_defeat_active = self.solo_defeat_channels.contains(channel_id);
            let auto_unmuted_fx_return = auto_fx_returns.contains(channel_id);
            let auto_unmuted_downstream_bus = auto_downstream_buses.contains(channel_id);
            let auto_unmuted_upstream_member = upstream_members.contains(channel_id);
            let linked_send_ids = fx_linked_sends.get(channel_id).cloned().unwrap_or_default();

            let (
                audible_on_main_mix,
                routed_to_solo_bus,
                monitor_tap_point,
                effective_mute_reason,
                indicator_state,
            ) = if !any_solo_active {
                let reason = if desc.user_muted {
                    EffectiveMuteReason::UserMuted
                } else {
                    EffectiveMuteReason::NotMuted
                };
                let audible = !desc.user_muted;
                let tap = if audible {
                    MonitorTapPoint::MainMix
                } else {
                    MonitorTapPoint::None
                };
                let indicator = if solo_defeat_active {
                    SoloIndicatorState::SoloDefeatProtected
                } else {
                    SoloIndicatorState::Off
                };
                (audible, false, tap, reason, indicator)
            } else {
                match self.config.solo_bus_mode {
                    SoloBusMode::SoloInPlace => {
                        let exempt = explicitly_soloed
                            || solo_defeat_active
                            || auto_unmuted_fx_return
                            || auto_unmuted_downstream_bus
                            || auto_unmuted_upstream_member;
                        let (audible, reason) = if exempt {
                            if desc.user_muted {
                                if explicitly_soloed
                                    && self.config.mute_interaction
                                        == SoloMuteInteractionPolicy::SoloOverridesUserMute
                                {
                                    (true, EffectiveMuteReason::NotMuted)
                                } else {
                                    (false, EffectiveMuteReason::UserMuted)
                                }
                            } else {
                                (true, EffectiveMuteReason::NotMuted)
                            }
                        } else if desc.user_muted {
                            (false, EffectiveMuteReason::UserAndSoloMuted)
                        } else {
                            (false, EffectiveMuteReason::SoloInPlaceMuted)
                        };
                        let tap = if audible {
                            MonitorTapPoint::MainMix
                        } else {
                            MonitorTapPoint::None
                        };
                        let indicator = if explicitly_soloed {
                            SoloIndicatorState::SoloActive
                        } else if solo_defeat_active {
                            SoloIndicatorState::SoloDefeatProtected
                        } else if auto_unmuted_fx_return {
                            SoloIndicatorState::AutoUnmutedFxReturn
                        } else if auto_unmuted_downstream_bus {
                            SoloIndicatorState::AutoUnmutedDownstreamBus
                        } else if auto_unmuted_upstream_member {
                            SoloIndicatorState::AutoUnmutedUpstreamMember
                        } else {
                            SoloIndicatorState::SoloInPlaceMuted
                        };
                        (audible, false, tap, reason, indicator)
                    }
                    SoloBusMode::AfterFaderListen => {
                        let main_audible = !desc.user_muted;
                        let reason = if desc.user_muted {
                            EffectiveMuteReason::UserMuted
                        } else {
                            EffectiveMuteReason::NotMuted
                        };
                        let tap_candidate = explicitly_soloed || auto_unmuted_fx_return;
                        let tap_allowed = tap_candidate
                            && (!desc.user_muted
                                || self.config.mute_interaction
                                    == SoloMuteInteractionPolicy::SoloOverridesUserMute);
                        let tap = if tap_allowed {
                            monitor_taps.push(MonitorBusTapEntry {
                                channel_id: channel_id.clone(),
                                tap_point: MonitorTapPoint::AfterFader,
                                effective_gain_db: desc.fader_db + self.config.monitor_bus_trim_db,
                                mono_sum: false,
                                via_fx_link: !explicitly_soloed && auto_unmuted_fx_return,
                            });
                            MonitorTapPoint::AfterFader
                        } else if main_audible {
                            MonitorTapPoint::MainMix
                        } else {
                            MonitorTapPoint::None
                        };
                        let indicator = if explicitly_soloed {
                            SoloIndicatorState::AflMonitoring
                        } else if auto_unmuted_fx_return {
                            SoloIndicatorState::AutoUnmutedFxReturn
                        } else if solo_defeat_active {
                            SoloIndicatorState::SoloDefeatProtected
                        } else {
                            SoloIndicatorState::Off
                        };
                        (main_audible, tap_allowed, tap, reason, indicator)
                    }
                    SoloBusMode::PreFaderListen => {
                        let main_audible = !desc.user_muted;
                        let reason = if desc.user_muted {
                            EffectiveMuteReason::UserMuted
                        } else {
                            EffectiveMuteReason::NotMuted
                        };
                        let tap_allowed = explicitly_soloed;
                        let tap = if tap_allowed {
                            monitor_taps.push(MonitorBusTapEntry {
                                channel_id: channel_id.clone(),
                                tap_point: MonitorTapPoint::PreFader,
                                effective_gain_db: self.config.monitor_bus_trim_db,
                                mono_sum: self.config.pfl_mono_sum,
                                via_fx_link: false,
                            });
                            MonitorTapPoint::PreFader
                        } else if main_audible {
                            MonitorTapPoint::MainMix
                        } else {
                            MonitorTapPoint::None
                        };
                        let indicator = if explicitly_soloed {
                            SoloIndicatorState::PflMonitoring
                        } else if solo_defeat_active {
                            SoloIndicatorState::SoloDefeatProtected
                        } else {
                            SoloIndicatorState::Off
                        };
                        (main_audible, tap_allowed, tap, reason, indicator)
                    }
                }
            };

            evaluated.insert(
                channel_id.clone(),
                ChannelSoloEvalState {
                    channel_id: channel_id.clone(),
                    role: desc.role,
                    explicitly_soloed,
                    solo_defeat_active,
                    user_muted: desc.user_muted,
                    auto_unmuted_fx_return,
                    auto_unmuted_downstream_bus,
                    auto_unmuted_upstream_member,
                    audible_on_main_mix,
                    routed_to_solo_bus,
                    monitor_tap_point,
                    effective_mute_reason,
                    indicator_state,
                    linked_send_ids,
                },
            );
        }

        let active_solo_bus_monitoring =
            any_solo_active && self.config.solo_bus_mode.uses_dedicated_monitor_bus();
        let main_mix_dim_db = if active_solo_bus_monitoring {
            self.config.pfl_dim_main_mix_db
        } else {
            0.0
        };

        let monitor_bus = MonitorBusSummary {
            mode: self.config.solo_bus_mode,
            active_solo_bus_monitoring,
            main_mix_dim_db,
            solo_bus_trim_db: self.config.monitor_bus_trim_db,
            pfl_mono_sum: self.config.pfl_mono_sum,
            tapped_channels: monitor_taps,
        };

        let fingerprint = compute_routing_fingerprint(
            self.fsm_state,
            self.config.solo_bus_mode,
            self.config.selection_mode,
            &self.solo_channels,
            &self.solo_defeat_channels,
            &evaluated,
            &monitor_bus,
        );

        MixerSoloRoutingSnapshot {
            fsm_state: self.fsm_state,
            solo_bus_mode: self.config.solo_bus_mode,
            selection_mode: self.config.selection_mode,
            active_solo_channels: self.solo_channels.clone(),
            solo_defeat_channels: self.solo_defeat_channels.clone(),
            auto_unmuted_fx_returns: auto_fx_returns,
            auto_unmuted_buses: auto_downstream_buses,
            auto_unmuted_upstream_members: upstream_members,
            recall_solo_channels: self.recall_solo_channels.clone(),
            channels: evaluated,
            monitor_bus,
            fingerprint,
        }
    }

    pub fn export_snapshot(&self) -> MixerSoloSnapshot {
        let checksum = compute_snapshot_checksum(
            &self.config,
            &self.channels,
            &self.sends,
            &self.solo_channels,
            &self.solo_defeat_channels,
            &self.recall_solo_channels,
            &self.suspended_solo_channels,
            self.fsm_state,
        );
        MixerSoloSnapshot {
            config: self.config.clone(),
            channels: self.channels.clone(),
            sends: self.sends.clone(),
            solo_channels: self.solo_channels.clone(),
            solo_defeat_channels: self.solo_defeat_channels.clone(),
            recall_solo_channels: self.recall_solo_channels.clone(),
            suspended_solo_channels: self.suspended_solo_channels.clone(),
            fsm_state: self.fsm_state,
            checksum,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &MixerSoloSnapshot,
    ) -> Result<MixerSoloRoutingSnapshot, MixerSoloError> {
        snapshot.config.validate()?;
        let computed = compute_snapshot_checksum(
            &snapshot.config,
            &snapshot.channels,
            &snapshot.sends,
            &snapshot.solo_channels,
            &snapshot.solo_defeat_channels,
            &snapshot.recall_solo_channels,
            &snapshot.suspended_solo_channels,
            snapshot.fsm_state,
        );
        if computed != snapshot.checksum {
            return Err(MixerSoloError::SnapshotChecksumMismatch {
                expected: snapshot.checksum.clone(),
                actual: computed,
            });
        }
        self.config = snapshot.config.clone();
        self.channels = snapshot.channels.clone();
        self.sends = snapshot.sends.clone();
        self.solo_channels = snapshot.solo_channels.clone();
        self.solo_defeat_channels = snapshot.solo_defeat_channels.clone();
        self.recall_solo_channels = snapshot.recall_solo_channels.clone();
        self.suspended_solo_channels = snapshot.suspended_solo_channels.clone();
        self.fsm_state = snapshot.fsm_state;
        self.record_audit(
            SoloAuditAction::SnapshotRestored,
            format!("已从校验和「{}」恢复混音台独奏状态快照", snapshot.checksum),
        );
        Ok(self.evaluate_routing())
    }

    fn ensure_channel_soloable(&self, channel_id: &str) -> Result<(), MixerSoloError> {
        let channel =
            self.channels
                .get(channel_id)
                .ok_or_else(|| MixerSoloError::ChannelNotFound {
                    channel_id: channel_id.to_string(),
                })?;
        if !channel.role.can_solo() {
            return Err(MixerSoloError::SoloNotAllowedForRole {
                channel_id: channel_id.to_string(),
                role: channel.role,
            });
        }
        Ok(())
    }

    fn reconcile_fsm_state(&mut self) {
        if !self.solo_channels.is_empty() {
            self.fsm_state = ClearSoloFsmState::SoloActive;
        } else if !self.suspended_solo_channels.is_empty() {
            self.fsm_state = ClearSoloFsmState::Suspended;
        } else if !self.recall_solo_channels.is_empty()
            && self.fsm_state == ClearSoloFsmState::ClearedRecallReady
        {
            self.fsm_state = ClearSoloFsmState::ClearedRecallReady;
        } else {
            self.fsm_state = ClearSoloFsmState::Idle;
        }
    }

    fn output_bus_reaches(&self, start_id: &str, target_id: &str) -> bool {
        let mut visited = BTreeSet::new();
        let mut current = Some(start_id.to_string());
        while let Some(node_id) = current {
            if node_id == target_id {
                return true;
            }
            if !visited.insert(node_id.clone()) {
                break;
            }
            current = self
                .channels
                .get(&node_id)
                .and_then(|desc| desc.output_bus_id.clone());
        }
        false
    }

    fn send_graph_reaches(&self, start_id: &str, target_id: &str) -> bool {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(start_id.to_string());
        while let Some(node_id) = queue.pop_front() {
            if node_id == target_id {
                return true;
            }
            if !visited.insert(node_id.clone()) {
                continue;
            }
            for route in self.sends.values() {
                if route.source_channel_id == node_id {
                    queue.push_back(route.target_channel_id.clone());
                }
            }
        }
        false
    }

    fn collect_upstream_group_members(&self) -> BTreeSet<String> {
        let mut members = BTreeSet::new();
        let mut frontier = VecDeque::new();
        for solo_id in &self.solo_channels {
            if let Some(desc) = self.channels.get(solo_id)
                && desc.role == ChannelRole::GroupBus
            {
                frontier.push_back(solo_id.clone());
            }
        }
        let mut visited_buses = BTreeSet::new();
        while let Some(bus_id) = frontier.pop_front() {
            if !visited_buses.insert(bus_id.clone()) {
                continue;
            }
            for (cid, desc) in &self.channels {
                if desc.output_bus_id.as_deref() == Some(bus_id.as_str())
                    && !self.solo_channels.contains(cid)
                    && members.insert(cid.clone())
                    && desc.role == ChannelRole::GroupBus
                {
                    frontier.push_back(cid.clone());
                }
            }
        }
        members
    }

    fn collect_linked_fx_returns(
        &self,
        upstream_members: &BTreeSet<String>,
    ) -> (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>) {
        let mut linked_targets = BTreeSet::new();
        let mut linked_sends: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        if self.config.fx_return_link == FxReturnLinkPolicy::Disabled {
            return (linked_targets, linked_sends);
        }

        let mut queue = VecDeque::new();
        let mut expanded_sources = BTreeSet::new();
        for cid in &self.solo_channels {
            queue.push_back((cid.clone(), 0usize));
        }
        for cid in upstream_members {
            queue.push_back((cid.clone(), 0usize));
        }

        while let Some((source_id, depth)) = queue.pop_front() {
            if self.config.fx_return_link == FxReturnLinkPolicy::DirectSendsOnly && depth >= 1 {
                continue;
            }
            if !expanded_sources.insert(source_id.clone()) {
                continue;
            }
            let source_muted = self
                .channels
                .get(&source_id)
                .map(|c| c.user_muted)
                .unwrap_or(false);
            let source_explicit_solo = self.solo_channels.contains(&source_id);

            for (send_id, route) in &self.sends {
                if !route.enabled || route.source_channel_id != source_id {
                    continue;
                }
                if route.tap_point == SendTapPoint::PreFader
                    && !self.config.include_pre_fader_sends_for_fx_link
                {
                    continue;
                }
                if route.tap_point == SendTapPoint::PostFader && source_muted {
                    let mute_overridden = source_explicit_solo
                        && self.config.mute_interaction
                            == SoloMuteInteractionPolicy::SoloOverridesUserMute;
                    if !mute_overridden {
                        continue;
                    }
                }
                if !self.solo_channels.contains(&route.target_channel_id) {
                    linked_targets.insert(route.target_channel_id.clone());
                }
                linked_sends
                    .entry(route.target_channel_id.clone())
                    .or_default()
                    .insert(send_id.clone());
                if self.config.fx_return_link == FxReturnLinkPolicy::TransitiveSendGraph {
                    queue.push_back((route.target_channel_id.clone(), depth + 1));
                }
            }
        }

        (linked_targets, linked_sends)
    }

    fn collect_downstream_buses(&self, auto_fx_returns: &BTreeSet<String>) -> BTreeSet<String> {
        let mut buses = BTreeSet::new();
        let mut seeds = Vec::new();
        for cid in &self.solo_channels {
            seeds.push(cid.clone());
        }
        for cid in auto_fx_returns {
            seeds.push(cid.clone());
        }

        for seed in seeds {
            let mut visited = BTreeSet::new();
            let mut current = self
                .channels
                .get(&seed)
                .and_then(|desc| desc.output_bus_id.clone());
            while let Some(bus_id) = current {
                if !visited.insert(bus_id.clone()) {
                    break;
                }
                if !self.solo_channels.contains(&bus_id) && !auto_fx_returns.contains(&bus_id) {
                    buses.insert(bus_id.clone());
                }
                current = self
                    .channels
                    .get(&bus_id)
                    .and_then(|desc| desc.output_bus_id.clone());
            }
        }
        buses
    }

    fn record_audit(&mut self, action: SoloAuditAction, detail_zh: String) {
        let entry = SoloAuditEntry {
            sequence: self.next_audit_seq,
            action,
            detail_zh,
            active_solo_count: self.solo_channels.len(),
            fsm_state: self.fsm_state,
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push_back(entry);
        while self.audit_log.len() > self.config.max_audit_entries {
            self.audit_log.pop_front();
        }
    }
}

fn validate_gain_range(
    field: &str,
    value_db: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), MixerSoloError> {
    if !value_db.is_finite() {
        return Err(MixerSoloError::NonFiniteParameter {
            field: field.to_string(),
        });
    }
    if value_db < min_db || value_db > max_db {
        return Err(MixerSoloError::GainDbOutOfRange {
            field: field.to_string(),
            min_db: min_db as i32,
            max_db: max_db as i32,
        });
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime = fnv1a_prime();
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_str(hash: &mut u64, text: &str) {
    fnv1a_update(hash, text.as_bytes());
    fnv1a_update(hash, &[0x1f]);
}

fn fnv1a_bool(hash: &mut u64, value: bool) {
    fnv1a_update(hash, &[if value { 1 } else { 0 }]);
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_bits().to_le_bytes());
}

fn compute_routing_fingerprint(
    fsm_state: ClearSoloFsmState,
    solo_bus_mode: SoloBusMode,
    selection_mode: SoloSelectionMode,
    active_solos: &BTreeSet<String>,
    solo_defeats: &BTreeSet<String>,
    channels: &BTreeMap<String, ChannelSoloEvalState>,
    monitor_bus: &MonitorBusSummary,
) -> String {
    let mut hash = fnv1a_offset_basis();
    fnv1a_str(&mut hash, fsm_state.code_tag());
    fnv1a_str(&mut hash, solo_bus_mode.code_tag());
    fnv1a_str(&mut hash, selection_mode.code_tag());
    for cid in active_solos {
        fnv1a_str(&mut hash, cid);
    }
    for cid in solo_defeats {
        fnv1a_str(&mut hash, cid);
    }
    for (cid, state) in channels {
        fnv1a_str(&mut hash, cid);
        fnv1a_str(&mut hash, state.role.code_tag());
        fnv1a_bool(&mut hash, state.explicitly_soloed);
        fnv1a_bool(&mut hash, state.solo_defeat_active);
        fnv1a_bool(&mut hash, state.audible_on_main_mix);
        fnv1a_bool(&mut hash, state.routed_to_solo_bus);
        fnv1a_str(&mut hash, state.monitor_tap_point.code_tag());
        fnv1a_str(&mut hash, state.effective_mute_reason.code_tag());
        fnv1a_str(&mut hash, state.indicator_state.code_tag());
        for sid in &state.linked_send_ids {
            fnv1a_str(&mut hash, sid);
        }
    }
    fnv1a_bool(&mut hash, monitor_bus.active_solo_bus_monitoring);
    fnv1a_f64(&mut hash, monitor_bus.main_mix_dim_db);
    fnv1a_f64(&mut hash, monitor_bus.solo_bus_trim_db);
    fnv1a_bool(&mut hash, monitor_bus.pfl_mono_sum);
    for tap in &monitor_bus.tapped_channels {
        fnv1a_str(&mut hash, &tap.channel_id);
        fnv1a_str(&mut hash, tap.tap_point.code_tag());
        fnv1a_f64(&mut hash, tap.effective_gain_db);
        fnv1a_bool(&mut hash, tap.mono_sum);
        fnv1a_bool(&mut hash, tap.via_fx_link);
    }
    format!("mixer-solo-v1:{:016x}", hash)
}

#[allow(clippy::too_many_arguments)]
fn compute_snapshot_checksum(
    config: &MixerSoloConfig,
    channels: &BTreeMap<String, MixerChannelDescriptor>,
    sends: &BTreeMap<String, SendRoute>,
    solo_channels: &BTreeSet<String>,
    solo_defeat_channels: &BTreeSet<String>,
    recall_solo_channels: &BTreeSet<String>,
    suspended_solo_channels: &BTreeSet<String>,
    fsm_state: ClearSoloFsmState,
) -> String {
    let mut hash = fnv1a_offset_basis();
    fnv1a_str(&mut hash, config.solo_bus_mode.code_tag());
    fnv1a_str(&mut hash, config.selection_mode.code_tag());
    fnv1a_str(&mut hash, config.mute_interaction.code_tag());
    fnv1a_str(&mut hash, config.fx_return_link.code_tag());
    fnv1a_bool(&mut hash, config.auto_unmute_downstream_buses);
    fnv1a_bool(&mut hash, config.auto_unmute_upstream_group_members);
    fnv1a_bool(&mut hash, config.include_pre_fader_sends_for_fx_link);
    fnv1a_f64(&mut hash, config.monitor_bus_trim_db);
    fnv1a_f64(&mut hash, config.pfl_dim_main_mix_db);
    fnv1a_bool(&mut hash, config.pfl_mono_sum);
    fnv1a_update(&mut hash, &(config.max_audit_entries as u64).to_le_bytes());
    fnv1a_str(&mut hash, fsm_state.code_tag());

    for (cid, desc) in channels {
        fnv1a_str(&mut hash, cid);
        fnv1a_str(&mut hash, &desc.display_name);
        fnv1a_str(&mut hash, desc.role.code_tag());
        if let Some(bus_id) = desc.output_bus_id.as_ref() {
            fnv1a_str(&mut hash, bus_id);
        }
        fnv1a_bool(&mut hash, desc.user_muted);
        fnv1a_f64(&mut hash, desc.fader_db);
        fnv1a_f64(&mut hash, desc.pan);
        fnv1a_bool(&mut hash, desc.solo_defeat_locked);
    }
    for (sid, route) in sends {
        fnv1a_str(&mut hash, sid);
        fnv1a_str(&mut hash, &route.source_channel_id);
        fnv1a_str(&mut hash, &route.target_channel_id);
        fnv1a_str(&mut hash, route.tap_point.code_tag());
        fnv1a_bool(&mut hash, route.enabled);
        fnv1a_f64(&mut hash, route.send_level_db);
    }
    for cid in solo_channels {
        fnv1a_str(&mut hash, cid);
    }
    for cid in solo_defeat_channels {
        fnv1a_str(&mut hash, cid);
    }
    for cid in recall_solo_channels {
        fnv1a_str(&mut hash, cid);
    }
    for cid in suspended_solo_channels {
        fnv1a_str(&mut hash, cid);
    }
    format!("solo-snap-v1:{:016x}", hash)
}

#[cfg(test)]
mod tests;
