use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_SIZE_FRAMES: u32 = 16;
const MAX_BUFFER_SIZE_FRAMES: u32 = 16_384;
const MAX_CHANNELS_PER_DIR: u16 = 512;
const MAX_LATENCY_SAMPLES: u32 = 262_144;
const NS_PER_SECOND: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioEngineState {
    Loaded,
    Initialized,
    Prepared,
    Running,
    Stopped,
}

impl fmt::Display for AsioEngineState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Loaded => "已加载",
            Self::Initialized => "已初始化",
            Self::Prepared => "已准备缓冲",
            Self::Running => "运行中",
            Self::Stopped => "已停止",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioOutputReadySupport {
    Supported,
    Unsupported,
    NotQueried,
    DisabledByPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioOutputReadyResult {
    Ok,
    NotPresent,
    NoHardware,
    InvalidMode,
    HardwareMalfunction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioOutputReadyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_size_frames: u32,
    },
    InvalidChannelCount {
        input_channels: u16,
        output_channels: u16,
    },
    InvalidDriverName,
    InvalidBufferRange {
        min_frames: u32,
        preferred_frames: u32,
        max_frames: u32,
    },
    InvalidLatencySample {
        kind: &'static str,
        value: u32,
        max_allowed: u32,
    },
    InvalidBufferIndex {
        double_buffer_index: u8,
    },
    BufferIndexNotAlternated {
        previous_index: u8,
        current_index: u8,
    },
    UnknownChannelId {
        channel_id: u16,
    },
    InvalidTimingOrder {
        field: &'static str,
        start_ns: u64,
        end_ns: u64,
    },
    CallbackDeadlineExceeded {
        elapsed_ns: u64,
        budget_ns: u64,
    },
    OutputReadyNotSupported,
    OutputReadyNotAllowedInState {
        state: AsioEngineState,
    },
    OutputReadyAfterSwitch {
        cycle_sequence: u64,
    },
    OutputReadyResultMissing {
        cycle_sequence: u64,
    },
    InvalidStateTransition {
        from: AsioEngineState,
        to: AsioEngineState,
    },
    CycleSequenceMismatch {
        expected: u64,
        actual: u64,
    },
    HostCallbackSamplePositionRegression {
        previous_samples: u64,
        current_samples: u64,
    },
    EmptyChannelSet,
    MissingOutputChannelCommit {
        channel_id: u16,
    },
    CommittedFramesMismatch {
        expected_frames: u32,
        actual_frames: u32,
    },
    InvalidPolicyRatio {
        label: &'static str,
    },
    CapacityExceeded {
        kind: &'static str,
        count: usize,
        max_count: usize,
    },
}

impl fmt::Display for AsioOutputReadyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidBufferSize { buffer_size_frames } => {
                write!(
                    f,
                    "缓冲帧数 {buffer_size_frames} 超出有效范围 [{MIN_BUFFER_SIZE_FRAMES}, {MAX_BUFFER_SIZE_FRAMES}]"
                )
            }
            Self::InvalidChannelCount {
                input_channels,
                output_channels,
            } => {
                write!(
                    f,
                    "通道数配置无效：输入 {input_channels}，输出 {output_channels}（上限 {MAX_CHANNELS_PER_DIR}）"
                )
            }
            Self::InvalidDriverName => f.write_str("ASIO 驱动名称不能为空"),
            Self::InvalidBufferRange {
                min_frames,
                preferred_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "缓冲范围无效：最小 {min_frames}、首选 {preferred_frames}、最大 {max_frames}"
                )
            }
            Self::InvalidLatencySample {
                kind,
                value,
                max_allowed,
            } => {
                write!(f, "{kind} 样本延迟 {value} 超出上限 {max_allowed}")
            }
            Self::InvalidBufferIndex {
                double_buffer_index,
            } => {
                write!(f, "双缓冲索引 {double_buffer_index} 无效，仅允许 0 或 1")
            }
            Self::BufferIndexNotAlternated {
                previous_index,
                current_index,
            } => {
                write!(
                    f,
                    "双缓冲索引未交替切换：上一周期 {previous_index}，当前周期 {current_index}"
                )
            }
            Self::UnknownChannelId { channel_id } => {
                write!(f, "未知的输出通道标识 {channel_id}")
            }
            Self::InvalidTimingOrder {
                field,
                start_ns,
                end_ns,
            } => {
                write!(
                    f,
                    "时序字段 {field} 非法：起始 {start_ns} ns 大于结束 {end_ns} ns"
                )
            }
            Self::CallbackDeadlineExceeded {
                elapsed_ns,
                budget_ns,
            } => {
                write!(f, "回调耗时 {elapsed_ns} ns 超过周期预算 {budget_ns} ns")
            }
            Self::OutputReadyNotSupported => {
                f.write_str("当前 ASIO 驱动不支持提前提交优化（OutputReady）")
            }
            Self::OutputReadyNotAllowedInState { state } => {
                write!(f, "当前状态 {state} 不允许执行提前提交（OutputReady）")
            }
            Self::OutputReadyAfterSwitch { cycle_sequence } => {
                write!(
                    f,
                    "周期 {cycle_sequence} 的 OutputReady 调用晚于切换退出时刻"
                )
            }
            Self::OutputReadyResultMissing { cycle_sequence } => {
                write!(
                    f,
                    "周期 {cycle_sequence} 提供了 OutputReady 时间戳但缺少返回码"
                )
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法状态迁移：不能从 {from} 切换到 {to}")
            }
            Self::CycleSequenceMismatch { expected, actual } => {
                write!(f, "回调周期序号不连续：预期 {expected}，实际 {actual}")
            }
            Self::HostCallbackSamplePositionRegression {
                previous_samples,
                current_samples,
            } => {
                write!(
                    f,
                    "宿主回调样本位置发生回退：上次 {previous_samples}，本次 {current_samples}"
                )
            }
            Self::EmptyChannelSet => f.write_str("输出通道集合不能为空"),
            Self::MissingOutputChannelCommit { channel_id } => {
                write!(f, "缺少活动输出通道 {channel_id} 的缓冲提交")
            }
            Self::CommittedFramesMismatch {
                expected_frames,
                actual_frames,
            } => {
                write!(
                    f,
                    "提交帧数不匹配：预期 {expected_frames}，实际 {actual_frames}"
                )
            }
            Self::InvalidPolicyRatio { label } => {
                write!(f, "策略比例参数 {label} 必须位于区间 (0.0, 1.0]")
            }
            Self::CapacityExceeded {
                kind,
                count,
                max_count,
            } => {
                write!(f, "{kind} 数量 {count} 超过容量上限 {max_count}")
            }
        }
    }
}

impl Error for AsioOutputReadyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioDriverCapabilities {
    pub driver_name: String,
    pub sample_rate_hz: u32,
    pub min_buffer_size_frames: u32,
    pub max_buffer_size_frames: u32,
    pub preferred_buffer_size_frames: u32,
    pub buffer_granularity: i32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub output_ready_support: AsioOutputReadySupport,
    pub supports_time_info: bool,
    pub supports_sample_rate_change: bool,
}

impl AsioDriverCapabilities {
    pub fn validate(&self) -> Result<(), AsioOutputReadyError> {
        if self.driver_name.trim().is_empty() {
            return Err(AsioOutputReadyError::InvalidDriverName);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AsioOutputReadyError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(MIN_BUFFER_SIZE_FRAMES..=MAX_BUFFER_SIZE_FRAMES).contains(&self.min_buffer_size_frames)
        {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                buffer_size_frames: self.min_buffer_size_frames,
            });
        }
        if !(MIN_BUFFER_SIZE_FRAMES..=MAX_BUFFER_SIZE_FRAMES).contains(&self.max_buffer_size_frames)
        {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                buffer_size_frames: self.max_buffer_size_frames,
            });
        }
        if self.min_buffer_size_frames > self.preferred_buffer_size_frames
            || self.preferred_buffer_size_frames > self.max_buffer_size_frames
        {
            return Err(AsioOutputReadyError::InvalidBufferRange {
                min_frames: self.min_buffer_size_frames,
                preferred_frames: self.preferred_buffer_size_frames,
                max_frames: self.max_buffer_size_frames,
            });
        }
        if self.output_channels == 0
            || self.input_channels > MAX_CHANNELS_PER_DIR
            || self.output_channels > MAX_CHANNELS_PER_DIR
        {
            return Err(AsioOutputReadyError::InvalidChannelCount {
                input_channels: self.input_channels,
                output_channels: self.output_channels,
            });
        }
        Ok(())
    }

    pub fn validate_buffer_size(
        &self,
        buffer_size_frames: u32,
    ) -> Result<(), AsioOutputReadyError> {
        if buffer_size_frames < self.min_buffer_size_frames
            || buffer_size_frames > self.max_buffer_size_frames
        {
            return Err(AsioOutputReadyError::InvalidBufferSize { buffer_size_frames });
        }
        if self.buffer_granularity > 0 {
            let step = self.buffer_granularity as u32;
            if (buffer_size_frames - self.min_buffer_size_frames) % step != 0 {
                return Err(AsioOutputReadyError::InvalidBufferSize { buffer_size_frames });
            }
        } else if self.buffer_granularity == -1 && !buffer_size_frames.is_power_of_two() {
            return Err(AsioOutputReadyError::InvalidBufferSize { buffer_size_frames });
        }
        Ok(())
    }

    pub fn buffer_period_ns(&self, buffer_size_frames: u32) -> Result<u64, AsioOutputReadyError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AsioOutputReadyError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.validate_buffer_size(buffer_size_frames)?;
        let numerator = u128::from(buffer_size_frames) * u128::from(NS_PER_SECOND);
        let period = numerator / u128::from(self.sample_rate_hz);
        Ok(period as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioLatencyQuery {
    pub input_latency_samples: u32,
    pub output_latency_samples: u32,
    pub buffer_size_frames: u32,
    pub sample_rate_hz: u32,
    pub extra_safety_input_samples: u32,
    pub extra_safety_output_samples: u32,
    pub output_ready_enabled: bool,
}

impl AsioLatencyQuery {
    pub fn validate(&self) -> Result<(), AsioOutputReadyError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AsioOutputReadyError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(MIN_BUFFER_SIZE_FRAMES..=MAX_BUFFER_SIZE_FRAMES).contains(&self.buffer_size_frames) {
            return Err(AsioOutputReadyError::InvalidBufferSize {
                buffer_size_frames: self.buffer_size_frames,
            });
        }
        if self.input_latency_samples > MAX_LATENCY_SAMPLES {
            return Err(AsioOutputReadyError::InvalidLatencySample {
                kind: "输入",
                value: self.input_latency_samples,
                max_allowed: MAX_LATENCY_SAMPLES,
            });
        }
        if self.output_latency_samples > MAX_LATENCY_SAMPLES {
            return Err(AsioOutputReadyError::InvalidLatencySample {
                kind: "输出",
                value: self.output_latency_samples,
                max_allowed: MAX_LATENCY_SAMPLES,
            });
        }
        if self.extra_safety_input_samples > MAX_LATENCY_SAMPLES {
            return Err(AsioOutputReadyError::InvalidLatencySample {
                kind: "输入安全余量",
                value: self.extra_safety_input_samples,
                max_allowed: MAX_LATENCY_SAMPLES,
            });
        }
        if self.extra_safety_output_samples > MAX_LATENCY_SAMPLES {
            return Err(AsioOutputReadyError::InvalidLatencySample {
                kind: "输出安全余量",
                value: self.extra_safety_output_samples,
                max_allowed: MAX_LATENCY_SAMPLES,
            });
        }
        Ok(())
    }

    pub fn saved_samples_by_output_ready(&self) -> u32 {
        if self.output_ready_enabled && self.output_latency_samples >= self.buffer_size_frames {
            self.buffer_size_frames
        } else {
            0
        }
    }

    pub fn total_input_latency_samples(&self) -> u64 {
        u64::from(self.input_latency_samples) + u64::from(self.extra_safety_input_samples)
    }

    pub fn raw_output_latency_samples(&self) -> u64 {
        u64::from(self.output_latency_samples) + u64::from(self.extra_safety_output_samples)
    }

    pub fn effective_output_latency_samples(&self) -> u64 {
        let saved = u64::from(self.saved_samples_by_output_ready());
        self.raw_output_latency_samples().saturating_sub(saved)
    }

    pub fn round_trip_samples(&self) -> u64 {
        self.total_input_latency_samples() + self.raw_output_latency_samples()
    }

    pub fn effective_round_trip_samples(&self) -> u64 {
        self.total_input_latency_samples() + self.effective_output_latency_samples()
    }

    pub fn round_trip_ms(&self) -> Result<f64, AsioOutputReadyError> {
        self.validate()?;
        Ok((self.round_trip_samples() as f64) * 1_000.0 / f64::from(self.sample_rate_hz))
    }

    pub fn effective_round_trip_ms(&self) -> Result<f64, AsioOutputReadyError> {
        self.validate()?;
        Ok((self.effective_round_trip_samples() as f64) * 1_000.0 / f64::from(self.sample_rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioBufferChannelSlot {
    pub channel_id: u16,
    pub is_input: bool,
    pub buffer_index_0_ready: bool,
    pub buffer_index_1_ready: bool,
    pub last_committed_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioDoubleBufferState {
    pub active_buffer_index: u8,
    pub cycle_sequence: u64,
    pub has_previous_cycle: bool,
    pub last_sample_position: u64,
    pub output_ready_issued_in_cycle: bool,
    pub output_ready_call_ns: Option<u64>,
    pub switch_entry_ns: u64,
    pub switch_exit_ns: Option<u64>,
    pub direct_process: bool,
    pub slots: BTreeMap<u16, AsioBufferChannelSlot>,
}

impl Default for AsioDoubleBufferState {
    fn default() -> Self {
        Self {
            active_buffer_index: 0,
            cycle_sequence: 0,
            has_previous_cycle: false,
            last_sample_position: 0,
            output_ready_issued_in_cycle: false,
            output_ready_call_ns: None,
            switch_entry_ns: 0,
            switch_exit_ns: None,
            direct_process: false,
            slots: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioBufferSwitchCheckInput {
    pub cycle_sequence: u64,
    pub double_buffer_index: u8,
    pub direct_process: bool,
    pub sample_position: u64,
    pub switch_entry_ns: u64,
    pub render_complete_ns: u64,
    pub output_ready_call_ns: Option<u64>,
    pub output_ready_result: Option<AsioOutputReadyResult>,
    pub switch_exit_ns: u64,
    pub committed_output_channels: BTreeSet<u16>,
    pub committed_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioBufferSwitchVerdict {
    pub cycle_sequence: u64,
    pub double_buffer_index: u8,
    pub callback_elapsed_ns: u64,
    pub budget_ns: u64,
    pub headroom_ns: i64,
    pub output_ready_effective: bool,
    pub output_ready_lead_ns: Option<u64>,
    pub latency_saved_samples: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioOptimizationPolicy {
    pub prefer_output_ready: bool,
    pub require_direct_process: bool,
    pub max_callback_utilization_ratio: f64,
    pub min_output_ready_lead_ns: u64,
    pub allow_fallback_when_not_present: bool,
    pub max_consecutive_fallback_cycles: u32,
}

impl Default for AsioOptimizationPolicy {
    fn default() -> Self {
        Self {
            prefer_output_ready: true,
            require_direct_process: true,
            max_callback_utilization_ratio: 0.85,
            min_output_ready_lead_ns: 25_000,
            allow_fallback_when_not_present: true,
            max_consecutive_fallback_cycles: 4,
        }
    }
}

impl AsioOptimizationPolicy {
    pub fn validate(&self) -> Result<(), AsioOutputReadyError> {
        if !self.max_callback_utilization_ratio.is_finite()
            || self.max_callback_utilization_ratio <= 0.0
            || self.max_callback_utilization_ratio > 1.0
        {
            return Err(AsioOutputReadyError::InvalidPolicyRatio {
                label: "max_callback_utilization_ratio",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsioSessionMetrics {
    pub total_cycles: u64,
    pub output_ready_issued_cycles: u64,
    pub output_ready_ok_cycles: u64,
    pub output_ready_fallback_cycles: u64,
    pub consecutive_fallback_cycles: u32,
    pub buffer_switch_violations: u64,
    pub deadline_overruns: u64,
    pub max_callback_elapsed_ns: u64,
    pub min_output_ready_lead_ns: Option<u64>,
    pub max_output_ready_lead_ns: Option<u64>,
    pub total_saved_samples_estimate: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioLatencyAuditReport {
    pub driver_name: String,
    pub state: AsioEngineState,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub buffer_period_us: f64,
    pub raw_round_trip_samples: u64,
    pub effective_round_trip_samples: u64,
    pub raw_round_trip_ms: f64,
    pub effective_round_trip_ms: f64,
    pub saved_samples_by_output_ready: u32,
    pub output_ready_support: AsioOutputReadySupport,
    pub output_ready_effective_rate: f64,
    pub total_cycles: u64,
    pub max_callback_utilization_ratio: f64,
    pub healthy: bool,
}

pub struct AsioOutputReadySpecEngine {
    capabilities: AsioDriverCapabilities,
    policy: AsioOptimizationPolicy,
    state: AsioEngineState,
    configured_buffer_size_frames: Option<u32>,
    active_input_channels: BTreeSet<u16>,
    active_output_channels: BTreeSet<u16>,
    latency_query: Option<AsioLatencyQuery>,
    double_buffer_state: AsioDoubleBufferState,
    metrics: AsioSessionMetrics,
}

impl AsioOutputReadySpecEngine {
    pub fn new(
        capabilities: AsioDriverCapabilities,
        policy: AsioOptimizationPolicy,
    ) -> Result<Self, AsioOutputReadyError> {
        capabilities.validate()?;
        policy.validate()?;
        Ok(Self {
            capabilities,
            policy,
            state: AsioEngineState::Loaded,
            configured_buffer_size_frames: None,
            active_input_channels: BTreeSet::new(),
            active_output_channels: BTreeSet::new(),
            latency_query: None,
            double_buffer_state: AsioDoubleBufferState::default(),
            metrics: AsioSessionMetrics::default(),
        })
    }

    pub fn state(&self) -> AsioEngineState {
        self.state
    }

    pub fn capabilities(&self) -> &AsioDriverCapabilities {
        &self.capabilities
    }

    pub fn metrics(&self) -> &AsioSessionMetrics {
        &self.metrics
    }

    pub fn latency_query(&self) -> Option<&AsioLatencyQuery> {
        self.latency_query.as_ref()
    }

    pub fn double_buffer_state(&self) -> &AsioDoubleBufferState {
        &self.double_buffer_state
    }

    pub fn active_output_channels(&self) -> &BTreeSet<u16> {
        &self.active_output_channels
    }

    pub fn should_issue_output_ready(&self) -> bool {
        self.state == AsioEngineState::Running
            && self.policy.prefer_output_ready
            && self.capabilities.output_ready_support == AsioOutputReadySupport::Supported
    }

    pub fn disable_output_ready_by_policy(&mut self) {
        self.capabilities.output_ready_support = AsioOutputReadySupport::DisabledByPolicy;
        if let Some(latency) = self.latency_query.as_mut() {
            latency.output_ready_enabled = false;
        }
    }

    pub fn initialize(&mut self) -> Result<(), AsioOutputReadyError> {
        if self.state != AsioEngineState::Loaded {
            return Err(AsioOutputReadyError::InvalidStateTransition {
                from: self.state,
                to: AsioEngineState::Initialized,
            });
        }
        self.state = AsioEngineState::Initialized;
        Ok(())
    }

    pub fn prepare_buffers(
        &mut self,
        buffer_size_frames: u32,
        input_channels: BTreeSet<u16>,
        output_channels: BTreeSet<u16>,
    ) -> Result<(), AsioOutputReadyError> {
        if self.state != AsioEngineState::Initialized && self.state != AsioEngineState::Stopped {
            return Err(AsioOutputReadyError::InvalidStateTransition {
                from: self.state,
                to: AsioEngineState::Prepared,
            });
        }
        self.capabilities.validate_buffer_size(buffer_size_frames)?;
        if output_channels.is_empty() {
            return Err(AsioOutputReadyError::EmptyChannelSet);
        }
        if input_channels.len() > usize::from(self.capabilities.input_channels) {
            return Err(AsioOutputReadyError::CapacityExceeded {
                kind: "输入通道",
                count: input_channels.len(),
                max_count: usize::from(self.capabilities.input_channels),
            });
        }
        if output_channels.len() > usize::from(self.capabilities.output_channels) {
            return Err(AsioOutputReadyError::CapacityExceeded {
                kind: "输出通道",
                count: output_channels.len(),
                max_count: usize::from(self.capabilities.output_channels),
            });
        }
        let mut slots = BTreeMap::new();
        for &channel_id in &input_channels {
            slots.insert(
                channel_id,
                AsioBufferChannelSlot {
                    channel_id,
                    is_input: true,
                    buffer_index_0_ready: true,
                    buffer_index_1_ready: true,
                    last_committed_frames: 0,
                },
            );
        }
        for &channel_id in &output_channels {
            let slot_key = if slots.contains_key(&channel_id) {
                channel_id.saturating_add(MAX_CHANNELS_PER_DIR)
            } else {
                channel_id
            };
            slots.insert(
                slot_key,
                AsioBufferChannelSlot {
                    channel_id,
                    is_input: false,
                    buffer_index_0_ready: true,
                    buffer_index_1_ready: true,
                    last_committed_frames: 0,
                },
            );
        }
        self.configured_buffer_size_frames = Some(buffer_size_frames);
        self.active_input_channels = input_channels;
        self.active_output_channels = output_channels;
        self.double_buffer_state = AsioDoubleBufferState {
            slots,
            ..AsioDoubleBufferState::default()
        };
        self.state = AsioEngineState::Prepared;
        Ok(())
    }

    pub fn update_latencies(
        &mut self,
        input_latency_samples: u32,
        output_latency_samples: u32,
        extra_safety_input_samples: u32,
        extra_safety_output_samples: u32,
    ) -> Result<AsioLatencyQuery, AsioOutputReadyError> {
        let buffer_size_frames = self
            .configured_buffer_size_frames
            .unwrap_or(self.capabilities.preferred_buffer_size_frames);
        let output_ready_enabled = self.policy.prefer_output_ready
            && self.capabilities.output_ready_support == AsioOutputReadySupport::Supported;
        let query = AsioLatencyQuery {
            input_latency_samples,
            output_latency_samples,
            buffer_size_frames,
            sample_rate_hz: self.capabilities.sample_rate_hz,
            extra_safety_input_samples,
            extra_safety_output_samples,
            output_ready_enabled,
        };
        query.validate()?;
        self.latency_query = Some(query.clone());
        Ok(query)
    }

    pub fn start(&mut self) -> Result<(), AsioOutputReadyError> {
        if self.state != AsioEngineState::Prepared && self.state != AsioEngineState::Stopped {
            return Err(AsioOutputReadyError::InvalidStateTransition {
                from: self.state,
                to: AsioEngineState::Running,
            });
        }
        if self.active_output_channels.is_empty() {
            return Err(AsioOutputReadyError::EmptyChannelSet);
        }
        self.state = AsioEngineState::Running;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), AsioOutputReadyError> {
        if self.state != AsioEngineState::Running {
            return Err(AsioOutputReadyError::InvalidStateTransition {
                from: self.state,
                to: AsioEngineState::Stopped,
            });
        }
        self.state = AsioEngineState::Stopped;
        Ok(())
    }

    pub fn verify_and_commit_buffer_switch(
        &mut self,
        input: AsioBufferSwitchCheckInput,
    ) -> Result<AsioBufferSwitchVerdict, AsioOutputReadyError> {
        if self.state != AsioEngineState::Running {
            return Err(AsioOutputReadyError::OutputReadyNotAllowedInState { state: self.state });
        }
        if input.double_buffer_index > 1 {
            self.metrics.buffer_switch_violations += 1;
            return Err(AsioOutputReadyError::InvalidBufferIndex {
                double_buffer_index: input.double_buffer_index,
            });
        }
        if self.double_buffer_state.has_previous_cycle {
            let expected_seq = self.double_buffer_state.cycle_sequence + 1;
            if input.cycle_sequence != expected_seq {
                self.metrics.buffer_switch_violations += 1;
                return Err(AsioOutputReadyError::CycleSequenceMismatch {
                    expected: expected_seq,
                    actual: input.cycle_sequence,
                });
            }
            if input.double_buffer_index == self.double_buffer_state.active_buffer_index {
                self.metrics.buffer_switch_violations += 1;
                return Err(AsioOutputReadyError::BufferIndexNotAlternated {
                    previous_index: self.double_buffer_state.active_buffer_index,
                    current_index: input.double_buffer_index,
                });
            }
            if input.sample_position < self.double_buffer_state.last_sample_position {
                self.metrics.buffer_switch_violations += 1;
                return Err(AsioOutputReadyError::HostCallbackSamplePositionRegression {
                    previous_samples: self.double_buffer_state.last_sample_position,
                    current_samples: input.sample_position,
                });
            }
        }
        if input.render_complete_ns < input.switch_entry_ns {
            return Err(AsioOutputReadyError::InvalidTimingOrder {
                field: "render_complete_ns",
                start_ns: input.switch_entry_ns,
                end_ns: input.render_complete_ns,
            });
        }
        if input.switch_exit_ns < input.render_complete_ns {
            return Err(AsioOutputReadyError::InvalidTimingOrder {
                field: "switch_exit_ns",
                start_ns: input.render_complete_ns,
                end_ns: input.switch_exit_ns,
            });
        }
        let expected_frames = self
            .configured_buffer_size_frames
            .unwrap_or(self.capabilities.preferred_buffer_size_frames);
        if input.committed_frames != expected_frames {
            self.metrics.buffer_switch_violations += 1;
            return Err(AsioOutputReadyError::CommittedFramesMismatch {
                expected_frames,
                actual_frames: input.committed_frames,
            });
        }
        for &channel_id in &input.committed_output_channels {
            if !self.active_output_channels.contains(&channel_id) {
                return Err(AsioOutputReadyError::UnknownChannelId { channel_id });
            }
        }
        for &channel_id in &self.active_output_channels {
            if !input.committed_output_channels.contains(&channel_id) {
                self.metrics.buffer_switch_violations += 1;
                return Err(AsioOutputReadyError::MissingOutputChannelCommit { channel_id });
            }
        }

        let budget_ns = self.capabilities.buffer_period_ns(expected_frames)?;
        let elapsed_ns = input.switch_exit_ns - input.switch_entry_ns;
        if elapsed_ns > budget_ns {
            self.metrics.deadline_overruns += 1;
            return Err(AsioOutputReadyError::CallbackDeadlineExceeded {
                elapsed_ns,
                budget_ns,
            });
        }

        let mut warnings = Vec::new();
        if self.policy.require_direct_process && !input.direct_process {
            warnings.push("当前回调未启用直接处理标志（directProcess=false）".to_string());
        }

        let mut output_ready_effective = false;
        let mut output_ready_lead_ns = None;
        let mut latency_saved_samples = 0;

        if let Some(call_ns) = input.output_ready_call_ns {
            if self.capabilities.output_ready_support != AsioOutputReadySupport::Supported {
                return Err(AsioOutputReadyError::OutputReadyNotSupported);
            }
            if call_ns < input.render_complete_ns {
                return Err(AsioOutputReadyError::InvalidTimingOrder {
                    field: "output_ready_call_ns",
                    start_ns: input.render_complete_ns,
                    end_ns: call_ns,
                });
            }
            if call_ns > input.switch_exit_ns {
                return Err(AsioOutputReadyError::OutputReadyAfterSwitch {
                    cycle_sequence: input.cycle_sequence,
                });
            }
            let result = input.output_ready_result.ok_or(
                AsioOutputReadyError::OutputReadyResultMissing {
                    cycle_sequence: input.cycle_sequence,
                },
            )?;
            let lead_ns = input.switch_exit_ns - call_ns;
            output_ready_lead_ns = Some(lead_ns);
            self.metrics.output_ready_issued_cycles += 1;

            match result {
                AsioOutputReadyResult::Ok => {
                    output_ready_effective = true;
                    self.metrics.output_ready_ok_cycles += 1;
                    self.metrics.consecutive_fallback_cycles = 0;
                    latency_saved_samples = self.latency_query.as_ref().map_or(
                        expected_frames,
                        AsioLatencyQuery::saved_samples_by_output_ready,
                    );
                    if lead_ns < self.policy.min_output_ready_lead_ns {
                        warnings.push("提前提交剩余时间低于策略最小余量阈值".to_string());
                    }
                    self.metrics.min_output_ready_lead_ns = Some(
                        self.metrics
                            .min_output_ready_lead_ns
                            .map_or(lead_ns, |cur| cur.min(lead_ns)),
                    );
                    self.metrics.max_output_ready_lead_ns = Some(
                        self.metrics
                            .max_output_ready_lead_ns
                            .map_or(lead_ns, |cur| cur.max(lead_ns)),
                    );
                }
                AsioOutputReadyResult::NotPresent
                | AsioOutputReadyResult::NoHardware
                | AsioOutputReadyResult::InvalidMode
                | AsioOutputReadyResult::HardwareMalfunction => {
                    self.metrics.output_ready_fallback_cycles += 1;
                    self.metrics.consecutive_fallback_cycles += 1;
                    warnings
                        .push("提前提交返回非成功状态，本周期已回退为常规双缓冲提交".to_string());
                    if self.policy.allow_fallback_when_not_present
                        && self.metrics.consecutive_fallback_cycles
                            >= self.policy.max_consecutive_fallback_cycles
                    {
                        self.disable_output_ready_by_policy();
                        warnings.push("连续回退次数达到上限，已自动禁用提前提交优化".to_string());
                    }
                }
            }
        }

        let utilization = (elapsed_ns as f64) / (budget_ns as f64);
        if utilization > self.policy.max_callback_utilization_ratio {
            warnings.push("回调耗时占比超过策略警戒阈值".to_string());
        }

        for slot in self.double_buffer_state.slots.values_mut() {
            if !slot.is_input {
                slot.last_committed_frames = input.committed_frames;
            }
        }
        self.double_buffer_state.active_buffer_index = input.double_buffer_index;
        self.double_buffer_state.cycle_sequence = input.cycle_sequence;
        self.double_buffer_state.has_previous_cycle = true;
        self.double_buffer_state.last_sample_position = input.sample_position;
        self.double_buffer_state.output_ready_issued_in_cycle =
            input.output_ready_call_ns.is_some();
        self.double_buffer_state.output_ready_call_ns = input.output_ready_call_ns;
        self.double_buffer_state.switch_entry_ns = input.switch_entry_ns;
        self.double_buffer_state.switch_exit_ns = Some(input.switch_exit_ns);
        self.double_buffer_state.direct_process = input.direct_process;

        self.metrics.total_cycles += 1;
        if elapsed_ns > self.metrics.max_callback_elapsed_ns {
            self.metrics.max_callback_elapsed_ns = elapsed_ns;
        }
        self.metrics.total_saved_samples_estimate += u64::from(latency_saved_samples);

        Ok(AsioBufferSwitchVerdict {
            cycle_sequence: input.cycle_sequence,
            double_buffer_index: input.double_buffer_index,
            callback_elapsed_ns: elapsed_ns,
            budget_ns,
            headroom_ns: (budget_ns as i64) - (elapsed_ns as i64),
            output_ready_effective,
            output_ready_lead_ns,
            latency_saved_samples,
            warnings,
        })
    }

    pub fn build_audit_report(&self) -> Result<AsioLatencyAuditReport, AsioOutputReadyError> {
        let buffer_size_frames = self
            .configured_buffer_size_frames
            .unwrap_or(self.capabilities.preferred_buffer_size_frames);
        let period_ns = self.capabilities.buffer_period_ns(buffer_size_frames)?;
        let latency = self.latency_query.clone().unwrap_or(AsioLatencyQuery {
            input_latency_samples: buffer_size_frames,
            output_latency_samples: buffer_size_frames * 2,
            buffer_size_frames,
            sample_rate_hz: self.capabilities.sample_rate_hz,
            extra_safety_input_samples: 0,
            extra_safety_output_samples: 0,
            output_ready_enabled: self.policy.prefer_output_ready
                && self.capabilities.output_ready_support == AsioOutputReadySupport::Supported,
        });
        let raw_round_trip_ms = latency.round_trip_ms()?;
        let effective_round_trip_ms = latency.effective_round_trip_ms()?;
        let output_ready_effective_rate = if self.metrics.output_ready_issued_cycles == 0 {
            0.0
        } else {
            (self.metrics.output_ready_ok_cycles as f64)
                / (self.metrics.output_ready_issued_cycles as f64)
        };
        let max_callback_utilization_ratio = if period_ns == 0 {
            0.0
        } else {
            (self.metrics.max_callback_elapsed_ns as f64) / (period_ns as f64)
        };
        let healthy = self.metrics.buffer_switch_violations == 0
            && self.metrics.deadline_overruns == 0
            && max_callback_utilization_ratio <= self.policy.max_callback_utilization_ratio;

        Ok(AsioLatencyAuditReport {
            driver_name: self.capabilities.driver_name.clone(),
            state: self.state,
            sample_rate_hz: self.capabilities.sample_rate_hz,
            buffer_size_frames,
            buffer_period_us: (period_ns as f64) / 1_000.0,
            raw_round_trip_samples: latency.round_trip_samples(),
            effective_round_trip_samples: latency.effective_round_trip_samples(),
            raw_round_trip_ms,
            effective_round_trip_ms,
            saved_samples_by_output_ready: latency.saved_samples_by_output_ready(),
            output_ready_support: self.capabilities.output_ready_support,
            output_ready_effective_rate,
            total_cycles: self.metrics.total_cycles,
            max_callback_utilization_ratio,
            healthy,
        })
    }
}

#[cfg(test)]
mod tests;
