use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SCHEMA_VERSION: u32 = 1;
const DEFAULT_MAX_ALIASES: usize = 256;
const DEFAULT_MAX_ENDPOINTS: usize = 512;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 1024;
const DEFAULT_MIN_AUTO_REBIND_SCORE: u16 = 800;
const DEFAULT_MIN_PROMPT_SCORE: u16 = 450;
const DEFAULT_AMBIGUITY_MARGIN: u16 = 60;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
    Bidirectional,
}

impl PortDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
            Self::Bidirectional => "双向",
        }
    }

    pub fn is_compatible_with(self, candidate: Self, strict: bool) -> bool {
        if self == candidate {
            return true;
        }
        if strict {
            return false;
        }
        matches!(
            (self, candidate),
            (Self::Bidirectional, _) | (_, Self::Bidirectional)
        )
    }

    fn code(self) -> u8 {
        match self {
            Self::Input => 1,
            Self::Output => 2,
            Self::Bidirectional => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportBus {
    Usb,
    Din5Serial,
    BluetoothLe,
    NetworkRtp,
    VirtualLoopback,
    Thunderbolt,
    Other,
}

impl TransportBus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Usb => "USB",
            Self::Din5Serial => "DIN-5 串口",
            Self::BluetoothLe => "蓝牙低功耗",
            Self::NetworkRtp => "网络 RTP-MIDI",
            Self::VirtualLoopback => "虚拟回环",
            Self::Thunderbolt => "雷电接口",
            Self::Other => "其他总线",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Usb => 1,
            Self::Din5Serial => 2,
            Self::BluetoothLe => 3,
            Self::NetworkRtp => 4,
            Self::VirtualLoopback => 5,
            Self::Thunderbolt => 6,
            Self::Other => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchStrength {
    FuzzyNameOnly,
    NormalizedNameAndBus,
    HardwareIdentityAndName,
    VendorProductSerial,
    HardwareIdentityAndPort,
    ExactUniqueId,
    ManualOverride,
}

impl MatchStrength {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FuzzyNameOnly => "仅模糊名称匹配",
            Self::NormalizedNameAndBus => "规范名称与总线匹配",
            Self::HardwareIdentityAndName => "硬件标识与名称匹配",
            Self::VendorProductSerial => "厂商/产品/序列号匹配",
            Self::HardwareIdentityAndPort => "硬件标识与端口索引匹配",
            Self::ExactUniqueId => "系统唯一标识精确匹配",
            Self::ManualOverride => "人工强制绑定",
        }
    }

    pub fn base_score(self) -> u16 {
        match self {
            Self::FuzzyNameOnly => 300,
            Self::NormalizedNameAndBus => 500,
            Self::HardwareIdentityAndName => 700,
            Self::VendorProductSerial => 850,
            Self::HardwareIdentityAndPort => 900,
            Self::ExactUniqueId => 1000,
            Self::ManualOverride => 1000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingState {
    Active,
    Disconnected,
    PendingConfirm,
    Conflict,
    Suspended,
    Disabled,
}

impl BindingState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "已连接绑定",
            Self::Disconnected => "已断开等待重连",
            Self::PendingConfirm => "待人工确认",
            Self::Conflict => "存在绑定冲突",
            Self::Suspended => "已挂起",
            Self::Disabled => "已禁用",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Active => 1,
            Self::Disconnected => 2,
            Self::PendingConfirm => 3,
            Self::Conflict => 4,
            Self::Suspended => 5,
            Self::Disabled => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReconnectPolicy {
    AutoRebindExact,
    AutoRebindStrong,
    PromptOnFuzzy,
    StrictManualOnly,
}

impl ReconnectPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoRebindExact => "仅精确匹配自动重连",
            Self::AutoRebindStrong => "强特征自动重连",
            Self::PromptOnFuzzy => "模糊匹配时提示确认",
            Self::StrictManualOnly => "仅允许人工重连",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::AutoRebindExact => 1,
            Self::AutoRebindStrong => 2,
            Self::PromptOnFuzzy => 3,
            Self::StrictManualOnly => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictStrategy {
    KeepExisting,
    PreferLatestConnect,
    PreferHigherScore,
    MarkConflict,
}

impl ConflictStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeepExisting => "保留现有绑定",
            Self::PreferLatestConnect => "优先最新接入设备",
            Self::PreferHigherScore => "优先更高匹配评分",
            Self::MarkConflict => "标记为冲突待处理",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotplugEventKind {
    Connected,
    Disconnected,
    Renamed,
    PortIndexChanged,
    DescriptorUpdated,
    RebindSucceeded,
    RebindDeferred,
    RebindFailed,
    Unbound,
    Restored,
}

impl HotplugEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Connected => "设备接入",
            Self::Disconnected => "设备断开",
            Self::Renamed => "端口重命名",
            Self::PortIndexChanged => "端口索引变更",
            Self::DescriptorUpdated => "描述符更新",
            Self::RebindSucceeded => "重连绑定成功",
            Self::RebindDeferred => "重连等待确认",
            Self::RebindFailed => "重连绑定失败",
            Self::Unbound => "解除绑定",
            Self::Restored => "快照恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugBindError {
    EmptyField {
        field: String,
    },
    InvalidAlias {
        alias: String,
        reason: String,
    },
    DuplicateAlias {
        alias: String,
    },
    AliasNotFound {
        alias: String,
    },
    EndpointNotFound {
        endpoint_id: String,
    },
    DuplicateEndpoint {
        endpoint_id: String,
    },
    DirectionMismatch {
        alias: String,
        expected: PortDirection,
        actual: PortDirection,
    },
    ConflictingBinding {
        alias: String,
        existing_endpoint: String,
        incoming_endpoint: String,
    },
    AmbiguousCandidate {
        alias: String,
        candidate_count: usize,
    },
    CapacityExceeded {
        kind: String,
        limit: usize,
    },
    InvalidConfig {
        reason: String,
    },
    InvalidVersion {
        expected: u32,
        actual: u32,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidStateTransition {
        alias: String,
        from: BindingState,
        to: BindingState,
    },
    PortLocked {
        alias: String,
    },
    InvalidParameter {
        name: String,
        value: String,
    },
}

impl fmt::Display for HotplugBindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段不能为空：{}", field),
            Self::InvalidAlias { alias, reason } => {
                write!(f, "端口别名无效“{}”：{}", alias, reason)
            }
            Self::DuplicateAlias { alias } => write!(f, "端口别名已存在：{}", alias),
            Self::AliasNotFound { alias } => write!(f, "未找到端口别名：{}", alias),
            Self::EndpointNotFound { endpoint_id } => write!(f, "未找到物理端点：{}", endpoint_id),
            Self::DuplicateEndpoint { endpoint_id } => write!(f, "物理端点已存在：{}", endpoint_id),
            Self::DirectionMismatch {
                alias,
                expected,
                actual,
            } => write!(
                f,
                "端口别名“{}”方向不匹配：期望{}，实际{}",
                alias,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::ConflictingBinding {
                alias,
                existing_endpoint,
                incoming_endpoint,
            } => write!(
                f,
                "端口别名“{}”存在绑定冲突：当前{}，新接入{}",
                alias, existing_endpoint, incoming_endpoint
            ),
            Self::AmbiguousCandidate {
                alias,
                candidate_count,
            } => write!(
                f,
                "端口别名“{}”存在 {} 个相近候选设备，无法自动决定",
                alias, candidate_count
            ),
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{}数量已达上限：{}", kind, limit)
            }
            Self::InvalidConfig { reason } => write!(f, "配置参数无效：{}", reason),
            Self::InvalidVersion { expected, actual } => {
                write!(f, "快照架构版本不兼容：期望 {}，实际 {}", expected, actual)
            }
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "快照校验和不一致：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::InvalidStateTransition { alias, from, to } => write!(
                f,
                "端口别名“{}”状态流转非法：{} -> {}",
                alias,
                from.label_zh(),
                to.label_zh()
            ),
            Self::PortLocked { alias } => {
                write!(f, "端口别名“{}”已锁定，禁止自动变更绑定", alias)
            }
            Self::InvalidParameter { name, value } => {
                write!(f, "参数“{}”取值非法：{}", name, value)
            }
        }
    }
}

impl Error for HotplugBindError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareIdentity {
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub manufacturer: String,
    pub model_name: String,
    pub usb_topology_path: Option<String>,
    pub driver_backend: String,
    pub unique_os_id: Option<String>,
}

impl HardwareIdentity {
    pub fn validate(&self) -> Result<(), HotplugBindError> {
        if self.manufacturer.trim().is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "设备制造商".to_string(),
            });
        }
        if self.model_name.trim().is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "设备型号".to_string(),
            });
        }
        if self.driver_backend.trim().is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "驱动后端".to_string(),
            });
        }
        Ok(())
    }

    pub fn has_serial(&self) -> bool {
        self.serial_number
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn has_unique_os_id(&self) -> bool {
        self.unique_os_id
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceFingerprint {
    pub primary_hash: u64,
    pub hardware_hash: u64,
    pub topology_hash: u64,
    pub name_hash: u64,
}

impl DeviceFingerprint {
    pub fn from_endpoint(
        identity: &HardwareIdentity,
        normalized_name: &str,
        transport: TransportBus,
        port_index: u16,
    ) -> Self {
        let mut hardware_hasher = FnvHasher::new();
        hardware_hasher.write_u16(identity.vendor_id);
        hardware_hasher.write_u16(identity.product_id);
        hardware_hasher.write_str_opt(identity.serial_number.as_deref());
        hardware_hasher.write_str(&normalize_text(&identity.manufacturer));
        hardware_hasher.write_str(&normalize_text(&identity.model_name));
        let hardware_hash = hardware_hasher.finish();

        let mut topology_hasher = FnvHasher::new();
        topology_hasher.write_u8(transport.code());
        topology_hasher.write_u16(port_index);
        topology_hasher.write_str_opt(identity.usb_topology_path.as_deref());
        topology_hasher.write_str(&normalize_text(&identity.driver_backend));
        let topology_hash = topology_hasher.finish();

        let mut name_hasher = FnvHasher::new();
        name_hasher.write_str(normalized_name);
        name_hasher.write_u8(transport.code());
        let name_hash = name_hasher.finish();

        let mut primary_hasher = FnvHasher::new();
        primary_hasher.write_str_opt(identity.unique_os_id.as_deref());
        primary_hasher.write_u64(hardware_hash);
        primary_hasher.write_u64(topology_hash);
        primary_hasher.write_u64(name_hash);
        let primary_hash = primary_hasher.finish();

        Self {
            primary_hash,
            hardware_hash,
            topology_hash,
            name_hash,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalMidiEndpoint {
    pub endpoint_id: String,
    pub display_name: String,
    pub normalized_name: String,
    pub direction: PortDirection,
    pub transport: TransportBus,
    pub port_index: u16,
    pub identity: HardwareIdentity,
    pub connected: bool,
    pub last_seen_seq: u64,
    pub is_virtual: bool,
}

impl PhysicalMidiEndpoint {
    pub fn new(
        endpoint_id: String,
        display_name: String,
        direction: PortDirection,
        transport: TransportBus,
        port_index: u16,
        identity: HardwareIdentity,
        is_virtual: bool,
    ) -> Result<Self, HotplugBindError> {
        let trimmed_id = endpoint_id.trim();
        if trimmed_id.is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "物理端点标识".to_string(),
            });
        }
        let trimmed_name = display_name.trim();
        if trimmed_name.is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "端口显示名称".to_string(),
            });
        }
        identity.validate()?;
        let normalized_name = normalize_text(trimmed_name);
        Ok(Self {
            endpoint_id: trimmed_id.to_string(),
            display_name: trimmed_name.to_string(),
            normalized_name,
            direction,
            transport,
            port_index,
            identity,
            connected: true,
            last_seen_seq: 0,
            is_virtual,
        })
    }

    pub fn fingerprint(&self) -> DeviceFingerprint {
        DeviceFingerprint::from_endpoint(
            &self.identity,
            &self.normalized_name,
            self.transport,
            self.port_index,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasBindingEntry {
    pub alias: String,
    pub label: String,
    pub direction: PortDirection,
    pub preferred_transport: Option<TransportBus>,
    pub bound_fingerprint: DeviceFingerprint,
    pub bound_identity: HardwareIdentity,
    pub bound_display_name: String,
    pub bound_port_index: u16,
    pub active_endpoint_id: Option<String>,
    pub state: BindingState,
    pub reconnect_policy: ReconnectPolicy,
    pub locked: bool,
    pub allow_fallback_to_fuzzy: bool,
    pub last_match_score: u16,
    pub last_match_strength: Option<MatchStrength>,
    pub reconnect_count: u64,
    pub disconnect_count: u64,
    pub last_event_seq: u64,
    pub created_seq: u64,
    pub updated_seq: u64,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebindConfig {
    pub min_auto_rebind_score: u16,
    pub min_prompt_score: u16,
    pub ambiguity_margin: u16,
    pub max_aliases: usize,
    pub max_endpoints: usize,
    pub max_audit_entries: usize,
    pub default_policy: ReconnectPolicy,
    pub conflict_strategy: ConflictStrategy,
    pub require_same_direction: bool,
    pub prefer_same_port_index: bool,
    pub prefer_same_transport: bool,
    pub prefer_same_topology: bool,
    pub schema_version: u32,
}

impl Default for RebindConfig {
    fn default() -> Self {
        Self {
            min_auto_rebind_score: DEFAULT_MIN_AUTO_REBIND_SCORE,
            min_prompt_score: DEFAULT_MIN_PROMPT_SCORE,
            ambiguity_margin: DEFAULT_AMBIGUITY_MARGIN,
            max_aliases: DEFAULT_MAX_ALIASES,
            max_endpoints: DEFAULT_MAX_ENDPOINTS,
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
            default_policy: ReconnectPolicy::AutoRebindStrong,
            conflict_strategy: ConflictStrategy::MarkConflict,
            require_same_direction: true,
            prefer_same_port_index: true,
            prefer_same_transport: true,
            prefer_same_topology: true,
            schema_version: DEFAULT_SCHEMA_VERSION,
        }
    }
}

impl RebindConfig {
    pub fn validate(&self) -> Result<(), HotplugBindError> {
        if self.min_auto_rebind_score > 1000 {
            return Err(HotplugBindError::InvalidConfig {
                reason: "自动重连阈值不能超过 1000".to_string(),
            });
        }
        if self.min_prompt_score > self.min_auto_rebind_score {
            return Err(HotplugBindError::InvalidConfig {
                reason: "确认提示阈值不能高于自动重连阈值".to_string(),
            });
        }
        if self.ambiguity_margin > 500 {
            return Err(HotplugBindError::InvalidConfig {
                reason: "候选歧义容差不能超过 500".to_string(),
            });
        }
        if self.max_aliases == 0 || self.max_endpoints == 0 || self.max_audit_entries == 0 {
            return Err(HotplugBindError::InvalidConfig {
                reason: "别名、端点与审计容量上限必须大于 0".to_string(),
            });
        }
        if self.schema_version == 0 {
            return Err(HotplugBindError::InvalidConfig {
                reason: "快照架构版本必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateScore {
    pub endpoint_id: String,
    pub score: u16,
    pub strength: MatchStrength,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebindDecision {
    Rebound {
        endpoint_id: String,
        score: u16,
        strength: MatchStrength,
    },
    PendingConfirmation {
        candidates: Vec<CandidateScore>,
    },
    Conflict {
        existing_endpoint_id: String,
        incoming_endpoint_id: String,
        reason: String,
    },
    NoMatch {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugAuditEntry {
    pub seq: u64,
    pub severity: AuditSeverity,
    pub kind: HotplugEventKind,
    pub alias: Option<String>,
    pub endpoint_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebindActionReport {
    pub event_seq: u64,
    pub rebound_aliases: Vec<String>,
    pub pending_aliases: Vec<String>,
    pub disconnected_aliases: Vec<String>,
    pub conflict_aliases: Vec<String>,
    pub unmatched_endpoints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingSnapshot {
    pub schema_version: u32,
    pub sequence: u64,
    pub checksum: u64,
    pub entries: Vec<AliasBindingEntry>,
}

impl BindingSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut hasher = FnvHasher::new();
        hasher.write_u32(self.schema_version);
        hasher.write_u64(self.sequence);
        hasher.write_usize(self.entries.len());
        for entry in &self.entries {
            hasher.write_str(&entry.alias);
            hasher.write_str(&entry.label);
            hasher.write_u8(entry.direction.code());
            hasher.write_u8(entry.preferred_transport.map_or(0, TransportBus::code));
            hasher.write_u64(entry.bound_fingerprint.primary_hash);
            hasher.write_u64(entry.bound_fingerprint.hardware_hash);
            hasher.write_u64(entry.bound_fingerprint.topology_hash);
            hasher.write_u64(entry.bound_fingerprint.name_hash);
            hasher.write_u16(entry.bound_identity.vendor_id);
            hasher.write_u16(entry.bound_identity.product_id);
            hasher.write_str_opt(entry.bound_identity.serial_number.as_deref());
            hasher.write_str(&entry.bound_identity.manufacturer);
            hasher.write_str(&entry.bound_identity.model_name);
            hasher.write_str_opt(entry.bound_identity.usb_topology_path.as_deref());
            hasher.write_str(&entry.bound_identity.driver_backend);
            hasher.write_str_opt(entry.bound_identity.unique_os_id.as_deref());
            hasher.write_str(&entry.bound_display_name);
            hasher.write_u16(entry.bound_port_index);
            hasher.write_str_opt(entry.active_endpoint_id.as_deref());
            hasher.write_u8(entry.state.code());
            hasher.write_u8(entry.reconnect_policy.code());
            hasher.write_bool(entry.locked);
            hasher.write_bool(entry.allow_fallback_to_fuzzy);
            hasher.write_u16(entry.last_match_score);
            hasher.write_u64(entry.reconnect_count);
            hasher.write_u64(entry.disconnect_count);
            hasher.write_u64(entry.last_event_seq);
            hasher.write_u64(entry.created_seq);
            hasher.write_u64(entry.updated_seq);
            hasher.write_usize(entry.tags.len());
            for tag in &entry.tags {
                hasher.write_str(tag);
            }
        }
        hasher.finish()
    }

    pub fn verify(&self, expected_schema_version: u32) -> Result<(), HotplugBindError> {
        if self.schema_version != expected_schema_version {
            return Err(HotplugBindError::InvalidVersion {
                expected: expected_schema_version,
                actual: self.schema_version,
            });
        }
        let actual_checksum = self.compute_checksum();
        if actual_checksum != self.checksum {
            return Err(HotplugBindError::ChecksumMismatch {
                expected: self.checksum,
                actual: actual_checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryHealthSummary {
    pub total_aliases: usize,
    pub active_aliases: usize,
    pub disconnected_aliases: usize,
    pub pending_aliases: usize,
    pub conflict_aliases: usize,
    pub suspended_aliases: usize,
    pub disabled_aliases: usize,
    pub total_endpoints: usize,
    pub connected_endpoints: usize,
    pub audit_entries: usize,
    pub health_bps: u16,
}

impl RegistryHealthSummary {
    pub fn render_summary_zh(&self) -> String {
        format!(
            "别名总数 {}（在线 {} / 断连 {} / 待确认 {} / 冲突 {} / 挂起 {} / 禁用 {}），端点 {}（在线 {}），审计 {} 条，健康度 {} bps",
            self.total_aliases,
            self.active_aliases,
            self.disconnected_aliases,
            self.pending_aliases,
            self.conflict_aliases,
            self.suspended_aliases,
            self.disabled_aliases,
            self.total_endpoints,
            self.connected_endpoints,
            self.audit_entries,
            self.health_bps
        )
    }
}

#[derive(Debug, Clone)]
pub struct MidiHotplugAliasRegistry {
    config: RebindConfig,
    next_seq: u64,
    aliases: BTreeMap<String, AliasBindingEntry>,
    endpoints: BTreeMap<String, PhysicalMidiEndpoint>,
    endpoint_to_aliases: BTreeMap<String, BTreeSet<String>>,
    audit_log: Vec<HotplugAuditEntry>,
}

impl MidiHotplugAliasRegistry {
    pub fn new(config: RebindConfig) -> Result<Self, HotplugBindError> {
        config.validate()?;
        Ok(Self {
            config,
            next_seq: 1,
            aliases: BTreeMap::new(),
            endpoints: BTreeMap::new(),
            endpoint_to_aliases: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &RebindConfig {
        &self.config
    }

    pub fn aliases(&self) -> &BTreeMap<String, AliasBindingEntry> {
        &self.aliases
    }

    pub fn endpoints(&self) -> &BTreeMap<String, PhysicalMidiEndpoint> {
        &self.endpoints
    }

    pub fn audit_log(&self) -> &[HotplugAuditEntry] {
        &self.audit_log
    }

    pub fn get_alias(&self, alias: &str) -> Option<&AliasBindingEntry> {
        self.aliases.get(alias.trim())
    }

    pub fn get_endpoint(&self, endpoint_id: &str) -> Option<&PhysicalMidiEndpoint> {
        self.endpoints.get(endpoint_id.trim())
    }

    pub fn register_alias_from_endpoint(
        &mut self,
        alias: &str,
        label: &str,
        endpoint_id: &str,
        policy: Option<ReconnectPolicy>,
        allow_fallback_to_fuzzy: bool,
        tags: BTreeSet<String>,
    ) -> Result<AliasBindingEntry, HotplugBindError> {
        let alias_key = validate_alias_name(alias)?;
        let label_trimmed = label.trim();
        if label_trimmed.is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "别名显示标签".to_string(),
            });
        }
        if self.aliases.contains_key(&alias_key) {
            return Err(HotplugBindError::DuplicateAlias { alias: alias_key });
        }
        if self.aliases.len() >= self.config.max_aliases {
            return Err(HotplugBindError::CapacityExceeded {
                kind: "端口别名".to_string(),
                limit: self.config.max_aliases,
            });
        }
        let endpoint = self
            .endpoints
            .get(endpoint_id.trim())
            .ok_or_else(|| HotplugBindError::EndpointNotFound {
                endpoint_id: endpoint_id.trim().to_string(),
            })?
            .clone();
        let seq = self.alloc_seq();
        let entry = AliasBindingEntry {
            alias: alias_key.clone(),
            label: label_trimmed.to_string(),
            direction: endpoint.direction,
            preferred_transport: Some(endpoint.transport),
            bound_fingerprint: endpoint.fingerprint(),
            bound_identity: endpoint.identity.clone(),
            bound_display_name: endpoint.display_name.clone(),
            bound_port_index: endpoint.port_index,
            active_endpoint_id: if endpoint.connected {
                Some(endpoint.endpoint_id.clone())
            } else {
                None
            },
            state: if endpoint.connected {
                BindingState::Active
            } else {
                BindingState::Disconnected
            },
            reconnect_policy: policy.unwrap_or(self.config.default_policy),
            locked: false,
            allow_fallback_to_fuzzy,
            last_match_score: 1000,
            last_match_strength: Some(MatchStrength::ExactUniqueId),
            reconnect_count: 0,
            disconnect_count: 0,
            last_event_seq: seq,
            created_seq: seq,
            updated_seq: seq,
            tags,
        };
        if let Some(ep_id) = &entry.active_endpoint_id {
            self.endpoint_to_aliases
                .entry(ep_id.clone())
                .or_default()
                .insert(alias_key.clone());
        }
        self.aliases.insert(alias_key.clone(), entry.clone());
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::RebindSucceeded,
            Some(alias_key),
            Some(endpoint.endpoint_id),
            "已从现有物理端点创建持久端口别名绑定".to_string(),
        );
        Ok(entry)
    }

    pub fn remove_alias(&mut self, alias: &str) -> Result<AliasBindingEntry, HotplugBindError> {
        let key = alias.trim();
        let existing = self
            .aliases
            .get(key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            })?;
        if existing.locked {
            return Err(HotplugBindError::PortLocked {
                alias: key.to_string(),
            });
        }
        let Some(removed) = self.aliases.remove(key) else {
            return Err(HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            });
        };
        if let Some(ep_id) = &removed.active_endpoint_id {
            self.detach_reverse_index(ep_id, &removed.alias);
        }
        let seq = self.alloc_seq();
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::Unbound,
            Some(removed.alias.clone()),
            removed.active_endpoint_id.clone(),
            "已移除持久端口别名".to_string(),
        );
        Ok(removed)
    }

    pub fn set_alias_locked(&mut self, alias: &str, locked: bool) -> Result<(), HotplugBindError> {
        let key = alias.trim();
        let seq = self.alloc_seq();
        let entry = self
            .aliases
            .get_mut(key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            })?;
        entry.locked = locked;
        entry.updated_seq = seq;
        entry.last_event_seq = seq;
        let ep_id = entry.active_endpoint_id.clone();
        let detail = if locked {
            "已锁定端口别名，阻止自动重连覆盖"
        } else {
            "已解锁端口别名"
        };
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::DescriptorUpdated,
            Some(key.to_string()),
            ep_id,
            detail.to_string(),
        );
        Ok(())
    }

    pub fn set_alias_policy(
        &mut self,
        alias: &str,
        policy: ReconnectPolicy,
    ) -> Result<(), HotplugBindError> {
        let key = alias.trim();
        let seq = self.alloc_seq();
        let entry = self
            .aliases
            .get_mut(key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            })?;
        entry.reconnect_policy = policy;
        entry.updated_seq = seq;
        entry.last_event_seq = seq;
        let ep_id = entry.active_endpoint_id.clone();
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::DescriptorUpdated,
            Some(key.to_string()),
            ep_id,
            format!("重连策略已更新为：{}", policy.label_zh()),
        );
        Ok(())
    }

    pub fn set_alias_suspended(
        &mut self,
        alias: &str,
        suspended: bool,
    ) -> Result<(), HotplugBindError> {
        let key = alias.trim();
        let seq = self.alloc_seq();
        let (old_state, new_state, ep_id) = {
            let entry =
                self.aliases
                    .get_mut(key)
                    .ok_or_else(|| HotplugBindError::AliasNotFound {
                        alias: key.to_string(),
                    })?;
            let old_state = entry.state;
            if old_state == BindingState::Disabled {
                return Err(HotplugBindError::InvalidStateTransition {
                    alias: key.to_string(),
                    from: old_state,
                    to: if suspended {
                        BindingState::Suspended
                    } else {
                        BindingState::Disconnected
                    },
                });
            }
            let new_state = if suspended {
                BindingState::Suspended
            } else if entry
                .active_endpoint_id
                .as_deref()
                .is_some_and(|id| self.endpoints.get(id).is_some_and(|ep| ep.connected))
            {
                BindingState::Active
            } else {
                BindingState::Disconnected
            };
            entry.state = new_state;
            entry.updated_seq = seq;
            entry.last_event_seq = seq;
            (old_state, new_state, entry.active_endpoint_id.clone())
        };
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::DescriptorUpdated,
            Some(key.to_string()),
            ep_id,
            format!(
                "端口别名状态变更：{} -> {}",
                old_state.label_zh(),
                new_state.label_zh()
            ),
        );
        Ok(())
    }

    pub fn set_alias_disabled(
        &mut self,
        alias: &str,
        disabled: bool,
    ) -> Result<(), HotplugBindError> {
        let key = alias.trim();
        let seq = self.alloc_seq();
        let (old_state, new_state, ep_id) = {
            let entry =
                self.aliases
                    .get_mut(key)
                    .ok_or_else(|| HotplugBindError::AliasNotFound {
                        alias: key.to_string(),
                    })?;
            let old_state = entry.state;
            let new_state = if disabled {
                BindingState::Disabled
            } else if entry
                .active_endpoint_id
                .as_deref()
                .is_some_and(|id| self.endpoints.get(id).is_some_and(|ep| ep.connected))
            {
                BindingState::Active
            } else {
                BindingState::Disconnected
            };
            entry.state = new_state;
            entry.updated_seq = seq;
            entry.last_event_seq = seq;
            (old_state, new_state, entry.active_endpoint_id.clone())
        };
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::DescriptorUpdated,
            Some(key.to_string()),
            ep_id,
            format!(
                "端口别名启用状态变更：{} -> {}",
                old_state.label_zh(),
                new_state.label_zh()
            ),
        );
        Ok(())
    }

    pub fn bind_endpoint_manually(
        &mut self,
        alias: &str,
        endpoint_id: &str,
    ) -> Result<AliasBindingEntry, HotplugBindError> {
        let alias_key = alias.trim().to_string();
        let ep_key = endpoint_id.trim().to_string();
        let endpoint = self
            .endpoints
            .get(&ep_key)
            .ok_or_else(|| HotplugBindError::EndpointNotFound {
                endpoint_id: ep_key.clone(),
            })?
            .clone();
        let existing_direction = self
            .aliases
            .get(&alias_key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: alias_key.clone(),
            })?
            .direction;
        if !existing_direction
            .is_compatible_with(endpoint.direction, self.config.require_same_direction)
        {
            return Err(HotplugBindError::DirectionMismatch {
                alias: alias_key,
                expected: existing_direction,
                actual: endpoint.direction,
            });
        }
        let seq = self.alloc_seq();
        let old_ep = self
            .aliases
            .get(&alias_key)
            .and_then(|e| e.active_endpoint_id.clone());
        if let Some(prev_id) = old_ep {
            self.detach_reverse_index(&prev_id, &alias_key);
        }
        let updated = {
            let entry = self.aliases.get_mut(&alias_key).ok_or_else(|| {
                HotplugBindError::AliasNotFound {
                    alias: alias_key.clone(),
                }
            })?;
            entry.bound_fingerprint = endpoint.fingerprint();
            entry.bound_identity = endpoint.identity.clone();
            entry.bound_display_name = endpoint.display_name.clone();
            entry.bound_port_index = endpoint.port_index;
            entry.preferred_transport = Some(endpoint.transport);
            entry.active_endpoint_id = if endpoint.connected {
                Some(ep_key.clone())
            } else {
                None
            };
            entry.state = if endpoint.connected {
                BindingState::Active
            } else {
                BindingState::Disconnected
            };
            entry.last_match_score = 1000;
            entry.last_match_strength = Some(MatchStrength::ManualOverride);
            entry.reconnect_count = entry.reconnect_count.saturating_add(1);
            entry.last_event_seq = seq;
            entry.updated_seq = seq;
            entry.clone()
        };
        if endpoint.connected {
            self.endpoint_to_aliases
                .entry(ep_key.clone())
                .or_default()
                .insert(alias_key.clone());
        }
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::RebindSucceeded,
            Some(alias_key),
            Some(ep_key),
            "已完成人工强制绑定并刷新设备指纹".to_string(),
        );
        Ok(updated)
    }

    pub fn unbind_alias(&mut self, alias: &str) -> Result<(), HotplugBindError> {
        let key = alias.trim().to_string();
        let seq = self.alloc_seq();
        let old_ep = {
            let entry = self
                .aliases
                .get_mut(&key)
                .ok_or_else(|| HotplugBindError::AliasNotFound { alias: key.clone() })?;
            if entry.locked {
                return Err(HotplugBindError::PortLocked { alias: key });
            }
            let prev = entry.active_endpoint_id.take();
            entry.state = BindingState::Disconnected;
            entry.last_match_score = 0;
            entry.last_match_strength = None;
            entry.last_event_seq = seq;
            entry.updated_seq = seq;
            prev
        };
        if let Some(prev_id) = &old_ep {
            self.detach_reverse_index(prev_id, &key);
        }
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::Unbound,
            Some(key),
            old_ep,
            "已解除端口别名与当前物理端点的活动绑定".to_string(),
        );
        Ok(())
    }

    pub fn on_endpoint_connected(
        &mut self,
        mut endpoint: PhysicalMidiEndpoint,
    ) -> Result<RebindActionReport, HotplugBindError> {
        endpoint.identity.validate()?;
        if !self.endpoints.contains_key(&endpoint.endpoint_id)
            && self.endpoints.len() >= self.config.max_endpoints
        {
            return Err(HotplugBindError::CapacityExceeded {
                kind: "物理端点".to_string(),
                limit: self.config.max_endpoints,
            });
        }
        let seq = self.alloc_seq();
        endpoint.connected = true;
        endpoint.last_seen_seq = seq;
        let ep_id = endpoint.endpoint_id.clone();
        self.endpoints.insert(ep_id.clone(), endpoint);
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::Connected,
            None,
            Some(ep_id.clone()),
            "检测到 MIDI 物理端点接入".to_string(),
        );
        let mut report = self.reconcile_internal(seq, Some(&ep_id));
        if report.rebound_aliases.is_empty()
            && report.pending_aliases.is_empty()
            && report.conflict_aliases.is_empty()
        {
            report.unmatched_endpoints.push(ep_id);
        }
        Ok(report)
    }

    pub fn on_endpoint_disconnected(
        &mut self,
        endpoint_id: &str,
    ) -> Result<RebindActionReport, HotplugBindError> {
        let ep_key = endpoint_id.trim().to_string();
        let seq = self.alloc_seq();
        let ep =
            self.endpoints
                .get_mut(&ep_key)
                .ok_or_else(|| HotplugBindError::EndpointNotFound {
                    endpoint_id: ep_key.clone(),
                })?;
        ep.connected = false;
        ep.last_seen_seq = seq;
        let mut report = RebindActionReport {
            event_seq: seq,
            rebound_aliases: Vec::new(),
            pending_aliases: Vec::new(),
            disconnected_aliases: Vec::new(),
            conflict_aliases: Vec::new(),
            unmatched_endpoints: Vec::new(),
        };
        let linked = self.endpoint_to_aliases.remove(&ep_key).unwrap_or_default();
        for alias_key in linked {
            if let Some(entry) = self.aliases.get_mut(&alias_key) {
                entry.active_endpoint_id = None;
                if entry.state == BindingState::Active || entry.state == BindingState::Conflict {
                    entry.state = BindingState::Disconnected;
                }
                entry.disconnect_count = entry.disconnect_count.saturating_add(1);
                entry.last_event_seq = seq;
                entry.updated_seq = seq;
                report.disconnected_aliases.push(alias_key.clone());
                self.push_audit(
                    seq,
                    AuditSeverity::Warning,
                    HotplugEventKind::Disconnected,
                    Some(alias_key),
                    Some(ep_key.clone()),
                    "关联的物理端点已断开，端口别名已保留并进入等待重连状态".to_string(),
                );
            }
        }
        Ok(report)
    }

    pub fn on_endpoint_renamed(
        &mut self,
        endpoint_id: &str,
        new_display_name: &str,
    ) -> Result<(), HotplugBindError> {
        let ep_key = endpoint_id.trim();
        let trimmed = new_display_name.trim();
        if trimmed.is_empty() {
            return Err(HotplugBindError::EmptyField {
                field: "新端口显示名称".to_string(),
            });
        }
        let seq = self.alloc_seq();
        let (old_name, new_fp) = {
            let ep = self.endpoints.get_mut(ep_key).ok_or_else(|| {
                HotplugBindError::EndpointNotFound {
                    endpoint_id: ep_key.to_string(),
                }
            })?;
            let old = ep.display_name.clone();
            ep.display_name = trimmed.to_string();
            ep.normalized_name = normalize_text(trimmed);
            ep.last_seen_seq = seq;
            (old, ep.fingerprint())
        };
        if let Some(aliases) = self.endpoint_to_aliases.get(ep_key).cloned() {
            for alias_key in aliases {
                if let Some(entry) = self.aliases.get_mut(&alias_key) {
                    entry.bound_display_name = trimmed.to_string();
                    entry.bound_fingerprint = new_fp;
                    entry.last_event_seq = seq;
                    entry.updated_seq = seq;
                }
            }
        }
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::Renamed,
            None,
            Some(ep_key.to_string()),
            format!("物理端点已重命名：{} -> {}", old_name, trimmed),
        );
        Ok(())
    }

    pub fn on_endpoint_port_index_changed(
        &mut self,
        endpoint_id: &str,
        new_port_index: u16,
    ) -> Result<(), HotplugBindError> {
        let ep_key = endpoint_id.trim();
        let seq = self.alloc_seq();
        let (old_idx, new_fp) = {
            let ep = self.endpoints.get_mut(ep_key).ok_or_else(|| {
                HotplugBindError::EndpointNotFound {
                    endpoint_id: ep_key.to_string(),
                }
            })?;
            let old = ep.port_index;
            ep.port_index = new_port_index;
            ep.last_seen_seq = seq;
            (old, ep.fingerprint())
        };
        if let Some(aliases) = self.endpoint_to_aliases.get(ep_key).cloned() {
            for alias_key in aliases {
                if let Some(entry) = self.aliases.get_mut(&alias_key) {
                    entry.bound_port_index = new_port_index;
                    entry.bound_fingerprint = new_fp;
                    entry.last_event_seq = seq;
                    entry.updated_seq = seq;
                }
            }
        }
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::PortIndexChanged,
            None,
            Some(ep_key.to_string()),
            format!("物理端点端口索引已变更：{} -> {}", old_idx, new_port_index),
        );
        Ok(())
    }

    pub fn score_candidates_for_alias(
        &self,
        alias: &str,
    ) -> Result<Vec<CandidateScore>, HotplugBindError> {
        let entry =
            self.aliases
                .get(alias.trim())
                .ok_or_else(|| HotplugBindError::AliasNotFound {
                    alias: alias.trim().to_string(),
                })?;
        let mut results = Vec::new();
        for endpoint in self.endpoints.values() {
            if !endpoint.connected {
                continue;
            }
            if !entry
                .direction
                .is_compatible_with(endpoint.direction, self.config.require_same_direction)
            {
                continue;
            }
            if let Some(candidate) = self.score_pair(entry, endpoint) {
                results.push(candidate);
            }
        }
        results.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.strength.cmp(&a.strength))
                .then_with(|| a.endpoint_id.cmp(&b.endpoint_id))
        });
        Ok(results)
    }

    pub fn reconcile_all(&mut self) -> RebindActionReport {
        let seq = self.alloc_seq();
        self.reconcile_internal(seq, None)
    }

    pub fn confirm_pending_rebind(
        &mut self,
        alias: &str,
        endpoint_id: &str,
    ) -> Result<AliasBindingEntry, HotplugBindError> {
        let key = alias.trim();
        let entry = self
            .aliases
            .get(key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            })?;
        if entry.state != BindingState::PendingConfirm && entry.state != BindingState::Disconnected
        {
            return Err(HotplugBindError::InvalidStateTransition {
                alias: key.to_string(),
                from: entry.state,
                to: BindingState::Active,
            });
        }
        self.bind_endpoint_manually(key, endpoint_id)
    }

    pub fn resolve_conflict(
        &mut self,
        alias: &str,
        chosen_endpoint_id: &str,
    ) -> Result<AliasBindingEntry, HotplugBindError> {
        let key = alias.trim();
        let entry = self
            .aliases
            .get(key)
            .ok_or_else(|| HotplugBindError::AliasNotFound {
                alias: key.to_string(),
            })?;
        if entry.state != BindingState::Conflict {
            return Err(HotplugBindError::InvalidStateTransition {
                alias: key.to_string(),
                from: entry.state,
                to: BindingState::Active,
            });
        }
        self.bind_endpoint_manually(key, chosen_endpoint_id)
    }

    pub fn export_snapshot(&self) -> BindingSnapshot {
        let entries: Vec<AliasBindingEntry> = self.aliases.values().cloned().collect();
        let mut snapshot = BindingSnapshot {
            schema_version: self.config.schema_version,
            sequence: self.next_seq.saturating_sub(1),
            checksum: 0,
            entries,
        };
        snapshot.checksum = snapshot.compute_checksum();
        snapshot
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &BindingSnapshot,
    ) -> Result<RebindActionReport, HotplugBindError> {
        snapshot.verify(self.config.schema_version)?;
        if snapshot.entries.len() > self.config.max_aliases {
            return Err(HotplugBindError::CapacityExceeded {
                kind: "端口别名".to_string(),
                limit: self.config.max_aliases,
            });
        }
        let mut restored_aliases = BTreeMap::new();
        for raw_entry in &snapshot.entries {
            let valid_alias = validate_alias_name(&raw_entry.alias)?;
            if restored_aliases.contains_key(&valid_alias) {
                return Err(HotplugBindError::DuplicateAlias { alias: valid_alias });
            }
            let mut entry = raw_entry.clone();
            entry.alias = valid_alias.clone();
            entry.active_endpoint_id = None;
            if entry.state != BindingState::Suspended && entry.state != BindingState::Disabled {
                entry.state = BindingState::Disconnected;
            }
            restored_aliases.insert(valid_alias, entry);
        }
        self.aliases = restored_aliases;
        self.endpoint_to_aliases.clear();
        self.next_seq = self.next_seq.max(snapshot.sequence.saturating_add(1));
        let seq = self.alloc_seq();
        self.push_audit(
            seq,
            AuditSeverity::Info,
            HotplugEventKind::Restored,
            None,
            None,
            format!(
                "已从快照恢复 {} 个端口别名，开始重连对齐",
                self.aliases.len()
            ),
        );
        Ok(self.reconcile_internal(seq, None))
    }

    pub fn health_summary(&self) -> RegistryHealthSummary {
        let mut active_aliases = 0usize;
        let mut disconnected_aliases = 0usize;
        let mut pending_aliases = 0usize;
        let mut conflict_aliases = 0usize;
        let mut suspended_aliases = 0usize;
        let mut disabled_aliases = 0usize;

        for entry in self.aliases.values() {
            match entry.state {
                BindingState::Active => active_aliases += 1,
                BindingState::Disconnected => disconnected_aliases += 1,
                BindingState::PendingConfirm => pending_aliases += 1,
                BindingState::Conflict => conflict_aliases += 1,
                BindingState::Suspended => suspended_aliases += 1,
                BindingState::Disabled => disabled_aliases += 1,
            }
        }

        let connected_endpoints = self.endpoints.values().filter(|e| e.connected).count();
        let tracked = active_aliases + disconnected_aliases + pending_aliases + conflict_aliases;
        let health_bps = if tracked == 0 {
            10000
        } else {
            let penalty = conflict_aliases.saturating_mul(2500)
                + pending_aliases.saturating_mul(1000)
                + disconnected_aliases.saturating_mul(1500);
            let denom = tracked.saturating_mul(2500);
            let raw = 10000usize.saturating_sub(penalty.saturating_mul(10000) / denom.max(1));
            raw.min(10000) as u16
        };

        RegistryHealthSummary {
            total_aliases: self.aliases.len(),
            active_aliases,
            disconnected_aliases,
            pending_aliases,
            conflict_aliases,
            suspended_aliases,
            disabled_aliases,
            total_endpoints: self.endpoints.len(),
            connected_endpoints,
            audit_entries: self.audit_log.len(),
            health_bps,
        }
    }

    fn reconcile_internal(
        &mut self,
        seq: u64,
        trigger_endpoint_id: Option<&str>,
    ) -> RebindActionReport {
        let mut report = RebindActionReport {
            event_seq: seq,
            rebound_aliases: Vec::new(),
            pending_aliases: Vec::new(),
            disconnected_aliases: Vec::new(),
            conflict_aliases: Vec::new(),
            unmatched_endpoints: Vec::new(),
        };

        let alias_keys: Vec<String> = self.aliases.keys().cloned().collect();
        for alias_key in alias_keys {
            let decision = self.evaluate_alias_decision(&alias_key, trigger_endpoint_id);
            match decision {
                Some(RebindDecision::Rebound {
                    endpoint_id,
                    score,
                    strength,
                }) => {
                    let prev_ep = self
                        .aliases
                        .get(&alias_key)
                        .and_then(|e| e.active_endpoint_id.clone());
                    if let Some(prev_id) = prev_ep {
                        if prev_id != endpoint_id {
                            self.detach_reverse_index(&prev_id, &alias_key);
                        }
                    }
                    if let Some(ep) = self.endpoints.get(&endpoint_id).cloned() {
                        if let Some(entry) = self.aliases.get_mut(&alias_key) {
                            entry.active_endpoint_id = Some(endpoint_id.clone());
                            entry.bound_display_name = ep.display_name.clone();
                            entry.bound_port_index = ep.port_index;
                            entry.bound_fingerprint = ep.fingerprint();
                            entry.state = BindingState::Active;
                            entry.last_match_score = score;
                            entry.last_match_strength = Some(strength);
                            entry.reconnect_count = entry.reconnect_count.saturating_add(1);
                            entry.last_event_seq = seq;
                            entry.updated_seq = seq;
                        }
                        self.endpoint_to_aliases
                            .entry(endpoint_id.clone())
                            .or_default()
                            .insert(alias_key.clone());
                        report.rebound_aliases.push(alias_key.clone());
                        self.push_audit(
                            seq,
                            AuditSeverity::Info,
                            HotplugEventKind::RebindSucceeded,
                            Some(alias_key),
                            Some(endpoint_id),
                            format!("自动重连成功（{}，评分 {}）", strength.label_zh(), score),
                        );
                    }
                }
                Some(RebindDecision::PendingConfirmation { candidates }) => {
                    if let Some(entry) = self.aliases.get_mut(&alias_key) {
                        entry.state = BindingState::PendingConfirm;
                        if let Some(top) = candidates.first() {
                            entry.last_match_score = top.score;
                            entry.last_match_strength = Some(top.strength);
                        }
                        entry.last_event_seq = seq;
                        entry.updated_seq = seq;
                    }
                    report.pending_aliases.push(alias_key.clone());
                    self.push_audit(
                        seq,
                        AuditSeverity::Warning,
                        HotplugEventKind::RebindDeferred,
                        Some(alias_key),
                        candidates.first().map(|c| c.endpoint_id.clone()),
                        format!("发现 {} 个候选设备，等待人工确认重连", candidates.len()),
                    );
                }
                Some(RebindDecision::Conflict {
                    existing_endpoint_id,
                    incoming_endpoint_id,
                    reason,
                }) => {
                    if let Some(entry) = self.aliases.get_mut(&alias_key) {
                        entry.state = BindingState::Conflict;
                        entry.last_event_seq = seq;
                        entry.updated_seq = seq;
                    }
                    report.conflict_aliases.push(alias_key.clone());
                    self.push_audit(
                        seq,
                        AuditSeverity::Error,
                        HotplugEventKind::RebindFailed,
                        Some(alias_key),
                        Some(incoming_endpoint_id),
                        format!("{}（现有端点：{}）", reason, existing_endpoint_id),
                    );
                }
                Some(RebindDecision::NoMatch { .. }) | None => {}
            }
        }
        report
    }

    fn evaluate_alias_decision(
        &self,
        alias_key: &str,
        trigger_endpoint_id: Option<&str>,
    ) -> Option<RebindDecision> {
        let entry = self.aliases.get(alias_key)?;
        if entry.locked
            || matches!(
                entry.state,
                BindingState::Suspended | BindingState::Disabled
            )
            || entry.reconnect_policy == ReconnectPolicy::StrictManualOnly
        {
            return None;
        }

        let candidates = self.score_candidates_for_alias(alias_key).ok()?;
        let best = candidates.first()?;

        if entry.state == BindingState::Active {
            let current_ep_id = entry.active_endpoint_id.as_deref()?;
            let incoming_ep_id = trigger_endpoint_id?;
            if current_ep_id == incoming_ep_id {
                return None;
            }
            let incoming_score = candidates
                .iter()
                .find(|c| c.endpoint_id == incoming_ep_id)?;
            if incoming_score.score < self.config.min_auto_rebind_score {
                return None;
            }
            return match self.config.conflict_strategy {
                ConflictStrategy::KeepExisting => None,
                ConflictStrategy::PreferLatestConnect => Some(RebindDecision::Rebound {
                    endpoint_id: incoming_score.endpoint_id.clone(),
                    score: incoming_score.score,
                    strength: incoming_score.strength,
                }),
                ConflictStrategy::PreferHigherScore => {
                    if incoming_score.score > entry.last_match_score {
                        Some(RebindDecision::Rebound {
                            endpoint_id: incoming_score.endpoint_id.clone(),
                            score: incoming_score.score,
                            strength: incoming_score.strength,
                        })
                    } else {
                        None
                    }
                }
                ConflictStrategy::MarkConflict => Some(RebindDecision::Conflict {
                    existing_endpoint_id: current_ep_id.to_string(),
                    incoming_endpoint_id: incoming_score.endpoint_id.clone(),
                    reason: "多个匹配设备同时在线，存在绑定冲突".to_string(),
                }),
            };
        }

        if let Some(second) = candidates.get(1) {
            let gap = best.score.saturating_sub(second.score);
            if best.score >= self.config.min_prompt_score && gap < self.config.ambiguity_margin {
                return Some(RebindDecision::PendingConfirmation { candidates });
            }
        }

        match entry.reconnect_policy {
            ReconnectPolicy::AutoRebindExact => {
                if best.strength == MatchStrength::ExactUniqueId
                    || best.strength == MatchStrength::VendorProductSerial
                {
                    if best.score >= self.config.min_auto_rebind_score {
                        Some(RebindDecision::Rebound {
                            endpoint_id: best.endpoint_id.clone(),
                            score: best.score,
                            strength: best.strength,
                        })
                    } else {
                        Some(RebindDecision::NoMatch {
                            reason: "匹配评分低于自动重连阈值".to_string(),
                        })
                    }
                } else {
                    None
                }
            }
            ReconnectPolicy::AutoRebindStrong => {
                if best.score >= self.config.min_auto_rebind_score {
                    Some(RebindDecision::Rebound {
                        endpoint_id: best.endpoint_id.clone(),
                        score: best.score,
                        strength: best.strength,
                    })
                } else if entry.allow_fallback_to_fuzzy
                    && best.score >= self.config.min_prompt_score
                {
                    Some(RebindDecision::PendingConfirmation { candidates })
                } else {
                    Some(RebindDecision::NoMatch {
                        reason: "无满足强匹配阈值的候选设备".to_string(),
                    })
                }
            }
            ReconnectPolicy::PromptOnFuzzy => {
                if best.strength == MatchStrength::ExactUniqueId
                    || best.strength == MatchStrength::VendorProductSerial
                {
                    if best.score >= self.config.min_auto_rebind_score {
                        Some(RebindDecision::Rebound {
                            endpoint_id: best.endpoint_id.clone(),
                            score: best.score,
                            strength: best.strength,
                        })
                    } else {
                        Some(RebindDecision::PendingConfirmation { candidates })
                    }
                } else if best.score >= self.config.min_prompt_score {
                    Some(RebindDecision::PendingConfirmation { candidates })
                } else {
                    None
                }
            }
            ReconnectPolicy::StrictManualOnly => None,
        }
    }

    fn score_pair(
        &self,
        entry: &AliasBindingEntry,
        endpoint: &PhysicalMidiEndpoint,
    ) -> Option<CandidateScore> {
        let mut reasons = Vec::new();
        let fp = endpoint.fingerprint();

        let (strength, mut score) = if let (Some(a), Some(b)) = (
            entry.bound_identity.unique_os_id.as_deref(),
            endpoint.identity.unique_os_id.as_deref(),
        ) && !a.trim().is_empty()
            && a.trim() == b.trim()
        {
            reasons.push("系统唯一标识完全一致".to_string());
            (MatchStrength::ExactUniqueId, 960u16)
        } else if entry.bound_identity.vendor_id == endpoint.identity.vendor_id
            && entry.bound_identity.product_id == endpoint.identity.product_id
            && entry.bound_identity.has_serial()
            && entry.bound_identity.serial_number == endpoint.identity.serial_number
        {
            reasons.push("厂商、产品标识与序列号完全一致".to_string());
            (MatchStrength::VendorProductSerial, 860u16)
        } else if entry.bound_fingerprint.hardware_hash == fp.hardware_hash
            && entry.bound_port_index == endpoint.port_index
        {
            reasons.push("硬件指纹与端口索引一致".to_string());
            (MatchStrength::HardwareIdentityAndPort, 840u16)
        } else if entry.bound_fingerprint.hardware_hash == fp.hardware_hash
            && normalize_text(&entry.bound_display_name) == endpoint.normalized_name
        {
            reasons.push("硬件指纹与规范化端口名称一致".to_string());
            (MatchStrength::HardwareIdentityAndName, 700u16)
        } else if normalize_text(&entry.bound_display_name) == endpoint.normalized_name
            && entry.preferred_transport == Some(endpoint.transport)
        {
            reasons.push("规范化端口名称与传输总线一致".to_string());
            (MatchStrength::NormalizedNameAndBus, 520u16)
        } else {
            let sim = token_overlap_bps(
                &normalize_text(&entry.bound_display_name),
                &endpoint.normalized_name,
            );
            if sim >= 5000 {
                reasons.push(format!("端口名称词元相似度 {} bps", sim));
                (
                    MatchStrength::FuzzyNameOnly,
                    300u16.saturating_add((sim / 50) as u16),
                )
            } else {
                return None;
            }
        };

        if self.config.prefer_same_port_index && entry.bound_port_index == endpoint.port_index {
            score = score.saturating_add(40);
            reasons.push("端口索引未变化".to_string());
        }
        if self.config.prefer_same_transport
            && entry.preferred_transport == Some(endpoint.transport)
        {
            score = score.saturating_add(25);
            reasons.push("传输总线类型一致".to_string());
        }
        if self.config.prefer_same_topology
            && let (Some(a), Some(b)) = (
                entry.bound_identity.usb_topology_path.as_deref(),
                endpoint.identity.usb_topology_path.as_deref(),
            )
            && !a.trim().is_empty()
            && a.trim() == b.trim()
        {
            score = score.saturating_add(35);
            reasons.push("USB 物理拓扑路径一致".to_string());
        }

        Some(CandidateScore {
            endpoint_id: endpoint.endpoint_id.clone(),
            score: score.min(1000),
            strength,
            reasons,
        })
    }

    fn detach_reverse_index(&mut self, endpoint_id: &str, alias_key: &str) {
        let should_remove = if let Some(set) = self.endpoint_to_aliases.get_mut(endpoint_id) {
            set.remove(alias_key);
            set.is_empty()
        } else {
            false
        };
        if should_remove {
            self.endpoint_to_aliases.remove(endpoint_id);
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let current = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        current
    }

    fn push_audit(
        &mut self,
        seq: u64,
        severity: AuditSeverity,
        kind: HotplugEventKind,
        alias: Option<String>,
        endpoint_id: Option<String>,
        detail: String,
    ) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(HotplugAuditEntry {
            seq,
            severity,
            kind,
            alias,
            endpoint_id,
            detail,
        });
    }
}

pub fn validate_alias_name(alias: &str) -> Result<String, HotplugBindError> {
    let trimmed = alias.trim();
    if trimmed.is_empty() {
        return Err(HotplugBindError::InvalidAlias {
            alias: alias.to_string(),
            reason: "别名不能为空".to_string(),
        });
    }
    if trimmed.len() > 64 {
        return Err(HotplugBindError::InvalidAlias {
            alias: trimmed.to_string(),
            reason: "别名长度不能超过 64 字节".to_string(),
        });
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(HotplugBindError::InvalidAlias {
            alias: trimmed.to_string(),
            reason: "别名不能包含空白或控制字符".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = false;
    for ch in input.trim().chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            prev_space = false;
        } else if !prev_space && !out.is_empty() {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn token_overlap_bps(a: &str, b: &str) -> u32 {
    let tokens_a: BTreeSet<&str> = a.split_whitespace().collect();
    let tokens_b: BTreeSet<&str> = b.split_whitespace().collect();
    if tokens_a.is_empty() || tokens_b.is_empty() {
        return 0;
    }
    let inter = tokens_a.intersection(&tokens_b).count();
    let union = tokens_a.union(&tokens_b).count();
    if union == 0 {
        return 0;
    }
    ((inter * 10000) / union) as u32
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }

    fn write_str(&mut self, s: &str) {
        self.write_usize(s.len());
        self.write_bytes(s.as_bytes());
    }

    fn write_str_opt(&mut self, s: Option<&str>) {
        match s {
            Some(val) => {
                self.write_u8(1);
                self.write_str(val);
            }
            None => self.write_u8(0),
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
