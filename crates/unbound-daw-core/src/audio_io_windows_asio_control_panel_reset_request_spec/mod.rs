use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_RESET_INTERVAL_MS: u64 = 150;
const MAX_CALLBACK_DEPTH: u32 = 1;
const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_SUPPORTED_CHANNELS: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioMessageSelector {
    SelectorSupported,
    EngineVersion,
    ResetRequest,
    BufferSizeChange,
    ResyncRequest,
    LatenciesChanged,
    SupportsTimeInfo,
    SupportsTimeCode,
    MmcCommand,
    SupportsInputMonitor,
    Overload,
    SampleRateDidChange,
    Unknown(i32),
}

impl AsioMessageSelector {
    pub fn from_raw(selector: i32) -> Self {
        match selector {
            1 => Self::SelectorSupported,
            2 => Self::EngineVersion,
            3 => Self::ResetRequest,
            4 => Self::BufferSizeChange,
            5 => Self::ResyncRequest,
            6 => Self::LatenciesChanged,
            7 => Self::SupportsTimeInfo,
            8 => Self::SupportsTimeCode,
            9 => Self::MmcCommand,
            10 => Self::SupportsInputMonitor,
            15 => Self::Overload,
            16 => Self::SampleRateDidChange,
            other => Self::Unknown(other),
        }
    }

    pub fn is_supported_by_host(self) -> bool {
        matches!(
            self,
            Self::SelectorSupported
                | Self::EngineVersion
                | Self::ResetRequest
                | Self::BufferSizeChange
                | Self::ResyncRequest
                | Self::LatenciesChanged
                | Self::SupportsTimeInfo
                | Self::Overload
                | Self::SampleRateDidChange
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioClockSourceKind {
    Internal,
    WordClock,
    Spdif,
    Adat,
    AesEbu,
    Madi,
    Dante,
    ExternalOther,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioClockSourceDescriptor {
    pub index: u32,
    pub associated_channel: u32,
    pub associated_group: u32,
    pub is_current: bool,
    pub kind: AsioClockSourceKind,
    pub name: String,
    pub nominal_rate_hz: u32,
    pub locked: bool,
}

impl AsioClockSourceDescriptor {
    pub fn validate(&self) -> Result<(), AsioResetError> {
        if self.name.trim().is_empty() {
            return Err(AsioResetError::InvalidClockSource {
                index: self.index,
                reason: String::from("时钟源名称不能为空"),
            });
        }
        if !is_valid_sample_rate(self.nominal_rate_hz) {
            return Err(AsioResetError::InvalidSampleRate {
                rate_hz: self.nominal_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioDriverLifecycleState {
    Idle,
    Loaded,
    Initialized,
    Prepared,
    Running,
    ResetPending,
    Disposing,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioCallbackKind {
    None,
    BufferSwitch,
    BufferSwitchTimeInfo,
    SampleRateDidChange,
    AsioMessage,
}

impl AsioCallbackKind {
    pub fn is_realtime_audio_thread(self) -> bool {
        matches!(self, Self::BufferSwitch | Self::BufferSwitchTimeInfo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioResetReason {
    ControlPanelChange,
    BufferSizeChange,
    SampleRateChange,
    ClockSourceChange,
    HardwareResync,
    DriverOverload,
    ManualHostReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioResetDisposition {
    DeferredFromRealtime {
        reset_epoch: u64,
        reason_count: usize,
    },
    CoalescedPending {
        reset_epoch: u64,
        reason_count: usize,
    },
    ScheduledOnControlThread {
        reset_epoch: u64,
        reason_count: usize,
    },
    RateLimitedDeferred {
        reset_epoch: u64,
        remaining_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioMessageDecision {
    Acknowledge(i32),
    ResetDisposition(AsioResetDisposition),
    LatencyRefreshRequired,
    ResyncScheduled,
    OverloadRecorded,
    SampleRateResetScheduled,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioBufferConfig {
    pub min_size: u32,
    pub max_size: u32,
    pub preferred_size: u32,
    pub granularity: i32,
    pub current_size: u32,
    pub input_channels: u32,
    pub output_channels: u32,
}

impl AsioBufferConfig {
    pub fn validate(&self) -> Result<(), AsioResetError> {
        if self.min_size == 0 || self.max_size < self.min_size {
            return Err(AsioResetError::InvalidBufferConfig {
                detail: format!(
                    "缓冲区范围无效：min={}, max={}",
                    self.min_size, self.max_size
                ),
            });
        }
        if self.input_channels == 0 && self.output_channels == 0 {
            return Err(AsioResetError::InvalidBufferConfig {
                detail: String::from("输入与输出通道数不能同时为 0"),
            });
        }
        if self.input_channels > MAX_SUPPORTED_CHANNELS
            || self.output_channels > MAX_SUPPORTED_CHANNELS
        {
            return Err(AsioResetError::InvalidBufferConfig {
                detail: format!(
                    "通道数超出安全上限 {}：input={}, output={}",
                    MAX_SUPPORTED_CHANNELS, self.input_channels, self.output_channels
                ),
            });
        }
        self.validate_size(self.preferred_size)?;
        self.validate_size(self.current_size)?;
        Ok(())
    }

    pub fn validate_size(&self, size: u32) -> Result<(), AsioResetError> {
        if size == 0 || size < self.min_size || size > self.max_size {
            return Err(AsioResetError::InvalidBufferSize {
                size,
                min_size: self.min_size,
                max_size: self.max_size,
                granularity: self.granularity,
            });
        }
        if self.granularity == -1 {
            if !size.is_power_of_two() {
                return Err(AsioResetError::InvalidBufferSize {
                    size,
                    min_size: self.min_size,
                    max_size: self.max_size,
                    granularity: self.granularity,
                });
            }
        } else if self.granularity == 0 {
            if size != self.preferred_size {
                return Err(AsioResetError::InvalidBufferSize {
                    size,
                    min_size: self.min_size,
                    max_size: self.max_size,
                    granularity: self.granularity,
                });
            }
        } else if self.granularity > 0 {
            let step = self.granularity as u32;
            let offset = size - self.min_size;
            if offset % step != 0 {
                return Err(AsioResetError::InvalidBufferSize {
                    size,
                    min_size: self.min_size,
                    max_size: self.max_size,
                    granularity: self.granularity,
                });
            }
        } else {
            return Err(AsioResetError::InvalidBufferConfig {
                detail: format!("不支持的缓冲区粒度：{}", self.granularity),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioLatencySnapshot {
    pub input_frames: u32,
    pub output_frames: u32,
    pub sample_rate_hz: u32,
}

impl AsioLatencySnapshot {
    pub fn total_roundtrip_frames(&self) -> u64 {
        u64::from(self.input_frames) + u64::from(self.output_frames)
    }

    pub fn roundtrip_ms(&self) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (self.total_roundtrip_frames() as f64) * 1_000.0 / (self.sample_rate_hz as f64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioClockSwitchResult {
    pub previous_index: u32,
    pub new_index: u32,
    pub target_locked: bool,
    pub nominal_rate_hz: u32,
    pub reset_disposition: Option<AsioResetDisposition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioResetExecutionReport {
    pub executed_epoch: u64,
    pub reasons: BTreeSet<AsioResetReason>,
    pub previous_sample_rate_hz: u32,
    pub new_sample_rate_hz: u32,
    pub previous_buffer_size: u32,
    pub new_buffer_size: u32,
    pub restarted_stream: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AsioResetTelemetry {
    pub resets_requested: u64,
    pub resets_coalesced: u64,
    pub resets_executed: u64,
    pub resets_deferred_from_rt: u64,
    pub resets_rate_limited: u64,
    pub reentrant_calls_blocked: u64,
    pub buffer_switches_processed: u64,
    pub clock_switches_completed: u64,
    pub resync_requests: u64,
    pub overload_events: u64,
    pub latency_changes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioControllerSnapshot {
    pub lifecycle: AsioDriverLifecycleState,
    pub active_callback: AsioCallbackKind,
    pub callback_depth: u32,
    pub double_buffer_index: u8,
    pub sample_rate_hz: u32,
    pub buffer_size: u32,
    pub active_clock_index: u32,
    pub control_panel_open: bool,
    pub pending_reasons: BTreeSet<AsioResetReason>,
    pub reset_epoch: u64,
    pub latencies: AsioLatencySnapshot,
    pub telemetry: AsioResetTelemetry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioResetError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBufferConfig {
        detail: String,
    },
    InvalidBufferSize {
        size: u32,
        min_size: u32,
        max_size: u32,
        granularity: i32,
    },
    InvalidClockSource {
        index: u32,
        reason: String,
    },
    ClockSourceNotFound {
        index: u32,
    },
    InvalidDoubleBufferIndex {
        index: u8,
    },
    InvalidStateTransition {
        from: AsioDriverLifecycleState,
        action: &'static str,
    },
    ReentrantCallBlocked {
        active_callback: AsioCallbackKind,
        attempted_action: &'static str,
    },
    CallbackDepthOverflow {
        depth: u32,
    },
    CallbackNotActive,
    NoPendingReset,
    ControlPanelAlreadyOpen,
    ControlPanelNotOpen,
}

impl fmt::Display for AsioResetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "不支持的 ASIO 采样率：{} Hz（允许范围 {}..={} Hz）",
                    rate_hz, MIN_SUPPORTED_SAMPLE_RATE_HZ, MAX_SUPPORTED_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidBufferConfig { detail } => {
                write!(f, "ASIO 缓冲区配置非法：{}", detail)
            }
            Self::InvalidBufferSize {
                size,
                min_size,
                max_size,
                granularity,
            } => {
                write!(
                    f,
                    "ASIO 缓冲区大小 {} 不符合驱动约束（min={}, max={}, granularity={}）",
                    size, min_size, max_size, granularity
                )
            }
            Self::InvalidClockSource { index, reason } => {
                write!(f, "ASIO 时钟源索引 {} 配置非法：{}", index, reason)
            }
            Self::ClockSourceNotFound { index } => {
                write!(f, "未找到指定的 ASIO 时钟源索引：{}", index)
            }
            Self::InvalidDoubleBufferIndex { index } => {
                write!(f, "ASIO 双缓冲索引非法：{}（仅允许 0 或 1）", index)
            }
            Self::InvalidStateTransition { from, action } => {
                write!(
                    f,
                    "当前 ASIO 生命周期状态 {:?} 不允许执行操作：{}",
                    from, action
                )
            }
            Self::ReentrantCallBlocked {
                active_callback,
                attempted_action,
            } => {
                write!(
                    f,
                    "检测到 ASIO 回调重入风险（当前回调 {:?}），已阻止危险操作：{}",
                    active_callback, attempted_action
                )
            }
            Self::CallbackDepthOverflow { depth } => {
                write!(f, "ASIO 实时回调嵌套深度溢出：{}", depth)
            }
            Self::CallbackNotActive => {
                write!(f, "当前没有正在执行的 ASIO 回调可退出")
            }
            Self::NoPendingReset => {
                write!(f, "当前没有待执行的 ASIO 重置请求")
            }
            Self::ControlPanelAlreadyOpen => {
                write!(f, "ASIO 控制面板已处于打开状态")
            }
            Self::ControlPanelNotOpen => {
                write!(f, "ASIO 控制面板当前未打开")
            }
        }
    }
}

impl Error for AsioResetError {}

#[derive(Debug, Clone)]
pub struct AsioResetController {
    lifecycle: AsioDriverLifecycleState,
    active_callback: AsioCallbackKind,
    callback_depth: u32,
    double_buffer_index: u8,
    sample_rate_hz: u32,
    buffer_config: AsioBufferConfig,
    clock_sources: BTreeMap<u32, AsioClockSourceDescriptor>,
    active_clock_index: u32,
    latencies: AsioLatencySnapshot,
    pending_reasons: BTreeSet<AsioResetReason>,
    reset_epoch: u64,
    last_reset_timestamp_ms: Option<u64>,
    min_reset_interval_ms: u64,
    control_panel_open: bool,
    telemetry: AsioResetTelemetry,
}

impl AsioResetController {
    pub fn new(
        sample_rate_hz: u32,
        buffer_config: AsioBufferConfig,
        default_clock: AsioClockSourceDescriptor,
    ) -> Result<Self, AsioResetError> {
        if !is_valid_sample_rate(sample_rate_hz) {
            return Err(AsioResetError::InvalidSampleRate {
                rate_hz: sample_rate_hz,
            });
        }
        buffer_config.validate()?;
        default_clock.validate()?;

        let active_clock_index = default_clock.index;
        let mut clock_sources = BTreeMap::new();
        let mut normalized_clock = default_clock;
        normalized_clock.is_current = true;
        clock_sources.insert(active_clock_index, normalized_clock);

        let latencies = AsioLatencySnapshot {
            input_frames: buffer_config.current_size,
            output_frames: buffer_config.current_size,
            sample_rate_hz,
        };

        Ok(Self {
            lifecycle: AsioDriverLifecycleState::Loaded,
            active_callback: AsioCallbackKind::None,
            callback_depth: 0,
            double_buffer_index: 0,
            sample_rate_hz,
            buffer_config,
            clock_sources,
            active_clock_index,
            latencies,
            pending_reasons: BTreeSet::new(),
            reset_epoch: 0,
            last_reset_timestamp_ms: None,
            min_reset_interval_ms: DEFAULT_MIN_RESET_INTERVAL_MS,
            control_panel_open: false,
            telemetry: AsioResetTelemetry::default(),
        })
    }

    pub fn set_min_reset_interval_ms(&mut self, interval_ms: u64) {
        self.min_reset_interval_ms = interval_ms;
    }

    pub fn initialize(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOInit")?;
        if self.lifecycle != AsioDriverLifecycleState::Loaded {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "初始化驱动",
            });
        }
        self.lifecycle = AsioDriverLifecycleState::Initialized;
        Ok(())
    }

    pub fn prepare_buffers(&mut self, config: AsioBufferConfig) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOCreateBuffers")?;
        if !matches!(
            self.lifecycle,
            AsioDriverLifecycleState::Initialized | AsioDriverLifecycleState::ResetPending
        ) {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "创建音频缓冲区",
            });
        }
        config.validate()?;
        self.buffer_config = config;
        self.latencies.input_frames = config.current_size;
        self.latencies.output_frames = config.current_size;
        self.lifecycle = AsioDriverLifecycleState::Prepared;
        Ok(())
    }

    pub fn start(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOStart")?;
        if self.lifecycle != AsioDriverLifecycleState::Prepared {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "启动音频流",
            });
        }
        self.lifecycle = AsioDriverLifecycleState::Running;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOStop")?;
        if !matches!(
            self.lifecycle,
            AsioDriverLifecycleState::Running | AsioDriverLifecycleState::ResetPending
        ) {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "停止音频流",
            });
        }
        self.lifecycle = AsioDriverLifecycleState::Prepared;
        Ok(())
    }

    pub fn enter_buffer_switch(
        &mut self,
        double_buffer_index: u8,
        with_time_info: bool,
    ) -> Result<(), AsioResetError> {
        if double_buffer_index > 1 {
            return Err(AsioResetError::InvalidDoubleBufferIndex {
                index: double_buffer_index,
            });
        }
        if self.lifecycle != AsioDriverLifecycleState::Running {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "进入 bufferSwitch 回调",
            });
        }
        if self.callback_depth >= MAX_CALLBACK_DEPTH {
            self.telemetry.reentrant_calls_blocked += 1;
            return Err(AsioResetError::CallbackDepthOverflow {
                depth: self.callback_depth + 1,
            });
        }
        self.callback_depth += 1;
        self.active_callback = if with_time_info {
            AsioCallbackKind::BufferSwitchTimeInfo
        } else {
            AsioCallbackKind::BufferSwitch
        };
        self.double_buffer_index = double_buffer_index;
        self.telemetry.buffer_switches_processed += 1;
        Ok(())
    }

    pub fn exit_buffer_switch(&mut self) -> Result<(), AsioResetError> {
        if self.callback_depth == 0 {
            return Err(AsioResetError::CallbackNotActive);
        }
        self.callback_depth -= 1;
        if self.callback_depth == 0 {
            self.active_callback = AsioCallbackKind::None;
        }
        Ok(())
    }

    pub fn handle_asio_message(
        &mut self,
        selector: AsioMessageSelector,
        value: i32,
        timestamp_ms: u64,
    ) -> Result<AsioMessageDecision, AsioResetError> {
        match selector {
            AsioMessageSelector::SelectorSupported => {
                let target = AsioMessageSelector::from_raw(value);
                Ok(AsioMessageDecision::Acknowledge(i32::from(
                    target.is_supported_by_host(),
                )))
            }
            AsioMessageSelector::EngineVersion => Ok(AsioMessageDecision::Acknowledge(2)),
            AsioMessageSelector::SupportsTimeInfo => Ok(AsioMessageDecision::Acknowledge(1)),
            AsioMessageSelector::ResetRequest => {
                let disposition =
                    self.request_reset(AsioResetReason::ControlPanelChange, timestamp_ms)?;
                Ok(AsioMessageDecision::ResetDisposition(disposition))
            }
            AsioMessageSelector::BufferSizeChange => {
                let disposition =
                    self.request_reset(AsioResetReason::BufferSizeChange, timestamp_ms)?;
                Ok(AsioMessageDecision::ResetDisposition(disposition))
            }
            AsioMessageSelector::SampleRateDidChange => {
                let _ = self.request_reset(AsioResetReason::SampleRateChange, timestamp_ms)?;
                Ok(AsioMessageDecision::SampleRateResetScheduled)
            }
            AsioMessageSelector::ResyncRequest => {
                self.telemetry.resync_requests += 1;
                let _ = self.request_reset(AsioResetReason::HardwareResync, timestamp_ms)?;
                Ok(AsioMessageDecision::ResyncScheduled)
            }
            AsioMessageSelector::LatenciesChanged => {
                self.telemetry.latency_changes += 1;
                Ok(AsioMessageDecision::LatencyRefreshRequired)
            }
            AsioMessageSelector::Overload => {
                self.telemetry.overload_events += 1;
                Ok(AsioMessageDecision::OverloadRecorded)
            }
            _ => Ok(AsioMessageDecision::Unsupported),
        }
    }

    pub fn request_reset(
        &mut self,
        reason: AsioResetReason,
        timestamp_ms: u64,
    ) -> Result<AsioResetDisposition, AsioResetError> {
        self.telemetry.resets_requested += 1;

        let already_pending = !self.pending_reasons.is_empty();
        if !already_pending {
            self.reset_epoch += 1;
        }
        self.pending_reasons.insert(reason);
        let reason_count = self.pending_reasons.len();

        if self.active_callback.is_realtime_audio_thread() {
            self.telemetry.resets_deferred_from_rt += 1;
            if already_pending {
                self.telemetry.resets_coalesced += 1;
            }
            return Ok(AsioResetDisposition::DeferredFromRealtime {
                reset_epoch: self.reset_epoch,
                reason_count,
            });
        }

        if let Some(last_ts) = self.last_reset_timestamp_ms {
            let elapsed = timestamp_ms.saturating_sub(last_ts);
            if elapsed < self.min_reset_interval_ms {
                self.telemetry.resets_rate_limited += 1;
                return Ok(AsioResetDisposition::RateLimitedDeferred {
                    reset_epoch: self.reset_epoch,
                    remaining_ms: self.min_reset_interval_ms - elapsed,
                });
            }
        }

        if already_pending {
            self.telemetry.resets_coalesced += 1;
            if matches!(
                self.lifecycle,
                AsioDriverLifecycleState::Running | AsioDriverLifecycleState::Prepared
            ) {
                self.lifecycle = AsioDriverLifecycleState::ResetPending;
            }
            return Ok(AsioResetDisposition::CoalescedPending {
                reset_epoch: self.reset_epoch,
                reason_count,
            });
        }

        if matches!(
            self.lifecycle,
            AsioDriverLifecycleState::Running | AsioDriverLifecycleState::Prepared
        ) {
            self.lifecycle = AsioDriverLifecycleState::ResetPending;
        }

        Ok(AsioResetDisposition::ScheduledOnControlThread {
            reset_epoch: self.reset_epoch,
            reason_count,
        })
    }

    pub fn execute_pending_reset(
        &mut self,
        timestamp_ms: u64,
        new_sample_rate_hz: Option<u32>,
        new_buffer_size: Option<u32>,
    ) -> Result<AsioResetExecutionReport, AsioResetError> {
        self.guard_non_reentrant("ASIOExecuteReset")?;
        if self.pending_reasons.is_empty() {
            return Err(AsioResetError::NoPendingReset);
        }

        let previous_sample_rate_hz = self.sample_rate_hz;
        let previous_buffer_size = self.buffer_config.current_size;

        if let Some(rate) = new_sample_rate_hz {
            if !is_valid_sample_rate(rate) {
                return Err(AsioResetError::InvalidSampleRate { rate_hz: rate });
            }
            self.sample_rate_hz = rate;
            self.latencies.sample_rate_hz = rate;
        }

        if let Some(size) = new_buffer_size {
            self.buffer_config.validate_size(size)?;
            self.buffer_config.current_size = size;
            self.latencies.input_frames = size;
            self.latencies.output_frames = size;
        }

        let reasons = std::mem::take(&mut self.pending_reasons);
        self.last_reset_timestamp_ms = Some(timestamp_ms);
        self.telemetry.resets_executed += 1;

        let restarted_stream = matches!(
            self.lifecycle,
            AsioDriverLifecycleState::ResetPending | AsioDriverLifecycleState::Running
        );
        if restarted_stream {
            self.lifecycle = AsioDriverLifecycleState::Running;
        } else if self.lifecycle == AsioDriverLifecycleState::Prepared {
            self.lifecycle = AsioDriverLifecycleState::Prepared;
        }

        Ok(AsioResetExecutionReport {
            executed_epoch: self.reset_epoch,
            reasons,
            previous_sample_rate_hz,
            new_sample_rate_hz: self.sample_rate_hz,
            previous_buffer_size,
            new_buffer_size: self.buffer_config.current_size,
            restarted_stream,
        })
    }

    pub fn register_clock_source(
        &mut self,
        descriptor: AsioClockSourceDescriptor,
    ) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIORegisterClockSource")?;
        descriptor.validate()?;
        let index = descriptor.index;
        let mut entry = descriptor;
        entry.is_current = index == self.active_clock_index;
        self.clock_sources.insert(index, entry);
        Ok(())
    }

    pub fn switch_clock_source(
        &mut self,
        target_index: u32,
        timestamp_ms: u64,
    ) -> Result<AsioClockSwitchResult, AsioResetError> {
        self.guard_non_reentrant("ASIOSetClockSource")?;
        let target = self.clock_sources.get(&target_index).cloned().ok_or(
            AsioResetError::ClockSourceNotFound {
                index: target_index,
            },
        )?;

        let previous_index = self.active_clock_index;
        if let Some(prev) = self.clock_sources.get_mut(&previous_index) {
            prev.is_current = false;
        }
        if let Some(next) = self.clock_sources.get_mut(&target_index) {
            next.is_current = true;
        }
        self.active_clock_index = target_index;
        self.telemetry.clock_switches_completed += 1;

        let needs_reset = target.nominal_rate_hz != self.sample_rate_hz || !target.locked;
        let reset_disposition = if needs_reset {
            Some(self.request_reset(AsioResetReason::ClockSourceChange, timestamp_ms)?)
        } else {
            None
        };

        Ok(AsioClockSwitchResult {
            previous_index,
            new_index: target_index,
            target_locked: target.locked,
            nominal_rate_hz: target.nominal_rate_hz,
            reset_disposition,
        })
    }

    pub fn update_latencies(
        &mut self,
        input_frames: u32,
        output_frames: u32,
    ) -> Result<AsioLatencySnapshot, AsioResetError> {
        if self.active_callback.is_realtime_audio_thread() {
            self.telemetry.reentrant_calls_blocked += 1;
            return Err(AsioResetError::ReentrantCallBlocked {
                active_callback: self.active_callback,
                attempted_action: "ASIOGetLatencies",
            });
        }
        self.latencies = AsioLatencySnapshot {
            input_frames,
            output_frames,
            sample_rate_hz: self.sample_rate_hz,
        };
        Ok(self.latencies)
    }

    pub fn open_control_panel(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOControlPanel")?;
        if self.control_panel_open {
            return Err(AsioResetError::ControlPanelAlreadyOpen);
        }
        if !matches!(
            self.lifecycle,
            AsioDriverLifecycleState::Initialized
                | AsioDriverLifecycleState::Prepared
                | AsioDriverLifecycleState::Running
        ) {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "打开驱动控制面板",
            });
        }
        self.control_panel_open = true;
        Ok(())
    }

    pub fn close_control_panel(
        &mut self,
        timestamp_ms: u64,
        settings_changed: bool,
    ) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOControlPanelClose")?;
        if !self.control_panel_open {
            return Err(AsioResetError::ControlPanelNotOpen);
        }
        self.control_panel_open = false;
        if settings_changed {
            let _ = self.request_reset(AsioResetReason::ControlPanelChange, timestamp_ms)?;
        }
        Ok(())
    }

    pub fn assert_can_dispose_buffers(&self) -> Result<(), AsioResetError> {
        if self.active_callback.is_realtime_audio_thread() {
            return Err(AsioResetError::ReentrantCallBlocked {
                active_callback: self.active_callback,
                attempted_action: "ASIODisposeBuffers",
            });
        }
        if !matches!(
            self.lifecycle,
            AsioDriverLifecycleState::Prepared | AsioDriverLifecycleState::ResetPending
        ) {
            return Err(AsioResetError::InvalidStateTransition {
                from: self.lifecycle,
                action: "释放音频缓冲区",
            });
        }
        Ok(())
    }

    pub fn dispose_buffers(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIODisposeBuffers")?;
        self.assert_can_dispose_buffers()?;
        self.lifecycle = AsioDriverLifecycleState::Disposing;
        self.lifecycle = AsioDriverLifecycleState::Initialized;
        Ok(())
    }

    pub fn shutdown(&mut self) -> Result<(), AsioResetError> {
        self.guard_non_reentrant("ASIOExit")?;
        self.control_panel_open = false;
        self.pending_reasons.clear();
        self.lifecycle = AsioDriverLifecycleState::Idle;
        Ok(())
    }

    pub fn status_snapshot(&self) -> AsioControllerSnapshot {
        AsioControllerSnapshot {
            lifecycle: self.lifecycle,
            active_callback: self.active_callback,
            callback_depth: self.callback_depth,
            double_buffer_index: self.double_buffer_index,
            sample_rate_hz: self.sample_rate_hz,
            buffer_size: self.buffer_config.current_size,
            active_clock_index: self.active_clock_index,
            control_panel_open: self.control_panel_open,
            pending_reasons: self.pending_reasons.clone(),
            reset_epoch: self.reset_epoch,
            latencies: self.latencies,
            telemetry: self.telemetry,
        }
    }

    fn guard_non_reentrant(
        &mut self,
        attempted_action: &'static str,
    ) -> Result<(), AsioResetError> {
        if self.active_callback.is_realtime_audio_thread() {
            self.telemetry.reentrant_calls_blocked += 1;
            return Err(AsioResetError::ReentrantCallBlocked {
                active_callback: self.active_callback,
                attempted_action,
            });
        }
        Ok(())
    }
}

fn is_valid_sample_rate(rate_hz: u32) -> bool {
    (MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&rate_hz)
}

#[cfg(test)]
mod tests;
