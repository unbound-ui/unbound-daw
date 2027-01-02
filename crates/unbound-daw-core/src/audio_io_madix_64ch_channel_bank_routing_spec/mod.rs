use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MADI_CHANNELS_1X: u8 = 64;
const MAX_MADI_CHANNELS_2X: u8 = 32;
const MAX_MADI_CHANNELS_4X: u8 = 16;
const FRAME_56CH_LIMIT_1X: u8 = 56;
const FRAME_56CH_LIMIT_2X: u8 = 28;
const FRAME_56CH_LIMIT_4X: u8 = 14;
const CHANNELS_PER_BANK: u8 = 8;
const OPTICAL_MULTIMODE_MAX_METERS: u32 = 2000;
const OPTICAL_SINGLEMODE_MAX_METERS: u32 = 10000;
const COAXIAL_BNC_MAX_METERS: u32 = 100;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;

pub fn channels_per_bank() -> u8 {
    CHANNELS_PER_BANK
}

pub fn max_madi_channels_1x() -> u8 {
    MAX_MADI_CHANNELS_1X
}

pub fn default_max_cable_meters(medium: MadiTransportMedium) -> u32 {
    match medium {
        MadiTransportMedium::OpticalMultimode => OPTICAL_MULTIMODE_MAX_METERS,
        MadiTransportMedium::OpticalSinglemode => OPTICAL_SINGLEMODE_MAX_METERS,
        MadiTransportMedium::CoaxialBnc75Ohm => COAXIAL_BNC_MAX_METERS,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiTransportMedium {
    OpticalMultimode,
    OpticalSinglemode,
    CoaxialBnc75Ohm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiChannelFormat {
    Channels64,
    Channels56,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl MadiSampleRate {
    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn multiplier(self) -> u8 {
        match self {
            Self::Hz44100 | Self::Hz48000 => 1,
            Self::Hz88200 | Self::Hz96000 => 2,
            Self::Hz176400 | Self::Hz192000 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiLinkRole {
    Primary,
    Secondary,
}

impl MadiLinkRole {
    pub fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "主链路",
            Self::Secondary => "备链路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MadiLinkHealthState {
    Healthy,
    Degraded,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverPolicy {
    Manual,
    AutoRevertive,
    AutoNonRevertive,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MadiRoutingError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidChannelIndex {
        channel: u8,
        capacity: u8,
    },
    InvalidBankIndex {
        bank_index: u8,
        max_banks: u8,
    },
    InvalidBankOffset {
        offset: u8,
        bank_size: u8,
    },
    InvalidCableLength {
        meters: u32,
        limit: u32,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidThreshold {
        detail: String,
    },
    RateMismatch {
        primary_hz: u32,
        secondary_hz: u32,
    },
    FormatMismatch,
    BankAlreadyRegistered {
        bank_index: u8,
    },
    BankNotFound {
        bank_index: u8,
    },
    BankDisabled {
        bank_index: u8,
    },
    ChannelNotFound {
        logical_channel: u16,
    },
    DuplicateLogicalChannel {
        logical_channel: u16,
    },
    DuplicatePhysicalChannel {
        physical_channel: u8,
    },
    DuplicateDestinationBus {
        bus: String,
    },
    RoleMismatch {
        required: MadiLinkRole,
        got: MadiLinkRole,
    },
    ActiveLinkUnavailable,
    FailoverCooldownActive {
        remaining_frames: u32,
    },
    EmptyRouteTable,
    ChannelCapacityExceeded {
        requested: usize,
        capacity: usize,
    },
}

impl fmt::Display for MadiRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {field} 不能为空"),
            Self::InvalidChannelIndex { channel, capacity } => {
                write!(f, "物理通道号 {channel} 越界，当前可用上限为 {capacity}")
            }
            Self::InvalidBankIndex {
                bank_index,
                max_banks,
            } => {
                write!(
                    f,
                    "通道组索引 {bank_index} 越界，当前模式最多支持 {max_banks} 组"
                )
            }
            Self::InvalidBankOffset { offset, bank_size } => {
                write!(f, "组内偏移 {offset} 越界，每组通道数为 {bank_size}")
            }
            Self::InvalidCableLength { meters, limit } => {
                write!(f, "线缆长度 {meters} 米超出介质上限 {limit} 米")
            }
            Self::InvalidGainDb { gain_db } => {
                write!(f, "增益值 {gain_db} dB 非法，允许范围为 -144.0 至 24.0 dB")
            }
            Self::InvalidThreshold { detail } => write!(f, "冗余健康阈值无效：{detail}"),
            Self::RateMismatch {
                primary_hz,
                secondary_hz,
            } => {
                write!(
                    f,
                    "主备链路采样率不一致：主 {primary_hz} Hz，备 {secondary_hz} Hz"
                )
            }
            Self::FormatMismatch => write!(f, "主备链路通道帧格式不一致（64 通道与 56 通道混用）"),
            Self::BankAlreadyRegistered { bank_index } => {
                write!(f, "通道组 {bank_index} 已注册，禁止重复注册")
            }
            Self::BankNotFound { bank_index } => write!(f, "未找到通道组 {bank_index}"),
            Self::BankDisabled { bank_index } => write!(f, "通道组 {bank_index} 已禁用，无法路由"),
            Self::ChannelNotFound { logical_channel } => {
                write!(f, "未找到逻辑通道 {logical_channel}")
            }
            Self::DuplicateLogicalChannel { logical_channel } => {
                write!(f, "逻辑通道 {logical_channel} 已存在路由映射")
            }
            Self::DuplicatePhysicalChannel { physical_channel } => {
                write!(f, "物理通道 {physical_channel} 已被其他逻辑通道占用")
            }
            Self::DuplicateDestinationBus { bus } => {
                write!(f, "目标总线 {bus} 已被其他通道占用")
            }
            Self::RoleMismatch { required, got } => {
                write!(
                    f,
                    "链路角色不匹配：期望{}，实际{}",
                    required.label(),
                    got.label()
                )
            }
            Self::ActiveLinkUnavailable => write!(f, "主备链路均不可用，无法执行冗余切换"),
            Self::FailoverCooldownActive { remaining_frames } => {
                write!(f, "冗余切换冷却期未结束，剩余 {remaining_frames} 帧")
            }
            Self::EmptyRouteTable => write!(f, "路由表为空，至少需要一条有效通道映射"),
            Self::ChannelCapacityExceeded {
                requested,
                capacity,
            } => {
                write!(f, "请求映射通道数 {requested} 超出当前模式容量 {capacity}")
            }
        }
    }
}

impl Error for MadiRoutingError {}

pub fn max_channels_for(format: MadiChannelFormat, sample_rate: MadiSampleRate) -> u8 {
    match (format, sample_rate.multiplier()) {
        (MadiChannelFormat::Channels64, 1) => MAX_MADI_CHANNELS_1X,
        (MadiChannelFormat::Channels64, 2) => MAX_MADI_CHANNELS_2X,
        (MadiChannelFormat::Channels64, _) => MAX_MADI_CHANNELS_4X,
        (MadiChannelFormat::Channels56, 1) => FRAME_56CH_LIMIT_1X,
        (MadiChannelFormat::Channels56, 2) => FRAME_56CH_LIMIT_2X,
        (MadiChannelFormat::Channels56, _) => FRAME_56CH_LIMIT_4X,
    }
}

pub fn max_banks_for(format: MadiChannelFormat, sample_rate: MadiSampleRate) -> u8 {
    max_channels_for(format, sample_rate).div_ceil(CHANNELS_PER_BANK)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiPortEndpoint {
    pub port_id: String,
    pub medium: MadiTransportMedium,
    pub role: MadiLinkRole,
    pub format: MadiChannelFormat,
    pub sample_rate: MadiSampleRate,
    pub cable_length_meters: u32,
}

impl MadiPortEndpoint {
    pub fn new(
        port_id: &str,
        medium: MadiTransportMedium,
        role: MadiLinkRole,
        format: MadiChannelFormat,
        sample_rate: MadiSampleRate,
        cable_length_meters: u32,
    ) -> Result<Self, MadiRoutingError> {
        if port_id.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier { field: "port_id" });
        }
        let limit = default_max_cable_meters(medium);
        if cable_length_meters == 0 || cable_length_meters > limit {
            return Err(MadiRoutingError::InvalidCableLength {
                meters: cable_length_meters,
                limit,
            });
        }
        Ok(Self {
            port_id: port_id.trim().to_string(),
            medium,
            role,
            format,
            sample_rate,
            cable_length_meters,
        })
    }

    pub fn effective_channels(&self) -> u8 {
        max_channels_for(self.format, self.sample_rate)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiLinkTelemetry {
    pub lock_valid: bool,
    pub crc_error_count: u64,
    pub slip_count: u64,
    pub signal_level_dbm: f64,
    pub jitter_ns: f64,
    pub word_clock_locked: bool,
}

impl MadiLinkTelemetry {
    pub fn evaluate_health(&self, thresholds: &MadiHealthThresholds) -> MadiLinkHealthState {
        if !self.lock_valid
            || !self.signal_level_dbm.is_finite()
            || self.signal_level_dbm < thresholds.min_signal_dbm
            || !self.jitter_ns.is_finite()
        {
            return MadiLinkHealthState::Lost;
        }
        if !self.word_clock_locked
            || self.crc_error_count > thresholds.max_crc_errors
            || self.slip_count > thresholds.max_slips
            || self.jitter_ns > thresholds.max_jitter_ns
        {
            return MadiLinkHealthState::Degraded;
        }
        MadiLinkHealthState::Healthy
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiHealthThresholds {
    pub max_crc_errors: u64,
    pub max_slips: u64,
    pub min_signal_dbm: f64,
    pub max_jitter_ns: f64,
    pub recovery_hold_frames: u32,
    pub failover_cooldown_frames: u32,
}

impl MadiHealthThresholds {
    pub fn default_spec() -> Self {
        Self {
            max_crc_errors: 0,
            max_slips: 0,
            min_signal_dbm: -24.0,
            max_jitter_ns: 20.0,
            recovery_hold_frames: 64,
            failover_cooldown_frames: 16,
        }
    }

    pub fn validate(&self) -> Result<(), MadiRoutingError> {
        if !self.min_signal_dbm.is_finite() || self.min_signal_dbm > 0.0 {
            return Err(MadiRoutingError::InvalidThreshold {
                detail: "最小光/电信号电平须为非正有限值".to_string(),
            });
        }
        if !self.max_jitter_ns.is_finite() || self.max_jitter_ns <= 0.0 {
            return Err(MadiRoutingError::InvalidThreshold {
                detail: "最大抖动阈值须为正有限值".to_string(),
            });
        }
        if self.recovery_hold_frames == 0 {
            return Err(MadiRoutingError::InvalidThreshold {
                detail: "主链路恢复保持帧数须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiSwitchoverEvent {
    pub from_role: MadiLinkRole,
    pub to_role: MadiLinkRole,
    pub reason: String,
    pub switchover_index: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiRedundancyPair {
    pub pair_id: String,
    pub primary: MadiPortEndpoint,
    pub secondary: MadiPortEndpoint,
    pub active_role: MadiLinkRole,
    pub policy: FailoverPolicy,
    pub thresholds: MadiHealthThresholds,
    pub primary_state: MadiLinkHealthState,
    pub secondary_state: MadiLinkHealthState,
    pub consecutive_primary_healthy_frames: u32,
    pub cooldown_remaining_frames: u32,
    pub switchover_count: u64,
}

impl MadiRedundancyPair {
    pub fn new(
        pair_id: &str,
        primary: MadiPortEndpoint,
        secondary: MadiPortEndpoint,
        policy: FailoverPolicy,
        thresholds: MadiHealthThresholds,
    ) -> Result<Self, MadiRoutingError> {
        if pair_id.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier { field: "pair_id" });
        }
        if primary.role != MadiLinkRole::Primary {
            return Err(MadiRoutingError::RoleMismatch {
                required: MadiLinkRole::Primary,
                got: primary.role,
            });
        }
        if secondary.role != MadiLinkRole::Secondary {
            return Err(MadiRoutingError::RoleMismatch {
                required: MadiLinkRole::Secondary,
                got: secondary.role,
            });
        }
        if primary.sample_rate != secondary.sample_rate {
            return Err(MadiRoutingError::RateMismatch {
                primary_hz: primary.sample_rate.as_hz(),
                secondary_hz: secondary.sample_rate.as_hz(),
            });
        }
        if primary.format != secondary.format {
            return Err(MadiRoutingError::FormatMismatch);
        }
        thresholds.validate()?;
        Ok(Self {
            pair_id: pair_id.trim().to_string(),
            primary,
            secondary,
            active_role: MadiLinkRole::Primary,
            policy,
            thresholds,
            primary_state: MadiLinkHealthState::Healthy,
            secondary_state: MadiLinkHealthState::Healthy,
            consecutive_primary_healthy_frames: 0,
            cooldown_remaining_frames: 0,
            switchover_count: 0,
        })
    }

    pub fn active_endpoint(&self) -> &MadiPortEndpoint {
        match self.active_role {
            MadiLinkRole::Primary => &self.primary,
            MadiLinkRole::Secondary => &self.secondary,
        }
    }

    pub fn tick_cooldown(&mut self, frames: u32) {
        self.cooldown_remaining_frames = self.cooldown_remaining_frames.saturating_sub(frames);
    }

    pub fn force_switchover(
        &mut self,
        target_role: MadiLinkRole,
        reason: &str,
    ) -> Result<MadiSwitchoverEvent, MadiRoutingError> {
        if reason.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier { field: "reason" });
        }
        let target_state = match target_role {
            MadiLinkRole::Primary => self.primary_state,
            MadiLinkRole::Secondary => self.secondary_state,
        };
        if target_state == MadiLinkHealthState::Lost {
            return Err(MadiRoutingError::ActiveLinkUnavailable);
        }
        let from_role = self.active_role;
        self.active_role = target_role;
        self.switchover_count = self.switchover_count.saturating_add(1);
        self.cooldown_remaining_frames = self.thresholds.failover_cooldown_frames;
        self.consecutive_primary_healthy_frames = 0;
        Ok(MadiSwitchoverEvent {
            from_role,
            to_role: target_role,
            reason: reason.trim().to_string(),
            switchover_index: self.switchover_count,
        })
    }

    pub fn evaluate_and_switch(
        &mut self,
        primary_tel: &MadiLinkTelemetry,
        secondary_tel: &MadiLinkTelemetry,
    ) -> Result<Option<MadiSwitchoverEvent>, MadiRoutingError> {
        self.primary_state = primary_tel.evaluate_health(&self.thresholds);
        self.secondary_state = secondary_tel.evaluate_health(&self.thresholds);

        if self.primary_state == MadiLinkHealthState::Lost
            && self.secondary_state == MadiLinkHealthState::Lost
        {
            return Err(MadiRoutingError::ActiveLinkUnavailable);
        }

        if self.primary_state == MadiLinkHealthState::Healthy {
            self.consecutive_primary_healthy_frames =
                self.consecutive_primary_healthy_frames.saturating_add(1);
        } else {
            self.consecutive_primary_healthy_frames = 0;
        }

        if self.policy == FailoverPolicy::Manual {
            return Ok(None);
        }

        let active_state = match self.active_role {
            MadiLinkRole::Primary => self.primary_state,
            MadiLinkRole::Secondary => self.secondary_state,
        };
        let standby_role = self.active_role.opposite();
        let standby_state = match standby_role {
            MadiLinkRole::Primary => self.primary_state,
            MadiLinkRole::Secondary => self.secondary_state,
        };

        let needs_failover = match (active_state, standby_state) {
            (MadiLinkHealthState::Lost, MadiLinkHealthState::Healthy)
            | (MadiLinkHealthState::Lost, MadiLinkHealthState::Degraded)
            | (MadiLinkHealthState::Degraded, MadiLinkHealthState::Healthy) => true,
            _ => false,
        };

        if needs_failover {
            if self.cooldown_remaining_frames > 0 {
                return Err(MadiRoutingError::FailoverCooldownActive {
                    remaining_frames: self.cooldown_remaining_frames,
                });
            }
            let from_role = self.active_role;
            self.active_role = standby_role;
            self.switchover_count = self.switchover_count.saturating_add(1);
            self.cooldown_remaining_frames = self.thresholds.failover_cooldown_frames;
            self.consecutive_primary_healthy_frames = 0;
            return Ok(Some(MadiSwitchoverEvent {
                from_role,
                to_role: standby_role,
                reason: "检测到当前活动链路降级或失锁，自动切换至健康链路".to_string(),
                switchover_index: self.switchover_count,
            }));
        }

        if self.policy == FailoverPolicy::AutoRevertive
            && self.active_role == MadiLinkRole::Secondary
            && self.primary_state == MadiLinkHealthState::Healthy
            && self.consecutive_primary_healthy_frames >= self.thresholds.recovery_hold_frames
        {
            if self.cooldown_remaining_frames > 0 {
                return Err(MadiRoutingError::FailoverCooldownActive {
                    remaining_frames: self.cooldown_remaining_frames,
                });
            }
            self.active_role = MadiLinkRole::Primary;
            self.switchover_count = self.switchover_count.saturating_add(1);
            self.cooldown_remaining_frames = self.thresholds.failover_cooldown_frames;
            self.consecutive_primary_healthy_frames = 0;
            return Ok(Some(MadiSwitchoverEvent {
                from_role: MadiLinkRole::Secondary,
                to_role: MadiLinkRole::Primary,
                reason: "主链路连续健康帧达标，按自动回切策略恢复为主链路".to_string(),
                switchover_index: self.switchover_count,
            }));
        }

        Ok(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiChannelBank {
    pub bank_index: u8,
    pub label: String,
    pub start_channel: u8,
    pub channel_count: u8,
    pub enabled: bool,
    pub preferred_role: MadiLinkRole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiChannelRoute {
    pub logical_channel: u16,
    pub bank_index: u8,
    pub bank_offset: u8,
    pub physical_channel: u8,
    pub destination_bus: String,
    pub gain_db: f64,
    pub muted: bool,
    pub phase_invert: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiRoutingSummary {
    pub active_role: MadiLinkRole,
    pub active_medium: MadiTransportMedium,
    pub effective_channels: u8,
    pub enabled_banks: usize,
    pub mapped_channels: usize,
    pub muted_channels: usize,
    pub switchover_count: u64,
    pub primary_state: MadiLinkHealthState,
    pub secondary_state: MadiLinkHealthState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiBankRoutingPlan {
    pub plan_id: String,
    pub pair: MadiRedundancyPair,
    banks: BTreeMap<u8, MadiChannelBank>,
    routes: BTreeMap<u16, MadiChannelRoute>,
    assigned_physical: BTreeSet<u8>,
    assigned_destinations: BTreeSet<String>,
}

impl MadiBankRoutingPlan {
    pub fn new(plan_id: &str, pair: MadiRedundancyPair) -> Result<Self, MadiRoutingError> {
        if plan_id.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier { field: "plan_id" });
        }
        Ok(Self {
            plan_id: plan_id.trim().to_string(),
            pair,
            banks: BTreeMap::new(),
            routes: BTreeMap::new(),
            assigned_physical: BTreeSet::new(),
            assigned_destinations: BTreeSet::new(),
        })
    }

    pub fn effective_channels(&self) -> u8 {
        self.pair.active_endpoint().effective_channels()
    }

    pub fn max_banks(&self) -> u8 {
        max_banks_for(
            self.pair.active_endpoint().format,
            self.pair.active_endpoint().sample_rate,
        )
    }

    pub fn register_bank(
        &mut self,
        bank_index: u8,
        label: &str,
        preferred_role: MadiLinkRole,
    ) -> Result<(), MadiRoutingError> {
        if label.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier { field: "label" });
        }
        let max_banks = self.max_banks();
        if bank_index >= max_banks {
            return Err(MadiRoutingError::InvalidBankIndex {
                bank_index,
                max_banks,
            });
        }
        if self.banks.contains_key(&bank_index) {
            return Err(MadiRoutingError::BankAlreadyRegistered { bank_index });
        }
        let capacity = self.effective_channels();
        let start_channel = bank_index.saturating_mul(CHANNELS_PER_BANK);
        let remaining = capacity.saturating_sub(start_channel);
        let channel_count = remaining.min(CHANNELS_PER_BANK);
        self.banks.insert(
            bank_index,
            MadiChannelBank {
                bank_index,
                label: label.trim().to_string(),
                start_channel,
                channel_count,
                enabled: true,
                preferred_role,
            },
        );
        Ok(())
    }

    pub fn set_bank_enabled(
        &mut self,
        bank_index: u8,
        enabled: bool,
    ) -> Result<(), MadiRoutingError> {
        let bank = self
            .banks
            .get_mut(&bank_index)
            .ok_or(MadiRoutingError::BankNotFound { bank_index })?;
        bank.enabled = enabled;
        Ok(())
    }

    pub fn map_channel(
        &mut self,
        logical_channel: u16,
        bank_index: u8,
        bank_offset: u8,
        destination_bus: &str,
        gain_db: f64,
    ) -> Result<MadiChannelRoute, MadiRoutingError> {
        if destination_bus.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier {
                field: "destination_bus",
            });
        }
        if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(MadiRoutingError::InvalidGainDb { gain_db });
        }
        let bank = self
            .banks
            .get(&bank_index)
            .ok_or(MadiRoutingError::BankNotFound { bank_index })?;
        if !bank.enabled {
            return Err(MadiRoutingError::BankDisabled { bank_index });
        }
        if bank_offset >= bank.channel_count {
            return Err(MadiRoutingError::InvalidBankOffset {
                offset: bank_offset,
                bank_size: bank.channel_count,
            });
        }
        let capacity = self.effective_channels();
        let physical_channel = bank.start_channel.saturating_add(bank_offset);
        if physical_channel >= capacity {
            return Err(MadiRoutingError::InvalidChannelIndex {
                channel: physical_channel,
                capacity,
            });
        }
        if self.routes.contains_key(&logical_channel) {
            return Err(MadiRoutingError::DuplicateLogicalChannel { logical_channel });
        }
        if self.assigned_physical.contains(&physical_channel) {
            return Err(MadiRoutingError::DuplicatePhysicalChannel { physical_channel });
        }
        let normalized_bus = destination_bus.trim().to_string();
        if self.assigned_destinations.contains(&normalized_bus) {
            return Err(MadiRoutingError::DuplicateDestinationBus {
                bus: normalized_bus,
            });
        }
        let route = MadiChannelRoute {
            logical_channel,
            bank_index,
            bank_offset,
            physical_channel,
            destination_bus: normalized_bus.clone(),
            gain_db,
            muted: false,
            phase_invert: false,
        };
        self.routes.insert(logical_channel, route.clone());
        self.assigned_physical.insert(physical_channel);
        self.assigned_destinations.insert(normalized_bus);
        Ok(route)
    }

    pub fn unmap_channel(
        &mut self,
        logical_channel: u16,
    ) -> Result<MadiChannelRoute, MadiRoutingError> {
        let route = self
            .routes
            .remove(&logical_channel)
            .ok_or(MadiRoutingError::ChannelNotFound { logical_channel })?;
        self.assigned_physical.remove(&route.physical_channel);
        self.assigned_destinations.remove(&route.destination_bus);
        Ok(route)
    }

    pub fn set_channel_mute(
        &mut self,
        logical_channel: u16,
        muted: bool,
    ) -> Result<(), MadiRoutingError> {
        let route = self
            .routes
            .get_mut(&logical_channel)
            .ok_or(MadiRoutingError::ChannelNotFound { logical_channel })?;
        route.muted = muted;
        Ok(())
    }

    pub fn set_channel_phase_invert(
        &mut self,
        logical_channel: u16,
        invert: bool,
    ) -> Result<(), MadiRoutingError> {
        let route = self
            .routes
            .get_mut(&logical_channel)
            .ok_or(MadiRoutingError::ChannelNotFound { logical_channel })?;
        route.phase_invert = invert;
        Ok(())
    }

    pub fn route_bank_linear(
        &mut self,
        bank_index: u8,
        first_logical: u16,
        bus_prefix: &str,
    ) -> Result<usize, MadiRoutingError> {
        if bus_prefix.trim().is_empty() {
            return Err(MadiRoutingError::EmptyIdentifier {
                field: "bus_prefix",
            });
        }
        let bank = self
            .banks
            .get(&bank_index)
            .ok_or(MadiRoutingError::BankNotFound { bank_index })?
            .clone();
        if !bank.enabled {
            return Err(MadiRoutingError::BankDisabled { bank_index });
        }
        let capacity = usize::from(self.effective_channels());
        let requested = self
            .routes
            .len()
            .saturating_add(usize::from(bank.channel_count));
        if requested > capacity {
            return Err(MadiRoutingError::ChannelCapacityExceeded {
                requested,
                capacity,
            });
        }
        let prefix = bus_prefix.trim();
        let mut mapped = 0usize;
        for offset in 0..bank.channel_count {
            let logical = first_logical.saturating_add(u16::from(offset));
            let bus = format!("{prefix}-ch{}", offset.saturating_add(1));
            self.map_channel(logical, bank_index, offset, &bus, 0.0)?;
            mapped = mapped.saturating_add(1);
        }
        Ok(mapped)
    }

    pub fn active_bank_channels(&self, bank_index: u8) -> Result<Vec<u8>, MadiRoutingError> {
        let bank = self
            .banks
            .get(&bank_index)
            .ok_or(MadiRoutingError::BankNotFound { bank_index })?;
        if !bank.enabled {
            return Ok(Vec::new());
        }
        let mut channels = Vec::new();
        for route in self.routes.values() {
            if route.bank_index == bank_index && !route.muted {
                channels.push(route.physical_channel);
            }
        }
        channels.sort_unstable();
        Ok(channels)
    }

    pub fn export_route_table(&self) -> BTreeMap<u8, String> {
        let mut table = BTreeMap::new();
        for route in self.routes.values() {
            table.insert(route.physical_channel, route.destination_bus.clone());
        }
        table
    }

    pub fn validate_plan(&self) -> Result<(), MadiRoutingError> {
        if self.routes.is_empty() {
            return Err(MadiRoutingError::EmptyRouteTable);
        }
        let capacity = self.effective_channels();
        for route in self.routes.values() {
            if route.physical_channel >= capacity {
                return Err(MadiRoutingError::InvalidChannelIndex {
                    channel: route.physical_channel,
                    capacity,
                });
            }
            if !self.banks.contains_key(&route.bank_index) {
                return Err(MadiRoutingError::BankNotFound {
                    bank_index: route.bank_index,
                });
            }
        }
        Ok(())
    }

    pub fn summary(&self) -> MadiRoutingSummary {
        let endpoint = self.pair.active_endpoint();
        let enabled_banks = self.banks.values().filter(|bank| bank.enabled).count();
        let muted_channels = self.routes.values().filter(|route| route.muted).count();
        MadiRoutingSummary {
            active_role: self.pair.active_role,
            active_medium: endpoint.medium,
            effective_channels: endpoint.effective_channels(),
            enabled_banks,
            mapped_channels: self.routes.len(),
            muted_channels,
            switchover_count: self.pair.switchover_count,
            primary_state: self.pair.primary_state,
            secondary_state: self.pair.secondary_state,
        }
    }
}

#[cfg(test)]
mod tests;
