use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MAX_ALIAS_LEN: usize = 64;
const MAX_LABEL_LEN: usize = 96;
const MAX_CUSTOM_CHANNELS: usize = 64;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_TRIM_DB: f32 = -96.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn new(raw: impl Into<String>) -> Result<Self, ChannelMapError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "设备编号".to_string(),
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for DeviceId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortId(pub String);

impl PortId {
    pub fn new(raw: impl Into<String>) -> Result<Self, ChannelMapError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "物理端口编号".to_string(),
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for PortId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub String);

impl BusId {
    pub fn new(raw: impl Into<String>) -> Result<Self, ChannelMapError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "逻辑母线编号".to_string(),
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for BusId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IoDirection {
    Input,
    Output,
}

impl IoDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Input => "IN",
            Self::Output => "OUT",
        }
    }
}

impl Display for IoDirection {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriverKind {
    Asio,
    CoreAudio,
    Wasapi,
    Alsa,
    Jack,
    PipeWire,
    Virtual,
}

impl DriverKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Asio => "ASIO",
            Self::CoreAudio => "CoreAudio",
            Self::Wasapi => "WASAPI",
            Self::Alsa => "ALSA",
            Self::Jack => "JACK",
            Self::PipeWire => "PipeWire",
            Self::Virtual => "虚拟驱动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
    SideLeft,
    SideRight,
    Custom(u16),
}

impl ChannelRole {
    pub fn short_label(self) -> String {
        match self {
            Self::Mono => "M".to_string(),
            Self::Left => "L".to_string(),
            Self::Right => "R".to_string(),
            Self::Center => "C".to_string(),
            Self::Lfe => "LFE".to_string(),
            Self::LeftSurround => "Ls".to_string(),
            Self::RightSurround => "Rs".to_string(),
            Self::LeftRear => "Lrs".to_string(),
            Self::RightRear => "Rrs".to_string(),
            Self::TopFrontLeft => "Tfl".to_string(),
            Self::TopFrontRight => "Tfr".to_string(),
            Self::TopRearLeft => "Trl".to_string(),
            Self::TopRearRight => "Trr".to_string(),
            Self::SideLeft => "Sl".to_string(),
            Self::SideRight => "Sr".to_string(),
            Self::Custom(idx) => format!("CH{idx}"),
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Mono => "单声道".to_string(),
            Self::Left => "左声道".to_string(),
            Self::Right => "右声道".to_string(),
            Self::Center => "中置".to_string(),
            Self::Lfe => "低频效果".to_string(),
            Self::LeftSurround => "左环绕".to_string(),
            Self::RightSurround => "右环绕".to_string(),
            Self::LeftRear => "左后环绕".to_string(),
            Self::RightRear => "右后环绕".to_string(),
            Self::TopFrontLeft => "前左上空".to_string(),
            Self::TopFrontRight => "前右上空".to_string(),
            Self::TopRearLeft => "后左上空".to_string(),
            Self::TopRearRight => "后右上空".to_string(),
            Self::SideLeft => "左侧环绕".to_string(),
            Self::SideRight => "右侧环绕".to_string(),
            Self::Custom(idx) => format!("自定义通道{idx}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
    Custom { roles: Vec<ChannelRole> },
}

impl BusLayout {
    pub fn roles(&self) -> Vec<ChannelRole> {
        match self {
            Self::Mono => vec![ChannelRole::Mono],
            Self::Stereo => vec![ChannelRole::Left, ChannelRole::Right],
            Self::Lcr => vec![ChannelRole::Left, ChannelRole::Center, ChannelRole::Right],
            Self::Quad => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround51 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround71 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
            ],
            Self::Atmos714 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
            Self::Custom { roles } => roles.clone(),
        }
    }

    pub fn channel_count(&self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom { roles } => roles.len(),
        }
    }

    pub fn layout_code(&self) -> &'static str {
        match self {
            Self::Mono => "1.0",
            Self::Stereo => "2.0",
            Self::Lcr => "3.0",
            Self::Quad => "4.0",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos714 => "7.1.4",
            Self::Custom { .. } => "CUSTOM",
        }
    }

    pub fn validate(&self) -> Result<(), ChannelMapError> {
        let count = self.channel_count();
        if count == 0 {
            return Err(ChannelMapError::InvalidLayout {
                reason: "自定义母线通道数不能为空".to_string(),
            });
        }
        if count > MAX_CUSTOM_CHANNELS {
            return Err(ChannelMapError::InvalidLayout {
                reason: format!("自定义母线通道数 {count} 超过上限 {MAX_CUSTOM_CHANNELS}"),
            });
        }
        if let Self::Custom { roles } = self {
            let mut seen = BTreeSet::new();
            for role in roles {
                if !seen.insert(*role) {
                    return Err(ChannelMapError::DuplicateSlotRole {
                        bus_id: BusId("layout".to_string()),
                        role: role.label_zh(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalPortSpec {
    pub device_id: DeviceId,
    pub port_id: PortId,
    pub port_index: u16,
    pub hardware_label: String,
    pub direction: IoDirection,
    pub role_hint: Option<ChannelRole>,
    pub supported_sample_rates_hz: Vec<u32>,
    pub max_gain_db: f32,
    pub is_virtual: bool,
    pub connected: bool,
}

impl PhysicalPortSpec {
    pub fn validate(&self) -> Result<(), ChannelMapError> {
        if self.port_id.as_str().is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "物理端口编号".to_string(),
            });
        }
        if self.hardware_label.trim().is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "硬件端口标签".to_string(),
            });
        }
        if !self.max_gain_db.is_finite()
            || self.max_gain_db < MIN_TRIM_DB
            || self.max_gain_db > MAX_TRIM_DB
        {
            return Err(ChannelMapError::InvalidTrimGain {
                value_db: self.max_gain_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalPortAlias {
    pub device_id: DeviceId,
    pub direction: IoDirection,
    pub alias_name: String,
    pub port_id: PortId,
    pub preferred_role: Option<ChannelRole>,
    pub color_hex: Option<String>,
    pub note: String,
    pub updated_at_epoch_ms: u64,
}

impl PhysicalPortAlias {
    pub fn validate(&self) -> Result<(), ChannelMapError> {
        validate_alias_name(&self.alias_name)?;
        if let Some(color) = &self.color_hex {
            validate_color_hex(color)?;
        }
        if self.note.chars().count() > MAX_LABEL_LEN {
            return Err(ChannelMapError::LabelTooLong {
                label: self.note.clone(),
                max_len: MAX_LABEL_LEN,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioDeviceProfile {
    pub device_id: DeviceId,
    pub display_name: String,
    pub manufacturer: String,
    pub driver_kind: DriverKind,
    pub default_sample_rate_hz: u32,
    pub supports_hot_swap: bool,
    pub input_ports: BTreeMap<PortId, PhysicalPortSpec>,
    pub output_ports: BTreeMap<PortId, PhysicalPortSpec>,
}

impl AudioDeviceProfile {
    pub fn new(
        device_id: DeviceId,
        display_name: impl Into<String>,
        manufacturer: impl Into<String>,
        driver_kind: DriverKind,
        default_sample_rate_hz: u32,
        supports_hot_swap: bool,
    ) -> Result<Self, ChannelMapError> {
        let display_name = display_name.into().trim().to_string();
        if display_name.is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "设备显示名称".to_string(),
            });
        }
        if default_sample_rate_hz == 0 {
            return Err(ChannelMapError::InvalidSampleRate {
                rate_hz: default_sample_rate_hz,
            });
        }
        Ok(Self {
            device_id,
            display_name,
            manufacturer: manufacturer.into().trim().to_string(),
            driver_kind,
            default_sample_rate_hz,
            supports_hot_swap,
            input_ports: BTreeMap::new(),
            output_ports: BTreeMap::new(),
        })
    }

    pub fn add_port(&mut self, port: PhysicalPortSpec) -> Result<(), ChannelMapError> {
        port.validate()?;
        if port.device_id != self.device_id {
            return Err(ChannelMapError::DeviceMismatch {
                port_device: port.device_id,
                profile_device: self.device_id.clone(),
            });
        }
        let map = match port.direction {
            IoDirection::Input => &mut self.input_ports,
            IoDirection::Output => &mut self.output_ports,
        };
        if map.contains_key(&port.port_id) {
            return Err(ChannelMapError::DuplicatePortId {
                device_id: self.device_id.clone(),
                port_id: port.port_id,
            });
        }
        map.insert(port.port_id.clone(), port);
        Ok(())
    }

    pub fn ports_for(&self, direction: IoDirection) -> &BTreeMap<PortId, PhysicalPortSpec> {
        match direction {
            IoDirection::Input => &self.input_ports,
            IoDirection::Output => &self.output_ports,
        }
    }

    pub fn get_port(&self, direction: IoDirection, port_id: &PortId) -> Option<&PhysicalPortSpec> {
        self.ports_for(direction).get(port_id)
    }

    pub fn ordered_ports(&self, direction: IoDirection) -> Vec<&PhysicalPortSpec> {
        let mut ports: Vec<&PhysicalPortSpec> = self.ports_for(direction).values().collect();
        ports.sort_by(|a, b| {
            a.port_index
                .cmp(&b.port_index)
                .then_with(|| a.port_id.cmp(&b.port_id))
        });
        ports
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusChannelSlot {
    pub slot_index: usize,
    pub role: ChannelRole,
    pub channel_label: String,
    pub device_id: Option<DeviceId>,
    pub port_id: Option<PortId>,
    pub alias_ref: Option<String>,
    pub trim_db: f32,
    pub invert_polarity: bool,
    pub muted: bool,
}

impl BusChannelSlot {
    pub fn unmapped(slot_index: usize, role: ChannelRole) -> Self {
        Self {
            slot_index,
            role,
            channel_label: role.short_label(),
            device_id: None,
            port_id: None,
            alias_ref: None,
            trim_db: 0.0,
            invert_polarity: false,
            muted: false,
        }
    }

    pub fn is_mapped(&self) -> bool {
        self.device_id.is_some() && self.port_id.is_some()
    }

    pub fn validate(&self) -> Result<(), ChannelMapError> {
        if self.channel_label.trim().is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "母线通道标签".to_string(),
            });
        }
        if !self.trim_db.is_finite() || self.trim_db < MIN_TRIM_DB || self.trim_db > MAX_TRIM_DB {
            return Err(ChannelMapError::InvalidTrimGain {
                value_db: self.trim_db,
            });
        }
        if let Some(alias) = &self.alias_ref {
            validate_alias_name(alias)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogicalBusMapping {
    pub bus_id: BusId,
    pub bus_name: String,
    pub matrix_code: String,
    pub direction: IoDirection,
    pub layout: BusLayout,
    pub slots: Vec<BusChannelSlot>,
    pub is_main_bus: bool,
    pub is_cue_bus: bool,
    pub is_default: bool,
    pub allow_shared_ports: bool,
    pub priority: u16,
    pub metadata: BTreeMap<String, String>,
}

impl LogicalBusMapping {
    pub fn new(
        bus_id: BusId,
        bus_name: impl Into<String>,
        direction: IoDirection,
        layout: BusLayout,
    ) -> Result<Self, ChannelMapError> {
        layout.validate()?;
        let bus_name = bus_name.into().trim().to_string();
        if bus_name.is_empty() {
            return Err(ChannelMapError::EmptyIdentifier {
                field: "逻辑母线名称".to_string(),
            });
        }
        let roles = layout.roles();
        let slots = roles
            .into_iter()
            .enumerate()
            .map(|(idx, role)| BusChannelSlot::unmapped(idx, role))
            .collect();
        let matrix_code = format!("{}_{}", direction.short_code(), layout.layout_code());
        Ok(Self {
            bus_id,
            bus_name,
            matrix_code,
            direction,
            layout,
            slots,
            is_main_bus: false,
            is_cue_bus: false,
            is_default: false,
            allow_shared_ports: false,
            priority: 100,
            metadata: BTreeMap::new(),
        })
    }

    pub fn bind_slot(
        &mut self,
        slot_index: usize,
        device_id: DeviceId,
        port_id: PortId,
        alias_ref: Option<String>,
    ) -> Result<(), ChannelMapError> {
        if let Some(alias) = &alias_ref {
            validate_alias_name(alias)?;
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|item| item.slot_index == slot_index)
            .ok_or_else(|| ChannelMapError::InvalidSlotIndex {
                bus_id: self.bus_id.clone(),
                slot_index,
            })?;
        slot.device_id = Some(device_id);
        slot.port_id = Some(port_id);
        slot.alias_ref = alias_ref;
        Ok(())
    }

    pub fn unbind_slot(&mut self, slot_index: usize) -> Result<(), ChannelMapError> {
        let slot = self
            .slots
            .iter_mut()
            .find(|item| item.slot_index == slot_index)
            .ok_or_else(|| ChannelMapError::InvalidSlotIndex {
                bus_id: self.bus_id.clone(),
                slot_index,
            })?;
        slot.device_id = None;
        slot.port_id = None;
        slot.alias_ref = None;
        Ok(())
    }

    pub fn mapped_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_mapped()).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackStrategy {
    ExactAlias,
    PreferredRole,
    HardwareLabel,
    PortIndex,
    SequentialAvailable,
    KeepDisconnected,
}

impl FallbackStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactAlias => "同名别名精确匹配",
            Self::PreferredRole => "声道角色匹配",
            Self::HardwareLabel => "硬件标签匹配",
            Self::PortIndex => "端口序号对齐",
            Self::SequentialAvailable => "顺序分配可用端口",
            Self::KeepDisconnected => "保持断开并告警",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackPolicy {
    pub strategies: Vec<FallbackStrategy>,
    pub allow_partial_mapping: bool,
    pub preserve_trim_and_polarity: bool,
    pub avoid_port_reuse: bool,
    pub max_unmapped_slots: Option<usize>,
}

impl Default for FallbackPolicy {
    fn default() -> Self {
        Self {
            strategies: vec![
                FallbackStrategy::ExactAlias,
                FallbackStrategy::PreferredRole,
                FallbackStrategy::HardwareLabel,
                FallbackStrategy::PortIndex,
                FallbackStrategy::SequentialAvailable,
                FallbackStrategy::KeepDisconnected,
            ],
            allow_partial_mapping: true,
            preserve_trim_and_polarity: true,
            avoid_port_reuse: true,
            max_unmapped_slots: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackStatus {
    DirectMapped,
    FallbackMapped,
    Unmapped,
}

impl FallbackStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DirectMapped => "直接映射",
            Self::FallbackMapped => "回退映射",
            Self::Unmapped => "未映射",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotFallbackResolution {
    pub bus_id: BusId,
    pub slot_index: usize,
    pub role: ChannelRole,
    pub old_device_id: Option<DeviceId>,
    pub old_port_id: Option<PortId>,
    pub new_device_id: Option<DeviceId>,
    pub new_port_id: Option<PortId>,
    pub new_alias_ref: Option<String>,
    pub strategy_used: Option<FallbackStrategy>,
    pub status: FallbackStatus,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusSwitchSummary {
    pub bus_id: BusId,
    pub bus_name: String,
    pub total_slots: usize,
    pub direct_mapped: usize,
    pub fallback_mapped: usize,
    pub unmapped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSwitchPlan {
    pub source_device_id: DeviceId,
    pub target_device_id: DeviceId,
    pub bus_summaries: Vec<BusSwitchSummary>,
    pub resolutions: Vec<SlotFallbackResolution>,
    pub warnings_zh: Vec<String>,
    pub fully_resolved: bool,
    pub rollback_snapshot_id: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictKind {
    EmptyIdentifier,
    DuplicateAliasName,
    DuplicateBusName,
    PortDoubleAssigned,
    DirectionMismatch,
    MissingPhysicalPort,
    MissingDevice,
    LayoutSlotCountMismatch,
    DuplicateSlotRole,
    DuplicateSlotIndex,
    MultipleDefaultBuses,
    MainBusMissing,
    InvalidTrimGain,
    AliasTargetStale,
    InvalidColorCode,
}

impl ConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EmptyIdentifier => "空标识符",
            Self::DuplicateAliasName => "别名重复",
            Self::DuplicateBusName => "母线名称重复",
            Self::PortDoubleAssigned => "物理端口重复占用",
            Self::DirectionMismatch => "方向不匹配",
            Self::MissingPhysicalPort => "物理端口不存在",
            Self::MissingDevice => "音频设备不存在",
            Self::LayoutSlotCountMismatch => "声道布局与槽位数不一致",
            Self::DuplicateSlotRole => "声道角色重复",
            Self::DuplicateSlotIndex => "槽位索引重复",
            Self::MultipleDefaultBuses => "存在多个默认母线",
            Self::MainBusMissing => "缺少主输出母线",
            Self::InvalidTrimGain => "微调增益越界",
            Self::AliasTargetStale => "别名引用目标已失效",
            Self::InvalidColorCode => "颜色代码无效",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

impl ConflictSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub bus_id: Option<BusId>,
    pub slot_index: Option<usize>,
    pub device_id: Option<DeviceId>,
    pub port_id: Option<PortId>,
    pub alias_name: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LabelMatrixRow {
    pub bus_id: BusId,
    pub bus_name: String,
    pub matrix_code: String,
    pub direction: IoDirection,
    pub layout_code: String,
    pub slot_index: usize,
    pub role: ChannelRole,
    pub role_short: String,
    pub role_zh: String,
    pub channel_label: String,
    pub device_id: Option<DeviceId>,
    pub port_id: Option<PortId>,
    pub hardware_label: Option<String>,
    pub alias_name: Option<String>,
    pub trim_db: f32,
    pub invert_polarity: bool,
    pub muted: bool,
    pub mapped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LabelMatrixSnapshot {
    pub active_device_id: Option<DeviceId>,
    pub rows: Vec<LabelMatrixRow>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixAuditReport {
    pub total_devices: usize,
    pub total_aliases: usize,
    pub total_buses: usize,
    pub total_slots: usize,
    pub mapped_slots: usize,
    pub unmapped_slots: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub is_valid: bool,
    pub conflicts: Vec<ConflictRecord>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub snapshot_id: String,
    pub active_device_id: Option<DeviceId>,
    pub buses: BTreeMap<BusId, LogicalBusMapping>,
    pub aliases: BTreeMap<(DeviceId, IoDirection, String), PhysicalPortAlias>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChannelMapError {
    EmptyIdentifier {
        field: String,
    },
    AliasInvalid {
        alias: String,
        reason: String,
    },
    LabelTooLong {
        label: String,
        max_len: usize,
    },
    InvalidColorHex {
        color: String,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidTrimGain {
        value_db: f32,
    },
    InvalidLayout {
        reason: String,
    },
    DeviceMismatch {
        port_device: DeviceId,
        profile_device: DeviceId,
    },
    DuplicateDeviceId {
        device_id: DeviceId,
    },
    DeviceNotFound {
        device_id: DeviceId,
    },
    DuplicatePortId {
        device_id: DeviceId,
        port_id: PortId,
    },
    PortNotFound {
        device_id: DeviceId,
        direction: IoDirection,
        port_id: PortId,
    },
    DuplicateAliasName {
        device_id: DeviceId,
        direction: IoDirection,
        alias_name: String,
    },
    AliasNotFound {
        device_id: DeviceId,
        direction: IoDirection,
        alias_name: String,
    },
    DuplicateBusId {
        bus_id: BusId,
    },
    DuplicateBusName {
        direction: IoDirection,
        bus_name: String,
    },
    BusNotFound {
        bus_id: BusId,
    },
    InvalidSlotIndex {
        bus_id: BusId,
        slot_index: usize,
    },
    DuplicateSlotRole {
        bus_id: BusId,
        role: String,
    },
    SwitchPolicyRejected {
        unmapped_slots: usize,
        reason: String,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
}

impl Display for ChannelMapError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{field}不能为空"),
            Self::AliasInvalid { alias, reason } => {
                write!(f, "别名“{alias}”无效：{reason}")
            }
            Self::LabelTooLong { label, max_len } => {
                write!(f, "标签“{label}”长度超过上限 {max_len} 字符")
            }
            Self::InvalidColorHex { color } => {
                write!(f, "颜色值“{color}”无效，必须为 #RRGGBB 十六进制格式")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 无效，必须大于 0")
            }
            Self::InvalidTrimGain { value_db } => {
                write!(
                    f,
                    "微调增益 {value_db} dB 无效，必须处于 [{MIN_TRIM_DB}, {MAX_TRIM_DB}] 范围内"
                )
            }
            Self::InvalidLayout { reason } => write!(f, "母线声道布局无效：{reason}"),
            Self::DeviceMismatch {
                port_device,
                profile_device,
            } => write!(
                f,
                "端口所属设备 {port_device} 与目标设备档案 {profile_device} 不一致"
            ),
            Self::DuplicateDeviceId { device_id } => {
                write!(f, "音频设备 {device_id} 已存在，无法重复注册")
            }
            Self::DeviceNotFound { device_id } => write!(f, "未找到音频设备 {device_id}"),
            Self::DuplicatePortId { device_id, port_id } => {
                write!(f, "设备 {device_id} 的物理端口 {port_id} 已存在")
            }
            Self::PortNotFound {
                device_id,
                direction,
                port_id,
            } => write!(f, "未找到设备 {device_id} 的{direction}物理端口 {port_id}"),
            Self::DuplicateAliasName {
                device_id,
                direction,
                alias_name,
            } => write!(
                f,
                "设备 {device_id} 的{direction}通道别名“{alias_name}”已绑定"
            ),
            Self::AliasNotFound {
                device_id,
                direction,
                alias_name,
            } => write!(
                f,
                "未找到设备 {device_id} 的{direction}通道别名“{alias_name}”"
            ),
            Self::DuplicateBusId { bus_id } => write!(f, "逻辑母线编号 {bus_id} 已存在"),
            Self::DuplicateBusName {
                direction,
                bus_name,
            } => write!(f, "{direction}方向逻辑母线名称“{bus_name}”已存在"),
            Self::BusNotFound { bus_id } => write!(f, "未找到逻辑母线 {bus_id}"),
            Self::InvalidSlotIndex { bus_id, slot_index } => {
                write!(f, "逻辑母线 {bus_id} 不存在槽位索引 {slot_index}")
            }
            Self::DuplicateSlotRole { bus_id, role } => {
                write!(f, "逻辑母线 {bus_id} 存在重复的声道角色：{role}")
            }
            Self::SwitchPolicyRejected {
                unmapped_slots,
                reason,
            } => write!(
                f,
                "跨声卡切换被策略拒绝（未映射槽位 {unmapped_slots} 个）：{reason}"
            ),
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到矩阵回滚快照 {snapshot_id}")
            }
        }
    }
}

impl Error for ChannelMapError {}

#[derive(Debug, Clone, Default)]
pub struct ChannelMapMatrix {
    devices: BTreeMap<DeviceId, AudioDeviceProfile>,
    active_device_id: Option<DeviceId>,
    aliases_by_key: BTreeMap<(DeviceId, IoDirection, String), PhysicalPortAlias>,
    aliases_by_port: BTreeMap<(DeviceId, IoDirection, PortId), String>,
    buses: BTreeMap<BusId, LogicalBusMapping>,
    snapshots: BTreeMap<String, MatrixSnapshot>,
    next_snapshot_seq: u64,
}

impl ChannelMapMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_device(&mut self, profile: AudioDeviceProfile) -> Result<(), ChannelMapError> {
        if self.devices.contains_key(&profile.device_id) {
            return Err(ChannelMapError::DuplicateDeviceId {
                device_id: profile.device_id,
            });
        }
        let id = profile.device_id.clone();
        self.devices.insert(id.clone(), profile);
        if self.active_device_id.is_none() {
            self.active_device_id = Some(id);
        }
        Ok(())
    }

    pub fn set_active_device(&mut self, device_id: &DeviceId) -> Result<(), ChannelMapError> {
        if !self.devices.contains_key(device_id) {
            return Err(ChannelMapError::DeviceNotFound {
                device_id: device_id.clone(),
            });
        }
        self.active_device_id = Some(device_id.clone());
        Ok(())
    }

    pub fn active_device_id(&self) -> Option<&DeviceId> {
        self.active_device_id.as_ref()
    }

    pub fn device(&self, device_id: &DeviceId) -> Option<&AudioDeviceProfile> {
        self.devices.get(device_id)
    }

    pub fn bind_alias(&mut self, alias: PhysicalPortAlias) -> Result<(), ChannelMapError> {
        alias.validate()?;
        let device =
            self.devices
                .get(&alias.device_id)
                .ok_or_else(|| ChannelMapError::DeviceNotFound {
                    device_id: alias.device_id.clone(),
                })?;
        if device.get_port(alias.direction, &alias.port_id).is_none() {
            return Err(ChannelMapError::PortNotFound {
                device_id: alias.device_id.clone(),
                direction: alias.direction,
                port_id: alias.port_id.clone(),
            });
        }

        let alias_key = (
            alias.device_id.clone(),
            alias.direction,
            normalize_alias_key(&alias.alias_name),
        );
        if let Some(existing) = self.aliases_by_key.get(&alias_key) {
            if existing.port_id != alias.port_id {
                return Err(ChannelMapError::DuplicateAliasName {
                    device_id: alias.device_id,
                    direction: alias.direction,
                    alias_name: alias.alias_name,
                });
            }
        }

        let port_key = (
            alias.device_id.clone(),
            alias.direction,
            alias.port_id.clone(),
        );
        if let Some(old_norm_key) = self.aliases_by_port.remove(&port_key) {
            let old_full_key = (alias.device_id.clone(), alias.direction, old_norm_key);
            self.aliases_by_key.remove(&old_full_key);
        }

        let norm = normalize_alias_key(&alias.alias_name);
        self.aliases_by_port.insert(port_key, norm.clone());
        self.aliases_by_key.insert(alias_key, alias);
        Ok(())
    }

    pub fn unbind_alias(
        &mut self,
        device_id: &DeviceId,
        direction: IoDirection,
        alias_name: &str,
    ) -> Result<PhysicalPortAlias, ChannelMapError> {
        let key = (
            device_id.clone(),
            direction,
            normalize_alias_key(alias_name),
        );
        let removed =
            self.aliases_by_key
                .remove(&key)
                .ok_or_else(|| ChannelMapError::AliasNotFound {
                    device_id: device_id.clone(),
                    direction,
                    alias_name: alias_name.to_string(),
                })?;
        self.aliases_by_port
            .remove(&(device_id.clone(), direction, removed.port_id.clone()));
        Ok(removed)
    }

    pub fn lookup_alias(
        &self,
        device_id: &DeviceId,
        direction: IoDirection,
        alias_name: &str,
    ) -> Option<&PhysicalPortAlias> {
        let key = (
            device_id.clone(),
            direction,
            normalize_alias_key(alias_name),
        );
        self.aliases_by_key.get(&key)
    }

    pub fn alias_for_port(
        &self,
        device_id: &DeviceId,
        direction: IoDirection,
        port_id: &PortId,
    ) -> Option<&PhysicalPortAlias> {
        let norm = self
            .aliases_by_port
            .get(&(device_id.clone(), direction, port_id.clone()))?;
        self.aliases_by_key
            .get(&(device_id.clone(), direction, norm.clone()))
    }

    pub fn register_bus(&mut self, bus: LogicalBusMapping) -> Result<(), ChannelMapError> {
        bus.layout.validate()?;
        if self.buses.contains_key(&bus.bus_id) {
            return Err(ChannelMapError::DuplicateBusId { bus_id: bus.bus_id });
        }
        let name_norm = bus.bus_name.trim().to_lowercase();
        for existing in self.buses.values() {
            if existing.direction == bus.direction
                && existing.bus_name.trim().to_lowercase() == name_norm
            {
                return Err(ChannelMapError::DuplicateBusName {
                    direction: bus.direction,
                    bus_name: bus.bus_name,
                });
            }
        }
        self.buses.insert(bus.bus_id.clone(), bus);
        Ok(())
    }

    pub fn bus(&self, bus_id: &BusId) -> Option<&LogicalBusMapping> {
        self.buses.get(bus_id)
    }

    pub fn bus_mut(&mut self, bus_id: &BusId) -> Option<&mut LogicalBusMapping> {
        self.buses.get_mut(bus_id)
    }

    pub fn bind_bus_slot_by_alias(
        &mut self,
        bus_id: &BusId,
        slot_index: usize,
        device_id: &DeviceId,
        alias_name: &str,
    ) -> Result<(), ChannelMapError> {
        let direction = self
            .buses
            .get(bus_id)
            .ok_or_else(|| ChannelMapError::BusNotFound {
                bus_id: bus_id.clone(),
            })?
            .direction;
        let alias = self
            .lookup_alias(device_id, direction, alias_name)
            .ok_or_else(|| ChannelMapError::AliasNotFound {
                device_id: device_id.clone(),
                direction,
                alias_name: alias_name.to_string(),
            })?
            .clone();
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| ChannelMapError::BusNotFound {
                bus_id: bus_id.clone(),
            })?;
        bus.bind_slot(
            slot_index,
            alias.device_id,
            alias.port_id,
            Some(alias.alias_name),
        )
    }

    pub fn capture_snapshot(&mut self) -> String {
        self.next_snapshot_seq += 1;
        let snapshot_id = format!("snap-{:06}", self.next_snapshot_seq);
        let snapshot = MatrixSnapshot {
            snapshot_id: snapshot_id.clone(),
            active_device_id: self.active_device_id.clone(),
            buses: self.buses.clone(),
            aliases: self.aliases_by_key.clone(),
        };
        self.snapshots.insert(snapshot_id.clone(), snapshot);
        snapshot_id
    }

    pub fn rollback_snapshot(&mut self, snapshot_id: &str) -> Result<(), ChannelMapError> {
        let snapshot =
            self.snapshots
                .get(snapshot_id)
                .ok_or_else(|| ChannelMapError::SnapshotNotFound {
                    snapshot_id: snapshot_id.to_string(),
                })?;
        self.active_device_id = snapshot.active_device_id.clone();
        self.buses = snapshot.buses.clone();
        self.aliases_by_key = snapshot.aliases.clone();
        self.aliases_by_port.clear();
        for ((dev, dir, norm), alias) in &self.aliases_by_key {
            self.aliases_by_port
                .insert((dev.clone(), *dir, alias.port_id.clone()), norm.clone());
        }
        Ok(())
    }

    pub fn build_label_matrix(&self) -> LabelMatrixSnapshot {
        let mut rows = Vec::new();
        for bus in self.buses.values() {
            let mut sorted_slots: Vec<&BusChannelSlot> = bus.slots.iter().collect();
            sorted_slots.sort_by_key(|slot| slot.slot_index);
            for slot in sorted_slots {
                let hardware_label = slot.device_id.as_ref().and_then(|dev| {
                    slot.port_id.as_ref().and_then(|pid| {
                        self.devices
                            .get(dev)
                            .and_then(|profile| profile.get_port(bus.direction, pid))
                            .map(|spec| spec.hardware_label.clone())
                    })
                });
                let resolved_alias = slot.alias_ref.clone().or_else(|| {
                    slot.device_id.as_ref().and_then(|dev| {
                        slot.port_id.as_ref().and_then(|pid| {
                            self.alias_for_port(dev, bus.direction, pid)
                                .map(|alias| alias.alias_name.clone())
                        })
                    })
                });
                rows.push(LabelMatrixRow {
                    bus_id: bus.bus_id.clone(),
                    bus_name: bus.bus_name.clone(),
                    matrix_code: bus.matrix_code.clone(),
                    direction: bus.direction,
                    layout_code: bus.layout.layout_code().to_string(),
                    slot_index: slot.slot_index,
                    role: slot.role,
                    role_short: slot.role.short_label(),
                    role_zh: slot.role.label_zh(),
                    channel_label: slot.channel_label.clone(),
                    device_id: slot.device_id.clone(),
                    port_id: slot.port_id.clone(),
                    hardware_label,
                    alias_name: resolved_alias,
                    trim_db: slot.trim_db,
                    invert_polarity: slot.invert_polarity,
                    muted: slot.muted,
                    mapped: slot.is_mapped(),
                });
            }
        }
        let fingerprint = compute_label_matrix_fingerprint(&self.active_device_id, &rows);
        LabelMatrixSnapshot {
            active_device_id: self.active_device_id.clone(),
            rows,
            fingerprint,
        }
    }

    pub fn detect_conflicts(&self) -> MatrixAuditReport {
        let mut conflicts = Vec::new();
        let mut total_slots = 0usize;
        let mut mapped_slots = 0usize;
        let mut seen_bus_names: BTreeMap<(IoDirection, String), BusId> = BTreeMap::new();
        let mut default_buses_by_dir: BTreeMap<IoDirection, Vec<BusId>> = BTreeMap::new();
        let mut output_main_count = 0usize;
        let mut port_owners: BTreeMap<(DeviceId, IoDirection, PortId), Vec<(BusId, usize, bool)>> =
            BTreeMap::new();

        for alias in self.aliases_by_key.values() {
            if let Err(err) = alias.validate() {
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::InvalidColorCode,
                    severity: ConflictSeverity::Error,
                    bus_id: None,
                    slot_index: None,
                    device_id: Some(alias.device_id.clone()),
                    port_id: Some(alias.port_id.clone()),
                    alias_name: Some(alias.alias_name.clone()),
                    message_zh: err.to_string(),
                });
            }
            match self.devices.get(&alias.device_id) {
                None => conflicts.push(ConflictRecord {
                    kind: ConflictKind::MissingDevice,
                    severity: ConflictSeverity::Error,
                    bus_id: None,
                    slot_index: None,
                    device_id: Some(alias.device_id.clone()),
                    port_id: Some(alias.port_id.clone()),
                    alias_name: Some(alias.alias_name.clone()),
                    message_zh: format!(
                        "别名“{}”引用了不存在的设备 {}",
                        alias.alias_name, alias.device_id
                    ),
                }),
                Some(dev) => {
                    if dev.get_port(alias.direction, &alias.port_id).is_none() {
                        conflicts.push(ConflictRecord {
                            kind: ConflictKind::MissingPhysicalPort,
                            severity: ConflictSeverity::Error,
                            bus_id: None,
                            slot_index: None,
                            device_id: Some(alias.device_id.clone()),
                            port_id: Some(alias.port_id.clone()),
                            alias_name: Some(alias.alias_name.clone()),
                            message_zh: format!(
                                "别名“{}”绑定的{}端口 {} 在设备 {} 中不存在",
                                alias.alias_name, alias.direction, alias.port_id, alias.device_id
                            ),
                        });
                    }
                }
            }
        }

        for bus in self.buses.values() {
            if bus.direction == IoDirection::Output && bus.is_main_bus {
                output_main_count += 1;
            }
            if bus.is_default {
                default_buses_by_dir
                    .entry(bus.direction)
                    .or_default()
                    .push(bus.bus_id.clone());
            }

            let name_key = (bus.direction, bus.bus_name.trim().to_lowercase());
            if let Some(prev) = seen_bus_names.get(&name_key) {
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::DuplicateBusName,
                    severity: ConflictSeverity::Error,
                    bus_id: Some(bus.bus_id.clone()),
                    slot_index: None,
                    device_id: None,
                    port_id: None,
                    alias_name: None,
                    message_zh: format!(
                        "逻辑母线 {} 与 {} 在{}方向存在重名“{}”",
                        bus.bus_id, prev, bus.direction, bus.bus_name
                    ),
                });
            } else {
                seen_bus_names.insert(name_key, bus.bus_id.clone());
            }

            let required_channels = bus.layout.channel_count();
            if bus.slots.len() != required_channels {
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::LayoutSlotCountMismatch,
                    severity: ConflictSeverity::Error,
                    bus_id: Some(bus.bus_id.clone()),
                    slot_index: None,
                    device_id: None,
                    port_id: None,
                    alias_name: None,
                    message_zh: format!(
                        "逻辑母线 {} 的布局 {} 需要 {} 个槽位，实际为 {} 个",
                        bus.bus_id,
                        bus.layout.layout_code(),
                        required_channels,
                        bus.slots.len()
                    ),
                });
            }

            let mut seen_roles = BTreeSet::new();
            let mut seen_indices = BTreeSet::new();

            for slot in &bus.slots {
                total_slots += 1;
                if !seen_indices.insert(slot.slot_index) {
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::DuplicateSlotIndex,
                        severity: ConflictSeverity::Error,
                        bus_id: Some(bus.bus_id.clone()),
                        slot_index: Some(slot.slot_index),
                        device_id: None,
                        port_id: None,
                        alias_name: None,
                        message_zh: format!(
                            "逻辑母线 {} 存在重复槽位索引 {}",
                            bus.bus_id, slot.slot_index
                        ),
                    });
                }
                if !seen_roles.insert(slot.role) {
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::DuplicateSlotRole,
                        severity: ConflictSeverity::Error,
                        bus_id: Some(bus.bus_id.clone()),
                        slot_index: Some(slot.slot_index),
                        device_id: None,
                        port_id: None,
                        alias_name: None,
                        message_zh: format!(
                            "逻辑母线 {} 存在重复声道角色 {}",
                            bus.bus_id,
                            slot.role.label_zh()
                        ),
                    });
                }
                if !slot.trim_db.is_finite()
                    || slot.trim_db < MIN_TRIM_DB
                    || slot.trim_db > MAX_TRIM_DB
                {
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::InvalidTrimGain,
                        severity: ConflictSeverity::Error,
                        bus_id: Some(bus.bus_id.clone()),
                        slot_index: Some(slot.slot_index),
                        device_id: slot.device_id.clone(),
                        port_id: slot.port_id.clone(),
                        alias_name: slot.alias_ref.clone(),
                        message_zh: format!(
                            "逻辑母线 {} 槽位 {} 微调增益 {} dB 超出允许范围",
                            bus.bus_id, slot.slot_index, slot.trim_db
                        ),
                    });
                }

                if let (Some(dev_id), Some(port_id)) = (&slot.device_id, &slot.port_id) {
                    mapped_slots += 1;
                    match self.devices.get(dev_id) {
                        None => conflicts.push(ConflictRecord {
                            kind: ConflictKind::MissingDevice,
                            severity: ConflictSeverity::Error,
                            bus_id: Some(bus.bus_id.clone()),
                            slot_index: Some(slot.slot_index),
                            device_id: Some(dev_id.clone()),
                            port_id: Some(port_id.clone()),
                            alias_name: slot.alias_ref.clone(),
                            message_zh: format!(
                                "逻辑母线 {} 槽位 {} 引用了不存在的设备 {}",
                                bus.bus_id, slot.slot_index, dev_id
                            ),
                        }),
                        Some(dev) => {
                            if dev.get_port(bus.direction, port_id).is_none() {
                                let opposite = match bus.direction {
                                    IoDirection::Input => IoDirection::Output,
                                    IoDirection::Output => IoDirection::Input,
                                };
                                if dev.get_port(opposite, port_id).is_some() {
                                    conflicts.push(ConflictRecord {
                                        kind: ConflictKind::DirectionMismatch,
                                        severity: ConflictSeverity::Error,
                                        bus_id: Some(bus.bus_id.clone()),
                                        slot_index: Some(slot.slot_index),
                                        device_id: Some(dev_id.clone()),
                                        port_id: Some(port_id.clone()),
                                        alias_name: slot.alias_ref.clone(),
                                        message_zh: format!(
                                            "逻辑母线 {} 方向为{}，但端口 {} 仅存在于{}方向",
                                            bus.bus_id, bus.direction, port_id, opposite
                                        ),
                                    });
                                } else {
                                    conflicts.push(ConflictRecord {
                                        kind: ConflictKind::MissingPhysicalPort,
                                        severity: ConflictSeverity::Error,
                                        bus_id: Some(bus.bus_id.clone()),
                                        slot_index: Some(slot.slot_index),
                                        device_id: Some(dev_id.clone()),
                                        port_id: Some(port_id.clone()),
                                        alias_name: slot.alias_ref.clone(),
                                        message_zh: format!(
                                            "设备 {} 中不存在{}物理端口 {}",
                                            dev_id, bus.direction, port_id
                                        ),
                                    });
                                }
                            }
                        }
                    }

                    if let Some(alias_name) = &slot.alias_ref {
                        match self.lookup_alias(dev_id, bus.direction, alias_name) {
                            None => conflicts.push(ConflictRecord {
                                kind: ConflictKind::AliasTargetStale,
                                severity: ConflictSeverity::Warning,
                                bus_id: Some(bus.bus_id.clone()),
                                slot_index: Some(slot.slot_index),
                                device_id: Some(dev_id.clone()),
                                port_id: Some(port_id.clone()),
                                alias_name: Some(alias_name.clone()),
                                message_zh: format!(
                                    "逻辑母线 {} 槽位 {} 引用的别名“{}”在设备 {} 上已失效",
                                    bus.bus_id, slot.slot_index, alias_name, dev_id
                                ),
                            }),
                            Some(bound) if bound.port_id != *port_id => {
                                conflicts.push(ConflictRecord {
                                    kind: ConflictKind::AliasTargetStale,
                                    severity: ConflictSeverity::Warning,
                                    bus_id: Some(bus.bus_id.clone()),
                                    slot_index: Some(slot.slot_index),
                                    device_id: Some(dev_id.clone()),
                                    port_id: Some(port_id.clone()),
                                    alias_name: Some(alias_name.clone()),
                                    message_zh: format!(
                                        "逻辑母线 {} 槽位 {} 的别名“{}”当前指向 {}，与槽位端口 {} 不一致",
                                        bus.bus_id,
                                        slot.slot_index,
                                        alias_name,
                                        bound.port_id,
                                        port_id
                                    ),
                                });
                            }
                            Some(_) => {}
                        }
                    }

                    port_owners
                        .entry((dev_id.clone(), bus.direction, port_id.clone()))
                        .or_default()
                        .push((bus.bus_id.clone(), slot.slot_index, bus.allow_shared_ports));
                }
            }
        }

        for ((dev_id, direction, port_id), owners) in &port_owners {
            if owners.len() > 1 {
                let all_shared = owners.iter().all(|(_, _, shared)| *shared);
                if !all_shared {
                    let owner_desc: Vec<String> = owners
                        .iter()
                        .map(|(bid, idx, _)| format!("{bid}#{idx}"))
                        .collect();
                    conflicts.push(ConflictRecord {
                        kind: ConflictKind::PortDoubleAssigned,
                        severity: ConflictSeverity::Error,
                        bus_id: Some(owners[0].0.clone()),
                        slot_index: Some(owners[0].1),
                        device_id: Some(dev_id.clone()),
                        port_id: Some(port_id.clone()),
                        alias_name: None,
                        message_zh: format!(
                            "设备 {} 的{}物理端口 {} 被多个槽位重复占用：{}",
                            dev_id,
                            direction,
                            port_id,
                            owner_desc.join(", ")
                        ),
                    });
                }
            }
        }

        for (direction, ids) in &default_buses_by_dir {
            if ids.len() > 1 {
                let joined: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
                conflicts.push(ConflictRecord {
                    kind: ConflictKind::MultipleDefaultBuses,
                    severity: ConflictSeverity::Warning,
                    bus_id: Some(ids[0].clone()),
                    slot_index: None,
                    device_id: None,
                    port_id: None,
                    alias_name: None,
                    message_zh: format!(
                        "{}方向存在多个默认逻辑母线：{}",
                        direction,
                        joined.join(", ")
                    ),
                });
            }
        }

        if !self.buses.is_empty() && output_main_count == 0 {
            conflicts.push(ConflictRecord {
                kind: ConflictKind::MainBusMissing,
                severity: ConflictSeverity::Info,
                bus_id: None,
                slot_index: None,
                device_id: None,
                port_id: None,
                alias_name: None,
                message_zh: "当前矩阵尚未标记主输出母线".to_string(),
            });
        }

        let error_count = conflicts
            .iter()
            .filter(|c| c.severity == ConflictSeverity::Error)
            .count();
        let warning_count = conflicts
            .iter()
            .filter(|c| c.severity == ConflictSeverity::Warning)
            .count();
        let info_count = conflicts
            .iter()
            .filter(|c| c.severity == ConflictSeverity::Info)
            .count();
        let unmapped_slots = total_slots.saturating_sub(mapped_slots);
        let fingerprint = compute_audit_fingerprint(
            self.devices.len(),
            self.aliases_by_key.len(),
            self.buses.len(),
            &conflicts,
        );

        MatrixAuditReport {
            total_devices: self.devices.len(),
            total_aliases: self.aliases_by_key.len(),
            total_buses: self.buses.len(),
            total_slots,
            mapped_slots,
            unmapped_slots,
            error_count,
            warning_count,
            info_count,
            is_valid: error_count == 0,
            conflicts,
            fingerprint,
        }
    }

    pub fn plan_device_switch(
        &self,
        target_device_id: &DeviceId,
        policy: &FallbackPolicy,
    ) -> Result<DeviceSwitchPlan, ChannelMapError> {
        let target_device =
            self.devices
                .get(target_device_id)
                .ok_or_else(|| ChannelMapError::DeviceNotFound {
                    device_id: target_device_id.clone(),
                })?;
        let source_device_id =
            self.active_device_id
                .clone()
                .ok_or_else(|| ChannelMapError::DeviceNotFound {
                    device_id: DeviceId("未设置当前活动设备".to_string()),
                })?;

        let mut used_ports: BTreeSet<(IoDirection, PortId)> = BTreeSet::new();
        let mut resolutions = Vec::new();
        let mut bus_summaries = Vec::new();
        let mut warnings_zh = Vec::new();

        let mut bus_order: Vec<&LogicalBusMapping> = self.buses.values().collect();
        bus_order.sort_by(|a, b| {
            b.is_main_bus
                .cmp(&a.is_main_bus)
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.bus_id.cmp(&b.bus_id))
        });

        for bus in bus_order {
            let mut direct_mapped = 0usize;
            let mut fallback_mapped = 0usize;
            let mut unmapped = 0usize;

            let mut sorted_slots: Vec<&BusChannelSlot> = bus.slots.iter().collect();
            sorted_slots.sort_by_key(|slot| slot.slot_index);

            for slot in sorted_slots {
                let old_port_spec = slot.device_id.as_ref().and_then(|dev| {
                    slot.port_id.as_ref().and_then(|pid| {
                        self.devices
                            .get(dev)
                            .and_then(|profile| profile.get_port(bus.direction, pid))
                    })
                });
                let old_alias_name = slot.alias_ref.clone().or_else(|| {
                    slot.device_id.as_ref().and_then(|dev| {
                        slot.port_id.as_ref().and_then(|pid| {
                            self.alias_for_port(dev, bus.direction, pid)
                                .map(|a| a.alias_name.clone())
                        })
                    })
                });

                let mut chosen: Option<(PortId, Option<String>, FallbackStrategy, FallbackStatus)> =
                    None;

                if slot.device_id.as_ref() == Some(target_device_id) {
                    if let Some(pid) = &slot.port_id {
                        if target_device.get_port(bus.direction, pid).is_some()
                            && (!policy.avoid_port_reuse
                                || bus.allow_shared_ports
                                || !used_ports.contains(&(bus.direction, pid.clone())))
                        {
                            let new_alias = self
                                .alias_for_port(target_device_id, bus.direction, pid)
                                .map(|a| a.alias_name.clone());
                            chosen = Some((
                                pid.clone(),
                                new_alias,
                                FallbackStrategy::ExactAlias,
                                FallbackStatus::DirectMapped,
                            ));
                        }
                    }
                }

                if chosen.is_none() {
                    for strategy in &policy.strategies {
                        if let Some((pid, alias_opt, status)) = self.try_resolve_slot_with_strategy(
                            target_device,
                            bus.direction,
                            slot,
                            old_port_spec,
                            old_alias_name.as_deref(),
                            *strategy,
                            &used_ports,
                            policy.avoid_port_reuse && !bus.allow_shared_ports,
                        ) {
                            chosen = Some((pid, alias_opt, *strategy, status));
                            break;
                        }
                    }
                }

                match chosen {
                    Some((new_pid, new_alias, strategy, status)) => {
                        if !bus.allow_shared_ports {
                            used_ports.insert((bus.direction, new_pid.clone()));
                        }
                        match status {
                            FallbackStatus::DirectMapped => direct_mapped += 1,
                            FallbackStatus::FallbackMapped => fallback_mapped += 1,
                            FallbackStatus::Unmapped => unmapped += 1,
                        }
                        let reason_zh = format!(
                            "通过{}映射至设备 {} 端口 {}",
                            strategy.label_zh(),
                            target_device_id,
                            new_pid
                        );
                        resolutions.push(SlotFallbackResolution {
                            bus_id: bus.bus_id.clone(),
                            slot_index: slot.slot_index,
                            role: slot.role,
                            old_device_id: slot.device_id.clone(),
                            old_port_id: slot.port_id.clone(),
                            new_device_id: Some(target_device_id.clone()),
                            new_port_id: Some(new_pid),
                            new_alias_ref: new_alias,
                            strategy_used: Some(strategy),
                            status,
                            reason_zh,
                        });
                    }
                    None => {
                        unmapped += 1;
                        let reason_zh = format!(
                            "目标设备 {} 缺少可用的{}物理端口，槽位保持断开",
                            target_device_id, bus.direction
                        );
                        warnings_zh.push(format!(
                            "母线 {} 槽位 {}（{}）：{}",
                            bus.bus_id,
                            slot.slot_index,
                            slot.role.label_zh(),
                            reason_zh
                        ));
                        resolutions.push(SlotFallbackResolution {
                            bus_id: bus.bus_id.clone(),
                            slot_index: slot.slot_index,
                            role: slot.role,
                            old_device_id: slot.device_id.clone(),
                            old_port_id: slot.port_id.clone(),
                            new_device_id: None,
                            new_port_id: None,
                            new_alias_ref: None,
                            strategy_used: Some(FallbackStrategy::KeepDisconnected),
                            status: FallbackStatus::Unmapped,
                            reason_zh,
                        });
                    }
                }
            }

            bus_summaries.push(BusSwitchSummary {
                bus_id: bus.bus_id.clone(),
                bus_name: bus.bus_name.clone(),
                total_slots: bus.slots.len(),
                direct_mapped,
                fallback_mapped,
                unmapped,
            });
        }

        let total_unmapped: usize = bus_summaries.iter().map(|s| s.unmapped).sum();
        let fully_resolved = total_unmapped == 0;
        let rollback_snapshot_id = format!("pending-snap-{:06}", self.next_snapshot_seq + 1);
        let fingerprint =
            compute_switch_plan_fingerprint(&source_device_id, target_device_id, &resolutions);

        Ok(DeviceSwitchPlan {
            source_device_id,
            target_device_id: target_device_id.clone(),
            bus_summaries,
            resolutions,
            warnings_zh,
            fully_resolved,
            rollback_snapshot_id,
            fingerprint,
        })
    }

    pub fn apply_device_switch(
        &mut self,
        target_device_id: &DeviceId,
        policy: &FallbackPolicy,
    ) -> Result<DeviceSwitchPlan, ChannelMapError> {
        let mut plan = self.plan_device_switch(target_device_id, policy)?;
        let total_unmapped: usize = plan.bus_summaries.iter().map(|s| s.unmapped).sum();
        if !policy.allow_partial_mapping && total_unmapped > 0 {
            return Err(ChannelMapError::SwitchPolicyRejected {
                unmapped_slots: total_unmapped,
                reason: "策略不允许部分映射".to_string(),
            });
        }
        if let Some(max_allowed) = policy.max_unmapped_slots {
            if total_unmapped > max_allowed {
                return Err(ChannelMapError::SwitchPolicyRejected {
                    unmapped_slots: total_unmapped,
                    reason: format!("超过允许的最大未映射槽位数 {max_allowed}"),
                });
            }
        }

        let snap_id = self.capture_snapshot();
        plan.rollback_snapshot_id = snap_id;

        for resolution in &plan.resolutions {
            if let Some(bus) = self.buses.get_mut(&resolution.bus_id) {
                if let Some(slot) = bus
                    .slots
                    .iter_mut()
                    .find(|item| item.slot_index == resolution.slot_index)
                {
                    slot.device_id = resolution.new_device_id.clone();
                    slot.port_id = resolution.new_port_id.clone();
                    slot.alias_ref = resolution.new_alias_ref.clone();
                    if !policy.preserve_trim_and_polarity {
                        slot.trim_db = 0.0;
                        slot.invert_polarity = false;
                    }
                }
            }
        }

        self.active_device_id = Some(target_device_id.clone());
        Ok(plan)
    }

    fn try_resolve_slot_with_strategy(
        &self,
        target_device: &AudioDeviceProfile,
        direction: IoDirection,
        slot: &BusChannelSlot,
        old_port_spec: Option<&PhysicalPortSpec>,
        old_alias_name: Option<&str>,
        strategy: FallbackStrategy,
        used_ports: &BTreeSet<(IoDirection, PortId)>,
        avoid_reuse: bool,
    ) -> Option<(PortId, Option<String>, FallbackStatus)> {
        let is_available = |pid: &PortId| -> bool {
            !avoid_reuse || !used_ports.contains(&(direction, pid.clone()))
        };

        match strategy {
            FallbackStrategy::ExactAlias => {
                let alias_name = old_alias_name?;
                let target_alias =
                    self.lookup_alias(&target_device.device_id, direction, alias_name)?;
                if is_available(&target_alias.port_id)
                    && target_device
                        .get_port(direction, &target_alias.port_id)
                        .is_some()
                {
                    Some((
                        target_alias.port_id.clone(),
                        Some(target_alias.alias_name.clone()),
                        FallbackStatus::DirectMapped,
                    ))
                } else {
                    None
                }
            }
            FallbackStrategy::PreferredRole => {
                for spec in target_device.ordered_ports(direction) {
                    if !spec.connected || !is_available(&spec.port_id) {
                        continue;
                    }
                    let alias_role = self
                        .alias_for_port(&target_device.device_id, direction, &spec.port_id)
                        .and_then(|a| a.preferred_role);
                    if spec.role_hint == Some(slot.role) || alias_role == Some(slot.role) {
                        let alias_name = self
                            .alias_for_port(&target_device.device_id, direction, &spec.port_id)
                            .map(|a| a.alias_name.clone());
                        return Some((
                            spec.port_id.clone(),
                            alias_name,
                            FallbackStatus::FallbackMapped,
                        ));
                    }
                }
                None
            }
            FallbackStrategy::HardwareLabel => {
                let old_label = old_port_spec?.hardware_label.trim().to_lowercase();
                for spec in target_device.ordered_ports(direction) {
                    if !spec.connected || !is_available(&spec.port_id) {
                        continue;
                    }
                    if spec.hardware_label.trim().to_lowercase() == old_label {
                        let alias_name = self
                            .alias_for_port(&target_device.device_id, direction, &spec.port_id)
                            .map(|a| a.alias_name.clone());
                        return Some((
                            spec.port_id.clone(),
                            alias_name,
                            FallbackStatus::FallbackMapped,
                        ));
                    }
                }
                None
            }
            FallbackStrategy::PortIndex => {
                let desired_index = old_port_spec?.port_index;
                for spec in target_device.ordered_ports(direction) {
                    if !spec.connected || !is_available(&spec.port_id) {
                        continue;
                    }
                    if spec.port_index == desired_index {
                        let alias_name = self
                            .alias_for_port(&target_device.device_id, direction, &spec.port_id)
                            .map(|a| a.alias_name.clone());
                        return Some((
                            spec.port_id.clone(),
                            alias_name,
                            FallbackStatus::FallbackMapped,
                        ));
                    }
                }
                None
            }
            FallbackStrategy::SequentialAvailable => {
                for spec in target_device.ordered_ports(direction) {
                    if spec.connected && is_available(&spec.port_id) {
                        let alias_name = self
                            .alias_for_port(&target_device.device_id, direction, &spec.port_id)
                            .map(|a| a.alias_name.clone());
                        return Some((
                            spec.port_id.clone(),
                            alias_name,
                            FallbackStatus::FallbackMapped,
                        ));
                    }
                }
                None
            }
            FallbackStrategy::KeepDisconnected => None,
        }
    }
}

fn validate_alias_name(raw: &str) -> Result<(), ChannelMapError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ChannelMapError::AliasInvalid {
            alias: raw.to_string(),
            reason: "别名不能为空".to_string(),
        });
    }
    if trimmed.chars().count() > MAX_ALIAS_LEN {
        return Err(ChannelMapError::AliasInvalid {
            alias: raw.to_string(),
            reason: format!("超过最大长度 {MAX_ALIAS_LEN} 字符"),
        });
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(ChannelMapError::AliasInvalid {
            alias: raw.to_string(),
            reason: "不能包含控制字符".to_string(),
        });
    }
    Ok(())
}

fn validate_color_hex(color: &str) -> Result<(), ChannelMapError> {
    let bytes = color.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return Err(ChannelMapError::InvalidColorHex {
            color: color.to_string(),
        });
    }
    if !bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        return Err(ChannelMapError::InvalidColorHex {
            color: color.to_string(),
        });
    }
    Ok(())
}

fn normalize_alias_key(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_label_matrix_fingerprint(
    active_device: &Option<DeviceId>,
    rows: &[LabelMatrixRow],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    if let Some(dev) = active_device {
        hash = fnv1a_update(hash, dev.as_str().as_bytes());
    }
    hash = fnv1a_update(hash, b"|");
    for row in rows {
        hash = fnv1a_update(hash, row.bus_id.as_str().as_bytes());
        hash = fnv1a_update(hash, b":");
        hash = fnv1a_update(hash, &(row.slot_index as u64).to_le_bytes());
        hash = fnv1a_update(hash, row.role_short.as_bytes());
        if let Some(dev) = &row.device_id {
            hash = fnv1a_update(hash, dev.as_str().as_bytes());
        }
        if let Some(pid) = &row.port_id {
            hash = fnv1a_update(hash, pid.as_str().as_bytes());
        }
        if let Some(alias) = &row.alias_name {
            hash = fnv1a_update(hash, alias.as_bytes());
        }
        hash = fnv1a_update(hash, &row.trim_db.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &[u8::from(row.invert_polarity), u8::from(row.muted)]);
    }
    format!("label-matrix:{hash:016x}")
}

fn compute_audit_fingerprint(
    device_count: usize,
    alias_count: usize,
    bus_count: usize,
    conflicts: &[ConflictRecord],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &(device_count as u64).to_le_bytes());
    hash = fnv1a_update(hash, &(alias_count as u64).to_le_bytes());
    hash = fnv1a_update(hash, &(bus_count as u64).to_le_bytes());
    for conflict in conflicts {
        hash = fnv1a_update(hash, conflict.kind.label_zh().as_bytes());
        hash = fnv1a_update(hash, conflict.severity.label_zh().as_bytes());
        hash = fnv1a_update(hash, conflict.message_zh.as_bytes());
    }
    format!("audit-matrix:{hash:016x}")
}

fn compute_switch_plan_fingerprint(
    source_device: &DeviceId,
    target_device: &DeviceId,
    resolutions: &[SlotFallbackResolution],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, source_device.as_str().as_bytes());
    hash = fnv1a_update(hash, b"->");
    hash = fnv1a_update(hash, target_device.as_str().as_bytes());
    for res in resolutions {
        hash = fnv1a_update(hash, res.bus_id.as_str().as_bytes());
        hash = fnv1a_update(hash, &(res.slot_index as u64).to_le_bytes());
        if let Some(pid) = &res.new_port_id {
            hash = fnv1a_update(hash, pid.as_str().as_bytes());
        }
        hash = fnv1a_update(hash, res.status.label_zh().as_bytes());
    }
    format!("switch-plan:{hash:016x}")
}

#[cfg(test)]
mod tests;
