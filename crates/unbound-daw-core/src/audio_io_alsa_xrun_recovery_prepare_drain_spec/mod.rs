use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PcmStreamDirection {
    Playback,
    Capture,
}

impl PcmStreamDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playback => "播放流",
            Self::Capture => "采集流",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PcmState {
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

impl PcmState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Open => "已打开",
            Self::Setup => "已配置参数",
            Self::Prepared => "已就绪",
            Self::Running => "运行中",
            Self::Xrun => "欠载或溢载",
            Self::Draining => "排空中",
            Self::Paused => "已暂停",
            Self::Suspended => "已挂起",
            Self::Disconnected => "已断开",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaErrorCode {
    Epipe,
    Estrpipe,
    Eagain,
    Enodev,
    Eio,
}

impl AlsaErrorCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Epipe => "管道中断（XRUN）",
            Self::Estrpipe => "流管道挂起（ESTRPIPE）",
            Self::Eagain => "资源临时不可用（EAGAIN）",
            Self::Enodev => "设备不存在（ENODEV）",
            Self::Eio => "底层输入输出错误（EIO）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryAction {
    None,
    CallPrepare,
    WaitResumeThenPrepare,
    DrainAndPrepare,
    BackoffRetry,
    FailDisconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SilenceFillPattern {
    Zero,
    DitheredZero,
    RampDownThenZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrainPollStatus {
    InProgress { remaining_frames: u64 },
    Completed,
    TimedOut { elapsed_us: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaXrunError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidPeriodFrames {
        period_frames: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
        min_required: u32,
    },
    InvalidThreshold {
        field: &'static str,
        value: u32,
        limit: u32,
    },
    InvalidRetryLimit {
        field: &'static str,
    },
    InvalidDrainTimeout {
        drain_timeout_us: u64,
    },
    InvalidDeviceName,
    InvalidStateTransition {
        from: PcmState,
        operation: &'static str,
    },
    BufferAlignmentMismatch {
        buffer_len: usize,
        channels: u16,
        expected_samples: usize,
    },
    NonFiniteSample {
        index: usize,
    },
    DuplicateStreamId {
        stream_id: u32,
    },
    StreamNotFound {
        stream_id: u32,
    },
    UnrecoverableDeviceError {
        code: AlsaErrorCode,
    },
}

impl fmt::Display for AlsaXrunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 8000 至 384000 Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数无效：{channels}，允许范围为 1 至 128")
            }
            Self::InvalidPeriodFrames { period_frames } => {
                write!(f, "周期帧数无效：{period_frames}，允许范围为 16 至 16384")
            }
            Self::InvalidBufferFrames {
                buffer_frames,
                min_required,
            } => {
                write!(
                    f,
                    "缓冲区帧数不足：{buffer_frames}，至少需要 {min_required} 帧"
                )
            }
            Self::InvalidThreshold {
                field,
                value,
                limit,
            } => {
                write!(f, "参数 {field} 越界：当前值 {value}，上限为 {limit}")
            }
            Self::InvalidRetryLimit { field } => {
                write!(f, "重试上限参数 {field} 必须大于 0")
            }
            Self::InvalidDrainTimeout { drain_timeout_us } => {
                write!(f, "排空超时时间无效：{drain_timeout_us} 微秒，必须大于 0")
            }
            Self::InvalidDeviceName => {
                write!(f, "ALSA 设备名称不能为空")
            }
            Self::InvalidStateTransition { from, operation } => {
                write!(
                    f,
                    "当前状态「{}」不允许执行操作「{operation}」",
                    from.label_zh()
                )
            }
            Self::BufferAlignmentMismatch {
                buffer_len,
                channels,
                expected_samples,
            } => {
                write!(
                    f,
                    "静音填充缓冲长度不匹配：实际 {buffer_len} 采样，期望 {expected_samples} 采样（声道数 {channels}）"
                )
            }
            Self::NonFiniteSample { index } => {
                write!(f, "静音填充缓冲在索引 {index} 处包含非有限浮点样本")
            }
            Self::DuplicateStreamId { stream_id } => {
                write!(f, "音频流编号 {stream_id} 已存在，不能重复注册")
            }
            Self::StreamNotFound { stream_id } => {
                write!(f, "未找到音频流编号 {stream_id}")
            }
            Self::UnrecoverableDeviceError { code } => {
                write!(f, "遇到不可恢复的 ALSA 设备错误：{}", code.label_zh())
            }
        }
    }
}

impl std::error::Error for AlsaXrunError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRecoveryConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub period_frames: u32,
    pub buffer_frames: u32,
    pub start_threshold_frames: u32,
    pub stop_threshold_frames: u32,
    pub silence_threshold_frames: u32,
    pub silence_size_frames: u32,
    pub max_consecutive_xruns: u32,
    pub max_prepare_retries: u32,
    pub max_suspend_resume_retries: u32,
    pub drain_timeout_us: u64,
    pub prefill_periods: u32,
    pub fill_pattern: SilenceFillPattern,
}

impl AlsaRecoveryConfig {
    pub fn default_low_latency(sample_rate_hz: u32, channels: u16) -> Self {
        let period_frames = 128;
        let buffer_frames = 512;
        Self {
            sample_rate_hz,
            channels,
            period_frames,
            buffer_frames,
            start_threshold_frames: period_frames * 2,
            stop_threshold_frames: buffer_frames,
            silence_threshold_frames: period_frames,
            silence_size_frames: buffer_frames,
            max_consecutive_xruns: 8,
            max_prepare_retries: 4,
            max_suspend_resume_retries: 5,
            drain_timeout_us: 20_000,
            prefill_periods: 2,
            fill_pattern: SilenceFillPattern::Zero,
        }
    }

    pub fn validate(&self) -> Result<(), AlsaXrunError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(AlsaXrunError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(1..=128).contains(&self.channels) {
            return Err(AlsaXrunError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if !(16..=16_384).contains(&self.period_frames) {
            return Err(AlsaXrunError::InvalidPeriodFrames {
                period_frames: self.period_frames,
            });
        }
        let min_required = self.period_frames.saturating_mul(2);
        if self.buffer_frames < min_required {
            return Err(AlsaXrunError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
                min_required,
            });
        }
        if self.start_threshold_frames == 0 || self.start_threshold_frames > self.buffer_frames {
            return Err(AlsaXrunError::InvalidThreshold {
                field: "start_threshold_frames",
                value: self.start_threshold_frames,
                limit: self.buffer_frames,
            });
        }
        if self.stop_threshold_frames == 0 || self.stop_threshold_frames > self.buffer_frames {
            return Err(AlsaXrunError::InvalidThreshold {
                field: "stop_threshold_frames",
                value: self.stop_threshold_frames,
                limit: self.buffer_frames,
            });
        }
        if self.silence_threshold_frames > self.buffer_frames {
            return Err(AlsaXrunError::InvalidThreshold {
                field: "silence_threshold_frames",
                value: self.silence_threshold_frames,
                limit: self.buffer_frames,
            });
        }
        if self.silence_size_frames > self.buffer_frames {
            return Err(AlsaXrunError::InvalidThreshold {
                field: "silence_size_frames",
                value: self.silence_size_frames,
                limit: self.buffer_frames,
            });
        }
        if self.max_consecutive_xruns == 0 {
            return Err(AlsaXrunError::InvalidRetryLimit {
                field: "max_consecutive_xruns",
            });
        }
        if self.max_prepare_retries == 0 {
            return Err(AlsaXrunError::InvalidRetryLimit {
                field: "max_prepare_retries",
            });
        }
        if self.max_suspend_resume_retries == 0 {
            return Err(AlsaXrunError::InvalidRetryLimit {
                field: "max_suspend_resume_retries",
            });
        }
        if self.drain_timeout_us == 0 {
            return Err(AlsaXrunError::InvalidDrainTimeout {
                drain_timeout_us: self.drain_timeout_us,
            });
        }
        let max_periods = self.buffer_frames / self.period_frames;
        if self.prefill_periods == 0 || self.prefill_periods > max_periods {
            return Err(AlsaXrunError::InvalidThreshold {
                field: "prefill_periods",
                value: self.prefill_periods,
                limit: max_periods,
            });
        }
        Ok(())
    }

    pub fn period_duration_us(&self) -> u64 {
        let frames = u64::from(self.period_frames);
        let rate = u64::from(self.sample_rate_hz.max(1));
        frames.saturating_mul(1_000_000) / rate
    }

    pub fn buffer_duration_us(&self) -> u64 {
        let frames = u64::from(self.buffer_frames);
        let rate = u64::from(self.sample_rate_hz.max(1));
        frames.saturating_mul(1_000_000) / rate
    }

    pub fn recommended_prefill_frames(&self) -> u64 {
        u64::from(self.period_frames).saturating_mul(u64::from(self.prefill_periods))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaStreamSpec {
    pub stream_id: u32,
    pub device_name: String,
    pub direction: PcmStreamDirection,
    pub config: AlsaRecoveryConfig,
}

impl AlsaStreamSpec {
    pub fn validate(&self) -> Result<(), AlsaXrunError> {
        if self.device_name.trim().is_empty() {
            return Err(AlsaXrunError::InvalidDeviceName);
        }
        self.config.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparePlan {
    pub previous_state: PcmState,
    pub prefill_frames: u64,
    pub fill_pattern: SilenceFillPattern,
    pub attempt_index: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SilenceFillReport {
    pub frames_filled: u64,
    pub samples_written: usize,
    pub pattern: SilenceFillPattern,
    pub max_abs_sample: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryDecision {
    pub code: AlsaErrorCode,
    pub previous_state: PcmState,
    pub next_state: PcmState,
    pub action: RecoveryAction,
    pub backoff_us: u64,
    pub timestamp_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRecoverySnapshot {
    pub stream_id: u32,
    pub state: PcmState,
    pub consecutive_xruns: u32,
    pub total_xruns: u64,
    pub total_epipe: u64,
    pub total_estrpipe: u64,
    pub total_prepare_calls: u64,
    pub total_silence_frames_filled: u64,
    pub total_frames_written: u64,
    pub last_error: Option<AlsaErrorCode>,
    pub event_counts: BTreeMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct AlsaRecoveryMachine {
    spec: AlsaStreamSpec,
    state: PcmState,
    consecutive_xruns: u32,
    total_xruns: u64,
    total_epipe: u64,
    total_estrpipe: u64,
    prepare_attempts: u32,
    total_prepare_calls: u64,
    suspend_resume_attempts: u32,
    total_silence_frames_filled: u64,
    total_frames_written: u64,
    pending_drain_frames: u64,
    last_error: Option<AlsaErrorCode>,
    event_counts: BTreeMap<String, u64>,
}

impl AlsaRecoveryMachine {
    pub fn new(spec: AlsaStreamSpec) -> Result<Self, AlsaXrunError> {
        spec.validate()?;
        Ok(Self {
            spec,
            state: PcmState::Open,
            consecutive_xruns: 0,
            total_xruns: 0,
            total_epipe: 0,
            total_estrpipe: 0,
            prepare_attempts: 0,
            total_prepare_calls: 0,
            suspend_resume_attempts: 0,
            total_silence_frames_filled: 0,
            total_frames_written: 0,
            pending_drain_frames: 0,
            last_error: None,
            event_counts: BTreeMap::new(),
        })
    }

    pub fn spec(&self) -> &AlsaStreamSpec {
        &self.spec
    }

    pub fn state(&self) -> PcmState {
        self.state
    }

    fn record_event(&mut self, name: &str) {
        let entry = self.event_counts.entry(name.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    pub fn configure_hw_params(&mut self) -> Result<(), AlsaXrunError> {
        if self.state != PcmState::Open && self.state != PcmState::Setup {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "configure_hw_params",
            });
        }
        self.state = PcmState::Setup;
        self.record_event("configure_hw_params");
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<PreparePlan, AlsaXrunError> {
        let allowed = matches!(
            self.state,
            PcmState::Setup | PcmState::Xrun | PcmState::Draining | PcmState::Suspended
        );
        if !allowed {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_prepare",
            });
        }
        let previous_state = self.state;
        self.prepare_attempts = self.prepare_attempts.saturating_add(1);
        self.total_prepare_calls = self.total_prepare_calls.saturating_add(1);
        self.pending_drain_frames = 0;
        self.state = PcmState::Prepared;
        self.record_event("snd_pcm_prepare");
        Ok(PreparePlan {
            previous_state,
            prefill_frames: self.spec.config.recommended_prefill_frames(),
            fill_pattern: self.spec.config.fill_pattern,
            attempt_index: self.prepare_attempts,
        })
    }

    pub fn prefill_silence(
        &mut self,
        buffer: &mut [f32],
        frames: usize,
    ) -> Result<SilenceFillReport, AlsaXrunError> {
        if self.state != PcmState::Prepared && self.state != PcmState::Running {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "prefill_silence",
            });
        }
        let channels = usize::from(self.spec.config.channels);
        let expected_samples = frames.saturating_mul(channels);
        if buffer.len() < expected_samples {
            return Err(AlsaXrunError::BufferAlignmentMismatch {
                buffer_len: buffer.len(),
                channels: self.spec.config.channels,
                expected_samples,
            });
        }
        let mut max_abs_sample = 0.0_f32;
        for frame_idx in 0..frames {
            let ramp = if frames > 1 {
                1.0_f32 - (frame_idx as f32 / (frames - 1) as f32)
            } else {
                0.0_f32
            };
            for ch in 0..channels {
                let sample_idx = frame_idx * channels + ch;
                let value = match self.spec.config.fill_pattern {
                    SilenceFillPattern::Zero => 0.0_f32,
                    SilenceFillPattern::DitheredZero => {
                        if (frame_idx + ch) % 2 == 0 {
                            1.0e-7_f32
                        } else {
                            -1.0e-7_f32
                        }
                    }
                    SilenceFillPattern::RampDownThenZero => {
                        let existing = buffer[sample_idx];
                        if !existing.is_finite() {
                            return Err(AlsaXrunError::NonFiniteSample { index: sample_idx });
                        }
                        existing * ramp
                    }
                };
                if !value.is_finite() {
                    return Err(AlsaXrunError::NonFiniteSample { index: sample_idx });
                }
                buffer[sample_idx] = value;
                let abs_val = value.abs();
                if abs_val > max_abs_sample {
                    max_abs_sample = abs_val;
                }
            }
        }
        self.total_silence_frames_filled = self
            .total_silence_frames_filled
            .saturating_add(frames as u64);
        self.record_event("prefill_silence");
        Ok(SilenceFillReport {
            frames_filled: frames as u64,
            samples_written: expected_samples,
            pattern: self.spec.config.fill_pattern,
            max_abs_sample,
        })
    }

    pub fn start(&mut self) -> Result<(), AlsaXrunError> {
        if self.state != PcmState::Prepared && self.state != PcmState::Paused {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_start",
            });
        }
        self.state = PcmState::Running;
        self.record_event("snd_pcm_start");
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), AlsaXrunError> {
        if self.state != PcmState::Running {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_pause",
            });
        }
        self.state = PcmState::Paused;
        self.record_event("snd_pcm_pause");
        Ok(())
    }

    pub fn write_frames(&mut self, frames: u64) -> Result<(), AlsaXrunError> {
        if self.state != PcmState::Running {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_writei",
            });
        }
        self.total_frames_written = self.total_frames_written.saturating_add(frames);
        if frames > 0 {
            self.consecutive_xruns = 0;
            self.prepare_attempts = 0;
            self.suspend_resume_attempts = 0;
        }
        self.record_event("snd_pcm_writei");
        Ok(())
    }

    pub fn handle_pcm_error(
        &mut self,
        code: AlsaErrorCode,
        timestamp_us: u64,
    ) -> Result<RecoveryDecision, AlsaXrunError> {
        if self.state == PcmState::Disconnected {
            return Err(AlsaXrunError::UnrecoverableDeviceError { code });
        }
        let previous_state = self.state;
        self.last_error = Some(code);
        let period_us = self.spec.config.period_duration_us().max(100);
        let (next_state, action, backoff_us) = match code {
            AlsaErrorCode::Epipe => {
                self.total_xruns = self.total_xruns.saturating_add(1);
                self.total_epipe = self.total_epipe.saturating_add(1);
                self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
                self.record_event("error_epipe");
                if self.consecutive_xruns > self.spec.config.max_consecutive_xruns {
                    (PcmState::Disconnected, RecoveryAction::FailDisconnect, 0)
                } else {
                    (PcmState::Xrun, RecoveryAction::CallPrepare, period_us)
                }
            }
            AlsaErrorCode::Estrpipe => {
                self.total_estrpipe = self.total_estrpipe.saturating_add(1);
                self.suspend_resume_attempts = self.suspend_resume_attempts.saturating_add(1);
                self.record_event("error_estrpipe");
                if self.suspend_resume_attempts > self.spec.config.max_suspend_resume_retries {
                    (PcmState::Disconnected, RecoveryAction::FailDisconnect, 0)
                } else {
                    let shift = self.suspend_resume_attempts.min(5);
                    let wait = period_us.saturating_mul(1_u64 << shift);
                    (
                        PcmState::Suspended,
                        RecoveryAction::WaitResumeThenPrepare,
                        wait,
                    )
                }
            }
            AlsaErrorCode::Eagain => {
                self.record_event("error_eagain");
                (self.state, RecoveryAction::BackoffRetry, period_us / 2)
            }
            AlsaErrorCode::Enodev => {
                self.record_event("error_enodev");
                (PcmState::Disconnected, RecoveryAction::FailDisconnect, 0)
            }
            AlsaErrorCode::Eio => {
                self.record_event("error_eio");
                if self.prepare_attempts < self.spec.config.max_prepare_retries {
                    (PcmState::Xrun, RecoveryAction::DrainAndPrepare, period_us)
                } else {
                    (PcmState::Disconnected, RecoveryAction::FailDisconnect, 0)
                }
            }
        };
        self.state = next_state;
        Ok(RecoveryDecision {
            code,
            previous_state,
            next_state,
            action,
            backoff_us,
            timestamp_us,
        })
    }

    pub fn complete_suspend_resume(
        &mut self,
        resume_ok: bool,
    ) -> Result<RecoveryAction, AlsaXrunError> {
        if self.state != PcmState::Suspended {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_resume",
            });
        }
        if resume_ok {
            self.state = PcmState::Xrun;
            self.suspend_resume_attempts = 0;
            self.record_event("resume_ok");
            return Ok(RecoveryAction::CallPrepare);
        }
        self.suspend_resume_attempts = self.suspend_resume_attempts.saturating_add(1);
        self.record_event("resume_retry");
        if self.suspend_resume_attempts > self.spec.config.max_suspend_resume_retries {
            self.state = PcmState::Disconnected;
            Ok(RecoveryAction::FailDisconnect)
        } else {
            Ok(RecoveryAction::WaitResumeThenPrepare)
        }
    }

    pub fn begin_drain(&mut self, remaining_frames: u64) -> Result<(), AlsaXrunError> {
        if self.state != PcmState::Running && self.state != PcmState::Prepared {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "snd_pcm_drain",
            });
        }
        self.pending_drain_frames = remaining_frames;
        self.state = PcmState::Draining;
        self.record_event("snd_pcm_drain");
        Ok(())
    }

    pub fn poll_drain(
        &mut self,
        elapsed_us: u64,
        drained_frames: u64,
    ) -> Result<DrainPollStatus, AlsaXrunError> {
        if self.state != PcmState::Draining {
            return Err(AlsaXrunError::InvalidStateTransition {
                from: self.state,
                operation: "poll_drain",
            });
        }
        self.pending_drain_frames = self.pending_drain_frames.saturating_sub(drained_frames);
        if self.pending_drain_frames == 0 {
            self.state = PcmState::Setup;
            self.record_event("drain_completed");
            return Ok(DrainPollStatus::Completed);
        }
        if elapsed_us >= self.spec.config.drain_timeout_us {
            self.state = PcmState::Xrun;
            self.record_event("drain_timeout");
            return Ok(DrainPollStatus::TimedOut { elapsed_us });
        }
        Ok(DrainPollStatus::InProgress {
            remaining_frames: self.pending_drain_frames,
        })
    }

    pub fn snapshot(&self) -> AlsaRecoverySnapshot {
        AlsaRecoverySnapshot {
            stream_id: self.spec.stream_id,
            state: self.state,
            consecutive_xruns: self.consecutive_xruns,
            total_xruns: self.total_xruns,
            total_epipe: self.total_epipe,
            total_estrpipe: self.total_estrpipe,
            total_prepare_calls: self.total_prepare_calls,
            total_silence_frames_filled: self.total_silence_frames_filled,
            total_frames_written: self.total_frames_written,
            last_error: self.last_error,
            event_counts: self.event_counts.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaFleetAuditSummary {
    pub stream_count: usize,
    pub running_count: usize,
    pub recovering_count: usize,
    pub disconnected_count: usize,
    pub total_xruns: u64,
    pub total_prepare_calls: u64,
    pub total_silence_frames_filled: u64,
}

#[derive(Debug, Default)]
pub struct AlsaRecoveryRegistry {
    streams: BTreeMap<u32, AlsaRecoveryMachine>,
}

impl AlsaRecoveryRegistry {
    pub fn new() -> Self {
        Self {
            streams: BTreeMap::new(),
        }
    }

    pub fn register_stream(&mut self, spec: AlsaStreamSpec) -> Result<(), AlsaXrunError> {
        let stream_id = spec.stream_id;
        if self.streams.contains_key(&stream_id) {
            return Err(AlsaXrunError::DuplicateStreamId { stream_id });
        }
        let machine = AlsaRecoveryMachine::new(spec)?;
        self.streams.insert(stream_id, machine);
        Ok(())
    }

    pub fn get(&self, stream_id: u32) -> Option<&AlsaRecoveryMachine> {
        self.streams.get(&stream_id)
    }

    pub fn get_mut(&mut self, stream_id: u32) -> Result<&mut AlsaRecoveryMachine, AlsaXrunError> {
        self.streams
            .get_mut(&stream_id)
            .ok_or(AlsaXrunError::StreamNotFound { stream_id })
    }

    pub fn healthy_stream_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for (id, machine) in &self.streams {
            if matches!(machine.state(), PcmState::Prepared | PcmState::Running) {
                ids.insert(*id);
            }
        }
        ids
    }

    pub fn disconnected_stream_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for (id, machine) in &self.streams {
            if machine.state() == PcmState::Disconnected {
                ids.insert(*id);
            }
        }
        ids
    }

    pub fn audit_summary(&self) -> AlsaFleetAuditSummary {
        let mut running_count = 0;
        let mut recovering_count = 0;
        let mut disconnected_count = 0;
        let mut total_xruns = 0_u64;
        let mut total_prepare_calls = 0_u64;
        let mut total_silence_frames_filled = 0_u64;
        for machine in self.streams.values() {
            match machine.state() {
                PcmState::Running => running_count += 1,
                PcmState::Xrun | PcmState::Suspended | PcmState::Draining => recovering_count += 1,
                PcmState::Disconnected => disconnected_count += 1,
                PcmState::Open | PcmState::Setup | PcmState::Prepared | PcmState::Paused => {}
            }
            let snap = machine.snapshot();
            total_xruns = total_xruns.saturating_add(snap.total_xruns);
            total_prepare_calls = total_prepare_calls.saturating_add(snap.total_prepare_calls);
            total_silence_frames_filled =
                total_silence_frames_filled.saturating_add(snap.total_silence_frames_filled);
        }
        AlsaFleetAuditSummary {
            stream_count: self.streams.len(),
            running_count,
            recovering_count,
            disconnected_count,
            total_xruns,
            total_prepare_calls,
            total_silence_frames_filled,
        }
    }
}

#[cfg(test)]
mod tests;
