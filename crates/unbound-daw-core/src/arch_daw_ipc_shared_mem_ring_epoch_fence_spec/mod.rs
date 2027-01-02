use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MIN_RING_SLOTS: usize = 4;
const MAX_RING_SLOTS: usize = 65_536;
const MIN_CACHE_LINE_BYTES: usize = 64;
const MAX_CACHE_LINE_BYTES: usize = 256;
const MAX_SLOT_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
const MAX_RTT_SAMPLES: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ChannelDirection {
    HostToWorker,
    WorkerToHost,
    ControlBidirectional,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum MemoryOrderingPolicy {
    AcquireRelease,
    SeqCstFence,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum PeerRole {
    HostEngine,
    PluginWorker,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FrameTag {
    AudioBlock,
    MidiEventBatch,
    ParamAutomation,
    TransportSync,
    HeartbeatPing,
    HeartbeatAck,
    EpochFenceMarker,
}

impl FrameTag {
    fn code(self) -> u64 {
        match self {
            Self::AudioBlock => 1,
            Self::MidiEventBatch => 2,
            Self::ParamAutomation => 3,
            Self::TransportSync => 4,
            Self::HeartbeatPing => 5,
            Self::HeartbeatAck => 6,
            Self::EpochFenceMarker => 7,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FencePhase {
    Uninitialized,
    HandshakePending,
    Active,
    FenceQuiescing,
    FenceSealed,
    Disconnected,
    Recovering,
    Quarantined,
}

impl fmt::Display for FencePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Uninitialized => "未初始化",
            Self::HandshakePending => "待握手",
            Self::Active => "活跃运行",
            Self::FenceQuiescing => "围栏静默排空中",
            Self::FenceSealed => "代际已封存",
            Self::Disconnected => "已断连",
            Self::Recovering => "断连恢复重绑中",
            Self::Quarantined => "已隔离熔断",
        };
        f.write_str(label)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum DisconnectReason {
    HeartbeatTimeout,
    PeerProcessExited,
    EpochMismatchViolation,
    ChecksumCorruption,
    SequenceDiscontinuity,
    GraceDrainTimeout,
    SharedMemoryUnmapped,
    ManualReset,
}

impl fmt::Display for DisconnectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::HeartbeatTimeout => "对端心跳超时",
            Self::PeerProcessExited => "对端进程异常退出",
            Self::EpochMismatchViolation => "代际围栏令牌违例",
            Self::ChecksumCorruption => "帧校验和损坏",
            Self::SequenceDiscontinuity => "帧序号不连续",
            Self::GraceDrainTimeout => "优雅排空超时",
            Self::SharedMemoryUnmapped => "共享内存段已解除映射",
            Self::ManualReset => "手动触发重置",
        };
        f.write_str(label)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IpcRingError {
    InvalidConfig(String),
    ChannelAlreadyExists(String),
    ChannelNotFound(String),
    InvalidPhaseTransition {
        from: FencePhase,
        to: FencePhase,
        detail: String,
    },
    EpochMismatch {
        target: u64,
        actual: u64,
    },
    SequenceMismatch {
        target: u64,
        actual: u64,
    },
    ChecksumInvalid {
        target: u64,
        actual: u64,
    },
    PayloadTooLarge {
        limit: usize,
        actual: usize,
    },
    RingBufferFull {
        capacity: usize,
    },
    RingBufferEmpty,
    HandshakeRejected(String),
    ChannelQuarantined(String),
    TimestampRegression {
        last_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for IpcRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "共享内存环形队列配置无效：{}", msg),
            Self::ChannelAlreadyExists(id) => write!(f, "通道标识已存在：{}", id),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道：{}", id),
            Self::InvalidPhaseTransition { from, to, detail } => {
                write!(
                    f,
                    "非法的代际围栏状态迁移（{} -> {}）：{}",
                    from, to, detail
                )
            }
            Self::EpochMismatch { target, actual } => {
                write!(
                    f,
                    "代际编号不匹配：目标代际 {}，实际代际 {}",
                    target, actual
                )
            }
            Self::SequenceMismatch { target, actual } => {
                write!(f, "帧序号不匹配：目标序号 {}，实际序号 {}", target, actual)
            }
            Self::ChecksumInvalid { target, actual } => {
                write!(f, "帧校验和失败：目标值 {}，实际值 {}", target, actual)
            }
            Self::PayloadTooLarge { limit, actual } => {
                write!(
                    f,
                    "载荷长度超出槽位上限：上限 {} 字节，实际 {} 字节",
                    limit, actual
                )
            }
            Self::RingBufferFull { capacity } => {
                write!(f, "环形队列已满，当前容量上限为 {} 个槽位", capacity)
            }
            Self::RingBufferEmpty => f.write_str("环形队列为空，无可读取帧"),
            Self::HandshakeRejected(msg) => write!(f, "跨进程重绑握手被拒绝：{}", msg),
            Self::ChannelQuarantined(msg) => write!(f, "通道已进入隔离熔断态：{}", msg),
            Self::TimestampRegression {
                last_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "单调时钟倒退：上次时间 {} 毫秒，当前时间 {} 毫秒",
                    last_ms, current_ms
                )
            }
        }
    }
}

impl std::error::Error for IpcRingError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RingBufferConfig {
    pub channel_id: String,
    pub direction: ChannelDirection,
    pub slot_count: usize,
    pub slot_payload_bytes: usize,
    pub cache_line_bytes: usize,
    pub heartbeat_timeout_ms: u64,
    pub max_missed_heartbeats: u32,
    pub grace_drain_timeout_ms: u64,
    pub max_consecutive_rebinds: u32,
    pub ordering_policy: MemoryOrderingPolicy,
}

impl RingBufferConfig {
    pub fn validate(&self) -> Result<(), IpcRingError> {
        if self.channel_id.trim().is_empty() {
            return Err(IpcRingError::InvalidConfig(
                "通道标识不能为空白字符串".to_string(),
            ));
        }
        if !self.slot_count.is_power_of_two()
            || self.slot_count < MIN_RING_SLOTS
            || self.slot_count > MAX_RING_SLOTS
        {
            return Err(IpcRingError::InvalidConfig(format!(
                "槽位数量必须为 {} 到 {} 之间的 2 的幂",
                MIN_RING_SLOTS, MAX_RING_SLOTS
            )));
        }
        if !self.cache_line_bytes.is_power_of_two()
            || self.cache_line_bytes < MIN_CACHE_LINE_BYTES
            || self.cache_line_bytes > MAX_CACHE_LINE_BYTES
        {
            return Err(IpcRingError::InvalidConfig(format!(
                "缓存行对齐字节数必须为 {} 到 {} 之间的 2 的幂",
                MIN_CACHE_LINE_BYTES, MAX_CACHE_LINE_BYTES
            )));
        }
        if self.slot_payload_bytes == 0 || self.slot_payload_bytes > MAX_SLOT_PAYLOAD_BYTES {
            return Err(IpcRingError::InvalidConfig(format!(
                "单槽载荷字节数必须大于 0 且不超过 {} 字节",
                MAX_SLOT_PAYLOAD_BYTES
            )));
        }
        if !self
            .slot_payload_bytes
            .is_multiple_of(self.cache_line_bytes)
        {
            return Err(IpcRingError::InvalidConfig(
                "单槽载荷字节数必须按缓存行字节数整除对齐".to_string(),
            ));
        }
        if self.heartbeat_timeout_ms == 0 {
            return Err(IpcRingError::InvalidConfig(
                "心跳超时时间必须大于 0 毫秒".to_string(),
            ));
        }
        if self.max_missed_heartbeats == 0 {
            return Err(IpcRingError::InvalidConfig(
                "允许连续丢失心跳次数必须至少为 1".to_string(),
            ));
        }
        if self.grace_drain_timeout_ms < self.heartbeat_timeout_ms {
            return Err(IpcRingError::InvalidConfig(
                "优雅排空超时时间不能小于单次心跳超时时间".to_string(),
            ));
        }
        if self.max_consecutive_rebinds == 0 {
            return Err(IpcRingError::InvalidConfig(
                "最大连续重绑恢复次数必须至少为 1".to_string(),
            ));
        }
        Ok(())
    }

    pub fn total_shared_memory_bytes(&self) -> usize {
        let header_bytes = self.cache_line_bytes.saturating_mul(4);
        let slots_bytes = self.slot_count.saturating_mul(self.slot_payload_bytes);
        header_bytes.saturating_add(slots_bytes)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RebindHandshake {
    pub epoch: u64,
    pub host_pid: u32,
    pub worker_pid: u32,
    pub slot_count: usize,
    pub slot_payload_bytes: usize,
    pub ordering_policy: MemoryOrderingPolicy,
    pub shm_segment_name: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RingFrame {
    pub epoch: u64,
    pub sequence: u64,
    pub tag: FrameTag,
    pub payload_bytes: usize,
    pub payload_digest: u64,
    pub sent_at_ms: u64,
    pub checksum: u64,
}

impl RingFrame {
    pub fn build(
        epoch: u64,
        sequence: u64,
        tag: FrameTag,
        payload_bytes: usize,
        payload_digest: u64,
        sent_at_ms: u64,
    ) -> Self {
        let checksum = compute_frame_checksum(
            epoch,
            sequence,
            tag,
            payload_bytes,
            payload_digest,
            sent_at_ms,
        );
        Self {
            epoch,
            sequence,
            tag,
            payload_bytes,
            payload_digest,
            sent_at_ms,
            checksum,
        }
    }

    pub fn verify_checksum(&self) -> Result<(), IpcRingError> {
        let target_sum = compute_frame_checksum(
            self.epoch,
            self.sequence,
            self.tag,
            self.payload_bytes,
            self.payload_digest,
            self.sent_at_ms,
        );
        if self.checksum != target_sum {
            return Err(IpcRingError::ChecksumInvalid {
                target: target_sum,
                actual: self.checksum,
            });
        }
        Ok(())
    }
}

pub fn compute_frame_checksum(
    epoch: u64,
    sequence: u64,
    tag: FrameTag,
    payload_bytes: usize,
    payload_digest: u64,
    sent_at_ms: u64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let words = [
        epoch,
        sequence,
        tag.code(),
        payload_bytes as u64,
        payload_digest,
        sent_at_ms,
    ];
    for word in words {
        for byte in word.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WriteReceipt {
    pub epoch: u64,
    pub sequence: u64,
    pub slot_index: usize,
    pub in_flight_after: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReadOutcome {
    Delivered(RingFrame),
    StaleEpochDiscarded { frame_epoch: u64, active_epoch: u64 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LivenessStatus {
    Healthy { last_rtt_ms: Option<u64> },
    Degraded { missed_beats: u32, elapsed_ms: u64 },
    TimedOut { missed_beats: u32, elapsed_ms: u64 },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HeartbeatTracker {
    last_host_beat_ms: u64,
    last_worker_beat_ms: u64,
    missed_beats: u32,
    rtt_samples_ms: VecDeque<u64>,
}

impl HeartbeatTracker {
    fn new(now_ms: u64) -> Self {
        Self {
            last_host_beat_ms: now_ms,
            last_worker_beat_ms: now_ms,
            missed_beats: 0,
            rtt_samples_ms: VecDeque::new(),
        }
    }

    fn reset(&mut self, now_ms: u64) {
        self.last_host_beat_ms = now_ms;
        self.last_worker_beat_ms = now_ms;
        self.missed_beats = 0;
        self.rtt_samples_ms.clear();
    }

    fn record_beat(&mut self, role: PeerRole, now_ms: u64, rtt_ms: Option<u64>) {
        match role {
            PeerRole::HostEngine => self.last_host_beat_ms = now_ms,
            PeerRole::PluginWorker => self.last_worker_beat_ms = now_ms,
        }
        self.missed_beats = 0;
        if let Some(rtt) = rtt_ms {
            if self.rtt_samples_ms.len() >= MAX_RTT_SAMPLES {
                let _ = self.rtt_samples_ms.pop_front();
            }
            self.rtt_samples_ms.push_back(rtt);
        }
    }

    fn evaluate(&mut self, now_ms: u64, timeout_ms: u64, max_missed: u32) -> LivenessStatus {
        let oldest = self.last_host_beat_ms.min(self.last_worker_beat_ms);
        let elapsed_ms = now_ms.saturating_sub(oldest);
        if elapsed_ms < timeout_ms {
            self.missed_beats = 0;
            return LivenessStatus::Healthy {
                last_rtt_ms: self.rtt_samples_ms.back().copied(),
            };
        }
        let computed_missed = (elapsed_ms / timeout_ms).min(u64::from(u32::MAX)) as u32;
        self.missed_beats = computed_missed;
        if computed_missed >= max_missed {
            LivenessStatus::TimedOut {
                missed_beats: computed_missed,
                elapsed_ms,
            }
        } else {
            LivenessStatus::Degraded {
                missed_beats: computed_missed,
                elapsed_ms,
            }
        }
    }

    pub fn max_rtt_ms(&self) -> Option<u64> {
        self.rtt_samples_ms.iter().copied().max()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RecoveryAction {
    RebindNextEpoch {
        next_epoch: u64,
        silence_fill_blocks: u32,
        backoff_ms: u64,
    },
    QuarantineChannel {
        reason: String,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryPlan {
    pub channel_id: String,
    pub broken_epoch: u64,
    pub disconnect_reason: DisconnectReason,
    pub dropped_frames: usize,
    pub consecutive_rebinds: u32,
    pub action: RecoveryAction,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EpochFenceRecord {
    pub epoch: u64,
    pub phase: FencePhase,
    pub host_pid: u32,
    pub worker_pid: u32,
    pub shm_segment_name: String,
    pub opened_at_ms: u64,
    pub sealed_at_ms: Option<u64>,
    pub summary: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditEntry {
    pub audit_seq: u64,
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub phase: FencePhase,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChannelTelemetry {
    pub epoch: u64,
    pub phase: FencePhase,
    pub in_flight_frames: usize,
    pub total_written_frames: u64,
    pub total_read_frames: u64,
    pub stale_epoch_rejections: u64,
    pub dropped_on_disconnect: u64,
    pub total_rebinds: u64,
    pub consecutive_rebinds: u32,
    pub max_rtt_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct SharedMemRingChannel {
    config: RingBufferConfig,
    epoch: u64,
    phase: FencePhase,
    host_pid: u32,
    worker_pid: u32,
    shm_segment_name: String,
    last_timestamp_ms: u64,
    quiesce_started_at_ms: Option<u64>,
    write_cursor: u64,
    read_cursor: u64,
    next_write_seq: u64,
    next_read_seq: u64,
    slots: VecDeque<RingFrame>,
    heartbeat: HeartbeatTracker,
    consecutive_rebinds: u32,
    total_rebinds: u64,
    total_written_frames: u64,
    total_read_frames: u64,
    stale_epoch_rejections: u64,
    dropped_on_disconnect: u64,
    epoch_history: BTreeMap<u64, EpochFenceRecord>,
    audit_log: BTreeMap<u64, AuditEntry>,
    next_audit_seq: u64,
    last_disconnect_reason: Option<DisconnectReason>,
}

impl SharedMemRingChannel {
    pub fn new(config: RingBufferConfig, now_ms: u64) -> Result<Self, IpcRingError> {
        config.validate()?;
        let mut channel = Self {
            config,
            epoch: 1,
            phase: FencePhase::HandshakePending,
            host_pid: 0,
            worker_pid: 0,
            shm_segment_name: String::new(),
            last_timestamp_ms: now_ms,
            quiesce_started_at_ms: None,
            write_cursor: 0,
            read_cursor: 0,
            next_write_seq: 1,
            next_read_seq: 1,
            slots: VecDeque::new(),
            heartbeat: HeartbeatTracker::new(now_ms),
            consecutive_rebinds: 0,
            total_rebinds: 0,
            total_written_frames: 0,
            total_read_frames: 0,
            stale_epoch_rejections: 0,
            dropped_on_disconnect: 0,
            epoch_history: BTreeMap::new(),
            audit_log: BTreeMap::new(),
            next_audit_seq: 1,
            last_disconnect_reason: None,
        };
        channel.record_audit(now_ms, "通道已创建并进入首轮代际握手等待态".to_string());
        Ok(channel)
    }

    pub fn config(&self) -> &RingBufferConfig {
        &self.config
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn phase(&self) -> FencePhase {
        self.phase
    }

    pub fn in_flight(&self) -> usize {
        self.slots.len()
    }

    pub fn epoch_history(&self) -> &BTreeMap<u64, EpochFenceRecord> {
        &self.epoch_history
    }

    pub fn audit_log(&self) -> &BTreeMap<u64, AuditEntry> {
        &self.audit_log
    }

    pub fn telemetry(&self) -> ChannelTelemetry {
        ChannelTelemetry {
            epoch: self.epoch,
            phase: self.phase,
            in_flight_frames: self.slots.len(),
            total_written_frames: self.total_written_frames,
            total_read_frames: self.total_read_frames,
            stale_epoch_rejections: self.stale_epoch_rejections,
            dropped_on_disconnect: self.dropped_on_disconnect,
            total_rebinds: self.total_rebinds,
            consecutive_rebinds: self.consecutive_rebinds,
            max_rtt_ms: self.heartbeat.max_rtt_ms(),
        }
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), IpcRingError> {
        if now_ms < self.last_timestamp_ms {
            return Err(IpcRingError::TimestampRegression {
                last_ms: self.last_timestamp_ms,
                current_ms: now_ms,
            });
        }
        self.last_timestamp_ms = now_ms;
        Ok(())
    }

    fn record_audit(&mut self, now_ms: u64, message: String) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.insert(
            seq,
            AuditEntry {
                audit_seq: seq,
                timestamp_ms: now_ms,
                epoch: self.epoch,
                phase: self.phase,
                message,
            },
        );
    }

    fn validate_handshake(&self, handshake: &RebindHandshake) -> Result<(), IpcRingError> {
        if handshake.epoch != self.epoch {
            return Err(IpcRingError::EpochMismatch {
                target: self.epoch,
                actual: handshake.epoch,
            });
        }
        if handshake.host_pid == 0 || handshake.worker_pid == 0 {
            return Err(IpcRingError::HandshakeRejected(
                "宿主进程与插件工作进程编号必须均大于 0".to_string(),
            ));
        }
        if handshake.host_pid == handshake.worker_pid {
            return Err(IpcRingError::HandshakeRejected(
                "跨进程共享内存通道禁止宿主与工作进程使用相同进程编号".to_string(),
            ));
        }
        if handshake.slot_count != self.config.slot_count
            || handshake.slot_payload_bytes != self.config.slot_payload_bytes
        {
            return Err(IpcRingError::HandshakeRejected(
                "握手声明的环形队列槽位布局与通道规范不一致".to_string(),
            ));
        }
        if handshake.ordering_policy != self.config.ordering_policy {
            return Err(IpcRingError::HandshakeRejected(
                "握手声明的内存序围栏策略与通道规范不一致".to_string(),
            ));
        }
        if handshake.shm_segment_name.trim().is_empty() {
            return Err(IpcRingError::HandshakeRejected(
                "共享内存段名称不能为空".to_string(),
            ));
        }
        Ok(())
    }

    pub fn complete_handshake(
        &mut self,
        handshake: RebindHandshake,
        now_ms: u64,
    ) -> Result<(), IpcRingError> {
        self.advance_clock(now_ms)?;
        match self.phase {
            FencePhase::HandshakePending | FencePhase::Recovering => {}
            FencePhase::Quarantined => {
                return Err(IpcRingError::ChannelQuarantined(
                    "通道已熔断，必须先执行人工解除隔离".to_string(),
                ));
            }
            other => {
                return Err(IpcRingError::InvalidPhaseTransition {
                    from: other,
                    to: FencePhase::Active,
                    detail: "仅允许从待握手或断连恢复重绑态完成握手激活".to_string(),
                });
            }
        }
        self.validate_handshake(&handshake)?;
        self.host_pid = handshake.host_pid;
        self.worker_pid = handshake.worker_pid;
        self.shm_segment_name = handshake.shm_segment_name.clone();
        self.phase = FencePhase::Active;
        self.quiesce_started_at_ms = None;
        self.write_cursor = 0;
        self.read_cursor = 0;
        self.next_write_seq = 1;
        self.next_read_seq = 1;
        self.slots.clear();
        self.heartbeat.reset(now_ms);
        self.epoch_history.insert(
            self.epoch,
            EpochFenceRecord {
                epoch: self.epoch,
                phase: FencePhase::Active,
                host_pid: self.host_pid,
                worker_pid: self.worker_pid,
                shm_segment_name: handshake.shm_segment_name,
                opened_at_ms: now_ms,
                sealed_at_ms: None,
                summary: "代际围栏握手完成并激活".to_string(),
            },
        );
        self.record_audit(now_ms, format!("代际 {} 握手激活成功", self.epoch));
        Ok(())
    }

    pub fn push_frame(
        &mut self,
        frame: RingFrame,
        now_ms: u64,
    ) -> Result<WriteReceipt, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Active {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Active,
                detail: "仅活跃运行态允许生产者写入新帧".to_string(),
            });
        }
        if frame.epoch != self.epoch {
            self.stale_epoch_rejections = self.stale_epoch_rejections.saturating_add(1);
            return Err(IpcRingError::EpochMismatch {
                target: self.epoch,
                actual: frame.epoch,
            });
        }
        if frame.payload_bytes > self.config.slot_payload_bytes {
            return Err(IpcRingError::PayloadTooLarge {
                limit: self.config.slot_payload_bytes,
                actual: frame.payload_bytes,
            });
        }
        if frame.sequence != self.next_write_seq {
            return Err(IpcRingError::SequenceMismatch {
                target: self.next_write_seq,
                actual: frame.sequence,
            });
        }
        frame.verify_checksum()?;
        if self.slots.len() >= self.config.slot_count {
            return Err(IpcRingError::RingBufferFull {
                capacity: self.config.slot_count,
            });
        }
        let slot_index = (self.write_cursor as usize) & (self.config.slot_count - 1);
        self.write_cursor = self.write_cursor.saturating_add(1);
        self.next_write_seq = self.next_write_seq.saturating_add(1);
        self.total_written_frames = self.total_written_frames.saturating_add(1);
        let seq = frame.sequence;
        let epoch = frame.epoch;
        self.slots.push_back(frame);
        Ok(WriteReceipt {
            epoch,
            sequence: seq,
            slot_index,
            in_flight_after: self.slots.len(),
        })
    }

    pub fn inject_stale_frame_for_fence_verification(
        &mut self,
        frame: RingFrame,
    ) -> Result<(), IpcRingError> {
        if self.slots.len() >= self.config.slot_count {
            return Err(IpcRingError::RingBufferFull {
                capacity: self.config.slot_count,
            });
        }
        self.slots.push_back(frame);
        Ok(())
    }

    pub fn pop_frame(&mut self, now_ms: u64) -> Result<ReadOutcome, IpcRingError> {
        self.advance_clock(now_ms)?;
        match self.phase {
            FencePhase::Active | FencePhase::FenceQuiescing => {}
            other => {
                return Err(IpcRingError::InvalidPhaseTransition {
                    from: other,
                    to: FencePhase::Active,
                    detail: "当前阶段禁止消费环形队列数据".to_string(),
                });
            }
        }
        let frame = match self.slots.pop_front() {
            Some(item) => item,
            None => return Err(IpcRingError::RingBufferEmpty),
        };
        if frame.epoch < self.epoch {
            self.stale_epoch_rejections = self.stale_epoch_rejections.saturating_add(1);
            self.record_audit(
                now_ms,
                format!(
                    "拦截并丢弃过期代际帧：帧代际 {}，当前代际 {}",
                    frame.epoch, self.epoch
                ),
            );
            return Ok(ReadOutcome::StaleEpochDiscarded {
                frame_epoch: frame.epoch,
                active_epoch: self.epoch,
            });
        }
        if frame.epoch > self.epoch {
            let _ = self.trigger_disconnect(DisconnectReason::EpochMismatchViolation, now_ms);
            return Err(IpcRingError::EpochMismatch {
                target: self.epoch,
                actual: frame.epoch,
            });
        }
        if let Err(err) = frame.verify_checksum() {
            let _ = self.trigger_disconnect(DisconnectReason::ChecksumCorruption, now_ms);
            return Err(err);
        }
        if frame.sequence != self.next_read_seq {
            let target_seq = self.next_read_seq;
            let _ = self.trigger_disconnect(DisconnectReason::SequenceDiscontinuity, now_ms);
            return Err(IpcRingError::SequenceMismatch {
                target: target_seq,
                actual: frame.sequence,
            });
        }
        self.read_cursor = self.read_cursor.saturating_add(1);
        self.next_read_seq = self.next_read_seq.saturating_add(1);
        self.total_read_frames = self.total_read_frames.saturating_add(1);
        Ok(ReadOutcome::Delivered(frame))
    }

    pub fn record_heartbeat(
        &mut self,
        role: PeerRole,
        now_ms: u64,
        rtt_ms: Option<u64>,
    ) -> Result<(), IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Active && self.phase != FencePhase::FenceQuiescing {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Active,
                detail: "非运行态不接受心跳上报".to_string(),
            });
        }
        self.heartbeat.record_beat(role, now_ms, rtt_ms);
        Ok(())
    }

    pub fn mark_session_stabilized(&mut self, now_ms: u64) -> Result<(), IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Active {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Active,
                detail: "仅活跃运行态可确认会话恢复稳定".to_string(),
            });
        }
        self.consecutive_rebinds = 0;
        self.record_audit(now_ms, "会话健康稳定，连续重绑计数已清零".to_string());
        Ok(())
    }

    pub fn evaluate_liveness(&mut self, now_ms: u64) -> Result<LivenessStatus, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Active {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Active,
                detail: "仅活跃运行态可执行心跳活性评估".to_string(),
            });
        }
        let status = self.heartbeat.evaluate(
            now_ms,
            self.config.heartbeat_timeout_ms,
            self.config.max_missed_heartbeats,
        );
        if let LivenessStatus::TimedOut { .. } = status {
            let _ = self.trigger_disconnect(DisconnectReason::HeartbeatTimeout, now_ms);
        }
        Ok(status)
    }

    pub fn initiate_epoch_fence(
        &mut self,
        now_ms: u64,
        reason: String,
    ) -> Result<(), IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Active {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::FenceQuiescing,
                detail: "仅活跃运行态允许发起代际围栏静默排空".to_string(),
            });
        }
        self.phase = FencePhase::FenceQuiescing;
        self.quiesce_started_at_ms = Some(now_ms);
        if let Some(rec) = self.epoch_history.get_mut(&self.epoch) {
            rec.phase = FencePhase::FenceQuiescing;
            rec.summary = format!("发起围栏静默排空：{}", reason);
        }
        self.record_audit(
            now_ms,
            format!("发起代际 {} 围栏排空：{}", self.epoch, reason),
        );
        Ok(())
    }

    pub fn poll_fence_drain(&mut self, now_ms: u64) -> Result<FencePhase, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::FenceQuiescing {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::FenceSealed,
                detail: "仅围栏静默排空态允许轮询排空完成状态".to_string(),
            });
        }
        if self.slots.is_empty() {
            self.phase = FencePhase::FenceSealed;
            self.quiesce_started_at_ms = None;
            if let Some(rec) = self.epoch_history.get_mut(&self.epoch) {
                rec.phase = FencePhase::FenceSealed;
                rec.sealed_at_ms = Some(now_ms);
                rec.summary = "排空完成，代际围栏已封存".to_string();
            }
            self.record_audit(now_ms, format!("代际 {} 排空完成并封存", self.epoch));
            return Ok(FencePhase::FenceSealed);
        }
        let started = match self.quiesce_started_at_ms {
            Some(ts) => ts,
            None => now_ms,
        };
        if now_ms.saturating_sub(started) >= self.config.grace_drain_timeout_ms {
            let _ = self.trigger_disconnect(DisconnectReason::GraceDrainTimeout, now_ms);
            return Ok(FencePhase::Disconnected);
        }
        Ok(FencePhase::FenceQuiescing)
    }

    pub fn rotate_from_sealed(&mut self, now_ms: u64) -> Result<u64, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::FenceSealed {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Recovering,
                detail: "仅已封存代际允许推进至下一代际重绑".to_string(),
            });
        }
        self.epoch = self.epoch.saturating_add(1);
        self.phase = FencePhase::Recovering;
        self.write_cursor = 0;
        self.read_cursor = 0;
        self.next_write_seq = 1;
        self.next_read_seq = 1;
        self.slots.clear();
        self.record_audit(now_ms, format!("从封存态推进至新代际 {}", self.epoch));
        Ok(self.epoch)
    }

    pub fn trigger_disconnect(
        &mut self,
        reason: DisconnectReason,
        now_ms: u64,
    ) -> Result<RecoveryPlan, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase == FencePhase::Quarantined {
            return Err(IpcRingError::ChannelQuarantined(
                "通道已处于隔离熔断态，拒绝重复断连处理".to_string(),
            ));
        }
        let dropped = self.slots.len();
        self.slots.clear();
        self.dropped_on_disconnect = self.dropped_on_disconnect.saturating_add(dropped as u64);
        self.quiesce_started_at_ms = None;
        self.phase = FencePhase::Disconnected;
        self.last_disconnect_reason = Some(reason);
        if let Some(rec) = self.epoch_history.get_mut(&self.epoch) {
            rec.phase = FencePhase::Disconnected;
            rec.sealed_at_ms = Some(now_ms);
            rec.summary = format!("代际异常断连：{}", reason);
        }
        self.record_audit(
            now_ms,
            format!("触发断连（{}），已清空 {} 个未消费帧", reason, dropped),
        );
        let next_rebind_attempt = self.consecutive_rebinds.saturating_add(1);
        let action = if next_rebind_attempt > self.config.max_consecutive_rebinds {
            RecoveryAction::QuarantineChannel {
                reason: format!(
                    "连续重绑次数将超过上限 {}，触发隔离熔断",
                    self.config.max_consecutive_rebinds
                ),
            }
        } else {
            let shift = next_rebind_attempt.saturating_sub(1).min(6);
            let backoff_ms = self
                .config
                .heartbeat_timeout_ms
                .saturating_mul(1u64 << shift);
            RecoveryAction::RebindNextEpoch {
                next_epoch: self.epoch.saturating_add(1),
                silence_fill_blocks: 2u32.saturating_mul(next_rebind_attempt),
                backoff_ms,
            }
        };
        Ok(RecoveryPlan {
            channel_id: self.config.channel_id.clone(),
            broken_epoch: self.epoch,
            disconnect_reason: reason,
            dropped_frames: dropped,
            consecutive_rebinds: self.consecutive_rebinds,
            action,
        })
    }

    pub fn begin_recovery(&mut self, now_ms: u64) -> Result<RecoveryAction, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Disconnected {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Recovering,
                detail: "仅已断连态允许启动断连恢复流程".to_string(),
            });
        }
        let next_attempt = self.consecutive_rebinds.saturating_add(1);
        if next_attempt > self.config.max_consecutive_rebinds {
            self.phase = FencePhase::Quarantined;
            let msg = format!(
                "连续断连恢复达到上限 {} 次，通道已隔离熔断",
                self.config.max_consecutive_rebinds
            );
            self.record_audit(now_ms, msg.clone());
            return Ok(RecoveryAction::QuarantineChannel { reason: msg });
        }
        self.consecutive_rebinds = next_attempt;
        self.total_rebinds = self.total_rebinds.saturating_add(1);
        self.epoch = self.epoch.saturating_add(1);
        self.phase = FencePhase::Recovering;
        self.write_cursor = 0;
        self.read_cursor = 0;
        self.next_write_seq = 1;
        self.next_read_seq = 1;
        self.slots.clear();
        let shift = next_attempt.saturating_sub(1).min(6);
        let backoff_ms = self
            .config
            .heartbeat_timeout_ms
            .saturating_mul(1u64 << shift);
        let silence_fill_blocks = 2u32.saturating_mul(next_attempt);
        self.record_audit(
            now_ms,
            format!(
                "进入第 {} 次连续恢复，切换至代际 {} 等待重绑握手",
                next_attempt, self.epoch
            ),
        );
        Ok(RecoveryAction::RebindNextEpoch {
            next_epoch: self.epoch,
            silence_fill_blocks,
            backoff_ms,
        })
    }

    pub fn release_quarantine(
        &mut self,
        now_ms: u64,
        operator_note: String,
    ) -> Result<u64, IpcRingError> {
        self.advance_clock(now_ms)?;
        if self.phase != FencePhase::Quarantined {
            return Err(IpcRingError::InvalidPhaseTransition {
                from: self.phase,
                to: FencePhase::Recovering,
                detail: "仅隔离熔断态允许执行人工解除隔离".to_string(),
            });
        }
        self.consecutive_rebinds = 0;
        self.epoch = self.epoch.saturating_add(1);
        self.phase = FencePhase::Recovering;
        self.slots.clear();
        self.write_cursor = 0;
        self.read_cursor = 0;
        self.next_write_seq = 1;
        self.next_read_seq = 1;
        self.record_audit(
            now_ms,
            format!("人工解除隔离并推进至代际 {}：{}", self.epoch, operator_note),
        );
        Ok(self.epoch)
    }

    pub fn last_disconnect_reason(&self) -> Option<DisconnectReason> {
        self.last_disconnect_reason
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoordinatorHealthSnapshot {
    pub total_channels: usize,
    pub active_channels: usize,
    pub quiescing_channels: usize,
    pub recovering_channels: usize,
    pub disconnected_channels: usize,
    pub quarantined_channels: usize,
    pub total_shared_memory_bytes: usize,
    pub total_stale_rejections: u64,
    pub total_rebinds: u64,
}

#[derive(Clone, Debug, Default)]
pub struct IpcRingEpochCoordinator {
    channels: BTreeMap<String, SharedMemRingChannel>,
}

impl IpcRingEpochCoordinator {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_channel(
        &mut self,
        config: RingBufferConfig,
        now_ms: u64,
    ) -> Result<(), IpcRingError> {
        let id = config.channel_id.clone();
        if self.channels.contains_key(&id) {
            return Err(IpcRingError::ChannelAlreadyExists(id));
        }
        let channel = SharedMemRingChannel::new(config, now_ms)?;
        self.channels.insert(id, channel);
        Ok(())
    }

    pub fn channel(&self, channel_id: &str) -> Result<&SharedMemRingChannel, IpcRingError> {
        self.channels
            .get(channel_id)
            .ok_or_else(|| IpcRingError::ChannelNotFound(channel_id.to_string()))
    }

    pub fn channel_mut(
        &mut self,
        channel_id: &str,
    ) -> Result<&mut SharedMemRingChannel, IpcRingError> {
        self.channels
            .get_mut(channel_id)
            .ok_or_else(|| IpcRingError::ChannelNotFound(channel_id.to_string()))
    }

    pub fn channel_ids(&self) -> BTreeSet<String> {
        self.channels.keys().cloned().collect()
    }

    pub fn initiate_group_fence(
        &mut self,
        target_ids: &BTreeSet<String>,
        now_ms: u64,
        reason: &str,
    ) -> Result<BTreeSet<String>, IpcRingError> {
        for id in target_ids {
            if !self.channels.contains_key(id) {
                return Err(IpcRingError::ChannelNotFound(id.clone()));
            }
        }
        let mut fenced = BTreeSet::new();
        for id in target_ids {
            if let Some(ch) = self.channels.get_mut(id) {
                ch.initiate_epoch_fence(now_ms, reason.to_string())?;
                fenced.insert(id.clone());
            }
        }
        Ok(fenced)
    }

    pub fn health_snapshot(&self) -> CoordinatorHealthSnapshot {
        let mut active_channels = 0usize;
        let mut quiescing_channels = 0usize;
        let mut recovering_channels = 0usize;
        let mut disconnected_channels = 0usize;
        let mut quarantined_channels = 0usize;
        let mut total_shared_memory_bytes = 0usize;
        let mut total_stale_rejections = 0u64;
        let mut total_rebinds = 0u64;

        for ch in self.channels.values() {
            match ch.phase() {
                FencePhase::Active => active_channels += 1,
                FencePhase::FenceQuiescing | FencePhase::FenceSealed => quiescing_channels += 1,
                FencePhase::Recovering | FencePhase::HandshakePending => recovering_channels += 1,
                FencePhase::Disconnected | FencePhase::Uninitialized => disconnected_channels += 1,
                FencePhase::Quarantined => quarantined_channels += 1,
            }
            total_shared_memory_bytes =
                total_shared_memory_bytes.saturating_add(ch.config().total_shared_memory_bytes());
            let tele = ch.telemetry();
            total_stale_rejections =
                total_stale_rejections.saturating_add(tele.stale_epoch_rejections);
            total_rebinds = total_rebinds.saturating_add(tele.total_rebinds);
        }

        CoordinatorHealthSnapshot {
            total_channels: self.channels.len(),
            active_channels,
            quiescing_channels,
            recovering_channels,
            disconnected_channels,
            quarantined_channels,
            total_shared_memory_bytes,
            total_stale_rejections,
            total_rebinds,
        }
    }
}

#[cfg(test)]
mod tests;
