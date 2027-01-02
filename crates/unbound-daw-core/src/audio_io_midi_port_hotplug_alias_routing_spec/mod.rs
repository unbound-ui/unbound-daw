#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_IDENTIFIER_LEN: usize = 96;
const MAX_DISPLAY_NAME_LEN: usize = 128;
const MAX_HUB_CHAIN_DEPTH: usize = 7;
const MAX_AUDIT_ENTRIES: usize = 512;
const MIDI_CHANNEL_COUNT: usize = 16;
const MIDI_DATA_MAX: u8 = 127;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_SOSTENUTO_PEDAL: u8 = 66;
const CC_SOFT_PEDAL: u8 = 67;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugRoutingError {
    InvalidIdentifier(String, String),
    InvalidUsbTopologyPath(String),
    InvalidVendorFingerprint(String),
    InvalidMidiChannel(u8),
    InvalidMidiDataByte(String, u8),
    InvalidPitchBendValue(u16),
    InvalidRawMidiFrame(String),
    InvalidNoteRange(u8, u8),
    InvalidTranspose(i8),
    InvalidGraceWindow(u64),
    InvalidPriority(u16),
    DuplicateAliasId(String),
    AliasNotFound(String),
    PhysicalPortNotFound(String),
    PhysicalPortAlreadyRegistered(String),
    DirectionMismatch(String, String),
    DuplicateRouteId(String),
    RouteNotFound(String),
    InvalidRouteEndpoints(String),
    PortAlreadyBound(String, String),
    ManifestVersionUnsupported(u32),
    ManifestChecksumMismatch(u64, u64),
    StateViolation(String),
}

impl fmt::Display for HotplugRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(field, reason) => write!(f, "字段“{}”无效：{}", field, reason),
            Self::InvalidUsbTopologyPath(r) => write!(f, "USB 拓扑路径无效：{}", r),
            Self::InvalidVendorFingerprint(r) => write!(f, "设备厂商指纹无效：{}", r),
            Self::InvalidMidiChannel(ch) => write!(f, "MIDI 通道超出范围：{}（有效 0..=15）", ch),
            Self::InvalidMidiDataByte(field, v) => write!(f, "MIDI 数据“{}”超限：{}", field, v),
            Self::InvalidPitchBendValue(v) => write!(f, "弯音轮数值超限：{}（最大 16383）", v),
            Self::InvalidRawMidiFrame(r) => write!(f, "原始 MIDI 帧无效：{}", r),
            Self::InvalidNoteRange(lo, hi) => write!(f, "音域过滤区间无效：{} 高于 {}", lo, hi),
            Self::InvalidTranspose(s) => write!(f, "移调半音数超限：{}（允许 -48..=48）", s),
            Self::InvalidGraceWindow(ms) => write!(f, "热插拔挂起宽限时间无效：{} 毫秒", ms),
            Self::InvalidPriority(p) => write!(f, "路由优先级无效：{}", p),
            Self::DuplicateAliasId(id) => write!(f, "逻辑别名已存在：{}", id),
            Self::AliasNotFound(id) => write!(f, "未找到逻辑别名：{}", id),
            Self::PhysicalPortNotFound(id) => write!(f, "未找到物理 MIDI 端口：{}", id),
            Self::PhysicalPortAlreadyRegistered(id) => write!(f, "物理端口已注册：{}", id),
            Self::DirectionMismatch(a, p) => write!(f, "别名“{}”与端口“{}”方向不匹配", a, p),
            Self::DuplicateRouteId(id) => write!(f, "路由规则标识重复：{}", id),
            Self::RouteNotFound(id) => write!(f, "未找到路由规则：{}", id),
            Self::InvalidRouteEndpoints(r) => write!(f, "路由端点配置无效：{}", r),
            Self::PortAlreadyBound(p, o) => write!(f, "端口“{}”已被别名“{}”占用", p, o),
            Self::ManifestVersionUnsupported(v) => write!(f, "不支持的清单版本：{}", v),
            Self::ManifestChecksumMismatch(e, a) => {
                write!(f, "会话清单校验和不匹配：期望 {:016x}，实际 {:016x}", e, a)
            }
            Self::StateViolation(r) => write!(f, "路由引擎状态冲突：{}", r),
        }
    }
}

impl std::error::Error for HotplugRoutingError {}

fn validate_identifier(field: &str, value: &str) -> Result<(), HotplugRoutingError> {
    if value.is_empty() {
        return Err(HotplugRoutingError::InvalidIdentifier(
            field.into(),
            "不能为空".into(),
        ));
    }
    if value.len() > MAX_IDENTIFIER_LEN {
        return Err(HotplugRoutingError::InvalidIdentifier(
            field.into(),
            format!("长度超过上限 {}", MAX_IDENTIFIER_LEN),
        ));
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
    {
        return Err(HotplugRoutingError::InvalidIdentifier(
            field.into(),
            "包含非法字符".into(),
        ));
    }
    Ok(())
}

fn validate_display_text(field: &str, value: &str) -> Result<(), HotplugRoutingError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(HotplugRoutingError::InvalidIdentifier(
            field.into(),
            "不能为空".into(),
        ));
    }
    if trimmed.chars().count() > MAX_DISPLAY_NAME_LEN {
        return Err(HotplugRoutingError::InvalidIdentifier(
            field.into(),
            format!("字符数超过上限 {}", MAX_DISPLAY_NAME_LEN),
        ));
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<u8, HotplugRoutingError> {
    if (channel as usize) >= MIDI_CHANNEL_COUNT {
        return Err(HotplugRoutingError::InvalidMidiChannel(channel));
    }
    Ok(channel)
}

fn validate_data_byte(field: &str, value: u8) -> Result<u8, HotplugRoutingError> {
    if value > MIDI_DATA_MAX {
        return Err(HotplugRoutingError::InvalidMidiDataByte(
            field.into(),
            value,
        ));
    }
    Ok(value)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_field(hash: u64, tag: &[u8], value: &[u8]) -> u64 {
    let h = fnv1a_update(fnv1a_update(hash, tag), &[0x1f]);
    fnv1a_update(fnv1a_update(h, value), &[0x1e])
}

macro_rules! define_validated_id {
    ($name:ident, $field:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);
        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, HotplugRoutingError> {
                let raw = value.into();
                validate_identifier($field, &raw)?;
                Ok(Self(raw))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_validated_id!(LogicalAliasId, "逻辑别名标识");
define_validated_id!(PhysicalPortId, "物理端口标识");
define_validated_id!(RouteRuleId, "路由规则标识");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiPortDirection {
    Input,
    Output,
}

impl MidiPortDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiTransportProtocol {
    UsbMidi1,
    UsbMidi2Ump,
    DinOverUsbBridge,
    BluetoothLeMidi,
    NetworkRtpMidi,
    VirtualLoopback,
}

impl MidiTransportProtocol {
    pub fn supports_usb_topology(self) -> bool {
        matches!(
            self,
            Self::UsbMidi1 | Self::UsbMidi2Ump | Self::DinOverUsbBridge
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::UsbMidi1 => 1,
            Self::UsbMidi2Ump => 2,
            Self::DinOverUsbBridge => 3,
            Self::BluetoothLeMidi => 4,
            Self::NetworkRtpMidi => 5,
            Self::VirtualLoopback => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UsbTopologyPath {
    pub host_controller: u8,
    pub root_bus: u8,
    pub hub_port_chain: Vec<u8>,
    pub interface_number: u8,
    pub alt_setting: u8,
    pub jack_index: u8,
}

impl UsbTopologyPath {
    pub fn new(
        host_controller: u8,
        root_bus: u8,
        hub_port_chain: Vec<u8>,
        interface_number: u8,
        alt_setting: u8,
        jack_index: u8,
    ) -> Result<Self, HotplugRoutingError> {
        if hub_port_chain.is_empty() || hub_port_chain.len() > MAX_HUB_CHAIN_DEPTH {
            return Err(HotplugRoutingError::InvalidUsbTopologyPath(format!(
                "集线器端口链长度必须在 1..={} 之间",
                MAX_HUB_CHAIN_DEPTH
            )));
        }
        if hub_port_chain.contains(&0) {
            return Err(HotplugRoutingError::InvalidUsbTopologyPath(
                "USB 端口号必须从 1 开始，不允许为 0".into(),
            ));
        }
        Ok(Self {
            host_controller,
            root_bus,
            hub_port_chain,
            interface_number,
            alt_setting,
            jack_index,
        })
    }

    pub fn canonical_string(&self) -> String {
        let chain: Vec<String> = self.hub_port_chain.iter().map(u8::to_string).collect();
        format!(
            "usb-hc{}-bus{}:{}/if{}.alt{}/jack{}",
            self.host_controller,
            self.root_bus,
            chain.join("."),
            self.interface_number,
            self.alt_setting,
            self.jack_index
        )
    }

    pub fn parse_canonical(input: &str) -> Result<Self, HotplugRoutingError> {
        let err = |m: &str| HotplugRoutingError::InvalidUsbTopologyPath(m.into());
        let parts: Vec<&str> = input.split('/').collect();
        if parts.len() != 3 {
            return Err(err("拓扑路径必须由三段斜杠组成"));
        }
        let (prefix, chain_str) = parts[0]
            .split_once(':')
            .ok_or_else(|| err("缺少冒号分隔符"))?;
        let rest = prefix
            .strip_prefix("usb-hc")
            .ok_or_else(|| err("缺少 usb-hc 前缀"))?;
        let (hc_s, bus_s) = rest
            .split_once("-bus")
            .ok_or_else(|| err("缺少 -bus 总线编号"))?;
        let hc = hc_s
            .parse::<u8>()
            .map_err(|_| err("主机控制器编号解析失败"))?;
        let bus = bus_s.parse::<u8>().map_err(|_| err("根总线编号解析失败"))?;
        let mut chain = Vec::new();
        for seg in chain_str.split('.') {
            chain.push(seg.parse::<u8>().map_err(|_| err("集线器端口号解析失败"))?);
        }
        let if_rest = parts[1]
            .strip_prefix("if")
            .ok_or_else(|| err("接口段缺少 if 前缀"))?;
        let (if_s, alt_s) = if_rest
            .split_once(".alt")
            .ok_or_else(|| err("接口段缺少 .alt"))?;
        let if_num = if_s.parse::<u8>().map_err(|_| err("接口编号解析失败"))?;
        let alt = alt_s.parse::<u8>().map_err(|_| err("备用设置解析失败"))?;
        let jack_s = parts[2]
            .strip_prefix("jack")
            .ok_or_else(|| err("插孔段缺少 jack 前缀"))?;
        let jack = jack_s.parse::<u8>().map_err(|_| err("插孔索引解析失败"))?;
        Self::new(hc, bus, chain, if_num, alt, jack)
    }

    pub fn same_physical_hub(&self, other: &Self) -> bool {
        if self.host_controller != other.host_controller
            || self.root_bus != other.root_bus
            || self.hub_port_chain.len() != other.hub_port_chain.len()
        {
            return false;
        }
        let parent_len = self.hub_port_chain.len().saturating_sub(1);
        self.hub_port_chain[..parent_len] == other.hub_port_chain[..parent_len]
    }

    pub fn topology_distance(&self, other: &Self) -> u16 {
        if self == other {
            return 0;
        }
        if self.host_controller != other.host_controller {
            return 100;
        }
        if self.root_bus != other.root_bus {
            return 50;
        }
        let common = self
            .hub_port_chain
            .iter()
            .zip(&other.hub_port_chain)
            .take_while(|(a, b)| a == b)
            .count();
        let hops = (self.hub_port_chain.len() - common) + (other.hub_port_chain.len() - common);
        let mut dist = (hops as u16) * 8;
        if self.interface_number != other.interface_number {
            dist = dist.saturating_add(3);
        }
        if self.alt_setting != other.alt_setting {
            dist = dist.saturating_add(1);
        }
        if self.jack_index != other.jack_index {
            dist = dist.saturating_add(2);
        }
        dist
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceVendorFingerprint {
    pub vendor_id: u16,
    pub product_id: u16,
    pub manufacturer: String,
    pub product_name: String,
    pub serial_number: Option<String>,
    pub port_name: String,
    pub direction: MidiPortDirection,
    pub protocol: MidiTransportProtocol,
    pub usb_topology: Option<UsbTopologyPath>,
    pub bcd_device: u16,
}

impl DeviceVendorFingerprint {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        vendor_id: u16,
        product_id: u16,
        manufacturer: impl Into<String>,
        product_name: impl Into<String>,
        serial_number: Option<String>,
        port_name: impl Into<String>,
        direction: MidiPortDirection,
        protocol: MidiTransportProtocol,
        usb_topology: Option<UsbTopologyPath>,
        bcd_device: u16,
    ) -> Result<Self, HotplugRoutingError> {
        let manufacturer = manufacturer.into().trim().to_string();
        let product_name = product_name.into().trim().to_string();
        let port_name = port_name.into().trim().to_string();
        validate_display_text("厂商名称", &manufacturer)?;
        validate_display_text("产品名称", &product_name)?;
        validate_display_text("端口名称", &port_name)?;
        if protocol.supports_usb_topology() {
            if vendor_id == 0 || product_id == 0 {
                return Err(HotplugRoutingError::InvalidVendorFingerprint(
                    "USB 设备必须提供非零的 VID 与 PID".into(),
                ));
            }
            if usb_topology.is_none() {
                return Err(HotplugRoutingError::InvalidVendorFingerprint(
                    "USB 传输协议必须附带物理 USB 拓扑路径".into(),
                ));
            }
        }
        let cleaned_serial = match serial_number {
            Some(s) if !s.trim().is_empty() => {
                let t = s.trim().to_string();
                validate_display_text("设备序列号", &t)?;
                Some(t)
            }
            _ => None,
        };
        Ok(Self {
            vendor_id,
            product_id,
            manufacturer,
            product_name,
            serial_number: cleaned_serial,
            port_name,
            direction,
            protocol,
            usb_topology,
            bcd_device,
        })
    }

    pub fn stable_signature_hash(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_field(h, b"vid", &self.vendor_id.to_le_bytes());
        h = fnv1a_field(h, b"pid", &self.product_id.to_le_bytes());
        h = fnv1a_field(h, b"mfr", self.manufacturer.as_bytes());
        h = fnv1a_field(h, b"prd", self.product_name.as_bytes());
        h = fnv1a_field(
            h,
            b"ser",
            self.serial_number.as_deref().unwrap_or("").as_bytes(),
        );
        h = fnv1a_field(h, b"prt", self.port_name.as_bytes());
        h = fnv1a_field(h, b"dir", &[self.direction as u8]);
        h = fnv1a_field(h, b"pro", &[self.protocol.code()]);
        if let Some(ref topo) = self.usb_topology {
            h = fnv1a_field(h, b"top", topo.canonical_string().as_bytes());
        }
        fnv1a_field(h, b"bcd", &self.bcd_device.to_le_bytes())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingerprintMatchPolicy {
    pub require_exact_serial: bool,
    pub require_exact_topology: bool,
    pub allow_same_hub_relocation: bool,
    pub allow_cross_port_relocation: bool,
    pub min_auto_reconnect_score: u16,
}

impl Default for FingerprintMatchPolicy {
    fn default() -> Self {
        Self {
            require_exact_serial: false,
            require_exact_topology: false,
            allow_same_hub_relocation: true,
            allow_cross_port_relocation: true,
            min_auto_reconnect_score: 650,
        }
    }
}

impl FingerprintMatchPolicy {
    pub fn strict_studio_rack() -> Self {
        Self {
            require_exact_serial: false,
            require_exact_topology: true,
            allow_same_hub_relocation: false,
            allow_cross_port_relocation: false,
            min_auto_reconnect_score: 800,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FingerprintMatchLevel {
    Incompatible,
    FallbackNameMatch,
    HardwareModelMatch,
    TopologyVerified,
    ExactIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintMatchScore {
    pub level: FingerprintMatchLevel,
    pub score: u16,
    pub serial_matched: bool,
    pub topology_exact: bool,
    pub topology_distance: Option<u16>,
    pub eligible_for_auto_reconnect: bool,
    pub reason: String,
}

fn incompatible_score(
    reason: &str,
    serial_matched: bool,
    topology_distance: Option<u16>,
) -> FingerprintMatchScore {
    FingerprintMatchScore {
        level: FingerprintMatchLevel::Incompatible,
        score: 0,
        serial_matched,
        topology_exact: false,
        topology_distance,
        eligible_for_auto_reconnect: false,
        reason: reason.to_string(),
    }
}

pub fn evaluate_fingerprint_match(
    expected: &DeviceVendorFingerprint,
    candidate: &DeviceVendorFingerprint,
    policy: FingerprintMatchPolicy,
) -> FingerprintMatchScore {
    if expected.direction != candidate.direction {
        return incompatible_score("端口方向不一致", false, None);
    }
    if expected.protocol != candidate.protocol {
        return incompatible_score("传输协议不一致", false, None);
    }
    let vid_pid_match =
        expected.vendor_id == candidate.vendor_id && expected.product_id == candidate.product_id;
    if expected.protocol.supports_usb_topology() && !vid_pid_match {
        return incompatible_score("USB 厂商或产品标识不匹配", false, None);
    }

    let serial_matched = match (&expected.serial_number, &candidate.serial_number) {
        (Some(es), Some(cs)) if es == cs => true,
        (Some(_), Some(_)) => return incompatible_score("设备序列号冲突", false, None),
        (Some(_), None) | (None, Some(_)) => {
            if policy.require_exact_serial {
                return incompatible_score(
                    "策略要求严格序列号匹配但候选端口缺失序列号",
                    false,
                    None,
                );
            }
            false
        }
        (None, None) => false,
    };

    let (topology_exact, topology_distance, same_hub) =
        match (&expected.usb_topology, &candidate.usb_topology) {
            (Some(et), Some(ct)) => {
                let d = et.topology_distance(ct);
                (d == 0, Some(d), et.same_physical_hub(ct))
            }
            _ => (false, None, false),
        };

    if policy.require_exact_topology && !topology_exact {
        return incompatible_score(
            "策略要求物理 USB 拓扑严格一致",
            serial_matched,
            topology_distance,
        );
    }
    if !topology_exact && topology_distance.is_some() {
        if !same_hub && !policy.allow_cross_port_relocation {
            return incompatible_score(
                "策略禁止跨控制器或跨集线器重连",
                serial_matched,
                topology_distance,
            );
        }
        if same_hub && !policy.allow_same_hub_relocation && !policy.allow_cross_port_relocation {
            return incompatible_score(
                "策略禁止同集线器换口重连",
                serial_matched,
                topology_distance,
            );
        }
    }

    let mut score: u16 = 0;
    if vid_pid_match {
        score = score.saturating_add(300);
    }
    if expected.manufacturer == candidate.manufacturer {
        score = score.saturating_add(80);
    }
    if expected.product_name == candidate.product_name {
        score = score.saturating_add(120);
    }
    if expected.port_name == candidate.port_name {
        score = score.saturating_add(120);
    }
    if expected.bcd_device == candidate.bcd_device {
        score = score.saturating_add(20);
    }
    if serial_matched {
        score = score.saturating_add(300);
    }
    if topology_exact {
        score = score.saturating_add(240);
    } else if let Some(dist) = topology_distance {
        let bonus = if same_hub {
            140u16.saturating_sub(dist.saturating_mul(4))
        } else {
            70u16.saturating_sub(dist / 2)
        };
        score = score.saturating_add(bonus);
    }
    score = score.min(1000);

    let level = if serial_matched && (topology_exact || !expected.protocol.supports_usb_topology())
    {
        FingerprintMatchLevel::ExactIdentity
    } else if topology_exact && vid_pid_match {
        FingerprintMatchLevel::TopologyVerified
    } else if vid_pid_match && (serial_matched || expected.port_name == candidate.port_name) {
        FingerprintMatchLevel::HardwareModelMatch
    } else if expected.port_name == candidate.port_name {
        FingerprintMatchLevel::FallbackNameMatch
    } else {
        FingerprintMatchLevel::Incompatible
    };

    let eligible =
        level != FingerprintMatchLevel::Incompatible && score >= policy.min_auto_reconnect_score;
    let reason = match level {
        FingerprintMatchLevel::ExactIdentity => "序列号与硬件指纹完全吻合",
        FingerprintMatchLevel::TopologyVerified => "物理 USB 拓扑与厂商型号精确匹配",
        FingerprintMatchLevel::HardwareModelMatch => "硬件型号匹配且满足换口重连条件",
        FingerprintMatchLevel::FallbackNameMatch => "通过端口名称回退匹配",
        FingerprintMatchLevel::Incompatible => "指纹匹配度不足",
    };
    FingerprintMatchScore {
        level,
        score,
        serial_matched,
        topology_exact,
        topology_distance,
        eligible_for_auto_reconnect: eligible,
        reason: reason.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    NoteOff(u8, u8, u8),
    NoteOn(u8, u8, u8),
    PolyAftertouch(u8, u8, u8),
    ControlChange(u8, u8, u8),
    ProgramChange(u8, u8),
    ChannelAftertouch(u8, u8),
    PitchBend(u8, u16),
    Clock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    SystemReset,
}

impl MidiEvent {
    pub fn validate(&self) -> Result<(), HotplugRoutingError> {
        match *self {
            Self::NoteOff(ch, d1, d2)
            | Self::NoteOn(ch, d1, d2)
            | Self::PolyAftertouch(ch, d1, d2)
            | Self::ControlChange(ch, d1, d2) => {
                validate_channel(ch)?;
                validate_data_byte("数据字节1", d1)?;
                validate_data_byte("数据字节2", d2)?;
            }
            Self::ProgramChange(ch, d1) | Self::ChannelAftertouch(ch, d1) => {
                validate_channel(ch)?;
                validate_data_byte("数据字节1", d1)?;
            }
            Self::PitchBend(ch, val) => {
                validate_channel(ch)?;
                if val > PITCH_BEND_MAX {
                    return Err(HotplugRoutingError::InvalidPitchBendValue(val));
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn channel(&self) -> Option<u8> {
        match *self {
            Self::NoteOff(ch, ..)
            | Self::NoteOn(ch, ..)
            | Self::PolyAftertouch(ch, ..)
            | Self::ControlChange(ch, ..)
            | Self::ProgramChange(ch, ..)
            | Self::ChannelAftertouch(ch, ..)
            | Self::PitchBend(ch, ..) => Some(ch),
            _ => None,
        }
    }

    pub fn with_channel(&self, new_ch: u8) -> Result<Self, HotplugRoutingError> {
        let ch = validate_channel(new_ch)?;
        Ok(match *self {
            Self::NoteOff(_, a, b) => Self::NoteOff(ch, a, b),
            Self::NoteOn(_, a, b) => Self::NoteOn(ch, a, b),
            Self::PolyAftertouch(_, a, b) => Self::PolyAftertouch(ch, a, b),
            Self::ControlChange(_, a, b) => Self::ControlChange(ch, a, b),
            Self::ProgramChange(_, a) => Self::ProgramChange(ch, a),
            Self::ChannelAftertouch(_, a) => Self::ChannelAftertouch(ch, a),
            Self::PitchBend(_, v) => Self::PitchBend(ch, v),
            other => other,
        })
    }

    pub fn to_raw_bytes(&self) -> Result<Vec<u8>, HotplugRoutingError> {
        self.validate()?;
        Ok(match *self {
            Self::NoteOff(ch, a, b) => vec![0x80 | ch, a, b],
            Self::NoteOn(ch, a, b) => vec![0x90 | ch, a, b],
            Self::PolyAftertouch(ch, a, b) => vec![0xa0 | ch, a, b],
            Self::ControlChange(ch, a, b) => vec![0xb0 | ch, a, b],
            Self::ProgramChange(ch, a) => vec![0xc0 | ch, a],
            Self::ChannelAftertouch(ch, a) => vec![0xd0 | ch, a],
            Self::PitchBend(ch, v) => vec![0xe0 | ch, (v & 0x7f) as u8, ((v >> 7) & 0x7f) as u8],
            Self::Clock => vec![0xf8],
            Self::Start => vec![0xfa],
            Self::Continue => vec![0xfb],
            Self::Stop => vec![0xfc],
            Self::ActiveSensing => vec![0xfe],
            Self::SystemReset => vec![0xff],
        })
    }

    pub fn from_raw_bytes(bytes: &[u8]) -> Result<Self, HotplugRoutingError> {
        let status = *bytes
            .first()
            .ok_or_else(|| HotplugRoutingError::InvalidRawMidiFrame("MIDI 字节流为空".into()))?;
        if status < 0x80 {
            return Err(HotplugRoutingError::InvalidRawMidiFrame(
                "首字节不是合法状态字节".into(),
            ));
        }
        if status >= 0xf8 {
            return match status {
                0xf8 => Ok(Self::Clock),
                0xfa => Ok(Self::Start),
                0xfb => Ok(Self::Continue),
                0xfc => Ok(Self::Stop),
                0xfe => Ok(Self::ActiveSensing),
                0xff => Ok(Self::SystemReset),
                _ => Err(HotplugRoutingError::InvalidRawMidiFrame(format!(
                    "不支持的实时状态字节 0x{:02x}",
                    status
                ))),
            };
        }
        let kind = status & 0xf0;
        let ch = status & 0x0f;
        let ev = match kind {
            0x80 | 0x90 | 0xa0 | 0xb0 | 0xe0 => {
                if bytes.len() != 3 {
                    return Err(HotplugRoutingError::InvalidRawMidiFrame(
                        "需要 3 字节帧".into(),
                    ));
                }
                let d1 = validate_data_byte("数据字节1", bytes[1])?;
                let d2 = validate_data_byte("数据字节2", bytes[2])?;
                match kind {
                    0x80 => Self::NoteOff(ch, d1, d2),
                    0x90 => Self::NoteOn(ch, d1, d2),
                    0xa0 => Self::PolyAftertouch(ch, d1, d2),
                    0xb0 => Self::ControlChange(ch, d1, d2),
                    _ => Self::PitchBend(ch, u16::from(d1) | (u16::from(d2) << 7)),
                }
            }
            0xc0 | 0xd0 => {
                if bytes.len() != 2 {
                    return Err(HotplugRoutingError::InvalidRawMidiFrame(
                        "需要 2 字节帧".into(),
                    ));
                }
                let d1 = validate_data_byte("数据字节1", bytes[1])?;
                if kind == 0xc0 {
                    Self::ProgramChange(ch, d1)
                } else {
                    Self::ChannelAftertouch(ch, d1)
                }
            }
            _ => {
                return Err(HotplugRoutingError::InvalidRawMidiFrame(format!(
                    "不支持的系统状态字节 0x{:02x}",
                    status
                )));
            }
        };
        ev.validate()?;
        Ok(ev)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelMask(u16);

impl ChannelMask {
    pub fn all() -> Self {
        Self(0xffff)
    }

    pub fn none() -> Self {
        Self(0)
    }

    pub fn single(channel: u8) -> Result<Self, HotplugRoutingError> {
        Ok(Self(1u16 << validate_channel(channel)?))
    }

    pub fn from_channels(channels: &[u8]) -> Result<Self, HotplugRoutingError> {
        let mut mask = 0u16;
        for &ch in channels {
            mask |= 1u16 << validate_channel(ch)?;
        }
        Ok(Self(mask))
    }

    pub fn contains(&self, ch: u8) -> bool {
        (ch as usize) < MIDI_CHANNEL_COUNT && (self.0 & (1u16 << ch)) != 0
    }

    pub fn set(&mut self, ch: u8, enabled: bool) -> Result<(), HotplugRoutingError> {
        let valid = validate_channel(ch)?;
        if enabled {
            self.0 |= 1u16 << valid;
        } else {
            self.0 &= !(1u16 << valid);
        }
        Ok(())
    }

    pub fn bits(&self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageFilterFlags {
    pub allow_notes: bool,
    pub allow_poly_aftertouch: bool,
    pub allow_control_change: bool,
    pub allow_program_change: bool,
    pub allow_channel_aftertouch: bool,
    pub allow_pitch_bend: bool,
    pub allow_realtime: bool,
}

impl Default for MessageFilterFlags {
    fn default() -> Self {
        Self {
            allow_notes: true,
            allow_poly_aftertouch: true,
            allow_control_change: true,
            allow_program_change: true,
            allow_channel_aftertouch: true,
            allow_pitch_bend: true,
            allow_realtime: false,
        }
    }
}

impl MessageFilterFlags {
    pub fn allows(&self, event: &MidiEvent) -> bool {
        match event {
            MidiEvent::NoteOn(..) | MidiEvent::NoteOff(..) => self.allow_notes,
            MidiEvent::PolyAftertouch(..) => self.allow_poly_aftertouch,
            MidiEvent::ControlChange(..) => self.allow_control_change,
            MidiEvent::ProgramChange(..) => self.allow_program_change,
            MidiEvent::ChannelAftertouch(..) => self.allow_channel_aftertouch,
            MidiEvent::PitchBend(..) => self.allow_pitch_bend,
            _ => self.allow_realtime,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRemapMode {
    Preserve,
    ForceChannel(u8),
    Offset(i8),
}

impl ChannelRemapMode {
    pub fn validate(&self) -> Result<(), HotplugRoutingError> {
        match *self {
            Self::Preserve => Ok(()),
            Self::ForceChannel(ch) => validate_channel(ch).map(|_| ()),
            Self::Offset(d) if (-15..=15).contains(&d) => Ok(()),
            Self::Offset(d) => Err(HotplugRoutingError::InvalidMidiChannel(d.unsigned_abs())),
        }
    }

    pub fn apply(&self, input_ch: u8) -> u8 {
        match *self {
            Self::Preserve => input_ch,
            Self::ForceChannel(ch) => ch,
            Self::Offset(d) => (i16::from(input_ch) + i16::from(d)).rem_euclid(16) as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityCurveMode {
    Linear,
    Soft,
    Hard,
    Fixed(u8),
}

impl VelocityCurveMode {
    pub fn validate(&self) -> Result<(), HotplugRoutingError> {
        if let Self::Fixed(v) = *self {
            validate_data_byte("固定力度", v)?;
        }
        Ok(())
    }

    pub fn apply(&self, velocity: u8) -> u8 {
        if velocity == 0 {
            return 0;
        }
        match *self {
            Self::Linear => velocity,
            Self::Soft => {
                let x = u32::from(velocity);
                (x + ((127 - x) * 35) / 100).min(127) as u8
            }
            Self::Hard => ((u32::from(velocity) * u32::from(velocity)) / 127).clamp(1, 127) as u8,
            Self::Fixed(v) => v.clamp(1, 127),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteRangeFilter {
    pub low_note: u8,
    pub high_note: u8,
}

impl Default for NoteRangeFilter {
    fn default() -> Self {
        Self {
            low_note: 0,
            high_note: MIDI_DATA_MAX,
        }
    }
}

impl NoteRangeFilter {
    pub fn new(low_note: u8, high_note: u8) -> Result<Self, HotplugRoutingError> {
        validate_data_byte("最低音符", low_note)?;
        validate_data_byte("最高音符", high_note)?;
        if low_note > high_note {
            return Err(HotplugRoutingError::InvalidNoteRange(low_note, high_note));
        }
        Ok(Self {
            low_note,
            high_note,
        })
    }

    pub fn contains(&self, note: u8) -> bool {
        note >= self.low_note && note <= self.high_note
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcFilterMode {
    AllowAll,
    AllowOnly(BTreeSet<u8>),
    BlockList(BTreeSet<u8>),
    Remap(BTreeMap<u8, u8>),
}

impl CcFilterMode {
    pub fn validate(&self) -> Result<(), HotplugRoutingError> {
        match self {
            Self::AllowAll => Ok(()),
            Self::AllowOnly(s) | Self::BlockList(s) => {
                for &cc in s {
                    validate_data_byte("控制器编号", cc)?;
                }
                Ok(())
            }
            Self::Remap(m) => {
                for (&src, &dst) in m {
                    validate_data_byte("源控制器", src)?;
                    validate_data_byte("目标控制器", dst)?;
                }
                Ok(())
            }
        }
    }

    pub fn transform_cc(&self, cc: u8) -> Option<u8> {
        match self {
            Self::AllowAll => Some(cc),
            Self::AllowOnly(s) => s.contains(&cc).then_some(cc),
            Self::BlockList(s) => (!s.contains(&cc)).then_some(cc),
            Self::Remap(m) => Some(*m.get(&cc).unwrap_or(&cc)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingMatrixRule {
    pub rule_id: RouteRuleId,
    pub source_alias: LogicalAliasId,
    pub destination_alias: LogicalAliasId,
    pub enabled: bool,
    pub priority: u16,
    pub channel_mask: ChannelMask,
    pub message_filter: MessageFilterFlags,
    pub remap_mode: ChannelRemapMode,
    pub note_range: NoteRangeFilter,
    pub transpose_semitones: i8,
    pub velocity_curve: VelocityCurveMode,
    pub cc_filter: CcFilterMode,
}

impl RoutingMatrixRule {
    pub fn validate(&self) -> Result<(), HotplugRoutingError> {
        if self.source_alias == self.destination_alias {
            return Err(HotplugRoutingError::InvalidRouteEndpoints(
                "源逻辑别名与目标逻辑别名不能相同".into(),
            ));
        }
        if self.priority == 0 {
            return Err(HotplugRoutingError::InvalidPriority(0));
        }
        self.remap_mode.validate()?;
        NoteRangeFilter::new(self.note_range.low_note, self.note_range.high_note)?;
        if !(-48..=48).contains(&self.transpose_semitones) {
            return Err(HotplugRoutingError::InvalidTranspose(
                self.transpose_semitones,
            ));
        }
        self.velocity_curve.validate()?;
        self.cc_filter.validate()
    }

    fn transpose_note(&self, note: u8) -> Option<u8> {
        if !self.note_range.contains(note) {
            return None;
        }
        let shifted = i16::from(note) + i16::from(self.transpose_semitones);
        (0..=127).contains(&shifted).then_some(shifted as u8)
    }

    pub fn transform_event(
        &self,
        event: MidiEvent,
    ) -> Result<Option<MidiEvent>, HotplugRoutingError> {
        event.validate()?;
        if !self.enabled || !self.message_filter.allows(&event) {
            return Ok(None);
        }
        if let Some(ch) = event.channel() {
            if !self.channel_mask.contains(ch) {
                return Ok(None);
            }
        }
        let mapped = match event.channel() {
            Some(ch) => event.with_channel(self.remap_mode.apply(ch))?,
            None => event,
        };
        let out = match mapped {
            MidiEvent::NoteOn(ch, n, v) => {
                let Some(tn) = self.transpose_note(n) else {
                    return Ok(None);
                };
                MidiEvent::NoteOn(ch, tn, self.velocity_curve.apply(v))
            }
            MidiEvent::NoteOff(ch, n, v) => {
                let Some(tn) = self.transpose_note(n) else {
                    return Ok(None);
                };
                MidiEvent::NoteOff(ch, tn, v)
            }
            MidiEvent::PolyAftertouch(ch, n, p) => {
                let Some(tn) = self.transpose_note(n) else {
                    return Ok(None);
                };
                MidiEvent::PolyAftertouch(ch, tn, p)
            }
            MidiEvent::ControlChange(ch, cc, v) => {
                let Some(next_cc) = self.cc_filter.transform_cc(cc) else {
                    return Ok(None);
                };
                MidiEvent::ControlChange(ch, next_cc, v)
            }
            other => other,
        };
        Ok(Some(out))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanupPolicy {
    pub send_explicit_note_offs: bool,
    pub release_sustain_pedals: bool,
    pub send_all_notes_off_cc: bool,
    pub send_all_sound_off_cc: bool,
    pub reset_all_controllers_cc: bool,
    pub recenter_pitch_bend: bool,
}

impl Default for CleanupPolicy {
    fn default() -> Self {
        Self {
            send_explicit_note_offs: true,
            release_sustain_pedals: true,
            send_all_notes_off_cc: true,
            send_all_sound_off_cc: false,
            reset_all_controllers_cc: false,
            recenter_pitch_bend: true,
        }
    }
}

impl CleanupPolicy {
    pub fn emergency_panic() -> Self {
        Self {
            send_explicit_note_offs: true,
            release_sustain_pedals: true,
            send_all_notes_off_cc: true,
            send_all_sound_off_cc: true,
            reset_all_controllers_cc: true,
            recenter_pitch_bend: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupScope {
    SingleChannel(u8),
    ActiveChannelsOnly,
    AllSixteenChannels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupPacket {
    pub destination_alias: LogicalAliasId,
    pub target_port_id: Option<PhysicalPortId>,
    pub event: MidiEvent,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ChannelVoiceState {
    active_notes: BTreeMap<u8, u16>,
    sustain_down: bool,
    sostenuto_down: bool,
    soft_down: bool,
    pitch_bend_non_center: bool,
}

impl ChannelVoiceState {
    fn is_dirty(&self) -> bool {
        !self.active_notes.is_empty()
            || self.sustain_down
            || self.sostenuto_down
            || self.soft_down
            || self.pitch_bend_non_center
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveVoiceTracker {
    per_alias: BTreeMap<LogicalAliasId, BTreeMap<u8, ChannelVoiceState>>,
}

impl ActiveVoiceTracker {
    pub fn new() -> Self {
        Self {
            per_alias: BTreeMap::new(),
        }
    }

    pub fn observe_event(&mut self, alias_id: &LogicalAliasId, event: MidiEvent) {
        match event {
            MidiEvent::NoteOn(ch, note, vel) if vel == 0 => self.release_note(alias_id, ch, note),
            MidiEvent::NoteOn(ch, note, _) => {
                let st = self
                    .per_alias
                    .entry(alias_id.clone())
                    .or_default()
                    .entry(ch)
                    .or_default();
                let cnt = st.active_notes.entry(note).or_insert(0);
                *cnt = cnt.saturating_add(1);
            }
            MidiEvent::NoteOff(ch, note, _) => self.release_note(alias_id, ch, note),
            MidiEvent::ControlChange(ch, cc, val) => {
                let st = self
                    .per_alias
                    .entry(alias_id.clone())
                    .or_default()
                    .entry(ch)
                    .or_default();
                match cc {
                    CC_SUSTAIN_PEDAL => st.sustain_down = val >= 64,
                    CC_SOSTENUTO_PEDAL => st.sostenuto_down = val >= 64,
                    CC_SOFT_PEDAL => st.soft_down = val >= 64,
                    CC_ALL_NOTES_OFF | CC_ALL_SOUND_OFF => st.active_notes.clear(),
                    CC_RESET_ALL_CONTROLLERS => {
                        st.sustain_down = false;
                        st.sostenuto_down = false;
                        st.soft_down = false;
                        st.pitch_bend_non_center = false;
                    }
                    _ => {}
                }
            }
            MidiEvent::PitchBend(ch, val) => {
                let st = self
                    .per_alias
                    .entry(alias_id.clone())
                    .or_default()
                    .entry(ch)
                    .or_default();
                st.pitch_bend_non_center = val != PITCH_BEND_CENTER;
            }
            _ => {}
        }
    }

    fn release_note(&mut self, alias_id: &LogicalAliasId, ch: u8, note: u8) {
        if let Some(st) = self
            .per_alias
            .get_mut(alias_id)
            .and_then(|c| c.get_mut(&ch))
        {
            if let Some(cnt) = st.active_notes.get_mut(&note) {
                if *cnt <= 1 {
                    st.active_notes.remove(&note);
                } else {
                    *cnt -= 1;
                }
            }
        }
    }

    pub fn active_note_count(&self, alias_id: &LogicalAliasId) -> usize {
        self.per_alias
            .get(alias_id)
            .map(|chs| chs.values().map(|s| s.active_notes.len()).sum())
            .unwrap_or(0)
    }

    pub fn total_active_notes(&self) -> usize {
        self.per_alias
            .values()
            .flat_map(|c| c.values())
            .map(|s| s.active_notes.len())
            .sum()
    }

    pub fn drain_cleanup_events(
        &mut self,
        alias_id: &LogicalAliasId,
        scope: CleanupScope,
        policy: CleanupPolicy,
    ) -> Result<Vec<MidiEvent>, HotplugRoutingError> {
        let channels: Vec<u8> = match scope {
            CleanupScope::SingleChannel(ch) => vec![validate_channel(ch)?],
            CleanupScope::ActiveChannelsOnly => self
                .per_alias
                .get(alias_id)
                .map(|c| {
                    c.iter()
                        .filter(|(_, s)| s.is_dirty())
                        .map(|(&ch, _)| ch)
                        .collect()
                })
                .unwrap_or_default(),
            CleanupScope::AllSixteenChannels => (0..MIDI_CHANNEL_COUNT as u8).collect(),
        };

        let mut events = Vec::new();
        for ch in channels {
            let st = self
                .per_alias
                .get_mut(alias_id)
                .and_then(|c| c.remove(&ch))
                .unwrap_or_default();
            if policy.send_explicit_note_offs {
                for &note in st.active_notes.keys() {
                    events.push(MidiEvent::NoteOff(ch, note, 0));
                }
            }
            if policy.release_sustain_pedals {
                if st.sustain_down || matches!(scope, CleanupScope::AllSixteenChannels) {
                    events.push(MidiEvent::ControlChange(ch, CC_SUSTAIN_PEDAL, 0));
                }
                if st.sostenuto_down {
                    events.push(MidiEvent::ControlChange(ch, CC_SOSTENUTO_PEDAL, 0));
                }
                if st.soft_down {
                    events.push(MidiEvent::ControlChange(ch, CC_SOFT_PEDAL, 0));
                }
            }
            if policy.send_all_notes_off_cc {
                events.push(MidiEvent::ControlChange(ch, CC_ALL_NOTES_OFF, 0));
            }
            if policy.send_all_sound_off_cc {
                events.push(MidiEvent::ControlChange(ch, CC_ALL_SOUND_OFF, 0));
            }
            if policy.reset_all_controllers_cc {
                events.push(MidiEvent::ControlChange(ch, CC_RESET_ALL_CONTROLLERS, 0));
            }
            if policy.recenter_pitch_bend
                && (st.pitch_bend_non_center || matches!(scope, CleanupScope::AllSixteenChannels))
            {
                events.push(MidiEvent::PitchBend(ch, PITCH_BEND_CENTER));
            }
        }
        Ok(events)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalPortPresence {
    Online,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalPortDescriptor {
    pub port_id: PhysicalPortId,
    pub fingerprint: DeviceVendorFingerprint,
    pub presence: PhysicalPortPresence,
    pub last_event_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasBindingState {
    Unbound,
    Bound {
        port_id: PhysicalPortId,
        bound_at_ms: u64,
        match_level: FingerprintMatchLevel,
        match_score: u16,
    },
    Suspended {
        last_port_id: PhysicalPortId,
        suspended_at_ms: u64,
        grace_deadline_ms: u64,
    },
    Conflict {
        candidate_ports: Vec<PhysicalPortId>,
        detected_at_ms: u64,
    },
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalAliasBinding {
    pub alias_id: LogicalAliasId,
    pub display_name: String,
    pub expected_fingerprint: DeviceVendorFingerprint,
    pub match_policy: FingerprintMatchPolicy,
    pub auto_reconnect: bool,
    pub suspend_grace_ms: u64,
    pub state: AliasBindingState,
    pub reconnect_count: u32,
}

impl LogicalAliasBinding {
    pub fn direction(&self) -> MidiPortDirection {
        self.expected_fingerprint.direction
    }

    pub fn bound_port_id(&self) -> Option<&PhysicalPortId> {
        match &self.state {
            AliasBindingState::Bound { port_id, .. } => Some(port_id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Attached {
        port_id: PhysicalPortId,
        fingerprint: DeviceVendorFingerprint,
        timestamp_ms: u64,
    },
    Detached {
        port_id: PhysicalPortId,
        timestamp_ms: u64,
    },
    ReEnumerated {
        port_id: PhysicalPortId,
        fingerprint: DeviceVendorFingerprint,
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedMidiPacket {
    pub rule_id: RouteRuleId,
    pub source_alias: LogicalAliasId,
    pub destination_alias: LogicalAliasId,
    pub target_port_id: Option<PhysicalPortId>,
    pub event: MidiEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugAuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub category: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugOutcome {
    pub rebound_aliases: Vec<(LogicalAliasId, PhysicalPortId)>,
    pub suspended_aliases: Vec<LogicalAliasId>,
    pub conflict_aliases: Vec<(LogicalAliasId, Vec<PhysicalPortId>)>,
    pub cleanup_packets: Vec<CleanupPacket>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAliasManifest {
    pub schema_version: u32,
    pub session_name: String,
    pub exported_at_ms: u64,
    pub aliases: Vec<LogicalAliasBinding>,
    pub routes: Vec<RoutingMatrixRule>,
    pub checksum: u64,
}

impl SessionAliasManifest {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_field(h, b"ver", &self.schema_version.to_le_bytes());
        h = fnv1a_field(h, b"ses", self.session_name.as_bytes());
        h = fnv1a_field(h, b"ts", &self.exported_at_ms.to_le_bytes());
        for a in &self.aliases {
            h = fnv1a_field(h, b"aid", a.alias_id.as_str().as_bytes());
            h = fnv1a_field(h, b"adn", a.display_name.as_bytes());
            h = fnv1a_field(
                h,
                b"afp",
                &a.expected_fingerprint.stable_signature_hash().to_le_bytes(),
            );
            h = fnv1a_field(h, b"agr", &a.suspend_grace_ms.to_le_bytes());
            h = fnv1a_field(h, b"aar", &[u8::from(a.auto_reconnect)]);
        }
        for r in &self.routes {
            h = fnv1a_field(h, b"rid", r.rule_id.as_str().as_bytes());
            h = fnv1a_field(h, b"rsrc", r.source_alias.as_str().as_bytes());
            h = fnv1a_field(h, b"rdst", r.destination_alias.as_str().as_bytes());
            h = fnv1a_field(h, b"rmsk", &r.channel_mask.bits().to_le_bytes());
            h = fnv1a_field(h, b"rpri", &r.priority.to_le_bytes());
            h = fnv1a_field(h, b"rtr", &[r.transpose_semitones as u8]);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHealthReport {
    pub online_physical_ports: usize,
    pub total_aliases: usize,
    pub bound_aliases: usize,
    pub suspended_aliases: usize,
    pub conflict_aliases: usize,
    pub unbound_aliases: usize,
    pub disabled_aliases: usize,
    pub total_routes: usize,
    pub active_routes: usize,
    pub active_voice_notes: usize,
    pub audit_entries: usize,
}

#[derive(Debug, Clone)]
pub struct MidiHotplugAliasRoutingEngine {
    session_name: String,
    ports: BTreeMap<PhysicalPortId, PhysicalPortDescriptor>,
    aliases: BTreeMap<LogicalAliasId, LogicalAliasBinding>,
    routes: BTreeMap<RouteRuleId, RoutingMatrixRule>,
    voice_tracker: ActiveVoiceTracker,
    cleanup_policy: CleanupPolicy,
    audit_log: Vec<HotplugAuditEntry>,
    audit_seq: u64,
}

impl MidiHotplugAliasRoutingEngine {
    pub fn new(session_name: impl Into<String>) -> Result<Self, HotplugRoutingError> {
        let name = session_name.into().trim().to_string();
        validate_display_text("会话名称", &name)?;
        Ok(Self {
            session_name: name,
            ports: BTreeMap::new(),
            aliases: BTreeMap::new(),
            routes: BTreeMap::new(),
            voice_tracker: ActiveVoiceTracker::new(),
            cleanup_policy: CleanupPolicy::default(),
            audit_log: Vec::new(),
            audit_seq: 0,
        })
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    pub fn set_cleanup_policy(&mut self, policy: CleanupPolicy) {
        self.cleanup_policy = policy;
    }

    pub fn aliases(&self) -> &BTreeMap<LogicalAliasId, LogicalAliasBinding> {
        &self.aliases
    }

    pub fn ports(&self) -> &BTreeMap<PhysicalPortId, PhysicalPortDescriptor> {
        &self.ports
    }

    pub fn routes(&self) -> &BTreeMap<RouteRuleId, RoutingMatrixRule> {
        &self.routes
    }

    pub fn voice_tracker(&self) -> &ActiveVoiceTracker {
        &self.voice_tracker
    }

    pub fn audit_log(&self) -> &[HotplugAuditEntry] {
        &self.audit_log
    }

    fn record_audit(&mut self, timestamp_ms: u64, category: &str, detail: String) {
        self.audit_seq = self.audit_seq.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(HotplugAuditEntry {
            sequence: self.audit_seq,
            timestamp_ms,
            category: category.to_string(),
            detail,
        });
    }

    pub fn register_alias(
        &mut self,
        alias_id: LogicalAliasId,
        display_name: impl Into<String>,
        expected_fingerprint: DeviceVendorFingerprint,
        match_policy: FingerprintMatchPolicy,
        auto_reconnect: bool,
        suspend_grace_ms: u64,
        timestamp_ms: u64,
    ) -> Result<(), HotplugRoutingError> {
        if self.aliases.contains_key(&alias_id) {
            return Err(HotplugRoutingError::DuplicateAliasId(alias_id.to_string()));
        }
        let clean_name = display_name.into().trim().to_string();
        validate_display_text("别名显示名称", &clean_name)?;
        if suspend_grace_ms == 0 || suspend_grace_ms > 3_600_000 {
            return Err(HotplugRoutingError::InvalidGraceWindow(suspend_grace_ms));
        }
        self.aliases.insert(
            alias_id.clone(),
            LogicalAliasBinding {
                alias_id: alias_id.clone(),
                display_name: clean_name,
                expected_fingerprint,
                match_policy,
                auto_reconnect,
                suspend_grace_ms,
                state: AliasBindingState::Unbound,
                reconnect_count: 0,
            },
        );
        self.record_audit(
            timestamp_ms,
            "别名注册",
            format!("注册逻辑别名 {}", alias_id),
        );
        Ok(())
    }

    pub fn disable_alias(
        &mut self,
        alias_id: &LogicalAliasId,
        timestamp_ms: u64,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        if !self.aliases.contains_key(alias_id) {
            return Err(HotplugRoutingError::AliasNotFound(alias_id.to_string()));
        }
        let cleanup = self.cleanup_for_affected_alias(alias_id, self.cleanup_policy)?;
        if let Some(b) = self.aliases.get_mut(alias_id) {
            b.state = AliasBindingState::Disabled;
        }
        self.record_audit(
            timestamp_ms,
            "别名禁用",
            format!("禁用逻辑别名 {}", alias_id),
        );
        Ok(cleanup)
    }

    pub fn bind_alias_manually(
        &mut self,
        alias_id: &LogicalAliasId,
        port_id: &PhysicalPortId,
        timestamp_ms: u64,
    ) -> Result<(), HotplugRoutingError> {
        let port = self
            .ports
            .get(port_id)
            .ok_or_else(|| HotplugRoutingError::PhysicalPortNotFound(port_id.to_string()))?
            .clone();
        if port.presence != PhysicalPortPresence::Online {
            return Err(HotplugRoutingError::StateViolation(
                "物理端口已离线，无法手动绑定".into(),
            ));
        }
        let alias = self
            .aliases
            .get(alias_id)
            .ok_or_else(|| HotplugRoutingError::AliasNotFound(alias_id.to_string()))?;
        if alias.direction() != port.fingerprint.direction {
            return Err(HotplugRoutingError::DirectionMismatch(
                alias_id.to_string(),
                port_id.to_string(),
            ));
        }
        if let Some((owner, _)) = self
            .aliases
            .iter()
            .find(|(id, a)| *id != alias_id && a.bound_port_id() == Some(port_id))
        {
            return Err(HotplugRoutingError::PortAlreadyBound(
                port_id.to_string(),
                owner.to_string(),
            ));
        }
        let score = evaluate_fingerprint_match(
            &alias.expected_fingerprint,
            &port.fingerprint,
            alias.match_policy,
        );
        if let Some(target) = self.aliases.get_mut(alias_id) {
            let recovering = matches!(
                target.state,
                AliasBindingState::Suspended { .. } | AliasBindingState::Conflict { .. }
            );
            target.expected_fingerprint = port.fingerprint;
            target.state = AliasBindingState::Bound {
                port_id: port_id.clone(),
                bound_at_ms: timestamp_ms,
                match_level: score.level,
                match_score: score.score,
            };
            if recovering {
                target.reconnect_count = target.reconnect_count.saturating_add(1);
            }
        }
        self.record_audit(
            timestamp_ms,
            "手动绑定",
            format!("{} -> {}", alias_id, port_id),
        );
        Ok(())
    }

    pub fn swap_alias_bindings(
        &mut self,
        first_alias: &LogicalAliasId,
        second_alias: &LogicalAliasId,
        timestamp_ms: u64,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        if first_alias == second_alias {
            return Err(HotplugRoutingError::StateViolation(
                "不能与自身交换绑定".into(),
            ));
        }
        let a = self
            .aliases
            .get(first_alias)
            .ok_or_else(|| HotplugRoutingError::AliasNotFound(first_alias.to_string()))?
            .clone();
        let b = self
            .aliases
            .get(second_alias)
            .ok_or_else(|| HotplugRoutingError::AliasNotFound(second_alias.to_string()))?
            .clone();
        if a.direction() != b.direction() {
            return Err(HotplugRoutingError::StateViolation(
                "不同方向别名不可交换".into(),
            ));
        }
        let mut cleanup = self.cleanup_for_affected_alias(first_alias, self.cleanup_policy)?;
        cleanup.extend(self.cleanup_for_affected_alias(second_alias, self.cleanup_policy)?);
        if let Some(ea) = self.aliases.get_mut(first_alias) {
            ea.state = b.state;
            ea.expected_fingerprint = b.expected_fingerprint;
        }
        if let Some(eb) = self.aliases.get_mut(second_alias) {
            eb.state = a.state;
            eb.expected_fingerprint = a.expected_fingerprint;
        }
        self.record_audit(
            timestamp_ms,
            "绑定交换",
            format!("{} <-> {}", first_alias, second_alias),
        );
        Ok(cleanup)
    }

    pub fn add_route_rule(
        &mut self,
        rule: RoutingMatrixRule,
        timestamp_ms: u64,
    ) -> Result<(), HotplugRoutingError> {
        rule.validate()?;
        if self.routes.contains_key(&rule.rule_id) {
            return Err(HotplugRoutingError::DuplicateRouteId(
                rule.rule_id.to_string(),
            ));
        }
        let src = self
            .aliases
            .get(&rule.source_alias)
            .ok_or_else(|| HotplugRoutingError::AliasNotFound(rule.source_alias.to_string()))?;
        let dst = self.aliases.get(&rule.destination_alias).ok_or_else(|| {
            HotplugRoutingError::AliasNotFound(rule.destination_alias.to_string())
        })?;
        if src.direction() != MidiPortDirection::Input
            || dst.direction() != MidiPortDirection::Output
        {
            return Err(HotplugRoutingError::InvalidRouteEndpoints(
                "路由必须从输入别名指向输出别名".into(),
            ));
        }
        let id = rule.rule_id.clone();
        self.routes.insert(id.clone(), rule);
        self.record_audit(timestamp_ms, "路由创建", format!("添加路由 {}", id));
        Ok(())
    }

    pub fn remove_route_rule(
        &mut self,
        rule_id: &RouteRuleId,
        timestamp_ms: u64,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        let rule = self
            .routes
            .remove(rule_id)
            .ok_or_else(|| HotplugRoutingError::RouteNotFound(rule_id.to_string()))?;
        let cleanup = self.build_cleanup_packets(
            &rule.destination_alias,
            CleanupScope::ActiveChannelsOnly,
            self.cleanup_policy,
        )?;
        self.record_audit(timestamp_ms, "路由移除", format!("移除路由 {}", rule_id));
        Ok(cleanup)
    }

    pub fn process_hotplug_event(
        &mut self,
        event: HotplugEvent,
    ) -> Result<HotplugOutcome, HotplugRoutingError> {
        match event {
            HotplugEvent::Attached {
                port_id,
                fingerprint,
                timestamp_ms,
            } => {
                if self
                    .ports
                    .get(&port_id)
                    .is_some_and(|p| p.presence == PhysicalPortPresence::Online)
                {
                    return Err(HotplugRoutingError::PhysicalPortAlreadyRegistered(
                        port_id.to_string(),
                    ));
                }
                self.ports.insert(
                    port_id.clone(),
                    PhysicalPortDescriptor {
                        port_id: port_id.clone(),
                        fingerprint,
                        presence: PhysicalPortPresence::Online,
                        last_event_ms: timestamp_ms,
                    },
                );
                self.record_audit(
                    timestamp_ms,
                    "端口接入",
                    format!("物理端口 {} 上线", port_id),
                );
                self.reconcile_bindings(timestamp_ms)
            }
            HotplugEvent::ReEnumerated {
                port_id,
                fingerprint,
                timestamp_ms,
            } => {
                self.ports.insert(
                    port_id.clone(),
                    PhysicalPortDescriptor {
                        port_id: port_id.clone(),
                        fingerprint,
                        presence: PhysicalPortPresence::Online,
                        last_event_ms: timestamp_ms,
                    },
                );
                self.record_audit(
                    timestamp_ms,
                    "端口重枚举",
                    format!("物理端口 {} 重枚举", port_id),
                );
                self.reconcile_bindings(timestamp_ms)
            }
            HotplugEvent::Detached {
                port_id,
                timestamp_ms,
            } => {
                let port = self.ports.get_mut(&port_id).ok_or_else(|| {
                    HotplugRoutingError::PhysicalPortNotFound(port_id.to_string())
                })?;
                port.presence = PhysicalPortPresence::Removed;
                port.last_event_ms = timestamp_ms;

                let affected: Vec<LogicalAliasId> = self
                    .aliases
                    .iter()
                    .filter(|(_, a)| a.bound_port_id() == Some(&port_id))
                    .map(|(id, _)| id.clone())
                    .collect();
                let mut suspended_aliases = Vec::new();
                let mut cleanup_packets = Vec::new();
                for alias_id in affected {
                    cleanup_packets
                        .extend(self.cleanup_for_affected_alias(&alias_id, self.cleanup_policy)?);
                    if let Some(b) = self.aliases.get_mut(&alias_id) {
                        b.state = AliasBindingState::Suspended {
                            last_port_id: port_id.clone(),
                            suspended_at_ms: timestamp_ms,
                            grace_deadline_ms: timestamp_ms.saturating_add(b.suspend_grace_ms),
                        };
                    }
                    suspended_aliases.push(alias_id);
                }
                self.record_audit(
                    timestamp_ms,
                    "端口拔出",
                    format!("{} 离线，挂起 {} 个别名", port_id, suspended_aliases.len()),
                );
                Ok(HotplugOutcome {
                    rebound_aliases: Vec::new(),
                    suspended_aliases,
                    conflict_aliases: Vec::new(),
                    cleanup_packets,
                })
            }
        }
    }

    fn reconcile_bindings(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<HotplugOutcome, HotplugRoutingError> {
        let mut occupied: BTreeSet<PhysicalPortId> = self
            .aliases
            .values()
            .filter_map(|a| a.bound_port_id().cloned())
            .collect();
        let candidates: Vec<LogicalAliasId> = self
            .aliases
            .iter()
            .filter(|(_, a)| {
                a.auto_reconnect
                    && matches!(
                        a.state,
                        AliasBindingState::Unbound
                            | AliasBindingState::Suspended { .. }
                            | AliasBindingState::Conflict { .. }
                    )
            })
            .map(|(id, _)| id.clone())
            .collect();

        let mut rebound_aliases = Vec::new();
        let mut conflict_aliases = Vec::new();

        for alias_id in candidates {
            let Some(alias) = self.aliases.get(&alias_id).cloned() else {
                continue;
            };
            let mut scored: Vec<(PhysicalPortId, FingerprintMatchScore)> = self
                .ports
                .values()
                .filter(|p| {
                    p.presence == PhysicalPortPresence::Online && !occupied.contains(&p.port_id)
                })
                .map(|p| {
                    let s = evaluate_fingerprint_match(
                        &alias.expected_fingerprint,
                        &p.fingerprint,
                        alias.match_policy,
                    );
                    (p.port_id.clone(), s)
                })
                .filter(|(_, s)| s.eligible_for_auto_reconnect)
                .collect();
            scored.sort_by(|(ia, sa), (ib, sb)| {
                sb.score
                    .cmp(&sa.score)
                    .then_with(|| sb.level.cmp(&sa.level))
                    .then_with(|| ia.cmp(ib))
            });
            if scored.is_empty() {
                continue;
            }
            let (top_score, top_level) = (scored[0].1.score, scored[0].1.level);
            let tied: Vec<PhysicalPortId> = scored
                .iter()
                .filter(|(_, s)| s.score == top_score && s.level == top_level)
                .map(|(id, _)| id.clone())
                .collect();
            if tied.len() > 1 {
                if let Some(entry) = self.aliases.get_mut(&alias_id) {
                    entry.state = AliasBindingState::Conflict {
                        candidate_ports: tied.clone(),
                        detected_at_ms: timestamp_ms,
                    };
                }
                conflict_aliases.push((alias_id.clone(), tied));
                self.record_audit(
                    timestamp_ms,
                    "绑定冲突",
                    format!("{} 命中多端口等分", alias_id),
                );
                continue;
            }

            let (chosen_port, best) = scored[0].clone();
            let has_competitor = !best.serial_matched
                && !best.topology_exact
                && self.aliases.iter().any(|(oid, other)| {
                    oid != &alias_id
                        && other.auto_reconnect
                        && matches!(
                            other.state,
                            AliasBindingState::Unbound
                                | AliasBindingState::Suspended { .. }
                                | AliasBindingState::Conflict { .. }
                        )
                        && self.ports.get(&chosen_port).is_some_and(|pd| {
                            let os = evaluate_fingerprint_match(
                                &other.expected_fingerprint,
                                &pd.fingerprint,
                                other.match_policy,
                            );
                            os.eligible_for_auto_reconnect
                                && os.score == best.score
                                && os.level == best.level
                        })
                });
            if has_competitor {
                if let Some(entry) = self.aliases.get_mut(&alias_id) {
                    entry.state = AliasBindingState::Conflict {
                        candidate_ports: vec![chosen_port.clone()],
                        detected_at_ms: timestamp_ms,
                    };
                }
                conflict_aliases.push((alias_id.clone(), vec![chosen_port]));
                self.record_audit(
                    timestamp_ms,
                    "多别名竞争",
                    format!("{} 竞争无序列号端口", alias_id),
                );
                continue;
            }

            occupied.insert(chosen_port.clone());
            if let Some(entry) = self.aliases.get_mut(&alias_id) {
                let recovering = matches!(
                    entry.state,
                    AliasBindingState::Suspended { .. } | AliasBindingState::Conflict { .. }
                );
                entry.state = AliasBindingState::Bound {
                    port_id: chosen_port.clone(),
                    bound_at_ms: timestamp_ms,
                    match_level: best.level,
                    match_score: best.score,
                };
                if recovering {
                    entry.reconnect_count = entry.reconnect_count.saturating_add(1);
                }
            }
            rebound_aliases.push((alias_id.clone(), chosen_port.clone()));
            self.record_audit(
                timestamp_ms,
                "自动重连",
                format!("{} -> {}", alias_id, chosen_port),
            );
        }

        Ok(HotplugOutcome {
            rebound_aliases,
            suspended_aliases: Vec::new(),
            conflict_aliases,
            cleanup_packets: Vec::new(),
        })
    }

    pub fn sweep_expired_suspensions(&mut self, now_ms: u64) -> Vec<LogicalAliasId> {
        let mut expired = Vec::new();
        for (alias_id, binding) in &mut self.aliases {
            if let AliasBindingState::Suspended {
                grace_deadline_ms, ..
            } = binding.state
            {
                if now_ms >= grace_deadline_ms {
                    binding.state = AliasBindingState::Unbound;
                    expired.push(alias_id.clone());
                }
            }
        }
        if !expired.is_empty() {
            self.record_audit(
                now_ms,
                "挂起超时",
                format!("{} 个别名挂起超时", expired.len()),
            );
        }
        expired
    }

    pub fn route_incoming_midi(
        &mut self,
        source_port_id: &PhysicalPortId,
        event: MidiEvent,
    ) -> Result<Vec<RoutedMidiPacket>, HotplugRoutingError> {
        event.validate()?;
        let Some(source_alias) = self
            .aliases
            .iter()
            .find(|(_, a)| {
                a.direction() == MidiPortDirection::Input
                    && a.bound_port_id() == Some(source_port_id)
            })
            .map(|(id, _)| id.clone())
        else {
            return Ok(Vec::new());
        };
        let mut rules: Vec<RoutingMatrixRule> = self
            .routes
            .values()
            .filter(|r| r.enabled && r.source_alias == source_alias)
            .cloned()
            .collect();
        rules.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });

        let mut packets = Vec::new();
        for rule in rules {
            let Some(out_event) = rule.transform_event(event)? else {
                continue;
            };
            let target_port_id = self
                .aliases
                .get(&rule.destination_alias)
                .and_then(|a| a.bound_port_id().cloned());
            if target_port_id.is_none() {
                continue;
            }
            self.voice_tracker
                .observe_event(&rule.destination_alias, out_event);
            packets.push(RoutedMidiPacket {
                rule_id: rule.rule_id,
                source_alias: source_alias.clone(),
                destination_alias: rule.destination_alias,
                target_port_id,
                event: out_event,
            });
        }
        Ok(packets)
    }

    fn cleanup_for_affected_alias(
        &mut self,
        alias_id: &LogicalAliasId,
        policy: CleanupPolicy,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        let direction = self
            .aliases
            .get(alias_id)
            .ok_or_else(|| HotplugRoutingError::AliasNotFound(alias_id.to_string()))?
            .direction();
        let destinations: Vec<LogicalAliasId> = match direction {
            MidiPortDirection::Output => vec![alias_id.clone()],
            MidiPortDirection::Input => self
                .routes
                .values()
                .filter(|r| r.source_alias == *alias_id)
                .map(|r| r.destination_alias.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        };
        let mut packets = Vec::new();
        for dst in destinations {
            packets.extend(self.build_cleanup_packets(
                &dst,
                CleanupScope::ActiveChannelsOnly,
                policy,
            )?);
        }
        Ok(packets)
    }

    fn build_cleanup_packets(
        &mut self,
        destination_alias: &LogicalAliasId,
        scope: CleanupScope,
        policy: CleanupPolicy,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        let target_port_id = self
            .aliases
            .get(destination_alias)
            .and_then(|a| a.bound_port_id().cloned());
        let events = self
            .voice_tracker
            .drain_cleanup_events(destination_alias, scope, policy)?;
        Ok(events
            .into_iter()
            .map(|event| CleanupPacket {
                destination_alias: destination_alias.clone(),
                target_port_id: target_port_id.clone(),
                event,
            })
            .collect())
    }

    pub fn trigger_global_panic(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<Vec<CleanupPacket>, HotplugRoutingError> {
        let outputs: Vec<LogicalAliasId> = self
            .aliases
            .iter()
            .filter(|(_, a)| a.direction() == MidiPortDirection::Output)
            .map(|(id, _)| id.clone())
            .collect();
        let mut packets = Vec::new();
        for dst in outputs {
            packets.extend(self.build_cleanup_packets(
                &dst,
                CleanupScope::AllSixteenChannels,
                CleanupPolicy::emergency_panic(),
            )?);
        }
        self.record_audit(
            timestamp_ms,
            "全局消音",
            format!("生成 {} 条清理报文", packets.len()),
        );
        Ok(packets)
    }

    pub fn export_manifest(&self, exported_at_ms: u64) -> SessionAliasManifest {
        let mut manifest = SessionAliasManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            session_name: self.session_name.clone(),
            exported_at_ms,
            aliases: self.aliases.values().cloned().collect(),
            routes: self.routes.values().cloned().collect(),
            checksum: 0,
        };
        manifest.checksum = manifest.compute_checksum();
        manifest
    }

    pub fn import_manifest(
        manifest: &SessionAliasManifest,
        timestamp_ms: u64,
    ) -> Result<Self, HotplugRoutingError> {
        if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(HotplugRoutingError::ManifestVersionUnsupported(
                manifest.schema_version,
            ));
        }
        let actual = manifest.compute_checksum();
        if actual != manifest.checksum {
            return Err(HotplugRoutingError::ManifestChecksumMismatch(
                manifest.checksum,
                actual,
            ));
        }
        let mut engine = Self::new(&manifest.session_name)?;
        for a in &manifest.aliases {
            engine.register_alias(
                a.alias_id.clone(),
                a.display_name.clone(),
                a.expected_fingerprint.clone(),
                a.match_policy,
                a.auto_reconnect,
                a.suspend_grace_ms,
                timestamp_ms,
            )?;
        }
        for r in &manifest.routes {
            engine.add_route_rule(r.clone(), timestamp_ms)?;
        }
        engine.record_audit(
            timestamp_ms,
            "清单恢复",
            format!("恢复 {} 个别名", engine.aliases.len()),
        );
        Ok(engine)
    }

    pub fn health_report(&self) -> EngineHealthReport {
        let (mut bound, mut suspended, mut conflict, mut unbound, mut disabled) = (0, 0, 0, 0, 0);
        for a in self.aliases.values() {
            match a.state {
                AliasBindingState::Bound { .. } => bound += 1,
                AliasBindingState::Suspended { .. } => suspended += 1,
                AliasBindingState::Conflict { .. } => conflict += 1,
                AliasBindingState::Unbound => unbound += 1,
                AliasBindingState::Disabled => disabled += 1,
            }
        }
        let online_physical_ports = self
            .ports
            .values()
            .filter(|p| p.presence == PhysicalPortPresence::Online)
            .count();
        let active_routes = self
            .routes
            .values()
            .filter(|r| {
                r.enabled
                    && self
                        .aliases
                        .get(&r.source_alias)
                        .and_then(|a| a.bound_port_id())
                        .is_some()
                    && self
                        .aliases
                        .get(&r.destination_alias)
                        .and_then(|a| a.bound_port_id())
                        .is_some()
            })
            .count();
        EngineHealthReport {
            online_physical_ports,
            total_aliases: self.aliases.len(),
            bound_aliases: bound,
            suspended_aliases: suspended,
            conflict_aliases: conflict,
            unbound_aliases: unbound,
            disabled_aliases: disabled,
            total_routes: self.routes.len(),
            active_routes,
            active_voice_notes: self.voice_tracker.total_active_notes(),
            audit_entries: self.audit_log.len(),
        }
    }
}

#[cfg(test)]
mod tests;
