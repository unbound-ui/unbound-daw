use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

pub const IPC_PROTOCOL_MAGIC: [u8; 8] = *b"UBDWIPC1";
pub const IPC_PROTOCOL_VERSION: u16 = 1;
pub const RING_HEADER_SIZE_BYTES: usize = 64;
pub const FRAME_HEADER_SIZE_BYTES: usize = 28;
pub const MAX_FRAME_PAYLOAD_BYTES: usize = 65_536;
pub const MIN_RING_CAPACITY_FRAMES: u32 = 4;
pub const MAX_RING_CAPACITY_FRAMES: u32 = 16_384;
pub const MAX_CRASH_SNAPSHOT_EVENTS: usize = 32;
pub const MAX_AUDIT_ENTRIES: usize = 256;
pub const DEFAULT_HEARTBEAT_INTERVAL_MS: u64 = 100;
pub const DEFAULT_HEARTBEAT_TIMEOUT_MS: u64 = 500;
pub const DEFAULT_MAX_MISSED_BEATS: u32 = 3;
pub const DEFAULT_INITIAL_BACKOFF_MS: u64 = 200;
pub const DEFAULT_MAX_BACKOFF_MS: u64 = 10_000;
pub const DEFAULT_MAX_RESTART_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxIpcError {
    InvalidMagic,
    UnsupportedVersion {
        actual: u16,
        expected: u16,
    },
    InvalidRingCapacity {
        capacity: u32,
    },
    RingBufferFull {
        used: u32,
        capacity: u32,
    },
    RingBufferEmpty,
    AtomicIndexCorrupted {
        write_index: u64,
        read_index: u64,
        capacity: u32,
    },
    FrameHeaderTruncated {
        actual: usize,
        expected: usize,
    },
    PayloadTooLarge {
        size: usize,
        limit: usize,
    },
    PayloadLengthMismatch {
        declared: usize,
        actual: usize,
    },
    ChecksumMismatch {
        expected: u32,
        actual: u32,
    },
    UnknownFrameKind {
        raw: u16,
    },
    SequenceRegression {
        previous: u64,
        current: u64,
    },
    InvalidWatchdogConfig,
    InvalidBackoffConfig,
    HeartbeatTimeRegression {
        last_ms: u64,
        now_ms: u64,
    },
    BoundaryViolation {
        reason: &'static str,
    },
    InvalidExtensionId,
    RestartBudgetExhausted {
        attempts: u32,
        max_attempts: u32,
    },
    IsolationStateBlocked,
    SnapshotEventOverflow {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for SandboxIpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "协议头魔数校验失败"),
            Self::UnsupportedVersion { actual, expected } => {
                write!(f, "协议版本不受支持：实际 {}，期望 {}", actual, expected)
            }
            Self::InvalidRingCapacity { capacity } => {
                write!(f, "共享内存环形缓冲区容量无效：{}", capacity)
            }
            Self::RingBufferFull { used, capacity } => {
                write!(f, "共享内存环形缓冲区已满：{}/{}", used, capacity)
            }
            Self::RingBufferEmpty => write!(f, "共享内存环形缓冲区为空"),
            Self::AtomicIndexCorrupted {
                write_index,
                read_index,
                capacity,
            } => write!(
                f,
                "无锁读写索引异常：写 {}，读 {}，容量 {}",
                write_index, read_index, capacity
            ),
            Self::FrameHeaderTruncated { actual, expected } => {
                write!(f, "消息帧头长度不足：实际 {}，期望 {}", actual, expected)
            }
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "消息帧载荷超出上限：实际 {}，上限 {}", size, limit)
            }
            Self::PayloadLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "消息帧载荷长度不一致：声明 {}，实际 {}",
                    declared, actual
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "消息帧校验和不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::UnknownFrameKind { raw } => write!(f, "未知的消息帧类型：{}", raw),
            Self::SequenceRegression { previous, current } => {
                write!(f, "消息帧序号发生回退：前值 {}，当前 {}", previous, current)
            }
            Self::InvalidWatchdogConfig => write!(f, "心跳看门狗配置参数无效"),
            Self::InvalidBackoffConfig => write!(f, "自动重启退避配置参数无效"),
            Self::HeartbeatTimeRegression { last_ms, now_ms } => {
                write!(f, "心跳时间戳发生回退：前值 {}，当前 {}", last_ms, now_ms)
            }
            Self::BoundaryViolation { reason } => write!(f, "沙箱进程边界策略拒绝：{}", reason),
            Self::InvalidExtensionId => write!(f, "扩展标识为空或包含非法字符"),
            Self::RestartBudgetExhausted {
                attempts,
                max_attempts,
            } => write!(f, "自动重启次数已达上限：{}/{}", attempts, max_attempts),
            Self::IsolationStateBlocked => write!(f, "当前处于故障隔离状态，禁止收发数据"),
            Self::SnapshotEventOverflow { count, limit } => {
                write!(f, "崩溃隔离快照事件数量超限：{}/{}", count, limit)
            }
        }
    }
}

impl Error for SandboxIpcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ProcessIsolationTier {
    InProcessDenied = 0,
    SubprocessRestricted = 1,
    SubprocessStrict = 2,
}

impl ProcessIsolationTier {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::InProcessDenied => "禁用进程内运行",
            Self::SubprocessRestricted => "受限子进程隔离",
            Self::SubprocessStrict => "严格子进程隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxCapabilityFlags(u32);

impl SandboxCapabilityFlags {
    pub const AUDIO_STEREO_IO: u32 = 1 << 0;
    pub const MIDI_EVENTS: u32 = 1 << 1;
    pub const TRANSPORT_READONLY: u32 = 1 << 2;
    pub const PRESET_STATE: u32 = 1 << 3;
    pub const OFFLINE_RENDER: u32 = 1 << 4;
    pub const ALLOWED_MASK: u32 = Self::AUDIO_STEREO_IO
        | Self::MIDI_EVENTS
        | Self::TRANSPORT_READONLY
        | Self::PRESET_STATE
        | Self::OFFLINE_RENDER;

    pub const FORBIDDEN_FILESYSTEM: u32 = 1 << 16;
    pub const FORBIDDEN_NETWORK: u32 = 1 << 17;
    pub const FORBIDDEN_SUBPROCESS: u32 = 1 << 18;
    pub const FORBIDDEN_DYNAMIC_LIB: u32 = 1 << 19;

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn has_forbidden_bits(self) -> bool {
        (self.0 & !Self::ALLOWED_MASK) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxBoundaryPolicy {
    pub extension_id: String,
    pub isolation_tier: ProcessIsolationTier,
    pub allowed_capabilities: SandboxCapabilityFlags,
    pub max_memory_bytes: u64,
    pub max_block_frames: u32,
    pub allow_ipc_channels: u16,
}

impl SandboxBoundaryPolicy {
    pub fn validate(&self) -> Result<(), SandboxIpcError> {
        if !is_valid_extension_id(&self.extension_id) {
            return Err(SandboxIpcError::InvalidExtensionId);
        }
        if self.isolation_tier == ProcessIsolationTier::InProcessDenied {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "禁止以进程内模式承载外部扩展",
            });
        }
        if self
            .allowed_capabilities
            .contains(SandboxCapabilityFlags::FORBIDDEN_FILESYSTEM)
        {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "禁止授予文件系统访问能力",
            });
        }
        if self
            .allowed_capabilities
            .contains(SandboxCapabilityFlags::FORBIDDEN_NETWORK)
        {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "禁止授予网络访问能力",
            });
        }
        if self
            .allowed_capabilities
            .contains(SandboxCapabilityFlags::FORBIDDEN_SUBPROCESS)
        {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "禁止授予子进程派生能力",
            });
        }
        if self
            .allowed_capabilities
            .contains(SandboxCapabilityFlags::FORBIDDEN_DYNAMIC_LIB)
        {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "禁止授予动态库加载能力",
            });
        }
        if self.allowed_capabilities.has_forbidden_bits() {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "包含未授权的扩展能力位",
            });
        }
        if self.max_memory_bytes == 0 {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "内存配额必须大于零",
            });
        }
        if self.max_block_frames == 0 || self.max_block_frames > 4096 {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "音频块帧数上限越界",
            });
        }
        if self.allow_ipc_channels == 0 || self.allow_ipc_channels > 8 {
            return Err(SandboxIpcError::BoundaryViolation {
                reason: "通信通道数量越界",
            });
        }
        Ok(())
    }

    pub const fn permits_capability(&self, flag: u32) -> bool {
        (flag & !SandboxCapabilityFlags::ALLOWED_MASK) == 0
            && self.allowed_capabilities.contains(flag)
    }

    pub fn policy_digest_hex(&self) -> String {
        let mut raw = Vec::with_capacity(64 + self.extension_id.len());
        raw.extend_from_slice(&(self.extension_id.len() as u32).to_be_bytes());
        raw.extend_from_slice(self.extension_id.as_bytes());
        raw.push(self.isolation_tier.as_u8());
        raw.extend_from_slice(&self.allowed_capabilities.bits().to_be_bytes());
        raw.extend_from_slice(&self.max_memory_bytes.to_be_bytes());
        raw.extend_from_slice(&self.max_block_frames.to_be_bytes());
        raw.extend_from_slice(&self.allow_ipc_channels.to_be_bytes());
        sha256_hex(&raw)
    }
}

fn is_valid_extension_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 96 {
        return false;
    }
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRingHeader {
    pub magic: [u8; 8],
    pub version: u16,
    pub flags: u16,
    pub capacity_frames: u32,
    pub frame_stride_bytes: u32,
    pub producer_pid: u32,
    pub consumer_pid: u32,
    pub session_epoch: u64,
    pub header_crc32: u32,
}

impl ShmRingHeader {
    pub fn validate_capacity(capacity: u32) -> Result<(), SandboxIpcError> {
        if !(MIN_RING_CAPACITY_FRAMES..=MAX_RING_CAPACITY_FRAMES).contains(&capacity)
            || !capacity.is_power_of_two()
        {
            return Err(SandboxIpcError::InvalidRingCapacity { capacity });
        }
        Ok(())
    }

    pub fn new(
        capacity_frames: u32,
        frame_stride_bytes: u32,
        producer_pid: u32,
        consumer_pid: u32,
        session_epoch: u64,
        flags: u16,
    ) -> Result<Self, SandboxIpcError> {
        Self::validate_capacity(capacity_frames)?;
        if frame_stride_bytes < FRAME_HEADER_SIZE_BYTES as u32
            || frame_stride_bytes as usize > FRAME_HEADER_SIZE_BYTES + MAX_FRAME_PAYLOAD_BYTES
        {
            return Err(SandboxIpcError::PayloadTooLarge {
                size: frame_stride_bytes as usize,
                limit: FRAME_HEADER_SIZE_BYTES + MAX_FRAME_PAYLOAD_BYTES,
            });
        }
        let mut header = Self {
            magic: IPC_PROTOCOL_MAGIC,
            version: IPC_PROTOCOL_VERSION,
            flags,
            capacity_frames,
            frame_stride_bytes,
            producer_pid,
            consumer_pid,
            session_epoch,
            header_crc32: 0,
        };
        let encoded = header.encode_without_crc();
        header.header_crc32 = crc32_ieee(&encoded[..36]);
        Ok(header)
    }

    fn encode_without_crc(&self) -> [u8; RING_HEADER_SIZE_BYTES] {
        let mut buf = [0u8; RING_HEADER_SIZE_BYTES];
        buf[0..8].copy_from_slice(&self.magic);
        buf[8..10].copy_from_slice(&self.version.to_le_bytes());
        buf[10..12].copy_from_slice(&self.flags.to_le_bytes());
        buf[12..16].copy_from_slice(&self.capacity_frames.to_le_bytes());
        buf[16..20].copy_from_slice(&self.frame_stride_bytes.to_le_bytes());
        buf[20..24].copy_from_slice(&self.producer_pid.to_le_bytes());
        buf[24..28].copy_from_slice(&self.consumer_pid.to_le_bytes());
        buf[28..36].copy_from_slice(&self.session_epoch.to_le_bytes());
        buf
    }

    pub fn encode(&self) -> [u8; RING_HEADER_SIZE_BYTES] {
        let mut buf = self.encode_without_crc();
        buf[36..40].copy_from_slice(&self.header_crc32.to_le_bytes());
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SandboxIpcError> {
        if bytes.len() < RING_HEADER_SIZE_BYTES {
            return Err(SandboxIpcError::FrameHeaderTruncated {
                actual: bytes.len(),
                expected: RING_HEADER_SIZE_BYTES,
            });
        }
        let mut magic = [0u8; 8];
        magic.copy_from_slice(&bytes[0..8]);
        if magic != IPC_PROTOCOL_MAGIC {
            return Err(SandboxIpcError::InvalidMagic);
        }
        let version = read_u16_le(bytes, 8)?;
        if version != IPC_PROTOCOL_VERSION {
            return Err(SandboxIpcError::UnsupportedVersion {
                actual: version,
                expected: IPC_PROTOCOL_VERSION,
            });
        }
        let flags = read_u16_le(bytes, 10)?;
        let capacity_frames = read_u32_le(bytes, 12)?;
        Self::validate_capacity(capacity_frames)?;
        let frame_stride_bytes = read_u32_le(bytes, 16)?;
        if frame_stride_bytes < FRAME_HEADER_SIZE_BYTES as u32
            || frame_stride_bytes as usize > FRAME_HEADER_SIZE_BYTES + MAX_FRAME_PAYLOAD_BYTES
        {
            return Err(SandboxIpcError::PayloadTooLarge {
                size: frame_stride_bytes as usize,
                limit: FRAME_HEADER_SIZE_BYTES + MAX_FRAME_PAYLOAD_BYTES,
            });
        }
        let producer_pid = read_u32_le(bytes, 20)?;
        let consumer_pid = read_u32_le(bytes, 24)?;
        let session_epoch = read_u64_le(bytes, 28)?;
        let header_crc32 = read_u32_le(bytes, 36)?;
        let computed = crc32_ieee(&bytes[0..36]);
        if computed != header_crc32 {
            return Err(SandboxIpcError::ChecksumMismatch {
                expected: header_crc32,
                actual: computed,
            });
        }
        Ok(Self {
            magic,
            version,
            flags,
            capacity_frames,
            frame_stride_bytes,
            producer_pid,
            consumer_pid,
            session_epoch,
            header_crc32,
        })
    }

    pub const fn slot_index(&self, monotonic_index: u64) -> usize {
        (monotonic_index as usize) & ((self.capacity_frames as usize).saturating_sub(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpscRingStats {
    pub write_index: u64,
    pub read_index: u64,
    pub used_slots: u32,
    pub drop_count: u64,
    pub capacity: u32,
}

pub struct SpscAtomicRing {
    capacity: u32,
    write_index: AtomicU64,
    read_index: AtomicU64,
    drop_count: AtomicU64,
    sequence_cursor: AtomicU64,
}

impl SpscAtomicRing {
    pub fn new(capacity: u32) -> Result<Self, SandboxIpcError> {
        ShmRingHeader::validate_capacity(capacity)?;
        Ok(Self {
            capacity,
            write_index: AtomicU64::new(0),
            read_index: AtomicU64::new(0),
            drop_count: AtomicU64::new(0),
            sequence_cursor: AtomicU64::new(0),
        })
    }

    pub const fn capacity(&self) -> u32 {
        self.capacity
    }

    pub fn validate_indices(&self) -> Result<(u64, u64), SandboxIpcError> {
        let read_idx = self.read_index.load(Ordering::Acquire);
        let write_idx = self.write_index.load(Ordering::Acquire);
        if write_idx < read_idx {
            return Err(SandboxIpcError::AtomicIndexCorrupted {
                write_index: write_idx,
                read_index: read_idx,
                capacity: self.capacity,
            });
        }
        let used = write_idx.saturating_sub(read_idx);
        if used > u64::from(self.capacity) {
            return Err(SandboxIpcError::AtomicIndexCorrupted {
                write_index: write_idx,
                read_index: read_idx,
                capacity: self.capacity,
            });
        }
        Ok((write_idx, read_idx))
    }

    pub fn available_to_read(&self) -> Result<u32, SandboxIpcError> {
        let (write_idx, read_idx) = self.validate_indices()?;
        Ok(write_idx.saturating_sub(read_idx) as u32)
    }

    pub fn available_to_write(&self) -> Result<u32, SandboxIpcError> {
        let used = self.available_to_read()?;
        Ok(self.capacity.saturating_sub(used))
    }

    pub fn try_reserve_write(&self) -> Result<(usize, u64), SandboxIpcError> {
        let (write_idx, read_idx) = self.validate_indices()?;
        let used = write_idx.saturating_sub(read_idx) as u32;
        if used >= self.capacity {
            self.drop_count.fetch_add(1, Ordering::Relaxed);
            return Err(SandboxIpcError::RingBufferFull {
                used,
                capacity: self.capacity,
            });
        }
        let slot = (write_idx as usize) & ((self.capacity as usize).saturating_sub(1));
        let next_seq = self.sequence_cursor.fetch_add(1, Ordering::Relaxed) + 1;
        self.write_index
            .store(write_idx.saturating_add(1), Ordering::Release);
        Ok((slot, next_seq))
    }

    pub fn try_commit_read(&self) -> Result<(usize, u64), SandboxIpcError> {
        let (write_idx, read_idx) = self.validate_indices()?;
        if write_idx == read_idx {
            return Err(SandboxIpcError::RingBufferEmpty);
        }
        let slot = (read_idx as usize) & ((self.capacity as usize).saturating_sub(1));
        self.read_index
            .store(read_idx.saturating_add(1), Ordering::Release);
        Ok((slot, read_idx))
    }

    pub fn inject_corrupted_indices(&self, write_index: u64, read_index: u64) {
        self.write_index.store(write_index, Ordering::Release);
        self.read_index.store(read_index, Ordering::Release);
    }

    pub fn reset(&self) {
        self.write_index.store(0, Ordering::Release);
        self.read_index.store(0, Ordering::Release);
        self.drop_count.store(0, Ordering::Relaxed);
        self.sequence_cursor.store(0, Ordering::Relaxed);
    }

    pub fn stats(&self) -> SpscRingStats {
        let write_idx = self.write_index.load(Ordering::Acquire);
        let read_idx = self.read_index.load(Ordering::Acquire);
        let used_slots = if write_idx >= read_idx {
            let diff = write_idx.saturating_sub(read_idx);
            diff.min(u64::from(u32::MAX)) as u32
        } else {
            0
        };
        SpscRingStats {
            write_index: write_idx,
            read_index: read_idx,
            used_slots,
            drop_count: self.drop_count.load(Ordering::Relaxed),
            capacity: self.capacity,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u16)]
pub enum IpcFrameKind {
    AudioBlock = 1,
    ParamUpdate = 2,
    MidiEvent = 3,
    HeartbeatPing = 4,
    HeartbeatPong = 5,
    ControlCommand = 6,
    FaultReport = 7,
    ShutdownNotice = 8,
}

impl IpcFrameKind {
    pub const fn as_u16(self) -> u16 {
        self as u16
    }

    pub fn from_u16(raw: u16) -> Result<Self, SandboxIpcError> {
        match raw {
            1 => Ok(Self::AudioBlock),
            2 => Ok(Self::ParamUpdate),
            3 => Ok(Self::MidiEvent),
            4 => Ok(Self::HeartbeatPing),
            5 => Ok(Self::HeartbeatPong),
            6 => Ok(Self::ControlCommand),
            7 => Ok(Self::FaultReport),
            8 => Ok(Self::ShutdownNotice),
            other => Err(SandboxIpcError::UnknownFrameKind { raw: other }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcFrameHeader {
    pub magic: [u8; 8],
    pub version: u16,
    pub kind: IpcFrameKind,
    pub sequence: u64,
    pub payload_len: u32,
    pub payload_crc32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcMessageFrame {
    pub header: IpcFrameHeader,
    pub payload: Vec<u8>,
}

impl IpcMessageFrame {
    pub fn new(
        kind: IpcFrameKind,
        sequence: u64,
        payload: Vec<u8>,
    ) -> Result<Self, SandboxIpcError> {
        if payload.len() > MAX_FRAME_PAYLOAD_BYTES {
            return Err(SandboxIpcError::PayloadTooLarge {
                size: payload.len(),
                limit: MAX_FRAME_PAYLOAD_BYTES,
            });
        }
        let payload_crc32 = crc32_ieee(&payload);
        Ok(Self {
            header: IpcFrameHeader {
                magic: IPC_PROTOCOL_MAGIC,
                version: IPC_PROTOCOL_VERSION,
                kind,
                sequence,
                payload_len: payload.len() as u32,
                payload_crc32,
            },
            payload,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, SandboxIpcError> {
        if self.payload.len() > MAX_FRAME_PAYLOAD_BYTES {
            return Err(SandboxIpcError::PayloadTooLarge {
                size: self.payload.len(),
                limit: MAX_FRAME_PAYLOAD_BYTES,
            });
        }
        let declared = self.header.payload_len as usize;
        if declared != self.payload.len() {
            return Err(SandboxIpcError::PayloadLengthMismatch {
                declared,
                actual: self.payload.len(),
            });
        }
        let mut out = Vec::with_capacity(FRAME_HEADER_SIZE_BYTES + self.payload.len());
        out.extend_from_slice(&self.header.magic);
        out.extend_from_slice(&self.header.version.to_le_bytes());
        out.extend_from_slice(&self.header.kind.as_u16().to_le_bytes());
        out.extend_from_slice(&self.header.sequence.to_le_bytes());
        out.extend_from_slice(&self.header.payload_len.to_le_bytes());
        out.extend_from_slice(&self.header.payload_crc32.to_le_bytes());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SandboxIpcError> {
        if bytes.len() < FRAME_HEADER_SIZE_BYTES {
            return Err(SandboxIpcError::FrameHeaderTruncated {
                actual: bytes.len(),
                expected: FRAME_HEADER_SIZE_BYTES,
            });
        }
        let mut magic = [0u8; 8];
        magic.copy_from_slice(&bytes[0..8]);
        if magic != IPC_PROTOCOL_MAGIC {
            return Err(SandboxIpcError::InvalidMagic);
        }
        let version = read_u16_le(bytes, 8)?;
        if version != IPC_PROTOCOL_VERSION {
            return Err(SandboxIpcError::UnsupportedVersion {
                actual: version,
                expected: IPC_PROTOCOL_VERSION,
            });
        }
        let kind = IpcFrameKind::from_u16(read_u16_le(bytes, 10)?)?;
        let sequence = read_u64_le(bytes, 12)?;
        let payload_len = read_u32_le(bytes, 20)?;
        let payload_crc32 = read_u32_le(bytes, 24)?;
        let declared = payload_len as usize;
        if declared > MAX_FRAME_PAYLOAD_BYTES {
            return Err(SandboxIpcError::PayloadTooLarge {
                size: declared,
                limit: MAX_FRAME_PAYLOAD_BYTES,
            });
        }
        let actual_payload = &bytes[FRAME_HEADER_SIZE_BYTES..];
        if actual_payload.len() != declared {
            return Err(SandboxIpcError::PayloadLengthMismatch {
                declared,
                actual: actual_payload.len(),
            });
        }
        let computed = crc32_ieee(actual_payload);
        if computed != payload_crc32 {
            return Err(SandboxIpcError::ChecksumMismatch {
                expected: payload_crc32,
                actual: computed,
            });
        }
        Ok(Self {
            header: IpcFrameHeader {
                magic,
                version,
                kind,
                sequence,
                payload_len,
                payload_crc32,
            },
            payload: actual_payload.to_vec(),
        })
    }

    pub fn validate_monotonic_sequence(
        &self,
        previous_sequence: u64,
    ) -> Result<(), SandboxIpcError> {
        if self.header.sequence <= previous_sequence {
            return Err(SandboxIpcError::SequenceRegression {
                previous: previous_sequence,
                current: self.header.sequence,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum SandboxHealthState {
    Healthy = 0,
    Degraded = 1,
    Restarting = 2,
    FaultIsolated = 3,
}

impl SandboxHealthState {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "正常运行",
            Self::Degraded => "降级旁通",
            Self::Restarting => "退避重启中",
            Self::FaultIsolated => "故障隔离",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub max_missed_beats: u32,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub max_restart_attempts: u32,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            heartbeat_timeout_ms: DEFAULT_HEARTBEAT_TIMEOUT_MS,
            max_missed_beats: DEFAULT_MAX_MISSED_BEATS,
            initial_backoff_ms: DEFAULT_INITIAL_BACKOFF_MS,
            max_backoff_ms: DEFAULT_MAX_BACKOFF_MS,
            max_restart_attempts: DEFAULT_MAX_RESTART_ATTEMPTS,
        }
    }
}

impl WatchdogConfig {
    pub fn validate(&self) -> Result<(), SandboxIpcError> {
        if self.heartbeat_interval_ms == 0
            || self.heartbeat_timeout_ms <= self.heartbeat_interval_ms
            || self.max_missed_beats == 0
        {
            return Err(SandboxIpcError::InvalidWatchdogConfig);
        }
        if self.initial_backoff_ms == 0
            || self.max_backoff_ms < self.initial_backoff_ms
            || self.max_restart_attempts == 0
        {
            return Err(SandboxIpcError::InvalidBackoffConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogDecision {
    Continue,
    EnterDegraded { missed_beats: u32 },
    ScheduleRestart { attempt: u32, delay_ms: u64 },
    IsolateFault { attempts: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatWatchdog {
    config: WatchdogConfig,
    state: SandboxHealthState,
    last_ping_ms: u64,
    last_pong_ms: u64,
    missed_beats: u32,
    restart_attempts: u32,
    next_restart_allowed_ms: u64,
    total_timeouts: u64,
    total_recoveries: u64,
}

impl HeartbeatWatchdog {
    pub fn new(config: WatchdogConfig, start_ms: u64) -> Result<Self, SandboxIpcError> {
        config.validate()?;
        Ok(Self {
            config,
            state: SandboxHealthState::Healthy,
            last_ping_ms: start_ms,
            last_pong_ms: start_ms,
            missed_beats: 0,
            restart_attempts: 0,
            next_restart_allowed_ms: start_ms,
            total_timeouts: 0,
            total_recoveries: 0,
        })
    }

    pub const fn state(&self) -> SandboxHealthState {
        self.state
    }

    pub const fn missed_beats(&self) -> u32 {
        self.missed_beats
    }

    pub const fn restart_attempts(&self) -> u32 {
        self.restart_attempts
    }

    pub const fn next_restart_allowed_ms(&self) -> u64 {
        self.next_restart_allowed_ms
    }

    pub const fn total_timeouts(&self) -> u64 {
        self.total_timeouts
    }

    pub const fn total_recoveries(&self) -> u64 {
        self.total_recoveries
    }

    pub fn ensure_data_plane_open(&self) -> Result<(), SandboxIpcError> {
        if self.state == SandboxHealthState::FaultIsolated {
            return Err(SandboxIpcError::IsolationStateBlocked);
        }
        Ok(())
    }

    pub fn record_ping(&mut self, now_ms: u64) -> Result<(), SandboxIpcError> {
        if now_ms < self.last_ping_ms {
            return Err(SandboxIpcError::HeartbeatTimeRegression {
                last_ms: self.last_ping_ms,
                now_ms,
            });
        }
        self.last_ping_ms = now_ms;
        Ok(())
    }

    pub fn record_pong(&mut self, now_ms: u64) -> Result<(), SandboxIpcError> {
        if now_ms < self.last_pong_ms {
            return Err(SandboxIpcError::HeartbeatTimeRegression {
                last_ms: self.last_pong_ms,
                now_ms,
            });
        }
        self.last_pong_ms = now_ms;
        if self.state == SandboxHealthState::Degraded
            || self.state == SandboxHealthState::Restarting
        {
            self.total_recoveries = self.total_recoveries.saturating_add(1);
        }
        if self.state != SandboxHealthState::FaultIsolated {
            self.state = SandboxHealthState::Healthy;
            self.missed_beats = 0;
            self.restart_attempts = 0;
        }
        Ok(())
    }

    pub fn compute_backoff_delay_ms(&self, attempt: u32) -> u64 {
        if attempt == 0 {
            return self.config.initial_backoff_ms;
        }
        let shift = attempt.saturating_sub(1).min(30);
        let multiplier = 1u64 << shift;
        self.config
            .initial_backoff_ms
            .saturating_mul(multiplier)
            .min(self.config.max_backoff_ms)
    }

    pub fn evaluate_tick(&mut self, now_ms: u64) -> Result<WatchdogDecision, SandboxIpcError> {
        if now_ms < self.last_pong_ms {
            return Err(SandboxIpcError::HeartbeatTimeRegression {
                last_ms: self.last_pong_ms,
                now_ms,
            });
        }
        if self.state == SandboxHealthState::FaultIsolated {
            return Ok(WatchdogDecision::IsolateFault {
                attempts: self.restart_attempts,
            });
        }
        let elapsed = now_ms.saturating_sub(self.last_pong_ms);
        if elapsed < self.config.heartbeat_timeout_ms {
            return Ok(WatchdogDecision::Continue);
        }
        self.missed_beats = self.missed_beats.saturating_add(1);
        self.total_timeouts = self.total_timeouts.saturating_add(1);
        if self.missed_beats < self.config.max_missed_beats {
            self.state = SandboxHealthState::Degraded;
            return Ok(WatchdogDecision::EnterDegraded {
                missed_beats: self.missed_beats,
            });
        }
        if self.restart_attempts >= self.config.max_restart_attempts {
            self.state = SandboxHealthState::FaultIsolated;
            return Ok(WatchdogDecision::IsolateFault {
                attempts: self.restart_attempts,
            });
        }
        let next_attempt = self.restart_attempts.saturating_add(1);
        let delay_ms = self.compute_backoff_delay_ms(next_attempt);
        self.restart_attempts = next_attempt;
        self.state = SandboxHealthState::Restarting;
        self.next_restart_allowed_ms = now_ms.saturating_add(delay_ms);
        Ok(WatchdogDecision::ScheduleRestart {
            attempt: next_attempt,
            delay_ms,
        })
    }

    pub fn mark_restart_attempt(&mut self, now_ms: u64) -> Result<u64, SandboxIpcError> {
        if self.restart_attempts >= self.config.max_restart_attempts {
            self.state = SandboxHealthState::FaultIsolated;
            return Err(SandboxIpcError::RestartBudgetExhausted {
                attempts: self.restart_attempts,
                max_attempts: self.config.max_restart_attempts,
            });
        }
        let next_attempt = self.restart_attempts.saturating_add(1);
        let delay_ms = self.compute_backoff_delay_ms(next_attempt);
        self.restart_attempts = next_attempt;
        self.state = SandboxHealthState::Restarting;
        self.next_restart_allowed_ms = now_ms.saturating_add(delay_ms);
        Ok(delay_ms)
    }

    pub fn force_isolate(&mut self, now_ms: u64) {
        self.state = SandboxHealthState::FaultIsolated;
        self.last_ping_ms = self.last_ping_ms.max(now_ms);
    }

    pub fn manual_recover(&mut self, now_ms: u64) -> Result<(), SandboxIpcError> {
        if now_ms < self.last_pong_ms {
            return Err(SandboxIpcError::HeartbeatTimeRegression {
                last_ms: self.last_pong_ms,
                now_ms,
            });
        }
        self.state = SandboxHealthState::Healthy;
        self.last_ping_ms = now_ms;
        self.last_pong_ms = now_ms;
        self.missed_beats = 0;
        self.restart_attempts = 0;
        self.next_restart_allowed_ms = now_ms;
        self.total_recoveries = self.total_recoveries.saturating_add(1);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u16)]
pub enum AuditEventKind {
    SessionStarted = 1,
    BoundaryChecked = 2,
    FrameRejected = 3,
    HeartbeatTimeout = 4,
    DegradedEntered = 5,
    RestartScheduled = 6,
    CrashIsolated = 7,
    ManualRecovered = 8,
}

impl AuditEventKind {
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub event_seq: u64,
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
    pub detail_code: u32,
}

#[derive(Debug, Default)]
pub struct SandboxAuditLedger {
    next_seq: u64,
    entries: BTreeMap<u64, AuditLogEntry>,
}

impl SandboxAuditLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn record(&mut self, timestamp_ms: u64, kind: AuditEventKind, detail_code: u32) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        let seq = self.next_seq;
        self.entries.insert(
            seq,
            AuditLogEntry {
                event_seq: seq,
                timestamp_ms,
                kind,
                detail_code,
            },
        );
        while self.entries.len() > MAX_AUDIT_ENTRIES {
            let Some(oldest) = self.entries.keys().next().copied() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        seq
    }

    pub fn recent(&self, limit: usize) -> Vec<AuditLogEntry> {
        let cap = limit.min(MAX_CRASH_SNAPSHOT_EVENTS);
        if cap == 0 {
            return Vec::new();
        }
        let mut out: Vec<AuditLogEntry> = self.entries.values().rev().take(cap).cloned().collect();
        out.reverse();
        out
    }

    pub fn ledger_digest_hex(&self) -> String {
        let mut raw = Vec::with_capacity(self.entries.len().saturating_mul(24));
        for entry in self.entries.values() {
            raw.extend_from_slice(&entry.event_seq.to_be_bytes());
            raw.extend_from_slice(&entry.timestamp_ms.to_be_bytes());
            raw.extend_from_slice(&entry.kind.as_u16().to_be_bytes());
            raw.extend_from_slice(&entry.detail_code.to_be_bytes());
        }
        sha256_hex(&raw)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashIsolationSnapshot {
    pub extension_id: String,
    pub captured_at_ms: u64,
    pub health_state: SandboxHealthState,
    pub last_sequence: u64,
    pub ring_stats: SpscRingStats,
    pub missed_beats: u32,
    pub restart_attempts: u32,
    pub error_summary: String,
    pub recent_events: Vec<AuditLogEntry>,
    pub audit_sha256_hex: String,
}

impl CrashIsolationSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        extension_id: String,
        captured_at_ms: u64,
        health_state: SandboxHealthState,
        last_sequence: u64,
        ring_stats: SpscRingStats,
        missed_beats: u32,
        restart_attempts: u32,
        error_summary: String,
        recent_events: Vec<AuditLogEntry>,
    ) -> Result<Self, SandboxIpcError> {
        if !is_valid_extension_id(&extension_id) {
            return Err(SandboxIpcError::InvalidExtensionId);
        }
        if recent_events.len() > MAX_CRASH_SNAPSHOT_EVENTS {
            return Err(SandboxIpcError::SnapshotEventOverflow {
                count: recent_events.len(),
                limit: MAX_CRASH_SNAPSHOT_EVENTS,
            });
        }
        let mut snapshot = Self {
            extension_id,
            captured_at_ms,
            health_state,
            last_sequence,
            ring_stats,
            missed_beats,
            restart_attempts,
            error_summary,
            recent_events,
            audit_sha256_hex: String::new(),
        };
        snapshot.audit_sha256_hex = snapshot.compute_audit_hash();
        Ok(snapshot)
    }

    pub fn compute_audit_hash(&self) -> String {
        let mut buf = Vec::with_capacity(256);
        buf.extend_from_slice(&(self.extension_id.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.extension_id.as_bytes());
        buf.extend_from_slice(&self.captured_at_ms.to_be_bytes());
        buf.push(self.health_state.as_u8());
        buf.extend_from_slice(&self.last_sequence.to_be_bytes());
        buf.extend_from_slice(&self.ring_stats.write_index.to_be_bytes());
        buf.extend_from_slice(&self.ring_stats.read_index.to_be_bytes());
        buf.extend_from_slice(&self.ring_stats.used_slots.to_be_bytes());
        buf.extend_from_slice(&self.ring_stats.drop_count.to_be_bytes());
        buf.extend_from_slice(&self.ring_stats.capacity.to_be_bytes());
        buf.extend_from_slice(&self.missed_beats.to_be_bytes());
        buf.extend_from_slice(&self.restart_attempts.to_be_bytes());
        buf.extend_from_slice(&(self.error_summary.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.error_summary.as_bytes());
        buf.extend_from_slice(&(self.recent_events.len() as u32).to_be_bytes());
        for entry in &self.recent_events {
            buf.extend_from_slice(&entry.event_seq.to_be_bytes());
            buf.extend_from_slice(&entry.timestamp_ms.to_be_bytes());
            buf.extend_from_slice(&entry.kind.as_u16().to_be_bytes());
            buf.extend_from_slice(&entry.detail_code.to_be_bytes());
        }
        sha256_hex(&buf)
    }

    pub fn verify_integrity(&self) -> bool {
        self.audit_sha256_hex == self.compute_audit_hash()
    }
}

pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= u32::from(*byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

pub fn sha256_digest(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0usize;
    while offset < padded.len() {
        let mut w = [0u32; 64];
        let mut i = 0usize;
        while i < 16 {
            let base = offset + i * 4;
            w[i] = u32::from_be_bytes([
                padded[base],
                padded[base + 1],
                padded[base + 2],
                padded[base + 3],
            ]);
            i += 1;
        }
        let mut j = 16usize;
        while j < 64 {
            let s0 = w[j - 15].rotate_right(7) ^ w[j - 15].rotate_right(18) ^ (w[j - 15] >> 3);
            let s1 = w[j - 2].rotate_right(17) ^ w[j - 2].rotate_right(19) ^ (w[j - 2] >> 10);
            w[j] = w[j - 16]
                .wrapping_add(s0)
                .wrapping_add(w[j - 7])
                .wrapping_add(s1);
            j += 1;
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        let mut k_idx = 0usize;
        while k_idx < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[k_idx])
                .wrapping_add(w[k_idx]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
            k_idx += 1;
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
        offset += 64;
    }

    let mut out = [0u8; 32];
    let mut word_idx = 0usize;
    while word_idx < 8 {
        out[word_idx * 4..word_idx * 4 + 4].copy_from_slice(&h[word_idx].to_be_bytes());
        word_idx += 1;
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256_digest(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, SandboxIpcError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(SandboxIpcError::FrameHeaderTruncated {
            actual: bytes.len(),
            expected: offset + 2,
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, SandboxIpcError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(SandboxIpcError::FrameHeaderTruncated {
            actual: bytes.len(),
            expected: offset + 4,
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, SandboxIpcError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(SandboxIpcError::FrameHeaderTruncated {
            actual: bytes.len(),
            expected: offset + 8,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
