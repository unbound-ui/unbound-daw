use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DevicePortId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MappingId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LearnSessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, BypassError> {
        if channel > 15 {
            return Err(BypassError::InvalidMidiChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiCcNumber(u8);

impl MidiCcNumber {
    pub fn new(cc: u8) -> Result<Self, BypassError> {
        if cc > 127 {
            return Err(BypassError::InvalidCcNumber { cc });
        }
        Ok(Self(cc))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn is_system_reserved(self) -> bool {
        self.0 >= 120
    }

    pub fn is_bank_select(self) -> bool {
        self.0 == 0 || self.0 == 32
    }

    pub fn is_data_entry(self) -> bool {
        matches!(self.0, 6 | 38 | 96..=101)
    }

    pub fn is_all_notes_off_group(self) -> bool {
        self.0 >= 120
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiCcKey {
    pub port: DevicePortId,
    pub channel: MidiChannel,
    pub cc: MidiCcNumber,
    pub is_14bit: bool,
}

impl MidiCcKey {
    pub fn new(
        port: DevicePortId,
        channel: MidiChannel,
        cc: MidiCcNumber,
        is_14bit: bool,
    ) -> Result<Self, BypassError> {
        if is_14bit && cc.value() > 31 {
            return Err(BypassError::InvalidHighResCc { cc: cc.value() });
        }
        Ok(Self {
            port,
            channel,
            cc,
            is_14bit,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassScope {
    Instance,
    TrackAllPlugins,
    SlotGroup,
    GlobalHostBypass,
}

impl BypassScope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Instance => "单插件实例",
            Self::TrackAllPlugins => "整轨全部插件",
            Self::SlotGroup => "插槽分组",
            Self::GlobalHostBypass => "宿主全局旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassTarget {
    PluginInstance(PluginInstanceId),
    Track(TrackId),
    Group(u32),
    GlobalHost,
}

impl BypassTarget {
    pub fn default_scope(self) -> BypassScope {
        match self {
            Self::PluginInstance(_) => BypassScope::Instance,
            Self::Track(_) => BypassScope::TrackAllPlugins,
            Self::Group(_) => BypassScope::SlotGroup,
            Self::GlobalHost => BypassScope::GlobalHostBypass,
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::PluginInstance(id) => format!("插件实例({})", id.0),
            Self::Track(id) => format!("轨道({})", id.0),
            Self::Group(id) => format!("分组({})", id),
            Self::GlobalHost => "宿主全局".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassTriggerMode {
    Momentary {
        active_high: bool,
        threshold: u8,
    },
    Toggle {
        trigger_threshold: u8,
        require_release: bool,
        release_threshold: u8,
    },
    LatchValueRange {
        enter_min: u8,
        enter_max: u8,
        exit_min: u8,
        exit_max: u8,
    },
    RelativeEncoder {
        positive_bypasses: bool,
        deadzone: u8,
    },
}

impl BypassTriggerMode {
    pub fn validate(self) -> Result<(), BypassError> {
        match self {
            Self::Momentary { threshold, .. } => {
                if threshold == 0 || threshold > 127 {
                    return Err(BypassError::InvalidThreshold { value: threshold });
                }
            }
            Self::Toggle {
                trigger_threshold,
                require_release,
                release_threshold,
            } => {
                if trigger_threshold == 0 || trigger_threshold > 127 {
                    return Err(BypassError::InvalidThreshold {
                        value: trigger_threshold,
                    });
                }
                if require_release && release_threshold >= trigger_threshold {
                    return Err(BypassError::InvalidRange {
                        reason_zh: format!(
                            "切换释放阈值({})必须小于触发阈值({})",
                            release_threshold, trigger_threshold
                        ),
                    });
                }
            }
            Self::LatchValueRange {
                enter_min,
                enter_max,
                exit_min,
                exit_max,
            } => {
                if enter_min > enter_max || enter_max > 127 {
                    return Err(BypassError::InvalidRange {
                        reason_zh: format!("进入区间[{}..={}]无效", enter_min, enter_max),
                    });
                }
                if exit_min > exit_max || exit_max > 127 {
                    return Err(BypassError::InvalidRange {
                        reason_zh: format!("退出区间[{}..={}]无效", exit_min, exit_max),
                    });
                }
                let overlaps = enter_min <= exit_max && exit_min <= enter_max;
                if overlaps {
                    return Err(BypassError::InvalidRange {
                        reason_zh: "锁存进入区间与退出区间不能重叠".to_string(),
                    });
                }
            }
            Self::RelativeEncoder { deadzone, .. } => {
                if deadzone > 32 {
                    return Err(BypassError::InvalidDeadzone { deadzone });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassPolarity {
    Normal,
    Inverted,
}

impl BypassPolarity {
    pub fn apply(self, state: BypassState) -> BypassState {
        match self {
            Self::Normal => state,
            Self::Inverted => state.inverted(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassState {
    Active,
    Bypassed,
}

impl BypassState {
    pub fn inverted(self) -> Self {
        match self {
            Self::Active => Self::Bypassed,
            Self::Bypassed => Self::Active,
        }
    }

    pub fn is_bypassed(self) -> bool {
        matches!(self, Self::Bypassed)
    }

    pub fn feedback_u7(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Bypassed => 127,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "生效中",
            Self::Bypassed => "已旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassOverrideSource {
    UserManual,
    MidiCcHost,
    Automation,
    SceneRecall,
    SafetyFallback,
}

impl BypassOverrideSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserManual => "手动操作",
            Self::MidiCcHost => "MIDI控制映射",
            Self::Automation => "自动化曲线",
            Self::SceneRecall => "场景召回",
            Self::SafetyFallback => "安全回退",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassConflictPolicy {
    RejectDuplicate,
    ReplaceExisting,
    AllowFanOut,
    PriorityOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnMode {
    SingleShot,
    ContinuousReplace,
    MultiTargetBatch,
    VerifyExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LearnFilterRules {
    pub allowed_port: Option<DevicePortId>,
    pub allowed_channel: Option<MidiChannel>,
    pub ignore_all_notes_off_group: bool,
    pub ignore_bank_select: bool,
    pub ignore_data_entry: bool,
    pub min_delta: u8,
    pub min_events: u32,
}

impl Default for LearnFilterRules {
    fn default() -> Self {
        Self {
            allowed_port: None,
            allowed_channel: None,
            ignore_all_notes_off_group: true,
            ignore_bank_select: true,
            ignore_data_entry: true,
            min_delta: 0,
            min_events: 1,
        }
    }
}

impl LearnFilterRules {
    pub fn validate(self) -> Result<(), BypassError> {
        if self.min_events == 0 {
            return Err(BypassError::InvalidRange {
                reason_zh: "学习最小事件数必须大于0".to_string(),
            });
        }
        if self.min_delta > 127 {
            return Err(BypassError::InvalidThreshold {
                value: self.min_delta,
            });
        }
        Ok(())
    }

    pub fn matches_event(self, event: &MidiCcEvent) -> bool {
        if let Some(port) = self.allowed_port
            && event.port != port
        {
            return false;
        }
        if let Some(ch) = self.allowed_channel
            && event.channel != ch
        {
            return false;
        }
        if self.ignore_all_notes_off_group && event.cc.is_all_notes_off_group() {
            return false;
        }
        if self.ignore_bank_select && event.cc.is_bank_select() {
            return false;
        }
        if self.ignore_data_entry && event.cc.is_data_entry() {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnSessionState {
    Armed,
    Capturing,
    CandidateReady,
    Committed,
    Cancelled,
    TimedOut,
}

impl LearnSessionState {
    pub fn is_open(self) -> bool {
        matches!(self, Self::Armed | Self::Capturing | Self::CandidateReady)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Armed => "已布防",
            Self::Capturing => "采集中",
            Self::CandidateReady => "候选就绪",
            Self::Committed => "已提交",
            Self::Cancelled => "已取消",
            Self::TimedOut => "已超时",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BypassError {
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc: u8,
    },
    InvalidHighResCc {
        cc: u8,
    },
    InvalidThreshold {
        value: u8,
    },
    InvalidDeadzone {
        deadzone: u8,
    },
    InvalidRange {
        reason_zh: String,
    },
    EmptyLabel,
    ReservedSystemCc {
        cc: u8,
    },
    DuplicateBinding {
        existing_id: MappingId,
    },
    MappingNotFound {
        id: MappingId,
    },
    TargetNotFound {
        target_label: String,
    },
    TargetAlreadyExists {
        target_label: String,
    },
    TargetLocked {
        target_label: String,
    },
    MappingLocked {
        id: MappingId,
    },
    LearnSessionAlreadyActive {
        id: LearnSessionId,
    },
    NoActiveLearnSession,
    InvalidLearnState {
        expected: &'static str,
        actual: &'static str,
    },
    CandidateNotFound,
    CapacityExceeded {
        resource_zh: &'static str,
        limit: usize,
    },
    TimestampRegression {
        previous_us: u64,
        incoming_us: u64,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SnapshotVersionUnsupported {
        version: u32,
    },
    NoRollbackSnapshot,
    InvalidConfig {
        reason_zh: String,
    },
}

impl BypassError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiChannel { channel } => {
                format!("MIDI 通道 {} 越界，合法范围为 0..=15", channel)
            }
            Self::InvalidCcNumber { cc } => {
                format!("MIDI CC 编号 {} 越界，合法范围为 0..=127", cc)
            }
            Self::InvalidHighResCc { cc } => {
                format!("14 位高精度 CC 主编号 {} 越界，合法范围为 0..=31", cc)
            }
            Self::InvalidThreshold { value } => {
                format!("阈值 {} 无效，合法范围为 1..=127", value)
            }
            Self::InvalidDeadzone { deadzone } => {
                format!("相对编码器死区 {} 越界，合法范围为 0..=32", deadzone)
            }
            Self::InvalidRange { reason_zh } => format!("参数区间无效：{}", reason_zh),
            Self::EmptyLabel => "映射或会话标签不能为空".to_string(),
            Self::ReservedSystemCc { cc } => {
                format!(
                    "CC {} 属于系统保留控制编号(120..=127)，当前策略禁止映射",
                    cc
                )
            }
            Self::DuplicateBinding { existing_id } => {
                format!("检测到重复 MIDI CC 绑定，已存在映射编号 {}", existing_id.0)
            }
            Self::MappingNotFound { id } => format!("未找到编号为 {} 的旁路映射", id.0),
            Self::TargetNotFound { target_label } => {
                format!("未找到已注册的旁路目标：{}", target_label)
            }
            Self::TargetAlreadyExists { target_label } => {
                format!("旁路目标已存在：{}", target_label)
            }
            Self::TargetLocked { target_label } => {
                format!("旁路目标 {} 已锁定，拒绝状态变更", target_label)
            }
            Self::MappingLocked { id } => format!("旁路映射 {} 已锁定，拒绝修改或删除", id.0),
            Self::LearnSessionAlreadyActive { id } => {
                format!("已有活动学习会话(编号 {})，请先提交或取消", id.0)
            }
            Self::NoActiveLearnSession => "当前没有活动的 MIDI 学习会话".to_string(),
            Self::InvalidLearnState { expected, actual } => {
                format!("学习会话状态非法：期望{}，实际为{}", expected, actual)
            }
            Self::CandidateNotFound => "未找到符合条件的 MIDI CC 学习候选".to_string(),
            Self::CapacityExceeded { resource_zh, limit } => {
                format!("{}数量已达上限({})", resource_zh, limit)
            }
            Self::TimestampRegression {
                previous_us,
                incoming_us,
            } => format!(
                "事件时间戳回退：上次 {}us，本次 {}us",
                previous_us, incoming_us
            ),
            Self::SnapshotChecksumMismatch { expected, actual } => format!(
                "快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::SnapshotVersionUnsupported { version } => {
                format!("不支持的快照版本号：{}", version)
            }
            Self::NoRollbackSnapshot => "当前没有可用于回滚的历史快照".to_string(),
            Self::InvalidConfig { reason_zh } => format!("注册表配置无效：{}", reason_zh),
        }
    }
}

impl fmt::Display for BypassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcEvent {
    pub port: DevicePortId,
    pub channel: MidiChannel,
    pub cc: MidiCcNumber,
    pub value_u7: u8,
    pub value_u14: Option<u16>,
    pub timestamp_us: u64,
}

impl MidiCcEvent {
    pub fn new_u7(
        port: DevicePortId,
        channel: MidiChannel,
        cc: MidiCcNumber,
        value: u8,
        timestamp_us: u64,
    ) -> Result<Self, BypassError> {
        if value > 127 {
            return Err(BypassError::InvalidRange {
                reason_zh: format!("CC 7 位值 {} 越界，合法范围为 0..=127", value),
            });
        }
        Ok(Self {
            port,
            channel,
            cc,
            value_u7: value,
            value_u14: None,
            timestamp_us,
        })
    }

    pub fn new_u14(
        port: DevicePortId,
        channel: MidiChannel,
        cc: MidiCcNumber,
        value_u14: u16,
        timestamp_us: u64,
    ) -> Result<Self, BypassError> {
        if cc.value() > 31 {
            return Err(BypassError::InvalidHighResCc { cc: cc.value() });
        }
        if value_u14 > 16383 {
            return Err(BypassError::InvalidRange {
                reason_zh: format!("CC 14 位值 {} 越界，合法范围为 0..=16383", value_u14),
            });
        }
        Ok(Self {
            port,
            channel,
            cc,
            value_u7: (value_u14 >> 7) as u8,
            value_u14: Some(value_u14),
            timestamp_us,
        })
    }

    pub fn key(self) -> MidiCcKey {
        MidiCcKey {
            port: self.port,
            channel: self.channel,
            cc: self.cc,
            is_14bit: self.value_u14.is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcBypassMappingSpec {
    pub label: String,
    pub key: MidiCcKey,
    pub target: BypassTarget,
    pub scope: BypassScope,
    pub trigger_mode: BypassTriggerMode,
    pub polarity: BypassPolarity,
    pub priority: u16,
    pub consume_midi: bool,
    pub echo_feedback: bool,
    pub debounce_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcBypassMapping {
    pub id: MappingId,
    pub label: String,
    pub key: MidiCcKey,
    pub target: BypassTarget,
    pub scope: BypassScope,
    pub trigger_mode: BypassTriggerMode,
    pub polarity: BypassPolarity,
    pub priority: u16,
    pub enabled: bool,
    pub locked: bool,
    pub consume_midi: bool,
    pub echo_feedback: bool,
    pub debounce_ms: u32,
    pub created_at_us: u64,
    pub updated_at_us: u64,
    pub last_triggered_us: Option<u64>,
    pub trigger_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeTargetState {
    pub target: BypassTarget,
    pub state: BypassState,
    pub source: BypassOverrideSource,
    pub locked: bool,
    pub last_changed_us: u64,
    pub last_cc_value: Option<u8>,
    pub transition_count: u64,
    pub toggle_armed: bool,
    pub host_bypass_latency_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LearnCandidate {
    pub key: MidiCcKey,
    pub first_seen_us: u64,
    pub last_seen_us: u64,
    pub event_count: u32,
    pub min_value: u8,
    pub max_value: u8,
    pub last_value: u8,
}

impl LearnCandidate {
    pub fn delta(self) -> u8 {
        self.max_value.saturating_sub(self.min_value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnSessionRequest {
    pub label: String,
    pub target: BypassTarget,
    pub scope: BypassScope,
    pub mode: LearnMode,
    pub filter: LearnFilterRules,
    pub trigger_mode: BypassTriggerMode,
    pub polarity: BypassPolarity,
    pub timeout_us: u64,
    pub priority: u16,
    pub consume_midi: bool,
    pub echo_feedback: bool,
    pub debounce_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnSession {
    pub id: LearnSessionId,
    pub label: String,
    pub target: BypassTarget,
    pub scope: BypassScope,
    pub mode: LearnMode,
    pub filter: LearnFilterRules,
    pub trigger_mode: BypassTriggerMode,
    pub polarity: BypassPolarity,
    pub started_at_us: u64,
    pub timeout_us: u64,
    pub state: LearnSessionState,
    pub candidates: BTreeMap<MidiCcKey, LearnCandidate>,
    pub selected_key: Option<MidiCcKey>,
    pub committed_mapping_id: Option<MappingId>,
    pub priority: u16,
    pub consume_midi: bool,
    pub echo_feedback: bool,
    pub debounce_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassDispatchAction {
    pub mapping_id: MappingId,
    pub target: BypassTarget,
    pub previous_state: BypassState,
    pub next_state: BypassState,
    pub changed: bool,
    pub consumed_midi: bool,
    pub echo_feedback_value: Option<u8>,
    pub reason_zh: String,
    pub timestamp_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassDispatchResult {
    pub intercepted_by_learn: bool,
    pub learn_session_state: Option<LearnSessionState>,
    pub actions: Vec<BypassDispatchAction>,
    pub ignored: Vec<(MappingId, String)>,
    pub passthrough_midi: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackFrame {
    pub port: DevicePortId,
    pub channel: MidiChannel,
    pub cc: MidiCcNumber,
    pub value: u8,
    pub target: BypassTarget,
    pub state: BypassState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_us: u64,
    pub kind: String,
    pub detail_zh: String,
    pub mapping_id: Option<MappingId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryConfig {
    pub max_mappings: usize,
    pub max_targets: usize,
    pub max_audit_entries: usize,
    pub conflict_policy: BypassConflictPolicy,
    pub default_timeout_us: u64,
    pub default_debounce_ms: u32,
    pub block_reserved_system_ccs: bool,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        Self {
            max_mappings: 512,
            max_targets: 512,
            max_audit_entries: 1024,
            conflict_policy: BypassConflictPolicy::RejectDuplicate,
            default_timeout_us: 15_000_000,
            default_debounce_ms: 20,
            block_reserved_system_ccs: true,
        }
    }
}

impl RegistryConfig {
    pub fn validate(&self) -> Result<(), BypassError> {
        if self.max_mappings == 0 || self.max_targets == 0 {
            return Err(BypassError::InvalidConfig {
                reason_zh: "映射上限与目标上限均必须大于0".to_string(),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(BypassError::InvalidConfig {
                reason_zh: "审计日志上限必须大于0".to_string(),
            });
        }
        if self.default_timeout_us == 0 {
            return Err(BypassError::InvalidConfig {
                reason_zh: "默认学习超时时间必须大于0微秒".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub version: u32,
    pub checksum: u64,
    pub next_mapping_id: u64,
    pub next_session_id: u64,
    pub config: RegistryConfig,
    pub mappings: BTreeMap<MappingId, CcBypassMapping>,
    pub target_states: BTreeMap<BypassTarget, RuntimeTargetState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub total_mappings: usize,
    pub enabled_mappings: usize,
    pub locked_mappings: usize,
    pub total_targets: usize,
    pub bypassed_targets: usize,
    pub active_targets: usize,
    pub duplicate_key_groups: usize,
    pub orphan_mappings: usize,
    pub reserved_cc_mappings: usize,
    pub health_score_bps: u32,
    pub checksum: u64,
    pub summary_zh: String,
}

fn snapshot_version() -> u32 {
    1
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_registry_checksum(
    config: &RegistryConfig,
    next_mapping_id: u64,
    next_session_id: u64,
    mappings: &BTreeMap<MappingId, CcBypassMapping>,
    target_states: &BTreeMap<BypassTarget, RuntimeTargetState>,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut h, &snapshot_version().to_le_bytes());
    fnv1a_update(&mut h, &(config.max_mappings as u64).to_le_bytes());
    fnv1a_update(&mut h, &(config.max_targets as u64).to_le_bytes());
    fnv1a_update(&mut h, &(config.max_audit_entries as u64).to_le_bytes());
    fnv1a_update(&mut h, &config.default_timeout_us.to_le_bytes());
    fnv1a_update(&mut h, &config.default_debounce_ms.to_le_bytes());
    fnv1a_update(&mut h, &[u8::from(config.block_reserved_system_ccs)]);
    let conflict_tag: u8 = match config.conflict_policy {
        BypassConflictPolicy::RejectDuplicate => 0,
        BypassConflictPolicy::ReplaceExisting => 1,
        BypassConflictPolicy::AllowFanOut => 2,
        BypassConflictPolicy::PriorityOverride => 3,
    };
    fnv1a_update(&mut h, &[conflict_tag]);
    fnv1a_update(&mut h, &next_mapping_id.to_le_bytes());
    fnv1a_update(&mut h, &next_session_id.to_le_bytes());

    for (id, m) in mappings {
        fnv1a_update(&mut h, &id.0.to_le_bytes());
        fnv1a_update(&mut h, m.label.as_bytes());
        fnv1a_update(&mut h, &m.key.port.0.to_le_bytes());
        fnv1a_update(&mut h, &[m.key.channel.value(), m.key.cc.value()]);
        fnv1a_update(&mut h, &[u8::from(m.key.is_14bit)]);
        fnv1a_update(&mut h, &m.priority.to_le_bytes());
        fnv1a_update(
            &mut h,
            &[
                u8::from(m.enabled),
                u8::from(m.locked),
                u8::from(m.consume_midi),
                u8::from(m.echo_feedback),
            ],
        );
        fnv1a_update(&mut h, &m.debounce_ms.to_le_bytes());
        fnv1a_update(&mut h, &m.created_at_us.to_le_bytes());
        fnv1a_update(&mut h, &m.updated_at_us.to_le_bytes());
    }

    for (target, st) in target_states {
        let target_tag: u8 = match target {
            BypassTarget::PluginInstance(id) => {
                fnv1a_update(&mut h, &id.0.to_le_bytes());
                1
            }
            BypassTarget::Track(id) => {
                fnv1a_update(&mut h, &id.0.to_le_bytes());
                2
            }
            BypassTarget::Group(id) => {
                fnv1a_update(&mut h, &id.to_le_bytes());
                3
            }
            BypassTarget::GlobalHost => 4,
        };
        fnv1a_update(
            &mut h,
            &[
                target_tag,
                u8::from(st.state.is_bypassed()),
                u8::from(st.locked),
                u8::from(st.toggle_armed),
            ],
        );
        fnv1a_update(&mut h, &st.last_changed_us.to_le_bytes());
        fnv1a_update(&mut h, &st.transition_count.to_le_bytes());
        fnv1a_update(&mut h, &st.host_bypass_latency_samples.to_le_bytes());
    }

    h
}

pub struct HostBypassLearnMapRegistry {
    config: RegistryConfig,
    next_mapping_id: u64,
    next_session_id: u64,
    next_audit_seq: u64,
    last_timestamp_us: u64,
    mappings: BTreeMap<MappingId, CcBypassMapping>,
    key_index: BTreeMap<MidiCcKey, BTreeSet<MappingId>>,
    target_index: BTreeMap<BypassTarget, BTreeSet<MappingId>>,
    target_states: BTreeMap<BypassTarget, RuntimeTargetState>,
    active_learn: Option<LearnSession>,
    audit_log: Vec<AuditEntry>,
    rollback_snapshot: Option<RegistrySnapshot>,
}

impl HostBypassLearnMapRegistry {
    pub fn new(config: RegistryConfig) -> Result<Self, BypassError> {
        config.validate()?;
        Ok(Self {
            config,
            next_mapping_id: 1,
            next_session_id: 1,
            next_audit_seq: 1,
            last_timestamp_us: 0,
            mappings: BTreeMap::new(),
            key_index: BTreeMap::new(),
            target_index: BTreeMap::new(),
            target_states: BTreeMap::new(),
            active_learn: None,
            audit_log: Vec::new(),
            rollback_snapshot: None,
        })
    }

    pub fn config(&self) -> &RegistryConfig {
        &self.config
    }

    pub fn active_learn_session(&self) -> Option<&LearnSession> {
        self.active_learn.as_ref()
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn register_target(
        &mut self,
        target: BypassTarget,
        initial_state: BypassState,
        host_bypass_latency_samples: u32,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        if self.target_states.contains_key(&target) {
            return Err(BypassError::TargetAlreadyExists {
                target_label: target.label_zh(),
            });
        }
        if self.target_states.len() >= self.config.max_targets {
            return Err(BypassError::CapacityExceeded {
                resource_zh: "旁路目标",
                limit: self.config.max_targets,
            });
        }
        let runtime = RuntimeTargetState {
            target,
            state: initial_state,
            source: BypassOverrideSource::UserManual,
            locked: false,
            last_changed_us: timestamp_us,
            last_cc_value: None,
            transition_count: 0,
            toggle_armed: true,
            host_bypass_latency_samples,
        };
        self.target_states.insert(target, runtime);
        self.record_audit(
            timestamp_us,
            "register_target",
            format!(
                "注册旁路目标 {}，初始状态：{}",
                target.label_zh(),
                initial_state.label_zh()
            ),
            None,
        );
        Ok(())
    }

    pub fn get_target_state(&self, target: BypassTarget) -> Option<&RuntimeTargetState> {
        self.target_states.get(&target)
    }

    pub fn set_target_locked(
        &mut self,
        target: BypassTarget,
        locked: bool,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        let entry =
            self.target_states
                .get_mut(&target)
                .ok_or_else(|| BypassError::TargetNotFound {
                    target_label: target.label_zh(),
                })?;
        entry.locked = locked;
        self.record_audit(
            timestamp_us,
            "target_lock",
            format!(
                "目标 {} 锁定状态更新为 {}",
                target.label_zh(),
                if locked { "锁定" } else { "解锁" }
            ),
            None,
        );
        Ok(())
    }

    pub fn set_target_state_manual(
        &mut self,
        target: BypassTarget,
        state: BypassState,
        source: BypassOverrideSource,
        timestamp_us: u64,
    ) -> Result<bool, BypassError> {
        let entry =
            self.target_states
                .get_mut(&target)
                .ok_or_else(|| BypassError::TargetNotFound {
                    target_label: target.label_zh(),
                })?;
        if entry.locked && source != BypassOverrideSource::SafetyFallback {
            return Err(BypassError::TargetLocked {
                target_label: target.label_zh(),
            });
        }
        let changed = entry.state != state;
        entry.state = state;
        entry.source = source;
        entry.last_changed_us = timestamp_us;
        if changed {
            entry.transition_count = entry.transition_count.saturating_add(1);
        }
        self.record_audit(
            timestamp_us,
            "manual_override",
            format!(
                "目标 {} 状态设为 {}（来源：{}）",
                target.label_zh(),
                state.label_zh(),
                source.label_zh()
            ),
            None,
        );
        Ok(changed)
    }

    pub fn add_mapping(
        &mut self,
        spec: CcBypassMappingSpec,
        timestamp_us: u64,
    ) -> Result<MappingId, BypassError> {
        self.validate_spec(&spec)?;
        if !self.target_states.contains_key(&spec.target) {
            return Err(BypassError::TargetNotFound {
                target_label: spec.target.label_zh(),
            });
        }
        let existing_ids = self.key_index.get(&spec.key).cloned().unwrap_or_default();
        if !existing_ids.is_empty() {
            match self.config.conflict_policy {
                BypassConflictPolicy::RejectDuplicate => {
                    if let Some(first_id) = existing_ids.iter().next().copied() {
                        return Err(BypassError::DuplicateBinding {
                            existing_id: first_id,
                        });
                    }
                }
                BypassConflictPolicy::ReplaceExisting => {
                    for id in &existing_ids {
                        if let Some(m) = self.mappings.get(id)
                            && m.locked
                        {
                            return Err(BypassError::MappingLocked { id: *id });
                        }
                    }
                    self.capture_rollback();
                    for id in existing_ids {
                        self.remove_mapping_internal(id);
                    }
                }
                BypassConflictPolicy::AllowFanOut | BypassConflictPolicy::PriorityOverride => {
                    self.capture_rollback();
                }
            }
        } else {
            self.capture_rollback();
        }
        if self.mappings.len() >= self.config.max_mappings {
            return Err(BypassError::CapacityExceeded {
                resource_zh: "旁路映射",
                limit: self.config.max_mappings,
            });
        }
        let id = MappingId(self.next_mapping_id);
        self.next_mapping_id = self.next_mapping_id.saturating_add(1);
        let mapping = CcBypassMapping {
            id,
            label: spec.label.trim().to_string(),
            key: spec.key,
            target: spec.target,
            scope: spec.scope,
            trigger_mode: spec.trigger_mode,
            polarity: spec.polarity,
            priority: spec.priority,
            enabled: true,
            locked: false,
            consume_midi: spec.consume_midi,
            echo_feedback: spec.echo_feedback,
            debounce_ms: spec.debounce_ms,
            created_at_us: timestamp_us,
            updated_at_us: timestamp_us,
            last_triggered_us: None,
            trigger_count: 0,
        };
        self.key_index.entry(mapping.key).or_default().insert(id);
        self.target_index
            .entry(mapping.target)
            .or_default()
            .insert(id);
        self.mappings.insert(id, mapping);
        self.record_audit(
            timestamp_us,
            "add_mapping",
            format!(
                "新增映射 {} -> {} (CC {})",
                id.0,
                spec.target.label_zh(),
                spec.key.cc.value()
            ),
            Some(id),
        );
        Ok(id)
    }

    pub fn get_mapping(&self, id: MappingId) -> Option<&CcBypassMapping> {
        self.mappings.get(&id)
    }

    pub fn list_mappings(&self) -> Vec<&CcBypassMapping> {
        self.mappings.values().collect()
    }

    pub fn find_by_key(&self, key: MidiCcKey) -> Vec<&CcBypassMapping> {
        self.key_index
            .get(&key)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter_map(|id| self.mappings.get(id))
            .collect()
    }

    pub fn find_by_target(&self, target: BypassTarget) -> Vec<&CcBypassMapping> {
        self.target_index
            .get(&target)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter_map(|id| self.mappings.get(id))
            .collect()
    }

    pub fn set_mapping_enabled(
        &mut self,
        id: MappingId,
        enabled: bool,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        let m = self
            .mappings
            .get(&id)
            .ok_or(BypassError::MappingNotFound { id })?;
        if m.locked {
            return Err(BypassError::MappingLocked { id });
        }
        self.capture_rollback();
        if let Some(mut_m) = self.mappings.get_mut(&id) {
            mut_m.enabled = enabled;
            mut_m.updated_at_us = timestamp_us;
        }
        self.record_audit(
            timestamp_us,
            "mapping_enabled",
            format!(
                "映射 {} 状态更新为 {}",
                id.0,
                if enabled { "启用" } else { "停用" }
            ),
            Some(id),
        );
        Ok(())
    }

    pub fn set_mapping_locked(
        &mut self,
        id: MappingId,
        locked: bool,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        let m = self
            .mappings
            .get_mut(&id)
            .ok_or(BypassError::MappingNotFound { id })?;
        m.locked = locked;
        m.updated_at_us = timestamp_us;
        self.record_audit(
            timestamp_us,
            "mapping_lock",
            format!(
                "映射 {} 锁定状态更新为 {}",
                id.0,
                if locked { "锁定" } else { "解锁" }
            ),
            Some(id),
        );
        Ok(())
    }

    pub fn remove_mapping(
        &mut self,
        id: MappingId,
        timestamp_us: u64,
    ) -> Result<CcBypassMapping, BypassError> {
        let existing = self
            .mappings
            .get(&id)
            .ok_or(BypassError::MappingNotFound { id })?;
        if existing.locked {
            return Err(BypassError::MappingLocked { id });
        }
        self.capture_rollback();
        let removed = self
            .remove_mapping_internal(id)
            .ok_or(BypassError::MappingNotFound { id })?;
        self.record_audit(
            timestamp_us,
            "remove_mapping",
            format!("删除映射 {}", id.0),
            Some(id),
        );
        Ok(removed)
    }

    pub fn begin_learn(
        &mut self,
        req: LearnSessionRequest,
        timestamp_us: u64,
    ) -> Result<LearnSessionId, BypassError> {
        if let Some(session) = &self.active_learn
            && session.state.is_open()
        {
            return Err(BypassError::LearnSessionAlreadyActive { id: session.id });
        }
        if req.label.trim().is_empty() {
            return Err(BypassError::EmptyLabel);
        }
        if !self.target_states.contains_key(&req.target) {
            return Err(BypassError::TargetNotFound {
                target_label: req.target.label_zh(),
            });
        }
        req.filter.validate()?;
        req.trigger_mode.validate()?;
        let timeout_us = if req.timeout_us == 0 {
            self.config.default_timeout_us
        } else {
            req.timeout_us
        };
        let id = LearnSessionId(self.next_session_id);
        self.next_session_id = self.next_session_id.saturating_add(1);
        let session = LearnSession {
            id,
            label: req.label.trim().to_string(),
            target: req.target,
            scope: req.scope,
            mode: req.mode,
            filter: req.filter,
            trigger_mode: req.trigger_mode,
            polarity: req.polarity,
            started_at_us: timestamp_us,
            timeout_us,
            state: LearnSessionState::Armed,
            candidates: BTreeMap::new(),
            selected_key: None,
            committed_mapping_id: None,
            priority: req.priority,
            consume_midi: req.consume_midi,
            echo_feedback: req.echo_feedback,
            debounce_ms: req.debounce_ms,
        };
        self.active_learn = Some(session);
        self.record_audit(
            timestamp_us,
            "learn_begin",
            format!("启动学习会话 {} 目标：{}", id.0, req.target.label_zh()),
            None,
        );
        Ok(id)
    }

    pub fn tick_learn_timeout(&mut self, now_us: u64) -> Option<LearnSessionState> {
        let timed_out = if let Some(session) = &mut self.active_learn {
            if session.state.is_open()
                && now_us.saturating_sub(session.started_at_us) >= session.timeout_us
            {
                session.state = LearnSessionState::TimedOut;
                true
            } else {
                false
            }
        } else {
            false
        };
        if timed_out {
            self.record_audit(
                now_us,
                "learn_timeout",
                "MIDI 学习会话已超时结束".to_string(),
                None,
            );
        }
        self.active_learn.as_ref().map(|s| s.state)
    }

    pub fn select_learn_candidate(
        &mut self,
        key: MidiCcKey,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        let session = self
            .active_learn
            .as_mut()
            .ok_or(BypassError::NoActiveLearnSession)?;
        if !session.state.is_open() {
            return Err(BypassError::InvalidLearnState {
                expected: "已布防/采集中/候选就绪",
                actual: session.state.label_zh(),
            });
        }
        if !session.candidates.contains_key(&key) {
            return Err(BypassError::CandidateNotFound);
        }
        session.selected_key = Some(key);
        session.state = LearnSessionState::CandidateReady;
        self.record_audit(
            timestamp_us,
            "learn_select",
            format!("学习会话选定候选 CC {}", key.cc.value()),
            None,
        );
        Ok(())
    }

    pub fn commit_learn(&mut self, timestamp_us: u64) -> Result<MappingId, BypassError> {
        let (spec, session_id) = {
            let session = self
                .active_learn
                .as_ref()
                .ok_or(BypassError::NoActiveLearnSession)?;
            if session.state != LearnSessionState::CandidateReady {
                return Err(BypassError::InvalidLearnState {
                    expected: "候选就绪",
                    actual: session.state.label_zh(),
                });
            }
            let key = session.selected_key.ok_or(BypassError::CandidateNotFound)?;
            let spec = CcBypassMappingSpec {
                label: session.label.clone(),
                key,
                target: session.target,
                scope: session.scope,
                trigger_mode: session.trigger_mode,
                polarity: session.polarity,
                priority: session.priority,
                consume_midi: session.consume_midi,
                echo_feedback: session.echo_feedback,
                debounce_ms: session.debounce_ms,
            };
            (spec, session.id)
        };
        let mapping_id = self.add_mapping(spec, timestamp_us)?;
        if let Some(session) = &mut self.active_learn {
            session.state = LearnSessionState::Committed;
            session.committed_mapping_id = Some(mapping_id);
        }
        self.record_audit(
            timestamp_us,
            "learn_commit",
            format!("学习会话 {} 已提交为映射 {}", session_id.0, mapping_id.0),
            Some(mapping_id),
        );
        Ok(mapping_id)
    }

    pub fn cancel_learn(&mut self, timestamp_us: u64) -> Result<(), BypassError> {
        let session = self
            .active_learn
            .as_mut()
            .ok_or(BypassError::NoActiveLearnSession)?;
        if !session.state.is_open() {
            return Err(BypassError::InvalidLearnState {
                expected: "已布防/采集中/候选就绪",
                actual: session.state.label_zh(),
            });
        }
        let id = session.id;
        session.state = LearnSessionState::Cancelled;
        self.record_audit(
            timestamp_us,
            "learn_cancel",
            format!("取消学习会话 {}", id.0),
            None,
        );
        Ok(())
    }

    pub fn dispatch_cc_event(
        &mut self,
        event: MidiCcEvent,
    ) -> Result<BypassDispatchResult, BypassError> {
        if event.timestamp_us < self.last_timestamp_us {
            return Err(BypassError::TimestampRegression {
                previous_us: self.last_timestamp_us,
                incoming_us: event.timestamp_us,
            });
        }
        self.last_timestamp_us = event.timestamp_us;

        if let Some(state_after_tick) = self.tick_learn_timeout(event.timestamp_us)
            && state_after_tick == LearnSessionState::TimedOut
        {
            let _ = state_after_tick;
        }

        if let Some(learn_result) = self.try_intercept_learn(&event) {
            return Ok(learn_result);
        }

        let key = event.key();
        let mut candidate_ids: Vec<(u16, MappingId)> = self
            .key_index
            .get(&key)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter_map(|id| self.mappings.get(id).map(|m| (m.priority, *id)))
            .collect();

        candidate_ids.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        if self.config.conflict_policy == BypassConflictPolicy::PriorityOverride
            && candidate_ids.len() > 1
        {
            candidate_ids.truncate(1);
        }

        let mut actions = Vec::new();
        let mut ignored = Vec::new();
        let mut consumed_any = false;

        for (_, mapping_id) in candidate_ids {
            let mapping_snapshot = match self.mappings.get(&mapping_id) {
                Some(m) => m.clone(),
                None => continue,
            };
            if !mapping_snapshot.enabled {
                ignored.push((mapping_id, "映射已停用".to_string()));
                continue;
            }
            if let Some(last_us) = mapping_snapshot.last_triggered_us {
                let debounce_us = u64::from(mapping_snapshot.debounce_ms).saturating_mul(1000);
                if event.timestamp_us.saturating_sub(last_us) < debounce_us {
                    ignored.push((mapping_id, "处于防抖冷却窗口内".to_string()));
                    continue;
                }
            }
            let target_state = match self.target_states.get_mut(&mapping_snapshot.target) {
                Some(st) => st,
                None => {
                    ignored.push((mapping_id, "旁路目标已不存在".to_string()));
                    continue;
                }
            };
            if target_state.locked {
                ignored.push((mapping_id, "旁路目标已锁定".to_string()));
                continue;
            }
            let previous_state = target_state.state;
            let eval = evaluate_trigger(
                mapping_snapshot.trigger_mode,
                mapping_snapshot.polarity,
                previous_state,
                &mut target_state.toggle_armed,
                event.value_u7,
            );
            target_state.last_cc_value = Some(event.value_u7);

            let (next_state, should_apply) = match eval {
                Some(st) => (st, true),
                None => (previous_state, false),
            };
            if should_apply {
                let changed = next_state != previous_state;
                target_state.state = next_state;
                target_state.source = BypassOverrideSource::MidiCcHost;
                target_state.last_changed_us = event.timestamp_us;
                if changed {
                    target_state.transition_count = target_state.transition_count.saturating_add(1);
                }
                if let Some(m) = self.mappings.get_mut(&mapping_id) {
                    m.last_triggered_us = Some(event.timestamp_us);
                    m.trigger_count = m.trigger_count.saturating_add(1);
                }
                if mapping_snapshot.consume_midi {
                    consumed_any = true;
                }
                let echo_feedback_value = if mapping_snapshot.echo_feedback {
                    Some(next_state.feedback_u7())
                } else {
                    None
                };
                let reason_zh = if changed {
                    format!(
                        "目标 {} 已切换为 {}",
                        mapping_snapshot.target.label_zh(),
                        next_state.label_zh()
                    )
                } else {
                    format!(
                        "目标 {} 维持 {}",
                        mapping_snapshot.target.label_zh(),
                        next_state.label_zh()
                    )
                };
                actions.push(BypassDispatchAction {
                    mapping_id,
                    target: mapping_snapshot.target,
                    previous_state,
                    next_state,
                    changed,
                    consumed_midi: mapping_snapshot.consume_midi,
                    echo_feedback_value,
                    reason_zh,
                    timestamp_us: event.timestamp_us,
                });
            } else {
                ignored.push((mapping_id, "控制值未满足触发条件".to_string()));
            }
        }

        Ok(BypassDispatchResult {
            intercepted_by_learn: false,
            learn_session_state: self.active_learn.as_ref().map(|s| s.state),
            actions,
            ignored,
            passthrough_midi: !consumed_any,
        })
    }

    pub fn build_feedback_frames(&self) -> Vec<FeedbackFrame> {
        let mut frames = Vec::new();
        for mapping in self.mappings.values() {
            if !mapping.enabled || !mapping.echo_feedback {
                continue;
            }
            if let Some(st) = self.target_states.get(&mapping.target) {
                frames.push(FeedbackFrame {
                    port: mapping.key.port,
                    channel: mapping.key.channel,
                    cc: mapping.key.cc,
                    value: st.state.feedback_u7(),
                    target: mapping.target,
                    state: st.state,
                });
            }
        }
        frames
    }

    pub fn rollback_last_mapping_change(&mut self, timestamp_us: u64) -> Result<(), BypassError> {
        let snapshot = self
            .rollback_snapshot
            .take()
            .ok_or(BypassError::NoRollbackSnapshot)?;
        self.apply_snapshot_internal(snapshot)?;
        self.record_audit(
            timestamp_us,
            "rollback",
            "已回滚至上一次映射变更前的快照".to_string(),
            None,
        );
        Ok(())
    }

    pub fn export_snapshot(&self) -> RegistrySnapshot {
        let checksum = compute_registry_checksum(
            &self.config,
            self.next_mapping_id,
            self.next_session_id,
            &self.mappings,
            &self.target_states,
        );
        RegistrySnapshot {
            version: snapshot_version(),
            checksum,
            next_mapping_id: self.next_mapping_id,
            next_session_id: self.next_session_id,
            config: self.config.clone(),
            mappings: self.mappings.clone(),
            target_states: self.target_states.clone(),
        }
    }

    pub fn import_snapshot(
        &mut self,
        snapshot: RegistrySnapshot,
        timestamp_us: u64,
    ) -> Result<(), BypassError> {
        self.apply_snapshot_internal(snapshot)?;
        self.rollback_snapshot = None;
        self.active_learn = None;
        self.record_audit(
            timestamp_us,
            "import_snapshot",
            "已校验并导入注册表快照".to_string(),
            None,
        );
        Ok(())
    }

    pub fn audit(&self) -> AuditReport {
        let total_mappings = self.mappings.len();
        let enabled_mappings = self.mappings.values().filter(|m| m.enabled).count();
        let locked_mappings = self.mappings.values().filter(|m| m.locked).count();
        let total_targets = self.target_states.len();
        let bypassed_targets = self
            .target_states
            .values()
            .filter(|t| t.state.is_bypassed())
            .count();
        let active_targets = total_targets.saturating_sub(bypassed_targets);
        let duplicate_key_groups = self.key_index.values().filter(|ids| ids.len() > 1).count();
        let orphan_mappings = self
            .mappings
            .values()
            .filter(|m| !self.target_states.contains_key(&m.target))
            .count();
        let reserved_cc_mappings = self
            .mappings
            .values()
            .filter(|m| m.key.cc.is_system_reserved())
            .count();

        let penalty = (duplicate_key_groups as u32)
            .saturating_mul(500)
            .saturating_add((orphan_mappings as u32).saturating_mul(1500))
            .saturating_add((reserved_cc_mappings as u32).saturating_mul(1000));
        let health_score_bps = 10_000u32.saturating_sub(penalty);
        let checksum = compute_registry_checksum(
            &self.config,
            self.next_mapping_id,
            self.next_session_id,
            &self.mappings,
            &self.target_states,
        );
        let summary_zh = format!(
            "映射总数 {}（启用 {}，锁定 {}）；目标总数 {}（生效 {}，旁路 {}）；重复键组 {}；孤儿映射 {}；系统保留 CC 映射 {}；健康度 {} bps",
            total_mappings,
            enabled_mappings,
            locked_mappings,
            total_targets,
            active_targets,
            bypassed_targets,
            duplicate_key_groups,
            orphan_mappings,
            reserved_cc_mappings,
            health_score_bps
        );

        AuditReport {
            total_mappings,
            enabled_mappings,
            locked_mappings,
            total_targets,
            bypassed_targets,
            active_targets,
            duplicate_key_groups,
            orphan_mappings,
            reserved_cc_mappings,
            health_score_bps,
            checksum,
            summary_zh,
        }
    }

    fn validate_spec(&self, spec: &CcBypassMappingSpec) -> Result<(), BypassError> {
        if spec.label.trim().is_empty() {
            return Err(BypassError::EmptyLabel);
        }
        if self.config.block_reserved_system_ccs && spec.key.cc.is_system_reserved() {
            return Err(BypassError::ReservedSystemCc {
                cc: spec.key.cc.value(),
            });
        }
        spec.trigger_mode.validate()?;
        Ok(())
    }

    fn remove_mapping_internal(&mut self, id: MappingId) -> Option<CcBypassMapping> {
        let removed = self.mappings.remove(&id)?;
        if let Some(ids) = self.key_index.get_mut(&removed.key) {
            ids.remove(&id);
            if ids.is_empty() {
                self.key_index.remove(&removed.key);
            }
        }
        if let Some(ids) = self.target_index.get_mut(&removed.target) {
            ids.remove(&id);
            if ids.is_empty() {
                self.target_index.remove(&removed.target);
            }
        }
        Some(removed)
    }

    fn capture_rollback(&mut self) {
        self.rollback_snapshot = Some(self.export_snapshot());
    }

    fn apply_snapshot_internal(&mut self, snapshot: RegistrySnapshot) -> Result<(), BypassError> {
        if snapshot.version != snapshot_version() {
            return Err(BypassError::SnapshotVersionUnsupported {
                version: snapshot.version,
            });
        }
        snapshot.config.validate()?;
        let computed = compute_registry_checksum(
            &snapshot.config,
            snapshot.next_mapping_id,
            snapshot.next_session_id,
            &snapshot.mappings,
            &snapshot.target_states,
        );
        if computed != snapshot.checksum {
            return Err(BypassError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual: computed,
            });
        }
        let mut key_index: BTreeMap<MidiCcKey, BTreeSet<MappingId>> = BTreeMap::new();
        let mut target_index: BTreeMap<BypassTarget, BTreeSet<MappingId>> = BTreeMap::new();
        for (id, m) in &snapshot.mappings {
            key_index.entry(m.key).or_default().insert(*id);
            target_index.entry(m.target).or_default().insert(*id);
        }
        self.config = snapshot.config;
        self.next_mapping_id = snapshot.next_mapping_id;
        self.next_session_id = snapshot.next_session_id;
        self.mappings = snapshot.mappings;
        self.target_states = snapshot.target_states;
        self.key_index = key_index;
        self.target_index = target_index;
        Ok(())
    }

    fn try_intercept_learn(&mut self, event: &MidiCcEvent) -> Option<BypassDispatchResult> {
        let session = self.active_learn.as_mut()?;
        if !session.state.is_open() {
            return None;
        }
        if !session.filter.matches_event(event) {
            return None;
        }
        if self.config.block_reserved_system_ccs && event.cc.is_system_reserved() {
            return None;
        }
        let key = event.key();
        let candidate = session.candidates.entry(key).or_insert(LearnCandidate {
            key,
            first_seen_us: event.timestamp_us,
            last_seen_us: event.timestamp_us,
            event_count: 0,
            min_value: event.value_u7,
            max_value: event.value_u7,
            last_value: event.value_u7,
        });
        candidate.last_seen_us = event.timestamp_us;
        candidate.event_count = candidate.event_count.saturating_add(1);
        if event.value_u7 < candidate.min_value {
            candidate.min_value = event.value_u7;
        }
        if event.value_u7 > candidate.max_value {
            candidate.max_value = event.value_u7;
        }
        candidate.last_value = event.value_u7;

        let qualified = candidate.event_count >= session.filter.min_events
            && candidate.delta() >= session.filter.min_delta;
        if qualified {
            session.selected_key = Some(key);
            session.state = LearnSessionState::CandidateReady;
        } else {
            session.state = LearnSessionState::Capturing;
        }
        let resulting_state = session.state;
        Some(BypassDispatchResult {
            intercepted_by_learn: true,
            learn_session_state: Some(resulting_state),
            actions: Vec::new(),
            ignored: Vec::new(),
            passthrough_midi: false,
        })
    }

    fn record_audit(
        &mut self,
        timestamp_us: u64,
        kind: &str,
        detail_zh: String,
        mapping_id: Option<MappingId>,
    ) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            let overflow = self
                .audit_log
                .len()
                .saturating_add(1)
                .saturating_sub(self.config.max_audit_entries);
            self.audit_log.drain(0..overflow);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            seq,
            timestamp_us,
            kind: kind.to_string(),
            detail_zh,
            mapping_id,
        });
    }
}

fn evaluate_trigger(
    mode: BypassTriggerMode,
    polarity: BypassPolarity,
    current_state: BypassState,
    toggle_armed: &mut bool,
    value_u7: u8,
) -> Option<BypassState> {
    let raw_target = match mode {
        BypassTriggerMode::Momentary {
            active_high,
            threshold,
        } => {
            let high = value_u7 >= threshold;
            let bypassed = if active_high { high } else { !high };
            Some(if bypassed {
                BypassState::Bypassed
            } else {
                BypassState::Active
            })
        }
        BypassTriggerMode::Toggle {
            trigger_threshold,
            require_release,
            release_threshold,
        } => {
            if require_release {
                if !*toggle_armed && value_u7 <= release_threshold {
                    *toggle_armed = true;
                    return None;
                }
                if *toggle_armed && value_u7 >= trigger_threshold {
                    *toggle_armed = false;
                    return Some(current_state.inverted());
                }
                return None;
            }
            if value_u7 >= trigger_threshold {
                return Some(current_state.inverted());
            }
            None
        }
        BypassTriggerMode::LatchValueRange {
            enter_min,
            enter_max,
            exit_min,
            exit_max,
        } => {
            if value_u7 >= enter_min && value_u7 <= enter_max {
                Some(BypassState::Bypassed)
            } else if value_u7 >= exit_min && value_u7 <= exit_max {
                Some(BypassState::Active)
            } else {
                None
            }
        }
        BypassTriggerMode::RelativeEncoder {
            positive_bypasses,
            deadzone,
        } => {
            let signed = if value_u7 <= 64 {
                i16::from(value_u7)
            } else {
                i16::from(value_u7) - 128
            };
            let abs_delta = signed.unsigned_abs() as u8;
            if abs_delta <= deadzone {
                return None;
            }
            let positive = signed > 0;
            let bypassed = if positive_bypasses {
                positive
            } else {
                !positive
            };
            Some(if bypassed {
                BypassState::Bypassed
            } else {
                BypassState::Active
            })
        }
    };
    raw_target.map(|st| polarity.apply(st))
}

#[cfg(test)]
mod tests;
