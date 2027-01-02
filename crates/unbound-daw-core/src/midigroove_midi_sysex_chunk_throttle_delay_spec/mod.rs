use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SYSEX_START_BYTE: u8 = 0xF0;
const SYSEX_END_BYTE: u8 = 0xF7;
const MAX_SYSEX_DATA_BYTE: u8 = 0x7F;
const DEFAULT_MIDI1_BAUD_BPS: u32 = 31_250;
const DEFAULT_MAX_CHUNK_BYTES: usize = 128;
const MIN_CHUNK_BYTES: usize = 8;
const MAX_CHUNK_BYTES: usize = 4_096;
const DEFAULT_INTER_CHUNK_DELAY_US: u64 = 10_000;
const MIN_INTER_CHUNK_DELAY_US: u64 = 500;
const MAX_INTER_CHUNK_DELAY_US: u64 = 500_000;
const DEFAULT_MAX_RETRIES: u8 = 3;
const MAX_ALLOWED_RETRIES: u8 = 10;
const DEFAULT_ACK_TIMEOUT_US: u64 = 100_000;
const MIN_ACK_TIMEOUT_US: u64 = 2_000;
const DEFAULT_BACKOFF_MULTIPLIER: u32 = 2;
const MAX_BACKOFF_MULTIPLIER: u32 = 4;
const DEFAULT_RECEIVER_BUFFER_BYTES: usize = 256;
const MAX_ALLOWED_IN_FLIGHT: usize = 8;
const MAX_TOTAL_PAYLOAD_BYTES: usize = 1_048_576;
const MAX_SESSIONS: usize = 64;
const BITS_PER_MIDI_BYTE: u64 = 10;
const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumMode {
    None,
    Roland7Bit,
    Xor7Bit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottlePolicy {
    FixedDelay,
    WireTimeAdaptive,
    BurstWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkState {
    Pending,
    InFlight,
    AwaitingAck,
    Acked,
    Retrying,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Idle,
    Streaming,
    Paused,
    Completed,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NackReason {
    ChecksumMismatch,
    BufferOverflow,
    SequenceGap,
    Timeout,
    DeviceBusy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExError {
    EmptyPayload,
    PayloadTooLarge {
        size: usize,
        limit: usize,
    },
    InvalidDataByte {
        index: usize,
        byte: u8,
    },
    InvalidFraming,
    InvalidConfig {
        detail: &'static str,
    },
    SessionNotFound {
        session_id: u64,
    },
    SessionLimitReached {
        limit: usize,
    },
    InvalidPhase {
        session_id: u64,
        phase: SessionPhase,
    },
    ChunkNotFound {
        sequence: u32,
    },
    ChecksumMismatch {
        expected: u8,
        actual: u8,
    },
    RetryExhausted {
        sequence: u32,
        max_retries: u8,
    },
    BufferCapacityExceeded {
        requested: usize,
        capacity: usize,
    },
    SessionIdOverflow,
}

impl fmt::Display for SysExError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPayload => write!(f, "SysEx 载荷不能为空"),
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "SysEx 载荷长度 {size} 超出最大限制 {limit}")
            }
            Self::InvalidDataByte { index, byte } => {
                write!(
                    f,
                    "SysEx 载荷第 {index} 字节 0x{byte:02X} 非法，必须为 7 位数据"
                )
            }
            Self::InvalidFraming => {
                write!(f, "SysEx 帧首尾字节不合法，必须以 0xF0 开始并以 0xF7 结束")
            }
            Self::InvalidConfig { detail } => write!(f, "SysEx 流控配置无效：{detail}"),
            Self::SessionNotFound { session_id } => {
                write!(f, "未找到编号为 {session_id} 的 SysEx 传输会话")
            }
            Self::SessionLimitReached { limit } => {
                write!(f, "SysEx 并发传输会话数已达上限 {limit}")
            }
            Self::InvalidPhase { session_id, phase } => {
                write!(
                    f,
                    "会话 {session_id} 当前处于 {phase:?} 阶段，不允许执行此操作"
                )
            }
            Self::ChunkNotFound { sequence } => write!(f, "未找到序号为 {sequence} 的 SysEx 分片"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "SysEx 分片校验和不匹配：期望 0x{expected:02X}，实际 0x{actual:02X}"
                )
            }
            Self::RetryExhausted {
                sequence,
                max_retries,
            } => {
                write!(f, "分片 {sequence} 已耗尽最大重传次数 {max_retries}")
            }
            Self::BufferCapacityExceeded {
                requested,
                capacity,
            } => {
                write!(f, "分片帧长度 {requested} 超出接收缓冲区容量 {capacity}")
            }
            Self::SessionIdOverflow => write!(f, "SysEx 会话编号已溢出"),
        }
    }
}

impl Error for SysExError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExThrottleConfig {
    pub max_chunk_bytes: usize,
    pub inter_chunk_delay_us: u64,
    pub wire_baud_bps: u32,
    pub policy: ThrottlePolicy,
    pub checksum_mode: ChecksumMode,
    pub max_retries: u8,
    pub ack_timeout_us: u64,
    pub backoff_multiplier: u32,
    pub max_in_flight: usize,
    pub receiver_buffer_bytes: usize,
    pub include_framing: bool,
}

impl Default for SysExThrottleConfig {
    fn default() -> Self {
        Self {
            max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
            inter_chunk_delay_us: DEFAULT_INTER_CHUNK_DELAY_US,
            wire_baud_bps: DEFAULT_MIDI1_BAUD_BPS,
            policy: ThrottlePolicy::WireTimeAdaptive,
            checksum_mode: ChecksumMode::Roland7Bit,
            max_retries: DEFAULT_MAX_RETRIES,
            ack_timeout_us: DEFAULT_ACK_TIMEOUT_US,
            backoff_multiplier: DEFAULT_BACKOFF_MULTIPLIER,
            max_in_flight: 1,
            receiver_buffer_bytes: DEFAULT_RECEIVER_BUFFER_BYTES,
            include_framing: true,
        }
    }
}

impl SysExThrottleConfig {
    pub fn validate(&self) -> Result<(), SysExError> {
        if self.max_chunk_bytes < MIN_CHUNK_BYTES || self.max_chunk_bytes > MAX_CHUNK_BYTES {
            return Err(SysExError::InvalidConfig {
                detail: "分片大小必须在允许范围内",
            });
        }
        if self.inter_chunk_delay_us < MIN_INTER_CHUNK_DELAY_US
            || self.inter_chunk_delay_us > MAX_INTER_CHUNK_DELAY_US
        {
            return Err(SysExError::InvalidConfig {
                detail: "包间延迟必须在允许范围内",
            });
        }
        if self.wire_baud_bps == 0 {
            return Err(SysExError::InvalidConfig {
                detail: "线路波特率必须大于零",
            });
        }
        if self.max_retries > MAX_ALLOWED_RETRIES {
            return Err(SysExError::InvalidConfig {
                detail: "最大重传次数超出上限",
            });
        }
        if self.ack_timeout_us < MIN_ACK_TIMEOUT_US {
            return Err(SysExError::InvalidConfig {
                detail: "确认超时时间过短",
            });
        }
        if self.backoff_multiplier == 0 || self.backoff_multiplier > MAX_BACKOFF_MULTIPLIER {
            return Err(SysExError::InvalidConfig {
                detail: "退避倍数必须在允许范围内",
            });
        }
        if self.max_in_flight == 0 || self.max_in_flight > MAX_ALLOWED_IN_FLIGHT {
            return Err(SysExError::InvalidConfig {
                detail: "在途分片窗口大小必须在允许范围内",
            });
        }
        let overhead = usize::from(self.include_framing) * 2
            + usize::from(self.checksum_mode != ChecksumMode::None);
        let max_frame_len = self.max_chunk_bytes.saturating_add(overhead);
        if self.receiver_buffer_bytes < max_frame_len {
            return Err(SysExError::BufferCapacityExceeded {
                requested: max_frame_len,
                capacity: self.receiver_buffer_bytes,
            });
        }
        Ok(())
    }

    pub fn wire_time_us(&self, byte_count: usize) -> u64 {
        if self.wire_baud_bps == 0 {
            return 0;
        }
        let total_bits = (byte_count as u64).saturating_mul(BITS_PER_MIDI_BYTE);
        let baud = u64::from(self.wire_baud_bps);
        let scaled = total_bits.saturating_mul(MICROS_PER_SECOND);
        scaled.saturating_add(baud.saturating_sub(1)) / baud
    }

    pub fn effective_delay_us(&self, frame_len: usize, attempt: u8) -> u64 {
        let base_delay = match self.policy {
            ThrottlePolicy::FixedDelay => self.inter_chunk_delay_us,
            ThrottlePolicy::WireTimeAdaptive => {
                self.inter_chunk_delay_us.max(self.wire_time_us(frame_len))
            }
            ThrottlePolicy::BurstWindow => {
                let half = self.inter_chunk_delay_us / 2;
                half.max(MIN_INTER_CHUNK_DELAY_US)
            }
        };
        if attempt <= 1 {
            return base_delay;
        }
        let shift_steps = u32::from(attempt.saturating_sub(1));
        let factor = u64::from(self.backoff_multiplier).saturating_pow(shift_steps);
        base_delay
            .saturating_mul(factor)
            .min(MAX_INTER_CHUNK_DELAY_US.saturating_mul(4))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExChunk {
    pub sequence: u32,
    pub total_chunks: u32,
    pub payload: Vec<u8>,
    pub frame: Vec<u8>,
    pub checksum: u8,
    pub state: ChunkState,
    pub attempts: u8,
    pub last_sent_us: Option<u64>,
    pub next_retry_us: Option<u64>,
    pub last_error: Option<NackReason>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SysExSessionStats {
    pub total_chunks: u32,
    pub acked_chunks: u32,
    pub retransmissions: u64,
    pub timeout_events: u64,
    pub checksum_failures: u64,
    pub total_bytes_sent: u64,
    pub total_delay_wait_us: u64,
    pub peak_in_flight: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExSession {
    pub session_id: u64,
    pub config: SysExThrottleConfig,
    pub phase: SessionPhase,
    pub chunks: BTreeMap<u32, SysExChunk>,
    pub in_flight_set: BTreeSet<u32>,
    pub next_allowed_send_us: u64,
    pub stats: SysExSessionStats,
    pub started_at_us: u64,
    pub completed_at_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendTicket {
    pub session_id: u64,
    pub sequence: u32,
    pub attempt: u8,
    pub frame: Vec<u8>,
    pub checksum: u8,
    pub scheduled_at_us: u64,
    pub ack_deadline_us: u64,
    pub next_allowed_after_us: u64,
}

#[derive(Debug, Clone, Default)]
pub struct SysExTransferManager {
    sessions: BTreeMap<u64, SysExSession>,
    next_session_id: u64,
}

pub fn validate_7bit_payload(payload: &[u8]) -> Result<(), SysExError> {
    if payload.is_empty() {
        return Err(SysExError::EmptyPayload);
    }
    if payload.len() > MAX_TOTAL_PAYLOAD_BYTES {
        return Err(SysExError::PayloadTooLarge {
            size: payload.len(),
            limit: MAX_TOTAL_PAYLOAD_BYTES,
        });
    }
    for (index, &byte) in payload.iter().enumerate() {
        if byte > MAX_SYSEX_DATA_BYTE {
            return Err(SysExError::InvalidDataByte { index, byte });
        }
    }
    Ok(())
}

pub fn compute_checksum(payload: &[u8], mode: ChecksumMode) -> u8 {
    match mode {
        ChecksumMode::None => 0,
        ChecksumMode::Roland7Bit => {
            let mut sum: u8 = 0;
            for &byte in payload {
                sum = sum.wrapping_add(byte & MAX_SYSEX_DATA_BYTE);
            }
            128u8.wrapping_sub(sum & MAX_SYSEX_DATA_BYTE) & MAX_SYSEX_DATA_BYTE
        }
        ChecksumMode::Xor7Bit => {
            let mut acc: u8 = 0;
            for &byte in payload {
                acc ^= byte & MAX_SYSEX_DATA_BYTE;
            }
            acc & MAX_SYSEX_DATA_BYTE
        }
    }
}

pub fn build_chunk_frame(
    payload: &[u8],
    mode: ChecksumMode,
    include_framing: bool,
) -> (Vec<u8>, u8) {
    let checksum = compute_checksum(payload, mode);
    let extra = usize::from(include_framing) * 2 + usize::from(mode != ChecksumMode::None);
    let mut frame = Vec::with_capacity(payload.len().saturating_add(extra));
    if include_framing {
        frame.push(SYSEX_START_BYTE);
    }
    frame.extend_from_slice(payload);
    if mode != ChecksumMode::None {
        frame.push(checksum);
    }
    if include_framing {
        frame.push(SYSEX_END_BYTE);
    }
    (frame, checksum)
}

impl SysExTransferManager {
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
            next_session_id: 1,
        }
    }

    pub fn default_config() -> SysExThrottleConfig {
        SysExThrottleConfig::default()
    }

    pub fn create_session(
        &mut self,
        raw_payload: &[u8],
        config: SysExThrottleConfig,
        now_us: u64,
    ) -> Result<u64, SysExError> {
        config.validate()?;
        validate_7bit_payload(raw_payload)?;
        if self.sessions.len() >= MAX_SESSIONS {
            return Err(SysExError::SessionLimitReached {
                limit: MAX_SESSIONS,
            });
        }
        let session_id = self.next_session_id;
        let next_id = self
            .next_session_id
            .checked_add(1)
            .ok_or(SysExError::SessionIdOverflow)?;
        self.next_session_id = next_id;

        let slice_len = config.max_chunk_bytes;
        let total_usize = raw_payload.len().div_ceil(slice_len);
        let total_chunks = u32::try_from(total_usize).map_err(|_| SysExError::PayloadTooLarge {
            size: raw_payload.len(),
            limit: MAX_TOTAL_PAYLOAD_BYTES,
        })?;

        let mut chunks = BTreeMap::new();
        for (idx, part) in raw_payload.chunks(slice_len).enumerate() {
            let sequence = u32::try_from(idx).map_err(|_| SysExError::PayloadTooLarge {
                size: raw_payload.len(),
                limit: MAX_TOTAL_PAYLOAD_BYTES,
            })?;
            let (frame, checksum) =
                build_chunk_frame(part, config.checksum_mode, config.include_framing);
            if frame.len() > config.receiver_buffer_bytes {
                return Err(SysExError::BufferCapacityExceeded {
                    requested: frame.len(),
                    capacity: config.receiver_buffer_bytes,
                });
            }
            chunks.insert(
                sequence,
                SysExChunk {
                    sequence,
                    total_chunks,
                    payload: part.to_vec(),
                    frame,
                    checksum,
                    state: ChunkState::Pending,
                    attempts: 0,
                    last_sent_us: None,
                    next_retry_us: None,
                    last_error: None,
                },
            );
        }

        let stats = SysExSessionStats {
            total_chunks,
            ..SysExSessionStats::default()
        };

        let session = SysExSession {
            session_id,
            config,
            phase: SessionPhase::Streaming,
            chunks,
            in_flight_set: BTreeSet::new(),
            next_allowed_send_us: now_us,
            stats,
            started_at_us: now_us,
            completed_at_us: None,
        };
        self.sessions.insert(session_id, session);
        Ok(session_id)
    }

    pub fn create_session_from_framed(
        &mut self,
        framed: &[u8],
        config: SysExThrottleConfig,
        now_us: u64,
    ) -> Result<u64, SysExError> {
        if framed.len() < 3 {
            return Err(SysExError::InvalidFraming);
        }
        if framed.first() != Some(&SYSEX_START_BYTE) || framed.last() != Some(&SYSEX_END_BYTE) {
            return Err(SysExError::InvalidFraming);
        }
        let inner = &framed[1..framed.len() - 1];
        self.create_session(inner, config, now_us)
    }

    pub fn poll_next_chunk(
        &mut self,
        session_id: u64,
        now_us: u64,
    ) -> Result<Option<SendTicket>, SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase != SessionPhase::Streaming {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        if session.in_flight_set.len() >= session.config.max_in_flight {
            return Ok(None);
        }
        if now_us < session.next_allowed_send_us {
            return Ok(None);
        }

        let mut candidate: Option<u32> = None;
        for (&seq, chunk) in &session.chunks {
            match chunk.state {
                ChunkState::Retrying => {
                    let ready_at = chunk.next_retry_us.unwrap_or(now_us);
                    if now_us >= ready_at {
                        candidate = Some(seq);
                        break;
                    }
                }
                ChunkState::Pending => {
                    if candidate.is_none() {
                        candidate = Some(seq);
                    }
                }
                _ => {}
            }
        }

        let Some(seq) = candidate else {
            return Ok(None);
        };
        let Some(chunk) = session.chunks.get_mut(&seq) else {
            return Err(SysExError::ChunkNotFound { sequence: seq });
        };

        let is_retry = chunk.attempts > 0;
        let next_attempt = chunk.attempts.saturating_add(1);
        chunk.attempts = next_attempt;
        chunk.state = ChunkState::AwaitingAck;
        chunk.last_sent_us = Some(now_us);
        chunk.next_retry_us = None;

        let delay_us = session
            .config
            .effective_delay_us(chunk.frame.len(), next_attempt);
        let ack_deadline_us = now_us.saturating_add(session.config.ack_timeout_us);
        let next_allowed_after_us = now_us.saturating_add(delay_us);

        session.in_flight_set.insert(seq);
        session.next_allowed_send_us = next_allowed_after_us;
        session.stats.total_bytes_sent = session
            .stats
            .total_bytes_sent
            .saturating_add(chunk.frame.len() as u64);
        session.stats.total_delay_wait_us =
            session.stats.total_delay_wait_us.saturating_add(delay_us);
        if is_retry {
            session.stats.retransmissions = session.stats.retransmissions.saturating_add(1);
        }
        if session.in_flight_set.len() > session.stats.peak_in_flight {
            session.stats.peak_in_flight = session.in_flight_set.len();
        }

        Ok(Some(SendTicket {
            session_id,
            sequence: seq,
            attempt: next_attempt,
            frame: chunk.frame.clone(),
            checksum: chunk.checksum,
            scheduled_at_us: now_us,
            ack_deadline_us,
            next_allowed_after_us,
        }))
    }

    pub fn ack_chunk(
        &mut self,
        session_id: u64,
        sequence: u32,
        now_us: u64,
    ) -> Result<SessionPhase, SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase == SessionPhase::Aborted {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        let chunk = session
            .chunks
            .get_mut(&sequence)
            .ok_or(SysExError::ChunkNotFound { sequence })?;
        if chunk.state != ChunkState::Acked {
            chunk.state = ChunkState::Acked;
            chunk.next_retry_us = None;
            chunk.last_error = None;
            session.stats.acked_chunks = session.stats.acked_chunks.saturating_add(1);
        }
        session.in_flight_set.remove(&sequence);
        if session.stats.acked_chunks >= session.stats.total_chunks {
            session.phase = SessionPhase::Completed;
            session.completed_at_us = Some(now_us);
        }
        Ok(session.phase)
    }

    pub fn nack_chunk(
        &mut self,
        session_id: u64,
        sequence: u32,
        reason: NackReason,
        now_us: u64,
    ) -> Result<ChunkState, SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase != SessionPhase::Streaming && session.phase != SessionPhase::Paused {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        let max_retries = session.config.max_retries;
        let max_attempts = max_retries.saturating_add(1);
        let chunk = session
            .chunks
            .get_mut(&sequence)
            .ok_or(SysExError::ChunkNotFound { sequence })?;

        session.in_flight_set.remove(&sequence);
        chunk.last_error = Some(reason);
        if reason == NackReason::ChecksumMismatch {
            session.stats.checksum_failures = session.stats.checksum_failures.saturating_add(1);
        }
        if reason == NackReason::Timeout {
            session.stats.timeout_events = session.stats.timeout_events.saturating_add(1);
        }

        if chunk.attempts >= max_attempts {
            chunk.state = ChunkState::Failed;
            chunk.next_retry_us = None;
            session.phase = SessionPhase::Aborted;
            return Err(SysExError::RetryExhausted {
                sequence,
                max_retries,
            });
        }

        let backoff = session
            .config
            .effective_delay_us(chunk.frame.len(), chunk.attempts.saturating_add(1));
        chunk.state = ChunkState::Retrying;
        chunk.next_retry_us = Some(now_us.saturating_add(backoff));
        Ok(chunk.state)
    }

    pub fn scan_timeouts(&mut self, session_id: u64, now_us: u64) -> Result<Vec<u32>, SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        let ack_timeout = session.config.ack_timeout_us;
        let max_retries = session.config.max_retries;
        let max_attempts = max_retries.saturating_add(1);
        let mut timed_out = Vec::new();
        let mut exhausted: Option<u32> = None;

        for &seq in &session.in_flight_set {
            if let Some(chunk) = session.chunks.get(&seq)
                && chunk.state == ChunkState::AwaitingAck
                && let Some(sent_at) = chunk.last_sent_us
                && now_us >= sent_at.saturating_add(ack_timeout)
            {
                timed_out.push(seq);
            }
        }

        for &seq in &timed_out {
            session.in_flight_set.remove(&seq);
            if let Some(chunk) = session.chunks.get_mut(&seq) {
                chunk.last_error = Some(NackReason::Timeout);
                session.stats.timeout_events = session.stats.timeout_events.saturating_add(1);
                if chunk.attempts >= max_attempts {
                    chunk.state = ChunkState::Failed;
                    chunk.next_retry_us = None;
                    session.phase = SessionPhase::Aborted;
                    exhausted = Some(seq);
                } else {
                    let backoff = session
                        .config
                        .effective_delay_us(chunk.frame.len(), chunk.attempts.saturating_add(1));
                    chunk.state = ChunkState::Retrying;
                    chunk.next_retry_us = Some(now_us.saturating_add(backoff));
                }
            }
        }

        if let Some(sequence) = exhausted {
            return Err(SysExError::RetryExhausted {
                sequence,
                max_retries,
            });
        }
        Ok(timed_out)
    }

    pub fn verify_chunk_frame(
        &self,
        frame: &[u8],
        mode: ChecksumMode,
        include_framing: bool,
    ) -> Result<Vec<u8>, SysExError> {
        let body = if include_framing {
            if frame.len() < 2
                || frame.first() != Some(&SYSEX_START_BYTE)
                || frame.last() != Some(&SYSEX_END_BYTE)
            {
                return Err(SysExError::InvalidFraming);
            }
            &frame[1..frame.len() - 1]
        } else {
            frame
        };

        let payload = if mode == ChecksumMode::None {
            body
        } else {
            if body.is_empty() {
                return Err(SysExError::EmptyPayload);
            }
            let Some((&actual_checksum, data)) = body.split_last() else {
                return Err(SysExError::EmptyPayload);
            };
            validate_7bit_payload(data)?;
            let expected_checksum = compute_checksum(data, mode);
            if actual_checksum != expected_checksum {
                return Err(SysExError::ChecksumMismatch {
                    expected: expected_checksum,
                    actual: actual_checksum,
                });
            }
            data
        };

        validate_7bit_payload(payload)?;
        Ok(payload.to_vec())
    }

    pub fn pause_session(&mut self, session_id: u64) -> Result<(), SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase != SessionPhase::Streaming {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        session.phase = SessionPhase::Paused;
        Ok(())
    }

    pub fn resume_session(&mut self, session_id: u64, now_us: u64) -> Result<(), SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase != SessionPhase::Paused {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        session.phase = SessionPhase::Streaming;
        if session.next_allowed_send_us < now_us {
            session.next_allowed_send_us = now_us;
        }
        Ok(())
    }

    pub fn abort_session(&mut self, session_id: u64) -> Result<(), SysExError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        session.phase = SessionPhase::Aborted;
        session.in_flight_set.clear();
        Ok(())
    }

    pub fn remove_session(&mut self, session_id: u64) -> Result<SysExSessionStats, SysExError> {
        let removed = self
            .sessions
            .remove(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        Ok(removed.stats)
    }

    pub fn get_session_phase(&self, session_id: u64) -> Result<SessionPhase, SysExError> {
        let session = self
            .sessions
            .get(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        Ok(session.phase)
    }

    pub fn get_session_stats(&self, session_id: u64) -> Result<SysExSessionStats, SysExError> {
        let session = self
            .sessions
            .get(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        Ok(session.stats)
    }

    pub fn active_session_ids(&self) -> BTreeSet<u64> {
        let mut ids = BTreeSet::new();
        for (&id, session) in &self.sessions {
            if session.phase == SessionPhase::Streaming || session.phase == SessionPhase::Paused {
                ids.insert(id);
            }
        }
        ids
    }

    pub fn reassemble_acked_payload(&self, session_id: u64) -> Result<Vec<u8>, SysExError> {
        let session = self
            .sessions
            .get(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        if session.phase != SessionPhase::Completed {
            return Err(SysExError::InvalidPhase {
                session_id,
                phase: session.phase,
            });
        }
        let mut output = Vec::new();
        for chunk in session.chunks.values() {
            output.extend_from_slice(&chunk.payload);
        }
        Ok(output)
    }

    pub fn estimate_total_duration_us(&self, session_id: u64) -> Result<u64, SysExError> {
        let session = self
            .sessions
            .get(&session_id)
            .ok_or(SysExError::SessionNotFound { session_id })?;
        let mut total: u64 = 0;
        for chunk in session.chunks.values() {
            let delay = session.config.effective_delay_us(chunk.frame.len(), 1);
            total = total.saturating_add(delay);
        }
        Ok(total)
    }
}

#[cfg(test)]
mod tests;
