use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u32 = 1;
const MAX_CHANNELS: u32 = 128;
const MIN_PERIOD_FRAMES: usize = 16;
const MAX_HISTORY_RECORDS: usize = 128;
const ERRNO_EINTR: i32 = 4;
const ERRNO_EIO: i32 = 5;
const ERRNO_EAGAIN: i32 = 11;
const ERRNO_ENODEV: i32 = 19;
const ERRNO_EINVAL: i32 = 22;
const ERRNO_EPIPE: i32 = 32;
const ERRNO_EBADFD: i32 = 77;
const ERRNO_ESTRPIPE: i32 = 86;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaRecoveryError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u32,
    },
    InvalidPeriodFrames {
        value: usize,
    },
    InvalidBufferGeometry {
        buffer_frames: usize,
        period_frames: usize,
    },
    InvalidPolicyParameter {
        field: &'static str,
        detail: &'static str,
    },
    InvalidStateTransition {
        from: AlsaPcmState,
        to: AlsaPcmState,
    },
    InvalidErrnoZero,
    BufferTooSmall {
        required: usize,
        actual: usize,
    },
    SilenceEpsilonInvalid,
    PrepareRetryExhausted {
        attempts: u32,
        max_attempts: u32,
    },
    ResumeRetryExhausted {
        attempts: u32,
        max_attempts: u32,
    },
    FatalDeviceError {
        code: AlsaPcmErrorCode,
    },
    DrainNotActive {
        current: AlsaPcmState,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for AlsaRecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出合法范围：{value} Hz（允许 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::InvalidChannelCount { value } => {
                write!(
                    f,
                    "声道数超出合法范围：{value}（允许 {MIN_CHANNELS}..={MAX_CHANNELS}）"
                )
            }
            Self::InvalidPeriodFrames { value } => {
                write!(f, "周期帧数过小：{value}（最小允许 {MIN_PERIOD_FRAMES}）")
            }
            Self::InvalidBufferGeometry {
                buffer_frames,
                period_frames,
            } => {
                write!(
                    f,
                    "缓冲区几何无效：缓冲帧数 {buffer_frames} 必须至少为周期帧数 {period_frames} 的 2 倍且为其整数倍"
                )
            }
            Self::InvalidPolicyParameter { field, detail } => {
                write!(f, "恢复策略参数无效（{field}）：{detail}")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(
                    f,
                    "非法 ALSA PCM 状态迁移：无法从 {} 迁移至 {}",
                    from.as_code(),
                    to.as_code()
                )
            }
            Self::InvalidErrnoZero => {
                write!(f, "错误码不能为 0，正常返回不应进入错误恢复流程")
            }
            Self::BufferTooSmall { required, actual } => {
                write!(
                    f,
                    "缓冲区容量不足：需要 {required} 个元素，实际仅有 {actual}"
                )
            }
            Self::SilenceEpsilonInvalid => {
                write!(f, "静音检测阈值无效：必须为非负有限浮点数")
            }
            Self::PrepareRetryExhausted {
                attempts,
                max_attempts,
            } => {
                write!(
                    f,
                    "snd_pcm_prepare 重试耗尽：已尝试 {attempts} 次，上限 {max_attempts} 次"
                )
            }
            Self::ResumeRetryExhausted {
                attempts,
                max_attempts,
            } => {
                write!(
                    f,
                    "snd_pcm_resume 重试耗尽：已尝试 {attempts} 次，上限 {max_attempts} 次"
                )
            }
            Self::FatalDeviceError { code } => {
                write!(
                    f,
                    "检测到不可恢复设备错误：{}，需中止并重开设备",
                    code.label_zh()
                )
            }
            Self::DrainNotActive { current } => {
                write!(
                    f,
                    "当前状态 {} 未处于排空流程，无法完成排空操作",
                    current.as_code()
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for AlsaRecoveryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaPcmState {
    Open,
    Setup,
    Prepared,
    Running,
    Xrun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

impl AlsaPcmState {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Setup => "SETUP",
            Self::Prepared => "PREPARED",
            Self::Running => "RUNNING",
            Self::Xrun => "XRUN",
            Self::Draining => "DRAINING",
            Self::Paused => "PAUSED",
            Self::Suspended => "SUSPENDED",
            Self::Disconnected => "DISCONNECTED",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Disconnected)
    }

    pub fn can_accept_io(self) -> bool {
        matches!(self, Self::Prepared | Self::Running)
    }

    pub fn requires_prepare(self) -> bool {
        matches!(self, Self::Setup | Self::Xrun | Self::Draining)
    }

    pub fn is_recoverable(self) -> bool {
        !matches!(self, Self::Disconnected)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaStreamDirection {
    Playback,
    Capture,
}

impl AlsaStreamDirection {
    pub fn xrun_description_zh(self) -> &'static str {
        match self {
            Self::Playback => "播放欠载（underrun）",
            Self::Capture => "采集过载（overrun）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaPcmErrorCode {
    Again,
    Pipe,
    StrPipe,
    Interrupted,
    NoDevice,
    IoError,
    BadState,
    InvalidArg,
    Unknown(i32),
}

impl AlsaPcmErrorCode {
    pub fn from_errno(errno: i32) -> Result<Self, AlsaRecoveryError> {
        if errno == 0 {
            return Err(AlsaRecoveryError::InvalidErrnoZero);
        }
        let abs_code = errno.unsigned_abs();
        let normalized = match i32::try_from(abs_code) {
            Ok(v) => v,
            Err(_) => i32::MAX,
        };
        let code = match normalized {
            ERRNO_EAGAIN => Self::Again,
            ERRNO_EPIPE => Self::Pipe,
            ERRNO_ESTRPIPE => Self::StrPipe,
            ERRNO_EINTR => Self::Interrupted,
            ERRNO_ENODEV => Self::NoDevice,
            ERRNO_EIO => Self::IoError,
            ERRNO_EBADFD => Self::BadState,
            ERRNO_EINVAL => Self::InvalidArg,
            other => Self::Unknown(other),
        };
        Ok(code)
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Again => "EAGAIN",
            Self::Pipe => "EPIPE",
            Self::StrPipe => "ESTRPIPE",
            Self::Interrupted => "EINTR",
            Self::NoDevice => "ENODEV",
            Self::IoError => "EIO",
            Self::BadState => "EBADFD",
            Self::InvalidArg => "EINVAL",
            Self::Unknown(_) => "UNKNOWN",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Again => "资源暂时不可用（EAGAIN）",
            Self::Pipe => "欠载或过载（EPIPE）",
            Self::StrPipe => "流已挂起（ESTRPIPE）",
            Self::Interrupted => "系统调用被中断（EINTR）",
            Self::NoDevice => "设备已断开（ENODEV）",
            Self::IoError => "底层输入输出错误（EIO）",
            Self::BadState => "PCM 状态描述符异常（EBADFD）",
            Self::InvalidArg => "参数非法（EINVAL）",
            Self::Unknown(_) => "未知 ALSA 错误码",
        }
    }

    pub fn is_xrun(self) -> bool {
        matches!(self, Self::Pipe)
    }

    pub fn is_suspend(self) -> bool {
        matches!(self, Self::StrPipe)
    }

    pub fn is_transient(self) -> bool {
        matches!(self, Self::Again | Self::Interrupted)
    }

    pub fn is_fatal(self) -> bool {
        matches!(self, Self::NoDevice | Self::IoError)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaSampleFormat {
    S16Le,
    S24Le,
    S32Le,
    Float32Le,
    Float64Le,
}

impl AlsaSampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::S16Le => 2,
            Self::S24Le => 3,
            Self::S32Le => 4,
            Self::Float32Le => 4,
            Self::Float64Le => 8,
        }
    }

    pub fn silence_byte(self) -> u8 {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlsaRecoveryAction {
    ContinueIo,
    RetryTransfer,
    CallResume,
    CallPrepare,
    CallDrop,
    CallDrain,
    FillSilenceAndPreload { frames: usize },
    WaitSuspendRelease { backoff_us: u64 },
    AbortAndReopen,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SilenceFillPolicy {
    pub preload_periods: u32,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
    pub enforce_zero_fill_on_xrun: bool,
    pub max_silence_frames: usize,
}

impl Default for SilenceFillPolicy {
    fn default() -> Self {
        Self {
            preload_periods: 2,
            fade_in_frames: 64,
            fade_out_frames: 64,
            enforce_zero_fill_on_xrun: true,
            max_silence_frames: 16_384,
        }
    }
}

impl SilenceFillPolicy {
    pub fn validate(&self) -> Result<(), AlsaRecoveryError> {
        if self.preload_periods == 0 {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "preload_periods",
                detail: "预加载静音周期数至少为 1",
            });
        }
        if self.max_silence_frames < MIN_PERIOD_FRAMES {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "max_silence_frames",
                detail: "最大静音填充帧数不得小于最小周期帧数",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceFillReport {
    pub channels: u32,
    pub frames_written: usize,
    pub bytes_written: usize,
    pub fade_in_applied_frames: usize,
    pub fade_out_applied_frames: usize,
    pub format: AlsaSampleFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaPcmGeometry {
    pub sample_rate_hz: u32,
    pub channels: u32,
    pub period_frames: usize,
    pub buffer_frames: usize,
    pub format: AlsaSampleFormat,
    pub direction: AlsaStreamDirection,
}

impl AlsaPcmGeometry {
    pub fn validate(&self) -> Result<(), AlsaRecoveryError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(AlsaRecoveryError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.channels < MIN_CHANNELS || self.channels > MAX_CHANNELS {
            return Err(AlsaRecoveryError::InvalidChannelCount {
                value: self.channels,
            });
        }
        if self.period_frames < MIN_PERIOD_FRAMES {
            return Err(AlsaRecoveryError::InvalidPeriodFrames {
                value: self.period_frames,
            });
        }
        let min_buffer =
            self.period_frames
                .checked_mul(2)
                .ok_or(AlsaRecoveryError::ArithmeticOverflow {
                    context: "计算最小缓冲帧数",
                })?;
        if self.buffer_frames < min_buffer || !self.buffer_frames.is_multiple_of(self.period_frames)
        {
            return Err(AlsaRecoveryError::InvalidBufferGeometry {
                buffer_frames: self.buffer_frames,
                period_frames: self.period_frames,
            });
        }
        Ok(())
    }

    pub fn period_count(&self) -> usize {
        if self.period_frames == 0 {
            return 0;
        }
        self.buffer_frames / self.period_frames
    }

    pub fn frame_byte_size(&self) -> Result<usize, AlsaRecoveryError> {
        usize::try_from(self.channels)
            .ok()
            .and_then(|ch| ch.checked_mul(self.format.bytes_per_sample()))
            .ok_or(AlsaRecoveryError::ArithmeticOverflow {
                context: "计算单帧字节数",
            })
    }

    pub fn buffer_byte_size(&self) -> Result<usize, AlsaRecoveryError> {
        let frame_bytes = self.frame_byte_size()?;
        self.buffer_frames
            .checked_mul(frame_bytes)
            .ok_or(AlsaRecoveryError::ArithmeticOverflow {
                context: "计算缓冲区总字节数",
            })
    }

    pub fn period_duration_us(&self) -> u64 {
        let frames = match u64::try_from(self.period_frames) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let rate = u64::from(self.sample_rate_hz.max(1));
        frames.saturating_mul(1_000_000) / rate
    }

    pub fn buffer_duration_us(&self) -> u64 {
        let frames = match u64::try_from(self.buffer_frames) {
            Ok(v) => v,
            Err(_) => 0,
        };
        let rate = u64::from(self.sample_rate_hz.max(1));
        frames.saturating_mul(1_000_000) / rate
    }

    pub fn recommended_silence_frames(&self, policy: &SilenceFillPolicy) -> usize {
        let periods = match usize::try_from(policy.preload_periods) {
            Ok(v) => v,
            Err(_) => 1,
        };
        let requested = self.period_frames.saturating_mul(periods);
        requested
            .min(self.buffer_frames)
            .min(policy.max_silence_frames)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsaRecoveryPolicy {
    pub max_consecutive_xruns: u32,
    pub max_prepare_retries: u32,
    pub max_resume_retries: u32,
    pub resume_backoff_initial_us: u64,
    pub resume_backoff_max_us: u64,
    pub drain_timeout_us: u64,
    pub drop_on_drain_timeout: bool,
    pub silence_policy: SilenceFillPolicy,
}

impl Default for AlsaRecoveryPolicy {
    fn default() -> Self {
        Self {
            max_consecutive_xruns: 8,
            max_prepare_retries: 3,
            max_resume_retries: 5,
            resume_backoff_initial_us: 1_000,
            resume_backoff_max_us: 64_000,
            drain_timeout_us: 250_000,
            drop_on_drain_timeout: true,
            silence_policy: SilenceFillPolicy::default(),
        }
    }
}

impl AlsaRecoveryPolicy {
    pub fn validate(&self) -> Result<(), AlsaRecoveryError> {
        if self.max_consecutive_xruns == 0 {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "max_consecutive_xruns",
                detail: "最大连续欠载/过载次数至少为 1",
            });
        }
        if self.max_prepare_retries == 0 {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "max_prepare_retries",
                detail: "snd_pcm_prepare 最大重试次数至少为 1",
            });
        }
        if self.max_resume_retries == 0 {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "max_resume_retries",
                detail: "snd_pcm_resume 最大重试次数至少为 1",
            });
        }
        if self.resume_backoff_initial_us == 0
            || self.resume_backoff_max_us < self.resume_backoff_initial_us
        {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "resume_backoff_us",
                detail: "挂起恢复退避初始值必须大于 0 且不高于上限值",
            });
        }
        if self.drain_timeout_us == 0 {
            return Err(AlsaRecoveryError::InvalidPolicyParameter {
                field: "drain_timeout_us",
                detail: "排空超时时间必须大于 0 微秒",
            });
        }
        self.silence_policy.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlsaRecoveryEventKind {
    StateTransition,
    ErrorObserved,
    PrepareReset,
    ResumeAttempt,
    SilenceFilled,
    DrainStarted,
    DrainCompleted,
    DrainTimedOut,
    StreamDropped,
    ReopenEscalated,
    HealthyRecovered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRecoveryRecord {
    pub timestamp_us: u64,
    pub event: AlsaRecoveryEventKind,
    pub from_state: AlsaPcmState,
    pub to_state: AlsaPcmState,
    pub action: AlsaRecoveryAction,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRecoveryDecision {
    pub error_code: AlsaPcmErrorCode,
    pub next_state: AlsaPcmState,
    pub actions: Vec<AlsaRecoveryAction>,
    pub silence_frames_planned: usize,
    pub requires_reopen: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlsaRecoveryStats {
    pub total_epipe_count: u64,
    pub total_estrpipe_count: u64,
    pub total_transient_errors: u64,
    pub total_fatal_errors: u64,
    pub total_prepare_calls: u64,
    pub total_resume_calls: u64,
    pub total_drain_calls: u64,
    pub total_drop_calls: u64,
    pub total_silence_frames_filled: u64,
    pub total_reopen_escalations: u64,
    pub consecutive_xruns: u32,
    pub max_consecutive_xruns_seen: u32,
    pub last_error_code: Option<AlsaPcmErrorCode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsaRecoveryReport {
    pub current_state: AlsaPcmState,
    pub direction: AlsaStreamDirection,
    pub period_duration_us: u64,
    pub buffer_duration_us: u64,
    pub stats: AlsaRecoveryStats,
    pub error_counts: BTreeMap<String, u64>,
    pub observed_errors: BTreeSet<String>,
    pub health_score: f32,
    pub recommended_action: AlsaRecoveryAction,
    pub recent_records: Vec<AlsaRecoveryRecord>,
}

pub fn can_transition_state(from: AlsaPcmState, to: AlsaPcmState) -> bool {
    if from == to {
        return true;
    }
    if from == AlsaPcmState::Disconnected {
        return false;
    }
    if to == AlsaPcmState::Disconnected {
        return true;
    }
    match from {
        AlsaPcmState::Open => matches!(to, AlsaPcmState::Setup),
        AlsaPcmState::Setup => matches!(to, AlsaPcmState::Prepared | AlsaPcmState::Open),
        AlsaPcmState::Prepared => matches!(
            to,
            AlsaPcmState::Running
                | AlsaPcmState::Setup
                | AlsaPcmState::Draining
                | AlsaPcmState::Suspended
        ),
        AlsaPcmState::Running => matches!(
            to,
            AlsaPcmState::Xrun
                | AlsaPcmState::Draining
                | AlsaPcmState::Paused
                | AlsaPcmState::Suspended
                | AlsaPcmState::Prepared
                | AlsaPcmState::Setup
        ),
        AlsaPcmState::Xrun => matches!(
            to,
            AlsaPcmState::Prepared | AlsaPcmState::Setup | AlsaPcmState::Suspended
        ),
        AlsaPcmState::Draining => matches!(
            to,
            AlsaPcmState::Setup
                | AlsaPcmState::Prepared
                | AlsaPcmState::Xrun
                | AlsaPcmState::Suspended
        ),
        AlsaPcmState::Paused => matches!(
            to,
            AlsaPcmState::Running
                | AlsaPcmState::Prepared
                | AlsaPcmState::Setup
                | AlsaPcmState::Suspended
        ),
        AlsaPcmState::Suspended => matches!(
            to,
            AlsaPcmState::Running | AlsaPcmState::Prepared | AlsaPcmState::Setup
        ),
        AlsaPcmState::Disconnected => false,
    }
}

pub fn fill_silence_f32(
    buffer: &mut [f32],
    channels: u32,
    frames: usize,
) -> Result<SilenceFillReport, AlsaRecoveryError> {
    if channels < MIN_CHANNELS || channels > MAX_CHANNELS {
        return Err(AlsaRecoveryError::InvalidChannelCount { value: channels });
    }
    let ch = usize::try_from(channels).map_err(|_| AlsaRecoveryError::ArithmeticOverflow {
        context: "声道数转换",
    })?;
    let required = frames
        .checked_mul(ch)
        .ok_or(AlsaRecoveryError::ArithmeticOverflow {
            context: "计算浮点静音缓冲长度",
        })?;
    if buffer.len() < required {
        return Err(AlsaRecoveryError::BufferTooSmall {
            required,
            actual: buffer.len(),
        });
    }
    for sample in buffer.iter_mut().take(required) {
        *sample = 0.0;
    }
    let bytes_written = required
        .checked_mul(AlsaSampleFormat::Float32Le.bytes_per_sample())
        .ok_or(AlsaRecoveryError::ArithmeticOverflow {
            context: "计算静音写入字节数",
        })?;
    Ok(SilenceFillReport {
        channels,
        frames_written: frames,
        bytes_written,
        fade_in_applied_frames: 0,
        fade_out_applied_frames: 0,
        format: AlsaSampleFormat::Float32Le,
    })
}

pub fn fill_silence_bytes(
    buffer: &mut [u8],
    format: AlsaSampleFormat,
    channels: u32,
    frames: usize,
) -> Result<SilenceFillReport, AlsaRecoveryError> {
    if channels < MIN_CHANNELS || channels > MAX_CHANNELS {
        return Err(AlsaRecoveryError::InvalidChannelCount { value: channels });
    }
    let ch = usize::try_from(channels).map_err(|_| AlsaRecoveryError::ArithmeticOverflow {
        context: "声道数转换",
    })?;
    let required = frames
        .checked_mul(ch)
        .and_then(|samples| samples.checked_mul(format.bytes_per_sample()))
        .ok_or(AlsaRecoveryError::ArithmeticOverflow {
            context: "计算字节静音缓冲长度",
        })?;
    if buffer.len() < required {
        return Err(AlsaRecoveryError::BufferTooSmall {
            required,
            actual: buffer.len(),
        });
    }
    let silence_byte = format.silence_byte();
    for byte in buffer.iter_mut().take(required) {
        *byte = silence_byte;
    }
    Ok(SilenceFillReport {
        channels,
        frames_written: frames,
        bytes_written: required,
        fade_in_applied_frames: 0,
        fade_out_applied_frames: 0,
        format,
    })
}

pub fn apply_recovery_fade_in_f32(
    buffer: &mut [f32],
    channels: u32,
    fade_frames: usize,
) -> Result<usize, AlsaRecoveryError> {
    if channels < MIN_CHANNELS || channels > MAX_CHANNELS {
        return Err(AlsaRecoveryError::InvalidChannelCount { value: channels });
    }
    if fade_frames == 0 || buffer.is_empty() {
        return Ok(0);
    }
    let ch = usize::try_from(channels).map_err(|_| AlsaRecoveryError::ArithmeticOverflow {
        context: "声道数转换",
    })?;
    let total_frames = buffer.len() / ch;
    let applied = fade_frames.min(total_frames);
    if applied == 0 {
        return Ok(0);
    }
    let denom = applied as f32;
    for frame in 0..applied {
        let gain = (frame as f32) / denom;
        let base = frame * ch;
        for c in 0..ch {
            buffer[base + c] *= gain;
        }
    }
    Ok(applied)
}

pub fn apply_pre_drain_fade_out_f32(
    buffer: &mut [f32],
    channels: u32,
    fade_frames: usize,
) -> Result<usize, AlsaRecoveryError> {
    if channels < MIN_CHANNELS || channels > MAX_CHANNELS {
        return Err(AlsaRecoveryError::InvalidChannelCount { value: channels });
    }
    if fade_frames == 0 || buffer.is_empty() {
        return Ok(0);
    }
    let ch = usize::try_from(channels).map_err(|_| AlsaRecoveryError::ArithmeticOverflow {
        context: "声道数转换",
    })?;
    let total_frames = buffer.len() / ch;
    let applied = fade_frames.min(total_frames);
    if applied == 0 {
        return Ok(0);
    }
    let start_frame = total_frames - applied;
    let denom = applied as f32;
    for offset in 0..applied {
        let gain = (applied.saturating_sub(1 + offset) as f32) / denom;
        let base = (start_frame + offset) * ch;
        for c in 0..ch {
            buffer[base + c] *= gain;
        }
    }
    Ok(applied)
}

pub fn verify_buffer_is_silent_f32(
    buffer: &[f32],
    epsilon: f32,
) -> Result<bool, AlsaRecoveryError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(AlsaRecoveryError::SilenceEpsilonInvalid);
    }
    for &sample in buffer {
        if !sample.is_finite() || sample.abs() > epsilon {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Debug, Clone)]
pub struct AlsaPcmRecoveryMachine {
    geometry: AlsaPcmGeometry,
    policy: AlsaRecoveryPolicy,
    state: AlsaPcmState,
    stats: AlsaRecoveryStats,
    resume_attempts: u32,
    prepare_attempts: u32,
    current_backoff_us: u64,
    error_counts: BTreeMap<String, u64>,
    observed_errors: BTreeSet<String>,
    history: Vec<AlsaRecoveryRecord>,
}

impl AlsaPcmRecoveryMachine {
    pub fn new(
        geometry: AlsaPcmGeometry,
        policy: AlsaRecoveryPolicy,
    ) -> Result<Self, AlsaRecoveryError> {
        geometry.validate()?;
        policy.validate()?;
        let initial_backoff = policy.resume_backoff_initial_us;
        Ok(Self {
            geometry,
            policy,
            state: AlsaPcmState::Open,
            stats: AlsaRecoveryStats::default(),
            resume_attempts: 0,
            prepare_attempts: 0,
            current_backoff_us: initial_backoff,
            error_counts: BTreeMap::new(),
            observed_errors: BTreeSet::new(),
            history: Vec::new(),
        })
    }

    pub fn geometry(&self) -> &AlsaPcmGeometry {
        &self.geometry
    }

    pub fn policy(&self) -> &AlsaRecoveryPolicy {
        &self.policy
    }

    pub fn state(&self) -> AlsaPcmState {
        self.state
    }

    pub fn stats(&self) -> &AlsaRecoveryStats {
        &self.stats
    }

    pub fn transition_to(
        &mut self,
        next: AlsaPcmState,
        timestamp_us: u64,
    ) -> Result<(), AlsaRecoveryError> {
        if !can_transition_state(self.state, next) {
            return Err(AlsaRecoveryError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        let prev = self.state;
        self.state = next;
        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::StateTransition,
            from_state: prev,
            to_state: next,
            action: AlsaRecoveryAction::ContinueIo,
            message_zh: format!("状态迁移：{} -> {}", prev.as_code(), next.as_code()),
        });
        Ok(())
    }

    pub fn handle_error(
        &mut self,
        errno: i32,
        timestamp_us: u64,
    ) -> Result<AlsaRecoveryDecision, AlsaRecoveryError> {
        let code = AlsaPcmErrorCode::from_errno(errno)?;
        let code_key = code.as_code().to_string();
        *self.error_counts.entry(code_key.clone()).or_insert(0) += 1;
        self.observed_errors.insert(code_key);
        self.stats.last_error_code = Some(code);

        let from_state = self.state;
        if self.state == AlsaPcmState::Disconnected {
            return Ok(AlsaRecoveryDecision {
                error_code: code,
                next_state: AlsaPcmState::Disconnected,
                actions: vec![AlsaRecoveryAction::AbortAndReopen],
                silence_frames_planned: 0,
                requires_reopen: true,
                reason_zh: "设备已处于断开终态，必须重新打开设备".to_string(),
            });
        }

        match code {
            AlsaPcmErrorCode::Again | AlsaPcmErrorCode::Interrupted => {
                self.stats.total_transient_errors += 1;
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ErrorObserved,
                    from_state,
                    to_state: from_state,
                    action: AlsaRecoveryAction::RetryTransfer,
                    message_zh: format!("捕获瞬时错误 {}，保持当前状态重试读写", code.as_code()),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: from_state,
                    actions: vec![AlsaRecoveryAction::RetryTransfer],
                    silence_frames_planned: 0,
                    requires_reopen: false,
                    reason_zh: format!("瞬时错误 {}，直接重试音频传输", code.label_zh()),
                })
            }
            AlsaPcmErrorCode::Pipe => {
                self.stats.total_epipe_count += 1;
                self.stats.consecutive_xruns = self.stats.consecutive_xruns.saturating_add(1);
                if self.stats.consecutive_xruns > self.stats.max_consecutive_xruns_seen {
                    self.stats.max_consecutive_xruns_seen = self.stats.consecutive_xruns;
                }
                if self.stats.consecutive_xruns >= self.policy.max_consecutive_xruns {
                    self.stats.total_reopen_escalations += 1;
                    self.state = AlsaPcmState::Disconnected;
                    self.push_record(AlsaRecoveryRecord {
                        timestamp_us,
                        event: AlsaRecoveryEventKind::ReopenEscalated,
                        from_state,
                        to_state: AlsaPcmState::Disconnected,
                        action: AlsaRecoveryAction::AbortAndReopen,
                        message_zh: format!(
                            "连续欠载/过载达到上限 {} 次，升级为重开设备",
                            self.policy.max_consecutive_xruns
                        ),
                    });
                    return Ok(AlsaRecoveryDecision {
                        error_code: code,
                        next_state: AlsaPcmState::Disconnected,
                        actions: vec![
                            AlsaRecoveryAction::CallDrop,
                            AlsaRecoveryAction::AbortAndReopen,
                        ],
                        silence_frames_planned: 0,
                        requires_reopen: true,
                        reason_zh: format!(
                            "{} 连续发生 {} 次，超过阈值 {}，需重建设备句柄",
                            self.geometry.direction.xrun_description_zh(),
                            self.stats.consecutive_xruns,
                            self.policy.max_consecutive_xruns
                        ),
                    });
                }
                self.state = AlsaPcmState::Xrun;
                let silence_frames = if self.policy.silence_policy.enforce_zero_fill_on_xrun
                    && self.geometry.direction == AlsaStreamDirection::Playback
                {
                    self.geometry
                        .recommended_silence_frames(&self.policy.silence_policy)
                } else {
                    0
                };
                let mut actions = vec![AlsaRecoveryAction::CallPrepare];
                if silence_frames > 0 {
                    actions.push(AlsaRecoveryAction::FillSilenceAndPreload {
                        frames: silence_frames,
                    });
                }
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ErrorObserved,
                    from_state,
                    to_state: AlsaPcmState::Xrun,
                    action: AlsaRecoveryAction::CallPrepare,
                    message_zh: format!(
                        "捕获 EPIPE（{}），计划执行 snd_pcm_prepare 并预填静音 {} 帧",
                        self.geometry.direction.xrun_description_zh(),
                        silence_frames
                    ),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: AlsaPcmState::Xrun,
                    actions,
                    silence_frames_planned: silence_frames,
                    requires_reopen: false,
                    reason_zh: format!(
                        "检测到 {}，需要执行 snd_pcm_prepare 重置流状态",
                        self.geometry.direction.xrun_description_zh()
                    ),
                })
            }
            AlsaPcmErrorCode::StrPipe => {
                self.stats.total_estrpipe_count += 1;
                self.state = AlsaPcmState::Suspended;
                self.resume_attempts = 0;
                self.current_backoff_us = self.policy.resume_backoff_initial_us;
                let actions = vec![
                    AlsaRecoveryAction::WaitSuspendRelease {
                        backoff_us: self.current_backoff_us,
                    },
                    AlsaRecoveryAction::CallResume,
                ];
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ErrorObserved,
                    from_state,
                    to_state: AlsaPcmState::Suspended,
                    action: AlsaRecoveryAction::CallResume,
                    message_zh: format!(
                        "捕获 ESTRPIPE 流挂起，退避 {} 微秒后执行 snd_pcm_resume",
                        self.current_backoff_us
                    ),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: AlsaPcmState::Suspended,
                    actions,
                    silence_frames_planned: 0,
                    requires_reopen: false,
                    reason_zh: "检测到流被电源管理挂起（ESTRPIPE），等待解除后调用恢复接口"
                        .to_string(),
                })
            }
            AlsaPcmErrorCode::BadState | AlsaPcmErrorCode::InvalidArg => {
                self.state = AlsaPcmState::Setup;
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ErrorObserved,
                    from_state,
                    to_state: AlsaPcmState::Setup,
                    action: AlsaRecoveryAction::CallPrepare,
                    message_zh: format!("捕获状态异常 {}，退回 SETUP 并重新准备", code.as_code()),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: AlsaPcmState::Setup,
                    actions: vec![
                        AlsaRecoveryAction::CallDrop,
                        AlsaRecoveryAction::CallPrepare,
                    ],
                    silence_frames_planned: 0,
                    requires_reopen: false,
                    reason_zh: format!(
                        "检测到 {}，执行丢弃缓冲并重新执行 snd_pcm_prepare",
                        code.label_zh()
                    ),
                })
            }
            AlsaPcmErrorCode::NoDevice | AlsaPcmErrorCode::IoError => {
                self.stats.total_fatal_errors += 1;
                self.stats.total_reopen_escalations += 1;
                self.state = AlsaPcmState::Disconnected;
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ReopenEscalated,
                    from_state,
                    to_state: AlsaPcmState::Disconnected,
                    action: AlsaRecoveryAction::AbortAndReopen,
                    message_zh: format!("捕获致命错误 {}，进入断开终态", code.as_code()),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: AlsaPcmState::Disconnected,
                    actions: vec![AlsaRecoveryAction::AbortAndReopen],
                    silence_frames_planned: 0,
                    requires_reopen: true,
                    reason_zh: format!("{}，无法通过原地重置恢复", code.label_zh()),
                })
            }
            AlsaPcmErrorCode::Unknown(raw) => {
                self.state = AlsaPcmState::Xrun;
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::ErrorObserved,
                    from_state,
                    to_state: AlsaPcmState::Xrun,
                    action: AlsaRecoveryAction::CallPrepare,
                    message_zh: format!("捕获未知错误码 {raw}，保守执行 snd_pcm_prepare 重置"),
                });
                Ok(AlsaRecoveryDecision {
                    error_code: code,
                    next_state: AlsaPcmState::Xrun,
                    actions: vec![AlsaRecoveryAction::CallPrepare],
                    silence_frames_planned: 0,
                    requires_reopen: false,
                    reason_zh: format!("遇到未知 ALSA 错误码 {raw}，按保守策略尝试 prepare 重置"),
                })
            }
        }
    }

    pub fn apply_prepare_reset(
        &mut self,
        timestamp_us: u64,
    ) -> Result<SilenceFillReport, AlsaRecoveryError> {
        if self.state == AlsaPcmState::Disconnected {
            let fatal_code = match self.stats.last_error_code {
                Some(code) => code,
                None => AlsaPcmErrorCode::NoDevice,
            };
            return Err(AlsaRecoveryError::FatalDeviceError { code: fatal_code });
        }
        self.prepare_attempts = self.prepare_attempts.saturating_add(1);
        if self.prepare_attempts > self.policy.max_prepare_retries {
            self.stats.total_reopen_escalations += 1;
            self.state = AlsaPcmState::Disconnected;
            return Err(AlsaRecoveryError::PrepareRetryExhausted {
                attempts: self.prepare_attempts,
                max_attempts: self.policy.max_prepare_retries,
            });
        }
        let from_state = self.state;
        self.stats.total_prepare_calls += 1;
        self.state = AlsaPcmState::Prepared;
        self.resume_attempts = 0;

        let frames = if self.policy.silence_policy.enforce_zero_fill_on_xrun
            && self.geometry.direction == AlsaStreamDirection::Playback
        {
            self.geometry
                .recommended_silence_frames(&self.policy.silence_policy)
        } else {
            0
        };
        let frame_bytes = self.geometry.frame_byte_size()?;
        let bytes_written =
            frames
                .checked_mul(frame_bytes)
                .ok_or(AlsaRecoveryError::ArithmeticOverflow {
                    context: "计算预填静音字节数",
                })?;
        let frames_u64 = match u64::try_from(frames) {
            Ok(v) => v,
            Err(_) => 0,
        };
        self.stats.total_silence_frames_filled = self
            .stats
            .total_silence_frames_filled
            .saturating_add(frames_u64);
        let fade_in_applied_frames = if frames > 0 {
            match usize::try_from(self.policy.silence_policy.fade_in_frames) {
                Ok(v) => v.min(frames),
                Err(_) => 0,
            }
        } else {
            0
        };

        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::PrepareReset,
            from_state,
            to_state: AlsaPcmState::Prepared,
            action: if frames > 0 {
                AlsaRecoveryAction::FillSilenceAndPreload { frames }
            } else {
                AlsaRecoveryAction::CallPrepare
            },
            message_zh: format!(
                "完成 snd_pcm_prepare 重置，预填静音 {frames} 帧（淡入保护 {fade_in_applied_frames} 帧）"
            ),
        });

        Ok(SilenceFillReport {
            channels: self.geometry.channels,
            frames_written: frames,
            bytes_written,
            fade_in_applied_frames,
            fade_out_applied_frames: 0,
            format: self.geometry.format,
        })
    }

    pub fn apply_resume_attempt(
        &mut self,
        succeeded: bool,
        timestamp_us: u64,
    ) -> Result<AlsaRecoveryAction, AlsaRecoveryError> {
        if self.state != AlsaPcmState::Suspended {
            return Err(AlsaRecoveryError::InvalidStateTransition {
                from: self.state,
                to: AlsaPcmState::Running,
            });
        }
        self.stats.total_resume_calls += 1;
        if succeeded {
            self.resume_attempts = 0;
            self.current_backoff_us = self.policy.resume_backoff_initial_us;
            self.state = AlsaPcmState::Running;
            self.push_record(AlsaRecoveryRecord {
                timestamp_us,
                event: AlsaRecoveryEventKind::ResumeAttempt,
                from_state: AlsaPcmState::Suspended,
                to_state: AlsaPcmState::Running,
                action: AlsaRecoveryAction::ContinueIo,
                message_zh: "snd_pcm_resume 恢复成功，继续音频流传输".to_string(),
            });
            return Ok(AlsaRecoveryAction::ContinueIo);
        }

        self.resume_attempts = self.resume_attempts.saturating_add(1);
        if self.resume_attempts >= self.policy.max_resume_retries {
            self.state = AlsaPcmState::Xrun;
            self.push_record(AlsaRecoveryRecord {
                timestamp_us,
                event: AlsaRecoveryEventKind::ResumeAttempt,
                from_state: AlsaPcmState::Suspended,
                to_state: AlsaPcmState::Xrun,
                action: AlsaRecoveryAction::CallPrepare,
                message_zh: format!(
                    "snd_pcm_resume 失败 {} 次达到上限，回退为 snd_pcm_prepare 重置",
                    self.resume_attempts
                ),
            });
            return Ok(AlsaRecoveryAction::CallPrepare);
        }

        let next_backoff = self
            .current_backoff_us
            .saturating_mul(2)
            .min(self.policy.resume_backoff_max_us);
        self.current_backoff_us = next_backoff;
        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::ResumeAttempt,
            from_state: AlsaPcmState::Suspended,
            to_state: AlsaPcmState::Suspended,
            action: AlsaRecoveryAction::WaitSuspendRelease {
                backoff_us: next_backoff,
            },
            message_zh: format!(
                "snd_pcm_resume 未就绪（第 {} 次），退避 {next_backoff} 微秒后重试",
                self.resume_attempts
            ),
        });
        Ok(AlsaRecoveryAction::WaitSuspendRelease {
            backoff_us: next_backoff,
        })
    }

    pub fn begin_drain(
        &mut self,
        timestamp_us: u64,
    ) -> Result<AlsaRecoveryAction, AlsaRecoveryError> {
        if !can_transition_state(self.state, AlsaPcmState::Draining) {
            return Err(AlsaRecoveryError::InvalidStateTransition {
                from: self.state,
                to: AlsaPcmState::Draining,
            });
        }
        let from_state = self.state;
        self.state = AlsaPcmState::Draining;
        self.stats.total_drain_calls += 1;
        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::DrainStarted,
            from_state,
            to_state: AlsaPcmState::Draining,
            action: AlsaRecoveryAction::CallDrain,
            message_zh: "开始执行 snd_pcm_drain 排空尾音缓冲".to_string(),
        });
        Ok(AlsaRecoveryAction::CallDrain)
    }

    pub fn complete_drain(
        &mut self,
        elapsed_us: u64,
        timestamp_us: u64,
    ) -> Result<AlsaRecoveryAction, AlsaRecoveryError> {
        if self.state != AlsaPcmState::Draining {
            return Err(AlsaRecoveryError::DrainNotActive {
                current: self.state,
            });
        }
        if elapsed_us > self.policy.drain_timeout_us {
            if self.policy.drop_on_drain_timeout {
                self.stats.total_drop_calls += 1;
                self.state = AlsaPcmState::Setup;
                self.push_record(AlsaRecoveryRecord {
                    timestamp_us,
                    event: AlsaRecoveryEventKind::DrainTimedOut,
                    from_state: AlsaPcmState::Draining,
                    to_state: AlsaPcmState::Setup,
                    action: AlsaRecoveryAction::CallDrop,
                    message_zh: format!(
                        "排空耗时 {elapsed_us} 微秒超过上限 {} 微秒，执行 snd_pcm_drop 强制中止",
                        self.policy.drain_timeout_us
                    ),
                });
                return Ok(AlsaRecoveryAction::CallDrop);
            }
            self.push_record(AlsaRecoveryRecord {
                timestamp_us,
                event: AlsaRecoveryEventKind::DrainTimedOut,
                from_state: AlsaPcmState::Draining,
                to_state: AlsaPcmState::Draining,
                action: AlsaRecoveryAction::CallDrain,
                message_zh: format!("排空耗时 {elapsed_us} 微秒超过上限，按策略继续等待排空完成"),
            });
            return Ok(AlsaRecoveryAction::CallDrain);
        }

        self.state = AlsaPcmState::Setup;
        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::DrainCompleted,
            from_state: AlsaPcmState::Draining,
            to_state: AlsaPcmState::Setup,
            action: AlsaRecoveryAction::ContinueIo,
            message_zh: format!("排空完成（耗时 {elapsed_us} 微秒），回到 SETUP 状态"),
        });
        Ok(AlsaRecoveryAction::ContinueIo)
    }

    pub fn execute_drop(&mut self, timestamp_us: u64) -> Result<(), AlsaRecoveryError> {
        if self.state == AlsaPcmState::Disconnected {
            return Err(AlsaRecoveryError::InvalidStateTransition {
                from: self.state,
                to: AlsaPcmState::Setup,
            });
        }
        let from_state = self.state;
        self.state = AlsaPcmState::Setup;
        self.stats.total_drop_calls += 1;
        self.prepare_attempts = 0;
        self.resume_attempts = 0;
        self.push_record(AlsaRecoveryRecord {
            timestamp_us,
            event: AlsaRecoveryEventKind::StreamDropped,
            from_state,
            to_state: AlsaPcmState::Setup,
            action: AlsaRecoveryAction::CallDrop,
            message_zh: "已执行 snd_pcm_drop 丢弃缓冲并回到 SETUP".to_string(),
        });
        Ok(())
    }

    pub fn mark_io_healthy(&mut self, timestamp_us: u64) {
        if self.stats.consecutive_xruns > 0 || self.prepare_attempts > 0 || self.resume_attempts > 0
        {
            self.stats.consecutive_xruns = 0;
            self.prepare_attempts = 0;
            self.resume_attempts = 0;
            self.current_backoff_us = self.policy.resume_backoff_initial_us;
            self.push_record(AlsaRecoveryRecord {
                timestamp_us,
                event: AlsaRecoveryEventKind::HealthyRecovered,
                from_state: self.state,
                to_state: self.state,
                action: AlsaRecoveryAction::ContinueIo,
                message_zh: "音频流恢复稳定运行，已重置连续异常与重试计数".to_string(),
            });
        }
    }

    pub fn build_report(&self) -> AlsaRecoveryReport {
        let mut score: f32 = 100.0;
        score -= (self.stats.total_epipe_count as f32) * 5.0;
        score -= (self.stats.total_estrpipe_count as f32) * 8.0;
        score -= (self.stats.total_fatal_errors as f32) * 40.0;
        score -= (self.stats.total_reopen_escalations as f32) * 25.0;
        let clamped_score = score.clamp(0.0, 100.0);

        let recommended_action = match self.state {
            AlsaPcmState::Disconnected => AlsaRecoveryAction::AbortAndReopen,
            AlsaPcmState::Suspended => AlsaRecoveryAction::CallResume,
            AlsaPcmState::Xrun | AlsaPcmState::Setup => AlsaRecoveryAction::CallPrepare,
            AlsaPcmState::Draining => AlsaRecoveryAction::CallDrain,
            AlsaPcmState::Open
            | AlsaPcmState::Prepared
            | AlsaPcmState::Running
            | AlsaPcmState::Paused => AlsaRecoveryAction::ContinueIo,
        };

        AlsaRecoveryReport {
            current_state: self.state,
            direction: self.geometry.direction,
            period_duration_us: self.geometry.period_duration_us(),
            buffer_duration_us: self.geometry.buffer_duration_us(),
            stats: self.stats.clone(),
            error_counts: self.error_counts.clone(),
            observed_errors: self.observed_errors.clone(),
            health_score: clamped_score,
            recommended_action,
            recent_records: self.history.clone(),
        }
    }

    fn push_record(&mut self, record: AlsaRecoveryRecord) {
        if self.history.len() >= MAX_HISTORY_RECORDS {
            self.history.remove(0);
        }
        self.history.push(record);
    }
}

#[cfg(test)]
mod tests;
