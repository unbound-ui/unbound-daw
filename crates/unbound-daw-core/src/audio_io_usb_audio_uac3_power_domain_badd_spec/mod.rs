use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uac3SpecError {
    InvalidDomainId(u8),
    InvalidEntityId(u8),
    InvalidPowerStateCode(u8),
    InvalidBaddProfileCode(u8),
    DomainNotFound(u8),
    DuplicateDomainId(u8),
    DuplicateEntityId(u8),
    EntityNotFound(u8),
    UnsupportedPowerState {
        domain_id: u8,
        state: PowerState,
    },
    ActiveStreamPreventsSleep {
        domain_id: u8,
        target: PowerState,
    },
    PowerNotMonotonic {
        domain_id: u8,
    },
    RecoveryTimeNotMonotonic {
        domain_id: u8,
    },
    PowerBudgetExceeded {
        required_mw: u32,
        budget_mw: u32,
    },
    InvalidDescriptorLength {
        expected: usize,
        actual: usize,
    },
    InvalidDescriptorType {
        expected: u8,
        actual: u8,
    },
    InvalidDescriptorSubtype {
        expected: u8,
        actual: u8,
    },
    InvalidChannelCount(u8),
    InvalidSampleRate(u32),
    MissingRequiredEntity {
        profile: BaddProfile,
        kind: EntityKind,
    },
    TopologyCycleDetected(u8),
    MissingSourceEntity {
        entity_id: u8,
        source_id: u8,
    },
    MissingClockSource {
        entity_id: u8,
        clock_id: u8,
    },
    DomainMismatch {
        entity_id: u8,
        domain_id: u8,
    },
    InvalidWakePolicy(&'static str),
    RemoteWakeupUnsupported(u8),
    WakeLatencyExceeded {
        required_us: u32,
        limit_us: u32,
    },
    ZeroTotalDuration,
}

impl fmt::Display for Uac3SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDomainId(id) => write!(f, "无效的电源域编号：{}", id),
            Self::InvalidEntityId(id) => write!(f, "无效的拓扑实体编号：{}", id),
            Self::InvalidPowerStateCode(code) => write!(f, "无效的电源状态编码：{}", code),
            Self::InvalidBaddProfileCode(code) => write!(f, "无效的 BADD 配置编码：0x{:02X}", code),
            Self::DomainNotFound(id) => write!(f, "未找到电源域：{}", id),
            Self::DuplicateDomainId(id) => write!(f, "重复的电源域编号：{}", id),
            Self::DuplicateEntityId(id) => write!(f, "重复的拓扑实体编号：{}", id),
            Self::EntityNotFound(id) => write!(f, "未找到拓扑实体：{}", id),
            Self::UnsupportedPowerState { domain_id, state } => {
                write!(f, "电源域 {} 不支持状态 {}", domain_id, state.label())
            }
            Self::ActiveStreamPreventsSleep { domain_id, target } => {
                write!(
                    f,
                    "电源域 {} 存在活跃音频流，禁止切换至 {}",
                    domain_id,
                    target.label()
                )
            }
            Self::PowerNotMonotonic { domain_id } => {
                write!(
                    f,
                    "电源域 {} 的各状态功耗未按 D0>=D1>=D2>=D3 单调递减",
                    domain_id
                )
            }
            Self::RecoveryTimeNotMonotonic { domain_id } => {
                write!(
                    f,
                    "电源域 {} 的唤醒恢复时间未按 D3>=D2>=D1 单调递增",
                    domain_id
                )
            }
            Self::PowerBudgetExceeded {
                required_mw,
                budget_mw,
            } => write!(
                f,
                "功耗预算超出上限：需要 {} mW，上限 {} mW",
                required_mw, budget_mw
            ),
            Self::InvalidDescriptorLength { expected, actual } => {
                write!(
                    f,
                    "描述符长度无效：期望至少 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::InvalidDescriptorType { expected, actual } => {
                write!(
                    f,
                    "描述符类型无效：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            Self::InvalidDescriptorSubtype { expected, actual } => {
                write!(
                    f,
                    "描述符子类型无效：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            Self::InvalidChannelCount(ch) => write!(f, "无效的声道数量：{}", ch),
            Self::InvalidSampleRate(rate) => write!(f, "无效的采样率：{} Hz", rate),
            Self::MissingRequiredEntity { profile, kind } => {
                write!(
                    f,
                    "BADD 配置 {} 缺少必需实体 {}",
                    profile.label(),
                    kind.label()
                )
            }
            Self::TopologyCycleDetected(id) => write!(f, "拓扑图中检测到环路，节点编号：{}", id),
            Self::MissingSourceEntity {
                entity_id,
                source_id,
            } => write!(
                f,
                "实体 {} 引用的上游源实体 {} 不存在",
                entity_id, source_id
            ),
            Self::MissingClockSource {
                entity_id,
                clock_id,
            } => write!(f, "实体 {} 引用的时钟源 {} 不存在", entity_id, clock_id),
            Self::DomainMismatch {
                entity_id,
                domain_id,
            } => write!(f, "实体 {} 关联的电源域 {} 不存在", entity_id, domain_id),
            Self::InvalidWakePolicy(msg) => write!(f, "唤醒策略配置无效：{}", msg),
            Self::RemoteWakeupUnsupported(id) => write!(f, "电源域 {} 不支持远程低功耗唤醒", id),
            Self::WakeLatencyExceeded {
                required_us,
                limit_us,
            } => write!(
                f,
                "唤醒延迟超出预算：需要 {} us，上限 {} us",
                required_us, limit_us
            ),
            Self::ZeroTotalDuration => write!(f, "统计总时长必须大于零"),
        }
    }
}

impl Error for Uac3SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PowerState {
    D0Active,
    D1Standby,
    D2Sleep,
    D3Suspend,
}

impl PowerState {
    pub fn code(self) -> u8 {
        match self {
            Self::D0Active => 0,
            Self::D1Standby => 1,
            Self::D2Sleep => 2,
            Self::D3Suspend => 3,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, Uac3SpecError> {
        match code {
            0 => Ok(Self::D0Active),
            1 => Ok(Self::D1Standby),
            2 => Ok(Self::D2Sleep),
            3 => Ok(Self::D3Suspend),
            other => Err(Uac3SpecError::InvalidPowerStateCode(other)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::D0Active => "D0 运行",
            Self::D1Standby => "D1 待机",
            Self::D2Sleep => "D2 休眠",
            Self::D3Suspend => "D3 挂起",
        }
    }

    pub fn is_low_power(self) -> bool {
        !matches!(self, Self::D0Active)
    }

    pub fn can_stream_audio(self) -> bool {
        matches!(self, Self::D0Active)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerDomainDescriptor {
    pub domain_id: u8,
    pub associated_entities: BTreeSet<u8>,
    pub d0_power_mw: u32,
    pub d1_power_mw: u32,
    pub d2_power_mw: u32,
    pub d3_power_mw: u32,
    pub recovery_time_d1_to_d0_us: u32,
    pub recovery_time_d2_to_d0_us: u32,
    pub recovery_time_d3_to_d0_us: u32,
    pub supports_d1: bool,
    pub supports_d2: bool,
    pub supports_d3: bool,
    pub supports_remote_wakeup: bool,
}

impl PowerDomainDescriptor {
    pub fn validate(&self) -> Result<(), Uac3SpecError> {
        if self.domain_id == 0 {
            return Err(Uac3SpecError::InvalidDomainId(self.domain_id));
        }
        if self.d0_power_mw < self.d1_power_mw
            || self.d1_power_mw < self.d2_power_mw
            || self.d2_power_mw < self.d3_power_mw
        {
            return Err(Uac3SpecError::PowerNotMonotonic {
                domain_id: self.domain_id,
            });
        }
        if self.recovery_time_d2_to_d0_us < self.recovery_time_d1_to_d0_us
            || self.recovery_time_d3_to_d0_us < self.recovery_time_d2_to_d0_us
        {
            return Err(Uac3SpecError::RecoveryTimeNotMonotonic {
                domain_id: self.domain_id,
            });
        }
        for &entity_id in &self.associated_entities {
            if entity_id == 0 {
                return Err(Uac3SpecError::InvalidEntityId(entity_id));
            }
        }
        Ok(())
    }

    pub fn supports_state(&self, state: PowerState) -> bool {
        match state {
            PowerState::D0Active => true,
            PowerState::D1Standby => self.supports_d1,
            PowerState::D2Sleep => self.supports_d2,
            PowerState::D3Suspend => self.supports_d3,
        }
    }

    pub fn power_mw_for(&self, state: PowerState) -> Result<u32, Uac3SpecError> {
        if !self.supports_state(state) {
            return Err(Uac3SpecError::UnsupportedPowerState {
                domain_id: self.domain_id,
                state,
            });
        }
        let value = match state {
            PowerState::D0Active => self.d0_power_mw,
            PowerState::D1Standby => self.d1_power_mw,
            PowerState::D2Sleep => self.d2_power_mw,
            PowerState::D3Suspend => self.d3_power_mw,
        };
        Ok(value)
    }

    pub fn recovery_time_to_d0_us(&self, from: PowerState) -> Result<u32, Uac3SpecError> {
        if !self.supports_state(from) {
            return Err(Uac3SpecError::UnsupportedPowerState {
                domain_id: self.domain_id,
                state: from,
            });
        }
        let value = match from {
            PowerState::D0Active => 0,
            PowerState::D1Standby => self.recovery_time_d1_to_d0_us,
            PowerState::D2Sleep => self.recovery_time_d2_to_d0_us,
            PowerState::D3Suspend => self.recovery_time_d3_to_d0_us,
        };
        Ok(value)
    }

    pub fn estimated_transition_us(
        &self,
        from: PowerState,
        to: PowerState,
    ) -> Result<u32, Uac3SpecError> {
        if !self.supports_state(from) {
            return Err(Uac3SpecError::UnsupportedPowerState {
                domain_id: self.domain_id,
                state: from,
            });
        }
        if !self.supports_state(to) {
            return Err(Uac3SpecError::UnsupportedPowerState {
                domain_id: self.domain_id,
                state: to,
            });
        }
        if from == to {
            return Ok(0);
        }
        if to.code() < from.code() {
            return self.recovery_time_to_d0_us(from);
        }
        let enter_us = match to {
            PowerState::D0Active => 0,
            PowerState::D1Standby => self.recovery_time_d1_to_d0_us / 2,
            PowerState::D2Sleep => self.recovery_time_d2_to_d0_us / 2,
            PowerState::D3Suspend => self.recovery_time_d3_to_d0_us / 2,
        };
        Ok(enter_us.max(10))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerTransitionRecord {
    pub domain_id: u8,
    pub from: PowerState,
    pub to: PowerState,
    pub latency_us: u32,
}

#[derive(Debug, Clone)]
pub struct PowerDomainController {
    total_budget_mw: u32,
    descriptors: BTreeMap<u8, PowerDomainDescriptor>,
    states: BTreeMap<u8, PowerState>,
    active_streams: BTreeMap<u8, BTreeSet<u8>>,
    history: Vec<PowerTransitionRecord>,
}

impl PowerDomainController {
    pub fn new(total_budget_mw: u32) -> Self {
        Self {
            total_budget_mw,
            descriptors: BTreeMap::new(),
            states: BTreeMap::new(),
            active_streams: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn register_domain(&mut self, desc: PowerDomainDescriptor) -> Result<(), Uac3SpecError> {
        desc.validate()?;
        if self.descriptors.contains_key(&desc.domain_id) {
            return Err(Uac3SpecError::DuplicateDomainId(desc.domain_id));
        }
        let id = desc.domain_id;
        let initial = if desc.supports_d3 {
            PowerState::D3Suspend
        } else if desc.supports_d2 {
            PowerState::D2Sleep
        } else if desc.supports_d1 {
            PowerState::D1Standby
        } else {
            PowerState::D0Active
        };
        self.descriptors.insert(id, desc);
        self.states.insert(id, initial);
        self.active_streams.insert(id, BTreeSet::new());
        Ok(())
    }

    pub fn current_state(&self, domain_id: u8) -> Result<PowerState, Uac3SpecError> {
        self.states
            .get(&domain_id)
            .copied()
            .ok_or(Uac3SpecError::DomainNotFound(domain_id))
    }

    pub fn attach_stream(&mut self, domain_id: u8, stream_id: u8) -> Result<(), Uac3SpecError> {
        if !self.descriptors.contains_key(&domain_id) {
            return Err(Uac3SpecError::DomainNotFound(domain_id));
        }
        let state = self.current_state(domain_id)?;
        if state != PowerState::D0Active {
            self.request_transition(domain_id, PowerState::D0Active)?;
        }
        if let Some(streams) = self.active_streams.get_mut(&domain_id) {
            streams.insert(stream_id);
        }
        Ok(())
    }

    pub fn detach_stream(&mut self, domain_id: u8, stream_id: u8) -> Result<bool, Uac3SpecError> {
        let streams = self
            .active_streams
            .get_mut(&domain_id)
            .ok_or(Uac3SpecError::DomainNotFound(domain_id))?;
        Ok(streams.remove(&stream_id))
    }

    pub fn request_transition(
        &mut self,
        domain_id: u8,
        target: PowerState,
    ) -> Result<PowerTransitionRecord, Uac3SpecError> {
        let desc = self
            .descriptors
            .get(&domain_id)
            .ok_or(Uac3SpecError::DomainNotFound(domain_id))?;
        if !desc.supports_state(target) {
            return Err(Uac3SpecError::UnsupportedPowerState {
                domain_id,
                state: target,
            });
        }
        let current = self.current_state(domain_id)?;
        if target.is_low_power()
            && self
                .active_streams
                .get(&domain_id)
                .is_some_and(|set| !set.is_empty())
        {
            return Err(Uac3SpecError::ActiveStreamPreventsSleep { domain_id, target });
        }
        if current != target {
            let current_domain_mw = desc.power_mw_for(current)?;
            let target_domain_mw = desc.power_mw_for(target)?;
            let current_total = self.total_power_mw()?;
            let projected_total = current_total
                .saturating_sub(current_domain_mw)
                .saturating_add(target_domain_mw);
            if projected_total > self.total_budget_mw {
                return Err(Uac3SpecError::PowerBudgetExceeded {
                    required_mw: projected_total,
                    budget_mw: self.total_budget_mw,
                });
            }
        }
        let latency_us = desc.estimated_transition_us(current, target)?;
        self.states.insert(domain_id, target);
        let record = PowerTransitionRecord {
            domain_id,
            from: current,
            to: target,
            latency_us,
        };
        self.history.push(record.clone());
        Ok(record)
    }

    pub fn total_power_mw(&self) -> Result<u32, Uac3SpecError> {
        let mut total: u32 = 0;
        for (id, desc) in &self.descriptors {
            let state = self
                .states
                .get(id)
                .copied()
                .ok_or(Uac3SpecError::DomainNotFound(*id))?;
            total = total.saturating_add(desc.power_mw_for(state)?);
        }
        Ok(total)
    }

    pub fn total_budget_mw(&self) -> u32 {
        self.total_budget_mw
    }

    pub fn history(&self) -> &[PowerTransitionRecord] {
        &self.history
    }

    pub fn domain_ids(&self) -> Vec<u8> {
        self.descriptors.keys().copied().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaddProfile {
    BasicIo,
    Headphone,
    Speaker,
    Microphone,
    Headset,
    HeadsetAdapter,
    Speakerphone,
}

impl BaddProfile {
    pub fn subclass_code(self) -> u8 {
        match self {
            Self::BasicIo => 0x20,
            Self::Headphone => 0x21,
            Self::Speaker => 0x22,
            Self::Microphone => 0x23,
            Self::Headset => 0x24,
            Self::HeadsetAdapter => 0x25,
            Self::Speakerphone => 0x26,
        }
    }

    pub fn from_subclass_code(code: u8) -> Result<Self, Uac3SpecError> {
        match code {
            0x20 => Ok(Self::BasicIo),
            0x21 => Ok(Self::Headphone),
            0x22 => Ok(Self::Speaker),
            0x23 => Ok(Self::Microphone),
            0x24 => Ok(Self::Headset),
            0x25 => Ok(Self::HeadsetAdapter),
            0x26 => Ok(Self::Speakerphone),
            other => Err(Uac3SpecError::InvalidBaddProfileCode(other)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BasicIo => "通用音频 I/O",
            Self::Headphone => "耳机",
            Self::Speaker => "扬声器",
            Self::Microphone => "麦克风",
            Self::Headset => "耳麦",
            Self::HeadsetAdapter => "耳麦适配器",
            Self::Speakerphone => "免提电话",
        }
    }

    pub fn requires_input_terminal(self) -> bool {
        true
    }

    pub fn requires_output_terminal(self) -> bool {
        true
    }

    pub fn requires_feature_unit(self) -> bool {
        !matches!(self, Self::BasicIo)
    }

    pub fn supports_sidetone(self) -> bool {
        matches!(
            self,
            Self::Headset | Self::HeadsetAdapter | Self::Speakerphone
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityKind {
    ClockSource,
    ClockSelector,
    InputTerminal,
    OutputTerminal,
    FeatureUnit,
    MixerUnit,
    SelectorUnit,
    Connector,
}

impl EntityKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::ClockSource => "时钟源",
            Self::ClockSelector => "时钟选择器",
            Self::InputTerminal => "输入终端",
            Self::OutputTerminal => "输出终端",
            Self::FeatureUnit => "功能单元",
            Self::MixerUnit => "混音单元",
            Self::SelectorUnit => "选择单元",
            Self::Connector => "连接器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyEntity {
    pub entity_id: u8,
    pub kind: EntityKind,
    pub domain_id: u8,
    pub clock_source_id: Option<u8>,
    pub source_ids: Vec<u8>,
    pub channels: u8,
    pub terminal_type: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaddDescriptorHeader {
    pub length: u8,
    pub descriptor_type: u8,
    pub descriptor_subtype: u8,
}

impl BaddDescriptorHeader {
    pub fn new(length: u8, descriptor_type: u8, descriptor_subtype: u8) -> Self {
        Self {
            length,
            descriptor_type,
            descriptor_subtype,
        }
    }

    pub fn to_bytes(self) -> [u8; 3] {
        [self.length, self.descriptor_type, self.descriptor_subtype]
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Uac3SpecError> {
        if bytes.len() < 3 {
            return Err(Uac3SpecError::InvalidDescriptorLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        Ok(Self {
            length: bytes[0],
            descriptor_type: bytes[1],
            descriptor_subtype: bytes[2],
        })
    }
}

const CS_INTERFACE_TYPE: u8 = 0x24;
const POWER_DOMAIN_SUBTYPE: u8 = 0x0F;
const POWER_DOMAIN_FIXED_HEADER_LEN: usize = 19;

pub fn encode_power_domain_descriptor(
    desc: &PowerDomainDescriptor,
) -> Result<Vec<u8>, Uac3SpecError> {
    desc.validate()?;
    let total_len = POWER_DOMAIN_FIXED_HEADER_LEN + desc.associated_entities.len();
    let len_u8 = u8::try_from(total_len).map_err(|_| Uac3SpecError::InvalidDescriptorLength {
        expected: 255,
        actual: total_len,
    })?;
    let mut flags: u8 = 0;
    if desc.supports_d1 {
        flags |= 0x01;
    }
    if desc.supports_d2 {
        flags |= 0x02;
    }
    if desc.supports_d3 {
        flags |= 0x04;
    }
    if desc.supports_remote_wakeup {
        flags |= 0x08;
    }
    let mut out = Vec::with_capacity(total_len);
    out.push(len_u8);
    out.push(CS_INTERFACE_TYPE);
    out.push(POWER_DOMAIN_SUBTYPE);
    out.push(desc.domain_id);
    out.push(flags);
    out.extend_from_slice(&desc.d0_power_mw.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.d1_power_mw.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.d2_power_mw.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.d3_power_mw.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.recovery_time_d1_to_d0_us.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.recovery_time_d2_to_d0_us.to_le_bytes()[..2]);
    out.extend_from_slice(&desc.recovery_time_d3_to_d0_us.to_le_bytes()[..2]);
    for &entity_id in &desc.associated_entities {
        out.push(entity_id);
    }
    Ok(out)
}

pub fn decode_power_domain_descriptor(
    bytes: &[u8],
) -> Result<PowerDomainDescriptor, Uac3SpecError> {
    let header = BaddDescriptorHeader::from_bytes(bytes)?;
    if header.descriptor_type != CS_INTERFACE_TYPE {
        return Err(Uac3SpecError::InvalidDescriptorType {
            expected: CS_INTERFACE_TYPE,
            actual: header.descriptor_type,
        });
    }
    if header.descriptor_subtype != POWER_DOMAIN_SUBTYPE {
        return Err(Uac3SpecError::InvalidDescriptorSubtype {
            expected: POWER_DOMAIN_SUBTYPE,
            actual: header.descriptor_subtype,
        });
    }
    if bytes.len() < POWER_DOMAIN_FIXED_HEADER_LEN || usize::from(header.length) != bytes.len() {
        return Err(Uac3SpecError::InvalidDescriptorLength {
            expected: POWER_DOMAIN_FIXED_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let domain_id = bytes[3];
    let flags = bytes[4];
    let d0_power_mw = u32::from(u16::from_le_bytes([bytes[5], bytes[6]]));
    let d1_power_mw = u32::from(u16::from_le_bytes([bytes[7], bytes[8]]));
    let d2_power_mw = u32::from(u16::from_le_bytes([bytes[9], bytes[10]]));
    let d3_power_mw = u32::from(u16::from_le_bytes([bytes[11], bytes[12]]));
    let recovery_time_d1_to_d0_us = u32::from(u16::from_le_bytes([bytes[13], bytes[14]]));
    let recovery_time_d2_to_d0_us = u32::from(u16::from_le_bytes([bytes[15], bytes[16]]));
    let recovery_time_d3_to_d0_us = u32::from(u16::from_le_bytes([bytes[17], bytes[18]]));
    let mut associated_entities = BTreeSet::new();
    for &entity_id in &bytes[POWER_DOMAIN_FIXED_HEADER_LEN..] {
        associated_entities.insert(entity_id);
    }
    let desc = PowerDomainDescriptor {
        domain_id,
        associated_entities,
        d0_power_mw,
        d1_power_mw,
        d2_power_mw,
        d3_power_mw,
        recovery_time_d1_to_d0_us,
        recovery_time_d2_to_d0_us,
        recovery_time_d3_to_d0_us,
        supports_d1: (flags & 0x01) != 0,
        supports_d2: (flags & 0x02) != 0,
        supports_d3: (flags & 0x04) != 0,
        supports_remote_wakeup: (flags & 0x08) != 0,
    };
    desc.validate()?;
    Ok(desc)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaddTopology {
    pub profile: BaddProfile,
    pub entities: BTreeMap<u8, TopologyEntity>,
    pub sample_rates_hz: BTreeSet<u32>,
    pub power_domains: BTreeSet<u8>,
}

impl BaddTopology {
    pub fn build_standard(
        profile: BaddProfile,
        channels: u8,
        sample_rate_hz: u32,
    ) -> Result<Self, Uac3SpecError> {
        if channels == 0 || channels > 32 {
            return Err(Uac3SpecError::InvalidChannelCount(channels));
        }
        if sample_rate_hz < 8_000 || sample_rate_hz > 384_000 {
            return Err(Uac3SpecError::InvalidSampleRate(sample_rate_hz));
        }
        let mut entities = BTreeMap::new();
        let mut power_domains = BTreeSet::new();
        power_domains.insert(1);
        let mut sample_rates_hz = BTreeSet::new();
        sample_rates_hz.insert(sample_rate_hz);

        entities.insert(
            1,
            TopologyEntity {
                entity_id: 1,
                kind: EntityKind::ClockSource,
                domain_id: 1,
                clock_source_id: None,
                source_ids: Vec::new(),
                channels: 0,
                terminal_type: None,
            },
        );
        entities.insert(
            2,
            TopologyEntity {
                entity_id: 2,
                kind: EntityKind::InputTerminal,
                domain_id: 1,
                clock_source_id: Some(1),
                source_ids: Vec::new(),
                channels,
                terminal_type: Some(0x0101),
            },
        );

        let output_source = if profile.requires_feature_unit() {
            entities.insert(
                3,
                TopologyEntity {
                    entity_id: 3,
                    kind: EntityKind::FeatureUnit,
                    domain_id: 1,
                    clock_source_id: Some(1),
                    source_ids: vec![2],
                    channels,
                    terminal_type: None,
                },
            );
            3
        } else {
            2
        };

        let out_type = match profile {
            BaddProfile::Headphone => 0x0302,
            BaddProfile::Speaker => 0x0301,
            BaddProfile::Microphone => 0x0101,
            BaddProfile::Headset | BaddProfile::HeadsetAdapter => 0x0402,
            BaddProfile::Speakerphone => 0x0403,
            BaddProfile::BasicIo => 0x0101,
        };
        entities.insert(
            4,
            TopologyEntity {
                entity_id: 4,
                kind: EntityKind::OutputTerminal,
                domain_id: 1,
                clock_source_id: Some(1),
                source_ids: vec![output_source],
                channels,
                terminal_type: Some(out_type),
            },
        );

        let topology = Self {
            profile,
            entities,
            sample_rates_hz,
            power_domains,
        };
        topology.validate()?;
        Ok(topology)
    }

    pub fn validate(&self) -> Result<(), Uac3SpecError> {
        if self.sample_rates_hz.is_empty() {
            return Err(Uac3SpecError::InvalidSampleRate(0));
        }
        for &rate in &self.sample_rates_hz {
            if !(8_000..=384_000).contains(&rate) {
                return Err(Uac3SpecError::InvalidSampleRate(rate));
            }
        }
        let mut has_input = false;
        let mut has_output = false;
        let mut has_feature = false;
        for (&key_id, entity) in &self.entities {
            if key_id == 0 || key_id != entity.entity_id {
                return Err(Uac3SpecError::InvalidEntityId(entity.entity_id));
            }
            if !self.power_domains.contains(&entity.domain_id) {
                return Err(Uac3SpecError::DomainMismatch {
                    entity_id: entity.entity_id,
                    domain_id: entity.domain_id,
                });
            }
            if let Some(clock_id) = entity.clock_source_id {
                let clock =
                    self.entities
                        .get(&clock_id)
                        .ok_or(Uac3SpecError::MissingClockSource {
                            entity_id: entity.entity_id,
                            clock_id,
                        })?;
                if !matches!(
                    clock.kind,
                    EntityKind::ClockSource | EntityKind::ClockSelector
                ) {
                    return Err(Uac3SpecError::MissingClockSource {
                        entity_id: entity.entity_id,
                        clock_id,
                    });
                }
            }
            for &src in &entity.source_ids {
                if !self.entities.contains_key(&src) {
                    return Err(Uac3SpecError::MissingSourceEntity {
                        entity_id: entity.entity_id,
                        source_id: src,
                    });
                }
            }
            match entity.kind {
                EntityKind::InputTerminal => {
                    has_input = true;
                    if entity.channels == 0 {
                        return Err(Uac3SpecError::InvalidChannelCount(0));
                    }
                }
                EntityKind::OutputTerminal => {
                    has_output = true;
                    if entity.channels == 0 {
                        return Err(Uac3SpecError::InvalidChannelCount(0));
                    }
                }
                EntityKind::FeatureUnit => {
                    has_feature = true;
                }
                EntityKind::ClockSource
                | EntityKind::ClockSelector
                | EntityKind::MixerUnit
                | EntityKind::SelectorUnit
                | EntityKind::Connector => {}
            }
        }
        if self.profile.requires_input_terminal() && !has_input {
            return Err(Uac3SpecError::MissingRequiredEntity {
                profile: self.profile,
                kind: EntityKind::InputTerminal,
            });
        }
        if self.profile.requires_output_terminal() && !has_output {
            return Err(Uac3SpecError::MissingRequiredEntity {
                profile: self.profile,
                kind: EntityKind::OutputTerminal,
            });
        }
        if self.profile.requires_feature_unit() && !has_feature {
            return Err(Uac3SpecError::MissingRequiredEntity {
                profile: self.profile,
                kind: EntityKind::FeatureUnit,
            });
        }
        let _ = self.topological_order()?;
        Ok(())
    }

    pub fn entities_in_domain(&self, domain_id: u8) -> Vec<u8> {
        self.entities
            .values()
            .filter(|entity| entity.domain_id == domain_id)
            .map(|entity| entity.entity_id)
            .collect()
    }

    pub fn topological_order(&self) -> Result<Vec<u8>, Uac3SpecError> {
        let mut color: BTreeMap<u8, u8> = BTreeMap::new();
        let mut order: Vec<u8> = Vec::with_capacity(self.entities.len());
        let ids: Vec<u8> = self.entities.keys().copied().collect();
        for id in ids {
            self.visit_topo(id, &mut color, &mut order)?;
        }
        Ok(order)
    }

    fn visit_topo(
        &self,
        id: u8,
        color: &mut BTreeMap<u8, u8>,
        order: &mut Vec<u8>,
    ) -> Result<(), Uac3SpecError> {
        match color.get(&id).copied().unwrap_or(0) {
            1 => return Err(Uac3SpecError::TopologyCycleDetected(id)),
            2 => return Ok(()),
            _ => {}
        }
        color.insert(id, 1);
        let entity = self
            .entities
            .get(&id)
            .ok_or(Uac3SpecError::EntityNotFound(id))?;
        for &src in &entity.source_ids {
            self.visit_topo(src, color, order)?;
        }
        color.insert(id, 2);
        order.push(id);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WakeTrigger {
    HostStreamStart,
    VoiceActivityDetected,
    ButtonPress,
    JackInsertion,
    TimerExpiry,
}

impl WakeTrigger {
    pub fn is_remote(self) -> bool {
        !matches!(self, Self::HostStreamStart)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HostStreamStart => "主机启动音频流",
            Self::VoiceActivityDetected => "语音活动检测唤醒",
            Self::ButtonPress => "按键唤醒",
            Self::JackInsertion => "插孔插入检测",
            Self::TimerExpiry => "定时器到期",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakePolicy {
    pub max_wake_latency_us: u32,
    pub idle_to_d1_ms: u32,
    pub d1_to_d2_ms: u32,
    pub d2_to_d3_ms: u32,
    pub allow_remote_wakeup: bool,
}

impl WakePolicy {
    pub fn validate(&self) -> Result<(), Uac3SpecError> {
        if self.max_wake_latency_us == 0 {
            return Err(Uac3SpecError::InvalidWakePolicy("最大唤醒延迟必须大于零"));
        }
        if self.idle_to_d1_ms == 0 {
            return Err(Uac3SpecError::InvalidWakePolicy(
                "进入 D1 的空闲阈值必须大于零",
            ));
        }
        if self.d1_to_d2_ms < self.idle_to_d1_ms || self.d2_to_d3_ms < self.d1_to_d2_ms {
            return Err(Uac3SpecError::InvalidWakePolicy(
                "空闲降功耗阈值必须满足 D1<=D2<=D3",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeDecision {
    pub domain_id: u8,
    pub trigger: WakeTrigger,
    pub from_state: PowerState,
    pub to_state: PowerState,
    pub estimated_latency_us: u32,
    pub within_budget: bool,
    pub requires_clock_relock: bool,
}

pub fn evaluate_idle_target(
    policy: &WakePolicy,
    desc: &PowerDomainDescriptor,
    idle_ms: u32,
) -> Result<PowerState, Uac3SpecError> {
    policy.validate()?;
    desc.validate()?;
    if idle_ms >= policy.d2_to_d3_ms && desc.supports_d3 {
        return Ok(PowerState::D3Suspend);
    }
    if idle_ms >= policy.d1_to_d2_ms && desc.supports_d2 {
        return Ok(PowerState::D2Sleep);
    }
    if idle_ms >= policy.idle_to_d1_ms && desc.supports_d1 {
        return Ok(PowerState::D1Standby);
    }
    Ok(PowerState::D0Active)
}

pub fn select_optimal_sleep_state(
    desc: &PowerDomainDescriptor,
    max_wake_latency_us: u32,
) -> Result<PowerState, Uac3SpecError> {
    desc.validate()?;
    if max_wake_latency_us == 0 {
        return Err(Uac3SpecError::InvalidWakePolicy("最大唤醒延迟必须大于零"));
    }
    if desc.supports_d3 && desc.recovery_time_d3_to_d0_us <= max_wake_latency_us {
        return Ok(PowerState::D3Suspend);
    }
    if desc.supports_d2 && desc.recovery_time_d2_to_d0_us <= max_wake_latency_us {
        return Ok(PowerState::D2Sleep);
    }
    if desc.supports_d1 && desc.recovery_time_d1_to_d0_us <= max_wake_latency_us {
        return Ok(PowerState::D1Standby);
    }
    Ok(PowerState::D0Active)
}

pub fn plan_wakeup(
    desc: &PowerDomainDescriptor,
    policy: &WakePolicy,
    current: PowerState,
    trigger: WakeTrigger,
) -> Result<WakeDecision, Uac3SpecError> {
    desc.validate()?;
    policy.validate()?;
    if trigger.is_remote() && (!policy.allow_remote_wakeup || !desc.supports_remote_wakeup) {
        return Err(Uac3SpecError::RemoteWakeupUnsupported(desc.domain_id));
    }
    let estimated_latency_us = desc.recovery_time_to_d0_us(current)?;
    let within_budget = estimated_latency_us <= policy.max_wake_latency_us;
    if !within_budget {
        return Err(Uac3SpecError::WakeLatencyExceeded {
            required_us: estimated_latency_us,
            limit_us: policy.max_wake_latency_us,
        });
    }
    let requires_clock_relock = matches!(current, PowerState::D2Sleep | PowerState::D3Suspend);
    Ok(WakeDecision {
        domain_id: desc.domain_id,
        trigger,
        from_state: current,
        to_state: PowerState::D0Active,
        estimated_latency_us,
        within_budget,
        requires_clock_relock,
    })
}

pub fn compute_average_power_mw(
    active_ms: u64,
    d1_ms: u64,
    d2_ms: u64,
    d3_ms: u64,
    desc: &PowerDomainDescriptor,
) -> Result<f64, Uac3SpecError> {
    desc.validate()?;
    let total_ms = active_ms
        .saturating_add(d1_ms)
        .saturating_add(d2_ms)
        .saturating_add(d3_ms);
    if total_ms == 0 {
        return Err(Uac3SpecError::ZeroTotalDuration);
    }
    let energy_mj = (active_ms as f64) * (desc.d0_power_mw as f64)
        + (d1_ms as f64) * (desc.d1_power_mw as f64)
        + (d2_ms as f64) * (desc.d2_power_mw as f64)
        + (d3_ms as f64) * (desc.d3_power_mw as f64);
    Ok(energy_mj / (total_ms as f64))
}

#[cfg(test)]
mod tests;
