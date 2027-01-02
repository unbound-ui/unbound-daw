use core::f64::consts::FRAC_PI_4;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ChannelId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BusId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SendId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SoloGroupId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxFxReturn,
    VcaMaster,
    MasterBus,
    ControlRoomMonitor,
    CueTalkbackBus,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SoloMode {
    SoloInPlace,
    Pfl,
    Afl,
    DestructiveSolo,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SoloDefeatPolicy {
    None,
    ExplicitSafe,
    AutoSafeReturn,
    AutoSafeUpstreamAndDownstream,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SoloPriorityMode {
    Additive,
    Exclusive,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ListenBusTapPoint {
    PreFaderPrePan,
    PostFaderPostPan,
    PostInsertPreFader,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DimTriggerMode {
    Never,
    DimMainOnListenBusActive,
    ReplaceMainOnListenBusActive,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelMuteReason {
    Audible,
    ManualMute,
    SoloInPlaceMuted,
    VcaCascadeMute,
    UpstreamBlocked,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SendTapMode {
    PreFader,
    PostFader,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AuditCode {
    SoloActiveOnMutedChannel,
    ListenBusWithoutDestination,
    SoloSafeReturnWithoutActiveSend,
    ExcessiveListenGain,
    MixedSipAndListenBusModes,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MatrixPolicyConfig {
    pub default_solo_mode: SoloMode,
    pub priority_mode: SoloPriorityMode,
    pub listen_dim_mode: DimTriggerMode,
    pub listen_dim_attenuation_db: f64,
    pub listen_bus_trim_db: f64,
    pub pfl_mono_sum: bool,
    pub afl_preserve_pan: bool,
    pub auto_safe_fx_returns: bool,
    pub auto_unmute_soloed_channel: bool,
    pub propagate_solo_to_vca_members: bool,
    pub max_channels: usize,
    pub max_sends: usize,
    pub max_listen_buses: usize,
}

impl MatrixPolicyConfig {
    pub fn studio_sip_default() -> Self {
        Self {
            default_solo_mode: SoloMode::SoloInPlace,
            priority_mode: SoloPriorityMode::Additive,
            listen_dim_mode: DimTriggerMode::DimMainOnListenBusActive,
            listen_dim_attenuation_db: -20.0,
            listen_bus_trim_db: 0.0,
            pfl_mono_sum: true,
            afl_preserve_pan: true,
            auto_safe_fx_returns: true,
            auto_unmute_soloed_channel: true,
            propagate_solo_to_vca_members: true,
            max_channels: 512,
            max_sends: 2048,
            max_listen_buses: 32,
        }
    }

    pub fn broadcast_pfl_console() -> Self {
        Self {
            default_solo_mode: SoloMode::Pfl,
            priority_mode: SoloPriorityMode::Exclusive,
            listen_dim_mode: DimTriggerMode::DimMainOnListenBusActive,
            listen_dim_attenuation_db: -18.0,
            listen_bus_trim_db: 0.0,
            pfl_mono_sum: true,
            afl_preserve_pan: true,
            auto_safe_fx_returns: true,
            auto_unmute_soloed_channel: false,
            propagate_solo_to_vca_members: false,
            max_channels: 512,
            max_sends: 2048,
            max_listen_buses: 32,
        }
    }

    pub fn mastering_afl_console() -> Self {
        Self {
            default_solo_mode: SoloMode::Afl,
            priority_mode: SoloPriorityMode::Additive,
            listen_dim_mode: DimTriggerMode::ReplaceMainOnListenBusActive,
            listen_dim_attenuation_db: -60.0,
            listen_bus_trim_db: 0.0,
            pfl_mono_sum: false,
            afl_preserve_pan: true,
            auto_safe_fx_returns: true,
            auto_unmute_soloed_channel: true,
            propagate_solo_to_vca_members: true,
            max_channels: 256,
            max_sends: 1024,
            max_listen_buses: 16,
        }
    }

    pub fn validate(&self) -> Result<(), MixerSoloMatrixError> {
        if !self.listen_dim_attenuation_db.is_finite()
            || self.listen_dim_attenuation_db < -60.0
            || self.listen_dim_attenuation_db > 0.0
        {
            return Err(MixerSoloMatrixError::InvalidConfig {
                detail: String::from("监听衰减量必须为有限数值且位于 -60.0 至 0.0 分贝之间"),
            });
        }
        if !self.listen_bus_trim_db.is_finite()
            || self.listen_bus_trim_db < -24.0
            || self.listen_bus_trim_db > 12.0
        {
            return Err(MixerSoloMatrixError::InvalidConfig {
                detail: String::from("监听总线微调增益必须为有限数值且位于 -24.0 至 12.0 分贝之间"),
            });
        }
        if self.max_channels == 0 || self.max_channels > 4096 {
            return Err(MixerSoloMatrixError::InvalidConfig {
                detail: String::from("通道容量上限必须位于 1 至 4096 之间"),
            });
        }
        if self.max_sends == 0 || self.max_sends > 16384 {
            return Err(MixerSoloMatrixError::InvalidConfig {
                detail: String::from("发送路由容量上限必须位于 1 至 16384 之间"),
            });
        }
        if self.max_listen_buses == 0 || self.max_listen_buses > 128 {
            return Err(MixerSoloMatrixError::InvalidConfig {
                detail: String::from("监听总线容量上限必须位于 1 至 128 之间"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MixerChannelSpec {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub output_bus: Option<ChannelId>,
    pub vca_master: Option<ChannelId>,
    pub solo_group: Option<SoloGroupId>,
    pub fader_db: f64,
    pub pan: f64,
    pub manual_mute: bool,
    pub solo_active: bool,
    pub solo_mode_override: Option<SoloMode>,
    pub defeat_policy: SoloDefeatPolicy,
    pub phase_invert: bool,
}

impl MixerChannelSpec {
    pub fn new(id: ChannelId, name: &str, kind: ChannelKind) -> Self {
        Self {
            id,
            name: String::from(name),
            kind,
            output_bus: None,
            vca_master: None,
            solo_group: None,
            fader_db: 0.0,
            pan: 0.0,
            manual_mute: false,
            solo_active: false,
            solo_mode_override: None,
            defeat_policy: SoloDefeatPolicy::None,
            phase_invert: false,
        }
    }

    pub fn validate(&self) -> Result<(), MixerSoloMatrixError> {
        if self.name.trim().is_empty() {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("通道名称"),
                reason: String::from("通道名称不能为空白"),
            });
        }
        if !self.fader_db.is_finite() || self.fader_db < -144.0 || self.fader_db > 12.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("推子电平"),
                reason: String::from("推子电平必须为有限数值且位于 -144.0 至 12.0 分贝之间"),
            });
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("声像位置"),
                reason: String::from("声像位置必须为有限数值且位于 -1.0 至 1.0 之间"),
            });
        }
        if self.output_bus == Some(self.id) {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: self.id,
                target: self.id,
                reason: String::from("通道主输出不能指向自身"),
            });
        }
        if self.vca_master == Some(self.id) {
            return Err(MixerSoloMatrixError::InvalidVcaBinding {
                channel: self.id,
                vca: self.id,
                reason: String::from("通道不能将自身绑定为压控主控"),
            });
        }
        if matches!(
            self.kind,
            ChannelKind::MasterBus | ChannelKind::ControlRoomMonitor
        ) && self.output_bus.is_some()
        {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: self.id,
                target: match self.output_bus {
                    Some(t) => t,
                    None => self.id,
                },
                reason: String::from("主输出总线或控制室监听总线不允许配置上游输出目标"),
            });
        }
        if self.kind == ChannelKind::VcaMaster && self.output_bus.is_some() {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: self.id,
                target: match self.output_bus {
                    Some(t) => t,
                    None => self.id,
                },
                reason: String::from("压控主控不承载音频流，不允许设置音频输出目标"),
            });
        }
        if self.kind == ChannelKind::ControlRoomMonitor && self.solo_active {
            return Err(MixerSoloMatrixError::SoloOperationDenied {
                channel: self.id,
                reason: String::from("控制室监听总线不允许开启独奏状态"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct AuxSendSpec {
    pub id: SendId,
    pub source: ChannelId,
    pub target: ChannelId,
    pub tap_mode: SendTapMode,
    pub level_db: f64,
    pub enabled: bool,
    pub follow_source_solo_mute: bool,
}

impl AuxSendSpec {
    pub fn validate(&self) -> Result<(), MixerSoloMatrixError> {
        if self.source == self.target {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: self.source,
                target: self.target,
                reason: String::from("辅助发送的源通道与目标通道不能相同"),
            });
        }
        if !self.level_db.is_finite() || self.level_db < -144.0 || self.level_db > 12.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("发送电平"),
                reason: String::from("发送电平必须为有限数值且位于 -144.0 至 12.0 分贝之间"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ListenBusDestination {
    pub bus_id: BusId,
    pub name: String,
    pub accepts_pfl: bool,
    pub accepts_afl: bool,
    pub trim_db: f64,
    pub mono_folddown: bool,
    pub enabled: bool,
}

impl ListenBusDestination {
    pub fn validate(&self) -> Result<(), MixerSoloMatrixError> {
        if self.name.trim().is_empty() {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("监听总线名称"),
                reason: String::from("监听总线名称不能为空白"),
            });
        }
        if !self.trim_db.is_finite() || self.trim_db < -24.0 || self.trim_db > 12.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("监听总线微调"),
                reason: String::from("监听总线微调增益必须为有限数值且位于 -24.0 至 12.0 分贝之间"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MixerSoloMatrixError {
    InvalidConfig {
        detail: String,
    },
    DuplicateChannel(ChannelId),
    ChannelNotFound(ChannelId),
    DuplicateSend(SendId),
    SendNotFound(SendId),
    DuplicateListenBus(BusId),
    ListenBusNotFound(BusId),
    ChannelCapacityExceeded {
        limit: usize,
    },
    SendCapacityExceeded {
        limit: usize,
    },
    ListenBusCapacityExceeded {
        limit: usize,
    },
    InvalidRouteTarget {
        source: ChannelId,
        target: ChannelId,
        reason: String,
    },
    RoutingCycleDetected {
        path: Vec<ChannelId>,
    },
    InvalidVcaBinding {
        channel: ChannelId,
        vca: ChannelId,
        reason: String,
    },
    InvalidParameter {
        field: String,
        reason: String,
    },
    SoloOperationDenied {
        channel: ChannelId,
        reason: String,
    },
    SnapshotMismatch {
        reason: String,
    },
}

impl MixerSoloMatrixError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig { detail } => format!("矩阵策略配置无效：{}", detail),
            Self::DuplicateChannel(id) => format!("通道编号 {} 已存在，不允许重复注册", id.0),
            Self::ChannelNotFound(id) => format!("未找到编号为 {} 的调音台通道", id.0),
            Self::DuplicateSend(id) => format!("发送编号 {} 已存在，不允许重复注册", id.0),
            Self::SendNotFound(id) => format!("未找到编号为 {} 的辅助发送路由", id.0),
            Self::DuplicateListenBus(id) => format!("监听总线编号 {} 已存在，不允许重复注册", id.0),
            Self::ListenBusNotFound(id) => format!("未找到编号为 {} 的监听总线目标", id.0),
            Self::ChannelCapacityExceeded { limit } => {
                format!("调音台通道数量已达到配置上限 {}", limit)
            }
            Self::SendCapacityExceeded { limit } => {
                format!("辅助发送数量已达到配置上限 {}", limit)
            }
            Self::ListenBusCapacityExceeded { limit } => {
                format!("监听总线数量已达到配置上限 {}", limit)
            }
            Self::InvalidRouteTarget {
                source,
                target,
                reason,
            } => format!(
                "通道 {} 指向通道 {} 的路由无效：{}",
                source.0, target.0, reason
            ),
            Self::RoutingCycleDetected { path } => {
                let mut labels = Vec::with_capacity(path.len());
                for cid in path {
                    labels.push(format!("通道{}", cid.0));
                }
                format!("检测到调音台路由闭环：{}", labels.join(" -> "))
            }
            Self::InvalidVcaBinding {
                channel,
                vca,
                reason,
            } => format!("通道 {} 绑定压控主控 {} 失败：{}", channel.0, vca.0, reason),
            Self::InvalidParameter { field, reason } => {
                format!("参数「{}」无效：{}", field, reason)
            }
            Self::SoloOperationDenied { channel, reason } => {
                format!("通道 {} 的独奏操作被拒绝：{}", channel.0, reason)
            }
            Self::SnapshotMismatch { reason } => format!("矩阵求值快照校验失败：{}", reason),
        }
    }
}

impl fmt::Display for MixerSoloMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MixerSoloMatrixError {}

#[derive(Clone, PartialEq, Debug)]
pub struct ChannelEvalResult {
    pub channel_id: ChannelId,
    pub kind: ChannelKind,
    pub effective_solo_active: bool,
    pub effective_solo_mode: Option<SoloMode>,
    pub solo_safe_effective: bool,
    pub main_mix_audible: bool,
    pub mute_reason: ChannelMuteReason,
    pub effective_fader_db: f64,
    pub main_mix_gain_linear: f64,
    pub main_pan_left_gain: f64,
    pub main_pan_right_gain: f64,
    pub listen_bus_tap: Option<ListenBusTapPoint>,
    pub listen_bus_gain_linear: f64,
    pub listen_pan_left_gain: f64,
    pub listen_pan_right_gain: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct SendEvalResult {
    pub send_id: SendId,
    pub source: ChannelId,
    pub target: ChannelId,
    pub audible: bool,
    pub effective_gain_linear: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MatrixCrosspoint {
    pub source_channel: ChannelId,
    pub destination_bus: BusId,
    pub tap_point: ListenBusTapPoint,
    pub left_gain: f64,
    pub right_gain: f64,
    pub mono_summed: bool,
    pub phase_inverted: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ControlRoomFeedState {
    pub main_program_gain_linear: f64,
    pub main_program_dimmed: bool,
    pub main_program_replaced: bool,
    pub listen_bus_active: bool,
    pub active_pfl_count: usize,
    pub active_afl_count: usize,
    pub active_sip_count: usize,
    pub solo_in_place_engaged: bool,
    pub control_room_dim_db: f64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MatrixAuditFinding {
    pub code: AuditCode,
    pub channel_id: Option<ChannelId>,
    pub detail_zh: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MatrixEvaluationSnapshot {
    pub channels: BTreeMap<ChannelId, ChannelEvalResult>,
    pub sends: BTreeMap<SendId, SendEvalResult>,
    pub listen_crosspoints: Vec<MatrixCrosspoint>,
    pub control_room: ControlRoomFeedState,
    pub sip_protected_channels: BTreeSet<ChannelId>,
    pub audit_findings: Vec<MatrixAuditFinding>,
    pub fingerprint: u64,
}

#[derive(Clone, Debug)]
pub struct MixerSoloMatrixEngine {
    config: MatrixPolicyConfig,
    channels: BTreeMap<ChannelId, MixerChannelSpec>,
    sends: BTreeMap<SendId, AuxSendSpec>,
    listen_buses: BTreeMap<BusId, ListenBusDestination>,
}

impl MixerSoloMatrixEngine {
    pub fn new(config: MatrixPolicyConfig) -> Result<Self, MixerSoloMatrixError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            listen_buses: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &MatrixPolicyConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: MatrixPolicyConfig,
    ) -> Result<(), MixerSoloMatrixError> {
        config.validate()?;
        if self.channels.len() > config.max_channels {
            return Err(MixerSoloMatrixError::ChannelCapacityExceeded {
                limit: config.max_channels,
            });
        }
        if self.sends.len() > config.max_sends {
            return Err(MixerSoloMatrixError::SendCapacityExceeded {
                limit: config.max_sends,
            });
        }
        if self.listen_buses.len() > config.max_listen_buses {
            return Err(MixerSoloMatrixError::ListenBusCapacityExceeded {
                limit: config.max_listen_buses,
            });
        }
        self.config = config;
        Ok(())
    }

    pub fn channel(&self, id: ChannelId) -> Option<&MixerChannelSpec> {
        self.channels.get(&id)
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn send_count(&self) -> usize {
        self.sends.len()
    }

    pub fn listen_bus_count(&self) -> usize {
        self.listen_buses.len()
    }

    pub fn add_channel(&mut self, spec: MixerChannelSpec) -> Result<(), MixerSoloMatrixError> {
        spec.validate()?;
        if self.channels.contains_key(&spec.id) {
            return Err(MixerSoloMatrixError::DuplicateChannel(spec.id));
        }
        if self.channels.len() >= self.config.max_channels {
            return Err(MixerSoloMatrixError::ChannelCapacityExceeded {
                limit: self.config.max_channels,
            });
        }
        if let Some(target_id) = spec.output_bus {
            let target = self
                .channels
                .get(&target_id)
                .ok_or(MixerSoloMatrixError::ChannelNotFound(target_id))?;
            validate_output_target_kind(spec.id, target)?;
        }
        if let Some(vca_id) = spec.vca_master {
            let vca = self
                .channels
                .get(&vca_id)
                .ok_or(MixerSoloMatrixError::ChannelNotFound(vca_id))?;
            validate_vca_binding(&spec, vca)?;
        }
        let cid = spec.id;
        self.channels.insert(cid, spec);
        if let Err(err) = self.verify_acyclic() {
            self.channels.remove(&cid);
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_channel(&mut self, id: ChannelId) -> Result<(), MixerSoloMatrixError> {
        if !self.channels.contains_key(&id) {
            return Err(MixerSoloMatrixError::ChannelNotFound(id));
        }
        self.channels.remove(&id);
        let orphan_sends: Vec<SendId> = self
            .sends
            .iter()
            .filter(|(_, s)| s.source == id || s.target == id)
            .map(|(sid, _)| *sid)
            .collect();
        for sid in orphan_sends {
            self.sends.remove(&sid);
        }
        for ch in self.channels.values_mut() {
            if ch.output_bus == Some(id) {
                ch.output_bus = None;
            }
            if ch.vca_master == Some(id) {
                ch.vca_master = None;
            }
        }
        Ok(())
    }

    pub fn add_send(&mut self, spec: AuxSendSpec) -> Result<(), MixerSoloMatrixError> {
        spec.validate()?;
        if self.sends.contains_key(&spec.id) {
            return Err(MixerSoloMatrixError::DuplicateSend(spec.id));
        }
        if self.sends.len() >= self.config.max_sends {
            return Err(MixerSoloMatrixError::SendCapacityExceeded {
                limit: self.config.max_sends,
            });
        }
        let source = self
            .channels
            .get(&spec.source)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(spec.source))?;
        let target = self
            .channels
            .get(&spec.target)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(spec.target))?;
        if source.kind == ChannelKind::VcaMaster || source.kind == ChannelKind::ControlRoomMonitor {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: spec.source,
                target: spec.target,
                reason: String::from("压控主控或控制室监听总线不能作为辅助发送源"),
            });
        }
        if !matches!(
            target.kind,
            ChannelKind::AuxFxReturn
                | ChannelKind::GroupBus
                | ChannelKind::CueTalkbackBus
                | ChannelKind::MasterBus
        ) {
            return Err(MixerSoloMatrixError::InvalidRouteTarget {
                source: spec.source,
                target: spec.target,
                reason: String::from("辅助发送目标必须为效果返回、编组总线、返听总线或主输出总线"),
            });
        }
        let sid = spec.id;
        self.sends.insert(sid, spec);
        if let Err(err) = self.verify_acyclic() {
            self.sends.remove(&sid);
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_send(&mut self, id: SendId) -> Result<(), MixerSoloMatrixError> {
        if self.sends.remove(&id).is_none() {
            return Err(MixerSoloMatrixError::SendNotFound(id));
        }
        Ok(())
    }

    pub fn add_listen_bus(
        &mut self,
        dest: ListenBusDestination,
    ) -> Result<(), MixerSoloMatrixError> {
        dest.validate()?;
        if self.listen_buses.contains_key(&dest.bus_id) {
            return Err(MixerSoloMatrixError::DuplicateListenBus(dest.bus_id));
        }
        if self.listen_buses.len() >= self.config.max_listen_buses {
            return Err(MixerSoloMatrixError::ListenBusCapacityExceeded {
                limit: self.config.max_listen_buses,
            });
        }
        self.listen_buses.insert(dest.bus_id, dest);
        Ok(())
    }

    pub fn remove_listen_bus(&mut self, id: BusId) -> Result<(), MixerSoloMatrixError> {
        if self.listen_buses.remove(&id).is_none() {
            return Err(MixerSoloMatrixError::ListenBusNotFound(id));
        }
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        id: ChannelId,
        active: bool,
    ) -> Result<(), MixerSoloMatrixError> {
        let (kind, mode_override) = match self.channels.get(&id) {
            Some(ch) => (ch.kind, ch.solo_mode_override),
            None => return Err(MixerSoloMatrixError::ChannelNotFound(id)),
        };
        if kind == ChannelKind::ControlRoomMonitor && active {
            return Err(MixerSoloMatrixError::SoloOperationDenied {
                channel: id,
                reason: String::from("控制室监听总线禁止激活独奏"),
            });
        }
        let effective_mode = match mode_override {
            Some(m) => m,
            None => self.config.default_solo_mode,
        };
        if active
            && (self.config.priority_mode == SoloPriorityMode::Exclusive
                || effective_mode == SoloMode::DestructiveSolo)
        {
            for ch in self.channels.values_mut() {
                ch.solo_active = false;
            }
        }
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.solo_active = active;
        }
        Ok(())
    }

    pub fn clear_all_solos(&mut self) -> usize {
        let mut cleared = 0usize;
        for ch in self.channels.values_mut() {
            if ch.solo_active {
                ch.solo_active = false;
                cleared += 1;
            }
        }
        cleared
    }

    pub fn set_solo_defeat(
        &mut self,
        id: ChannelId,
        policy: SoloDefeatPolicy,
    ) -> Result<(), MixerSoloMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(id))?;
        ch.defeat_policy = policy;
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        id: ChannelId,
        muted: bool,
    ) -> Result<(), MixerSoloMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(id))?;
        ch.manual_mute = muted;
        Ok(())
    }

    pub fn set_channel_fader_pan(
        &mut self,
        id: ChannelId,
        fader_db: f64,
        pan: f64,
    ) -> Result<(), MixerSoloMatrixError> {
        if !fader_db.is_finite() || fader_db < -144.0 || fader_db > 12.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("推子电平"),
                reason: String::from("推子电平必须为有限数值且位于 -144.0 至 12.0 分贝之间"),
            });
        }
        if !pan.is_finite() || pan < -1.0 || pan > 1.0 {
            return Err(MixerSoloMatrixError::InvalidParameter {
                field: String::from("声像位置"),
                reason: String::from("声像位置必须为有限数值且位于 -1.0 至 1.0 之间"),
            });
        }
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(id))?;
        ch.fader_db = fader_db;
        ch.pan = pan;
        Ok(())
    }

    pub fn set_channel_solo_mode_override(
        &mut self,
        id: ChannelId,
        mode: Option<SoloMode>,
    ) -> Result<(), MixerSoloMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(MixerSoloMatrixError::ChannelNotFound(id))?;
        ch.solo_mode_override = mode;
        Ok(())
    }

    pub fn evaluate(&self) -> Result<MatrixEvaluationSnapshot, MixerSoloMatrixError> {
        self.verify_acyclic()?;

        let mut direct_soloed = BTreeSet::new();
        let mut soloed_groups = BTreeSet::new();
        for (cid, ch) in &self.channels {
            if ch.solo_active && ch.kind != ChannelKind::ControlRoomMonitor {
                direct_soloed.insert(*cid);
                if let Some(gid) = ch.solo_group {
                    soloed_groups.insert(gid);
                }
            }
        }

        let mut effective_solo_set = direct_soloed.clone();
        for (cid, ch) in &self.channels {
            if ch.kind == ChannelKind::ControlRoomMonitor {
                continue;
            }
            if let Some(gid) = ch.solo_group
                && soloed_groups.contains(&gid)
            {
                effective_solo_set.insert(*cid);
            }
            if self.config.propagate_solo_to_vca_members
                && let Some(vca_id) = ch.vca_master
                && direct_soloed.contains(&vca_id)
            {
                effective_solo_set.insert(*cid);
            }
        }

        let mut sip_soloed = BTreeSet::new();
        let mut pfl_soloed = BTreeSet::new();
        let mut afl_soloed = BTreeSet::new();
        let mut solo_modes = BTreeMap::new();

        for cid in &effective_solo_set {
            if let Some(ch) = self.channels.get(cid) {
                let mode = match ch.solo_mode_override {
                    Some(m) => m,
                    None => self.config.default_solo_mode,
                };
                solo_modes.insert(*cid, mode);
                if ch.kind == ChannelKind::VcaMaster {
                    continue;
                }
                match mode {
                    SoloMode::SoloInPlace | SoloMode::DestructiveSolo => {
                        sip_soloed.insert(*cid);
                    }
                    SoloMode::Pfl => {
                        pfl_soloed.insert(*cid);
                    }
                    SoloMode::Afl => {
                        afl_soloed.insert(*cid);
                    }
                }
            }
        }

        let sip_engaged = !sip_soloed.is_empty();
        let sip_protected = self.compute_sip_protected_channels(&sip_soloed, sip_engaged);

        let mut channel_results = BTreeMap::new();
        let mut listen_crosspoints = Vec::new();
        let mut audit_findings = Vec::new();

        if sip_engaged && (!pfl_soloed.is_empty() || !afl_soloed.is_empty()) {
            audit_findings.push(MatrixAuditFinding {
                code: AuditCode::MixedSipAndListenBusModes,
                channel_id: None,
                detail_zh: String::from(
                    "当前同时存在就地独奏通道与独立监听总线通道，请注意主输出与控制室电平差异",
                ),
            });
        }

        let listen_bus_active = !pfl_soloed.is_empty() || !afl_soloed.is_empty();
        let has_pfl_dest = self
            .listen_buses
            .values()
            .any(|b| b.enabled && b.accepts_pfl);
        let has_afl_dest = self
            .listen_buses
            .values()
            .any(|b| b.enabled && b.accepts_afl);

        if !pfl_soloed.is_empty() && !has_pfl_dest {
            audit_findings.push(MatrixAuditFinding {
                code: AuditCode::ListenBusWithoutDestination,
                channel_id: None,
                detail_zh: String::from(
                    "已激活推子前监听独奏，但未启用任何可接收推子前信号的监听总线",
                ),
            });
        }
        if !afl_soloed.is_empty() && !has_afl_dest {
            audit_findings.push(MatrixAuditFinding {
                code: AuditCode::ListenBusWithoutDestination,
                channel_id: None,
                detail_zh: String::from(
                    "已激活推子后监听独奏，但未启用任何可接收推子后信号的监听总线",
                ),
            });
        }

        let mut active_send_targets = BTreeSet::new();
        for send in self.sends.values() {
            if send.enabled {
                active_send_targets.insert(send.target);
            }
        }

        for (cid, ch) in &self.channels {
            let eff_solo = effective_solo_set.contains(cid);
            let eff_mode = solo_modes.get(cid).copied();
            let vca_muted = match ch.vca_master {
                Some(vca_id) => match self.channels.get(&vca_id) {
                    Some(vca) => vca.manual_mute,
                    None => false,
                },
                None => false,
            };
            let vca_offset_db = match ch.vca_master {
                Some(vca_id) => match self.channels.get(&vca_id) {
                    Some(vca) => vca.fader_db,
                    None => 0.0,
                },
                None => 0.0,
            };
            let eff_fader_db = clamp_f64(ch.fader_db + vca_offset_db, -144.0, 12.0);

            if eff_solo && ch.manual_mute {
                audit_findings.push(MatrixAuditFinding {
                    code: AuditCode::SoloActiveOnMutedChannel,
                    channel_id: Some(*cid),
                    detail_zh: format!("通道 {} 同时处于手动静音与独奏状态", cid.0),
                });
            }

            if ch.kind == ChannelKind::AuxFxReturn
                && matches!(
                    ch.defeat_policy,
                    SoloDefeatPolicy::ExplicitSafe | SoloDefeatPolicy::AutoSafeReturn
                )
                && !active_send_targets.contains(cid)
            {
                audit_findings.push(MatrixAuditFinding {
                    code: AuditCode::SoloSafeReturnWithoutActiveSend,
                    channel_id: Some(*cid),
                    detail_zh: format!(
                        "效果返回通道 {} 已启用独奏免疫，但当前没有任何启用的辅助发送馈入",
                        cid.0
                    ),
                });
            }

            let solo_safe_effective = is_channel_solo_safe(ch, &self.config)
                || (sip_engaged && sip_protected.contains(cid) && !sip_soloed.contains(cid));

            let mute_reason = if ch.kind == ChannelKind::VcaMaster {
                if ch.manual_mute {
                    ChannelMuteReason::ManualMute
                } else {
                    ChannelMuteReason::Audible
                }
            } else if ch.manual_mute && !(eff_solo && self.config.auto_unmute_soloed_channel) {
                ChannelMuteReason::ManualMute
            } else if vca_muted && !(eff_solo && self.config.auto_unmute_soloed_channel) {
                ChannelMuteReason::VcaCascadeMute
            } else if sip_engaged && !sip_protected.contains(cid) {
                ChannelMuteReason::SoloInPlaceMuted
            } else {
                ChannelMuteReason::Audible
            };

            let main_mix_audible = mute_reason == ChannelMuteReason::Audible;
            let phase_sign = if ch.phase_invert { -1.0 } else { 1.0 };
            let raw_main_gain = if main_mix_audible && ch.kind != ChannelKind::VcaMaster {
                db_to_linear(eff_fader_db) * phase_sign
            } else {
                0.0
            };
            let (pan_l, pan_r) = constant_power_pan(ch.pan);
            let main_pan_left = raw_main_gain * pan_l;
            let main_pan_right = raw_main_gain * pan_r;

            let mut listen_tap = None;
            let mut listen_gain_linear = 0.0;
            let mut listen_l = 0.0;
            let mut listen_r = 0.0;

            if pfl_soloed.contains(cid) {
                let tap = ListenBusTapPoint::PreFaderPrePan;
                let base_gain = db_to_linear(self.config.listen_bus_trim_db) * phase_sign;
                let (l_g, r_g) = if self.config.pfl_mono_sum {
                    let mono = base_gain * mono_folddown_factor();
                    (mono, mono)
                } else {
                    (base_gain, base_gain)
                };
                listen_tap = Some(tap);
                listen_gain_linear = base_gain;
                listen_l = l_g;
                listen_r = r_g;

                for dest in self.listen_buses.values() {
                    if !dest.enabled || !dest.accepts_pfl {
                        continue;
                    }
                    let dest_gain = base_gain * db_to_linear(dest.trim_db);
                    if dest_gain.abs() > 4.0 {
                        audit_findings.push(MatrixAuditFinding {
                            code: AuditCode::ExcessiveListenGain,
                            channel_id: Some(*cid),
                            detail_zh: format!(
                                "通道 {} 路由至监听总线 {} 的推子前监听增益超过安全阈值",
                                cid.0, dest.bus_id.0
                            ),
                        });
                    }
                    let mono = self.config.pfl_mono_sum || dest.mono_folddown;
                    let (cl, cr) = if mono {
                        let m = dest_gain * mono_folddown_factor();
                        (m, m)
                    } else {
                        (dest_gain, dest_gain)
                    };
                    listen_crosspoints.push(MatrixCrosspoint {
                        source_channel: *cid,
                        destination_bus: dest.bus_id,
                        tap_point: tap,
                        left_gain: clean_zero(cl),
                        right_gain: clean_zero(cr),
                        mono_summed: mono,
                        phase_inverted: ch.phase_invert,
                    });
                }
            } else if afl_soloed.contains(cid) {
                let tap = ListenBusTapPoint::PostFaderPostPan;
                let base_gain = db_to_linear(eff_fader_db)
                    * db_to_linear(self.config.listen_bus_trim_db)
                    * phase_sign;
                let (l_g, r_g) = if self.config.afl_preserve_pan {
                    (base_gain * pan_l, base_gain * pan_r)
                } else {
                    let mono = base_gain * mono_folddown_factor();
                    (mono, mono)
                };
                listen_tap = Some(tap);
                listen_gain_linear = base_gain;
                listen_l = l_g;
                listen_r = r_g;

                for dest in self.listen_buses.values() {
                    if !dest.enabled || !dest.accepts_afl {
                        continue;
                    }
                    let dest_gain = base_gain * db_to_linear(dest.trim_db);
                    if dest_gain.abs() > 4.0 {
                        audit_findings.push(MatrixAuditFinding {
                            code: AuditCode::ExcessiveListenGain,
                            channel_id: Some(*cid),
                            detail_zh: format!(
                                "通道 {} 路由至监听总线 {} 的推子后监听增益超过安全阈值",
                                cid.0, dest.bus_id.0
                            ),
                        });
                    }
                    let mono = dest.mono_folddown || !self.config.afl_preserve_pan;
                    let (cl, cr) = if mono {
                        let m = dest_gain * mono_folddown_factor();
                        (m, m)
                    } else {
                        (dest_gain * pan_l, dest_gain * pan_r)
                    };
                    listen_crosspoints.push(MatrixCrosspoint {
                        source_channel: *cid,
                        destination_bus: dest.bus_id,
                        tap_point: tap,
                        left_gain: clean_zero(cl),
                        right_gain: clean_zero(cr),
                        mono_summed: mono,
                        phase_inverted: ch.phase_invert,
                    });
                }
            }

            channel_results.insert(
                *cid,
                ChannelEvalResult {
                    channel_id: *cid,
                    kind: ch.kind,
                    effective_solo_active: eff_solo,
                    effective_solo_mode: eff_mode,
                    solo_safe_effective,
                    main_mix_audible,
                    mute_reason,
                    effective_fader_db: clean_zero(eff_fader_db),
                    main_mix_gain_linear: clean_zero(raw_main_gain),
                    main_pan_left_gain: clean_zero(main_pan_left),
                    main_pan_right_gain: clean_zero(main_pan_right),
                    listen_bus_tap: listen_tap,
                    listen_bus_gain_linear: clean_zero(listen_gain_linear),
                    listen_pan_left_gain: clean_zero(listen_l),
                    listen_pan_right_gain: clean_zero(listen_r),
                },
            );
        }

        let mut send_results = BTreeMap::new();
        for (sid, send) in &self.sends {
            let source_eval = channel_results.get(&send.source);
            let target_eval = channel_results.get(&send.target);
            let (audible, eff_gain) = match (source_eval, target_eval) {
                (Some(src), Some(dst)) if send.enabled => {
                    let blocked_by_source_mute = match src.mute_reason {
                        ChannelMuteReason::ManualMute | ChannelMuteReason::VcaCascadeMute => true,
                        ChannelMuteReason::SoloInPlaceMuted => send.follow_source_solo_mute,
                        ChannelMuteReason::UpstreamBlocked => true,
                        ChannelMuteReason::Audible => false,
                    };
                    let blocked_by_target = !dst.main_mix_audible;
                    if blocked_by_source_mute || blocked_by_target {
                        (false, 0.0)
                    } else {
                        let send_lin = db_to_linear(send.level_db);
                        let gain = match send.tap_mode {
                            SendTapMode::PreFader => send_lin,
                            SendTapMode::PostFader => send_lin * src.main_mix_gain_linear.abs(),
                        };
                        (gain > 0.0, clean_zero(gain))
                    }
                }
                _ => (false, 0.0),
            };
            send_results.insert(
                *sid,
                SendEvalResult {
                    send_id: *sid,
                    source: send.source,
                    target: send.target,
                    audible,
                    effective_gain_linear: eff_gain,
                },
            );
        }

        let (cr_main_gain, cr_dimmed, cr_replaced, cr_dim_db) = if listen_bus_active {
            match self.config.listen_dim_mode {
                DimTriggerMode::Never => (1.0, false, false, 0.0),
                DimTriggerMode::DimMainOnListenBusActive => (
                    db_to_linear(self.config.listen_dim_attenuation_db),
                    true,
                    false,
                    self.config.listen_dim_attenuation_db,
                ),
                DimTriggerMode::ReplaceMainOnListenBusActive => (0.0, false, true, -144.0),
            }
        } else {
            (1.0, false, false, 0.0)
        };

        let control_room = ControlRoomFeedState {
            main_program_gain_linear: clean_zero(cr_main_gain),
            main_program_dimmed: cr_dimmed,
            main_program_replaced: cr_replaced,
            listen_bus_active,
            active_pfl_count: pfl_soloed.len(),
            active_afl_count: afl_soloed.len(),
            active_sip_count: sip_soloed.len(),
            solo_in_place_engaged: sip_engaged,
            control_room_dim_db: clean_zero(cr_dim_db),
        };

        let fingerprint = compute_snapshot_fingerprint(
            &channel_results,
            &send_results,
            &listen_crosspoints,
            &control_room,
            &sip_protected,
            &audit_findings,
        );

        Ok(MatrixEvaluationSnapshot {
            channels: channel_results,
            sends: send_results,
            listen_crosspoints,
            control_room,
            sip_protected_channels: sip_protected,
            audit_findings,
            fingerprint,
        })
    }

    pub fn verify_snapshot(
        &self,
        snapshot: &MatrixEvaluationSnapshot,
    ) -> Result<(), MixerSoloMatrixError> {
        let recomputed = self.evaluate()?;
        if recomputed.fingerprint != snapshot.fingerprint {
            return Err(MixerSoloMatrixError::SnapshotMismatch {
                reason: String::from("快照指纹与当前调音台矩阵状态不一致"),
            });
        }
        if recomputed.channels != snapshot.channels
            || recomputed.sends != snapshot.sends
            || recomputed.listen_crosspoints != snapshot.listen_crosspoints
            || recomputed.control_room != snapshot.control_room
        {
            return Err(MixerSoloMatrixError::SnapshotMismatch {
                reason: String::from("快照内容与重算结果存在结构性偏差"),
            });
        }
        Ok(())
    }

    fn compute_sip_protected_channels(
        &self,
        sip_soloed: &BTreeSet<ChannelId>,
        sip_engaged: bool,
    ) -> BTreeSet<ChannelId> {
        let mut protected = BTreeSet::new();
        if !sip_engaged {
            return protected;
        }

        for cid in sip_soloed {
            protected.insert(*cid);
        }

        for (cid, ch) in &self.channels {
            if ch.defeat_policy == SoloDefeatPolicy::ExplicitSafe
                || matches!(
                    ch.kind,
                    ChannelKind::MasterBus | ChannelKind::ControlRoomMonitor
                )
            {
                protected.insert(*cid);
            }
        }

        let mut upstream_seeds = BTreeSet::new();
        for cid in sip_soloed {
            if let Some(ch) = self.channels.get(cid)
                && (ch.kind == ChannelKind::GroupBus
                    || ch.defeat_policy == SoloDefeatPolicy::AutoSafeUpstreamAndDownstream)
            {
                upstream_seeds.insert(*cid);
            }
        }

        let mut queue: Vec<ChannelId> = upstream_seeds.iter().copied().collect();
        let mut visited_up = upstream_seeds;
        while let Some(target_id) = queue.pop() {
            for (src_id, src_ch) in &self.channels {
                if src_ch.output_bus == Some(target_id) && visited_up.insert(*src_id) {
                    protected.insert(*src_id);
                    queue.push(*src_id);
                }
            }
        }

        let mut changed = true;
        while changed {
            changed = false;
            let current: Vec<ChannelId> = protected.iter().copied().collect();
            for cid in &current {
                let mut cursor = self.channels.get(cid).and_then(|c| c.output_bus);
                let mut hop_guard = 0usize;
                while let Some(next_id) = cursor {
                    if hop_guard > self.channels.len() {
                        break;
                    }
                    hop_guard += 1;
                    if protected.insert(next_id) {
                        changed = true;
                    }
                    cursor = self.channels.get(&next_id).and_then(|c| c.output_bus);
                }
            }

            for send in self.sends.values() {
                if !send.enabled {
                    continue;
                }
                if !protected.contains(&send.source) {
                    continue;
                }
                if let Some(dst_ch) = self.channels.get(&send.target) {
                    let allow_return_safe = dst_ch.defeat_policy
                        == SoloDefeatPolicy::AutoSafeReturn
                        || dst_ch.defeat_policy == SoloDefeatPolicy::AutoSafeUpstreamAndDownstream
                        || (self.config.auto_safe_fx_returns
                            && dst_ch.kind == ChannelKind::AuxFxReturn);
                    if allow_return_safe && protected.insert(send.target) {
                        changed = true;
                    }
                }
            }
        }

        protected
    }

    fn verify_acyclic(&self) -> Result<(), MixerSoloMatrixError> {
        let mut adj: BTreeMap<ChannelId, BTreeSet<ChannelId>> = BTreeMap::new();
        for (cid, ch) in &self.channels {
            let entry = adj.entry(*cid).or_default();
            if let Some(out) = ch.output_bus {
                entry.insert(out);
            }
        }
        for send in self.sends.values() {
            adj.entry(send.source).or_default().insert(send.target);
        }

        let mut color: BTreeMap<ChannelId, u8> = BTreeMap::new();
        let mut parent: BTreeMap<ChannelId, ChannelId> = BTreeMap::new();

        for start in self.channels.keys() {
            if match color.get(start) {
                Some(&c) => c,
                None => 0,
            } != 0
            {
                continue;
            }
            let mut stack: Vec<(ChannelId, Vec<ChannelId>, usize)> = Vec::new();
            color.insert(*start, 1);
            let neighbors: Vec<ChannelId> = match adj.get(start) {
                Some(set) => set.iter().copied().collect(),
                None => Vec::new(),
            };
            stack.push((*start, neighbors, 0));

            while let Some((node, neighs, idx)) = stack.last_mut() {
                let current_node = *node;
                if *idx < neighs.len() {
                    let next = neighs[*idx];
                    *idx += 1;
                    let next_color = match color.get(&next) {
                        Some(&c) => c,
                        None => 0,
                    };
                    if next_color == 1 {
                        let mut cycle = vec![next];
                        let mut cur = current_node;
                        while cur != next {
                            cycle.push(cur);
                            match parent.get(&cur) {
                                Some(p) => cur = *p,
                                None => break,
                            }
                        }
                        cycle.push(next);
                        cycle.reverse();
                        return Err(MixerSoloMatrixError::RoutingCycleDetected { path: cycle });
                    }
                    if next_color == 0 {
                        color.insert(next, 1);
                        parent.insert(next, current_node);
                        let next_neighs: Vec<ChannelId> = match adj.get(&next) {
                            Some(set) => set.iter().copied().collect(),
                            None => Vec::new(),
                        };
                        stack.push((next, next_neighs, 0));
                    }
                } else {
                    color.insert(current_node, 2);
                    stack.pop();
                }
            }
        }
        Ok(())
    }
}

fn validate_output_target_kind(
    source: ChannelId,
    target: &MixerChannelSpec,
) -> Result<(), MixerSoloMatrixError> {
    if !matches!(
        target.kind,
        ChannelKind::GroupBus | ChannelKind::MasterBus | ChannelKind::CueTalkbackBus
    ) {
        return Err(MixerSoloMatrixError::InvalidRouteTarget {
            source,
            target: target.id,
            reason: String::from("通道主输出只能路由至编组总线、返听总线或主输出总线"),
        });
    }
    Ok(())
}

fn validate_vca_binding(
    spec: &MixerChannelSpec,
    vca: &MixerChannelSpec,
) -> Result<(), MixerSoloMatrixError> {
    if vca.kind != ChannelKind::VcaMaster {
        return Err(MixerSoloMatrixError::InvalidVcaBinding {
            channel: spec.id,
            vca: vca.id,
            reason: String::from("绑定目标不是压控主控类型通道"),
        });
    }
    if matches!(
        spec.kind,
        ChannelKind::MasterBus | ChannelKind::ControlRoomMonitor | ChannelKind::VcaMaster
    ) {
        return Err(MixerSoloMatrixError::InvalidVcaBinding {
            channel: spec.id,
            vca: vca.id,
            reason: String::from("主输出总线、控制室总线或压控主控本身不允许隶属于压控主控"),
        });
    }
    Ok(())
}

fn is_channel_solo_safe(ch: &MixerChannelSpec, config: &MatrixPolicyConfig) -> bool {
    match ch.defeat_policy {
        SoloDefeatPolicy::ExplicitSafe => true,
        SoloDefeatPolicy::AutoSafeReturn => true,
        SoloDefeatPolicy::AutoSafeUpstreamAndDownstream => true,
        SoloDefeatPolicy::None => {
            matches!(
                ch.kind,
                ChannelKind::MasterBus | ChannelKind::ControlRoomMonitor
            ) || (config.auto_safe_fx_returns && ch.kind == ChannelKind::AuxFxReturn)
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -144.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn constant_power_pan(pan: f64) -> (f64, f64) {
    let clamped = clamp_f64(pan, -1.0, 1.0);
    let angle = (clamped + 1.0) * FRAC_PI_4;
    (clean_zero(angle.cos()), clean_zero(angle.sin()))
}

fn mono_folddown_factor() -> f64 {
    core::f64::consts::FRAC_1_SQRT_2
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn clean_zero(v: f64) -> f64 {
    if v.abs() < 1.0e-12 { 0.0 } else { v }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn fnv1a_f64(hash: &mut u64, val: f64) {
    let normalized = clean_zero(val);
    let quantized = (normalized * 1_000_000.0).round() as i64;
    fnv1a_update(hash, &quantized.to_le_bytes());
}

fn compute_snapshot_fingerprint(
    channels: &BTreeMap<ChannelId, ChannelEvalResult>,
    sends: &BTreeMap<SendId, SendEvalResult>,
    crosspoints: &[MatrixCrosspoint],
    control_room: &ControlRoomFeedState,
    sip_protected: &BTreeSet<ChannelId>,
    audit_findings: &[MatrixAuditFinding],
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (cid, res) in channels {
        fnv1a_update(&mut hash, &cid.0.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(res.effective_solo_active)]);
        fnv1a_update(&mut hash, &[u8::from(res.solo_safe_effective)]);
        fnv1a_update(&mut hash, &[u8::from(res.main_mix_audible)]);
        fnv1a_update(&mut hash, &[res.mute_reason as u8]);
        fnv1a_f64(&mut hash, res.main_mix_gain_linear);
        fnv1a_f64(&mut hash, res.main_pan_left_gain);
        fnv1a_f64(&mut hash, res.main_pan_right_gain);
        fnv1a_f64(&mut hash, res.listen_bus_gain_linear);
        fnv1a_f64(&mut hash, res.listen_pan_left_gain);
        fnv1a_f64(&mut hash, res.listen_pan_right_gain);
    }
    for (sid, sres) in sends {
        fnv1a_update(&mut hash, &sid.0.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(sres.audible)]);
        fnv1a_f64(&mut hash, sres.effective_gain_linear);
    }
    for cp in crosspoints {
        fnv1a_update(&mut hash, &cp.source_channel.0.to_le_bytes());
        fnv1a_update(&mut hash, &cp.destination_bus.0.to_le_bytes());
        fnv1a_update(&mut hash, &[cp.tap_point as u8]);
        fnv1a_f64(&mut hash, cp.left_gain);
        fnv1a_f64(&mut hash, cp.right_gain);
        fnv1a_update(&mut hash, &[u8::from(cp.mono_summed)]);
        fnv1a_update(&mut hash, &[u8::from(cp.phase_inverted)]);
    }
    fnv1a_f64(&mut hash, control_room.main_program_gain_linear);
    fnv1a_update(&mut hash, &[u8::from(control_room.main_program_dimmed)]);
    fnv1a_update(&mut hash, &[u8::from(control_room.main_program_replaced)]);
    fnv1a_update(&mut hash, &[u8::from(control_room.listen_bus_active)]);
    fnv1a_update(
        &mut hash,
        &(control_room.active_pfl_count as u64).to_le_bytes(),
    );
    fnv1a_update(
        &mut hash,
        &(control_room.active_afl_count as u64).to_le_bytes(),
    );
    fnv1a_update(
        &mut hash,
        &(control_room.active_sip_count as u64).to_le_bytes(),
    );
    for cid in sip_protected {
        fnv1a_update(&mut hash, &cid.0.to_le_bytes());
    }
    for finding in audit_findings {
        fnv1a_update(&mut hash, &[finding.code as u8]);
        if let Some(cid) = finding.channel_id {
            fnv1a_update(&mut hash, &cid.0.to_le_bytes());
        }
    }
    hash
}

#[cfg(test)]
mod tests;
