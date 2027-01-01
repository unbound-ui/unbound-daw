use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SHM_HEADER_MAGIC: [u8; 8] = *b"UBDAWSHM";
const PROTOCOL_MAJOR_VERSION: u16 = 1;
const PROTOCOL_MINOR_VERSION: u16 = 0;
const SHM_HEADER_SIZE_BYTES: usize = 128;
const CONTROL_RING_SIZE_BYTES: usize = 4096;
const MIN_ALIGNMENT_BYTES: usize = 64;
const MAX_ALIGNMENT_BYTES: usize = 4096;
const MAX_AUDIO_CHANNELS: u16 = 64;
const MIN_FRAME_CAPACITY: u32 = 32;
const MAX_FRAME_CAPACITY: u32 = 16_384;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_PARAMETER_SLOTS: u32 = 4_096;
const PARAMETER_ENTRY_BYTES: usize = 16;
const DEFAULT_HEARTBEAT_TIMEOUT_MS: u64 = 1_500;
const DEFAULT_CONTROL_TIMEOUT_MS: u64 = 500;
const DEFAULT_FAILURE_THRESHOLD: u32 = 3;
const DEFAULT_COOLDOWN_MS: u64 = 10_000;

pub fn shm_header_magic() -> [u8; 8] {
    SHM_HEADER_MAGIC
}

pub fn current_protocol_version() -> ProtocolVersion {
    ProtocolVersion {
        major: PROTOCOL_MAJOR_VERSION,
        minor: PROTOCOL_MINOR_VERSION,
    }
}

pub fn default_breaker_config() -> TimeoutCircuitBreakerConfig {
    TimeoutCircuitBreakerConfig {
        heartbeat_timeout_ms: DEFAULT_HEARTBEAT_TIMEOUT_MS,
        control_timeout_ms: DEFAULT_CONTROL_TIMEOUT_MS,
        failure_threshold: DEFAULT_FAILURE_THRESHOLD,
        cooldown_ms: DEFAULT_COOLDOWN_MS,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SandboxIpcErrorKind {
    InvalidShmHeader,
    LayoutConstraintViolation,
    DoubleBufferSlotConflict,
    ProtocolVersionIncompatible,
    GenerationMismatch,
    EnvelopeValidationFailed,
    HeartbeatTimeout,
    ControlCommandTimeout,
    CircuitBreakerOpen,
    SandboxProcessCrashed,
    BypassFallbackActive,
    ArithmeticOverflow,
}

impl SandboxIpcErrorKind {
    pub fn error_code(self) -> u32 {
        match self {
            Self::InvalidShmHeader => 1001,
            Self::LayoutConstraintViolation => 1002,
            Self::DoubleBufferSlotConflict => 1003,
            Self::ProtocolVersionIncompatible => 1004,
            Self::GenerationMismatch => 1005,
            Self::EnvelopeValidationFailed => 1006,
            Self::HeartbeatTimeout => 1007,
            Self::ControlCommandTimeout => 1008,
            Self::CircuitBreakerOpen => 1009,
            Self::SandboxProcessCrashed => 1010,
            Self::BypassFallbackActive => 1011,
            Self::ArithmeticOverflow => 1012,
        }
    }

    pub fn is_recoverable(self) -> bool {
        match self {
            Self::InvalidShmHeader
            | Self::LayoutConstraintViolation
            | Self::ProtocolVersionIncompatible
            | Self::ArithmeticOverflow => false,
            Self::DoubleBufferSlotConflict
            | Self::GenerationMismatch
            | Self::EnvelopeValidationFailed
            | Self::HeartbeatTimeout
            | Self::ControlCommandTimeout
            | Self::CircuitBreakerOpen
            | Self::SandboxProcessCrashed
            | Self::BypassFallbackActive => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxIpcError {
    kind: SandboxIpcErrorKind,
    code: u32,
    message: String,
    recoverable: bool,
}

impl SandboxIpcError {
    pub fn new(kind: SandboxIpcErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            code: kind.error_code(),
            message: message.into(),
            recoverable: kind.is_recoverable(),
        }
    }

    pub fn kind(&self) -> SandboxIpcErrorKind {
        self.kind
    }

    pub fn code(&self) -> u32 {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn is_recoverable(&self) -> bool {
        self.recoverable
    }
}

impl fmt::Display for SandboxIpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "错误码 {}：{}", self.code, self.message)
    }
}

impl Error for SandboxIpcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolVersion {
    pub major: u16,
    pub minor: u16,
}

impl ProtocolVersion {
    pub fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub fn validate_compatible(self, peer: Self) -> Result<(), SandboxIpcError> {
        if self.major != peer.major {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::ProtocolVersionIncompatible,
                format!(
                    "协议主版本不兼容，期望主版本 {}，实际收到主版本 {}",
                    self.major, peer.major
                ),
            ));
        }
        if peer.minor > self.minor {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::ProtocolVersionIncompatible,
                format!(
                    "协议次版本超出宿主支持上限，宿主支持最高次版本 {}，实际收到次版本 {}",
                    self.minor, peer.minor
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    Float32Planar,
    Float64Planar,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Float32Planar => 4,
            Self::Float64Planar => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShmLayoutConfig {
    pub header_magic: [u8; 8],
    pub protocol_version: ProtocolVersion,
    pub input_channels: u16,
    pub output_channels: u16,
    pub frame_capacity: u32,
    pub sample_rate_hz: u32,
    pub sample_format: SampleFormat,
    pub alignment_bytes: usize,
    pub parameter_slot_capacity: u32,
}

impl ShmLayoutConfig {
    pub fn validate(&self) -> Result<(), SandboxIpcError> {
        if self.header_magic != SHM_HEADER_MAGIC {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::InvalidShmHeader,
                "共享内存头部魔数校验失败，与宿主规范不匹配",
            ));
        }
        current_protocol_version().validate_compatible(self.protocol_version)?;
        if !self.alignment_bytes.is_power_of_two()
            || self.alignment_bytes < MIN_ALIGNMENT_BYTES
            || self.alignment_bytes > MAX_ALIGNMENT_BYTES
        {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "共享内存对齐边界非法，必须为 {} 至 {} 字节之间的二次幂，实际为 {} 字节",
                    MIN_ALIGNMENT_BYTES, MAX_ALIGNMENT_BYTES, self.alignment_bytes
                ),
            ));
        }
        if self.input_channels == 0 && self.output_channels == 0 {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                "输入与输出音频通道数不能同时为零",
            ));
        }
        if self.input_channels > MAX_AUDIO_CHANNELS || self.output_channels > MAX_AUDIO_CHANNELS {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "音频通道数超出上限 {}，当前输入 {} 通道、输出 {} 通道",
                    MAX_AUDIO_CHANNELS, self.input_channels, self.output_channels
                ),
            ));
        }
        if self.frame_capacity < MIN_FRAME_CAPACITY || self.frame_capacity > MAX_FRAME_CAPACITY {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "音频帧容量必须在 {} 至 {} 帧之间，实际为 {} 帧",
                    MIN_FRAME_CAPACITY, MAX_FRAME_CAPACITY, self.frame_capacity
                ),
            ));
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "采样率必须在 {} 至 {} 赫兹之间，实际为 {} 赫兹",
                    MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, self.sample_rate_hz
                ),
            ));
        }
        if self.parameter_slot_capacity > MAX_PARAMETER_SLOTS {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "参数同步槽位数量超出上限 {}，实际为 {}",
                    MAX_PARAMETER_SLOTS, self.parameter_slot_capacity
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferRegion {
    pub offset_bytes: usize,
    pub size_bytes: usize,
    pub aligned_end_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferSlotIndex {
    Front,
    Back,
}

impl BufferSlotIndex {
    pub fn flip(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
        }
    }

    pub fn as_usize(self) -> usize {
        match self {
            Self::Front => 0,
            Self::Back => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoubleBufferSlotLayout {
    pub slot_index: BufferSlotIndex,
    pub input_audio: BufferRegion,
    pub output_audio: BufferRegion,
    pub parameter_delta: BufferRegion,
    pub total_slot_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRegionLayout {
    pub header: BufferRegion,
    pub control_ring: BufferRegion,
    pub slot_front: DoubleBufferSlotLayout,
    pub slot_back: DoubleBufferSlotLayout,
    pub total_bytes: usize,
    pub alignment_bytes: usize,
    pub frame_capacity: u32,
}

fn align_up(value: usize, alignment: usize) -> Result<usize, SandboxIpcError> {
    let mask = alignment.checked_sub(1).ok_or_else(|| {
        SandboxIpcError::new(
            SandboxIpcErrorKind::ArithmeticOverflow,
            "计算对齐掩码时发生减法下溢",
        )
    })?;
    let added = value.checked_add(mask).ok_or_else(|| {
        SandboxIpcError::new(
            SandboxIpcErrorKind::ArithmeticOverflow,
            "计算共享内存对齐边界时发生整数溢出",
        )
    })?;
    Ok(added & !mask)
}

fn allocate_region(
    cursor: usize,
    size_bytes: usize,
    alignment: usize,
) -> Result<BufferRegion, SandboxIpcError> {
    let offset_bytes = align_up(cursor, alignment)?;
    let raw_end = offset_bytes.checked_add(size_bytes).ok_or_else(|| {
        SandboxIpcError::new(
            SandboxIpcErrorKind::ArithmeticOverflow,
            "计算共享内存区域结束偏移时发生整数溢出",
        )
    })?;
    let aligned_end_bytes = align_up(raw_end, alignment)?;
    Ok(BufferRegion {
        offset_bytes,
        size_bytes,
        aligned_end_bytes,
    })
}

fn compute_audio_bytes(
    channels: u16,
    frame_capacity: u32,
    sample_format: SampleFormat,
) -> Result<usize, SandboxIpcError> {
    let ch = usize::from(channels);
    let frames = usize::try_from(frame_capacity).map_err(|_| {
        SandboxIpcError::new(
            SandboxIpcErrorKind::ArithmeticOverflow,
            "帧容量无法转换为平台字节索引类型",
        )
    })?;
    let samples = ch.checked_mul(frames).ok_or_else(|| {
        SandboxIpcError::new(
            SandboxIpcErrorKind::ArithmeticOverflow,
            "音频通道与帧容量相乘时发生整数溢出",
        )
    })?;
    samples
        .checked_mul(sample_format.bytes_per_sample())
        .ok_or_else(|| {
            SandboxIpcError::new(
                SandboxIpcErrorKind::ArithmeticOverflow,
                "音频缓冲区字节大小计算发生整数溢出",
            )
        })
}

fn compute_slot_layout(
    slot_index: BufferSlotIndex,
    start_cursor: usize,
    input_bytes: usize,
    output_bytes: usize,
    param_bytes: usize,
    alignment: usize,
) -> Result<DoubleBufferSlotLayout, SandboxIpcError> {
    let input_audio = allocate_region(start_cursor, input_bytes, alignment)?;
    let output_audio = allocate_region(input_audio.aligned_end_bytes, output_bytes, alignment)?;
    let parameter_delta = allocate_region(output_audio.aligned_end_bytes, param_bytes, alignment)?;
    let total_slot_bytes = parameter_delta
        .aligned_end_bytes
        .checked_sub(input_audio.offset_bytes)
        .ok_or_else(|| {
            SandboxIpcError::new(
                SandboxIpcErrorKind::ArithmeticOverflow,
                "双缓冲槽位总长度计算发生下溢",
            )
        })?;
    Ok(DoubleBufferSlotLayout {
        slot_index,
        input_audio,
        output_audio,
        parameter_delta,
        total_slot_bytes,
    })
}

impl ShmRegionLayout {
    pub fn compute(config: &ShmLayoutConfig) -> Result<Self, SandboxIpcError> {
        config.validate()?;
        let alignment = config.alignment_bytes;
        let header = allocate_region(0, SHM_HEADER_SIZE_BYTES, alignment)?;
        let control_ring =
            allocate_region(header.aligned_end_bytes, CONTROL_RING_SIZE_BYTES, alignment)?;
        let input_bytes = compute_audio_bytes(
            config.input_channels,
            config.frame_capacity,
            config.sample_format,
        )?;
        let output_bytes = compute_audio_bytes(
            config.output_channels,
            config.frame_capacity,
            config.sample_format,
        )?;
        let param_slots = usize::try_from(config.parameter_slot_capacity).map_err(|_| {
            SandboxIpcError::new(
                SandboxIpcErrorKind::ArithmeticOverflow,
                "参数槽位数量无法转换为平台字节索引类型",
            )
        })?;
        let param_bytes = param_slots
            .checked_mul(PARAMETER_ENTRY_BYTES)
            .ok_or_else(|| {
                SandboxIpcError::new(
                    SandboxIpcErrorKind::ArithmeticOverflow,
                    "参数增量缓冲区字节大小计算发生整数溢出",
                )
            })?;
        let slot_front = compute_slot_layout(
            BufferSlotIndex::Front,
            control_ring.aligned_end_bytes,
            input_bytes,
            output_bytes,
            param_bytes,
            alignment,
        )?;
        let slot_back = compute_slot_layout(
            BufferSlotIndex::Back,
            slot_front.parameter_delta.aligned_end_bytes,
            input_bytes,
            output_bytes,
            param_bytes,
            alignment,
        )?;
        Ok(Self {
            header,
            control_ring,
            slot_front,
            slot_back,
            total_bytes: slot_back.parameter_delta.aligned_end_bytes,
            alignment_bytes: alignment,
            frame_capacity: config.frame_capacity,
        })
    }

    pub fn slot(&self, index: BufferSlotIndex) -> &DoubleBufferSlotLayout {
        match index {
            BufferSlotIndex::Front => &self.slot_front,
            BufferSlotIndex::Back => &self.slot_back,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotOwnership {
    Idle,
    HostWriting,
    PluginProcessing,
    ReadyForHostRead,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferState {
    host_write_slot: BufferSlotIndex,
    slot_ownership: [SlotOwnership; 2],
    slot_sequence: [u64; 2],
    published_sequence: u64,
    completed_sequence: u64,
    active_generation: u64,
}

impl DoubleBufferState {
    pub fn new(initial_generation: u64) -> Self {
        Self {
            host_write_slot: BufferSlotIndex::Front,
            slot_ownership: [SlotOwnership::Idle, SlotOwnership::Idle],
            slot_sequence: [0, 0],
            published_sequence: 0,
            completed_sequence: 0,
            active_generation: initial_generation,
        }
    }

    pub fn host_write_slot(&self) -> BufferSlotIndex {
        self.host_write_slot
    }

    pub fn ownership(&self, slot: BufferSlotIndex) -> SlotOwnership {
        self.slot_ownership[slot.as_usize()]
    }

    pub fn published_sequence(&self) -> u64 {
        self.published_sequence
    }

    pub fn completed_sequence(&self) -> u64 {
        self.completed_sequence
    }

    pub fn active_generation(&self) -> u64 {
        self.active_generation
    }

    pub fn reset_for_generation(&mut self, next_generation: u64) {
        self.host_write_slot = BufferSlotIndex::Front;
        self.slot_ownership = [SlotOwnership::Idle, SlotOwnership::Idle];
        self.slot_sequence = [0, 0];
        self.published_sequence = 0;
        self.completed_sequence = 0;
        self.active_generation = next_generation;
    }

    pub fn host_begin_write(
        &mut self,
        generation: u64,
    ) -> Result<(BufferSlotIndex, u64), SandboxIpcError> {
        self.verify_generation(generation)?;
        let idx = self.host_write_slot.as_usize();
        if self.slot_ownership[idx] != SlotOwnership::Idle {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::DoubleBufferSlotConflict,
                "目标写入槽位尚未空闲，无法开始写入新音频帧",
            ));
        }
        let next_seq = self.published_sequence.checked_add(1).ok_or_else(|| {
            SandboxIpcError::new(
                SandboxIpcErrorKind::ArithmeticOverflow,
                "双缓冲帧序号递增发生整数溢出",
            )
        })?;
        self.slot_ownership[idx] = SlotOwnership::HostWriting;
        self.slot_sequence[idx] = next_seq;
        Ok((self.host_write_slot, next_seq))
    }

    pub fn host_commit_and_swap(
        &mut self,
        generation: u64,
        frame_count: u32,
        frame_capacity: u32,
    ) -> Result<(BufferSlotIndex, u64), SandboxIpcError> {
        self.verify_generation(generation)?;
        if frame_count == 0 || frame_count > frame_capacity {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::LayoutConstraintViolation,
                format!(
                    "提交音频帧数非法，必须在 1 至 {} 之间，实际为 {}",
                    frame_capacity, frame_count
                ),
            ));
        }
        let submitted_slot = self.host_write_slot;
        let idx = submitted_slot.as_usize();
        if self.slot_ownership[idx] != SlotOwnership::HostWriting {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::DoubleBufferSlotConflict,
                "当前写入槽位未处于宿主写入状态，禁止提交切换",
            ));
        }
        let seq = self.slot_sequence[idx];
        self.slot_ownership[idx] = SlotOwnership::PluginProcessing;
        self.published_sequence = seq;
        self.host_write_slot = submitted_slot.flip();
        Ok((submitted_slot, seq))
    }

    pub fn plugin_complete_slot(
        &mut self,
        slot: BufferSlotIndex,
        generation: u64,
        sequence: u64,
    ) -> Result<(), SandboxIpcError> {
        self.verify_generation(generation)?;
        let idx = slot.as_usize();
        if self.slot_ownership[idx] != SlotOwnership::PluginProcessing {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::DoubleBufferSlotConflict,
                "指定槽位未处于插件处理状态，拒绝完成确认",
            ));
        }
        if self.slot_sequence[idx] != sequence {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::DoubleBufferSlotConflict,
                format!(
                    "双缓冲槽位帧序号失配，期望序号 {}，实际收到序号 {}",
                    self.slot_sequence[idx], sequence
                ),
            ));
        }
        self.slot_ownership[idx] = SlotOwnership::ReadyForHostRead;
        self.completed_sequence = sequence;
        Ok(())
    }

    pub fn host_consume_output(
        &mut self,
        slot: BufferSlotIndex,
        generation: u64,
    ) -> Result<u64, SandboxIpcError> {
        self.verify_generation(generation)?;
        let idx = slot.as_usize();
        if self.slot_ownership[idx] != SlotOwnership::ReadyForHostRead {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::DoubleBufferSlotConflict,
                "指定槽位尚未就绪，宿主无法读取输出音频帧",
            ));
        }
        let seq = self.slot_sequence[idx];
        self.slot_ownership[idx] = SlotOwnership::Idle;
        Ok(seq)
    }

    fn verify_generation(&self, generation: u64) -> Result<(), SandboxIpcError> {
        if generation != self.active_generation {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::GenerationMismatch,
                format!(
                    "双缓冲操作世代号失配，当前活跃世代为 {}，请求世代为 {}",
                    self.active_generation, generation
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SandboxLifecycleState {
    Unloaded,
    Loaded,
    Active,
    Bypassed,
    CrashedIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassReason {
    ManualRequest,
    HeartbeatTimeout,
    ControlTimeout,
    CircuitBreakerTripped,
    PluginProcessCrash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlPayload {
    LoadPlugin {
        plugin_id: String,
        layout_config: ShmLayoutConfig,
    },
    Activate {
        sample_rate_hz: u32,
        max_block_size: u32,
    },
    SyncParameters {
        changes: BTreeMap<u32, i64>,
        sample_offset: u32,
    },
    Heartbeat {
        sent_at_ms: u64,
        processed_frames: u64,
    },
    CrashIsolate {
        exit_code: i32,
        fault_detail: String,
    },
    BypassFallback {
        enabled: bool,
        reason: BypassReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlEnvelope {
    pub protocol_version: ProtocolVersion,
    pub generation: u64,
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub deadline_ms: u64,
    pub payload: ControlPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerState {
    Closed,
    Open { opened_at_ms: u64 },
    HalfOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeoutCircuitBreakerConfig {
    pub heartbeat_timeout_ms: u64,
    pub control_timeout_ms: u64,
    pub failure_threshold: u32,
    pub cooldown_ms: u64,
}

impl TimeoutCircuitBreakerConfig {
    pub fn validate(&self) -> Result<(), SandboxIpcError> {
        if self.heartbeat_timeout_ms == 0
            || self.control_timeout_ms == 0
            || self.failure_threshold == 0
            || self.cooldown_ms == 0
        {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::EnvelopeValidationFailed,
                "超时与熔断配置参数均必须大于零",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlActionOutcome {
    pub lifecycle: SandboxLifecycleState,
    pub breaker_state: CircuitBreakerState,
    pub generation: u64,
    pub applied_parameter_count: usize,
    pub bypass_reason: Option<BypassReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxSessionCoordinator {
    protocol_version: ProtocolVersion,
    generation: u64,
    last_sequence_id: u64,
    lifecycle: SandboxLifecycleState,
    loaded_plugin_id: Option<String>,
    active_layout: Option<ShmRegionLayout>,
    double_buffer: DoubleBufferState,
    breaker_config: TimeoutCircuitBreakerConfig,
    breaker_state: CircuitBreakerState,
    consecutive_failures: u32,
    last_heartbeat_ms: u64,
    synced_parameters: BTreeMap<u32, i64>,
    isolated_fault_codes: BTreeSet<i32>,
    active_bypass_reason: Option<BypassReason>,
}

impl SandboxSessionCoordinator {
    pub fn new(
        breaker_config: TimeoutCircuitBreakerConfig,
        started_at_ms: u64,
    ) -> Result<Self, SandboxIpcError> {
        breaker_config.validate()?;
        Ok(Self {
            protocol_version: current_protocol_version(),
            generation: 1,
            last_sequence_id: 0,
            lifecycle: SandboxLifecycleState::Unloaded,
            loaded_plugin_id: None,
            active_layout: None,
            double_buffer: DoubleBufferState::new(1),
            breaker_config,
            breaker_state: CircuitBreakerState::Closed,
            consecutive_failures: 0,
            last_heartbeat_ms: started_at_ms,
            synced_parameters: BTreeMap::new(),
            isolated_fault_codes: BTreeSet::new(),
            active_bypass_reason: None,
        })
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn lifecycle(&self) -> SandboxLifecycleState {
        self.lifecycle
    }

    pub fn breaker_state(&self) -> CircuitBreakerState {
        self.breaker_state
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    pub fn loaded_plugin_id(&self) -> Option<&str> {
        self.loaded_plugin_id.as_deref()
    }

    pub fn active_layout(&self) -> Option<&ShmRegionLayout> {
        self.active_layout.as_ref()
    }

    pub fn double_buffer(&self) -> &DoubleBufferState {
        &self.double_buffer
    }

    pub fn double_buffer_mut(&mut self) -> &mut DoubleBufferState {
        &mut self.double_buffer
    }

    pub fn synced_parameters(&self) -> &BTreeMap<u32, i64> {
        &self.synced_parameters
    }

    pub fn isolated_fault_codes(&self) -> &BTreeSet<i32> {
        &self.isolated_fault_codes
    }

    pub fn active_bypass_reason(&self) -> Option<BypassReason> {
        self.active_bypass_reason
    }

    pub fn try_advance_breaker_cooldown(&mut self, now_ms: u64) -> CircuitBreakerState {
        if let CircuitBreakerState::Open { opened_at_ms } = self.breaker_state {
            if now_ms.saturating_sub(opened_at_ms) >= self.breaker_config.cooldown_ms {
                self.breaker_state = CircuitBreakerState::HalfOpen;
            }
        }
        self.breaker_state
    }

    pub fn check_heartbeat_liveness(&mut self, now_ms: u64) -> Result<(), SandboxIpcError> {
        if self.lifecycle != SandboxLifecycleState::Active {
            return Ok(());
        }
        let elapsed = now_ms.saturating_sub(self.last_heartbeat_ms);
        if elapsed > self.breaker_config.heartbeat_timeout_ms {
            self.record_failure(now_ms, BypassReason::HeartbeatTimeout);
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::HeartbeatTimeout,
                format!(
                    "沙盒心跳超时，已失联 {} 毫秒，超过阈值 {} 毫秒，已切换至旁路回退",
                    elapsed, self.breaker_config.heartbeat_timeout_ms
                ),
            ));
        }
        Ok(())
    }

    pub fn record_control_timeout(&mut self, now_ms: u64) -> Result<(), SandboxIpcError> {
        self.record_failure(now_ms, BypassReason::ControlTimeout);
        Err(SandboxIpcError::new(
            SandboxIpcErrorKind::ControlCommandTimeout,
            format!(
                "控制指令执行超时，当前连续失败 {} 次，已触发安全回退策略",
                self.consecutive_failures
            ),
        ))
    }

    pub fn recover_next_generation(&mut self, now_ms: u64) -> Result<u64, SandboxIpcError> {
        self.try_advance_breaker_cooldown(now_ms);
        if let CircuitBreakerState::Open { .. } = self.breaker_state {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::CircuitBreakerOpen,
                "熔断器仍处于冷却期，暂不允许启动新世代沙盒恢复",
            ));
        }
        let next_generation = self.generation.checked_add(1).ok_or_else(|| {
            SandboxIpcError::new(
                SandboxIpcErrorKind::ArithmeticOverflow,
                "沙盒世代号递增发生整数溢出",
            )
        })?;
        self.generation = next_generation;
        self.last_sequence_id = 0;
        self.lifecycle = SandboxLifecycleState::Unloaded;
        self.loaded_plugin_id = None;
        self.active_layout = None;
        self.double_buffer.reset_for_generation(next_generation);
        self.synced_parameters.clear();
        self.active_bypass_reason = None;
        self.last_heartbeat_ms = now_ms;
        Ok(next_generation)
    }

    pub fn process_envelope(
        &mut self,
        envelope: &ControlEnvelope,
        now_ms: u64,
    ) -> Result<ControlActionOutcome, SandboxIpcError> {
        self.protocol_version
            .validate_compatible(envelope.protocol_version)?;
        if envelope.generation != self.generation {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::GenerationMismatch,
                format!(
                    "控制信封世代号失配，当前活跃世代为 {}，收到世代为 {}",
                    self.generation, envelope.generation
                ),
            ));
        }
        if envelope.sequence_id <= self.last_sequence_id {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::EnvelopeValidationFailed,
                format!(
                    "控制信封序号必须严格递增，上一次序号为 {}，收到序号为 {}",
                    self.last_sequence_id, envelope.sequence_id
                ),
            ));
        }
        if envelope.deadline_ms < envelope.timestamp_ms {
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::EnvelopeValidationFailed,
                "控制信封截止时间早于发送时间戳",
            ));
        }
        if now_ms > envelope.deadline_ms {
            self.record_failure(now_ms, BypassReason::ControlTimeout);
            return Err(SandboxIpcError::new(
                SandboxIpcErrorKind::ControlCommandTimeout,
                format!(
                    "控制信封已超过截止时间，当前时间 {} 毫秒，截止时间 {} 毫秒",
                    now_ms, envelope.deadline_ms
                ),
            ));
        }
        self.try_advance_breaker_cooldown(now_ms);
        let is_safety_control = matches!(
            envelope.payload,
            ControlPayload::CrashIsolate { .. } | ControlPayload::BypassFallback { .. }
        );
        if !is_safety_control {
            if let CircuitBreakerState::Open { .. } = self.breaker_state {
                return Err(SandboxIpcError::new(
                    SandboxIpcErrorKind::CircuitBreakerOpen,
                    "熔断器已打开，拒绝执行常规控制指令",
                ));
            }
            if self.lifecycle == SandboxLifecycleState::CrashedIsolated {
                return Err(SandboxIpcError::new(
                    SandboxIpcErrorKind::SandboxProcessCrashed,
                    "沙盒进程已处于崩溃隔离状态，必须先升级世代号恢复",
                ));
            }
        }
        let mut applied_parameter_count = 0usize;
        match &envelope.payload {
            ControlPayload::LoadPlugin {
                plugin_id,
                layout_config,
            } => {
                if plugin_id.trim().is_empty() {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "加载插件指令缺少有效的插件标识",
                    ));
                }
                if self.lifecycle != SandboxLifecycleState::Unloaded {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "当前生命周期状态不允许重复加载插件",
                    ));
                }
                let layout = ShmRegionLayout::compute(layout_config)?;
                self.loaded_plugin_id = Some(plugin_id.clone());
                self.active_layout = Some(layout);
                self.lifecycle = SandboxLifecycleState::Loaded;
                self.last_heartbeat_ms = now_ms;
            }
            ControlPayload::Activate {
                sample_rate_hz,
                max_block_size,
            } => {
                let layout = self.active_layout.as_ref().ok_or_else(|| {
                    SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "尚未加载插件与共享内存布局，无法激活沙盒会话",
                    )
                })?;
                if self.lifecycle != SandboxLifecycleState::Loaded {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "仅允许在已加载状态下执行激活指令",
                    ));
                }
                if *sample_rate_hz < MIN_SAMPLE_RATE_HZ || *sample_rate_hz > MAX_SAMPLE_RATE_HZ {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::LayoutConstraintViolation,
                        format!("激活采样率 {} 赫兹超出允许范围", sample_rate_hz),
                    ));
                }
                if *max_block_size == 0 || *max_block_size > layout.frame_capacity {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::LayoutConstraintViolation,
                        format!(
                            "激活块大小 {} 超出共享内存帧容量 {}",
                            max_block_size, layout.frame_capacity
                        ),
                    ));
                }
                self.lifecycle = SandboxLifecycleState::Active;
                self.active_bypass_reason = None;
                self.last_heartbeat_ms = now_ms;
                self.mark_success();
            }
            ControlPayload::SyncParameters {
                changes,
                sample_offset,
            } => {
                if self.lifecycle == SandboxLifecycleState::Bypassed {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::BypassFallbackActive,
                        "当前处于旁路回退模式，暂停参数同步写入",
                    ));
                }
                if self.lifecycle != SandboxLifecycleState::Active {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "仅允许在激活状态下同步插件参数",
                    ));
                }
                let layout = self.active_layout.as_ref().ok_or_else(|| {
                    SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "缺少有效共享内存布局，无法校验参数同步偏移",
                    )
                })?;
                if *sample_offset >= layout.frame_capacity {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::LayoutConstraintViolation,
                        format!(
                            "参数同步采样偏移 {} 越界，必须小于帧容量 {}",
                            sample_offset, layout.frame_capacity
                        ),
                    ));
                }
                for (param_id, scaled_value) in changes {
                    self.synced_parameters.insert(*param_id, *scaled_value);
                    applied_parameter_count += 1;
                }
                self.mark_success();
            }
            ControlPayload::Heartbeat {
                sent_at_ms,
                processed_frames: _,
            } => {
                if self.lifecycle != SandboxLifecycleState::Active
                    && self.lifecycle != SandboxLifecycleState::Loaded
                {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "当前生命周期状态不接受心跳保活报文",
                    ));
                }
                if *sent_at_ms > now_ms {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "心跳发送时间晚于宿主当前单调时钟",
                    ));
                }
                self.last_heartbeat_ms = now_ms;
                self.mark_success();
            }
            ControlPayload::CrashIsolate {
                exit_code,
                fault_detail,
            } => {
                if fault_detail.trim().is_empty() {
                    return Err(SandboxIpcError::new(
                        SandboxIpcErrorKind::EnvelopeValidationFailed,
                        "崩溃隔离上报缺少故障说明",
                    ));
                }
                self.isolated_fault_codes.insert(*exit_code);
                self.lifecycle = SandboxLifecycleState::CrashedIsolated;
                self.active_bypass_reason = Some(BypassReason::PluginProcessCrash);
                self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                if self.consecutive_failures >= self.breaker_config.failure_threshold {
                    self.breaker_state = CircuitBreakerState::Open {
                        opened_at_ms: now_ms,
                    };
                }
            }
            ControlPayload::BypassFallback { enabled, reason } => {
                if *enabled {
                    if self.lifecycle == SandboxLifecycleState::Unloaded {
                        return Err(SandboxIpcError::new(
                            SandboxIpcErrorKind::EnvelopeValidationFailed,
                            "未加载插件前无需启用旁路回退",
                        ));
                    }
                    self.lifecycle = SandboxLifecycleState::Bypassed;
                    self.active_bypass_reason = Some(*reason);
                } else {
                    if self.lifecycle != SandboxLifecycleState::Bypassed {
                        return Err(SandboxIpcError::new(
                            SandboxIpcErrorKind::EnvelopeValidationFailed,
                            "当前未处于旁路回退状态，无法解除旁路",
                        ));
                    }
                    if let CircuitBreakerState::Open { .. } = self.breaker_state {
                        return Err(SandboxIpcError::new(
                            SandboxIpcErrorKind::CircuitBreakerOpen,
                            "熔断器尚未冷却，禁止解除旁路回退",
                        ));
                    }
                    self.lifecycle = SandboxLifecycleState::Active;
                    self.active_bypass_reason = None;
                    self.last_heartbeat_ms = now_ms;
                    self.mark_success();
                }
            }
        }
        self.last_sequence_id = envelope.sequence_id;
        Ok(ControlActionOutcome {
            lifecycle: self.lifecycle,
            breaker_state: self.breaker_state,
            generation: self.generation,
            applied_parameter_count,
            bypass_reason: self.active_bypass_reason,
        })
    }

    fn record_failure(&mut self, now_ms: u64, reason: BypassReason) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if self.lifecycle == SandboxLifecycleState::Active
            || self.lifecycle == SandboxLifecycleState::Loaded
        {
            self.lifecycle = SandboxLifecycleState::Bypassed;
        }
        if self.consecutive_failures >= self.breaker_config.failure_threshold {
            self.breaker_state = CircuitBreakerState::Open {
                opened_at_ms: now_ms,
            };
            self.active_bypass_reason = Some(BypassReason::CircuitBreakerTripped);
        } else {
            self.active_bypass_reason = Some(reason);
        }
    }

    fn mark_success(&mut self) {
        self.consecutive_failures = 0;
        if self.breaker_state == CircuitBreakerState::HalfOpen {
            self.breaker_state = CircuitBreakerState::Closed;
        }
    }
}

#[cfg(test)]
mod tests;
