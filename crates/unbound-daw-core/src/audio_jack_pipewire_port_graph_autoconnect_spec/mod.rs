use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraphBackend {
    Jack,
    PipeWire,
    PipeWireJackBridge,
}

impl GraphBackend {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Jack => "JACK 原生图引擎",
            Self::PipeWire => "PipeWire 原生图引擎",
            Self::PipeWireJackBridge => "PipeWire-JACK 兼容桥接层",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Input => "输入端口",
            Self::Output => "输出端口",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortMediaKind {
    Audio,
    Midi,
}

impl PortMediaKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Midi => "MIDI",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortPhysicality {
    Physical,
    Virtual,
    Monitor,
}

impl PortPhysicality {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Physical => "物理硬件端口",
            Self::Virtual => "虚拟软件端口",
            Self::Monitor => "回环监听端口",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioChannelRole {
    Mono,
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    RearLeft,
    RearRight,
    SideLeft,
    SideRight,
    Aux(u16),
    Unspecified,
}

impl AudioChannelRole {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::FrontLeft => "前左声道",
            Self::FrontRight => "前右声道",
            Self::Center => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::RearLeft => "后左声道",
            Self::RearRight => "后右声道",
            Self::SideLeft => "侧左声道",
            Self::SideRight => "侧右声道",
            Self::Aux(_) => "辅助声道",
            Self::Unspecified => "未指定声道",
        }
    }

    pub fn is_compatible_with(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        matches!(
            (self, other),
            (Self::Unspecified, _) | (_, Self::Unspecified) | (Self::Mono, _) | (_, Self::Mono)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiProtocol {
    Midi1Legacy,
    Midi1Ump,
    Midi2Ump,
}

impl MidiProtocol {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Midi1Legacy => "传统 MIDI 1.0 字节流",
            Self::Midi1Ump => "UMP 封装 MIDI 1.0",
            Self::Midi2Ump => "UMP 原生 MIDI 2.0",
        }
    }

    pub fn can_bridge_to(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        matches!(
            (self, other),
            (Self::Midi1Legacy, Self::Midi1Ump)
                | (Self::Midi1Ump, Self::Midi1Legacy)
                | (Self::Midi1Ump, Self::Midi2Ump)
                | (Self::Midi2Ump, Self::Midi1Ump)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortFormat {
    Audio {
        sample_rate_hz: u32,
        channel_role: AudioChannelRole,
        bit_depth: u8,
        floating_point: bool,
    },
    Midi {
        protocol: MidiProtocol,
        clock_sync_capable: bool,
    },
}

impl PortFormat {
    pub fn media_kind(self) -> PortMediaKind {
        match self {
            Self::Audio { .. } => PortMediaKind::Audio,
            Self::Midi { .. } => PortMediaKind::Midi,
        }
    }

    pub fn audio_channel_role(self) -> Option<AudioChannelRole> {
        match self {
            Self::Audio { channel_role, .. } => Some(channel_role),
            Self::Midi { .. } => None,
        }
    }

    pub fn midi_protocol(self) -> Option<MidiProtocol> {
        match self {
            Self::Audio { .. } => None,
            Self::Midi { protocol, .. } => Some(protocol),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceIdentity {
    pub hardware_id: String,
    pub device_serial: Option<String>,
    pub alsa_card_name: Option<String>,
    pub bus_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortEndpointId {
    pub client_name: String,
    pub port_name: String,
}

impl PortEndpointId {
    pub fn new(client_name: impl Into<String>, port_name: impl Into<String>) -> Self {
        Self {
            client_name: client_name.into(),
            port_name: port_name.into(),
        }
    }

    pub fn parse(full_name: &str) -> Result<Self, PortGraphError> {
        let split_pos = match full_name.find(':') {
            Some(pos) => pos,
            None => {
                return Err(PortGraphError::InvalidEndpointFormat {
                    raw: full_name.to_string(),
                });
            }
        };
        let client_part = &full_name[..split_pos];
        let port_part = &full_name[split_pos + 1..];
        if client_part.trim().is_empty() || port_part.trim().is_empty() {
            return Err(PortGraphError::InvalidEndpointFormat {
                raw: full_name.to_string(),
            });
        }
        Ok(Self {
            client_name: client_part.to_string(),
            port_name: port_part.to_string(),
        })
    }

    pub fn full_name(&self) -> String {
        format!("{}:{}", self.client_name, self.port_name)
    }

    pub fn validate(&self) -> Result<(), PortGraphError> {
        if self.client_name.trim().is_empty()
            || self.port_name.trim().is_empty()
            || self.client_name.contains(':')
        {
            return Err(PortGraphError::InvalidEndpointFormat {
                raw: self.full_name(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortDescriptor {
    pub id: PortEndpointId,
    pub pipewire_node_id: Option<u32>,
    pub pipewire_port_id: Option<u32>,
    pub backend: GraphBackend,
    pub direction: PortDirection,
    pub media_kind: PortMediaKind,
    pub physicality: PortPhysicality,
    pub format: PortFormat,
    pub aliases: BTreeSet<String>,
    pub device_identity: Option<DeviceIdentity>,
    pub is_terminal: bool,
    pub latency_frames_min: u32,
    pub latency_frames_max: u32,
    pub online: bool,
}

impl PortDescriptor {
    pub fn validate(&self) -> Result<(), PortGraphError> {
        self.id.validate()?;
        if self.media_kind != self.format.media_kind() {
            return Err(PortGraphError::PortMetadataInconsistent {
                endpoint: self.id.full_name(),
                reason_zh: format!(
                    "端口媒体类型声明为{}，但格式负载为{}",
                    self.media_kind.display_name_zh(),
                    self.format.media_kind().display_name_zh()
                ),
            });
        }
        if let PortFormat::Audio {
            sample_rate_hz,
            bit_depth,
            ..
        } = self.format
        {
            if sample_rate_hz == 0 || sample_rate_hz > 768_000 {
                return Err(PortGraphError::PortMetadataInconsistent {
                    endpoint: self.id.full_name(),
                    reason_zh: format!(
                        "音频采样率 {} Hz 超出允许范围（1..=768000）",
                        sample_rate_hz
                    ),
                });
            }
            if bit_depth != 16 && bit_depth != 24 && bit_depth != 32 && bit_depth != 64 {
                return Err(PortGraphError::PortMetadataInconsistent {
                    endpoint: self.id.full_name(),
                    reason_zh: format!("音频位深 {} 位不受支持，仅允许 16/24/32/64 位", bit_depth),
                });
            }
        }
        if self.latency_frames_min > self.latency_frames_max {
            return Err(PortGraphError::PortMetadataInconsistent {
                endpoint: self.id.full_name(),
                reason_zh: format!(
                    "端口最小延迟帧数 {} 大于最大延迟帧数 {}",
                    self.latency_frames_min, self.latency_frames_max
                ),
            });
        }
        Ok(())
    }

    pub fn semantic_fingerprint(&self) -> PortSemanticFingerprint {
        PortSemanticFingerprint {
            client_name: self.id.client_name.clone(),
            port_name: self.id.port_name.clone(),
            direction: self.direction,
            media_kind: self.media_kind,
            physicality: self.physicality,
            channel_role: self.format.audio_channel_role(),
            midi_protocol: self.format.midi_protocol(),
            aliases: self.aliases.clone(),
            device_identity: self.device_identity.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortLink {
    pub source: PortEndpointId,
    pub destination: PortEndpointId,
}

impl PortLink {
    pub fn new(source: PortEndpointId, destination: PortEndpointId) -> Self {
        Self {
            source,
            destination,
        }
    }

    pub fn display_pair(&self) -> String {
        format!(
            "{} -> {}",
            self.source.full_name(),
            self.destination.full_name()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildcardPattern {
    raw: String,
}

impl WildcardPattern {
    pub fn new(pattern: impl Into<String>) -> Result<Self, PortGraphError> {
        let raw = pattern.into();
        if raw.is_empty() {
            return Err(PortGraphError::EmptyWildcardPattern);
        }
        Ok(Self { raw })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn matches(&self, text: &str) -> bool {
        let pat: Vec<char> = self.raw.chars().collect();
        let txt: Vec<char> = text.chars().collect();
        let mut p_idx = 0usize;
        let mut t_idx = 0usize;
        let mut star_idx: Option<usize> = None;
        let mut match_idx = 0usize;

        while t_idx < txt.len() {
            if p_idx < pat.len() && (pat[p_idx] == '?' || pat[p_idx] == txt[t_idx]) {
                p_idx += 1;
                t_idx += 1;
            } else if p_idx < pat.len() && pat[p_idx] == '*' {
                star_idx = Some(p_idx);
                match_idx = t_idx;
                p_idx += 1;
            } else if let Some(s_idx) = star_idx {
                p_idx = s_idx + 1;
                match_idx += 1;
                t_idx = match_idx;
            } else {
                return false;
            }
        }

        while p_idx < pat.len() && pat[p_idx] == '*' {
            p_idx += 1;
        }
        p_idx == pat.len()
    }

    pub fn specificity_score(&self) -> u32 {
        let mut score = 0u32;
        for ch in self.raw.chars() {
            match ch {
                '*' => score = score.saturating_add(1),
                '?' => score = score.saturating_add(4),
                _ => score = score.saturating_add(10),
            }
        }
        score
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortSelector {
    pub client_pattern: WildcardPattern,
    pub port_pattern: WildcardPattern,
    pub media_kind: Option<PortMediaKind>,
    pub physicality: Option<PortPhysicality>,
    pub required_role: Option<AudioChannelRole>,
    pub required_midi_protocol: Option<MidiProtocol>,
    pub alias_pattern: Option<WildcardPattern>,
}

impl PortSelector {
    pub fn matches(&self, port: &PortDescriptor) -> bool {
        if !self.client_pattern.matches(&port.id.client_name) {
            return false;
        }
        if !self.port_pattern.matches(&port.id.port_name) {
            return false;
        }
        if let Some(kind) = self.media_kind
            && port.media_kind != kind
        {
            return false;
        }
        if let Some(phys) = self.physicality
            && port.physicality != phys
        {
            return false;
        }
        if let Some(role) = self.required_role {
            match port.format.audio_channel_role() {
                Some(port_role) if port_role == role => {}
                _ => return false,
            }
        }
        if let Some(proto) = self.required_midi_protocol {
            match port.format.midi_protocol() {
                Some(port_proto) if port_proto == proto => {}
                _ => return false,
            }
        }
        if let Some(alias_pat) = &self.alias_pattern {
            let mut any_alias = false;
            for alias in &port.aliases {
                if alias_pat.matches(alias) {
                    any_alias = true;
                    break;
                }
            }
            if !any_alias {
                return false;
            }
        }
        true
    }

    pub fn match_specificity(&self, port: &PortDescriptor) -> u32 {
        let mut score = self
            .client_pattern
            .specificity_score()
            .saturating_add(self.port_pattern.specificity_score());
        if self.media_kind.is_some() {
            score = score.saturating_add(20);
        }
        if self.physicality.is_some() {
            score = score.saturating_add(25);
        }
        if let Some(role) = self.required_role
            && port.format.audio_channel_role() == Some(role)
        {
            score = score.saturating_add(60);
        }
        if let Some(proto) = self.required_midi_protocol
            && port.format.midi_protocol() == Some(proto)
        {
            score = score.saturating_add(50);
        }
        if let Some(alias_pat) = &self.alias_pattern {
            score = score.saturating_add(alias_pat.specificity_score());
        }
        score
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoconnectRule {
    pub rule_id: String,
    pub priority: u32,
    pub enabled: bool,
    pub source_selector: PortSelector,
    pub destination_selector: PortSelector,
    pub require_same_channel_role: bool,
    pub allow_sample_rate_resampling: bool,
    pub allow_midi_protocol_bridge: bool,
    pub allow_loopback_within_client: bool,
    pub exclusive_destination: bool,
    pub max_fanout_per_source: Option<u32>,
    pub max_fanin_per_destination: Option<u32>,
}

impl AutoconnectRule {
    pub fn validate(&self) -> Result<(), PortGraphError> {
        if self.rule_id.trim().is_empty() {
            return Err(PortGraphError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason_zh: "自动连接规则标识不能为空".to_string(),
            });
        }
        if self.max_fanout_per_source == Some(0) {
            return Err(PortGraphError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason_zh: "源端口最大扇出数量不能为 0".to_string(),
            });
        }
        if self.max_fanin_per_destination == Some(0) {
            return Err(PortGraphError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason_zh: "目标端口最大扇入数量不能为 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardViolationKind {
    SourcePortMissing,
    DestinationPortMissing,
    PortOffline {
        endpoint: PortEndpointId,
    },
    DirectionMismatch {
        source_direction: PortDirection,
        destination_direction: PortDirection,
    },
    MediaKindMismatch {
        source_kind: PortMediaKind,
        destination_kind: PortMediaKind,
    },
    SampleRateMismatch {
        source_hz: u32,
        destination_hz: u32,
    },
    MidiProtocolMismatch {
        source: MidiProtocol,
        destination: MidiProtocol,
    },
    ChannelRoleConflict {
        source: AudioChannelRole,
        destination: AudioChannelRole,
    },
    SameClientLoopbackBlocked {
        client_name: String,
    },
    GraphCycleDetected {
        cycle_clients: Vec<String>,
    },
    DestinationExclusiveOccupied {
        existing_source: PortEndpointId,
    },
    FanOutLimitExceeded {
        limit: u32,
    },
    FanInLimitExceeded {
        limit: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphSafetyDiagnostic {
    pub link: PortLink,
    pub rule_id: Option<String>,
    pub violation: GuardViolationKind,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortGraphError {
    InvalidEndpointFormat {
        raw: String,
    },
    EmptyWildcardPattern,
    PortMetadataInconsistent {
        endpoint: String,
        reason_zh: String,
    },
    PortNotFound {
        endpoint: String,
    },
    InvalidRule {
        rule_id: String,
        reason_zh: String,
    },
    LinkRejected {
        diagnostic: Box<GraphSafetyDiagnostic>,
    },
    DiffPlanRevisionMismatch {
        plan_revision: u64,
        engine_revision: u64,
    },
}

impl fmt::Display for PortGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpointFormat { raw } => {
                write!(f, "端口标识格式无效（必须为 客户端:端口）：{}", raw)
            }
            Self::EmptyWildcardPattern => {
                write!(f, "通配符匹配模式不能为空字符串")
            }
            Self::PortMetadataInconsistent {
                endpoint,
                reason_zh,
            } => {
                write!(f, "端口 {} 元数据不一致：{}", endpoint, reason_zh)
            }
            Self::PortNotFound { endpoint } => {
                write!(f, "拓扑图中未找到指定端口：{}", endpoint)
            }
            Self::InvalidRule { rule_id, reason_zh } => {
                write!(f, "自动连接规则 {} 校验失败：{}", rule_id, reason_zh)
            }
            Self::LinkRejected { diagnostic } => {
                write!(
                    f,
                    "连接 {} 被防呆守卫拒绝：{}",
                    diagnostic.link.display_pair(),
                    diagnostic.message_zh
                )
            }
            Self::DiffPlanRevisionMismatch {
                plan_revision,
                engine_revision,
            } => {
                write!(
                    f,
                    "连接差异计划版本 {} 与当前图引擎版本 {} 不一致，已拒绝应用",
                    plan_revision, engine_revision
                )
            }
        }
    }
}

impl Error for PortGraphError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrphanedSide {
    SourceMissing,
    DestinationMissing,
    BothMissing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortSemanticFingerprint {
    pub client_name: String,
    pub port_name: String,
    pub direction: PortDirection,
    pub media_kind: PortMediaKind,
    pub physicality: PortPhysicality,
    pub channel_role: Option<AudioChannelRole>,
    pub midi_protocol: Option<MidiProtocol>,
    pub aliases: BTreeSet<String>,
    pub device_identity: Option<DeviceIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrphanedLinkRecord {
    pub original_link: PortLink,
    pub missing_side: OrphanedSide,
    pub source_fingerprint: PortSemanticFingerprint,
    pub destination_fingerprint: PortSemanticFingerprint,
    pub recorded_at_ms: u64,
    pub ttl_ms: u64,
    pub origin_rule_id: Option<String>,
}

impl OrphanedLinkRecord {
    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.recorded_at_ms) > self.ttl_ms
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryMatchTier {
    ExactEndpointId,
    DeviceSerialAndRole,
    HardwareIdAndRole,
    AliasAndRole,
    ClientPrefixAndRole,
}

impl RecoveryMatchTier {
    pub fn base_score(self) -> u32 {
        match self {
            Self::ExactEndpointId => 1000,
            Self::DeviceSerialAndRole => 850,
            Self::HardwareIdAndRole => 750,
            Self::AliasAndRole => 650,
            Self::ClientPrefixAndRole => 500,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::ExactEndpointId => "端点精确名称匹配",
            Self::DeviceSerialAndRole => "硬件序列号与声道语义匹配",
            Self::HardwareIdAndRole => "硬件设备标识与声道语义匹配",
            Self::AliasAndRole => "端口别名与声道语义匹配",
            Self::ClientPrefixAndRole => "客户端前缀与声道语义匹配",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotplugRecoveryPolicy {
    pub max_orphan_ttl_ms: u64,
    pub allow_serial_match: bool,
    pub allow_hardware_id_match: bool,
    pub allow_alias_match: bool,
    pub allow_client_prefix_role_match: bool,
    pub min_recovery_score: u32,
}

impl HotplugRecoveryPolicy {
    pub fn studio_default() -> Self {
        Self {
            max_orphan_ttl_ms: 300_000,
            allow_serial_match: true,
            allow_hardware_id_match: true,
            allow_alias_match: true,
            allow_client_prefix_role_match: true,
            min_recovery_score: 500,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveredLinkEntry {
    pub original_link: PortLink,
    pub restored_link: PortLink,
    pub tier: RecoveryMatchTier,
    pub score: u32,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotplugRecoveryOutcome {
    pub recovered_links: Vec<RecoveredLinkEntry>,
    pub expired_orphans: Vec<OrphanedLinkRecord>,
    pub still_pending_orphans: Vec<OrphanedLinkRecord>,
    pub rejected_diagnostics: Vec<GraphSafetyDiagnostic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffReason {
    AutoconnectRule { rule_id: String, priority: u32 },
    HotplugSemanticRecovery { tier: RecoveryMatchTier, score: u32 },
    StaleOrOfflineEndpoint,
    SafetyViolationRemediation,
    PolicyPruneUnmanaged,
    ManualPinPreserved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkDiffAction {
    Connect {
        link: PortLink,
        reason: DiffReason,
        reason_zh: String,
    },
    Disconnect {
        link: PortLink,
        reason: DiffReason,
        reason_zh: String,
    },
    Keep {
        link: PortLink,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionDiffPlan {
    pub revision: u64,
    pub backend: GraphBackend,
    pub disconnects: Vec<LinkDiffAction>,
    pub connects: Vec<LinkDiffAction>,
    pub kept: Vec<PortLink>,
    pub diagnostics: Vec<GraphSafetyDiagnostic>,
}

impl ConnectionDiffPlan {
    pub fn is_empty_mutation(&self) -> bool {
        self.disconnects.is_empty() && self.connects.is_empty()
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "{} 差异计划（版本 {}）：断开 {} 条，新建 {} 条，保持 {} 条，拦截诊断 {} 条",
            self.backend.display_name_zh(),
            self.revision,
            self.disconnects.len(),
            self.connects.len(),
            self.kept.len(),
            self.diagnostics.len()
        )
    }
}

#[derive(Clone, Debug)]
struct RankedRuleCandidate {
    priority: u32,
    specificity: u32,
    exact_role_match: bool,
    rule_id: String,
    link: PortLink,
    allow_sample_rate_resampling: bool,
    allow_midi_protocol_bridge: bool,
    allow_loopback_within_client: bool,
    exclusive_destination: bool,
    max_fanout_per_source: Option<u32>,
    max_fanin_per_destination: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct PortGraphAutoconnectEngine {
    backend: GraphBackend,
    ports: BTreeMap<PortEndpointId, PortDescriptor>,
    active_links: BTreeSet<PortLink>,
    manual_pinned_links: BTreeSet<PortLink>,
    rules: BTreeMap<String, AutoconnectRule>,
    orphans: BTreeMap<PortLink, OrphanedLinkRecord>,
    recovery_policy: HotplugRecoveryPolicy,
    revision: u64,
}

impl PortGraphAutoconnectEngine {
    pub fn new(backend: GraphBackend, recovery_policy: HotplugRecoveryPolicy) -> Self {
        Self {
            backend,
            ports: BTreeMap::new(),
            active_links: BTreeSet::new(),
            manual_pinned_links: BTreeSet::new(),
            rules: BTreeMap::new(),
            orphans: BTreeMap::new(),
            recovery_policy,
            revision: 0,
        }
    }

    pub fn backend(&self) -> GraphBackend {
        self.backend
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn ports(&self) -> &BTreeMap<PortEndpointId, PortDescriptor> {
        &self.ports
    }

    pub fn active_links(&self) -> &BTreeSet<PortLink> {
        &self.active_links
    }

    pub fn orphaned_links(&self) -> &BTreeMap<PortLink, OrphanedLinkRecord> {
        &self.orphans
    }

    pub fn register_port(&mut self, port: PortDescriptor) -> Result<(), PortGraphError> {
        port.validate()?;
        self.ports.insert(port.id.clone(), port);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_port(
        &mut self,
        port_id: &PortEndpointId,
        now_ms: u64,
    ) -> Vec<OrphanedLinkRecord> {
        let removed_port = match self.ports.remove(port_id) {
            Some(port) => port,
            None => return Vec::new(),
        };
        let created = self.record_orphans_for_port(&removed_port, now_ms);
        self.revision = self.revision.saturating_add(1);
        created
    }

    pub fn set_port_online(
        &mut self,
        port_id: &PortEndpointId,
        online: bool,
        now_ms: u64,
    ) -> Result<Vec<OrphanedLinkRecord>, PortGraphError> {
        let snapshot = match self.ports.get_mut(port_id) {
            Some(port) => {
                port.online = online;
                port.clone()
            }
            None => {
                return Err(PortGraphError::PortNotFound {
                    endpoint: port_id.full_name(),
                });
            }
        };
        let created = if !online {
            self.record_orphans_for_port(&snapshot, now_ms)
        } else {
            Vec::new()
        };
        self.revision = self.revision.saturating_add(1);
        Ok(created)
    }

    pub fn upsert_rule(&mut self, rule: AutoconnectRule) -> Result<(), PortGraphError> {
        rule.validate()?;
        self.rules.insert(rule.rule_id.clone(), rule);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_rule(&mut self, rule_id: &str) -> bool {
        let removed = self.rules.remove(rule_id).is_some();
        if removed {
            self.revision = self.revision.saturating_add(1);
        }
        removed
    }

    pub fn pin_manual_link(&mut self, link: PortLink) -> Result<(), PortGraphError> {
        if let Err(diag) = self.validate_link(&link, false, false, false, &self.active_links, None)
        {
            return Err(PortGraphError::LinkRejected {
                diagnostic: Box::new(diag),
            });
        }
        self.manual_pinned_links.insert(link.clone());
        self.active_links.insert(link);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn unpin_manual_link(&mut self, link: &PortLink) -> bool {
        let removed = self.manual_pinned_links.remove(link);
        if removed {
            self.revision = self.revision.saturating_add(1);
        }
        removed
    }

    pub fn add_active_link(&mut self, link: PortLink) -> Result<(), PortGraphError> {
        if let Err(diag) = self.validate_link(&link, false, false, false, &self.active_links, None)
        {
            return Err(PortGraphError::LinkRejected {
                diagnostic: Box::new(diag),
            });
        }
        self.active_links.insert(link);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn validate_link(
        &self,
        link: &PortLink,
        allow_resampling: bool,
        allow_midi_bridge: bool,
        allow_same_client: bool,
        existing_links: &BTreeSet<PortLink>,
        rule_id: Option<&str>,
    ) -> Result<(), GraphSafetyDiagnostic> {
        let src = match self.ports.get(&link.source) {
            Some(p) => p,
            None => {
                return Err(GraphSafetyDiagnostic {
                    link: link.clone(),
                    rule_id: rule_id.map(str::to_string),
                    violation: GuardViolationKind::SourcePortMissing,
                    message_zh: format!("源端口 {} 不存在于当前拓扑图中", link.source.full_name()),
                });
            }
        };
        let dst = match self.ports.get(&link.destination) {
            Some(p) => p,
            None => {
                return Err(GraphSafetyDiagnostic {
                    link: link.clone(),
                    rule_id: rule_id.map(str::to_string),
                    violation: GuardViolationKind::DestinationPortMissing,
                    message_zh: format!(
                        "目标端口 {} 不存在于当前拓扑图中",
                        link.destination.full_name()
                    ),
                });
            }
        };
        if !src.online {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::PortOffline {
                    endpoint: src.id.clone(),
                },
                message_zh: format!("源端口 {} 当前处于离线状态", src.id.full_name()),
            });
        }
        if !dst.online {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::PortOffline {
                    endpoint: dst.id.clone(),
                },
                message_zh: format!("目标端口 {} 当前处于离线状态", dst.id.full_name()),
            });
        }
        if src.direction != PortDirection::Output || dst.direction != PortDirection::Input {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::DirectionMismatch {
                    source_direction: src.direction,
                    destination_direction: dst.direction,
                },
                message_zh: format!(
                    "端口方向不匹配：源端口为{}，目标端口为{}（仅允许输出端口连接至输入端口）",
                    src.direction.display_name_zh(),
                    dst.direction.display_name_zh()
                ),
            });
        }
        if src.media_kind != dst.media_kind {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::MediaKindMismatch {
                    source_kind: src.media_kind,
                    destination_kind: dst.media_kind,
                },
                message_zh: format!(
                    "媒体类型不匹配：无法将{}端口连接至{}端口",
                    src.media_kind.display_name_zh(),
                    dst.media_kind.display_name_zh()
                ),
            });
        }

        match (src.format, dst.format) {
            (
                PortFormat::Audio {
                    sample_rate_hz: src_hz,
                    channel_role: src_role,
                    ..
                },
                PortFormat::Audio {
                    sample_rate_hz: dst_hz,
                    channel_role: dst_role,
                    ..
                },
            ) => {
                if src_hz != dst_hz && !allow_resampling {
                    return Err(GraphSafetyDiagnostic {
                        link: link.clone(),
                        rule_id: rule_id.map(str::to_string),
                        violation: GuardViolationKind::SampleRateMismatch {
                            source_hz: src_hz,
                            destination_hz: dst_hz,
                        },
                        message_zh: format!(
                            "音频采样率不匹配：源端口 {} Hz 与目标端口 {} Hz 不一致且未开启重采样桥接",
                            src_hz, dst_hz
                        ),
                    });
                }
                if !src_role.is_compatible_with(dst_role) {
                    return Err(GraphSafetyDiagnostic {
                        link: link.clone(),
                        rule_id: rule_id.map(str::to_string),
                        violation: GuardViolationKind::ChannelRoleConflict {
                            source: src_role,
                            destination: dst_role,
                        },
                        message_zh: format!(
                            "声道角色冲突：源端口为{}，目标端口为{}",
                            src_role.display_name_zh(),
                            dst_role.display_name_zh()
                        ),
                    });
                }
            }
            (
                PortFormat::Midi {
                    protocol: src_proto,
                    ..
                },
                PortFormat::Midi {
                    protocol: dst_proto,
                    ..
                },
            ) => {
                if src_proto != dst_proto
                    && (!allow_midi_bridge || !src_proto.can_bridge_to(dst_proto))
                {
                    return Err(GraphSafetyDiagnostic {
                        link: link.clone(),
                        rule_id: rule_id.map(str::to_string),
                        violation: GuardViolationKind::MidiProtocolMismatch {
                            source: src_proto,
                            destination: dst_proto,
                        },
                        message_zh: format!(
                            "MIDI 协议不兼容：{} 无法直接连接至 {}",
                            src_proto.display_name_zh(),
                            dst_proto.display_name_zh()
                        ),
                    });
                }
            }
            _ => {}
        }

        if src.id.client_name == dst.id.client_name && !allow_same_client {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::SameClientLoopbackBlocked {
                    client_name: src.id.client_name.clone(),
                },
                message_zh: format!(
                    "已拦截同客户端自环连接：客户端 {} 未显式允许内部回环",
                    src.id.client_name
                ),
            });
        }

        if src.id.client_name != dst.id.client_name
            && let Some(cycle_clients) = detect_client_cycle_if_added(
                existing_links,
                &src.id.client_name,
                &dst.id.client_name,
            )
        {
            return Err(GraphSafetyDiagnostic {
                link: link.clone(),
                rule_id: rule_id.map(str::to_string),
                violation: GuardViolationKind::GraphCycleDetected {
                    cycle_clients: cycle_clients.clone(),
                },
                message_zh: format!(
                    "检测到端口拓扑反馈环路，已阻止连接：{}",
                    cycle_clients.join(" -> ")
                ),
            });
        }

        Ok(())
    }

    pub fn reconcile_hotplug(&mut self, now_ms: u64) -> HotplugRecoveryOutcome {
        let mut recovered_links = Vec::new();
        let mut expired_orphans = Vec::new();
        let mut still_pending_orphans = Vec::new();
        let mut rejected_diagnostics = Vec::new();

        let existing_keys: Vec<PortLink> = self.orphans.keys().cloned().collect();
        let mut simulated_links = self.active_links.clone();

        for key in existing_keys {
            let record = match self.orphans.get(&key) {
                Some(rec) => rec.clone(),
                None => continue,
            };
            if record.is_expired(now_ms) {
                self.orphans.remove(&key);
                expired_orphans.push(record);
                continue;
            }

            let matched_src = self.find_best_semantic_port(&record.source_fingerprint);
            let matched_dst = self.find_best_semantic_port(&record.destination_fingerprint);

            match (matched_src, matched_dst) {
                (Some((src_id, src_tier, src_score)), Some((dst_id, dst_tier, dst_score))) => {
                    let combined_tier = if src_tier >= dst_tier {
                        src_tier
                    } else {
                        dst_tier
                    };
                    let combined_score = src_score.min(dst_score);
                    if combined_score < self.recovery_policy.min_recovery_score {
                        still_pending_orphans.push(record);
                        continue;
                    }
                    let restored_link = PortLink::new(src_id, dst_id);
                    match self.validate_link(
                        &restored_link,
                        false,
                        true,
                        false,
                        &simulated_links,
                        record.origin_rule_id.as_deref(),
                    ) {
                        Ok(()) => {
                            simulated_links.insert(restored_link.clone());
                            let reason_zh = format!(
                                "热插拔孤立端口语义恢复成功（{}，匹配得分 {}）",
                                combined_tier.display_name_zh(),
                                combined_score
                            );
                            recovered_links.push(RecoveredLinkEntry {
                                original_link: record.original_link.clone(),
                                restored_link,
                                tier: combined_tier,
                                score: combined_score,
                                reason_zh,
                            });
                            self.orphans.remove(&key);
                        }
                        Err(diag) => {
                            rejected_diagnostics.push(diag);
                            still_pending_orphans.push(record);
                        }
                    }
                }
                _ => {
                    still_pending_orphans.push(record);
                }
            }
        }

        HotplugRecoveryOutcome {
            recovered_links,
            expired_orphans,
            still_pending_orphans,
            rejected_diagnostics,
        }
    }

    pub fn plan_diff(&mut self, now_ms: u64, prune_unmatched_links: bool) -> ConnectionDiffPlan {
        let mut diagnostics = Vec::new();
        let mut desired_links: BTreeMap<PortLink, (DiffReason, String)> = BTreeMap::new();
        let mut planned_graph: BTreeSet<PortLink> = BTreeSet::new();
        let mut exclusive_occupied: BTreeMap<PortEndpointId, PortEndpointId> = BTreeMap::new();

        for pinned in &self.manual_pinned_links {
            match self.validate_link(pinned, false, true, false, &planned_graph, None) {
                Ok(()) => {
                    planned_graph.insert(pinned.clone());
                    desired_links.insert(
                        pinned.clone(),
                        (
                            DiffReason::ManualPinPreserved,
                            "保留用户手动固定的端口连接".to_string(),
                        ),
                    );
                }
                Err(diag) => {
                    diagnostics.push(diag);
                }
            }
        }

        let recovery = self.reconcile_hotplug(now_ms);
        diagnostics.extend(recovery.rejected_diagnostics);
        for rec in recovery.recovered_links {
            if desired_links.contains_key(&rec.restored_link) {
                continue;
            }
            match self.validate_link(&rec.restored_link, false, true, false, &planned_graph, None) {
                Ok(()) => {
                    planned_graph.insert(rec.restored_link.clone());
                    desired_links.insert(
                        rec.restored_link,
                        (
                            DiffReason::HotplugSemanticRecovery {
                                tier: rec.tier,
                                score: rec.score,
                            },
                            rec.reason_zh,
                        ),
                    );
                }
                Err(diag) => {
                    diagnostics.push(diag);
                }
            }
        }

        let mut candidates = Vec::new();
        for rule in self.rules.values() {
            if !rule.enabled {
                continue;
            }
            for src in self.ports.values() {
                if !src.online || src.direction != PortDirection::Output {
                    continue;
                }
                if !rule.source_selector.matches(src) {
                    continue;
                }
                for dst in self.ports.values() {
                    if !dst.online || dst.direction != PortDirection::Input {
                        continue;
                    }
                    if !rule.destination_selector.matches(dst) {
                        continue;
                    }
                    let exact_role_match = match (
                        src.format.audio_channel_role(),
                        dst.format.audio_channel_role(),
                    ) {
                        (Some(sr), Some(dr)) => sr == dr,
                        _ => false,
                    };
                    if rule.require_same_channel_role
                        && src.media_kind == PortMediaKind::Audio
                        && dst.media_kind == PortMediaKind::Audio
                        && !exact_role_match
                    {
                        continue;
                    }
                    let specificity = rule
                        .source_selector
                        .match_specificity(src)
                        .saturating_add(rule.destination_selector.match_specificity(dst));
                    candidates.push(RankedRuleCandidate {
                        priority: rule.priority,
                        specificity,
                        exact_role_match,
                        rule_id: rule.rule_id.clone(),
                        link: PortLink::new(src.id.clone(), dst.id.clone()),
                        allow_sample_rate_resampling: rule.allow_sample_rate_resampling,
                        allow_midi_protocol_bridge: rule.allow_midi_protocol_bridge,
                        allow_loopback_within_client: rule.allow_loopback_within_client,
                        exclusive_destination: rule.exclusive_destination,
                        max_fanout_per_source: rule.max_fanout_per_source,
                        max_fanin_per_destination: rule.max_fanin_per_destination,
                    });
                }
            }
        }

        candidates.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| b.specificity.cmp(&a.specificity))
                .then_with(|| b.exact_role_match.cmp(&a.exact_role_match))
                .then_with(|| a.link.cmp(&b.link))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });

        let mut source_fanout_counts: BTreeMap<PortEndpointId, u32> = BTreeMap::new();
        let mut dest_fanin_counts: BTreeMap<PortEndpointId, u32> = BTreeMap::new();
        for link in &planned_graph {
            let out_entry = source_fanout_counts.entry(link.source.clone()).or_insert(0);
            *out_entry = out_entry.saturating_add(1);
            let in_entry = dest_fanin_counts
                .entry(link.destination.clone())
                .or_insert(0);
            *in_entry = in_entry.saturating_add(1);
        }

        for cand in candidates {
            if desired_links.contains_key(&cand.link) {
                continue;
            }
            if let Some(existing_src) = exclusive_occupied.get(&cand.link.destination) {
                diagnostics.push(GraphSafetyDiagnostic {
                    link: cand.link.clone(),
                    rule_id: Some(cand.rule_id.clone()),
                    violation: GuardViolationKind::DestinationExclusiveOccupied {
                        existing_source: existing_src.clone(),
                    },
                    message_zh: format!(
                        "目标端口 {} 已被独占源端口 {} 占用，规则 {} 无法重复接入",
                        cand.link.destination.full_name(),
                        existing_src.full_name(),
                        cand.rule_id
                    ),
                });
                continue;
            }
            if cand.exclusive_destination
                && let Some(existing_link) = planned_graph
                    .iter()
                    .find(|l| l.destination == cand.link.destination)
            {
                diagnostics.push(GraphSafetyDiagnostic {
                    link: cand.link.clone(),
                    rule_id: Some(cand.rule_id.clone()),
                    violation: GuardViolationKind::DestinationExclusiveOccupied {
                        existing_source: existing_link.source.clone(),
                    },
                    message_zh: format!(
                        "目标端口 {} 已有既有输入源 {}，规则 {} 要求的独占约束无法满足",
                        cand.link.destination.full_name(),
                        existing_link.source.full_name(),
                        cand.rule_id
                    ),
                });
                continue;
            }

            let cur_fanout = match source_fanout_counts.get(&cand.link.source) {
                Some(count) => *count,
                None => 0,
            };
            if let Some(limit) = cand.max_fanout_per_source
                && cur_fanout >= limit
            {
                diagnostics.push(GraphSafetyDiagnostic {
                    link: cand.link.clone(),
                    rule_id: Some(cand.rule_id.clone()),
                    violation: GuardViolationKind::FanOutLimitExceeded { limit },
                    message_zh: format!(
                        "源端口 {} 已达到规则 {} 的最大扇出上限 {}",
                        cand.link.source.full_name(),
                        cand.rule_id,
                        limit
                    ),
                });
                continue;
            }

            let cur_fanin = match dest_fanin_counts.get(&cand.link.destination) {
                Some(count) => *count,
                None => 0,
            };
            if let Some(limit) = cand.max_fanin_per_destination
                && cur_fanin >= limit
            {
                diagnostics.push(GraphSafetyDiagnostic {
                    link: cand.link.clone(),
                    rule_id: Some(cand.rule_id.clone()),
                    violation: GuardViolationKind::FanInLimitExceeded { limit },
                    message_zh: format!(
                        "目标端口 {} 已达到规则 {} 的最大扇入上限 {}",
                        cand.link.destination.full_name(),
                        cand.rule_id,
                        limit
                    ),
                });
                continue;
            }

            match self.validate_link(
                &cand.link,
                cand.allow_sample_rate_resampling,
                cand.allow_midi_protocol_bridge,
                cand.allow_loopback_within_client,
                &planned_graph,
                Some(&cand.rule_id),
            ) {
                Ok(()) => {
                    planned_graph.insert(cand.link.clone());
                    source_fanout_counts
                        .insert(cand.link.source.clone(), cur_fanout.saturating_add(1));
                    dest_fanin_counts
                        .insert(cand.link.destination.clone(), cur_fanin.saturating_add(1));
                    if cand.exclusive_destination {
                        exclusive_occupied
                            .insert(cand.link.destination.clone(), cand.link.source.clone());
                    }
                    let reason_zh = format!(
                        "命中自动路由规则 {}（优先级 {}，匹配权重 {}）",
                        cand.rule_id, cand.priority, cand.specificity
                    );
                    desired_links.insert(
                        cand.link,
                        (
                            DiffReason::AutoconnectRule {
                                rule_id: cand.rule_id,
                                priority: cand.priority,
                            },
                            reason_zh,
                        ),
                    );
                }
                Err(diag) => {
                    diagnostics.push(diag);
                }
            }
        }

        let mut disconnects = Vec::new();
        let mut connects = Vec::new();
        let mut kept = Vec::new();

        for active in &self.active_links {
            if desired_links.contains_key(active) {
                kept.push(active.clone());
                continue;
            }
            let src_online = match self.ports.get(&active.source) {
                Some(p) => p.online,
                None => false,
            };
            let dst_online = match self.ports.get(&active.destination) {
                Some(p) => p.online,
                None => false,
            };
            if !src_online || !dst_online {
                disconnects.push(LinkDiffAction::Disconnect {
                    link: active.clone(),
                    reason: DiffReason::StaleOrOfflineEndpoint,
                    reason_zh: format!("断开失效或离线端点连接：{}", active.display_pair()),
                });
            } else if prune_unmatched_links {
                disconnects.push(LinkDiffAction::Disconnect {
                    link: active.clone(),
                    reason: DiffReason::PolicyPruneUnmanaged,
                    reason_zh: format!(
                        "按严格托管策略清理未命中规则的旧连接：{}",
                        active.display_pair()
                    ),
                });
            } else {
                let mut check_set = planned_graph.clone();
                check_set.remove(active);
                match self.validate_link(active, true, true, false, &check_set, None) {
                    Ok(()) => {
                        kept.push(active.clone());
                    }
                    Err(diag) => {
                        diagnostics.push(diag);
                        disconnects.push(LinkDiffAction::Disconnect {
                            link: active.clone(),
                            reason: DiffReason::SafetyViolationRemediation,
                            reason_zh: format!(
                                "断开不满足安全约束的既有连接：{}",
                                active.display_pair()
                            ),
                        });
                    }
                }
            }
        }

        for (link, (reason, reason_zh)) in desired_links {
            if !self.active_links.contains(&link) {
                connects.push(LinkDiffAction::Connect {
                    link,
                    reason,
                    reason_zh,
                });
            }
        }

        ConnectionDiffPlan {
            revision: self.revision,
            backend: self.backend,
            disconnects,
            connects,
            kept,
            diagnostics,
        }
    }

    pub fn apply_diff_plan(&mut self, plan: &ConnectionDiffPlan) -> Result<usize, PortGraphError> {
        if plan.revision != self.revision {
            return Err(PortGraphError::DiffPlanRevisionMismatch {
                plan_revision: plan.revision,
                engine_revision: self.revision,
            });
        }
        let mut applied_ops = 0usize;
        for action in &plan.disconnects {
            if let LinkDiffAction::Disconnect { link, .. } = action
                && self.active_links.remove(link)
            {
                applied_ops = applied_ops.saturating_add(1);
            }
        }
        for action in &plan.connects {
            if let LinkDiffAction::Connect { link, .. } = action
                && self.active_links.insert(link.clone())
            {
                applied_ops = applied_ops.saturating_add(1);
            }
        }
        if applied_ops > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(applied_ops)
    }

    pub fn snapshot_topology_summary_zh(&self) -> String {
        let mut online_count = 0usize;
        let mut physical_count = 0usize;
        let mut audio_count = 0usize;
        let mut midi_count = 0usize;
        for port in self.ports.values() {
            if port.online {
                online_count += 1;
            }
            if port.physicality == PortPhysicality::Physical {
                physical_count += 1;
            }
            match port.media_kind {
                PortMediaKind::Audio => audio_count += 1,
                PortMediaKind::Midi => midi_count += 1,
            }
        }
        format!(
            "{} 拓扑快照（版本 {}）：端口总数 {}（在线 {} / 物理 {} / 音频 {} / MIDI {}），活跃连接 {} 条，孤立待恢复 {} 条，规则 {} 条",
            self.backend.display_name_zh(),
            self.revision,
            self.ports.len(),
            online_count,
            physical_count,
            audio_count,
            midi_count,
            self.active_links.len(),
            self.orphans.len(),
            self.rules.len()
        )
    }

    fn record_orphans_for_port(
        &mut self,
        affected_port: &PortDescriptor,
        now_ms: u64,
    ) -> Vec<OrphanedLinkRecord> {
        let affected_links: Vec<PortLink> = self
            .active_links
            .iter()
            .filter(|l| l.source == affected_port.id || l.destination == affected_port.id)
            .cloned()
            .collect();

        let mut created = Vec::new();
        for link in affected_links {
            self.active_links.remove(&link);
            let src_fp = if link.source == affected_port.id {
                affected_port.semantic_fingerprint()
            } else {
                match self.ports.get(&link.source) {
                    Some(p) => p.semantic_fingerprint(),
                    None => continue,
                }
            };
            let dst_fp = if link.destination == affected_port.id {
                affected_port.semantic_fingerprint()
            } else {
                match self.ports.get(&link.destination) {
                    Some(p) => p.semantic_fingerprint(),
                    None => continue,
                }
            };

            let missing_side =
                if link.source == affected_port.id && link.destination == affected_port.id {
                    OrphanedSide::BothMissing
                } else if link.source == affected_port.id {
                    OrphanedSide::SourceMissing
                } else {
                    OrphanedSide::DestinationMissing
                };

            let record = OrphanedLinkRecord {
                original_link: link.clone(),
                missing_side,
                source_fingerprint: src_fp,
                destination_fingerprint: dst_fp,
                recorded_at_ms: now_ms,
                ttl_ms: self.recovery_policy.max_orphan_ttl_ms,
                origin_rule_id: None,
            };
            self.orphans.insert(link, record.clone());
            created.push(record);
        }
        created
    }

    fn find_best_semantic_port(
        &self,
        fp: &PortSemanticFingerprint,
    ) -> Option<(PortEndpointId, RecoveryMatchTier, u32)> {
        let mut best: Option<(PortEndpointId, RecoveryMatchTier, u32)> = None;
        for port in self.ports.values() {
            if !port.online || port.direction != fp.direction || port.media_kind != fp.media_kind {
                continue;
            }
            let Some((tier, score)) = self.score_semantic_candidate(fp, port) else {
                continue;
            };
            let replace = match &best {
                None => true,
                Some((best_id, _, best_score)) => {
                    score > *best_score || (score == *best_score && port.id < *best_id)
                }
            };
            if replace {
                best = Some((port.id.clone(), tier, score));
            }
        }
        best
    }

    fn score_semantic_candidate(
        &self,
        fp: &PortSemanticFingerprint,
        candidate: &PortDescriptor,
    ) -> Option<(RecoveryMatchTier, u32)> {
        if candidate.id.client_name == fp.client_name && candidate.id.port_name == fp.port_name {
            return Some((
                RecoveryMatchTier::ExactEndpointId,
                RecoveryMatchTier::ExactEndpointId.base_score(),
            ));
        }

        let role_matches = match (fp.channel_role, candidate.format.audio_channel_role()) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        };
        if !role_matches {
            return None;
        }

        if self.recovery_policy.allow_serial_match
            && let (Some(fp_dev), Some(cand_dev)) =
                (&fp.device_identity, &candidate.device_identity)
            && let (Some(fp_ser), Some(cand_ser)) = (&fp_dev.device_serial, &cand_dev.device_serial)
            && !fp_ser.is_empty()
            && fp_ser == cand_ser
        {
            let bonus = if candidate.id.port_name == fp.port_name {
                40
            } else {
                0
            };
            return Some((
                RecoveryMatchTier::DeviceSerialAndRole,
                RecoveryMatchTier::DeviceSerialAndRole
                    .base_score()
                    .saturating_add(bonus),
            ));
        }

        if self.recovery_policy.allow_hardware_id_match
            && let (Some(fp_dev), Some(cand_dev)) =
                (&fp.device_identity, &candidate.device_identity)
            && !fp_dev.hardware_id.is_empty()
            && fp_dev.hardware_id == cand_dev.hardware_id
        {
            let bonus = if candidate.id.port_name == fp.port_name {
                35
            } else {
                0
            };
            return Some((
                RecoveryMatchTier::HardwareIdAndRole,
                RecoveryMatchTier::HardwareIdAndRole
                    .base_score()
                    .saturating_add(bonus),
            ));
        }

        if self.recovery_policy.allow_alias_match {
            let shared_aliases = fp.aliases.intersection(&candidate.aliases).count();
            if shared_aliases > 0 {
                let bonus = (shared_aliases as u32).saturating_mul(20);
                return Some((
                    RecoveryMatchTier::AliasAndRole,
                    RecoveryMatchTier::AliasAndRole
                        .base_score()
                        .saturating_add(bonus),
                ));
            }
        }

        if self.recovery_policy.allow_client_prefix_role_match {
            let fp_prefix = strip_trailing_numeric_suffix(&fp.client_name);
            let cand_prefix = strip_trailing_numeric_suffix(&candidate.id.client_name);
            if !fp_prefix.is_empty() && fp_prefix == cand_prefix {
                let bonus = if candidate.id.port_name == fp.port_name {
                    30
                } else {
                    0
                };
                return Some((
                    RecoveryMatchTier::ClientPrefixAndRole,
                    RecoveryMatchTier::ClientPrefixAndRole
                        .base_score()
                        .saturating_add(bonus),
                ));
            }
        }

        None
    }
}

fn strip_trailing_numeric_suffix(name: &str) -> &str {
    let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
    trimmed.trim_end_matches(['-', '_', '.', ' '])
}

fn detect_client_cycle_if_added(
    existing_links: &BTreeSet<PortLink>,
    new_src_client: &str,
    new_dst_client: &str,
) -> Option<Vec<String>> {
    let mut adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for link in existing_links {
        if link.source.client_name != link.destination.client_name {
            adj.entry(link.source.client_name.clone())
                .or_default()
                .insert(link.destination.client_name.clone());
        }
    }
    adj.entry(new_src_client.to_string())
        .or_default()
        .insert(new_dst_client.to_string());

    let mut stack: Vec<(String, Vec<String>)> = vec![(
        new_dst_client.to_string(),
        vec![new_src_client.to_string(), new_dst_client.to_string()],
    )];
    let mut visited: BTreeSet<String> = BTreeSet::new();

    while let Some((current, path)) = stack.pop() {
        if current == new_src_client {
            return Some(path);
        }
        if !visited.insert(current.clone()) {
            continue;
        }
        if let Some(neighbors) = adj.get(&current) {
            for next in neighbors.iter().rev() {
                if next == new_src_client {
                    let mut cycle_path = path.clone();
                    cycle_path.push(next.clone());
                    return Some(cycle_path);
                }
                if !visited.contains(next) {
                    let mut next_path = path.clone();
                    next_path.push(next.clone());
                    stack.push((next.clone(), next_path));
                }
            }
        }
    }
    None
}
