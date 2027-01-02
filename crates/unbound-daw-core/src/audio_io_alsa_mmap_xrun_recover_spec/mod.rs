use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaStreamDirection {
    Playback,
    Capture,
}

impl AlsaStreamDirection {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Playback => "playback",
            Self::Capture => "capture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaPcmState {
    Open,
    Setup,
    Prepared,
    Running,
    Xrun,
    Draining,
    Suspended,
    Disconnected,
}

impl AlsaPcmState {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Setup => "setup",
            Self::Prepared => "prepared",
            Self::Running => "running",
            Self::Xrun => "xrun",
            Self::Draining => "draining",
            Self::Suspended => "suspended",
            Self::Disconnected => "disconnected",
        }
    }

    pub fn allows_mmap_io(self) -> bool {
        matches!(self, Self::Prepared | Self::Running | Self::Draining)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaSampleFormat {
    U8,
    S16Le,
    S24ThreeLe,
    S32Le,
    F32Le,
}

impl AlsaSampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::S16Le => 2,
            Self::S24ThreeLe => 3,
            Self::S32Le => 4,
            Self::F32Le => 4,
        }
    }

    pub fn silence_byte(self) -> u8 {
        match self {
            Self::U8 => 0x80,
            Self::S16Le | Self::S24ThreeLe | Self::S32Le | Self::F32Le => 0x00,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaErrnoCode {
    Epipe,
    Estrpipe,
    Enodev,
    Ebadfd,
    Eagain,
    Eio,
    Other(i32),
}

impl AlsaErrnoCode {
    pub fn from_raw(code: i32) -> Self {
        let abs_code = code.saturating_abs();
        match abs_code {
            32 => Self::Epipe,
            86 => Self::Estrpipe,
            19 => Self::Enodev,
            77 => Self::Ebadfd,
            11 => Self::Eagain,
            5 => Self::Eio,
            other => Self::Other(other),
        }
    }

    pub fn raw_errno(self) -> i32 {
        match self {
            Self::Epipe => 32,
            Self::Estrpipe => 86,
            Self::Enodev => 19,
            Self::Ebadfd => 77,
            Self::Eagain => 11,
            Self::Eio => 5,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunKind {
    Underrun,
    Overrun,
    Suspended,
    DeviceDisconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunTriggerSource {
    ErrnoEpipe,
    ErrnoEstrpipe,
    ErrnoEnodev,
    PointerThresholdExceeded,
    StateFlagXrun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaMmapXrunError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidPeriodGeometry {
        period_frames: u64,
        period_count: u64,
    },
    BufferSizeOverflow,
    InvalidBoundary {
        boundary_frames: u64,
        buffer_frames: u64,
    },
    InvalidThreshold {
        field: &'static str,
        value: u64,
        limit: u64,
    },
    PointerOutOfBoundary {
        hw_ptr: u64,
        appl_ptr: u64,
        boundary_frames: u64,
    },
    SilenceFramesExceedBuffer {
        requested_frames: u64,
        buffer_frames: u64,
    },
    RingBufferSliceTooSmall {
        required_bytes: usize,
        actual_bytes: usize,
    },
    InvalidRecoveryPolicy {
        reason: &'static str,
    },
    InvalidStateTransition {
        from: AlsaPcmState,
        to: AlsaPcmState,
    },
    NoActiveXrunDetected,
    MissingRingBufferForSilenceFill,
    RecoveryBudgetExhausted {
        consecutive_xruns: u32,
        max_consecutive_xruns: u32,
    },
}

impl fmt::Display for AlsaMmapXrunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率配置非法：当前值 {} 赫兹超出允许范围（8000 至 768000 赫兹）",
                    sample_rate_hz
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数配置非法：当前值 {} 超出允许范围（1 至 128 声道）",
                    channels
                )
            }
            Self::InvalidPeriodGeometry {
                period_frames,
                period_count,
            } => {
                write!(
                    f,
                    "环形缓冲区周期几何参数非法：单周期帧数为 {}，周期数为 {}，要求单周期帧数大于零且周期数不少于二",
                    period_frames, period_count
                )
            }
            Self::BufferSizeOverflow => {
                write!(f, "环形缓冲区帧数或字节数计算发生算术溢出")
            }
            Self::InvalidBoundary {
                boundary_frames,
                buffer_frames,
            } => {
                write!(
                    f,
                    "指针回绕边界非法：边界值 {} 必须不小于缓冲区总帧数 {} 且为其整数倍",
                    boundary_frames, buffer_frames
                )
            }
            Self::InvalidThreshold {
                field,
                value,
                limit,
            } => {
                write!(
                    f,
                    "阈值参数 {} 非法：当前值 {} 与允许约束 {} 冲突",
                    field, value, limit
                )
            }
            Self::PointerOutOfBoundary {
                hw_ptr,
                appl_ptr,
                boundary_frames,
            } => {
                write!(
                    f,
                    "环形缓冲区指针越界：硬件指针 {} 或应用指针 {} 未严格小于回绕边界 {}",
                    hw_ptr, appl_ptr, boundary_frames
                )
            }
            Self::SilenceFramesExceedBuffer {
                requested_frames,
                buffer_frames,
            } => {
                write!(
                    f,
                    "静音填充请求帧数 {} 超过环形缓冲区总帧数 {}",
                    requested_frames, buffer_frames
                )
            }
            Self::RingBufferSliceTooSmall {
                required_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "环形缓冲区内存切片容量不足：需要至少 {} 字节，实际仅提供 {} 字节",
                    required_bytes, actual_bytes
                )
            }
            Self::InvalidRecoveryPolicy { reason } => {
                write!(f, "恢复策略配置非法：{}", reason)
            }
            Self::InvalidStateTransition { from, to } => {
                write!(
                    f,
                    "状态机迁移非法：无法从状态 {} 直接切换至状态 {}",
                    from.as_code(),
                    to.as_code()
                )
            }
            Self::NoActiveXrunDetected => {
                write!(
                    f,
                    "当前检测报告未发现欠载、过载或挂起异常，无需生成恢复计划"
                )
            }
            Self::MissingRingBufferForSilenceFill => {
                write!(
                    f,
                    "恢复计划包含播放预填充静音步骤，但未提供环形缓冲区写入切片"
                )
            }
            Self::RecoveryBudgetExhausted {
                consecutive_xruns,
                max_consecutive_xruns,
            } => {
                write!(
                    f,
                    "连续异常恢复次数已耗尽：当前连续次数 {} 已达到上限 {}",
                    consecutive_xruns, max_consecutive_xruns
                )
            }
        }
    }
}

impl Error for AlsaMmapXrunError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaMmapRingConfig {
    pub direction: AlsaStreamDirection,
    pub sample_format: AlsaSampleFormat,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub period_frames: u64,
    pub period_count: u64,
    pub start_threshold_frames: u64,
    pub stop_threshold_frames: u64,
    pub avail_min_frames: u64,
    pub boundary_frames: u64,
    pub silence_threshold_frames: u64,
    pub silence_size_frames: u64,
}

impl AlsaMmapRingConfig {
    pub fn buffer_frames(&self) -> Option<u64> {
        self.period_frames.checked_mul(self.period_count)
    }

    pub fn frame_bytes(&self) -> Option<usize> {
        usize::from(self.channels).checked_mul(self.sample_format.bytes_per_sample())
    }

    pub fn buffer_bytes(&self) -> Option<usize> {
        let frames = usize::try_from(self.buffer_frames()?).ok()?;
        frames.checked_mul(self.frame_bytes()?)
    }

    pub fn validate(&self) -> Result<(), AlsaMmapXrunError> {
        if !(8_000..=768_000).contains(&self.sample_rate_hz) {
            return Err(AlsaMmapXrunError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > 128 {
            return Err(AlsaMmapXrunError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.period_frames == 0 || self.period_count < 2 {
            return Err(AlsaMmapXrunError::InvalidPeriodGeometry {
                period_frames: self.period_frames,
                period_count: self.period_count,
            });
        }
        let buffer_frames = match self.buffer_frames() {
            Some(v) => v,
            None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
        };
        if self.buffer_bytes().is_none() {
            return Err(AlsaMmapXrunError::BufferSizeOverflow);
        }
        if self.boundary_frames < buffer_frames || self.boundary_frames % buffer_frames != 0 {
            return Err(AlsaMmapXrunError::InvalidBoundary {
                boundary_frames: self.boundary_frames,
                buffer_frames,
            });
        }
        if self.avail_min_frames == 0 || self.avail_min_frames > buffer_frames {
            return Err(AlsaMmapXrunError::InvalidThreshold {
                field: "最小可用帧阈值",
                value: self.avail_min_frames,
                limit: buffer_frames,
            });
        }
        if self.start_threshold_frames == 0 || self.start_threshold_frames > self.boundary_frames {
            return Err(AlsaMmapXrunError::InvalidThreshold {
                field: "启动阈值",
                value: self.start_threshold_frames,
                limit: self.boundary_frames,
            });
        }
        if self.stop_threshold_frames < buffer_frames
            || self.stop_threshold_frames > self.boundary_frames
        {
            return Err(AlsaMmapXrunError::InvalidThreshold {
                field: "停止阈值",
                value: self.stop_threshold_frames,
                limit: self.boundary_frames,
            });
        }
        if self.silence_threshold_frames > buffer_frames {
            return Err(AlsaMmapXrunError::InvalidThreshold {
                field: "静音触发阈值",
                value: self.silence_threshold_frames,
                limit: buffer_frames,
            });
        }
        if self.silence_size_frames > self.boundary_frames {
            return Err(AlsaMmapXrunError::InvalidThreshold {
                field: "静音填充长度",
                value: self.silence_size_frames,
                limit: self.boundary_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlsaMmapRingPointers {
    pub hw_ptr: u64,
    pub appl_ptr: u64,
}

impl AlsaMmapRingPointers {
    pub fn zero() -> Self {
        Self {
            hw_ptr: 0,
            appl_ptr: 0,
        }
    }

    pub fn validate(&self, config: &AlsaMmapRingConfig) -> Result<(), AlsaMmapXrunError> {
        config.validate()?;
        if self.hw_ptr >= config.boundary_frames || self.appl_ptr >= config.boundary_frames {
            return Err(AlsaMmapXrunError::PointerOutOfBoundary {
                hw_ptr: self.hw_ptr,
                appl_ptr: self.appl_ptr,
                boundary_frames: config.boundary_frames,
            });
        }
        Ok(())
    }

    pub fn avail_frames(&self, config: &AlsaMmapRingConfig) -> Result<u64, AlsaMmapXrunError> {
        self.validate(config)?;
        let buffer_frames = match config.buffer_frames() {
            Some(v) => v,
            None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
        };
        let boundary = i128::from(config.boundary_frames);
        let avail = match config.direction {
            AlsaStreamDirection::Playback => {
                let mut diff =
                    i128::from(self.hw_ptr) + i128::from(buffer_frames) - i128::from(self.appl_ptr);
                if diff < 0 {
                    diff += boundary;
                } else if diff >= boundary {
                    diff -= boundary;
                }
                diff
            }
            AlsaStreamDirection::Capture => {
                let mut diff = i128::from(self.hw_ptr) - i128::from(self.appl_ptr);
                if diff < 0 {
                    diff += boundary;
                }
                diff
            }
        };
        match u64::try_from(avail) {
            Ok(v) => Ok(v),
            Err(_) => Err(AlsaMmapXrunError::BufferSizeOverflow),
        }
    }

    pub fn delay_frames(&self, config: &AlsaMmapRingConfig) -> Result<u64, AlsaMmapXrunError> {
        self.validate(config)?;
        let boundary = i128::from(config.boundary_frames);
        let delay = match config.direction {
            AlsaStreamDirection::Playback => {
                let mut diff = i128::from(self.appl_ptr) - i128::from(self.hw_ptr);
                if diff < 0 {
                    diff += boundary;
                }
                diff
            }
            AlsaStreamDirection::Capture => {
                let mut diff = i128::from(self.hw_ptr) - i128::from(self.appl_ptr);
                if diff < 0 {
                    diff += boundary;
                }
                diff
            }
        };
        match u64::try_from(delay) {
            Ok(v) => Ok(v),
            Err(_) => Err(AlsaMmapXrunError::BufferSizeOverflow),
        }
    }

    pub fn advance_appl(
        &mut self,
        config: &AlsaMmapRingConfig,
        frames: u64,
    ) -> Result<(), AlsaMmapXrunError> {
        self.validate(config)?;
        let next =
            (u128::from(self.appl_ptr) + u128::from(frames)) % u128::from(config.boundary_frames);
        match u64::try_from(next) {
            Ok(v) => {
                self.appl_ptr = v;
                Ok(())
            }
            Err(_) => Err(AlsaMmapXrunError::BufferSizeOverflow),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunDetectionReport {
    pub detected: bool,
    pub kind: Option<XrunKind>,
    pub trigger: Option<XrunTriggerSource>,
    pub avail_frames: u64,
    pub deficit_frames: u64,
    pub observed_state: AlsaPcmState,
}

pub fn detect_xrun(
    config: &AlsaMmapRingConfig,
    state: AlsaPcmState,
    pointers: &AlsaMmapRingPointers,
    last_errno: Option<AlsaErrnoCode>,
) -> Result<XrunDetectionReport, AlsaMmapXrunError> {
    let avail_frames = pointers.avail_frames(config)?;
    let buffer_frames = match config.buffer_frames() {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    let xrun_kind = match config.direction {
        AlsaStreamDirection::Playback => XrunKind::Underrun,
        AlsaStreamDirection::Capture => XrunKind::Overrun,
    };

    if matches!(last_errno, Some(AlsaErrnoCode::Enodev)) || state == AlsaPcmState::Disconnected {
        return Ok(XrunDetectionReport {
            detected: true,
            kind: Some(XrunKind::DeviceDisconnected),
            trigger: Some(XrunTriggerSource::ErrnoEnodev),
            avail_frames,
            deficit_frames: 0,
            observed_state: AlsaPcmState::Disconnected,
        });
    }

    if matches!(last_errno, Some(AlsaErrnoCode::Estrpipe)) || state == AlsaPcmState::Suspended {
        return Ok(XrunDetectionReport {
            detected: true,
            kind: Some(XrunKind::Suspended),
            trigger: Some(XrunTriggerSource::ErrnoEstrpipe),
            avail_frames,
            deficit_frames: 0,
            observed_state: AlsaPcmState::Suspended,
        });
    }

    if matches!(last_errno, Some(AlsaErrnoCode::Epipe)) {
        return Ok(XrunDetectionReport {
            detected: true,
            kind: Some(xrun_kind),
            trigger: Some(XrunTriggerSource::ErrnoEpipe),
            avail_frames,
            deficit_frames: avail_frames.saturating_sub(buffer_frames),
            observed_state: AlsaPcmState::Xrun,
        });
    }

    if state == AlsaPcmState::Xrun {
        return Ok(XrunDetectionReport {
            detected: true,
            kind: Some(xrun_kind),
            trigger: Some(XrunTriggerSource::StateFlagXrun),
            avail_frames,
            deficit_frames: avail_frames.saturating_sub(buffer_frames),
            observed_state: AlsaPcmState::Xrun,
        });
    }

    if state == AlsaPcmState::Running && avail_frames >= config.stop_threshold_frames {
        let deficit = avail_frames
            .saturating_sub(config.stop_threshold_frames)
            .saturating_add(1);
        return Ok(XrunDetectionReport {
            detected: true,
            kind: Some(xrun_kind),
            trigger: Some(XrunTriggerSource::PointerThresholdExceeded),
            avail_frames,
            deficit_frames: deficit,
            observed_state: AlsaPcmState::Xrun,
        });
    }

    Ok(XrunDetectionReport {
        detected: false,
        kind: None,
        trigger: None,
        avail_frames,
        deficit_frames: 0,
        observed_state: state,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceSegment {
    pub offset_frames: u64,
    pub frame_count: u64,
    pub byte_offset: usize,
    pub byte_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceFillPlan {
    pub direction: AlsaStreamDirection,
    pub silence_byte: u8,
    pub total_frames: u64,
    pub total_bytes: usize,
    pub segments: Vec<SilenceSegment>,
    pub wraps_ring: bool,
}

pub fn plan_silence_fill(
    config: &AlsaMmapRingConfig,
    start_ptr_frames: u64,
    requested_frames: u64,
) -> Result<SilenceFillPlan, AlsaMmapXrunError> {
    config.validate()?;
    let buffer_frames = match config.buffer_frames() {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    if requested_frames > buffer_frames {
        return Err(AlsaMmapXrunError::SilenceFramesExceedBuffer {
            requested_frames,
            buffer_frames,
        });
    }
    let frame_bytes = match config.frame_bytes() {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    let silence_byte = config.sample_format.silence_byte();
    if requested_frames == 0 {
        return Ok(SilenceFillPlan {
            direction: config.direction,
            silence_byte,
            total_frames: 0,
            total_bytes: 0,
            segments: Vec::new(),
            wraps_ring: false,
        });
    }

    let offset_frames = start_ptr_frames % buffer_frames;
    let tail_capacity = buffer_frames - offset_frames;
    let mut segments = Vec::new();
    let wraps_ring = requested_frames > tail_capacity;

    let first_frames = requested_frames.min(tail_capacity);
    let first_byte_offset = match usize::try_from(offset_frames)
        .ok()
        .and_then(|f| f.checked_mul(frame_bytes))
    {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    let first_byte_len = match usize::try_from(first_frames)
        .ok()
        .and_then(|f| f.checked_mul(frame_bytes))
    {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    segments.push(SilenceSegment {
        offset_frames,
        frame_count: first_frames,
        byte_offset: first_byte_offset,
        byte_len: first_byte_len,
    });

    let mut total_bytes = first_byte_len;
    if wraps_ring {
        let second_frames = requested_frames - first_frames;
        let second_byte_len = match usize::try_from(second_frames)
            .ok()
            .and_then(|f| f.checked_mul(frame_bytes))
        {
            Some(v) => v,
            None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
        };
        total_bytes = match total_bytes.checked_add(second_byte_len) {
            Some(v) => v,
            None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
        };
        segments.push(SilenceSegment {
            offset_frames: 0,
            frame_count: second_frames,
            byte_offset: 0,
            byte_len: second_byte_len,
        });
    }

    Ok(SilenceFillPlan {
        direction: config.direction,
        silence_byte,
        total_frames: requested_frames,
        total_bytes,
        segments,
        wraps_ring,
    })
}

pub fn plan_prefill_silence(
    config: &AlsaMmapRingConfig,
) -> Result<SilenceFillPlan, AlsaMmapXrunError> {
    config.validate()?;
    let buffer_frames = match config.buffer_frames() {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    let target_frames = match config.direction {
        AlsaStreamDirection::Playback => {
            let base = config.start_threshold_frames.min(buffer_frames);
            if config.silence_size_frames > 0 {
                config.silence_size_frames.min(buffer_frames).max(base)
            } else {
                base
            }
        }
        AlsaStreamDirection::Capture => 0,
    };
    plan_silence_fill(config, 0, target_frames)
}

pub fn apply_silence_fill(
    plan: &SilenceFillPlan,
    ring_buffer: &mut [u8],
) -> Result<usize, AlsaMmapXrunError> {
    for seg in &plan.segments {
        let end = match seg.byte_offset.checked_add(seg.byte_len) {
            Some(v) => v,
            None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
        };
        if end > ring_buffer.len() {
            return Err(AlsaMmapXrunError::RingBufferSliceTooSmall {
                required_bytes: end,
                actual_bytes: ring_buffer.len(),
            });
        }
    }
    let mut written = 0usize;
    for seg in &plan.segments {
        let end = seg.byte_offset + seg.byte_len;
        ring_buffer[seg.byte_offset..end].fill(plan.silence_byte);
        written += seg.byte_len;
    }
    Ok(written)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRecoveryPolicy {
    pub max_retries_per_incident: u32,
    pub max_consecutive_xruns: u32,
    pub base_backoff_us: u64,
    pub max_backoff_us: u64,
    pub prefill_silence_on_playback: bool,
    pub auto_start_after_prefill: bool,
    pub resume_poll_limit: u32,
}

impl AlsaRecoveryPolicy {
    pub fn validate(&self) -> Result<(), AlsaMmapXrunError> {
        if self.max_retries_per_incident == 0 {
            return Err(AlsaMmapXrunError::InvalidRecoveryPolicy {
                reason: "单次异常最大重试次数必须大于零",
            });
        }
        if self.max_consecutive_xruns == 0 {
            return Err(AlsaMmapXrunError::InvalidRecoveryPolicy {
                reason: "连续异常上限必须大于零",
            });
        }
        if self.base_backoff_us == 0 || self.base_backoff_us > self.max_backoff_us {
            return Err(AlsaMmapXrunError::InvalidRecoveryPolicy {
                reason: "基础退避微秒数必须大于零且不超过最大退避微秒数",
            });
        }
        if self.resume_poll_limit == 0 {
            return Err(AlsaMmapXrunError::InvalidRecoveryPolicy {
                reason: "挂起恢复轮询上限必须大于零",
            });
        }
        Ok(())
    }

    pub fn backoff_us_for_attempt(&self, attempt_index: u32) -> u64 {
        let shift = attempt_index.min(20);
        let factor = match 1u64.checked_shl(shift) {
            Some(v) => v,
            None => u64::MAX,
        };
        self.base_backoff_us
            .saturating_mul(factor)
            .min(self.max_backoff_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    DropPcm,
    PreparePcm,
    PrefillSilence { frames: u64 },
    CommitApplPtr { frames: u64 },
    StartPcm,
    ResumePcm,
    WaitBackoff { duration_us: u64 },
    ReopenDevice,
    AbortStream,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub incident_id: u64,
    pub kind: XrunKind,
    pub target_state: AlsaPcmState,
    pub actions: Vec<RecoveryAction>,
    pub silence_plan: Option<SilenceFillPlan>,
    pub requires_reopen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaMmapXrunStateMachine {
    config: AlsaMmapRingConfig,
    policy: AlsaRecoveryPolicy,
    state: AlsaPcmState,
    pointers: AlsaMmapRingPointers,
    incident_counter: u64,
    consecutive_xruns: u32,
    active_incident_retries: u32,
    total_recoveries: u64,
    total_silence_frames_written: u64,
    xrun_counts_by_kind: BTreeMap<XrunKind, u64>,
    observed_triggers: BTreeSet<XrunTriggerSource>,
}

impl AlsaMmapXrunStateMachine {
    pub fn new(
        config: AlsaMmapRingConfig,
        policy: AlsaRecoveryPolicy,
    ) -> Result<Self, AlsaMmapXrunError> {
        config.validate()?;
        policy.validate()?;
        Ok(Self {
            config,
            policy,
            state: AlsaPcmState::Prepared,
            pointers: AlsaMmapRingPointers::zero(),
            incident_counter: 0,
            consecutive_xruns: 0,
            active_incident_retries: 0,
            total_recoveries: 0,
            total_silence_frames_written: 0,
            xrun_counts_by_kind: BTreeMap::new(),
            observed_triggers: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &AlsaMmapRingConfig {
        &self.config
    }

    pub fn policy(&self) -> &AlsaRecoveryPolicy {
        &self.policy
    }

    pub fn state(&self) -> AlsaPcmState {
        self.state
    }

    pub fn pointers(&self) -> AlsaMmapRingPointers {
        self.pointers
    }

    pub fn consecutive_xruns(&self) -> u32 {
        self.consecutive_xruns
    }

    pub fn total_recoveries(&self) -> u64 {
        self.total_recoveries
    }

    pub fn total_silence_frames_written(&self) -> u64 {
        self.total_silence_frames_written
    }

    pub fn xrun_counts_by_kind(&self) -> &BTreeMap<XrunKind, u64> {
        &self.xrun_counts_by_kind
    }

    pub fn observed_triggers(&self) -> &BTreeSet<XrunTriggerSource> {
        &self.observed_triggers
    }

    pub fn start(&mut self) -> Result<(), AlsaMmapXrunError> {
        if self.state != AlsaPcmState::Prepared {
            return Err(AlsaMmapXrunError::InvalidStateTransition {
                from: self.state,
                to: AlsaPcmState::Running,
            });
        }
        self.state = AlsaPcmState::Running;
        Ok(())
    }

    pub fn update_pointers(
        &mut self,
        hw_ptr: u64,
        appl_ptr: u64,
    ) -> Result<XrunDetectionReport, AlsaMmapXrunError> {
        let next_ptrs = AlsaMmapRingPointers { hw_ptr, appl_ptr };
        next_ptrs.validate(&self.config)?;
        self.pointers = next_ptrs;
        let report = detect_xrun(&self.config, self.state, &self.pointers, None)?;
        self.record_detection(&report);
        Ok(report)
    }

    pub fn report_errno(
        &mut self,
        errno: AlsaErrnoCode,
    ) -> Result<XrunDetectionReport, AlsaMmapXrunError> {
        let report = detect_xrun(&self.config, self.state, &self.pointers, Some(errno))?;
        self.record_detection(&report);
        Ok(report)
    }

    fn record_detection(&mut self, report: &XrunDetectionReport) {
        if report.detected {
            self.state = report.observed_state;
            if let Some(kind) = report.kind {
                let entry = self.xrun_counts_by_kind.entry(kind).or_insert(0);
                *entry = entry.saturating_add(1);
            }
            if let Some(trigger) = report.trigger {
                self.observed_triggers.insert(trigger);
            }
        }
    }

    pub fn plan_recovery(
        &mut self,
        report: &XrunDetectionReport,
    ) -> Result<RecoveryPlan, AlsaMmapXrunError> {
        let kind = match report.kind {
            Some(k) if report.detected => k,
            _ => return Err(AlsaMmapXrunError::NoActiveXrunDetected),
        };

        self.incident_counter = self.incident_counter.saturating_add(1);
        self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);

        if self.consecutive_xruns > self.policy.max_consecutive_xruns {
            return Err(AlsaMmapXrunError::RecoveryBudgetExhausted {
                consecutive_xruns: self.consecutive_xruns,
                max_consecutive_xruns: self.policy.max_consecutive_xruns,
            });
        }

        let mut actions = Vec::new();
        let mut silence_plan = None;
        let mut requires_reopen = false;
        let target_state;

        match kind {
            XrunKind::DeviceDisconnected => {
                requires_reopen = true;
                actions.push(RecoveryAction::DropPcm);
                actions.push(RecoveryAction::WaitBackoff {
                    duration_us: self
                        .policy
                        .backoff_us_for_attempt(self.active_incident_retries),
                });
                actions.push(RecoveryAction::ReopenDevice);
                target_state = AlsaPcmState::Open;
            }
            XrunKind::Suspended => {
                actions.push(RecoveryAction::ResumePcm);
                actions.push(RecoveryAction::WaitBackoff {
                    duration_us: self
                        .policy
                        .backoff_us_for_attempt(self.active_incident_retries),
                });
                actions.push(RecoveryAction::PreparePcm);
                if self.config.direction == AlsaStreamDirection::Playback
                    && self.policy.prefill_silence_on_playback
                {
                    let plan = plan_prefill_silence(&self.config)?;
                    if plan.total_frames > 0 {
                        actions.push(RecoveryAction::PrefillSilence {
                            frames: plan.total_frames,
                        });
                        actions.push(RecoveryAction::CommitApplPtr {
                            frames: plan.total_frames,
                        });
                    }
                    silence_plan = Some(plan);
                }
                if self.policy.auto_start_after_prefill {
                    actions.push(RecoveryAction::StartPcm);
                    target_state = AlsaPcmState::Running;
                } else {
                    target_state = AlsaPcmState::Prepared;
                }
            }
            XrunKind::Underrun | XrunKind::Overrun => {
                if self.active_incident_retries >= self.policy.max_retries_per_incident {
                    requires_reopen = true;
                    actions.push(RecoveryAction::DropPcm);
                    actions.push(RecoveryAction::ReopenDevice);
                    actions.push(RecoveryAction::AbortStream);
                    target_state = AlsaPcmState::Disconnected;
                } else {
                    actions.push(RecoveryAction::PreparePcm);
                    if kind == XrunKind::Underrun
                        && self.config.direction == AlsaStreamDirection::Playback
                        && self.policy.prefill_silence_on_playback
                    {
                        let plan = plan_prefill_silence(&self.config)?;
                        if plan.total_frames > 0 {
                            actions.push(RecoveryAction::PrefillSilence {
                                frames: plan.total_frames,
                            });
                            actions.push(RecoveryAction::CommitApplPtr {
                                frames: plan.total_frames,
                            });
                        }
                        silence_plan = Some(plan);
                    }
                    if self.policy.auto_start_after_prefill {
                        actions.push(RecoveryAction::StartPcm);
                        target_state = AlsaPcmState::Running;
                    } else {
                        target_state = AlsaPcmState::Prepared;
                    }
                }
            }
        }

        self.active_incident_retries = self.active_incident_retries.saturating_add(1);

        Ok(RecoveryPlan {
            incident_id: self.incident_counter,
            kind,
            target_state,
            actions,
            silence_plan,
            requires_reopen,
        })
    }

    pub fn complete_recovery(
        &mut self,
        plan: &RecoveryPlan,
        ring_buffer: Option<&mut [u8]>,
    ) -> Result<AlsaPcmState, AlsaMmapXrunError> {
        self.pointers = AlsaMmapRingPointers::zero();
        if let Some(ref silence_plan) = plan.silence_plan {
            if silence_plan.total_frames > 0 {
                let buf = match ring_buffer {
                    Some(slice) => slice,
                    None => return Err(AlsaMmapXrunError::MissingRingBufferForSilenceFill),
                };
                apply_silence_fill(silence_plan, buf)?;
                self.pointers
                    .advance_appl(&self.config, silence_plan.total_frames)?;
                self.total_silence_frames_written = self
                    .total_silence_frames_written
                    .saturating_add(silence_plan.total_frames);
            }
        }
        self.state = plan.target_state;
        if !plan.requires_reopen {
            self.total_recoveries = self.total_recoveries.saturating_add(1);
        }
        Ok(self.state)
    }

    pub fn record_healthy_period(&mut self) -> Result<(), AlsaMmapXrunError> {
        if self.state != AlsaPcmState::Running {
            return Err(AlsaMmapXrunError::InvalidStateTransition {
                from: self.state,
                to: AlsaPcmState::Running,
            });
        }
        self.consecutive_xruns = 0;
        self.active_incident_retries = 0;
        Ok(())
    }

    pub fn spec_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x00000100000001b3;
        let mut mix = |value: u64| {
            for byte in value.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        };
        mix(self.config.direction as u64);
        mix(self.config.sample_format as u64);
        mix(u64::from(self.config.sample_rate_hz));
        mix(u64::from(self.config.channels));
        mix(self.config.period_frames);
        mix(self.config.period_count);
        mix(self.config.start_threshold_frames);
        mix(self.config.stop_threshold_frames);
        mix(self.config.boundary_frames);
        mix(self.state as u64);
        mix(self.pointers.hw_ptr);
        mix(self.pointers.appl_ptr);
        mix(self.total_recoveries);
        mix(self.total_silence_frames_written);
        hash
    }
}

#[cfg(test)]
mod tests;
