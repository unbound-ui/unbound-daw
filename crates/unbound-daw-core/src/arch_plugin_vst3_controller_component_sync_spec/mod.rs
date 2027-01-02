use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSpecError {
    EmptyInstanceId,
    InvalidNormalizedValue { param_id: u32 },
    EmptyMessageId,
    MessagePayloadTooLarge { size: usize, limit: usize },
    StateSizeLimitExceeded { size: usize, limit: usize },
    InvalidStateSnapshot,
    StateVersionMismatch { expected: u32, actual: u32 },
    InstanceMismatch { expected: String, actual: String },
    EndpointNotConnected,
    InvalidEndpointPair,
    MessageQueueFull { capacity: usize },
    HeartbeatTimeout { elapsed_ms: u64, timeout_ms: u64 },
    SyncEpochRegression { current: u64, incoming: u64 },
    MaxRetryExceeded { attempts: u32, limit: u32 },
    InvalidConfig { reason: String },
    InvalidAttributeFloat { key: String },
}

impl fmt::Display for SyncSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInstanceId => write!(f, "VST3 插件实例标识不能为空"),
            Self::InvalidNormalizedValue { param_id } => {
                write!(
                    f,
                    "参数 {} 的归一化值必须位于 0.0 到 1.0 的有限区间内",
                    param_id
                )
            }
            Self::EmptyMessageId => write!(f, "IConnectionPoint 消息标识不能为空"),
            Self::MessagePayloadTooLarge { size, limit } => {
                write!(f, "消息载荷大小 {} 字节超出上限 {} 字节", size, limit)
            }
            Self::StateSizeLimitExceeded { size, limit } => {
                write!(f, "状态快照大小 {} 字节超出上限 {} 字节", size, limit)
            }
            Self::InvalidStateSnapshot => write!(f, "状态快照校验和不匹配或数据格式非法"),
            Self::StateVersionMismatch { expected, actual } => {
                write!(f, "状态模式版本不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::InstanceMismatch { expected, actual } => {
                write!(f, "实例标识不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::EndpointNotConnected => {
                write!(f, "处理器与编辑控制器尚未建立 IConnectionPoint 连接")
            }
            Self::InvalidEndpointPair => {
                write!(f, "消息收发双方必须分别为处理器与编辑控制器")
            }
            Self::MessageQueueFull { capacity } => {
                write!(f, "IConnectionPoint 消息队列已满，容量上限 {}", capacity)
            }
            Self::HeartbeatTimeout {
                elapsed_ms,
                timeout_ms,
            } => {
                write!(
                    f,
                    "双端心跳超时：已过 {} 毫秒，阈值 {} 毫秒",
                    elapsed_ms, timeout_ms
                )
            }
            Self::SyncEpochRegression { current, incoming } => {
                write!(f, "同步纪元回退：当前 {}，传入 {}", current, incoming)
            }
            Self::MaxRetryExceeded { attempts, limit } => {
                write!(f, "重连尝试次数 {} 已超过上限 {}", attempts, limit)
            }
            Self::InvalidConfig { reason } => write!(f, "同步配置非法：{}", reason),
            Self::InvalidAttributeFloat { key } => {
                write!(f, "消息属性 {} 的浮点值必须为有限数值", key)
            }
        }
    }
}

impl Error for SyncSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EndpointRole {
    Processor,
    Controller,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Degraded,
    Reconnecting,
    Isolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDirection {
    ProcessorToController,
    ControllerToProcessor,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectReason {
    PeerDropped,
    HeartbeatExpired,
    MessageQueueOverflow,
    StateChecksumCorrupted,
    HostForcedDetach,
    ProtocolViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackAction {
    HoldLastKnownGood,
    BufferOutOfBandChanges,
    TriggerControlledReconnect,
    IsolateEditorOnly,
    FullResetFromSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttributeValue {
    Int(i64),
    Float(f64),
    Text(String),
    Binary(Vec<u8>),
}

impl AttributeValue {
    pub fn byte_size(&self) -> usize {
        match self {
            Self::Int(_) | Self::Float(_) => 8,
            Self::Text(s) => s.len(),
            Self::Binary(b) => b.len(),
        }
    }

    pub fn validate(&self, key: &str) -> Result<(), SyncSpecError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(SyncSpecError::InvalidAttributeFloat {
                key: key.to_string(),
            });
        }
        Ok(())
    }

    fn feed_hash(&self, hasher: &mut Fnv1a64) {
        match self {
            Self::Int(v) => {
                hasher.write_byte(1);
                hasher.write_u64(*v as u64);
            }
            Self::Float(v) => {
                hasher.write_byte(2);
                hasher.write_u64(v.to_bits());
            }
            Self::Text(s) => {
                hasher.write_byte(3);
                hasher.write_u64(s.len() as u64);
                hasher.write_bytes(s.as_bytes());
            }
            Self::Binary(b) => {
                hasher.write_byte(4);
                hasher.write_u64(b.len() as u64);
                hasher.write_bytes(b);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst3Message {
    pub id: String,
    pub sender: EndpointRole,
    pub target: EndpointRole,
    pub sequence: u64,
    pub epoch: u64,
    pub attributes: BTreeMap<String, AttributeValue>,
}

impl Vst3Message {
    pub fn payload_bytes(&self) -> usize {
        let mut total = self.id.len();
        for (k, v) in &self.attributes {
            total = total.saturating_add(k.len()).saturating_add(v.byte_size());
        }
        total
    }

    pub fn validate(&self, max_bytes: usize) -> Result<(), SyncSpecError> {
        if self.id.trim().is_empty() {
            return Err(SyncSpecError::EmptyMessageId);
        }
        validate_endpoint_pair(self.sender, self.target)?;
        for (k, v) in &self.attributes {
            v.validate(k)?;
        }
        let size = self.payload_bytes();
        if size > max_bytes {
            return Err(SyncSpecError::MessagePayloadTooLarge {
                size,
                limit: max_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamChangeEntry {
    pub param_id: u32,
    pub normalized: f64,
    pub epoch: u64,
    pub source: EndpointRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSnapshot {
    pub instance_id: String,
    pub schema_version: u32,
    pub epoch: u64,
    pub component_params: BTreeMap<u32, u64>,
    pub controller_params: BTreeMap<u32, u64>,
    pub opaque_component_blob: Vec<u8>,
    pub opaque_controller_blob: Vec<u8>,
    pub checksum: u64,
}

impl StateSnapshot {
    pub fn total_bytes(&self) -> usize {
        self.instance_id
            .len()
            .saturating_add(self.component_params.len().saturating_mul(12))
            .saturating_add(self.controller_params.len().saturating_mul(12))
            .saturating_add(self.opaque_component_blob.len())
            .saturating_add(self.opaque_controller_blob.len())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncConfig {
    pub max_queue_depth: usize,
    pub max_message_bytes: usize,
    pub max_state_bytes: usize,
    pub heartbeat_timeout_ms: u64,
    pub max_reconnect_attempts: u32,
    pub drift_epsilon: f64,
    pub schema_version: u32,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            max_queue_depth: 256,
            max_message_bytes: 65_536,
            max_state_bytes: 1_048_576,
            heartbeat_timeout_ms: 5_000,
            max_reconnect_attempts: 3,
            drift_epsilon: 1e-6,
            schema_version: 1,
        }
    }
}

impl SyncConfig {
    pub fn validate(&self) -> Result<(), SyncSpecError> {
        if self.max_queue_depth == 0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "消息队列深度上限必须大于 0".to_string(),
            });
        }
        if self.max_message_bytes == 0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "单条消息字节上限必须大于 0".to_string(),
            });
        }
        if self.max_state_bytes == 0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "状态快照字节上限必须大于 0".to_string(),
            });
        }
        if self.heartbeat_timeout_ms == 0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "心跳超时阈值必须大于 0 毫秒".to_string(),
            });
        }
        if !self.drift_epsilon.is_finite() || self.drift_epsilon < 0.0 || self.drift_epsilon > 1.0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "参数漂移容差必须位于 0.0 到 1.0 之间".to_string(),
            });
        }
        if self.schema_version == 0 {
            return Err(SyncSpecError::InvalidConfig {
                reason: "状态模式版本必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionMetrics {
    pub messages_sent: u64,
    pub messages_delivered: u64,
    pub messages_dropped: u64,
    pub state_syncs_completed: u64,
    pub disconnect_events: u64,
    pub reconnect_attempts: u32,
    pub fallback_invocations: u64,
    pub last_heartbeat_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditEvent {
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftReport {
    pub in_sync: bool,
    pub mismatched_params: BTreeMap<u32, (f64, f64)>,
    pub processor_only_params: BTreeSet<u32>,
    pub controller_only_params: BTreeSet<u32>,
    pub max_abs_delta: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisconnectFallbackPlan {
    pub reason: DisconnectReason,
    pub action: FallbackAction,
    pub preserve_audio_processing: bool,
    pub buffered_param_count: usize,
    pub requires_full_snapshot: bool,
    pub next_state: ConnectionState,
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn write_byte(&mut self, b: u8) {
        self.state ^= u64::from(b);
        self.state = self.state.wrapping_mul(0x0100_0000_01b3);
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_byte(b);
        }
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

pub fn validate_endpoint_pair(
    sender: EndpointRole,
    target: EndpointRole,
) -> Result<(), SyncSpecError> {
    if sender == target {
        return Err(SyncSpecError::InvalidEndpointPair);
    }
    Ok(())
}

pub fn validate_normalized_value(param_id: u32, normalized: f64) -> Result<(), SyncSpecError> {
    if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
        return Err(SyncSpecError::InvalidNormalizedValue { param_id });
    }
    Ok(())
}

pub fn resolve_fallback_action(reason: DisconnectReason) -> FallbackAction {
    match reason {
        DisconnectReason::PeerDropped => FallbackAction::TriggerControlledReconnect,
        DisconnectReason::HeartbeatExpired => FallbackAction::BufferOutOfBandChanges,
        DisconnectReason::MessageQueueOverflow => FallbackAction::HoldLastKnownGood,
        DisconnectReason::StateChecksumCorrupted => FallbackAction::FullResetFromSnapshot,
        DisconnectReason::HostForcedDetach => FallbackAction::IsolateEditorOnly,
        DisconnectReason::ProtocolViolation => FallbackAction::IsolateEditorOnly,
    }
}

pub fn compute_snapshot_checksum(
    instance_id: &str,
    schema_version: u32,
    epoch: u64,
    component_params: &BTreeMap<u32, u64>,
    controller_params: &BTreeMap<u32, u64>,
    opaque_component_blob: &[u8],
    opaque_controller_blob: &[u8],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(instance_id.len() as u64);
    hasher.write_bytes(instance_id.as_bytes());
    hasher.write_u32(schema_version);
    hasher.write_u64(epoch);
    hasher.write_u64(component_params.len() as u64);
    for (k, v) in component_params {
        hasher.write_u32(*k);
        hasher.write_u64(*v);
    }
    hasher.write_u64(controller_params.len() as u64);
    for (k, v) in controller_params {
        hasher.write_u32(*k);
        hasher.write_u64(*v);
    }
    hasher.write_u64(opaque_component_blob.len() as u64);
    hasher.write_bytes(opaque_component_blob);
    hasher.write_u64(opaque_controller_blob.len() as u64);
    hasher.write_bytes(opaque_controller_blob);
    hasher.finish()
}

pub fn verify_snapshot_checksum(snapshot: &StateSnapshot) -> bool {
    let expected = compute_snapshot_checksum(
        &snapshot.instance_id,
        snapshot.schema_version,
        snapshot.epoch,
        &snapshot.component_params,
        &snapshot.controller_params,
        &snapshot.opaque_component_blob,
        &snapshot.opaque_controller_blob,
    );
    snapshot.checksum == expected
}

pub fn compute_message_digest(msg: &Vst3Message) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(msg.id.len() as u64);
    hasher.write_bytes(msg.id.as_bytes());
    hasher.write_byte(match msg.sender {
        EndpointRole::Processor => 1,
        EndpointRole::Controller => 2,
    });
    hasher.write_byte(match msg.target {
        EndpointRole::Processor => 1,
        EndpointRole::Controller => 2,
    });
    hasher.write_u64(msg.sequence);
    hasher.write_u64(msg.epoch);
    hasher.write_u64(msg.attributes.len() as u64);
    for (k, v) in &msg.attributes {
        hasher.write_u64(k.len() as u64);
        hasher.write_bytes(k.as_bytes());
        v.feed_hash(&mut hasher);
    }
    hasher.finish()
}

pub struct Vst3DualEndpointSession {
    instance_id: String,
    config: SyncConfig,
    connection_state: ConnectionState,
    epoch: u64,
    next_sequence: u64,
    component_params: BTreeMap<u32, f64>,
    controller_params: BTreeMap<u32, f64>,
    opaque_component_blob: Vec<u8>,
    opaque_controller_blob: Vec<u8>,
    pending_to_controller: VecDeque<Vst3Message>,
    pending_to_processor: VecDeque<Vst3Message>,
    delivered_to_controller: VecDeque<Vst3Message>,
    delivered_to_processor: VecDeque<Vst3Message>,
    buffered_param_changes: VecDeque<ParamChangeEntry>,
    last_known_good_snapshot: Option<StateSnapshot>,
    metrics: ConnectionMetrics,
    audit_log: Vec<SyncAuditEvent>,
}

impl Vst3DualEndpointSession {
    pub fn new(instance_id: String, config: SyncConfig) -> Result<Self, SyncSpecError> {
        if instance_id.trim().is_empty() {
            return Err(SyncSpecError::EmptyInstanceId);
        }
        config.validate()?;
        Ok(Self {
            instance_id,
            config,
            connection_state: ConnectionState::Disconnected,
            epoch: 0,
            next_sequence: 1,
            component_params: BTreeMap::new(),
            controller_params: BTreeMap::new(),
            opaque_component_blob: Vec::new(),
            opaque_controller_blob: Vec::new(),
            pending_to_controller: VecDeque::new(),
            pending_to_processor: VecDeque::new(),
            delivered_to_controller: VecDeque::new(),
            delivered_to_processor: VecDeque::new(),
            buffered_param_changes: VecDeque::new(),
            last_known_good_snapshot: None,
            metrics: ConnectionMetrics::default(),
            audit_log: Vec::new(),
        })
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub fn connection_state(&self) -> ConnectionState {
        self.connection_state
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn metrics(&self) -> &ConnectionMetrics {
        &self.metrics
    }

    pub fn audit_log(&self) -> &[SyncAuditEvent] {
        &self.audit_log
    }

    pub fn pending_count(&self, target: EndpointRole) -> usize {
        match target {
            EndpointRole::Controller => self.pending_to_controller.len(),
            EndpointRole::Processor => self.pending_to_processor.len(),
        }
    }

    pub fn buffered_param_count(&self) -> usize {
        self.buffered_param_changes.len()
    }

    pub fn component_param(&self, param_id: u32) -> Option<f64> {
        self.component_params.get(&param_id).copied()
    }

    pub fn controller_param(&self, param_id: u32) -> Option<f64> {
        self.controller_params.get(&param_id).copied()
    }

    fn record_audit(&mut self, timestamp_ms: u64, action: &str, detail: String) {
        self.audit_log.push(SyncAuditEvent {
            timestamp_ms,
            epoch: self.epoch,
            action: action.to_string(),
            detail,
        });
    }

    pub fn connect(&mut self, now_ms: u64) -> Result<(), SyncSpecError> {
        if self.connection_state == ConnectionState::Connected {
            return Ok(());
        }
        self.connection_state = ConnectionState::Connecting;
        self.epoch = self.epoch.saturating_add(1);
        self.connection_state = ConnectionState::Connected;
        self.metrics.last_heartbeat_ms = now_ms;
        self.metrics.reconnect_attempts = 0;
        self.flush_pending_queues();
        self.flush_buffered_params();
        self.record_audit(
            now_ms,
            "connect",
            "处理器与编辑控制器已建立连接".to_string(),
        );
        Ok(())
    }

    fn flush_pending_queues(&mut self) {
        while let Some(msg) = self.pending_to_controller.pop_front() {
            if self.delivered_to_controller.len() < self.config.max_queue_depth {
                self.delivered_to_controller.push_back(msg);
                self.metrics.messages_delivered = self.metrics.messages_delivered.saturating_add(1);
            } else {
                self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
            }
        }
        while let Some(msg) = self.pending_to_processor.pop_front() {
            if self.delivered_to_processor.len() < self.config.max_queue_depth {
                self.delivered_to_processor.push_back(msg);
                self.metrics.messages_delivered = self.metrics.messages_delivered.saturating_add(1);
            } else {
                self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
            }
        }
    }

    fn flush_buffered_params(&mut self) {
        while let Some(entry) = self.buffered_param_changes.pop_front() {
            match entry.source {
                EndpointRole::Processor => {
                    self.controller_params
                        .insert(entry.param_id, entry.normalized);
                }
                EndpointRole::Controller => {
                    self.component_params
                        .insert(entry.param_id, entry.normalized);
                }
            }
        }
    }

    pub fn heartbeat(&mut self, now_ms: u64) -> Result<(), SyncSpecError> {
        if self.connection_state != ConnectionState::Connected {
            return Err(SyncSpecError::EndpointNotConnected);
        }
        self.metrics.last_heartbeat_ms = now_ms;
        Ok(())
    }

    pub fn check_heartbeat_timeout(&mut self, now_ms: u64) -> Option<DisconnectFallbackPlan> {
        if self.connection_state != ConnectionState::Connected {
            return None;
        }
        let elapsed = now_ms.saturating_sub(self.metrics.last_heartbeat_ms);
        if elapsed > self.config.heartbeat_timeout_ms {
            let plan = self.disconnect(DisconnectReason::HeartbeatExpired, now_ms);
            Some(plan)
        } else {
            None
        }
    }

    pub fn disconnect(&mut self, reason: DisconnectReason, now_ms: u64) -> DisconnectFallbackPlan {
        let action = resolve_fallback_action(reason);
        let (next_state, requires_full_snapshot) = match action {
            FallbackAction::HoldLastKnownGood => (ConnectionState::Degraded, false),
            FallbackAction::BufferOutOfBandChanges => (ConnectionState::Degraded, false),
            FallbackAction::TriggerControlledReconnect => (ConnectionState::Reconnecting, false),
            FallbackAction::IsolateEditorOnly => (ConnectionState::Isolated, false),
            FallbackAction::FullResetFromSnapshot => (ConnectionState::Degraded, true),
        };
        self.connection_state = next_state;
        self.metrics.disconnect_events = self.metrics.disconnect_events.saturating_add(1);
        self.metrics.fallback_invocations = self.metrics.fallback_invocations.saturating_add(1);
        if let Ok(snap) = self.capture_snapshot() {
            self.last_known_good_snapshot = Some(snap);
        }
        self.record_audit(
            now_ms,
            "disconnect",
            format!("触发断连兜底：{:?} -> {:?}", reason, action),
        );
        DisconnectFallbackPlan {
            reason,
            action,
            preserve_audio_processing: true,
            buffered_param_count: self.buffered_param_changes.len(),
            requires_full_snapshot,
            next_state,
        }
    }

    pub fn attempt_reconnect(&mut self, now_ms: u64) -> Result<ConnectionState, SyncSpecError> {
        if self.connection_state == ConnectionState::Connected {
            return Ok(ConnectionState::Connected);
        }
        if self.connection_state == ConnectionState::Isolated {
            self.record_audit(
                now_ms,
                "reconnect_blocked",
                "编辑控制器已隔离，需显式恢复".to_string(),
            );
            return Ok(ConnectionState::Isolated);
        }
        let next_attempt = self.metrics.reconnect_attempts.saturating_add(1);
        if next_attempt > self.config.max_reconnect_attempts {
            self.connection_state = ConnectionState::Isolated;
            self.record_audit(
                now_ms,
                "reconnect_exhausted",
                format!(
                    "重连达到上限 {}，转入隔离态",
                    self.config.max_reconnect_attempts
                ),
            );
            return Err(SyncSpecError::MaxRetryExceeded {
                attempts: next_attempt,
                limit: self.config.max_reconnect_attempts,
            });
        }
        self.metrics.reconnect_attempts = next_attempt;
        self.connection_state = ConnectionState::Reconnecting;
        self.epoch = self.epoch.saturating_add(1);
        self.connection_state = ConnectionState::Connected;
        self.metrics.last_heartbeat_ms = now_ms;
        self.flush_pending_queues();
        self.flush_buffered_params();
        self.record_audit(
            now_ms,
            "reconnect_success",
            format!("第 {} 次重连成功并完成双端状态追平", next_attempt),
        );
        Ok(self.connection_state)
    }

    pub fn set_component_param(
        &mut self,
        param_id: u32,
        normalized: f64,
        now_ms: u64,
    ) -> Result<(), SyncSpecError> {
        validate_normalized_value(param_id, normalized)?;
        self.epoch = self.epoch.saturating_add(1);
        self.component_params.insert(param_id, normalized);
        if self.connection_state == ConnectionState::Connected {
            self.controller_params.insert(param_id, normalized);
            self.metrics.state_syncs_completed =
                self.metrics.state_syncs_completed.saturating_add(1);
        } else if self.buffered_param_changes.len() < self.config.max_queue_depth {
            self.buffered_param_changes.push_back(ParamChangeEntry {
                param_id,
                normalized,
                epoch: self.epoch,
                source: EndpointRole::Processor,
            });
        } else {
            self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
        }
        self.record_audit(
            now_ms,
            "set_component_param",
            format!("参数 {} 更新为 {:.6}", param_id, normalized),
        );
        Ok(())
    }

    pub fn set_controller_param(
        &mut self,
        param_id: u32,
        normalized: f64,
        now_ms: u64,
    ) -> Result<(), SyncSpecError> {
        validate_normalized_value(param_id, normalized)?;
        self.epoch = self.epoch.saturating_add(1);
        self.controller_params.insert(param_id, normalized);
        if self.connection_state == ConnectionState::Connected {
            self.component_params.insert(param_id, normalized);
            self.metrics.state_syncs_completed =
                self.metrics.state_syncs_completed.saturating_add(1);
        } else if self.buffered_param_changes.len() < self.config.max_queue_depth {
            self.buffered_param_changes.push_back(ParamChangeEntry {
                param_id,
                normalized,
                epoch: self.epoch,
                source: EndpointRole::Controller,
            });
        } else {
            self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
        }
        self.record_audit(
            now_ms,
            "set_controller_param",
            format!("控制器参数 {} 更新为 {:.6}", param_id, normalized),
        );
        Ok(())
    }

    pub fn apply_set_component_state(
        &mut self,
        blob: Vec<u8>,
        incoming_params: BTreeMap<u32, f64>,
        now_ms: u64,
    ) -> Result<usize, SyncSpecError> {
        let estimated_size = blob
            .len()
            .saturating_add(incoming_params.len().saturating_mul(12));
        if estimated_size > self.config.max_state_bytes {
            return Err(SyncSpecError::StateSizeLimitExceeded {
                size: estimated_size,
                limit: self.config.max_state_bytes,
            });
        }
        for (&param_id, &normalized) in &incoming_params {
            validate_normalized_value(param_id, normalized)?;
        }
        self.epoch = self.epoch.saturating_add(1);
        let count = incoming_params.len();
        self.opaque_component_blob = blob.clone();
        self.opaque_controller_blob = blob;
        self.component_params = incoming_params.clone();
        self.controller_params = incoming_params;
        self.buffered_param_changes.clear();
        self.metrics.state_syncs_completed = self.metrics.state_syncs_completed.saturating_add(1);
        self.record_audit(
            now_ms,
            "set_component_state",
            format!("已完成 setComponentState 同步，参数数量 {}", count),
        );
        Ok(count)
    }

    pub fn detect_drift(&self) -> DriftReport {
        let mut mismatched_params = BTreeMap::new();
        let mut processor_only_params = BTreeSet::new();
        let mut controller_only_params = BTreeSet::new();
        let mut max_abs_delta = 0.0_f64;

        for (&k, &pv) in &self.component_params {
            match self.controller_params.get(&k) {
                Some(&cv) => {
                    let delta = (pv - cv).abs();
                    if delta > max_abs_delta {
                        max_abs_delta = delta;
                    }
                    if delta > self.config.drift_epsilon {
                        mismatched_params.insert(k, (pv, cv));
                    }
                }
                None => {
                    processor_only_params.insert(k);
                }
            }
        }
        for &k in self.controller_params.keys() {
            if !self.component_params.contains_key(&k) {
                controller_only_params.insert(k);
            }
        }
        let in_sync = mismatched_params.is_empty()
            && processor_only_params.is_empty()
            && controller_only_params.is_empty();
        DriftReport {
            in_sync,
            mismatched_params,
            processor_only_params,
            controller_only_params,
            max_abs_delta,
        }
    }

    pub fn reconcile_drift(
        &mut self,
        direction: SyncDirection,
        now_ms: u64,
    ) -> Result<usize, SyncSpecError> {
        let report = self.detect_drift();
        if report.in_sync {
            return Ok(0);
        }
        let mut updated = 0_usize;
        match direction {
            SyncDirection::ProcessorToController => {
                self.controller_params = self.component_params.clone();
                updated = report
                    .mismatched_params
                    .len()
                    .saturating_add(report.processor_only_params.len())
                    .saturating_add(report.controller_only_params.len());
            }
            SyncDirection::ControllerToProcessor => {
                self.component_params = self.controller_params.clone();
                updated = report
                    .mismatched_params
                    .len()
                    .saturating_add(report.processor_only_params.len())
                    .saturating_add(report.controller_only_params.len());
            }
            SyncDirection::Bidirectional => {
                for &k in &report.processor_only_params {
                    if let Some(&v) = self.component_params.get(&k) {
                        self.controller_params.insert(k, v);
                        updated = updated.saturating_add(1);
                    }
                }
                for &k in &report.controller_only_params {
                    if let Some(&v) = self.controller_params.get(&k) {
                        self.component_params.insert(k, v);
                        updated = updated.saturating_add(1);
                    }
                }
                for (&k, &(pv, _)) in &report.mismatched_params {
                    self.controller_params.insert(k, pv);
                    updated = updated.saturating_add(1);
                }
            }
        }
        self.epoch = self.epoch.saturating_add(1);
        self.metrics.state_syncs_completed = self.metrics.state_syncs_completed.saturating_add(1);
        self.record_audit(
            now_ms,
            "reconcile_drift",
            format!("完成 {:?} 漂移收敛，修正 {} 项", direction, updated),
        );
        Ok(updated)
    }

    pub fn route_message(
        &mut self,
        mut msg: Vst3Message,
        now_ms: u64,
    ) -> Result<bool, SyncSpecError> {
        msg.validate(self.config.max_message_bytes)?;
        if msg.epoch > 0
            && msg.epoch < self.epoch
            && self.connection_state == ConnectionState::Connected
        {
            return Err(SyncSpecError::SyncEpochRegression {
                current: self.epoch,
                incoming: msg.epoch,
            });
        }
        msg.sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        msg.epoch = self.epoch;
        self.metrics.messages_sent = self.metrics.messages_sent.saturating_add(1);

        if self.connection_state == ConnectionState::Connected {
            let queue = match msg.target {
                EndpointRole::Controller => &mut self.delivered_to_controller,
                EndpointRole::Processor => &mut self.delivered_to_processor,
            };
            if queue.len() >= self.config.max_queue_depth {
                self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
                return Err(SyncSpecError::MessageQueueFull {
                    capacity: self.config.max_queue_depth,
                });
            }
            queue.push_back(msg);
            self.metrics.messages_delivered = self.metrics.messages_delivered.saturating_add(1);
            self.record_audit(now_ms, "route_message", "消息已即时投递".to_string());
            Ok(true)
        } else {
            let queue = match msg.target {
                EndpointRole::Controller => &mut self.pending_to_controller,
                EndpointRole::Processor => &mut self.pending_to_processor,
            };
            if queue.len() >= self.config.max_queue_depth {
                self.metrics.messages_dropped = self.metrics.messages_dropped.saturating_add(1);
                return Err(SyncSpecError::MessageQueueFull {
                    capacity: self.config.max_queue_depth,
                });
            }
            queue.push_back(msg);
            self.record_audit(
                now_ms,
                "route_message_buffered",
                "连接未就绪，消息已暂存".to_string(),
            );
            Ok(false)
        }
    }

    pub fn drain_delivered_messages(&mut self, target: EndpointRole) -> Vec<Vst3Message> {
        let queue = match target {
            EndpointRole::Controller => &mut self.delivered_to_controller,
            EndpointRole::Processor => &mut self.delivered_to_processor,
        };
        queue.drain(..).collect()
    }

    pub fn capture_snapshot(&self) -> Result<StateSnapshot, SyncSpecError> {
        let mut comp_bits = BTreeMap::new();
        for (&k, &v) in &self.component_params {
            comp_bits.insert(k, v.to_bits());
        }
        let mut ctrl_bits = BTreeMap::new();
        for (&k, &v) in &self.controller_params {
            ctrl_bits.insert(k, v.to_bits());
        }
        let checksum = compute_snapshot_checksum(
            &self.instance_id,
            self.config.schema_version,
            self.epoch,
            &comp_bits,
            &ctrl_bits,
            &self.opaque_component_blob,
            &self.opaque_controller_blob,
        );
        let snap = StateSnapshot {
            instance_id: self.instance_id.clone(),
            schema_version: self.config.schema_version,
            epoch: self.epoch,
            component_params: comp_bits,
            controller_params: ctrl_bits,
            opaque_component_blob: self.opaque_component_blob.clone(),
            opaque_controller_blob: self.opaque_controller_blob.clone(),
            checksum,
        };
        let total = snap.total_bytes();
        if total > self.config.max_state_bytes {
            return Err(SyncSpecError::StateSizeLimitExceeded {
                size: total,
                limit: self.config.max_state_bytes,
            });
        }
        Ok(snap)
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &StateSnapshot,
        now_ms: u64,
    ) -> Result<(), SyncSpecError> {
        if snapshot.instance_id != self.instance_id {
            return Err(SyncSpecError::InstanceMismatch {
                expected: self.instance_id.clone(),
                actual: snapshot.instance_id.clone(),
            });
        }
        if snapshot.schema_version != self.config.schema_version {
            return Err(SyncSpecError::StateVersionMismatch {
                expected: self.config.schema_version,
                actual: snapshot.schema_version,
            });
        }
        if !verify_snapshot_checksum(snapshot) {
            return Err(SyncSpecError::InvalidStateSnapshot);
        }
        let total = snapshot.total_bytes();
        if total > self.config.max_state_bytes {
            return Err(SyncSpecError::StateSizeLimitExceeded {
                size: total,
                limit: self.config.max_state_bytes,
            });
        }
        let mut comp = BTreeMap::new();
        for (&k, &bits) in &snapshot.component_params {
            let v = f64::from_bits(bits);
            validate_normalized_value(k, v)?;
            comp.insert(k, v);
        }
        let mut ctrl = BTreeMap::new();
        for (&k, &bits) in &snapshot.controller_params {
            let v = f64::from_bits(bits);
            validate_normalized_value(k, v)?;
            ctrl.insert(k, v);
        }
        self.epoch = self.epoch.max(snapshot.epoch).saturating_add(1);
        self.component_params = comp;
        self.controller_params = ctrl;
        self.opaque_component_blob = snapshot.opaque_component_blob.clone();
        self.opaque_controller_blob = snapshot.opaque_controller_blob.clone();
        self.buffered_param_changes.clear();
        self.metrics.state_syncs_completed = self.metrics.state_syncs_completed.saturating_add(1);
        self.record_audit(
            now_ms,
            "restore_snapshot",
            "已从合法快照恢复双端状态".to_string(),
        );
        Ok(())
    }

    pub fn last_known_good_snapshot(&self) -> Option<&StateSnapshot> {
        self.last_known_good_snapshot.as_ref()
    }
}

#[cfg(test)]
mod tests;
