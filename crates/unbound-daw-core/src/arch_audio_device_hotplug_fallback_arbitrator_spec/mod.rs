use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_MIN_SAMPLE_RATE: u32 = 8_000;
const DEFAULT_MAX_SAMPLE_RATE: u32 = 384_000;
const DEFAULT_MIN_BUFFER_FRAMES: u32 = 16;
const DEFAULT_MAX_BUFFER_FRAMES: u32 = 16_384;
const DEFAULT_MAX_AUDIT_RECORDS: usize = 256;
const DEFAULT_XRUN_DEGRADE_THRESHOLD: u32 = 8;
const DEFAULT_CROSSFADE_FRAMES: u32 = 256;
const NULL_FALLBACK_DEVICE_ID: &str = "virtual.null.fallback";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn new(raw: impl Into<String>) -> Result<Self, HotplugError> {
        let value = raw.into();
        validate_identifier(&value, "设备标识")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(pub String);

impl PortId {
    pub fn new(raw: impl Into<String>) -> Result<Self, HotplugError> {
        let value = raw.into();
        validate_identifier(&value, "端口标识")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PortId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionBusId(pub String);

impl SessionBusId {
    pub fn new(raw: impl Into<String>) -> Result<Self, HotplugError> {
        let value = raw.into();
        validate_identifier(&value, "会话总线标识")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionBusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceDriverKind {
    Wasapi,
    Asio,
    CoreAudio,
    Alsa,
    Jack,
    PipeWire,
    VirtualNull,
}

impl DeviceDriverKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wasapi => "WASAPI",
            Self::Asio => "ASIO",
            Self::CoreAudio => "CoreAudio",
            Self::Alsa => "ALSA",
            Self::Jack => "JACK",
            Self::PipeWire => "PipeWire",
            Self::VirtualNull => "VirtualNull",
        }
    }

    pub fn default_reliability_score(self) -> u32 {
        match self {
            Self::Asio => 90,
            Self::CoreAudio => 90,
            Self::Jack => 85,
            Self::PipeWire => 80,
            Self::Wasapi => 75,
            Self::Alsa => 70,
            Self::VirtualNull => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Mono,
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    SurroundLeft,
    SurroundRight,
    SideLeft,
    SideRight,
    HeadphoneLeft,
    HeadphoneRight,
    Aux(u16),
}

impl ChannelRole {
    pub fn is_compatible_with(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        matches!(
            (self, target),
            (Self::FrontLeft, Self::HeadphoneLeft)
                | (Self::HeadphoneLeft, Self::FrontLeft)
                | (Self::FrontRight, Self::HeadphoneRight)
                | (Self::HeadphoneRight, Self::FrontRight)
                | (Self::Mono, Self::FrontLeft)
                | (Self::Mono, Self::Center)
                | (Self::FrontLeft, Self::Mono)
                | (Self::Center, Self::Mono)
                | (Self::SurroundLeft, Self::SideLeft)
                | (Self::SideLeft, Self::SurroundLeft)
                | (Self::SurroundRight, Self::SideRight)
                | (Self::SideRight, Self::SurroundRight)
        )
    }

    pub fn label(self) -> String {
        match self {
            Self::Mono => "Mono".to_string(),
            Self::FrontLeft => "FL".to_string(),
            Self::FrontRight => "FR".to_string(),
            Self::Center => "C".to_string(),
            Self::Lfe => "LFE".to_string(),
            Self::SurroundLeft => "SL".to_string(),
            Self::SurroundRight => "SR".to_string(),
            Self::SideLeft => "SDL".to_string(),
            Self::SideRight => "SDR".to_string(),
            Self::HeadphoneLeft => "HPL".to_string(),
            Self::HeadphoneRight => "HPR".to_string(),
            Self::Aux(idx) => format!("AUX{idx}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceHealthState {
    Online,
    Degraded,
    Suspended,
    Removed,
    Quarantined,
}

impl DeviceHealthState {
    pub fn is_selectable(self) -> bool {
        matches!(self, Self::Online | Self::Degraded)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Online => "在线",
            Self::Degraded => "降级",
            Self::Suspended => "挂起",
            Self::Removed => "已拔出",
            Self::Quarantined => "已隔离",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugError {
    EmptyField {
        field: String,
    },
    InvalidIdentifier {
        field: String,
        value: String,
    },
    InvalidPolicy {
        reason: String,
    },
    InvalidDeviceDescriptor {
        device_id: String,
        reason: String,
    },
    InvalidBusBinding {
        bus_id: String,
        reason: String,
    },
    DuplicatePortId {
        device_id: String,
        port_id: String,
    },
    DuplicatePhysicalChannel {
        device_id: String,
        direction: PortDirection,
        physical_index: u32,
    },
    DeviceNotFound {
        device_id: String,
    },
    DeviceUnavailable {
        device_id: String,
        state: DeviceHealthState,
    },
    NoAvailableFallbackDevice,
    NonMonotonicEventSequence {
        previous_seq: u64,
        incoming_seq: u64,
    },
    ChannelShortage {
        bus_id: String,
        required: usize,
        mapped: usize,
    },
    SampleRateNegotiationFailed {
        device_id: String,
        reason: String,
    },
    PortConflict {
        device_id: String,
        port_id: String,
        existing_bus: String,
        incoming_bus: String,
    },
    RollbackUnavailable,
    ManifestIntegrityMismatch {
        required_hash: String,
        actual: String,
    },
}

impl fmt::Display for HotplugError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段不能为空：{field}"),
            Self::InvalidIdentifier { field, value } => {
                write!(f, "标识符非法（{field}）：{value}")
            }
            Self::InvalidPolicy { reason } => write!(f, "仲裁策略无效：{reason}"),
            Self::InvalidDeviceDescriptor { device_id, reason } => {
                write!(f, "设备描述无效（{device_id}）：{reason}")
            }
            Self::InvalidBusBinding { bus_id, reason } => {
                write!(f, "总线绑定无效（{bus_id}）：{reason}")
            }
            Self::DuplicatePortId { device_id, port_id } => {
                write!(f, "设备 {device_id} 存在重复端口标识：{port_id}")
            }
            Self::DuplicatePhysicalChannel {
                device_id,
                direction,
                physical_index,
            } => write!(
                f,
                "设备 {device_id} 在{}方向存在重复物理通道索引：{physical_index}",
                direction.label()
            ),
            Self::DeviceNotFound { device_id } => {
                write!(f, "未找到指定音频设备：{device_id}")
            }
            Self::DeviceUnavailable { device_id, state } => {
                write!(
                    f,
                    "音频设备 {device_id} 当前不可用，状态为：{}",
                    state.label()
                )
            }
            Self::NoAvailableFallbackDevice => {
                write!(f, "没有可用的回退音频设备，且未启用虚拟静音兜底")
            }
            Self::NonMonotonicEventSequence {
                previous_seq,
                incoming_seq,
            } => write!(
                f,
                "热插拔事件序号非单调递增：上一序号 {previous_seq}，收到序号 {incoming_seq}"
            ),
            Self::ChannelShortage {
                bus_id,
                required,
                mapped,
            } => write!(
                f,
                "总线 {bus_id} 可映射通道不足：需要 {required} 通道，实际仅映射 {mapped} 通道"
            ),
            Self::SampleRateNegotiationFailed { device_id, reason } => {
                write!(f, "设备 {device_id} 采样率协商失败：{reason}")
            }
            Self::PortConflict {
                device_id,
                port_id,
                existing_bus,
                incoming_bus,
            } => write!(
                f,
                "设备 {device_id} 端口 {port_id} 发生冲突：已被总线 {existing_bus} 占用，总线 {incoming_bus} 无法重复映射"
            ),
            Self::RollbackUnavailable => write!(f, "当前没有可回滚的历史仲裁快照"),
            Self::ManifestIntegrityMismatch {
                required_hash,
                actual,
            } => {
                write!(
                    f,
                    "仲裁清单校验和不匹配：期望 {required_hash}，实际 {actual}"
                )
            }
        }
    }
}

impl std::error::Error for HotplugError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePortDescriptor {
    pub port_id: PortId,
    pub direction: PortDirection,
    pub physical_index: u32,
    pub role: ChannelRole,
    pub exclusive: bool,
    pub label: String,
}

impl DevicePortDescriptor {
    pub fn new(
        port_id: PortId,
        direction: PortDirection,
        physical_index: u32,
        role: ChannelRole,
        exclusive: bool,
        label: impl Into<String>,
    ) -> Result<Self, HotplugError> {
        let name = label.into();
        if name.trim().is_empty() {
            return Err(HotplugError::EmptyField {
                field: "端口标签".to_string(),
            });
        }
        Ok(Self {
            port_id,
            direction,
            physical_index,
            role,
            exclusive,
            label: name,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceDescriptor {
    pub device_id: DeviceId,
    pub display_name: String,
    pub vendor: String,
    pub driver: DeviceDriverKind,
    pub health: DeviceHealthState,
    pub priority_weight: u32,
    pub supported_sample_rates: BTreeSet<u32>,
    pub default_sample_rate: u32,
    pub supported_buffer_sizes: BTreeSet<u32>,
    pub default_buffer_size: u32,
    pub ports: Vec<DevicePortDescriptor>,
    pub is_built_in: bool,
    pub is_hotpluggable: bool,
    pub xrun_count: u32,
    pub last_event_seq: u64,
}

impl AudioDeviceDescriptor {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.display_name.trim().is_empty() {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "显示名称不能为空".to_string(),
            });
        }
        if self.vendor.trim().is_empty() {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "厂商标识不能为空".to_string(),
            });
        }
        if self.supported_sample_rates.is_empty() {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "支持的采样率集合不能为空".to_string(),
            });
        }
        if !self
            .supported_sample_rates
            .contains(&self.default_sample_rate)
        {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "默认采样率不在支持集合内".to_string(),
            });
        }
        for &rate in &self.supported_sample_rates {
            if rate == 0 {
                return Err(HotplugError::InvalidDeviceDescriptor {
                    device_id: self.device_id.to_string(),
                    reason: "采样率必须大于零".to_string(),
                });
            }
        }
        if self.supported_buffer_sizes.is_empty() {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "支持的缓冲帧集合不能为空".to_string(),
            });
        }
        if !self
            .supported_buffer_sizes
            .contains(&self.default_buffer_size)
        {
            return Err(HotplugError::InvalidDeviceDescriptor {
                device_id: self.device_id.to_string(),
                reason: "默认缓冲帧大小不在支持集合内".to_string(),
            });
        }
        for &frames in &self.supported_buffer_sizes {
            if frames == 0 {
                return Err(HotplugError::InvalidDeviceDescriptor {
                    device_id: self.device_id.to_string(),
                    reason: "缓冲帧大小必须大于零".to_string(),
                });
            }
        }
        let mut seen_port_ids: BTreeSet<&str> = BTreeSet::new();
        let mut seen_phys: BTreeSet<(PortDirection, u32)> = BTreeSet::new();
        for port in &self.ports {
            if !seen_port_ids.insert(port.port_id.as_str()) {
                return Err(HotplugError::DuplicatePortId {
                    device_id: self.device_id.to_string(),
                    port_id: port.port_id.to_string(),
                });
            }
            if !seen_phys.insert((port.direction, port.physical_index)) {
                return Err(HotplugError::DuplicatePhysicalChannel {
                    device_id: self.device_id.to_string(),
                    direction: port.direction,
                    physical_index: port.physical_index,
                });
            }
        }
        Ok(())
    }

    pub fn ports_by_direction(&self, direction: PortDirection) -> Vec<&DevicePortDescriptor> {
        let mut matched: Vec<&DevicePortDescriptor> = self
            .ports
            .iter()
            .filter(|p| p.direction == direction)
            .collect();
        matched.sort_by_key(|p| (p.physical_index, p.port_id.as_str()));
        matched
    }

    pub fn virtual_null_device(sample_rate: u32, buffer_size: u32) -> Result<Self, HotplugError> {
        let mut rates = BTreeSet::new();
        rates.insert(sample_rate);
        rates.insert(48_000);
        let mut buffers = BTreeSet::new();
        buffers.insert(buffer_size);
        buffers.insert(256);
        let dev = Self {
            device_id: DeviceId::new(NULL_FALLBACK_DEVICE_ID)?,
            display_name: "虚拟静音兜底设备".to_string(),
            vendor: "UnboundDAW".to_string(),
            driver: DeviceDriverKind::VirtualNull,
            health: DeviceHealthState::Online,
            priority_weight: 0,
            supported_sample_rates: rates,
            default_sample_rate: sample_rate,
            supported_buffer_sizes: buffers,
            default_buffer_size: buffer_size,
            ports: vec![
                DevicePortDescriptor::new(
                    PortId::new("null.out.0")?,
                    PortDirection::Output,
                    0,
                    ChannelRole::FrontLeft,
                    false,
                    "静音输出左声道",
                )?,
                DevicePortDescriptor::new(
                    PortId::new("null.out.1")?,
                    PortDirection::Output,
                    1,
                    ChannelRole::FrontRight,
                    false,
                    "静音输出右声道",
                )?,
                DevicePortDescriptor::new(
                    PortId::new("null.in.0")?,
                    PortDirection::Input,
                    0,
                    ChannelRole::FrontLeft,
                    false,
                    "静音输入左声道",
                )?,
                DevicePortDescriptor::new(
                    PortId::new("null.in.1")?,
                    PortDirection::Input,
                    1,
                    ChannelRole::FrontRight,
                    false,
                    "静音输入右声道",
                )?,
            ],
            is_built_in: true,
            is_hotpluggable: false,
            xrun_count: 0,
            last_event_seq: 0,
        };
        dev.validate()?;
        Ok(dev)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusBinding {
    pub bus_id: SessionBusId,
    pub bus_name: String,
    pub direction: PortDirection,
    pub required_roles: Vec<ChannelRole>,
    pub preferred_device_id: Option<DeviceId>,
    pub preferred_port_ids: Vec<PortId>,
    pub is_critical_monitor: bool,
    pub allow_silence_fallback: bool,
}

impl BusBinding {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.bus_name.trim().is_empty() {
            return Err(HotplugError::InvalidBusBinding {
                bus_id: self.bus_id.to_string(),
                reason: "总线名称不能为空".to_string(),
            });
        }
        if self.required_roles.is_empty() {
            return Err(HotplugError::InvalidBusBinding {
                bus_id: self.bus_id.to_string(),
                reason: "总线至少需要声明一个声道角色".to_string(),
            });
        }
        if !self.preferred_port_ids.is_empty()
            && self.preferred_port_ids.len() != self.required_roles.len()
        {
            return Err(HotplugError::InvalidBusBinding {
                bus_id: self.bus_id.to_string(),
                reason: "首选端口数量必须与要求声道角色数量一致或留空".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackSelectionMode {
    StrictPreferredOrder,
    LowestLatency,
    HighestSampleRateMatch,
    BuiltInFirst,
    WeightedScore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateNegotiationPolicy {
    KeepSessionRate,
    PreferCommonHighest,
    AllowDeviceDefaultFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortRemapPolicy {
    ExactRoleOnly,
    SemanticRoleThenIndex,
    SequentialIndexFallback,
    MuteUnmapped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMismatchPolicy {
    RejectOnShortage,
    DownmixToMono,
    PadSilenceForMissing,
    DropExtraChannels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReclaimPolicy {
    ImmediateReclaim,
    StableAfterEvents(u32),
    ManualReclaimOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationPolicy {
    pub selection_mode: FallbackSelectionMode,
    pub rate_policy: SampleRateNegotiationPolicy,
    pub port_remap_policy: PortRemapPolicy,
    pub channel_mismatch_policy: ChannelMismatchPolicy,
    pub reclaim_policy: ReclaimPolicy,
    pub preferred_device_order: Vec<DeviceId>,
    pub quarantine_blacklist: BTreeSet<DeviceId>,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub max_buffer_frames: u32,
    pub xrun_degrade_threshold: u32,
    pub allow_null_fallback: bool,
    pub forbid_port_conflict: bool,
    pub crossfade_frames: u32,
    pub max_audit_records: usize,
}

impl Default for ArbitrationPolicy {
    fn default() -> Self {
        Self {
            selection_mode: FallbackSelectionMode::WeightedScore,
            rate_policy: SampleRateNegotiationPolicy::KeepSessionRate,
            port_remap_policy: PortRemapPolicy::SemanticRoleThenIndex,
            channel_mismatch_policy: ChannelMismatchPolicy::PadSilenceForMissing,
            reclaim_policy: ReclaimPolicy::ImmediateReclaim,
            preferred_device_order: Vec::new(),
            quarantine_blacklist: BTreeSet::new(),
            min_sample_rate: DEFAULT_MIN_SAMPLE_RATE,
            max_sample_rate: DEFAULT_MAX_SAMPLE_RATE,
            max_buffer_frames: DEFAULT_MAX_BUFFER_FRAMES,
            xrun_degrade_threshold: DEFAULT_XRUN_DEGRADE_THRESHOLD,
            allow_null_fallback: true,
            forbid_port_conflict: true,
            crossfade_frames: DEFAULT_CROSSFADE_FRAMES,
            max_audit_records: DEFAULT_MAX_AUDIT_RECORDS,
        }
    }
}

impl ArbitrationPolicy {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.min_sample_rate == 0 || self.min_sample_rate > self.max_sample_rate {
            return Err(HotplugError::InvalidPolicy {
                reason: "最小采样率必须大于零且不高于最大采样率".to_string(),
            });
        }
        if self.max_buffer_frames < DEFAULT_MIN_BUFFER_FRAMES {
            return Err(HotplugError::InvalidPolicy {
                reason: "最大缓冲帧大小不能低于 16 帧".to_string(),
            });
        }
        if self.max_audit_records == 0 {
            return Err(HotplugError::InvalidPolicy {
                reason: "最大审计记录数量必须大于零".to_string(),
            });
        }
        if let ReclaimPolicy::StableAfterEvents(count) = self.reclaim_policy
            && count == 0
        {
            return Err(HotplugError::InvalidPolicy {
                reason: "稳定回收事件计数阈值必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEventKind {
    DeviceArrived(AudioDeviceDescriptor),
    DeviceRemoved {
        device_id: DeviceId,
        reason: String,
    },
    DeviceDegraded {
        device_id: DeviceId,
        xrun_count: u32,
        reason: String,
    },
    DeviceRecovered {
        device_id: DeviceId,
    },
    DeviceSampleRatesChanged {
        device_id: DeviceId,
        supported_rates: BTreeSet<u32>,
        default_rate: u32,
    },
    DeviceBufferSizesChanged {
        device_id: DeviceId,
        supported_sizes: BTreeSet<u32>,
        default_size: u32,
    },
    SessionPreferredDeviceChanged {
        device_id: DeviceId,
    },
    ManualSwitchRequested {
        device_id: DeviceId,
    },
    QuarantineDevice {
        device_id: DeviceId,
        reason: String,
    },
    ClearQuarantine {
        device_id: DeviceId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugEvent {
    pub seq: u64,
    pub kind: HotplugEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingStrategy {
    ExactId,
    ExactRole,
    CompatibleRole,
    SequentialIndex,
    MonoFoldDown,
    VirtualSilence,
}

impl MappingStrategy {
    pub fn label(self) -> &'static str {
        match self {
            Self::ExactId => "精确端口标识",
            Self::ExactRole => "精确声道角色",
            Self::CompatibleRole => "兼容声道角色",
            Self::SequentialIndex => "顺序物理索引",
            Self::MonoFoldDown => "单声道折叠混缩",
            Self::VirtualSilence => "虚拟静音填充",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortMappingEntry {
    pub bus_id: SessionBusId,
    pub logical_channel: usize,
    pub logical_role: ChannelRole,
    pub target_device_id: DeviceId,
    pub target_port_id: Option<PortId>,
    pub physical_index: Option<u32>,
    pub strategy: MappingStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmappedChannelRecord {
    pub bus_id: SessionBusId,
    pub logical_channel: usize,
    pub logical_role: ChannelRole,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusRemapOutcome {
    pub bus_id: SessionBusId,
    pub direction: PortDirection,
    pub target_device_id: DeviceId,
    pub mappings: Vec<PortMappingEntry>,
    pub unmapped: Vec<UnmappedChannelRecord>,
    pub dropped_extra_ports: usize,
    pub silence_padded_channels: usize,
    pub fully_mapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRemapPlan {
    pub active_device_id: DeviceId,
    pub bus_outcomes: BTreeMap<SessionBusId, BusRemapOutcome>,
    pub total_mapped_channels: usize,
    pub total_silence_channels: usize,
    pub total_unmapped_channels: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedStreamFormat {
    pub device_id: DeviceId,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub resampling_required: bool,
    pub estimated_latency_us: u64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateScore {
    pub device_id: DeviceId,
    pub score: i64,
    pub health: DeviceHealthState,
    pub matched_preferred_rank: Option<usize>,
    pub matches_session_rate: bool,
    pub estimated_latency_us: u64,
    pub rejection_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchAction {
    NoChange,
    SwitchedToFallback,
    ReclaimedPreferred,
    SwitchedToManual,
    SwitchedToNullFallback,
    RemappedInPlace,
    DeferredForStability,
}

impl SwitchAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::NoChange => "保持不变",
            Self::SwitchedToFallback => "已切换至回退设备",
            Self::ReclaimedPreferred => "已回收至首选设备",
            Self::SwitchedToManual => "已按手动请求切换",
            Self::SwitchedToNullFallback => "已降级至虚拟静音兜底",
            Self::RemappedInPlace => "原设备端口重映射",
            Self::DeferredForStability => "等待稳定期延迟回切",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationDecision {
    pub event_seq: u64,
    pub action: SwitchAction,
    pub previous_device_id: Option<DeviceId>,
    pub active_device_id: DeviceId,
    pub candidate_scores: Vec<CandidateScore>,
    pub stream_format: NegotiatedStreamFormat,
    pub remap_plan: PortRemapPlan,
    pub crossfade_frames: u32,
    pub reason: String,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArbitratorSnapshot {
    devices: BTreeMap<DeviceId, AudioDeviceDescriptor>,
    active_device_id: Option<DeviceId>,
    preferred_device_id: Option<DeviceId>,
    last_event_seq: u64,
    pending_reclaim_device: Option<DeviceId>,
    pending_reclaim_stability: u32,
    last_remap_plan: Option<PortRemapPlan>,
}

#[derive(Debug, Clone)]
pub struct HotplugArbitrator {
    policy: ArbitrationPolicy,
    session_sample_rate: u32,
    session_buffer_frames: u32,
    devices: BTreeMap<DeviceId, AudioDeviceDescriptor>,
    bus_bindings: BTreeMap<SessionBusId, BusBinding>,
    active_device_id: Option<DeviceId>,
    preferred_device_id: Option<DeviceId>,
    last_event_seq: u64,
    pending_reclaim_device: Option<DeviceId>,
    pending_reclaim_stability: u32,
    last_remap_plan: Option<PortRemapPlan>,
    audit_log: Vec<ArbitrationDecision>,
    snapshots: Vec<ArbitratorSnapshot>,
}

impl HotplugArbitrator {
    pub fn new(
        policy: ArbitrationPolicy,
        session_sample_rate: u32,
        session_buffer_frames: u32,
    ) -> Result<Self, HotplugError> {
        policy.validate()?;
        if session_sample_rate < policy.min_sample_rate
            || session_sample_rate > policy.max_sample_rate
        {
            return Err(HotplugError::InvalidPolicy {
                reason: "会话采样率超出策略允许范围".to_string(),
            });
        }
        if session_buffer_frames == 0 || session_buffer_frames > policy.max_buffer_frames {
            return Err(HotplugError::InvalidPolicy {
                reason: "会话缓冲帧大小超出策略允许范围".to_string(),
            });
        }
        Ok(Self {
            policy,
            session_sample_rate,
            session_buffer_frames,
            devices: BTreeMap::new(),
            bus_bindings: BTreeMap::new(),
            active_device_id: None,
            preferred_device_id: None,
            last_event_seq: 0,
            pending_reclaim_device: None,
            pending_reclaim_stability: 0,
            last_remap_plan: None,
            audit_log: Vec::new(),
            snapshots: Vec::new(),
        })
    }

    pub fn policy(&self) -> &ArbitrationPolicy {
        &self.policy
    }

    pub fn active_device_id(&self) -> Option<&DeviceId> {
        self.active_device_id.as_ref()
    }

    pub fn preferred_device_id(&self) -> Option<&DeviceId> {
        self.preferred_device_id.as_ref()
    }

    pub fn devices(&self) -> &BTreeMap<DeviceId, AudioDeviceDescriptor> {
        &self.devices
    }

    pub fn audit_log(&self) -> &[ArbitrationDecision] {
        &self.audit_log
    }

    pub fn last_remap_plan(&self) -> Option<&PortRemapPlan> {
        self.last_remap_plan.as_ref()
    }

    pub fn register_bus_binding(&mut self, binding: BusBinding) -> Result<(), HotplugError> {
        binding.validate()?;
        self.bus_bindings.insert(binding.bus_id.clone(), binding);
        Ok(())
    }

    pub fn set_preferred_device(&mut self, device_id: Option<DeviceId>) {
        self.preferred_device_id = device_id;
    }

    pub fn apply_event(
        &mut self,
        event: HotplugEvent,
    ) -> Result<ArbitrationDecision, HotplugError> {
        if self.last_event_seq > 0 && event.seq <= self.last_event_seq {
            return Err(HotplugError::NonMonotonicEventSequence {
                previous_seq: self.last_event_seq,
                incoming_seq: event.seq,
            });
        }

        let snapshot = self.capture_snapshot();
        let previous_active = self.active_device_id.clone();
        let seq = event.seq;
        let reason_prefix: String;
        let mut force_manual_target: Option<DeviceId> = None;
        let mut check_reclaim_for: Option<DeviceId> = None;
        let mut force_inplace_remap = false;

        match event.kind {
            HotplugEventKind::DeviceArrived(mut desc) => {
                desc.validate()?;
                desc.last_event_seq = seq;
                if self.policy.quarantine_blacklist.contains(&desc.device_id) {
                    desc.health = DeviceHealthState::Quarantined;
                }
                let arrived_id = desc.device_id.clone();
                self.devices.insert(arrived_id.clone(), desc);
                if self.preferred_device_id.is_none()
                    && arrived_id.as_str() != NULL_FALLBACK_DEVICE_ID
                {
                    self.preferred_device_id = Some(arrived_id.clone());
                }
                reason_prefix = format!("设备已接入：{arrived_id}");
                check_reclaim_for = Some(arrived_id);
            }
            HotplugEventKind::DeviceRemoved { device_id, reason } => {
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                dev.health = DeviceHealthState::Removed;
                dev.last_event_seq = seq;
                if self.pending_reclaim_device.as_ref() == Some(&device_id) {
                    self.pending_reclaim_device = None;
                    self.pending_reclaim_stability = 0;
                }
                reason_prefix = format!("设备已拔出：{device_id}（{reason}）");
            }
            HotplugEventKind::DeviceDegraded {
                device_id,
                xrun_count,
                reason,
            } => {
                let threshold = self.policy.xrun_degrade_threshold;
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                dev.xrun_count = dev.xrun_count.saturating_add(xrun_count);
                dev.last_event_seq = seq;
                if dev.xrun_count >= threshold {
                    dev.health = DeviceHealthState::Quarantined;
                    reason_prefix = format!(
                        "设备 {device_id} 累计欠载 {0} 次达到阈值 {threshold}，已自动隔离（{reason}）",
                        dev.xrun_count
                    );
                } else {
                    dev.health = DeviceHealthState::Degraded;
                    reason_prefix =
                        format!("设备 {device_id} 性能降级（新增欠载 {xrun_count} 次）：{reason}");
                }
            }
            HotplugEventKind::DeviceRecovered { device_id } => {
                let blacklisted = self.policy.quarantine_blacklist.contains(&device_id);
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                dev.last_event_seq = seq;
                if blacklisted {
                    dev.health = DeviceHealthState::Quarantined;
                    reason_prefix = format!("设备 {device_id} 位于黑名单中，保持隔离状态");
                } else {
                    dev.health = DeviceHealthState::Online;
                    dev.xrun_count = 0;
                    reason_prefix = format!("设备已恢复在线：{device_id}");
                    check_reclaim_for = Some(device_id);
                }
            }
            HotplugEventKind::DeviceSampleRatesChanged {
                device_id,
                supported_rates,
                default_rate,
            } => {
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                if supported_rates.is_empty() || !supported_rates.contains(&default_rate) {
                    return Err(HotplugError::InvalidDeviceDescriptor {
                        device_id: device_id.to_string(),
                        reason: "更新后的采样率集合为空或不包含默认采样率".to_string(),
                    });
                }
                dev.supported_sample_rates = supported_rates;
                dev.default_sample_rate = default_rate;
                dev.last_event_seq = seq;
                force_inplace_remap = self.active_device_id.as_ref() == Some(&device_id);
                reason_prefix = format!("设备 {device_id} 采样率集合已变更");
            }
            HotplugEventKind::DeviceBufferSizesChanged {
                device_id,
                supported_sizes,
                default_size,
            } => {
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                if supported_sizes.is_empty() || !supported_sizes.contains(&default_size) {
                    return Err(HotplugError::InvalidDeviceDescriptor {
                        device_id: device_id.to_string(),
                        reason: "更新后的缓冲帧集合为空或不包含默认缓冲帧".to_string(),
                    });
                }
                dev.supported_buffer_sizes = supported_sizes;
                dev.default_buffer_size = default_size;
                dev.last_event_seq = seq;
                force_inplace_remap = self.active_device_id.as_ref() == Some(&device_id);
                reason_prefix = format!("设备 {device_id} 缓冲帧集合已变更");
            }
            HotplugEventKind::SessionPreferredDeviceChanged { device_id } => {
                self.preferred_device_id = Some(device_id.clone());
                reason_prefix = format!("会话首选设备已变更为：{device_id}");
                check_reclaim_for = Some(device_id);
            }
            HotplugEventKind::ManualSwitchRequested { device_id } => {
                let dev =
                    self.devices
                        .get(&device_id)
                        .ok_or_else(|| HotplugError::DeviceNotFound {
                            device_id: device_id.to_string(),
                        })?;
                if !dev.health.is_selectable() {
                    return Err(HotplugError::DeviceUnavailable {
                        device_id: device_id.to_string(),
                        state: dev.health,
                    });
                }
                force_manual_target = Some(device_id.clone());
                reason_prefix = format!("手动切换至设备：{device_id}");
            }
            HotplugEventKind::QuarantineDevice { device_id, reason } => {
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                dev.health = DeviceHealthState::Quarantined;
                dev.last_event_seq = seq;
                self.policy.quarantine_blacklist.insert(device_id.clone());
                reason_prefix = format!("设备 {device_id} 已被手动隔离（{reason}）");
            }
            HotplugEventKind::ClearQuarantine { device_id } => {
                self.policy.quarantine_blacklist.remove(&device_id);
                let dev = self.devices.get_mut(&device_id).ok_or_else(|| {
                    HotplugError::DeviceNotFound {
                        device_id: device_id.to_string(),
                    }
                })?;
                dev.health = DeviceHealthState::Online;
                dev.xrun_count = 0;
                dev.last_event_seq = seq;
                reason_prefix = format!("设备 {device_id} 已解除隔离并恢复在线");
                check_reclaim_for = Some(device_id);
            }
        }

        self.last_event_seq = seq;

        let candidate_scores = self.score_all_candidates();
        let best_selectable = candidate_scores
            .iter()
            .find(|c| c.rejection_reason.is_none())
            .map(|c| c.device_id.clone());

        let (selected_id, action, decision_note) = if let Some(manual_id) = force_manual_target {
            self.pending_reclaim_device = None;
            self.pending_reclaim_stability = 0;
            (
                manual_id,
                SwitchAction::SwitchedToManual,
                format!("{reason_prefix}，直接切换生效"),
            )
        } else {
            let current_valid = match &previous_active {
                Some(prev) => match self.devices.get(prev) {
                    Some(d) => {
                        d.health.is_selectable() && !self.policy.quarantine_blacklist.contains(prev)
                    }
                    None => false,
                },
                None => false,
            };

            if !current_valid {
                self.pending_reclaim_device = None;
                self.pending_reclaim_stability = 0;
                match best_selectable {
                    Some(next_id) => {
                        let act = if next_id.as_str() == NULL_FALLBACK_DEVICE_ID {
                            SwitchAction::SwitchedToNullFallback
                        } else if self.preferred_device_id.as_ref() == Some(&next_id) {
                            SwitchAction::ReclaimedPreferred
                        } else {
                            SwitchAction::SwitchedToFallback
                        };
                        (
                            next_id,
                            act,
                            format!("{reason_prefix}，当前设备不可用，已自动仲裁切换"),
                        )
                    }
                    None => {
                        if self.policy.allow_null_fallback {
                            let null_dev = AudioDeviceDescriptor::virtual_null_device(
                                self.session_sample_rate,
                                self.session_buffer_frames,
                            )?;
                            let null_id = null_dev.device_id.clone();
                            self.devices.insert(null_id.clone(), null_dev);
                            (
                                null_id,
                                SwitchAction::SwitchedToNullFallback,
                                format!("{reason_prefix}，无物理可用设备，已启用虚拟静音兜底"),
                            )
                        } else {
                            self.restore_snapshot(snapshot);
                            return Err(HotplugError::NoAvailableFallbackDevice);
                        }
                    }
                }
            } else {
                let current_id = match previous_active.clone() {
                    Some(id) => id,
                    None => {
                        self.restore_snapshot(snapshot);
                        return Err(HotplugError::NoAvailableFallbackDevice);
                    }
                };
                let preferred_candidate = self.preferred_device_id.clone().filter(|pref_id| {
                    pref_id != &current_id
                        && match self.devices.get(pref_id) {
                            Some(d) => {
                                d.health.is_selectable()
                                    && !self.policy.quarantine_blacklist.contains(pref_id)
                            }
                            None => false,
                        }
                });

                if let Some(pref_id) = preferred_candidate {
                    let triggered_by_reclaim_event = check_reclaim_for.as_ref() == Some(&pref_id)
                        || self.pending_reclaim_device.as_ref() == Some(&pref_id);
                    if triggered_by_reclaim_event {
                        match self.policy.reclaim_policy {
                            ReclaimPolicy::ImmediateReclaim => {
                                self.pending_reclaim_device = None;
                                self.pending_reclaim_stability = 0;
                                (
                                    pref_id,
                                    SwitchAction::ReclaimedPreferred,
                                    format!("{reason_prefix}，按立即回收策略切回首选设备"),
                                )
                            }
                            ReclaimPolicy::StableAfterEvents(required_events) => {
                                if self.pending_reclaim_device.as_ref() == Some(&pref_id) {
                                    self.pending_reclaim_stability =
                                        self.pending_reclaim_stability.saturating_add(1);
                                } else {
                                    self.pending_reclaim_device = Some(pref_id.clone());
                                    self.pending_reclaim_stability = 1;
                                }
                                if self.pending_reclaim_stability >= required_events {
                                    self.pending_reclaim_device = None;
                                    self.pending_reclaim_stability = 0;
                                    (
                                        pref_id,
                                        SwitchAction::ReclaimedPreferred,
                                        format!(
                                            "{reason_prefix}，稳定期计数达到 {required_events} 次，已回收至首选设备"
                                        ),
                                    )
                                } else {
                                    (
                                        current_id,
                                        SwitchAction::DeferredForStability,
                                        format!(
                                            "{reason_prefix}，等待稳定期（{0}/{required_events}），暂不抢占当前设备",
                                            self.pending_reclaim_stability
                                        ),
                                    )
                                }
                            }
                            ReclaimPolicy::ManualReclaimOnly => (
                                current_id,
                                SwitchAction::NoChange,
                                format!("{reason_prefix}，策略为仅手动回收，保持当前活动设备"),
                            ),
                        }
                    } else if force_inplace_remap {
                        (
                            current_id,
                            SwitchAction::RemappedInPlace,
                            format!("{reason_prefix}，在当前设备上原地重新映射端口"),
                        )
                    } else {
                        (
                            current_id,
                            SwitchAction::NoChange,
                            format!("{reason_prefix}，保持当前活动设备"),
                        )
                    }
                } else if force_inplace_remap {
                    (
                        current_id,
                        SwitchAction::RemappedInPlace,
                        format!("{reason_prefix}，在当前设备上原地重新映射端口"),
                    )
                } else {
                    (
                        current_id,
                        SwitchAction::NoChange,
                        format!("{reason_prefix}，保持当前活动设备"),
                    )
                }
            }
        };

        let target_device = match self.devices.get(&selected_id) {
            Some(d) => d.clone(),
            None => {
                self.restore_snapshot(snapshot);
                return Err(HotplugError::DeviceNotFound {
                    device_id: selected_id.to_string(),
                });
            }
        };

        let stream_format = match negotiate_stream_format(
            &target_device,
            self.session_sample_rate,
            self.session_buffer_frames,
            &self.policy,
        ) {
            Ok(fmt) => fmt,
            Err(err) => {
                self.restore_snapshot(snapshot);
                return Err(err);
            }
        };

        let remap_plan =
            match build_port_remap_plan(&target_device, &self.bus_bindings, &self.policy) {
                Ok(plan) => plan,
                Err(err) => {
                    self.restore_snapshot(snapshot);
                    return Err(err);
                }
            };

        let switched = previous_active.as_ref() != Some(&selected_id);
        let crossfade_frames = if switched {
            self.policy.crossfade_frames
        } else {
            0
        };

        self.snapshots.push(snapshot);
        if self.snapshots.len() > self.policy.max_audit_records {
            self.snapshots.remove(0);
        }

        self.active_device_id = Some(selected_id.clone());
        self.last_remap_plan = Some(remap_plan.clone());

        let fingerprint_hex =
            compute_decision_fingerprint(seq, action, &selected_id, &stream_format, &remap_plan);

        let decision = ArbitrationDecision {
            event_seq: seq,
            action,
            previous_device_id: previous_active,
            active_device_id: selected_id,
            candidate_scores,
            stream_format,
            remap_plan,
            crossfade_frames,
            reason: decision_note,
            fingerprint_hex,
        };

        self.audit_log.push(decision.clone());
        if self.audit_log.len() > self.policy.max_audit_records {
            self.audit_log.remove(0);
        }

        Ok(decision)
    }

    pub fn rollback_last_decision(&mut self) -> Result<Option<DeviceId>, HotplugError> {
        let Some(snapshot) = self.snapshots.pop() else {
            return Err(HotplugError::RollbackUnavailable);
        };
        let restored_active = snapshot.active_device_id.clone();
        self.restore_snapshot(snapshot);
        self.audit_log.pop();
        Ok(restored_active)
    }

    pub fn export_arbitration_manifest(&self) -> String {
        let mut body = String::new();
        body.push_str("SCHEMA=ARCH_HOTPLUG_FALLBACK_SPEC_V1\n");
        body.push_str(&format!("SESSION_RATE={}\n", self.session_sample_rate));
        body.push_str(&format!("SESSION_BUFFER={}\n", self.session_buffer_frames));
        body.push_str(&format!("LAST_EVENT_SEQ={}\n", self.last_event_seq));
        let active_str = match &self.active_device_id {
            Some(id) => id.as_str(),
            None => "NONE",
        };
        body.push_str(&format!("ACTIVE_DEVICE={active_str}\n"));
        body.push_str(&format!("DEVICE_COUNT={}\n", self.devices.len()));
        for (id, dev) in &self.devices {
            body.push_str(&format!(
                "DEVICE={} driver={} health={} rate={} buffer={} ports={}\n",
                id,
                dev.driver.label(),
                dev.health.label(),
                dev.default_sample_rate,
                dev.default_buffer_size,
                dev.ports.len()
            ));
        }
        body.push_str(&format!("AUDIT_COUNT={}\n", self.audit_log.len()));
        for rec in &self.audit_log {
            body.push_str(&format!(
                "AUDIT seq={} action={} active={} fp={}\n",
                rec.event_seq,
                rec.action.label(),
                rec.active_device_id,
                rec.fingerprint_hex
            ));
        }
        let checksum = fnv1a_hex(body.as_bytes());
        format!("{body}CHECKSUM={checksum}\n")
    }

    pub fn verify_manifest_integrity(manifest: &str) -> Result<(), HotplugError> {
        let Some((body, checksum_line)) = manifest.rsplit_once("CHECKSUM=") else {
            return Err(HotplugError::ManifestIntegrityMismatch {
                required_hash: "有效校验和行".to_string(),
                actual: "缺失".to_string(),
            });
        };
        let required_hash = checksum_line.trim();
        let actual = fnv1a_hex(body.as_bytes());
        if required_hash != actual {
            return Err(HotplugError::ManifestIntegrityMismatch {
                required_hash: required_hash.to_string(),
                actual,
            });
        }
        Ok(())
    }

    fn capture_snapshot(&self) -> ArbitratorSnapshot {
        ArbitratorSnapshot {
            devices: self.devices.clone(),
            active_device_id: self.active_device_id.clone(),
            preferred_device_id: self.preferred_device_id.clone(),
            last_event_seq: self.last_event_seq,
            pending_reclaim_device: self.pending_reclaim_device.clone(),
            pending_reclaim_stability: self.pending_reclaim_stability,
            last_remap_plan: self.last_remap_plan.clone(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: ArbitratorSnapshot) {
        self.devices = snapshot.devices;
        self.active_device_id = snapshot.active_device_id;
        self.preferred_device_id = snapshot.preferred_device_id;
        self.last_event_seq = snapshot.last_event_seq;
        self.pending_reclaim_device = snapshot.pending_reclaim_device;
        self.pending_reclaim_stability = snapshot.pending_reclaim_stability;
        self.last_remap_plan = snapshot.last_remap_plan;
    }

    fn score_all_candidates(&self) -> Vec<CandidateScore> {
        let mut results: Vec<CandidateScore> = Vec::with_capacity(self.devices.len());
        for (id, dev) in &self.devices {
            let mut rejection: Option<String> = None;
            if self.policy.quarantine_blacklist.contains(id) {
                rejection = Some("设备位于隔离黑名单中".to_string());
            } else if !dev.health.is_selectable() {
                rejection = Some(format!("设备健康状态不可选：{}", dev.health.label()));
            } else if id.as_str() == NULL_FALLBACK_DEVICE_ID && !self.policy.allow_null_fallback {
                rejection = Some("策略禁用虚拟静音兜底设备".to_string());
            }

            let rank = self
                .policy
                .preferred_device_order
                .iter()
                .position(|p| p == id);
            let matches_rate = dev
                .supported_sample_rates
                .contains(&self.session_sample_rate);
            let latency_us = estimate_latency_us(dev.default_buffer_size, dev.default_sample_rate);

            let score = if rejection.is_some() {
                i64::MIN / 4
            } else {
                compute_device_score(
                    dev,
                    &self.policy,
                    self.preferred_device_id.as_ref(),
                    rank,
                    matches_rate,
                    latency_us,
                )
            };

            results.push(CandidateScore {
                device_id: id.clone(),
                score,
                health: dev.health,
                matched_preferred_rank: rank,
                matches_session_rate: matches_rate,
                estimated_latency_us: latency_us,
                rejection_reason: rejection,
            });
        }
        results.sort_by(|a, b| {
            let a_valid = a.rejection_reason.is_none();
            let b_valid = b.rejection_reason.is_none();
            b_valid
                .cmp(&a_valid)
                .then_with(|| b.score.cmp(&a.score))
                .then_with(|| a.device_id.cmp(&b.device_id))
        });
        results
    }
}

pub fn negotiate_stream_format(
    device: &AudioDeviceDescriptor,
    session_rate: u32,
    session_buffer: u32,
    policy: &ArbitrationPolicy,
) -> Result<NegotiatedStreamFormat, HotplugError> {
    let valid_rates: Vec<u32> = device
        .supported_sample_rates
        .iter()
        .copied()
        .filter(|&r| r >= policy.min_sample_rate && r <= policy.max_sample_rate)
        .collect();
    if valid_rates.is_empty() {
        return Err(HotplugError::SampleRateNegotiationFailed {
            device_id: device.device_id.to_string(),
            reason: "设备无任何采样率落在策略允许范围内".to_string(),
        });
    }

    let (chosen_rate, resampling_required, note) = match policy.rate_policy {
        SampleRateNegotiationPolicy::KeepSessionRate => {
            if valid_rates.contains(&session_rate) {
                (session_rate, false, "精准匹配会话采样率".to_string())
            } else {
                let nearest = nearest_u32(&valid_rates, session_rate);
                (
                    nearest,
                    true,
                    format!(
                        "设备不支持 {session_rate} Hz，已选取最接近采样率 {nearest} Hz 并启用重采样"
                    ),
                )
            }
        }
        SampleRateNegotiationPolicy::PreferCommonHighest => {
            let highest = match valid_rates.iter().copied().max() {
                Some(r) => r,
                None => device.default_sample_rate,
            };
            let resample = highest != session_rate;
            (
                highest,
                resample,
                format!("按最高兼容策略选择 {highest} Hz"),
            )
        }
        SampleRateNegotiationPolicy::AllowDeviceDefaultFallback => {
            if valid_rates.contains(&session_rate) {
                (session_rate, false, "精准匹配会话采样率".to_string())
            } else if valid_rates.contains(&device.default_sample_rate) {
                (
                    device.default_sample_rate,
                    true,
                    format!("回退至设备默认采样率 {} Hz", device.default_sample_rate),
                )
            } else {
                let fallback = nearest_u32(&valid_rates, session_rate);
                (
                    fallback,
                    true,
                    format!("回退至最接近可用采样率 {fallback} Hz"),
                )
            }
        }
    };

    let valid_buffers: Vec<u32> = device
        .supported_buffer_sizes
        .iter()
        .copied()
        .filter(|&b| b <= policy.max_buffer_frames)
        .collect();
    let chosen_buffer = if valid_buffers.is_empty() {
        device.default_buffer_size
    } else if valid_buffers.contains(&session_buffer) {
        session_buffer
    } else {
        nearest_u32(&valid_buffers, session_buffer)
    };

    let latency_us = estimate_latency_us(chosen_buffer, chosen_rate);

    Ok(NegotiatedStreamFormat {
        device_id: device.device_id.clone(),
        sample_rate_hz: chosen_rate,
        buffer_frames: chosen_buffer,
        resampling_required,
        estimated_latency_us: latency_us,
        note,
    })
}

pub fn build_port_remap_plan(
    device: &AudioDeviceDescriptor,
    bus_bindings: &BTreeMap<SessionBusId, BusBinding>,
    policy: &ArbitrationPolicy,
) -> Result<PortRemapPlan, HotplugError> {
    let mut outcomes: BTreeMap<SessionBusId, BusRemapOutcome> = BTreeMap::new();
    let mut claimed_ports: BTreeMap<(PortDirection, String), SessionBusId> = BTreeMap::new();
    let mut total_mapped: usize = 0;
    let mut total_silence: usize = 0;
    let mut total_unmapped: usize = 0;

    for (bus_id, binding) in bus_bindings {
        let dir_ports = device.ports_by_direction(binding.direction);
        let mut mappings: Vec<PortMappingEntry> = Vec::new();
        let mut unmapped: Vec<UnmappedChannelRecord> = Vec::new();
        let mut bus_used_ports: BTreeSet<String> = BTreeSet::new();
        let mut silence_count: usize = 0;

        for (logical_ch, &role) in binding.required_roles.iter().enumerate() {
            let mut matched_port: Option<(&DevicePortDescriptor, MappingStrategy)> = None;

            if binding.preferred_device_id.as_ref() == Some(&device.device_id)
                && logical_ch < binding.preferred_port_ids.len()
            {
                let pref_port_id = &binding.preferred_port_ids[logical_ch];
                if let Some(port) = dir_ports
                    .iter()
                    .copied()
                    .find(|p| &p.port_id == pref_port_id)
                    && !bus_used_ports.contains(port.port_id.as_str())
                {
                    matched_port = Some((port, MappingStrategy::ExactId));
                }
            }

            if matched_port.is_none() {
                matched_port = dir_ports
                    .iter()
                    .copied()
                    .find(|p| {
                        p.role == role
                            && !bus_used_ports.contains(p.port_id.as_str())
                            && !is_port_claimed(
                                &claimed_ports,
                                binding.direction,
                                p.port_id.as_str(),
                            )
                    })
                    .map(|p| (p, MappingStrategy::ExactRole));
            }

            if matched_port.is_none()
                && matches!(
                    policy.port_remap_policy,
                    PortRemapPolicy::SemanticRoleThenIndex
                        | PortRemapPolicy::SequentialIndexFallback
                )
            {
                matched_port = dir_ports
                    .iter()
                    .copied()
                    .find(|p| {
                        role.is_compatible_with(p.role)
                            && !bus_used_ports.contains(p.port_id.as_str())
                            && !is_port_claimed(
                                &claimed_ports,
                                binding.direction,
                                p.port_id.as_str(),
                            )
                    })
                    .map(|p| (p, MappingStrategy::CompatibleRole));
            }

            if matched_port.is_none()
                && matches!(
                    policy.port_remap_policy,
                    PortRemapPolicy::SemanticRoleThenIndex
                        | PortRemapPolicy::SequentialIndexFallback
                )
            {
                matched_port = dir_ports
                    .iter()
                    .copied()
                    .find(|p| {
                        !bus_used_ports.contains(p.port_id.as_str())
                            && !is_port_claimed(
                                &claimed_ports,
                                binding.direction,
                                p.port_id.as_str(),
                            )
                    })
                    .map(|p| (p, MappingStrategy::SequentialIndex));
            }

            if matched_port.is_none()
                && policy.channel_mismatch_policy == ChannelMismatchPolicy::DownmixToMono
                && let Some(mono_target) = dir_ports.first().copied()
            {
                matched_port = Some((mono_target, MappingStrategy::MonoFoldDown));
            }

            if let Some((port, strategy)) = matched_port {
                if strategy != MappingStrategy::MonoFoldDown {
                    let key = (binding.direction, port.port_id.as_str().to_string());
                    if let Some(existing_bus) = claimed_ports.get(&key) {
                        if policy.forbid_port_conflict && existing_bus != bus_id {
                            return Err(HotplugError::PortConflict {
                                device_id: device.device_id.to_string(),
                                port_id: port.port_id.to_string(),
                                existing_bus: existing_bus.to_string(),
                                incoming_bus: bus_id.to_string(),
                            });
                        }
                    } else {
                        claimed_ports.insert(key, bus_id.clone());
                    }
                    bus_used_ports.insert(port.port_id.as_str().to_string());
                }
                mappings.push(PortMappingEntry {
                    bus_id: bus_id.clone(),
                    logical_channel: logical_ch,
                    logical_role: role,
                    target_device_id: device.device_id.clone(),
                    target_port_id: Some(port.port_id.clone()),
                    physical_index: Some(port.physical_index),
                    strategy,
                });
                total_mapped = total_mapped.saturating_add(1);
            } else {
                let can_pad_silence = binding.allow_silence_fallback
                    || policy.port_remap_policy == PortRemapPolicy::MuteUnmapped
                    || policy.channel_mismatch_policy
                        == ChannelMismatchPolicy::PadSilenceForMissing;
                if can_pad_silence {
                    mappings.push(PortMappingEntry {
                        bus_id: bus_id.clone(),
                        logical_channel: logical_ch,
                        logical_role: role,
                        target_device_id: device.device_id.clone(),
                        target_port_id: None,
                        physical_index: None,
                        strategy: MappingStrategy::VirtualSilence,
                    });
                    silence_count = silence_count.saturating_add(1);
                    total_silence = total_silence.saturating_add(1);
                } else {
                    unmapped.push(UnmappedChannelRecord {
                        bus_id: bus_id.clone(),
                        logical_channel: logical_ch,
                        logical_role: role,
                        reason: format!(
                            "设备 {} 缺少可匹配的{}端口",
                            device.device_id,
                            role.label()
                        ),
                    });
                    total_unmapped = total_unmapped.saturating_add(1);
                }
            }
        }

        if policy.channel_mismatch_policy == ChannelMismatchPolicy::RejectOnShortage
            && (!unmapped.is_empty() || silence_count > 0)
        {
            return Err(HotplugError::ChannelShortage {
                bus_id: bus_id.to_string(),
                required: binding.required_roles.len(),
                mapped: mappings.len().saturating_sub(silence_count),
            });
        }

        let dropped_extra_ports = if dir_ports.len() > bus_used_ports.len()
            && policy.channel_mismatch_policy == ChannelMismatchPolicy::DropExtraChannels
        {
            dir_ports.len().saturating_sub(bus_used_ports.len())
        } else {
            0
        };

        let fully_mapped = unmapped.is_empty() && silence_count == 0;
        outcomes.insert(
            bus_id.clone(),
            BusRemapOutcome {
                bus_id: bus_id.clone(),
                direction: binding.direction,
                target_device_id: device.device_id.clone(),
                mappings,
                unmapped,
                dropped_extra_ports,
                silence_padded_channels: silence_count,
                fully_mapped,
            },
        );
    }

    Ok(PortRemapPlan {
        active_device_id: device.device_id.clone(),
        bus_outcomes: outcomes,
        total_mapped_channels: total_mapped,
        total_silence_channels: total_silence,
        total_unmapped_channels: total_unmapped,
    })
}

pub fn format_audit_summary(decision: &ArbitrationDecision) -> String {
    let prev = match &decision.previous_device_id {
        Some(id) => id.as_str(),
        None => "无",
    };
    format!(
        "序号={} 动作={} 设备={}->{} 采样率={}Hz 缓冲={}帧 延迟={}us 映射={} 静音={} 未映射={} 淡化={}帧 指纹={}",
        decision.event_seq,
        decision.action.label(),
        prev,
        decision.active_device_id,
        decision.stream_format.sample_rate_hz,
        decision.stream_format.buffer_frames,
        decision.stream_format.estimated_latency_us,
        decision.remap_plan.total_mapped_channels,
        decision.remap_plan.total_silence_channels,
        decision.remap_plan.total_unmapped_channels,
        decision.crossfade_frames,
        decision.fingerprint_hex
    )
}

fn is_port_claimed(
    claimed: &BTreeMap<(PortDirection, String), SessionBusId>,
    direction: PortDirection,
    port_id: &str,
) -> bool {
    claimed.contains_key(&(direction, port_id.to_string()))
}

fn compute_device_score(
    dev: &AudioDeviceDescriptor,
    policy: &ArbitrationPolicy,
    session_preferred: Option<&DeviceId>,
    preferred_rank: Option<usize>,
    matches_rate: bool,
    latency_us: u64,
) -> i64 {
    let health_bonus: i64 = match dev.health {
        DeviceHealthState::Online => 10_000,
        DeviceHealthState::Degraded => 1_000,
        _ => 0,
    };
    let null_penalty: i64 = if dev.driver == DeviceDriverKind::VirtualNull {
        -1_000_000
    } else {
        0
    };
    let session_pref_bonus: i64 = if session_preferred == Some(&dev.device_id) {
        50_000
    } else {
        0
    };
    let rank_bonus: i64 = match preferred_rank {
        Some(r) => 20_000_i64.saturating_sub((r as i64).saturating_mul(1_000)),
        None => 0,
    };
    let rate_bonus: i64 = if matches_rate { 3_000 } else { 0 };
    let built_in_bonus: i64 = if dev.is_built_in { 5_000 } else { 0 };
    let latency_score: i64 = 100_000_i64.saturating_sub(latency_us as i64);
    let weight_bonus: i64 = (dev.priority_weight as i64)
        .saturating_mul(50)
        .saturating_add(dev.driver.default_reliability_score() as i64);

    match policy.selection_mode {
        FallbackSelectionMode::StrictPreferredOrder => null_penalty
            .saturating_add(session_pref_bonus)
            .saturating_add(rank_bonus.saturating_mul(5))
            .saturating_add(health_bonus)
            .saturating_add(weight_bonus),
        FallbackSelectionMode::LowestLatency => null_penalty
            .saturating_add(health_bonus)
            .saturating_add(latency_score)
            .saturating_add(rate_bonus),
        FallbackSelectionMode::HighestSampleRateMatch => null_penalty
            .saturating_add(health_bonus)
            .saturating_add(rate_bonus.saturating_mul(10))
            .saturating_add(weight_bonus)
            .saturating_add(latency_score / 100),
        FallbackSelectionMode::BuiltInFirst => null_penalty
            .saturating_add(health_bonus)
            .saturating_add(built_in_bonus.saturating_mul(10))
            .saturating_add(rate_bonus)
            .saturating_add(weight_bonus),
        FallbackSelectionMode::WeightedScore => null_penalty
            .saturating_add(health_bonus)
            .saturating_add(session_pref_bonus)
            .saturating_add(rank_bonus)
            .saturating_add(rate_bonus)
            .saturating_add(built_in_bonus / 2)
            .saturating_add(weight_bonus)
            .saturating_add(latency_score / 50),
    }
}

fn estimate_latency_us(buffer_frames: u32, sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    ((buffer_frames as u64).saturating_mul(1_000_000)) / (sample_rate as u64)
}

fn nearest_u32(candidates: &[u32], target: u32) -> u32 {
    let mut best = candidates[0];
    let mut best_diff = best.abs_diff(target);
    for &c in &candidates[1..] {
        let diff = c.abs_diff(target);
        if diff < best_diff || (diff == best_diff && c > best) {
            best = c;
            best_diff = diff;
        }
    }
    best
}

fn validate_identifier(value: &str, field: &str) -> Result<(), HotplugError> {
    if value.trim().is_empty() {
        return Err(HotplugError::EmptyField {
            field: field.to_string(),
        });
    }
    let valid = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'));
    if !valid {
        return Err(HotplugError::InvalidIdentifier {
            field: field.to_string(),
            value: value.to_string(),
        });
    }
    Ok(())
}

fn compute_decision_fingerprint(
    seq: u64,
    action: SwitchAction,
    active_device: &DeviceId,
    stream_format: &NegotiatedStreamFormat,
    remap_plan: &PortRemapPlan,
) -> String {
    let mut payload = format!(
        "{seq}|{}|{}|{}|{}|{}|{}|{}",
        action.label(),
        active_device.as_str(),
        stream_format.sample_rate_hz,
        stream_format.buffer_frames,
        remap_plan.total_mapped_channels,
        remap_plan.total_silence_channels,
        remap_plan.total_unmapped_channels
    );
    for (bus_id, outcome) in &remap_plan.bus_outcomes {
        payload.push_str(&format!("|{bus_id}:{}", outcome.mappings.len()));
    }
    fnv1a_hex(payload.as_bytes())
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
