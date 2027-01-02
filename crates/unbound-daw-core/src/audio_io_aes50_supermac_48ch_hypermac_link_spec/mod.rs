use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_SUPERMAC_CHANNELS_48K: u16 = 48;
const MAX_SUPERMAC_CHANNELS_96K: u16 = 24;
const MAX_HYPERMAC_CHANNELS_48K: u16 = 192;
const MAX_HYPERMAC_CHANNELS_96K: u16 = 96;
const MAX_CABLE_LENGTH_CAT5E_M: u16 = 100;
const MAX_AUX_DATA_BPS: u32 = 5_000_000;
const MAX_NOMINAL_LATENCY_SUPERMAC_SAMPLES: u32 = 3;
const MAX_NOMINAL_LATENCY_HYPERMAC_SAMPLES: u32 = 6;
const JITTER_LOCKED_LIMIT_NS: u32 = 250;
const JITTER_HOLDOVER_LIMIT_NS: u32 = 1_000;
const CRC_DEGRADED_THRESHOLD: u64 = 10;
const CRC_FAILED_THRESHOLD: u64 = 100;
const FRAME_DROP_DEGRADED_THRESHOLD: u64 = 5;
const FRAME_DROP_FAILED_THRESHOLD: u64 = 50;
const CLOCK_SLIP_DEGRADED_THRESHOLD: u32 = 1;
const CLOCK_SLIP_FAULT_THRESHOLD: u32 = 4;
const CABLE_PROPAGATION_NS_PER_METER: f64 = 5.0;
const MAX_VLAN_TAG: u16 = 4094;
const REDUNDANT_SWITCHOVER_BUDGET_US: f64 = 150.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkMode {
    SuperMac,
    HyperMac,
}

impl LinkMode {
    pub fn max_channels_for_rate(self, rate: SampleRateProfile) -> u16 {
        match (self, rate) {
            (Self::SuperMac, SampleRateProfile::Rate44k1 | SampleRateProfile::Rate48k) => {
                MAX_SUPERMAC_CHANNELS_48K
            }
            (Self::SuperMac, SampleRateProfile::Rate88k2 | SampleRateProfile::Rate96k) => {
                MAX_SUPERMAC_CHANNELS_96K
            }
            (Self::HyperMac, SampleRateProfile::Rate44k1 | SampleRateProfile::Rate48k) => {
                MAX_HYPERMAC_CHANNELS_48K
            }
            (Self::HyperMac, SampleRateProfile::Rate88k2 | SampleRateProfile::Rate96k) => {
                MAX_HYPERMAC_CHANNELS_96K
            }
        }
    }

    pub fn required_speed(self) -> EthernetSpeed {
        match self {
            Self::SuperMac => EthernetSpeed::Link100Mbps,
            Self::HyperMac => EthernetSpeed::Link1Gbps,
        }
    }

    pub fn max_nominal_latency_samples(self) -> u32 {
        match self {
            Self::SuperMac => MAX_NOMINAL_LATENCY_SUPERMAC_SAMPLES,
            Self::HyperMac => MAX_NOMINAL_LATENCY_HYPERMAC_SAMPLES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateProfile {
    Rate44k1,
    Rate48k,
    Rate88k2,
    Rate96k,
}

impl SampleRateProfile {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate44k1 => 44_100,
            Self::Rate48k => 48_000,
            Self::Rate88k2 => 88_200,
            Self::Rate96k => 96_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockRole {
    Master,
    Slave,
    ExternalWordClock,
    InternalHoldover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSyncState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortId {
    PrimaryA,
    RedundantB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EthernetSpeed {
    Link100Mbps,
    Link1Gbps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkHealth {
    Down,
    Initializing,
    Healthy,
    Degraded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedundancyMode {
    Single,
    MirroredFailover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverReason {
    None,
    LinkLoss,
    ExcessiveCrcErrors,
    FrameDropExceeded,
    ClockSlip,
    JitterExceeded,
    ManualSwitchover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelDirection {
    Transmit,
    Receive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyLinkName(String),
    InvalidChannelCount(String),
    InvalidCableLength(String),
    InvalidPortSpeed(String),
    InvalidAuxDataSpec(String),
    InvalidLatencyBudget(String),
    ChannelOutOfRange(String),
    ChannelConflict(String),
    ChannelNotFound(String),
    PortNotFound(String),
    DuplicatePort(String),
    InvalidClockTransition(String),
    NoHealthyBackup(String),
    LinkNotOperational(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLinkName(msg) => write!(f, "链路名称无效：{}", msg),
            Self::InvalidChannelCount(msg) => write!(f, "通道数量超出协议规范：{}", msg),
            Self::InvalidCableLength(msg) => write!(f, "网线长度超出物理上限：{}", msg),
            Self::InvalidPortSpeed(msg) => write!(f, "以太网速率不满足协议要求：{}", msg),
            Self::InvalidAuxDataSpec(msg) => write!(f, "辅助数据通道配置无效：{}", msg),
            Self::InvalidLatencyBudget(msg) => write!(f, "标称延迟超出协议预算：{}", msg),
            Self::ChannelOutOfRange(msg) => write!(f, "通道编号越界：{}", msg),
            Self::ChannelConflict(msg) => write!(f, "通道映射冲突：{}", msg),
            Self::ChannelNotFound(msg) => write!(f, "未找到目标通道映射：{}", msg),
            Self::PortNotFound(msg) => write!(f, "未找到指定物理端口：{}", msg),
            Self::DuplicatePort(msg) => write!(f, "存在重复端口定义：{}", msg),
            Self::InvalidClockTransition(msg) => write!(f, "非法时钟同步状态跃迁：{}", msg),
            Self::NoHealthyBackup(msg) => write!(f, "无可用健康冗余备份端口：{}", msg),
            Self::LinkNotOperational(msg) => write!(f, "当前链路处于不可用状态：{}", msg),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortDiagnostics {
    pub port: PortId,
    pub speed: EthernetSpeed,
    pub cable_length_m: u16,
    pub link_up: bool,
    pub crc_errors: u64,
    pub frame_drops: u64,
    pub jitter_ns: u32,
    pub clock_slips: u32,
    pub rx_packets: u64,
    pub tx_packets: u64,
}

impl PortDiagnostics {
    pub fn healthy_default(port: PortId, mode: LinkMode, cable_length_m: u16) -> Self {
        Self {
            port,
            speed: mode.required_speed(),
            cable_length_m,
            link_up: true,
            crc_errors: 0,
            frame_drops: 0,
            jitter_ns: 60,
            clock_slips: 0,
            rx_packets: 1_000,
            tx_packets: 1_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortState {
    pub port: PortId,
    pub health: LinkHealth,
    pub diagnostics: PortDiagnostics,
    pub last_reason: FailoverReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSyncSpec {
    pub role: ClockRole,
    pub state: ClockSyncState,
    pub sample_rate: SampleRateProfile,
    pub nominal_latency_samples: u32,
    pub measured_jitter_ns: u32,
    pub slip_count: u32,
    pub master_port: Option<PortId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMapping {
    pub channel_index: u16,
    pub direction: ChannelDirection,
    pub slot_label: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxDataChannelSpec {
    pub enabled: bool,
    pub baud_rate_bps: u32,
    pub vlan_tag: Option<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkEvaluationReport {
    pub overall_health: LinkHealth,
    pub clock_state: ClockSyncState,
    pub active_port: PortId,
    pub redundancy_available: bool,
    pub duplex_channels_total: u16,
    pub effective_latency_us: f64,
    pub switchover_within_budget: bool,
    pub active_directions: BTreeSet<ChannelDirection>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverEvent {
    pub from_port: PortId,
    pub to_port: PortId,
    pub reason: FailoverReason,
    pub estimated_switchover_us: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SuperMacLinkSpec {
    pub link_name: String,
    pub mode: LinkMode,
    pub redundancy: RedundancyMode,
    pub sample_rate: SampleRateProfile,
    pub tx_channels: u16,
    pub rx_channels: u16,
    pub aux_data: AuxDataChannelSpec,
    pub active_port: PortId,
    pub ports: BTreeMap<PortId, PortState>,
    pub clock: ClockSyncSpec,
    pub channel_map: BTreeMap<(ChannelDirection, u16), ChannelMapping>,
    pub failover_history: Vec<FailoverEvent>,
}

pub fn validate_channel_capacity(
    mode: LinkMode,
    sample_rate: SampleRateProfile,
    tx_channels: u16,
    rx_channels: u16,
) -> Result<(), SpecError> {
    let limit = mode.max_channels_for_rate(sample_rate);
    if tx_channels == 0 && rx_channels == 0 {
        return Err(SpecError::InvalidChannelCount(
            "发送与接收通道数不能同时为零".to_string(),
        ));
    }
    if tx_channels > limit {
        return Err(SpecError::InvalidChannelCount(format!(
            "发送通道数 {} 超过 {}Hz 下限额 {}",
            tx_channels,
            sample_rate.hz(),
            limit
        )));
    }
    if rx_channels > limit {
        return Err(SpecError::InvalidChannelCount(format!(
            "接收通道数 {} 超过 {}Hz 下限额 {}",
            rx_channels,
            sample_rate.hz(),
            limit
        )));
    }
    Ok(())
}

pub fn validate_port_speed(mode: LinkMode, speed: EthernetSpeed) -> Result<(), SpecError> {
    if mode == LinkMode::HyperMac && speed == EthernetSpeed::Link100Mbps {
        return Err(SpecError::InvalidPortSpeed(
            "HyperMAC 链路必须运行在 1Gbps 速率".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_cable_length(cable_length_m: u16) -> Result<(), SpecError> {
    if cable_length_m == 0 || cable_length_m > MAX_CABLE_LENGTH_CAT5E_M {
        return Err(SpecError::InvalidCableLength(format!(
            "网线长度 {} 米必须在 1 至 {} 米之间",
            cable_length_m, MAX_CABLE_LENGTH_CAT5E_M
        )));
    }
    Ok(())
}

pub fn validate_aux_data(aux: &AuxDataChannelSpec) -> Result<(), SpecError> {
    if aux.enabled && (aux.baud_rate_bps == 0 || aux.baud_rate_bps > MAX_AUX_DATA_BPS) {
        return Err(SpecError::InvalidAuxDataSpec(format!(
            "辅助数据带宽 {} bps 必须在 1 至 {} bps 之间",
            aux.baud_rate_bps, MAX_AUX_DATA_BPS
        )));
    }
    if let Some(tag) = aux.vlan_tag
        && (tag == 0 || tag > MAX_VLAN_TAG)
    {
        return Err(SpecError::InvalidAuxDataSpec(format!(
            "VLAN 标签 {} 必须在 1 至 {} 之间",
            tag, MAX_VLAN_TAG
        )));
    }
    Ok(())
}

pub fn classify_port_health(
    mode: LinkMode,
    diag: &PortDiagnostics,
) -> (LinkHealth, FailoverReason) {
    if !diag.link_up {
        return (LinkHealth::Down, FailoverReason::LinkLoss);
    }
    if mode == LinkMode::HyperMac && diag.speed == EthernetSpeed::Link100Mbps {
        return (LinkHealth::Failed, FailoverReason::ManualSwitchover);
    }
    if diag.crc_errors >= CRC_FAILED_THRESHOLD {
        return (LinkHealth::Failed, FailoverReason::ExcessiveCrcErrors);
    }
    if diag.frame_drops >= FRAME_DROP_FAILED_THRESHOLD {
        return (LinkHealth::Failed, FailoverReason::FrameDropExceeded);
    }
    if diag.clock_slips >= CLOCK_SLIP_FAULT_THRESHOLD {
        return (LinkHealth::Failed, FailoverReason::ClockSlip);
    }
    if diag.jitter_ns > JITTER_HOLDOVER_LIMIT_NS {
        return (LinkHealth::Failed, FailoverReason::JitterExceeded);
    }
    if diag.crc_errors >= CRC_DEGRADED_THRESHOLD {
        return (LinkHealth::Degraded, FailoverReason::ExcessiveCrcErrors);
    }
    if diag.frame_drops >= FRAME_DROP_DEGRADED_THRESHOLD {
        return (LinkHealth::Degraded, FailoverReason::FrameDropExceeded);
    }
    if diag.clock_slips >= CLOCK_SLIP_DEGRADED_THRESHOLD {
        return (LinkHealth::Degraded, FailoverReason::ClockSlip);
    }
    if diag.jitter_ns > JITTER_LOCKED_LIMIT_NS {
        return (LinkHealth::Degraded, FailoverReason::JitterExceeded);
    }
    if diag.rx_packets == 0 && diag.tx_packets == 0 {
        return (LinkHealth::Initializing, FailoverReason::None);
    }
    (LinkHealth::Healthy, FailoverReason::None)
}

pub fn is_valid_clock_transition(from: ClockSyncState, to: ClockSyncState) -> bool {
    if from == to {
        return true;
    }
    match (from, to) {
        (ClockSyncState::Unlocked, ClockSyncState::Acquiring | ClockSyncState::Fault) => true,
        (
            ClockSyncState::Acquiring,
            ClockSyncState::Locked | ClockSyncState::Unlocked | ClockSyncState::Fault,
        ) => true,
        (
            ClockSyncState::Locked,
            ClockSyncState::Holdover | ClockSyncState::Unlocked | ClockSyncState::Fault,
        ) => true,
        (
            ClockSyncState::Holdover,
            ClockSyncState::Locked | ClockSyncState::Acquiring | ClockSyncState::Fault,
        ) => true,
        (ClockSyncState::Fault, ClockSyncState::Unlocked | ClockSyncState::Acquiring) => true,
        _ => false,
    }
}

impl SuperMacLinkSpec {
    pub fn new(
        link_name: impl Into<String>,
        mode: LinkMode,
        redundancy: RedundancyMode,
        sample_rate: SampleRateProfile,
        tx_channels: u16,
        rx_channels: u16,
        nominal_latency_samples: u32,
        clock_role: ClockRole,
        aux_data: AuxDataChannelSpec,
        initial_ports: Vec<PortDiagnostics>,
    ) -> Result<Self, SpecError> {
        let name = link_name.into();
        if name.trim().is_empty() {
            return Err(SpecError::EmptyLinkName("链路名称不能为空".to_string()));
        }
        validate_channel_capacity(mode, sample_rate, tx_channels, rx_channels)?;
        validate_aux_data(&aux_data)?;

        let max_latency = mode.max_nominal_latency_samples();
        if nominal_latency_samples == 0 || nominal_latency_samples > max_latency {
            return Err(SpecError::InvalidLatencyBudget(format!(
                "标称延迟 {} 采样点必须在 1 至 {} 采样点之间",
                nominal_latency_samples, max_latency
            )));
        }

        let mut ports = BTreeMap::new();
        for diag in initial_ports {
            validate_port_speed(mode, diag.speed)?;
            validate_cable_length(diag.cable_length_m)?;
            let port_id = diag.port;
            if ports.contains_key(&port_id) {
                return Err(SpecError::DuplicatePort(format!("端口 {:?} 重复", port_id)));
            }
            let (health, last_reason) = classify_port_health(mode, &diag);
            ports.insert(
                port_id,
                PortState {
                    port: port_id,
                    health,
                    diagnostics: diag,
                    last_reason,
                },
            );
        }

        if !ports.contains_key(&PortId::PrimaryA) {
            return Err(SpecError::PortNotFound(
                "缺少主链路端口 PrimaryA".to_string(),
            ));
        }
        if redundancy == RedundancyMode::MirroredFailover
            && !ports.contains_key(&PortId::RedundantB)
        {
            return Err(SpecError::PortNotFound(
                "镜像冗余模式必须包含备份端口 RedundantB".to_string(),
            ));
        }

        let clock = ClockSyncSpec {
            role: clock_role,
            state: ClockSyncState::Unlocked,
            sample_rate,
            nominal_latency_samples,
            measured_jitter_ns: 0,
            slip_count: 0,
            master_port: Some(PortId::PrimaryA),
        };

        Ok(Self {
            link_name: name,
            mode,
            redundancy,
            sample_rate,
            tx_channels,
            rx_channels,
            aux_data,
            active_port: PortId::PrimaryA,
            ports,
            clock,
            channel_map: BTreeMap::new(),
            failover_history: Vec::new(),
        })
    }

    pub fn assign_channel(&mut self, mapping: ChannelMapping) -> Result<(), SpecError> {
        let max_for_dir = match mapping.direction {
            ChannelDirection::Transmit => self.tx_channels,
            ChannelDirection::Receive => self.rx_channels,
        };
        if mapping.channel_index == 0 || mapping.channel_index > max_for_dir {
            return Err(SpecError::ChannelOutOfRange(format!(
                "方向 {:?} 的通道编号 {} 超出范围 1..={}",
                mapping.direction, mapping.channel_index, max_for_dir
            )));
        }
        if mapping.slot_label.trim().is_empty() {
            return Err(SpecError::ChannelConflict("通道标签不能为空".to_string()));
        }
        let key = (mapping.direction, mapping.channel_index);
        if self.channel_map.contains_key(&key) {
            return Err(SpecError::ChannelConflict(format!(
                "方向 {:?} 的通道 {} 已存在映射",
                mapping.direction, mapping.channel_index
            )));
        }
        self.channel_map.insert(key, mapping);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        direction: ChannelDirection,
        channel_index: u16,
    ) -> Result<ChannelMapping, SpecError> {
        let key = (direction, channel_index);
        match self.channel_map.remove(&key) {
            Some(removed) => Ok(removed),
            None => Err(SpecError::ChannelNotFound(format!(
                "方向 {:?} 的通道 {} 不存在映射",
                direction, channel_index
            ))),
        }
    }

    pub fn update_port_diagnostics(
        &mut self,
        diag: PortDiagnostics,
    ) -> Result<LinkHealth, SpecError> {
        validate_port_speed(self.mode, diag.speed)?;
        validate_cable_length(diag.cable_length_m)?;
        let port_id = diag.port;
        let (health, reason) = classify_port_health(self.mode, &diag);
        let entry = match self.ports.get_mut(&port_id) {
            Some(state) => state,
            None => {
                return Err(SpecError::PortNotFound(format!(
                    "端口 {:?} 未在当前链路中注册",
                    port_id
                )));
            }
        };
        entry.health = health;
        entry.last_reason = reason;
        entry.diagnostics = diag;
        Ok(health)
    }

    pub fn step_clock_state(
        &mut self,
        target: ClockSyncState,
    ) -> Result<ClockSyncState, SpecError> {
        if !is_valid_clock_transition(self.clock.state, target) {
            return Err(SpecError::InvalidClockTransition(format!(
                "不允许从 {:?} 直接跃迁至 {:?}",
                self.clock.state, target
            )));
        }
        self.clock.state = target;
        Ok(self.clock.state)
    }

    pub fn evaluate_clock_sync(
        &mut self,
        jitter_ns: u32,
        slip_count: u32,
        master_port: Option<PortId>,
    ) -> Result<ClockSyncState, SpecError> {
        if let Some(port) = master_port
            && !self.ports.contains_key(&port)
        {
            return Err(SpecError::PortNotFound(format!(
                "主时钟端口 {:?} 不存在",
                port
            )));
        }
        self.clock.measured_jitter_ns = jitter_ns;
        self.clock.slip_count = slip_count;
        self.clock.master_port = master_port;

        let target = if slip_count >= CLOCK_SLIP_FAULT_THRESHOLD
            || jitter_ns > JITTER_HOLDOVER_LIMIT_NS
        {
            ClockSyncState::Fault
        } else if slip_count >= CLOCK_SLIP_DEGRADED_THRESHOLD || jitter_ns > JITTER_LOCKED_LIMIT_NS
        {
            if self.clock.state == ClockSyncState::Unlocked {
                ClockSyncState::Acquiring
            } else {
                ClockSyncState::Holdover
            }
        } else {
            ClockSyncState::Locked
        };

        if self.clock.state == ClockSyncState::Unlocked && target == ClockSyncState::Locked {
            self.step_clock_state(ClockSyncState::Acquiring)?;
        }
        if self.clock.state == ClockSyncState::Fault && target == ClockSyncState::Locked {
            self.step_clock_state(ClockSyncState::Acquiring)?;
        }
        self.step_clock_state(target)
    }

    pub fn evaluate_failover(
        &mut self,
        reason_override: Option<FailoverReason>,
    ) -> Result<Option<PortId>, SpecError> {
        let current_state = match self.ports.get(&self.active_port) {
            Some(state) => state.clone(),
            None => {
                return Err(SpecError::PortNotFound(format!(
                    "当前活动端口 {:?} 状态缺失",
                    self.active_port
                )));
            }
        };

        let trigger_reason = match reason_override {
            Some(r) if r != FailoverReason::None => Some(r),
            _ => match current_state.health {
                LinkHealth::Down | LinkHealth::Failed | LinkHealth::Degraded => {
                    Some(current_state.last_reason)
                }
                LinkHealth::Healthy | LinkHealth::Initializing => None,
            },
        };

        let reason = match trigger_reason {
            Some(r) => r,
            None => return Ok(None),
        };

        if self.redundancy != RedundancyMode::MirroredFailover {
            return Err(SpecError::NoHealthyBackup(
                "单链路模式未启用镜像冗余备份".to_string(),
            ));
        }

        let backup_port = match self.active_port {
            PortId::PrimaryA => PortId::RedundantB,
            PortId::RedundantB => PortId::PrimaryA,
        };

        let backup_state = match self.ports.get(&backup_port) {
            Some(state) => state,
            None => {
                return Err(SpecError::NoHealthyBackup(format!(
                    "缺少备份端口 {:?}",
                    backup_port
                )));
            }
        };

        if backup_state.health != LinkHealth::Healthy {
            return Err(SpecError::NoHealthyBackup(format!(
                "备份端口 {:?} 当前状态为 {:?}，无法接管",
                backup_port, backup_state.health
            )));
        }

        let from = self.active_port;
        self.active_port = backup_port;
        self.clock.master_port = Some(backup_port);
        let switchover_us = self.compute_effective_latency_us() + 12.0;
        self.failover_history.push(FailoverEvent {
            from_port: from,
            to_port: backup_port,
            reason,
            estimated_switchover_us: switchover_us,
        });
        Ok(Some(backup_port))
    }

    pub fn compute_effective_latency_us(&self) -> f64 {
        let rate_hz = self.sample_rate.hz() as f64;
        let sample_latency_us = (self.clock.nominal_latency_samples as f64 / rate_hz) * 1_000_000.0;
        let cable_m = match self.ports.get(&self.active_port) {
            Some(state) => state.diagnostics.cable_length_m as f64,
            None => 0.0,
        };
        let prop_latency_us = (cable_m * CABLE_PROPAGATION_NS_PER_METER) / 1_000.0;
        sample_latency_us + prop_latency_us
    }

    pub fn evaluate_report(&self) -> Result<LinkEvaluationReport, SpecError> {
        let active_state = match self.ports.get(&self.active_port) {
            Some(state) => state,
            None => {
                return Err(SpecError::LinkNotOperational(format!(
                    "活动端口 {:?} 状态缺失",
                    self.active_port
                )));
            }
        };

        let mut issues = Vec::new();
        if active_state.health != LinkHealth::Healthy {
            issues.push(format!(
                "活动端口 {:?} 健康状态为 {:?}（原因：{:?}）",
                self.active_port, active_state.health, active_state.last_reason
            ));
        }
        if self.clock.state != ClockSyncState::Locked {
            issues.push(format!("时钟尚未锁定，当前状态：{:?}", self.clock.state));
        }

        let backup_port = match self.active_port {
            PortId::PrimaryA => PortId::RedundantB,
            PortId::RedundantB => PortId::PrimaryA,
        };
        let redundancy_available = self.redundancy == RedundancyMode::MirroredFailover
            && match self.ports.get(&backup_port) {
                Some(state) => state.health == LinkHealth::Healthy,
                None => false,
            };

        if self.redundancy == RedundancyMode::MirroredFailover && !redundancy_available {
            issues.push(format!("冗余备份端口 {:?} 不可用", backup_port));
        }

        let mut active_directions = BTreeSet::new();
        for mapping in self.channel_map.values() {
            if mapping.enabled {
                active_directions.insert(mapping.direction);
            }
        }

        let effective_latency_us = self.compute_effective_latency_us();
        let switchover_within_budget =
            (effective_latency_us + 12.0) <= REDUNDANT_SWITCHOVER_BUDGET_US;
        if !switchover_within_budget {
            issues.push(format!(
                "预计切换耗时 {:.2} 微秒超过预算 {:.2} 微秒",
                effective_latency_us + 12.0,
                REDUNDANT_SWITCHOVER_BUDGET_US
            ));
        }

        Ok(LinkEvaluationReport {
            overall_health: active_state.health,
            clock_state: self.clock.state,
            active_port: self.active_port,
            redundancy_available,
            duplex_channels_total: self.tx_channels + self.rx_channels,
            effective_latency_us,
            switchover_within_budget,
            active_directions,
            issues,
        })
    }
}

#[cfg(test)]
mod tests;
