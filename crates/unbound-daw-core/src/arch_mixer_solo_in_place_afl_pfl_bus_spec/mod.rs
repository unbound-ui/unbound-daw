use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloMode {
    Sip,
    Pfl,
    Afl,
}

impl SoloMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SoloMode::Sip => "SIP",
            SoloMode::Pfl => "PFL",
            SoloMode::Afl => "AFL",
        }
    }

    pub fn is_listen_bus(self) -> bool {
        matches!(self, SoloMode::Pfl | SoloMode::Afl)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoloExclusivity {
    Exclusive,
    Additive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    FxReturn,
    VcaMaster,
    MasterBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorBusSource {
    MainProgram,
    PflBus,
    AflBus,
    DimmedMainWithListen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapPoint {
    PostFaderPostPan,
    PreFaderPrePan,
    PostFaderPostPanListen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainAudibilityReason {
    Normal,
    UserMuted,
    SipActive,
    SipImplicitMuted,
    SipSoloSafeKept,
    SipRoutePropagated,
    ListenBusActiveMainPass,
    ListenBusActiveMainDimmed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusArbitrationPolicy {
    pub default_mode: SoloMode,
    pub exclusivity: SoloExclusivity,
    pub allow_sip_override_in_mix: bool,
    pub priority_order: [SoloMode; 3],
    pub dim_main_db_during_listen: f64,
    pub pfl_trim_db: f64,
    pub afl_trim_db: f64,
    pub protect_solo_safe_on_sip: bool,
    pub auto_propagate_upstream_sends: bool,
    pub auto_propagate_downstream_bus: bool,
    pub cancel_listen_on_transport_record: bool,
    pub max_concurrent_solo_channels: usize,
}

impl Default for BusArbitrationPolicy {
    fn default() -> Self {
        Self {
            default_mode: SoloMode::Sip,
            exclusivity: SoloExclusivity::Additive,
            allow_sip_override_in_mix: true,
            priority_order: [SoloMode::Pfl, SoloMode::Afl, SoloMode::Sip],
            dim_main_db_during_listen: -18.0,
            pfl_trim_db: 0.0,
            afl_trim_db: 0.0,
            protect_solo_safe_on_sip: true,
            auto_propagate_upstream_sends: true,
            auto_propagate_downstream_bus: true,
            cancel_listen_on_transport_record: true,
            max_concurrent_solo_channels: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRoute {
    pub target_bus: String,
    pub pre_fader: bool,
    pub level_db: f64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSpec {
    pub id: String,
    pub kind: ChannelKind,
    pub muted: bool,
    pub solo_safe: bool,
    pub fader_db: f64,
    pub pan: f64,
    pub output_bus: Option<String>,
    pub sends: BTreeMap<String, SendRoute>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloRequest {
    pub channel_id: String,
    pub mode: SoloMode,
    pub requested_at_tick: u64,
    pub exclusive_override: Option<SoloExclusivity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoloState {
    pub mode: SoloMode,
    pub requested_at_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRoutingDecision {
    pub channel_id: String,
    pub main_audible: bool,
    pub main_reason: MainAudibilityReason,
    pub listen_bus: Option<SoloMode>,
    pub tap_point: TapPoint,
    pub effective_gain_db: f64,
    pub effective_pan: f64,
    pub is_solo_safe_protected: bool,
    pub is_implicitly_unmuted_by_route: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationAuditEntry {
    pub tick: u64,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationSnapshot {
    pub active_listen_source: MonitorBusSource,
    pub active_solo_channels: BTreeMap<String, SoloMode>,
    pub implicit_unmuted_channels: BTreeSet<String>,
    pub sip_muted_channels: BTreeSet<String>,
    pub solo_safe_protected_channels: BTreeSet<String>,
    pub main_bus_dim_db: f64,
    pub listen_bus_trim_db: f64,
    pub decisions: BTreeMap<String, ChannelRoutingDecision>,
    pub audit_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SoloArbitrationError {
    InvalidChannelId,
    DuplicateChannel(String),
    ChannelNotFound(String),
    InvalidOutputBus { channel_id: String, bus_id: String },
    InvalidSendTarget { channel_id: String, bus_id: String },
    InvalidParameter { name: String, detail: String },
    MasterBusSoloForbidden(String),
    VcaSipConflict(String),
    RecordModeBlocksListen(SoloMode),
    SoloLimitExceeded { limit: usize, current: usize },
    CycleDetected(String),
    DuplicatePriorityMode(SoloMode),
}

impl fmt::Display for SoloArbitrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoloArbitrationError::InvalidChannelId => {
                write!(f, "通道标识不能为空或包含首尾空白字符")
            }
            SoloArbitrationError::DuplicateChannel(id) => {
                write!(f, "通道标识重复注册：{id}")
            }
            SoloArbitrationError::ChannelNotFound(id) => {
                write!(f, "未找到指定通道：{id}")
            }
            SoloArbitrationError::InvalidOutputBus { channel_id, bus_id } => {
                write!(f, "通道 {channel_id} 的输出母线无效或不存在：{bus_id}")
            }
            SoloArbitrationError::InvalidSendTarget { channel_id, bus_id } => {
                write!(f, "通道 {channel_id} 的发送目标母线无效或不存在：{bus_id}")
            }
            SoloArbitrationError::InvalidParameter { name, detail } => {
                write!(f, "参数 {name} 无效：{detail}")
            }
            SoloArbitrationError::MasterBusSoloForbidden(id) => {
                write!(f, "主母线 {id} 不允许直接进入独奏或监听模式")
            }
            SoloArbitrationError::VcaSipConflict(id) => {
                write!(f, "压控放大主控通道 {id} 在当前策略下不支持就地独奏")
            }
            SoloArbitrationError::RecordModeBlocksListen(mode) => {
                write!(f, "录音状态下禁止激活 {} 监听母线", mode.as_str())
            }
            SoloArbitrationError::SoloLimitExceeded { limit, current } => {
                write!(f, "并发独奏通道数量超限：当前 {current}，上限 {limit}")
            }
            SoloArbitrationError::CycleDetected(id) => {
                write!(f, "混音路由存在环路，涉及通道：{id}")
            }
            SoloArbitrationError::DuplicatePriorityMode(mode) => {
                write!(f, "仲裁优先级列表中存在重复模式：{}", mode.as_str())
            }
        }
    }
}

impl std::error::Error for SoloArbitrationError {}

pub fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn db_to_linear(db: f64) -> Result<f64, SoloArbitrationError> {
    if !db.is_finite() {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("db"),
            detail: String::from("分贝值必须为有限浮点数"),
        });
    }
    if db <= -120.0 {
        return Ok(0.0);
    }
    Ok(normalize_f64(10.0_f64.powf(db / 20.0)))
}

pub fn linear_to_db(linear: f64) -> Result<f64, SoloArbitrationError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("linear"),
            detail: String::from("线性增益必须为非负有限浮点数"),
        });
    }
    if linear <= 1e-6 {
        return Ok(-120.0);
    }
    Ok(normalize_f64(20.0 * linear.log10()))
}

pub fn validate_policy(policy: &BusArbitrationPolicy) -> Result<(), SoloArbitrationError> {
    let mut seen = BTreeSet::new();
    for mode in policy.priority_order {
        if !seen.insert(mode) {
            return Err(SoloArbitrationError::DuplicatePriorityMode(mode));
        }
    }
    if !policy.dim_main_db_during_listen.is_finite()
        || !(-60.0..=0.0).contains(&policy.dim_main_db_during_listen)
    {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("dim_main_db_during_listen"),
            detail: String::from("监听压低衰减必须位于 [-60.0, 0.0] dB"),
        });
    }
    if !policy.pfl_trim_db.is_finite() || !(-24.0..=24.0).contains(&policy.pfl_trim_db) {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("pfl_trim_db"),
            detail: String::from("推前监听微调必须位于 [-24.0, 24.0] dB"),
        });
    }
    if !policy.afl_trim_db.is_finite() || !(-24.0..=24.0).contains(&policy.afl_trim_db) {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("afl_trim_db"),
            detail: String::from("推后监听微调必须位于 [-24.0, 24.0] dB"),
        });
    }
    if policy.max_concurrent_solo_channels == 0 {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("max_concurrent_solo_channels"),
            detail: String::from("并发独奏上限必须大于 0"),
        });
    }
    Ok(())
}

fn validate_channel_id(id: &str) -> Result<(), SoloArbitrationError> {
    if id.is_empty() || id.trim() != id {
        return Err(SoloArbitrationError::InvalidChannelId);
    }
    Ok(())
}

fn validate_channel_spec(channel: &ChannelSpec) -> Result<(), SoloArbitrationError> {
    validate_channel_id(&channel.id)?;
    if !channel.fader_db.is_finite() || !(-120.0..=12.0).contains(&channel.fader_db) {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("fader_db"),
            detail: String::from("推子电平必须位于 [-120.0, 12.0] dB"),
        });
    }
    if !channel.pan.is_finite() || !(-1.0..=1.0).contains(&channel.pan) {
        return Err(SoloArbitrationError::InvalidParameter {
            name: String::from("pan"),
            detail: String::from("声像位置必须位于 [-1.0, 1.0]"),
        });
    }
    for (send_key, route) in &channel.sends {
        if send_key.is_empty() || route.target_bus.is_empty() {
            return Err(SoloArbitrationError::InvalidParameter {
                name: String::from("sends"),
                detail: String::from("发送标识与目标母线不能为空"),
            });
        }
        if !route.level_db.is_finite() || !(-120.0..=12.0).contains(&route.level_db) {
            return Err(SoloArbitrationError::InvalidParameter {
                name: String::from("send.level_db"),
                detail: String::from("发送电平必须位于 [-120.0, 12.0] dB"),
            });
        }
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

pub struct SoloBusArbiter {
    policy: BusArbitrationPolicy,
    channels: BTreeMap<String, ChannelSpec>,
    solo_states: BTreeMap<String, SoloState>,
    transport_recording: bool,
    audit: Vec<ArbitrationAuditEntry>,
}

impl SoloBusArbiter {
    pub fn new(policy: BusArbitrationPolicy) -> Result<Self, SoloArbitrationError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            channels: BTreeMap::new(),
            solo_states: BTreeMap::new(),
            transport_recording: false,
            audit: Vec::new(),
        })
    }

    pub fn default_arbiter() -> Self {
        Self {
            policy: BusArbitrationPolicy::default(),
            channels: BTreeMap::new(),
            solo_states: BTreeMap::new(),
            transport_recording: false,
            audit: Vec::new(),
        }
    }

    pub fn policy(&self) -> &BusArbitrationPolicy {
        &self.policy
    }

    pub fn audit_log(&self) -> &[ArbitrationAuditEntry] {
        &self.audit
    }

    pub fn is_transport_recording(&self) -> bool {
        self.transport_recording
    }

    pub fn register_channel(&mut self, channel: ChannelSpec) -> Result<(), SoloArbitrationError> {
        validate_channel_spec(&channel)?;
        if self.channels.contains_key(&channel.id) {
            return Err(SoloArbitrationError::DuplicateChannel(channel.id));
        }
        self.channels.insert(channel.id.clone(), channel);
        self.validate_routing_graph()?;
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        channel_id: &str,
        muted: bool,
        tick: u64,
    ) -> Result<(), SoloArbitrationError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| SoloArbitrationError::ChannelNotFound(channel_id.to_owned()))?;
        ch.muted = muted;
        self.record_audit(tick, "设置静音", format!("{channel_id} -> {muted}"));
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        channel_id: &str,
        solo_safe: bool,
        tick: u64,
    ) -> Result<(), SoloArbitrationError> {
        let ch = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| SoloArbitrationError::ChannelNotFound(channel_id.to_owned()))?;
        ch.solo_safe = solo_safe;
        self.record_audit(tick, "设置独奏保护", format!("{channel_id} -> {solo_safe}"));
        Ok(())
    }

    pub fn set_transport_recording(&mut self, recording: bool, tick: u64) -> Vec<String> {
        self.transport_recording = recording;
        let mut cancelled = Vec::new();
        if recording && self.policy.cancel_listen_on_transport_record {
            let targets: Vec<String> = self
                .solo_states
                .iter()
                .filter(|(_, state)| state.mode.is_listen_bus())
                .map(|(id, _)| id.clone())
                .collect();
            for id in targets {
                self.solo_states.remove(&id);
                cancelled.push(id);
            }
            if !cancelled.is_empty() {
                self.record_audit(
                    tick,
                    "录音撤销监听",
                    format!("已撤销 {} 个监听通道", cancelled.len()),
                );
            }
        }
        cancelled
    }

    pub fn request_solo(
        &mut self,
        request: SoloRequest,
    ) -> Result<ArbitrationSnapshot, SoloArbitrationError> {
        let channel = self
            .channels
            .get(&request.channel_id)
            .ok_or_else(|| SoloArbitrationError::ChannelNotFound(request.channel_id.clone()))?;
        if channel.kind == ChannelKind::MasterBus {
            return Err(SoloArbitrationError::MasterBusSoloForbidden(
                request.channel_id,
            ));
        }
        if channel.kind == ChannelKind::VcaMaster
            && request.mode == SoloMode::Sip
            && !self.policy.allow_sip_override_in_mix
        {
            return Err(SoloArbitrationError::VcaSipConflict(request.channel_id));
        }
        if self.transport_recording
            && self.policy.cancel_listen_on_transport_record
            && request.mode.is_listen_bus()
        {
            return Err(SoloArbitrationError::RecordModeBlocksListen(request.mode));
        }
        let exclusivity = request
            .exclusive_override
            .unwrap_or(self.policy.exclusivity);
        let replacing_existing = self.solo_states.contains_key(&request.channel_id);
        if exclusivity == SoloExclusivity::Exclusive {
            self.solo_states.clear();
        } else if !replacing_existing
            && self.solo_states.len() >= self.policy.max_concurrent_solo_channels
        {
            return Err(SoloArbitrationError::SoloLimitExceeded {
                limit: self.policy.max_concurrent_solo_channels,
                current: self.solo_states.len(),
            });
        }
        self.solo_states.insert(
            request.channel_id.clone(),
            SoloState {
                mode: request.mode,
                requested_at_tick: request.requested_at_tick,
            },
        );
        self.record_audit(
            request.requested_at_tick,
            "激活独奏",
            format!("{} ({})", request.channel_id, request.mode.as_str()),
        );
        self.evaluate()
    }

    pub fn release_solo(
        &mut self,
        channel_id: &str,
        tick: u64,
    ) -> Result<ArbitrationSnapshot, SoloArbitrationError> {
        if !self.channels.contains_key(channel_id) {
            return Err(SoloArbitrationError::ChannelNotFound(channel_id.to_owned()));
        }
        let removed = self.solo_states.remove(channel_id);
        if let Some(state) = removed {
            self.record_audit(
                tick,
                "释放独奏",
                format!("{channel_id} ({})", state.mode.as_str()),
            );
        }
        self.evaluate()
    }

    pub fn clear_all_solo(&mut self, tick: u64) -> ArbitrationSnapshot {
        let count = self.solo_states.len();
        self.solo_states.clear();
        if count > 0 {
            self.record_audit(tick, "清空独奏", format!("已清空 {count} 个通道"));
        }
        self.evaluate_unchecked()
    }

    pub fn evaluate(&self) -> Result<ArbitrationSnapshot, SoloArbitrationError> {
        self.validate_routing_graph()?;
        Ok(self.evaluate_unchecked())
    }

    fn validate_routing_graph(&self) -> Result<(), SoloArbitrationError> {
        for channel in self.channels.values() {
            if let Some(bus_id) = &channel.output_bus {
                if let Some(target) = self.channels.get(bus_id) {
                    if !matches!(
                        target.kind,
                        ChannelKind::GroupBus | ChannelKind::FxReturn | ChannelKind::MasterBus
                    ) {
                        return Err(SoloArbitrationError::InvalidOutputBus {
                            channel_id: channel.id.clone(),
                            bus_id: bus_id.clone(),
                        });
                    }
                }
            }
            for route in channel.sends.values() {
                if let Some(target) = self.channels.get(&route.target_bus) {
                    if !matches!(
                        target.kind,
                        ChannelKind::GroupBus | ChannelKind::FxReturn | ChannelKind::MasterBus
                    ) {
                        return Err(SoloArbitrationError::InvalidSendTarget {
                            channel_id: channel.id.clone(),
                            bus_id: route.target_bus.clone(),
                        });
                    }
                }
            }
        }
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        for id in self.channels.keys() {
            self.detect_cycle(id, &mut visiting, &mut visited)?;
        }
        Ok(())
    }

    fn detect_cycle(
        &self,
        node_id: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> Result<(), SoloArbitrationError> {
        if visited.contains(node_id) {
            return Ok(());
        }
        if !visiting.insert(node_id.to_owned()) {
            return Err(SoloArbitrationError::CycleDetected(node_id.to_owned()));
        }
        if let Some(channel) = self.channels.get(node_id) {
            if let Some(out_id) = &channel.output_bus
                && self.channels.contains_key(out_id)
            {
                self.detect_cycle(out_id, visiting, visited)?;
            }
            for route in channel.sends.values() {
                if self.channels.contains_key(&route.target_bus) {
                    self.detect_cycle(&route.target_bus, visiting, visited)?;
                }
            }
        }
        visiting.remove(node_id);
        visited.insert(node_id.to_owned());
        Ok(())
    }

    fn evaluate_unchecked(&self) -> ArbitrationSnapshot {
        let mut sip_set = BTreeSet::new();
        let mut pfl_set = BTreeSet::new();
        let mut afl_set = BTreeSet::new();
        let mut active_solo_channels = BTreeMap::new();

        for (id, state) in &self.solo_states {
            active_solo_channels.insert(id.clone(), state.mode);
            match state.mode {
                SoloMode::Sip => {
                    sip_set.insert(id.clone());
                }
                SoloMode::Pfl => {
                    pfl_set.insert(id.clone());
                }
                SoloMode::Afl => {
                    afl_set.insert(id.clone());
                }
            }
        }

        let has_sip = !sip_set.is_empty();
        let has_pfl = !pfl_set.is_empty();
        let has_afl = !afl_set.is_empty();

        let winning_mode = self.pick_winning_mode(has_sip, has_pfl, has_afl);
        let (active_listen_source, listen_bus_trim_db, main_bus_dim_db) = match winning_mode {
            Some(SoloMode::Pfl) => {
                let dim = normalize_f64(self.policy.dim_main_db_during_listen);
                let src = if dim < 0.0 {
                    MonitorBusSource::DimmedMainWithListen
                } else {
                    MonitorBusSource::PflBus
                };
                (src, normalize_f64(self.policy.pfl_trim_db), dim)
            }
            Some(SoloMode::Afl) => {
                let dim = normalize_f64(self.policy.dim_main_db_during_listen);
                let src = if dim < 0.0 {
                    MonitorBusSource::DimmedMainWithListen
                } else {
                    MonitorBusSource::AflBus
                };
                (src, normalize_f64(self.policy.afl_trim_db), dim)
            }
            Some(SoloMode::Sip) | None => (MonitorBusSource::MainProgram, 0.0, 0.0),
        };

        let listen_active = has_pfl || has_afl;
        let implicit_unmuted_channels = self.compute_sip_propagated_channels(&sip_set);
        let mut sip_muted_channels = BTreeSet::new();
        let mut solo_safe_protected_channels = BTreeSet::new();
        let mut decisions = BTreeMap::new();

        for (id, channel) in &self.channels {
            let solo_mode = active_solo_channels.get(id).copied();
            let is_propagated = implicit_unmuted_channels.contains(id);
            let is_solo_safe = self.policy.protect_solo_safe_on_sip && channel.solo_safe;

            let (main_audible, main_reason, is_solo_safe_protected) = if channel.muted {
                (false, MainAudibilityReason::UserMuted, false)
            } else if has_sip {
                if solo_mode == Some(SoloMode::Sip) {
                    (true, MainAudibilityReason::SipActive, false)
                } else if is_propagated {
                    (true, MainAudibilityReason::SipRoutePropagated, false)
                } else if is_solo_safe {
                    solo_safe_protected_channels.insert(id.clone());
                    (true, MainAudibilityReason::SipSoloSafeKept, true)
                } else if channel.kind == ChannelKind::MasterBus {
                    (true, MainAudibilityReason::Normal, false)
                } else {
                    sip_muted_channels.insert(id.clone());
                    (false, MainAudibilityReason::SipImplicitMuted, false)
                }
            } else if listen_active {
                if main_bus_dim_db < 0.0 {
                    (true, MainAudibilityReason::ListenBusActiveMainDimmed, false)
                } else {
                    (true, MainAudibilityReason::ListenBusActiveMainPass, false)
                }
            } else {
                (true, MainAudibilityReason::Normal, false)
            };

            let (listen_bus, tap_point, effective_gain_db, effective_pan) = match solo_mode {
                Some(SoloMode::Pfl) => (
                    Some(SoloMode::Pfl),
                    TapPoint::PreFaderPrePan,
                    normalize_f64(self.policy.pfl_trim_db),
                    0.0,
                ),
                Some(SoloMode::Afl) => (
                    Some(SoloMode::Afl),
                    TapPoint::PostFaderPostPanListen,
                    normalize_f64(channel.fader_db + self.policy.afl_trim_db),
                    normalize_f64(channel.pan),
                ),
                Some(SoloMode::Sip) | None => (
                    None,
                    TapPoint::PostFaderPostPan,
                    normalize_f64(channel.fader_db),
                    normalize_f64(channel.pan),
                ),
            };

            decisions.insert(
                id.clone(),
                ChannelRoutingDecision {
                    channel_id: id.clone(),
                    main_audible,
                    main_reason,
                    listen_bus,
                    tap_point,
                    effective_gain_db,
                    effective_pan,
                    is_solo_safe_protected,
                    is_implicitly_unmuted_by_route: is_propagated,
                },
            );
        }

        let audit_fingerprint = self.compute_fingerprint(
            active_listen_source,
            &active_solo_channels,
            &implicit_unmuted_channels,
            &sip_muted_channels,
            &solo_safe_protected_channels,
            main_bus_dim_db,
            listen_bus_trim_db,
        );

        ArbitrationSnapshot {
            active_listen_source,
            active_solo_channels,
            implicit_unmuted_channels,
            sip_muted_channels,
            solo_safe_protected_channels,
            main_bus_dim_db,
            listen_bus_trim_db,
            decisions,
            audit_fingerprint,
        }
    }

    fn pick_winning_mode(&self, has_sip: bool, has_pfl: bool, has_afl: bool) -> Option<SoloMode> {
        for mode in self.policy.priority_order {
            match mode {
                SoloMode::Pfl if has_pfl => return Some(SoloMode::Pfl),
                SoloMode::Afl if has_afl => return Some(SoloMode::Afl),
                SoloMode::Sip if has_sip => return Some(SoloMode::Sip),
                _ => {}
            }
        }
        None
    }

    fn compute_sip_propagated_channels(&self, sip_set: &BTreeSet<String>) -> BTreeSet<String> {
        let mut propagated = BTreeSet::new();
        if sip_set.is_empty() {
            return propagated;
        }

        if self.policy.auto_propagate_downstream_bus {
            let mut stack: Vec<String> = sip_set.iter().cloned().collect();
            while let Some(current) = stack.pop() {
                if let Some(ch) = self.channels.get(&current) {
                    if let Some(out_bus) = &ch.output_bus {
                        if !sip_set.contains(out_bus)
                            && self.channels.contains_key(out_bus)
                            && propagated.insert(out_bus.clone())
                        {
                            stack.push(out_bus.clone());
                        }
                    }
                    for route in ch.sends.values() {
                        if !route.muted
                            && !sip_set.contains(&route.target_bus)
                            && self.channels.contains_key(&route.target_bus)
                            && propagated.insert(route.target_bus.clone())
                        {
                            stack.push(route.target_bus.clone());
                        }
                    }
                }
            }
        }

        if self.policy.auto_propagate_upstream_sends {
            let mut stack: Vec<String> = sip_set.iter().cloned().collect();
            let mut seen = sip_set.clone();
            while let Some(target_bus) = stack.pop() {
                for ch in self.channels.values() {
                    let feeds_target = ch.output_bus.as_deref() == Some(target_bus.as_str())
                        || ch
                            .sends
                            .values()
                            .any(|route| !route.muted && route.target_bus == target_bus);
                    if feeds_target && seen.insert(ch.id.clone()) {
                        propagated.insert(ch.id.clone());
                        stack.push(ch.id.clone());
                    }
                }
            }
        }

        propagated
    }

    fn compute_fingerprint(
        &self,
        source: MonitorBusSource,
        active_solo: &BTreeMap<String, SoloMode>,
        propagated: &BTreeSet<String>,
        sip_muted: &BTreeSet<String>,
        safe_kept: &BTreeSet<String>,
        dim_db: f64,
        trim_db: f64,
    ) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let src_tag: u8 = match source {
            MonitorBusSource::MainProgram => 1,
            MonitorBusSource::PflBus => 2,
            MonitorBusSource::AflBus => 3,
            MonitorBusSource::DimmedMainWithListen => 4,
        };
        fnv1a_update(&mut hash, &[src_tag]);
        fnv1a_update(&mut hash, &dim_db.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &trim_db.to_bits().to_le_bytes());
        for (id, mode) in active_solo {
            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, mode.as_str().as_bytes());
        }
        for id in propagated {
            fnv1a_update(&mut hash, b"P:");
            fnv1a_update(&mut hash, id.as_bytes());
        }
        for id in sip_muted {
            fnv1a_update(&mut hash, b"M:");
            fnv1a_update(&mut hash, id.as_bytes());
        }
        for id in safe_kept {
            fnv1a_update(&mut hash, b"S:");
            fnv1a_update(&mut hash, id.as_bytes());
        }
        hash
    }

    fn record_audit(&mut self, tick: u64, action: &str, detail: String) {
        self.audit.push(ArbitrationAuditEntry {
            tick,
            action: action.to_owned(),
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
