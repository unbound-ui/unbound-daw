use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

pub type BridgeResult<T> = Result<T, BridgeSpecError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeSpecError {
    EmptyIdentifier(&'static str),
    DuplicateEntry(&'static str, String),
    MissingEntry(&'static str, String),
    PortNotFound(String, String),
    InvalidPtpDomain(u8),
    InvalidSampleRate(u32),
    InvalidClockIdentityLength(usize),
    InvalidClockIdentityHex(String),
    InvalidLinkEndpoint(String),
    InvalidRedundancyPair(String),
    TopologyCycleDetected(Vec<String>),
    InvalidThreshold(String),
    InvalidPolicy(String),
    InvalidBufferFill(u8),
    InsufficientClockSources,
    ProtocolMismatch(String),
    SampleRateIncompatible(String),
}

impl fmt::Display for BridgeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(k) => write!(f, "{}标识不能为空", k),
            Self::DuplicateEntry(k, id) => write!(f, "重复的{}: {}", k, id),
            Self::MissingEntry(k, id) => write!(f, "未找到{}: {}", k, id),
            Self::PortNotFound(n, p) => write!(f, "节点 {} 缺少端口 {}", n, p),
            Self::InvalidPtpDomain(d) => write!(f, "PTP 域编号无效: {}", d),
            Self::InvalidSampleRate(r) => write!(f, "采样率不支持: {} Hz", r),
            Self::InvalidClockIdentityLength(n) => write!(f, "时钟身份长度无效: {}", n),
            Self::InvalidClockIdentityHex(s) => write!(f, "时钟身份十六进制无效: {}", s),
            Self::InvalidLinkEndpoint(m) => write!(f, "链路端点无效: {}", m),
            Self::InvalidRedundancyPair(m) => write!(f, "冗余平面配对无效: {}", m),
            Self::TopologyCycleDetected(p) => write!(f, "检测到同步环路: {}", p.join("->")),
            Self::InvalidThreshold(m) => write!(f, "阈值参数无效: {}", m),
            Self::InvalidPolicy(m) => write!(f, "策略参数无效: {}", m),
            Self::InvalidBufferFill(v) => write!(f, "缓冲水位无效: {}%", v),
            Self::InsufficientClockSources => write!(f, "无可用候选时钟源"),
            Self::ProtocolMismatch(m) => write!(f, "协议不兼容: {}", m),
            Self::SampleRateIncompatible(m) => write!(f, "采样率域不兼容: {}", m),
        }
    }
}

impl std::error::Error for BridgeSpecError {}

macro_rules! define_id {
    ($name:ident, $label:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);
        impl $name {
            pub fn new(raw: impl Into<String>) -> BridgeResult<Self> {
                let s = raw.into();
                if s.trim().is_empty() {
                    return Err(BridgeSpecError::EmptyIdentifier($label));
                }
                Ok(Self(s))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

macro_rules! label_enum {
    ($name:ident { $($variant:ident => $label:expr),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name { $($variant,)+ }
        impl $name {
            pub fn label_zh(self) -> &'static str {
                match self { $(Self::$variant => $label,)+ }
            }
        }
    };
}

define_id!(BridgeNodeId, "节点");
define_id!(ClockDomainId, "时钟域");
define_id!(LinkId, "链路");
define_id!(PortId, "端口");

label_enum!(RedundancyRole {
    Primary => "主网口 (Primary/A)",
    Secondary => "备网口 (Secondary/B)",
    Standalone => "单网口模式",
});

label_enum!(DriftSeverity {
    Normal => "正常范围",
    Warning => "漂移告警",
    Critical => "严重漂移",
    LossOfLock => "时钟失锁",
});

label_enum!(SrcDecisionMode {
    BypassBitExact => "旁路直通",
    EnableSyncRatio => "同步倍率重采样",
    EnableAsyncDomain => "异步跨域重采样",
    BlockedIncompatible => "策略阻断",
});

label_enum!(FailoverTrigger {
    None => "无触发",
    LinkDown => "物理链路断开",
    PtpTimeout => "PTP 同步超时",
    ExcessivePacketLoss => "丢包率超限",
    HighJitter => "网络抖动超限",
    Aes50SyncLost => "AES50 失锁",
    ManualSwitch => "人工切换",
});

label_enum!(BmcaComparisonField {
    Priority1 => "优先级一",
    ClockClass => "时钟等级",
    ClockAccuracy => "时钟精度",
    OffsetScaledLogVariance => "对数方差",
    Priority2 => "优先级二",
    StepsRemoved => "网络跳数",
    ClockIdentity => "时钟身份标识",
    Tie => "完全相同",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NetworkProtocol {
    DantePtpV1,
    DantePtpV2,
    Aes50Sync,
}

impl NetworkProtocol {
    pub fn is_dante(self) -> bool {
        matches!(self, Self::DantePtpV1 | Self::DantePtpV2)
    }

    pub fn is_aes50(self) -> bool {
        matches!(self, Self::Aes50Sync)
    }
}

impl fmt::Display for NetworkProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::DantePtpV1 => "Dante (PTP v1)",
            Self::DantePtpV2 => "Dante (PTP v2)",
            Self::Aes50Sync => "AES50 (物理层同步)",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PtpVersion {
    V1,
    V2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpDomainNumber(u8);

impl PtpDomainNumber {
    pub fn new(value: u8) -> BridgeResult<Self> {
        if value > 127 {
            return Err(BridgeSpecError::InvalidPtpDomain(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aes50FrameMode {
    Standard48k,
    Double96k,
}

impl Aes50FrameMode {
    pub fn max_channels_per_link(self) -> u16 {
        match self {
            Self::Standard48k => 48,
            Self::Double96k => 24,
        }
    }

    pub fn expected_sample_rate(self) -> SampleRateHz {
        match self {
            Self::Standard48k => SampleRateHz::Hz48000,
            Self::Double96k => SampleRateHz::Hz96000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateHz {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl SampleRateHz {
    pub fn from_u32(hz: u32) -> BridgeResult<Self> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            other => Err(BridgeSpecError::InvalidSampleRate(other)),
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn base_family_hz(self) -> u32 {
        if matches!(self, Self::Hz44100 | Self::Hz88200 | Self::Hz176400) {
            44_100
        } else {
            48_000
        }
    }

    pub fn is_same_family(self, other: Self) -> bool {
        self.base_family_hz() == other.base_family_hz()
    }

    pub fn is_aes50_supported(self) -> bool {
        matches!(self, Self::Hz48000 | Self::Hz96000)
    }

    pub fn integer_ratio(self, target: Self) -> Option<(u32, u32)> {
        if !self.is_same_family(target) {
            return None;
        }
        Some((
            target.as_u32() / target.base_family_hz(),
            self.as_u32() / self.base_family_hz(),
        ))
    }
}

impl fmt::Display for SampleRateHz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.as_u32())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockIdentity([u8; 8]);

impl ClockIdentity {
    pub fn from_slice(slice: &[u8]) -> BridgeResult<Self> {
        if slice.len() != 8 {
            return Err(BridgeSpecError::InvalidClockIdentityLength(slice.len()));
        }
        let mut buf = [0u8; 8];
        buf.copy_from_slice(slice);
        Ok(Self(buf))
    }

    pub fn from_hex(raw: &str) -> BridgeResult<Self> {
        let cleaned: String = raw
            .chars()
            .filter(|c| !matches!(c, ':' | '-' | ' '))
            .collect();
        if cleaned.len() != 16 {
            return Err(BridgeSpecError::InvalidClockIdentityHex(raw.to_string()));
        }
        let mut bytes = [0u8; 8];
        for idx in 0..8 {
            let pair = cleaned
                .get(idx * 2..idx * 2 + 2)
                .ok_or_else(|| BridgeSpecError::InvalidClockIdentityHex(raw.to_string()))?;
            let val = u8::from_str_radix(pair, 16)
                .map_err(|_| BridgeSpecError::InvalidClockIdentityHex(raw.to_string()))?;
            if let Some(slot) = bytes.get_mut(idx) {
                *slot = val;
            }
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 8] {
        &self.0
    }

    pub fn to_formatted_hex(self) -> String {
        let b = self.0;
        format!(
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockLockState {
    FreeRunning,
    Acquiring,
    Locked,
    Holdover,
    Unlocked,
}

impl ClockLockState {
    pub fn is_audio_safe(self) -> bool {
        matches!(self, Self::Locked | Self::Holdover)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRunning => "自由振荡",
            Self::Acquiring => "锁定捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持模式",
            Self::Unlocked => "失锁告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortRole {
    Master,
    Slave,
    Passive,
    BoundaryBridge,
    Listening,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SrcQualityTier {
    BroadcastUltra,
    StudioHigh,
    LiveStandard,
    EmergencyLow,
}

impl SrcQualityTier {
    pub fn nominal_latency_us(self) -> u32 {
        match self {
            Self::BroadcastUltra => 1450,
            Self::StudioHigh => 720,
            Self::LiveStandard => 320,
            Self::EmergencyLow => 120,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BroadcastUltra => "广播级超高质量",
            Self::StudioHigh => "录音棚高质量",
            Self::LiveStandard => "现场低延迟标准",
            Self::EmergencyLow => "应急低开销",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkPortSpec {
    pub port_id: PortId,
    pub protocol: NetworkProtocol,
    pub redundancy_role: RedundancyRole,
    pub port_role: PortRole,
}

impl NetworkPortSpec {
    pub fn new(
        port_id: PortId,
        protocol: NetworkProtocol,
        redundancy_role: RedundancyRole,
        port_role: PortRole,
    ) -> Self {
        Self {
            port_id,
            protocol,
            redundancy_role,
            port_role,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaDataset {
    pub node_id: BridgeNodeId,
    pub protocol: NetworkProtocol,
    pub priority1: u8,
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub offset_scaled_log_variance: u16,
    pub priority2: u8,
    pub clock_identity: ClockIdentity,
    pub steps_removed: u16,
    pub preferred_master: bool,
    pub external_clock_present: bool,
    pub ptp_version: Option<PtpVersion>,
    pub ptp_domain: Option<PtpDomainNumber>,
    pub lock_state: ClockLockState,
}

impl BmcaDataset {
    pub fn validate(&self) -> BridgeResult<()> {
        if self.protocol.is_dante() && self.ptp_version.is_none() {
            return Err(BridgeSpecError::ProtocolMismatch(format!(
                "Dante 节点 {} 缺少 PTP 版本声明",
                self.node_id
            )));
        }
        Ok(())
    }

    pub fn effective_priority1(&self) -> u8 {
        match (self.preferred_master, self.external_clock_present) {
            (true, true) => self.priority1.saturating_sub(20),
            (true, false) => self.priority1.saturating_sub(10),
            _ => self.priority1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockNodeSpec {
    pub node_id: BridgeNodeId,
    pub display_name: String,
    pub domain_id: ClockDomainId,
    pub protocol: NetworkProtocol,
    pub sample_rate: SampleRateHz,
    pub aes50_frame_mode: Option<Aes50FrameMode>,
    pub hardware_src_available: bool,
    pub src_quality_tier: SrcQualityTier,
    pub is_bridge_boundary: bool,
    pub bmca: BmcaDataset,
    pub ports: BTreeMap<PortId, NetworkPortSpec>,
}

impl ClockNodeSpec {
    pub fn new(
        node_id: BridgeNodeId,
        display_name: impl Into<String>,
        domain_id: ClockDomainId,
        protocol: NetworkProtocol,
        sample_rate: SampleRateHz,
        bmca: BmcaDataset,
    ) -> BridgeResult<Self> {
        bmca.validate()?;
        if protocol.is_aes50() && !sample_rate.is_aes50_supported() {
            return Err(BridgeSpecError::SampleRateIncompatible(format!(
                "AES50 节点 {} 仅支持 48kHz 或 96kHz",
                node_id
            )));
        }
        let aes50_frame_mode =
            protocol
                .is_aes50()
                .then_some(if sample_rate == SampleRateHz::Hz96000 {
                    Aes50FrameMode::Double96k
                } else {
                    Aes50FrameMode::Standard48k
                });
        Ok(Self {
            node_id,
            display_name: display_name.into(),
            domain_id,
            protocol,
            sample_rate,
            aes50_frame_mode,
            hardware_src_available: false,
            src_quality_tier: SrcQualityTier::LiveStandard,
            is_bridge_boundary: false,
            bmca,
            ports: BTreeMap::new(),
        })
    }

    pub fn add_port(&mut self, port: NetworkPortSpec) -> BridgeResult<()> {
        if self.ports.contains_key(&port.port_id) {
            return Err(BridgeSpecError::DuplicateEntry(
                "端口",
                port.port_id.to_string(),
            ));
        }
        self.ports.insert(port.port_id.clone(), port);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeLinkSpec {
    pub link_id: LinkId,
    pub src_node: BridgeNodeId,
    pub src_port: PortId,
    pub dst_node: BridgeNodeId,
    pub dst_port: PortId,
    pub protocol: NetworkProtocol,
    pub redundancy_role: RedundancyRole,
    pub one_way_delay_ps: u64,
    pub mtu_bytes: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockDomainSpec {
    pub domain_id: ClockDomainId,
    pub label: String,
    pub protocol: NetworkProtocol,
    pub ptp_domain: Option<PtpDomainNumber>,
    pub nominal_sample_rate: SampleRateHz,
    pub require_hardware_src_on_bridge: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ClockDomainBridgeTopology {
    domains: BTreeMap<ClockDomainId, ClockDomainSpec>,
    nodes: BTreeMap<BridgeNodeId, ClockNodeSpec>,
    links: BTreeMap<LinkId, BridgeLinkSpec>,
}

impl ClockDomainBridgeTopology {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_domain(&mut self, domain: ClockDomainSpec) -> BridgeResult<()> {
        if self.domains.contains_key(&domain.domain_id) {
            return Err(BridgeSpecError::DuplicateEntry(
                "时钟域",
                domain.domain_id.to_string(),
            ));
        }
        if domain.protocol.is_aes50() && !domain.nominal_sample_rate.is_aes50_supported() {
            return Err(BridgeSpecError::SampleRateIncompatible(format!(
                "AES50 时钟域 {} 仅支持 48kHz/96kHz",
                domain.domain_id
            )));
        }
        self.domains.insert(domain.domain_id.clone(), domain);
        Ok(())
    }

    pub fn register_node(&mut self, node: ClockNodeSpec) -> BridgeResult<()> {
        if !self.domains.contains_key(&node.domain_id) {
            return Err(BridgeSpecError::MissingEntry(
                "时钟域",
                node.domain_id.to_string(),
            ));
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(BridgeSpecError::DuplicateEntry(
                "节点",
                node.node_id.to_string(),
            ));
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn register_link(&mut self, link: BridgeLinkSpec) -> BridgeResult<()> {
        if self.links.contains_key(&link.link_id) {
            return Err(BridgeSpecError::DuplicateEntry(
                "链路",
                link.link_id.to_string(),
            ));
        }
        if link.src_node == link.dst_node {
            return Err(BridgeSpecError::InvalidLinkEndpoint(format!(
                "链路 {} 不能自环",
                link.link_id
            )));
        }
        let sp = self
            .nodes
            .get(&link.src_node)
            .ok_or_else(|| BridgeSpecError::MissingEntry("节点", link.src_node.to_string()))?
            .ports
            .get(&link.src_port)
            .ok_or_else(|| {
                BridgeSpecError::PortNotFound(link.src_node.to_string(), link.src_port.to_string())
            })?;
        let dp = self
            .nodes
            .get(&link.dst_node)
            .ok_or_else(|| BridgeSpecError::MissingEntry("节点", link.dst_node.to_string()))?
            .ports
            .get(&link.dst_port)
            .ok_or_else(|| {
                BridgeSpecError::PortNotFound(link.dst_node.to_string(), link.dst_port.to_string())
            })?;
        if sp.protocol != dp.protocol || sp.protocol != link.protocol {
            return Err(BridgeSpecError::ProtocolMismatch(format!(
                "链路 {} 协议不一致",
                link.link_id
            )));
        }
        if sp.redundancy_role != RedundancyRole::Standalone
            && dp.redundancy_role != RedundancyRole::Standalone
            && sp.redundancy_role != dp.redundancy_role
        {
            return Err(BridgeSpecError::InvalidRedundancyPair(format!(
                "链路 {} 跨冗余平面",
                link.link_id
            )));
        }
        self.links.insert(link.link_id.clone(), link);
        Ok(())
    }

    pub fn cross_domain_links(&self) -> Vec<&BridgeLinkSpec> {
        self.links
            .values()
            .filter(|l| {
                l.enabled
                    && match (self.nodes.get(&l.src_node), self.nodes.get(&l.dst_node)) {
                        (Some(s), Some(d)) => s.domain_id != d.domain_id,
                        _ => false,
                    }
            })
            .collect()
    }

    pub fn detect_sync_cycle(&self) -> Option<Vec<String>> {
        let mut adj: BTreeMap<BridgeNodeId, BTreeSet<BridgeNodeId>> = BTreeMap::new();
        for id in self.nodes.keys() {
            adj.entry(id.clone()).or_default();
        }
        for l in self
            .links
            .values()
            .filter(|l| l.enabled && l.redundancy_role != RedundancyRole::Secondary)
        {
            adj.entry(l.src_node.clone())
                .or_default()
                .insert(l.dst_node.clone());
        }
        let (mut state, mut stack) = (BTreeMap::new(), Vec::new());
        for id in self.nodes.keys() {
            if matches!(state.get(id), Some(1 | 2)) {
                continue;
            }
            if let Some(cycle) = Self::dfs_cycle(id, &adj, &mut state, &mut stack) {
                return Some(cycle);
            }
        }
        None
    }

    fn dfs_cycle(
        curr: &BridgeNodeId,
        adj: &BTreeMap<BridgeNodeId, BTreeSet<BridgeNodeId>>,
        state: &mut BTreeMap<BridgeNodeId, u8>,
        stack: &mut Vec<BridgeNodeId>,
    ) -> Option<Vec<String>> {
        state.insert(curr.clone(), 1);
        stack.push(curr.clone());
        if let Some(neighbors) = adj.get(curr) {
            for next in neighbors {
                match state.get(next).copied() {
                    Some(1) => {
                        let pos = match stack.iter().position(|x| x == next) {
                            Some(i) => i,
                            None => 0,
                        };
                        let mut path: Vec<String> =
                            stack[pos..].iter().map(ToString::to_string).collect();
                        path.push(next.to_string());
                        return Some(path);
                    }
                    Some(2) => {}
                    _ => {
                        if let Some(found) = Self::dfs_cycle(next, adj, state, stack) {
                            return Some(found);
                        }
                    }
                }
            }
        }
        stack.pop();
        state.insert(curr.clone(), 2);
        None
    }

    pub fn validate_topology(&self) -> BridgeResult<()> {
        if let Some(cycle) = self.detect_sync_cycle() {
            return Err(BridgeSpecError::TopologyCycleDetected(cycle));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaDecision {
    pub elected_master: BridgeNodeId,
    pub backup_master: Option<BridgeNodeId>,
    pub master_switched: bool,
    pub split_brain_detected: bool,
    pub ptp_version_mixed: bool,
    pub traces: Vec<String>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy)]
pub struct BmcaArbitrator {
    pub allow_holdover_as_master: bool,
}

impl Default for BmcaArbitrator {
    fn default() -> Self {
        Self {
            allow_holdover_as_master: false,
        }
    }
}

impl BmcaArbitrator {
    pub fn compare_datasets(
        &self,
        a: &BmcaDataset,
        b: &BmcaDataset,
    ) -> (std::cmp::Ordering, BmcaComparisonField) {
        for (ord, f) in [
            (
                a.effective_priority1().cmp(&b.effective_priority1()),
                BmcaComparisonField::Priority1,
            ),
            (
                a.clock_class.cmp(&b.clock_class),
                BmcaComparisonField::ClockClass,
            ),
            (
                a.clock_accuracy.cmp(&b.clock_accuracy),
                BmcaComparisonField::ClockAccuracy,
            ),
            (
                a.offset_scaled_log_variance
                    .cmp(&b.offset_scaled_log_variance),
                BmcaComparisonField::OffsetScaledLogVariance,
            ),
            (
                a.priority2.cmp(&b.priority2),
                BmcaComparisonField::Priority2,
            ),
            (
                a.steps_removed.cmp(&b.steps_removed),
                BmcaComparisonField::StepsRemoved,
            ),
            (
                a.clock_identity.cmp(&b.clock_identity),
                BmcaComparisonField::ClockIdentity,
            ),
        ] {
            if ord != std::cmp::Ordering::Equal {
                return (ord, f);
            }
        }
        (std::cmp::Ordering::Equal, BmcaComparisonField::Tie)
    }

    pub fn elect(
        &self,
        candidates: &[BmcaDataset],
        prev: Option<&BridgeNodeId>,
    ) -> BridgeResult<BmcaDecision> {
        let (mut eligible, mut has_v1, mut has_v2, mut claims) = (Vec::new(), false, false, 0usize);
        for c in candidates {
            c.validate()?;
            if let Some(v) = c.ptp_version {
                if v == PtpVersion::V1 {
                    has_v1 = true;
                } else {
                    has_v2 = true;
                }
            }
            if c.lock_state == ClockLockState::Unlocked
                || (c.lock_state == ClockLockState::Holdover && !self.allow_holdover_as_master)
            {
                continue;
            }
            if c.preferred_master && c.lock_state == ClockLockState::Locked {
                claims += 1;
            }
            eligible.push(c);
        }
        if eligible.is_empty() {
            return Err(BridgeSpecError::InsufficientClockSources);
        }
        eligible.sort_by(|l, r| self.compare_datasets(l, r).0);
        let w = eligible[0];
        let traces = eligible
            .iter()
            .skip(1)
            .map(|ch| {
                let (_, f) = self.compare_datasets(w, ch);
                format!("{} 依据 {} 优于 {}", w.node_id, f.label_zh(), ch.node_id)
            })
            .collect();
        let split_brain_detected = claims > 1;
        let ptp_version_mixed = has_v1 && has_v2;
        let mut notes = vec![format!("选举主时钟为 {}", w.node_id)];
        if split_brain_detected {
            notes.push(format!("检测到 {} 个并行优先主时钟", claims));
        }
        if ptp_version_mixed {
            notes.push("混合存在 PTPv1 与 PTPv2".to_string());
        }
        Ok(BmcaDecision {
            elected_master: w.node_id.clone(),
            backup_master: eligible.get(1).map(|d| d.node_id.clone()),
            master_switched: prev.is_some_and(|p| p != &w.node_id),
            split_brain_detected,
            ptp_version_mixed,
            traces,
            summary_zh: notes.join("；"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftThresholdProfile {
    pub warning_ppm: f64,
    pub critical_ppm: f64,
    pub unlock_ppm: f64,
    pub max_jitter_ns: u64,
    pub ewma_alpha: f64,
}

impl DriftThresholdProfile {
    pub fn dante_default() -> Self {
        Self {
            warning_ppm: 15.0,
            critical_ppm: 40.0,
            unlock_ppm: 100.0,
            max_jitter_ns: 2_000,
            ewma_alpha: 0.25,
        }
    }

    pub fn validate(&self) -> BridgeResult<()> {
        if !(0.0 < self.warning_ppm
            && self.warning_ppm < self.critical_ppm
            && self.critical_ppm < self.unlock_ppm)
        {
            return Err(BridgeSpecError::InvalidThreshold(
                "PPM 阈值顺序错误".to_string(),
            ));
        }
        if !(0.0 < self.ewma_alpha && self.ewma_alpha <= 1.0) {
            return Err(BridgeSpecError::InvalidThreshold(
                "平滑系数须在 (0, 1] 内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDriftSample {
    pub timestamp_us: u64,
    pub measured_ppm: f64,
    pub jitter_ns: u64,
    pub phase_offset_ns: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftEvaluation {
    pub severity: DriftSeverity,
    pub smoothed_ppm: f64,
    pub peak_abs_ppm: f64,
    pub jitter_exceeded: bool,
    pub recommend_enable_src: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct ClockLockStateMachine {
    profile: DriftThresholdProfile,
    state: ClockLockState,
    smoothed_ppm: f64,
    peak_abs_ppm: f64,
    initialized: bool,
    good_run: u32,
    bad_run: u32,
    holdover_start: Option<u64>,
    holdover_limit: u64,
    transitions: Vec<String>,
}

impl ClockLockStateMachine {
    pub fn new(profile: DriftThresholdProfile, holdover_limit: u64) -> BridgeResult<Self> {
        profile.validate()?;
        Ok(Self {
            profile,
            state: ClockLockState::FreeRunning,
            smoothed_ppm: 0.0,
            peak_abs_ppm: 0.0,
            initialized: false,
            good_run: 0,
            bad_run: 0,
            holdover_start: None,
            holdover_limit,
            transitions: Vec::new(),
        })
    }

    pub fn current_state(&self) -> ClockLockState {
        self.state
    }

    pub fn transitions(&self) -> &[String] {
        &self.transitions
    }

    pub fn ingest_sample(&mut self, s: ClockDriftSample) -> DriftEvaluation {
        let abs_raw = s.measured_ppm.abs();
        self.smoothed_ppm = if !self.initialized {
            self.initialized = true;
            s.measured_ppm
        } else {
            self.profile.ewma_alpha * s.measured_ppm
                + (1.0 - self.profile.ewma_alpha) * self.smoothed_ppm
        };
        self.peak_abs_ppm = self.peak_abs_ppm.max(abs_raw);
        let jitter_exceeded = s.jitter_ns > self.profile.max_jitter_ns;
        let abs_s = self.smoothed_ppm.abs();
        let severity =
            if abs_s >= self.profile.unlock_ppm || abs_raw >= self.profile.unlock_ppm * 1.5 {
                DriftSeverity::LossOfLock
            } else if abs_s >= self.profile.critical_ppm || jitter_exceeded {
                DriftSeverity::Critical
            } else if abs_s >= self.profile.warning_ppm {
                DriftSeverity::Warning
            } else {
                DriftSeverity::Normal
            };
        let prev = self.state;
        match severity {
            DriftSeverity::Normal => {
                self.good_run += 1;
                self.bad_run = 0;
                self.holdover_start = None;
                self.state = match self.state {
                    ClockLockState::FreeRunning | ClockLockState::Unlocked => {
                        ClockLockState::Acquiring
                    }
                    ClockLockState::Acquiring if self.good_run >= 3 => ClockLockState::Locked,
                    ClockLockState::Holdover if self.good_run >= 2 => ClockLockState::Locked,
                    cur => cur,
                };
            }
            DriftSeverity::Warning => {
                self.good_run = 0;
                self.bad_run = 0;
                if self.state == ClockLockState::FreeRunning {
                    self.state = ClockLockState::Acquiring;
                }
            }
            DriftSeverity::Critical => {
                self.good_run = 0;
                self.bad_run += 1;
                if self.state == ClockLockState::Locked && self.bad_run >= 2 {
                    self.state = ClockLockState::Holdover;
                    self.holdover_start = Some(s.timestamp_us);
                } else if self.state == ClockLockState::Holdover
                    && self
                        .holdover_start
                        .is_some_and(|st| s.timestamp_us.saturating_sub(st) >= self.holdover_limit)
                {
                    self.state = ClockLockState::Unlocked;
                }
            }
            DriftSeverity::LossOfLock => {
                self.good_run = 0;
                self.bad_run += 1;
                self.state = ClockLockState::Unlocked;
                self.holdover_start = None;
            }
        }
        if prev != self.state {
            self.transitions.push(format!(
                "[{}us] {} -> {}",
                s.timestamp_us,
                prev.label_zh(),
                self.state.label_zh()
            ));
        }
        DriftEvaluation {
            severity,
            smoothed_ppm: self.smoothed_ppm,
            peak_abs_ppm: self.peak_abs_ppm,
            jitter_exceeded,
            recommend_enable_src: severity != DriftSeverity::Normal || !self.state.is_audio_safe(),
            summary_zh: format!("状态 {}，{}", self.state.label_zh(), severity.label_zh()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SrcPolicyRequest {
    pub source_domain: ClockDomainId,
    pub target_domain: ClockDomainId,
    pub source_rate: SampleRateHz,
    pub target_rate: SampleRateHz,
    pub shared_master_clock: bool,
    pub measured_ppm_drift: f64,
    pub ppm_bypass_limit: f64,
    pub hardware_src_available: bool,
    pub quality_tier: SrcQualityTier,
    pub latency_budget_us: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SrcPolicyDecision {
    pub mode: SrcDecisionMode,
    pub conversion_ratio: f64,
    pub estimated_latency_us: u32,
    pub bypass_safe: bool,
    pub within_latency_budget: bool,
    pub reason_zh: String,
    pub warning_zh: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SrcPolicyEvaluator;

impl SrcPolicyEvaluator {
    pub fn evaluate(&self, req: &SrcPolicyRequest) -> BridgeResult<SrcPolicyDecision> {
        if req.ppm_bypass_limit < 0.0 {
            return Err(BridgeSpecError::InvalidThreshold(
                "旁路 PPM 上限不能为负数".to_string(),
            ));
        }
        let ratio = f64::from(req.target_rate.as_u32()) / f64::from(req.source_rate.as_u32());
        let drift_safe = req.measured_ppm_drift.abs() <= req.ppm_bypass_limit;
        if req.shared_master_clock && req.source_rate == req.target_rate && drift_safe {
            return Ok(SrcPolicyDecision {
                mode: SrcDecisionMode::BypassBitExact,
                conversion_ratio: 1.0,
                estimated_latency_us: 0,
                bypass_safe: true,
                within_latency_budget: true,
                reason_zh: "同源一致，允许位精确旁路".to_string(),
                warning_zh: None,
            });
        }
        if !req.hardware_src_available {
            return Ok(SrcPolicyDecision {
                mode: SrcDecisionMode::BlockedIncompatible,
                conversion_ratio: ratio,
                estimated_latency_us: 0,
                bypass_safe: false,
                within_latency_budget: false,
                reason_zh: "异步且硬件不支持 SRC".to_string(),
                warning_zh: Some("须接入带硬件异步 SRC 的桥接卡".to_string()),
            });
        }
        let latency = req.quality_tier.nominal_latency_us();
        let within = latency <= req.latency_budget_us;
        let mode = if !req.shared_master_clock || !drift_safe {
            SrcDecisionMode::EnableAsyncDomain
        } else {
            SrcDecisionMode::EnableSyncRatio
        };
        Ok(SrcPolicyDecision {
            mode,
            conversion_ratio: ratio,
            estimated_latency_us: latency,
            bypass_safe: false,
            within_latency_budget: within,
            reason_zh: format!("判定策略: {}", mode.label_zh()),
            warning_zh: (!within).then(|| {
                format!(
                    "{} 延迟 {}us 超出预算 {}us",
                    req.quality_tier.label_zh(),
                    latency,
                    req.latency_budget_us
                )
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NicHealthMetrics {
    pub link_up: bool,
    pub ptp_timeout: bool,
    pub aes50_sync_ok: bool,
    pub packet_loss_ppb: u64,
    pub jitter_ps: u64,
    pub phase_delta_samples: u32,
}

impl NicHealthMetrics {
    pub fn healthy_default() -> Self {
        Self {
            link_up: true,
            ptp_timeout: false,
            aes50_sync_ok: true,
            packet_loss_ppb: 0,
            jitter_ps: 50_000,
            phase_delta_samples: 0,
        }
    }

    pub fn health_score(&self) -> u32 {
        if !self.link_up {
            return 0;
        }
        let mut s: i32 = 100;
        if self.ptp_timeout {
            s -= 60;
        }
        if !self.aes50_sync_ok {
            s -= 60;
        }
        s -= (self.packet_loss_ppb / 100_000).min(40) as i32;
        s -= (self.jitter_ps / 250_000).min(30) as i32;
        s.max(0) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailoverPolicy {
    pub max_packet_loss_ppb: u64,
    pub max_jitter_ps: u64,
    pub cooldown_ms: u64,
    pub auto_revert_enabled: bool,
    pub hitless_max_phase_delta_samples: u32,
    pub flap_window_ms: u64,
    pub max_switches_in_window: u32,
}

impl FailoverPolicy {
    pub fn default_policy() -> Self {
        Self {
            max_packet_loss_ppb: 1_000_000,
            max_jitter_ps: 2_000_000,
            cooldown_ms: 5_000,
            auto_revert_enabled: false,
            hitless_max_phase_delta_samples: 4,
            flap_window_ms: 60_000,
            max_switches_in_window: 3,
        }
    }

    pub fn validate(&self) -> BridgeResult<()> {
        if self.max_switches_in_window == 0 {
            return Err(BridgeSpecError::InvalidPolicy(
                "最大切换次数须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverDecision {
    pub active_role: RedundancyRole,
    pub switched: bool,
    pub hitless: bool,
    pub trigger: FailoverTrigger,
    pub primary_score: u32,
    pub secondary_score: u32,
    pub flap_protection_tripped: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct RedundancySwitchController {
    policy: FailoverPolicy,
    active_role: RedundancyRole,
    last_switch_ms: Option<u64>,
    history_ms: VecDeque<u64>,
}

impl RedundancySwitchController {
    pub fn new(policy: FailoverPolicy) -> BridgeResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            active_role: RedundancyRole::Primary,
            last_switch_ms: None,
            history_ms: VecDeque::new(),
        })
    }
    fn detect_trigger(&self, m: &NicHealthMetrics) -> FailoverTrigger {
        if !m.link_up {
            FailoverTrigger::LinkDown
        } else if !m.aes50_sync_ok {
            FailoverTrigger::Aes50SyncLost
        } else if m.ptp_timeout {
            FailoverTrigger::PtpTimeout
        } else if m.packet_loss_ppb > self.policy.max_packet_loss_ppb {
            FailoverTrigger::ExcessivePacketLoss
        } else if m.jitter_ps > self.policy.max_jitter_ps {
            FailoverTrigger::HighJitter
        } else {
            FailoverTrigger::None
        }
    }
    pub fn evaluate(
        &mut self,
        now_ms: u64,
        primary: &NicHealthMetrics,
        secondary: &NicHealthMetrics,
        manual: Option<RedundancyRole>,
    ) -> FailoverDecision {
        while self
            .history_ms
            .front()
            .is_some_and(|t| now_ms.saturating_sub(*t) > self.policy.flap_window_ms)
        {
            self.history_ms.pop_front();
        }
        let (ps, ss) = (primary.health_score(), secondary.health_score());
        let (act, stby, stby_role) = if self.active_role == RedundancyRole::Primary {
            (primary, secondary, RedundancyRole::Secondary)
        } else {
            (secondary, primary, RedundancyRole::Primary)
        };
        let trigger =
            if manual.is_some_and(|t| t != RedundancyRole::Standalone && t != self.active_role) {
                FailoverTrigger::ManualSwitch
            } else {
                self.detect_trigger(act)
            };
        let auto_rev = self.active_role == RedundancyRole::Secondary
            && self.policy.auto_revert_enabled
            && self.detect_trigger(primary) == FailoverTrigger::None;
        let stay = |hitless, flap, msg: &str| FailoverDecision {
            active_role: self.active_role,
            switched: false,
            hitless,
            trigger,
            primary_score: ps,
            secondary_score: ss,
            flap_protection_tripped: flap,
            summary_zh: msg.to_string(),
        };
        if trigger == FailoverTrigger::None && !auto_rev {
            return stay(true, false, "网口健康");
        }
        if trigger != FailoverTrigger::ManualSwitch {
            if self
                .last_switch_ms
                .is_some_and(|l| now_ms.saturating_sub(l) < self.policy.cooldown_ms)
            {
                return stay(false, false, "冷却中");
            }
            if (self.history_ms.len() as u32) >= self.policy.max_switches_in_window {
                return stay(false, true, "防振荡保护");
            }
        }
        let target = match manual {
            Some(t) if t != RedundancyRole::Standalone => t,
            _ => stby_role,
        };
        self.active_role = target;
        self.last_switch_ms = Some(now_ms);
        self.history_ms.push_back(now_ms);
        FailoverDecision {
            active_role: target,
            switched: true,
            hitless: stby.phase_delta_samples <= self.policy.hitless_max_phase_delta_samples,
            trigger,
            primary_score: ps,
            secondary_score: ss,
            flap_protection_tripped: false,
            summary_zh: format!("切换至 {} ({})", target.label_zh(), trigger.label_zh()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipClassification {
    None,
    IsolatedTransient,
    PeriodicDrift,
    BurstPacketLoss,
    DomainStepJump,
    FailoverGlitch,
    BufferUnderrun,
    BufferOverrun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlipRootCause {
    ClockDomainUnlocked,
    SrcIncorrectlyBypassed,
    RedundantSwitchover,
    NetworkPacketLoss,
    ExternalWordClockJitter,
    SampleRateMismatch,
    BufferSizingTooSmall,
}

impl SlipRootCause {
    pub fn remedy_zh(self) -> &'static str {
        match self {
            Self::ClockDomainUnlocked => "检查 BMCA 主时钟与同步状态",
            Self::SrcIncorrectlyBypassed => "强制启用对应桥接端口的硬件 SRC",
            Self::RedundantSwitchover => "校准主备网口延迟并降低切换频率",
            Self::NetworkPacketLoss => "检查交换机 QoS 与物理网线",
            Self::ExternalWordClockJitter => "检查 BNC 75 欧姆终端匹配",
            Self::SampleRateMismatch => "统一音频域采样率或部署倍率转换",
            Self::BufferSizingTooSmall => "适度增大接收端抖动缓冲",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleSlipEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub node_id: BridgeNodeId,
    pub domain_id: ClockDomainId,
    pub expected_samples: u64,
    pub actual_samples: u64,
    pub delta_samples: i64,
    pub cumulative_slip_samples: i64,
    pub buffer_fill_percent: u8,
    pub classification: SlipClassification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleSlipWindowStats {
    pub total_events: usize,
    pub max_abs_delta_samples: u64,
    pub cumulative_slip_samples: i64,
    pub by_class: BTreeMap<SlipClassification, usize>,
    pub suspected_causes: Vec<SlipRootCause>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct SampleSlipDiagnostics {
    next_seq: u64,
    cumulative_slip: i64,
    max_events: usize,
    events: VecDeque<SampleSlipEvent>,
}

impl SampleSlipDiagnostics {
    pub fn new(max_events: usize) -> Self {
        Self {
            next_seq: 1,
            cumulative_slip: 0,
            max_events: max_events.max(16),
            events: VecDeque::new(),
        }
    }
    pub fn record(
        &mut self,
        ts: u64,
        node: BridgeNodeId,
        dom: ClockDomainId,
        exp: u64,
        act: u64,
        fill: u8,
        fo: bool,
        loss: bool,
    ) -> BridgeResult<SampleSlipEvent> {
        if fill > 100 {
            return Err(BridgeSpecError::InvalidBufferFill(fill));
        }
        let d = act as i64 - exp as i64;
        self.cumulative_slip += d;
        let c = if d == 0 {
            SlipClassification::None
        } else if fo {
            SlipClassification::FailoverGlitch
        } else if fill <= 5 {
            SlipClassification::BufferUnderrun
        } else if fill >= 95 {
            SlipClassification::BufferOverrun
        } else if loss {
            SlipClassification::BurstPacketLoss
        } else if d.unsigned_abs() >= 64 {
            SlipClassification::DomainStepJump
        } else if self
            .events
            .back()
            .is_some_and(|e| e.delta_samples != 0 && e.delta_samples.signum() == d.signum())
        {
            SlipClassification::PeriodicDrift
        } else {
            SlipClassification::IsolatedTransient
        };
        let ev = SampleSlipEvent {
            sequence: self.next_seq,
            timestamp_ms: ts,
            node_id: node,
            domain_id: dom,
            expected_samples: exp,
            actual_samples: act,
            delta_samples: d,
            cumulative_slip_samples: self.cumulative_slip,
            buffer_fill_percent: fill,
            classification: c,
        };
        self.next_seq += 1;
        if self.events.len() >= self.max_events {
            self.events.pop_front();
        }
        self.events.push_back(ev.clone());
        Ok(ev)
    }
    pub fn analyze_window(&self) -> SampleSlipWindowStats {
        let mut by_class = BTreeMap::new();
        let (mut max_abs, mut nz) = (0u64, 0usize);
        for e in &self.events {
            nz += usize::from(e.delta_samples != 0);
            max_abs = max_abs.max(e.delta_samples.unsigned_abs());
            *by_class.entry(e.classification).or_insert(0) += 1;
        }
        let mut suspected_causes = Vec::new();
        for (cls, list) in [
            (
                SlipClassification::PeriodicDrift,
                &[
                    SlipRootCause::SrcIncorrectlyBypassed,
                    SlipRootCause::ClockDomainUnlocked,
                ][..],
            ),
            (
                SlipClassification::BurstPacketLoss,
                &[SlipRootCause::NetworkPacketLoss][..],
            ),
            (
                SlipClassification::FailoverGlitch,
                &[SlipRootCause::RedundantSwitchover][..],
            ),
            (
                SlipClassification::BufferUnderrun,
                &[SlipRootCause::BufferSizingTooSmall][..],
            ),
            (
                SlipClassification::BufferOverrun,
                &[SlipRootCause::BufferSizingTooSmall][..],
            ),
            (
                SlipClassification::DomainStepJump,
                &[
                    SlipRootCause::ExternalWordClockJitter,
                    SlipRootCause::SampleRateMismatch,
                ][..],
            ),
        ] {
            if by_class.contains_key(&cls) {
                suspected_causes.extend_from_slice(list);
            }
        }
        let summary_zh = if nz == 0 {
            "无采样滑移".to_string()
        } else {
            format!(
                "{} 次滑移，最大 {} 样本，累积 {} 样本",
                nz, max_abs, self.cumulative_slip
            )
        };
        SampleSlipWindowStats {
            total_events: self.events.len(),
            max_abs_delta_samples: max_abs,
            cumulative_slip_samples: self.cumulative_slip,
            by_class,
            suspected_causes,
            summary_zh,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditFindingSeverity,
    pub rule_code: String,
    pub message_zh: String,
    pub remediation_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSystemAuditReport {
    pub passed: bool,
    pub bmca_decision: Option<BmcaDecision>,
    pub src_decisions: Vec<(String, SrcPolicyDecision)>,
    pub slip_stats: SampleSlipWindowStats,
    pub findings: Vec<AuditFinding>,
}

impl BridgeSystemAuditReport {
    pub fn critical_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == AuditFindingSeverity::Critical)
            .count()
    }

    pub fn render_text_report(&self) -> String {
        let mut lines = vec![format!(
            "=== Dante / AES50 跨时钟域桥接规范审计报告 [{}] ===",
            if self.passed { "通过" } else { "未通过" }
        )];
        if let Some(bmca) = &self.bmca_decision {
            lines.push(format!("BMCA 主时钟仲裁: {}", bmca.summary_zh));
        }
        for (label, d) in &self.src_decisions {
            lines.push(format!(
                "SRC 策略 [{}]: {} ({:.6}, {}us)",
                label,
                d.mode.label_zh(),
                d.conversion_ratio,
                d.estimated_latency_us
            ));
        }
        lines.push(format!("采样滑移诊断: {}", self.slip_stats.summary_zh));
        for f in &self.findings {
            lines.push(format!(
                "[{}] {} -> {}",
                f.rule_code, f.message_zh, f.remediation_zh
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone)]
pub struct BridgeSpecOrchestrator {
    pub arbitrator: BmcaArbitrator,
    pub src_evaluator: SrcPolicyEvaluator,
    pub ppm_bypass_limit: f64,
    pub default_src_latency_budget_us: u32,
}

impl Default for BridgeSpecOrchestrator {
    fn default() -> Self {
        Self {
            arbitrator: BmcaArbitrator::default(),
            src_evaluator: SrcPolicyEvaluator,
            ppm_bypass_limit: 2.0,
            default_src_latency_budget_us: 1_000,
        }
    }
}

impl BridgeSpecOrchestrator {
    pub fn run_full_audit(
        &self,
        topo: &ClockDomainBridgeTopology,
        slip: &SampleSlipDiagnostics,
        ppm_map: &BTreeMap<BridgeNodeId, f64>,
    ) -> BridgeResult<BridgeSystemAuditReport> {
        let mut findings = Vec::new();
        let push = |out: &mut Vec<AuditFinding>, severity, code: &str, msg: String, rem: &str| {
            out.push(AuditFinding {
                severity,
                rule_code: code.to_string(),
                message_zh: msg,
                remediation_zh: rem.to_string(),
            });
        };
        if let Some(c) = topo.detect_sync_cycle() {
            push(
                &mut findings,
                AuditFindingSeverity::Critical,
                "TOPO-CYCLE-001",
                format!("同步环路: {}", c.join("->")),
                "断开环回",
            );
        }
        let cands: Vec<_> = topo.nodes.values().map(|n| n.bmca.clone()).collect();
        let bmca_decision = if cands.is_empty() {
            None
        } else {
            let dec = self.arbitrator.elect(&cands, None)?;
            if dec.split_brain_detected {
                push(
                    &mut findings,
                    AuditFindingSeverity::Critical,
                    "BMCA-SPLIT-001",
                    "多主冲突".to_string(),
                    "每域仅留一主",
                );
            }
            if dec.ptp_version_mixed {
                push(
                    &mut findings,
                    AuditFindingSeverity::Warning,
                    "PTP-MIX-001",
                    "PTPv1/v2 混用".to_string(),
                    "确认版本隔离",
                );
            }
            Some(dec)
        };
        let mut src_decisions = Vec::new();
        for l in topo.cross_domain_links() {
            if let (Some(sn), Some(dn)) = (topo.nodes.get(&l.src_node), topo.nodes.get(&l.dst_node))
            {
                let ppm = match ppm_map.get(&dn.node_id) {
                    Some(v) => *v,
                    None => match ppm_map.get(&sn.node_id) {
                        Some(v) => *v,
                        None => 0.0,
                    },
                };
                let dec = self.src_evaluator.evaluate(&SrcPolicyRequest {
                    source_domain: sn.domain_id.clone(),
                    target_domain: dn.domain_id.clone(),
                    source_rate: sn.sample_rate,
                    target_rate: dn.sample_rate,
                    shared_master_clock: sn.bmca.clock_identity == dn.bmca.clock_identity
                        && sn.bmca.lock_state == ClockLockState::Locked
                        && dn.bmca.lock_state == ClockLockState::Locked,
                    measured_ppm_drift: ppm,
                    ppm_bypass_limit: self.ppm_bypass_limit,
                    hardware_src_available: sn.hardware_src_available || dn.hardware_src_available,
                    quality_tier: if dn.hardware_src_available {
                        dn.src_quality_tier
                    } else {
                        sn.src_quality_tier
                    },
                    latency_budget_us: self.default_src_latency_budget_us,
                })?;
                if dec.mode == SrcDecisionMode::BlockedIncompatible {
                    push(
                        &mut findings,
                        AuditFindingSeverity::Critical,
                        "SRC-BLOCK-001",
                        dec.reason_zh.clone(),
                        "启用硬件 SRC",
                    );
                }
                src_decisions.push((l.link_id.to_string(), dec));
            }
        }
        let slip_stats = slip.analyze_window();
        if slip_stats.max_abs_delta_samples > 0 {
            let sev = if slip_stats.max_abs_delta_samples >= 32 {
                AuditFindingSeverity::Critical
            } else {
                AuditFindingSeverity::Warning
            };
            let rem = match slip_stats.suspected_causes.first() {
                Some(c) => c.remedy_zh(),
                None => "复核时钟",
            };
            push(
                &mut findings,
                sev,
                "SLIP-DIAG-001",
                slip_stats.summary_zh.clone(),
                rem,
            );
        }
        let passed = !findings
            .iter()
            .any(|f| f.severity == AuditFindingSeverity::Critical);
        Ok(BridgeSystemAuditReport {
            passed,
            bmca_decision,
            src_decisions,
            slip_stats,
            findings,
        })
    }
}

#[cfg(test)]
mod tests;
