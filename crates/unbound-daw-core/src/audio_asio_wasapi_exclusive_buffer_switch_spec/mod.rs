use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const HNS_PER_SECOND: u64 = 10_000_000;
const US_PER_SECOND: u64 = 1_000_000;
const MAX_DIAGNOSTIC_LOG_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioDriverBackend {
    Asio,
    WasapiExclusiveEventDriven,
    WasapiSharedFallback,
}

impl AudioDriverBackend {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Asio => "ASIO 独占驱动",
            Self::WasapiExclusiveEventDriven => "WASAPI 事件驱动独占模式",
            Self::WasapiSharedFallback => "WASAPI 共享混音模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExclusiveSessionMode {
    Exclusive,
    SharedFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DoubleBufferSlot {
    Front,
    Back,
}

impl DoubleBufferSlot {
    pub fn toggle(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Front => 0,
            Self::Back => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    Int24Packed,
    Int24InInt32Lsb,
    Int32Pcm,
    Float32Ieee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleFormatSpec {
    pub format: SampleFormat,
    pub valid_bits: u16,
    pub container_bytes: u16,
    pub preference_rank: u8,
}

impl SampleFormat {
    pub fn spec(self) -> SampleFormatSpec {
        match self {
            Self::Float32Ieee => SampleFormatSpec {
                format: self,
                valid_bits: 32,
                container_bytes: 4,
                preference_rank: 4,
            },
            Self::Int32Pcm => SampleFormatSpec {
                format: self,
                valid_bits: 32,
                container_bytes: 4,
                preference_rank: 3,
            },
            Self::Int24InInt32Lsb => SampleFormatSpec {
                format: self,
                valid_bits: 24,
                container_bytes: 4,
                preference_rank: 2,
            },
            Self::Int24Packed => SampleFormatSpec {
                format: self,
                valid_bits: 24,
                container_bytes: 3,
                preference_rank: 1,
            },
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Int24Packed => "24位紧缩整型",
            Self::Int24InInt32Lsb => "24位对齐32位容器整型",
            Self::Int32Pcm => "32位整型PCM",
            Self::Float32Ieee => "32位IEEE浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSource {
    Internal,
    ExternalWordClock,
    ExternalSpdif,
    ExternalAdat,
    ExternalPtpV2,
}

impl ClockSource {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Internal => "内部主时钟",
            Self::ExternalWordClock => "外部字时钟",
            Self::ExternalSpdif => "外部S/PDIF时钟",
            Self::ExternalAdat => "外部ADAT光学时钟",
            Self::ExternalPtpV2 => "外部PTP精确网络时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferGranularity {
    FixedSingle,
    PowerOfTwo,
    FixedStep(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceHardwareCapabilities {
    pub device_id: String,
    pub backend: AudioDriverBackend,
    pub supported_sample_rates: BTreeSet<u32>,
    pub supported_formats: BTreeSet<SampleFormat>,
    pub supported_clocks: BTreeSet<ClockSource>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub preferred_buffer_frames: u32,
    pub granularity: BufferGranularity,
    pub dma_alignment_bytes: u32,
    pub min_period_hns: u64,
    pub default_period_hns: u64,
    pub max_input_channels: u16,
    pub max_output_channels: u16,
    pub base_input_latency_frames: u32,
    pub base_output_latency_frames: u32,
    pub supports_output_ready_hint: bool,
}

impl DeviceHardwareCapabilities {
    pub fn validate(&self) -> Result<(), ExclusiveIoError> {
        if self.device_id.trim().is_empty() {
            return Err(ExclusiveIoError::InvalidCapability(
                "设备标识不能为空".to_string(),
            ));
        }
        if self.supported_sample_rates.is_empty() {
            return Err(ExclusiveIoError::InvalidCapability(
                "设备支持的采样率集合不能为空".to_string(),
            ));
        }
        if self.supported_sample_rates.contains(&0) {
            return Err(ExclusiveIoError::InvalidCapability(
                "采样率不能为零".to_string(),
            ));
        }
        if self.supported_formats.is_empty() {
            return Err(ExclusiveIoError::InvalidCapability(
                "设备支持的采样位深格式集合不能为空".to_string(),
            ));
        }
        if self.min_buffer_frames == 0 || self.min_buffer_frames > self.max_buffer_frames {
            return Err(ExclusiveIoError::InvalidCapability(
                "缓冲区最小帧数必须大于零且不超过最大帧数".to_string(),
            ));
        }
        if self.preferred_buffer_frames < self.min_buffer_frames
            || self.preferred_buffer_frames > self.max_buffer_frames
        {
            return Err(ExclusiveIoError::InvalidCapability(
                "首选缓冲帧数超出硬件允许范围".to_string(),
            ));
        }
        if let BufferGranularity::FixedStep(step) = self.granularity
            && step == 0
        {
            return Err(ExclusiveIoError::InvalidCapability(
                "固定步长缓冲区粒度不能为零".to_string(),
            ));
        }
        if self.dma_alignment_bytes == 0 {
            return Err(ExclusiveIoError::InvalidCapability(
                "DMA对齐字节数必须大于零".to_string(),
            ));
        }
        if self.max_output_channels == 0 {
            return Err(ExclusiveIoError::InvalidCapability(
                "设备至少需要一个输出声道".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamNegotiationRequest {
    pub desired_sample_rate: u32,
    pub desired_buffer_frames: u32,
    pub preferred_format: Option<SampleFormat>,
    pub allow_format_fallback: bool,
    pub input_channels: u16,
    pub output_channels: u16,
    pub clock_source: ClockSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodAlignmentPlan {
    pub requested_frames: u32,
    pub aligned_frames: u32,
    pub period_hns: u64,
    pub double_buffer_total_frames: u32,
    pub frame_bytes: u32,
    pub single_buffer_bytes: u64,
    pub dma_alignment_bytes: u32,
    pub period_duration_us: u64,
    pub round_trip_latency_frames: u32,
    pub round_trip_latency_us: u64,
    pub was_adjusted_for_alignment: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedStreamConfig {
    pub backend: AudioDriverBackend,
    pub session_mode: ExclusiveSessionMode,
    pub sample_rate: u32,
    pub format: SampleFormat,
    pub input_channels: u16,
    pub output_channels: u16,
    pub clock_source: ClockSource,
    pub alignment: PeriodAlignmentPlan,
    pub output_ready_hint_enabled: bool,
    pub resampler_ratio_ppm: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferSwitchState {
    Idle,
    Negotiating,
    Prepared,
    StreamingExclusive,
    HotRenegotiating,
    DrainingForFallback,
    StreamingSharedFallback,
    ReconnectingExclusive,
    Faulted,
}

impl BufferSwitchState {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Idle => "空闲未启动",
            Self::Negotiating => "参数协商中",
            Self::Prepared => "双缓冲已就绪",
            Self::StreamingExclusive => "独占模式运行中",
            Self::HotRenegotiating => "热重协商切换中",
            Self::DrainingForFallback => "排空降级准备中",
            Self::StreamingSharedFallback => "共享模式降级运行中",
            Self::ReconnectingExclusive => "独占模式重连探测中",
            Self::Faulted => "严重故障停机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotRenegotiationTrigger {
    AsioResetRequest,
    AsioBufferSizeChange,
    AsioSampleRateDidChange,
    AsioResyncRequest,
    WasapiEndpointFormatChanged,
    ExternalClockRateChanged,
}

impl HotRenegotiationTrigger {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::AsioResetRequest => "ASIO控制面板重置请求",
            Self::AsioBufferSizeChange => "ASIO缓冲块长变更通知",
            Self::AsioSampleRateDidChange => "ASIO采样率变更回调",
            Self::AsioResyncRequest => "ASIO时钟重同步请求",
            Self::WasapiEndpointFormatChanged => "WASAPI端点格式变更通知",
            Self::ExternalClockRateChanged => "外部时钟源采样率跳变",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotRenegotiationPolicy {
    pub allow_format_downgrade: bool,
    pub min_debounce_ms: u64,
    pub max_consecutive_renegotiations: u32,
    pub preserve_transport_position: bool,
    pub crossfade_mute_frames: u32,
}

impl Default for HotRenegotiationPolicy {
    fn default() -> Self {
        Self {
            allow_format_downgrade: true,
            min_debounce_ms: 50,
            max_consecutive_renegotiations: 8,
            preserve_transport_position: true,
            crossfade_mute_frames: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotRenegotiationRequest {
    pub trigger: HotRenegotiationTrigger,
    pub target_sample_rate: u32,
    pub target_buffer_frames: u32,
    pub target_clock_source: Option<ClockSource>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotRenegotiationRecord {
    pub epoch: u64,
    pub trigger: HotRenegotiationTrigger,
    pub previous_sample_rate: u32,
    pub new_sample_rate: u32,
    pub previous_buffer_frames: u32,
    pub new_buffer_frames: u32,
    pub started_at_ms: u64,
    pub completed_at_ms: Option<u64>,
    pub committed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreemptionReason {
    WasapiDeviceInUse,
    WasapiExclusiveModeNotAllowed,
    AsioDriverBusy,
    WasapiDeviceInvalidated,
    EndpointDisconnected,
}

impl PreemptionReason {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::WasapiDeviceInUse => "WASAPI独占设备已被其他进程占用",
            Self::WasapiExclusiveModeNotAllowed => "系统策略禁止WASAPI独占模式",
            Self::AsioDriverBusy => "ASIO硬件驱动正被其他宿主占用",
            Self::WasapiDeviceInvalidated => "WASAPI音频会话端点已失效",
            Self::EndpointDisconnected => "音频硬件端点已物理断开",
        }
    }

    pub fn is_recoverable_via_shared_fallback(self) -> bool {
        match self {
            Self::WasapiDeviceInUse
            | Self::WasapiExclusiveModeNotAllowed
            | Self::AsioDriverBusy
            | Self::WasapiDeviceInvalidated => true,
            Self::EndpointDisconnected => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFallbackPolicy {
    pub enable_shared_fallback: bool,
    pub shared_mix_sample_rate: u32,
    pub shared_mix_period_frames: u32,
    pub drain_fadeout_frames: u32,
    pub auto_reclaim_exclusive: bool,
    pub initial_reconnect_backoff_ms: u64,
    pub max_reconnect_backoff_ms: u64,
    pub backoff_multiplier: u32,
    pub max_reconnect_attempts: u32,
    pub exhaustion_cooldown_ms: u64,
}

impl Default for SharedFallbackPolicy {
    fn default() -> Self {
        Self {
            enable_shared_fallback: true,
            shared_mix_sample_rate: 48_000,
            shared_mix_period_frames: 480,
            drain_fadeout_frames: 128,
            auto_reclaim_exclusive: true,
            initial_reconnect_backoff_ms: 500,
            max_reconnect_backoff_ms: 16_000,
            backoff_multiplier: 2,
            max_reconnect_attempts: 6,
            exhaustion_cooldown_ms: 60_000,
        }
    }
}

impl SharedFallbackPolicy {
    pub fn validate(&self) -> Result<(), ExclusiveIoError> {
        if self.shared_mix_sample_rate == 0 || self.shared_mix_period_frames == 0 {
            return Err(ExclusiveIoError::InvalidPolicy(
                "共享降级模式的混音采样率与周期帧数必须大于零".to_string(),
            ));
        }
        if self.initial_reconnect_backoff_ms == 0
            || self.max_reconnect_backoff_ms < self.initial_reconnect_backoff_ms
        {
            return Err(ExclusiveIoError::InvalidPolicy(
                "重连初始退避时间必须大于零且不大于最大退避时间".to_string(),
            ));
        }
        if self.backoff_multiplier == 0 {
            return Err(ExclusiveIoError::InvalidPolicy(
                "重连退避倍率必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn compute_backoff_ms(&self, attempt_number: u32) -> u64 {
        if attempt_number == 0 {
            return self.initial_reconnect_backoff_ms;
        }
        let mut delay = self.initial_reconnect_backoff_ms;
        let mult = u64::from(self.backoff_multiplier);
        let mut step = 1_u32;
        while step < attempt_number {
            delay = delay.saturating_mul(mult);
            if delay >= self.max_reconnect_backoff_ms {
                return self.max_reconnect_backoff_ms;
            }
            step += 1;
        }
        delay.min(self.max_reconnect_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectSchedule {
    pub attempts_made: u32,
    pub next_probe_at_ms: u64,
    pub last_backoff_ms: u64,
    pub exhausted: bool,
    pub last_reason: PreemptionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectProbeOutcome {
    ExclusiveAcquired,
    StillPreempted(PreemptionReason),
    HardwareLost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSwitchEvent {
    pub slot: DoubleBufferSlot,
    pub sample_position: u64,
    pub system_time_ns: u64,
    pub callback_duration_us: u64,
    pub direct_process: bool,
    pub output_ready_signaled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSwitchStepResult {
    pub sequence_id: u64,
    pub slot: DoubleBufferSlot,
    pub xrun_detected: bool,
    pub utilization_permille: u32,
    pub next_slot: DoubleBufferSlot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSwitchTelemetry {
    pub total_switches: u64,
    pub front_switches: u64,
    pub back_switches: u64,
    pub xrun_count: u64,
    pub max_callback_duration_us: u64,
    pub last_utilization_permille: u32,
    pub output_ready_signals: u64,
    pub renegotiation_success_count: u64,
    pub renegotiation_abort_count: u64,
    pub shared_fallback_count: u64,
    pub exclusive_reclaim_count: u64,
    pub active_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAuditSummary {
    pub device_id: String,
    pub state: BufferSwitchState,
    pub active_config: Option<NegotiatedStreamConfig>,
    pub exclusive_target_config: Option<NegotiatedStreamConfig>,
    pub reconnect_schedule: Option<ReconnectSchedule>,
    pub telemetry: BufferSwitchTelemetry,
    pub summary_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExclusiveIoError {
    InvalidCapability(String),
    InvalidPolicy(String),
    InvalidStateTransition {
        current: BufferSwitchState,
        action: String,
    },
    UnsupportedSampleRate {
        requested: u32,
        supported: Vec<u32>,
    },
    UnsupportedSampleFormat {
        requested: SampleFormat,
    },
    ChannelCountExceeded {
        direction: &'static str,
        requested: u16,
        maximum: u16,
    },
    UnsupportedClockSource(ClockSource),
    BufferAlignmentImpossible {
        requested_frames: u32,
        min_frames: u32,
        max_frames: u32,
        dma_alignment_bytes: u32,
    },
    BufferSwitchSlotMismatch {
        wanted: DoubleBufferSlot,
        actual: DoubleBufferSlot,
    },
    SamplePositionRegression {
        previous: u64,
        actual: u64,
    },
    RenegotiationDebounced {
        min_interval_ms: u64,
        elapsed_ms: u64,
    },
    RenegotiationLimitReached {
        limit: u32,
    },
    FallbackDisabled(PreemptionReason),
    ReconnectNotDue {
        now_ms: u64,
        next_probe_at_ms: u64,
    },
    DeviceUnrecoverable(String),
}

impl fmt::Display for ExclusiveIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapability(msg) => write!(f, "硬件能力描述无效：{}", msg),
            Self::InvalidPolicy(msg) => write!(f, "策略配置无效：{}", msg),
            Self::InvalidStateTransition { current, action } => {
                write!(
                    f,
                    "当前状态“{}”不允许执行操作“{}”",
                    current.display_name(),
                    action
                )
            }
            Self::UnsupportedSampleRate {
                requested,
                supported,
            } => write!(
                f,
                "设备不支持采样率 {} Hz（支持列表：{:?}）",
                requested, supported
            ),
            Self::UnsupportedSampleFormat { requested } => {
                write!(f, "设备不支持请求的位深格式：{}", requested.display_name())
            }
            Self::ChannelCountExceeded {
                direction,
                requested,
                maximum,
            } => write!(
                f,
                "{}声道数 {} 超出硬件上限 {}",
                direction, requested, maximum
            ),
            Self::UnsupportedClockSource(clock) => {
                write!(f, "设备不支持时钟源：{}", clock.display_name())
            }
            Self::BufferAlignmentImpossible {
                requested_frames,
                min_frames,
                max_frames,
                dma_alignment_bytes,
            } => write!(
                f,
                "无法在区间 [{}..={}] 内将请求帧数 {} 对齐至 {} 字节 DMA 边界",
                min_frames, max_frames, requested_frames, dma_alignment_bytes
            ),
            Self::BufferSwitchSlotMismatch { wanted, actual } => write!(
                f,
                "双缓冲切换槽位错序：应为槽位 {}，实际收到槽位 {}",
                wanted.index(),
                actual.index()
            ),
            Self::SamplePositionRegression { previous, actual } => write!(
                f,
                "采样位置出现回退：上一回调为 {}，当前为 {}",
                previous, actual
            ),
            Self::RenegotiationDebounced {
                min_interval_ms,
                elapsed_ms,
            } => write!(
                f,
                "热重协商触发过于频繁：已过 {} 毫秒，小于防抖阈值 {} 毫秒",
                elapsed_ms, min_interval_ms
            ),
            Self::RenegotiationLimitReached { limit } => {
                write!(f, "连续热重协商次数已达到上限 {}", limit)
            }
            Self::FallbackDisabled(reason) => write!(
                f,
                "独占模式被抢占（{}），且已禁用共享模式平滑降级",
                reason.display_name()
            ),
            Self::ReconnectNotDue {
                now_ms,
                next_probe_at_ms,
            } => write!(
                f,
                "独占重连探测尚未到达计划时间：当前 {} 毫秒，计划 {} 毫秒",
                now_ms, next_probe_at_ms
            ),
            Self::DeviceUnrecoverable(reason) => write!(f, "音频设备进入不可恢复故障：{}", reason),
        }
    }
}

impl std::error::Error for ExclusiveIoError {}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn lcm_u64(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 {
        return 0;
    }
    (a / gcd_u64(a, b)).saturating_mul(b)
}

fn frames_to_hns(frames: u32, sample_rate: u32) -> u64 {
    let numerator = u64::from(frames).saturating_mul(HNS_PER_SECOND);
    let denom = u64::from(sample_rate);
    numerator.div_ceil(denom)
}

fn hns_to_min_frames(period_hns: u64, sample_rate: u32) -> u32 {
    if period_hns == 0 {
        return 1;
    }
    let numerator = period_hns.saturating_mul(u64::from(sample_rate));
    let frames = numerator.div_ceil(HNS_PER_SECOND);
    u32::try_from(frames).map_or(u32::MAX, |v| v.max(1))
}

fn frames_to_us(frames: u32, sample_rate: u32) -> u64 {
    let numerator = u64::from(frames).saturating_mul(US_PER_SECOND);
    numerator.div_ceil(u64::from(sample_rate))
}

fn next_power_of_two_u32(val: u32) -> Option<u32> {
    if val == 0 {
        return Some(1);
    }
    val.checked_next_power_of_two()
}

fn align_up_u32(val: u32, step: u32) -> Option<u32> {
    if step <= 1 {
        return Some(val);
    }
    let rem = val % step;
    if rem == 0 {
        Some(val)
    } else {
        val.checked_add(step - rem)
    }
}

pub fn negotiate_sample_format(
    capabilities: &DeviceHardwareCapabilities,
    preferred: Option<SampleFormat>,
    allow_fallback: bool,
) -> Result<SampleFormat, ExclusiveIoError> {
    if let Some(req) = preferred {
        if capabilities.supported_formats.contains(&req) {
            return Ok(req);
        }
        if !allow_fallback {
            return Err(ExclusiveIoError::UnsupportedSampleFormat { requested: req });
        }
    }
    let mut best: Option<SampleFormat> = None;
    let mut best_rank: u8 = 0;
    for &fmt_candidate in &capabilities.supported_formats {
        let rank = fmt_candidate.spec().preference_rank;
        if rank > best_rank {
            best_rank = rank;
            best = Some(fmt_candidate);
        }
    }
    match best {
        Some(fmt) => Ok(fmt),
        None => Err(ExclusiveIoError::InvalidCapability(
            "设备未声明任何可用位深格式".to_string(),
        )),
    }
}

pub fn compute_aligned_period(
    capabilities: &DeviceHardwareCapabilities,
    sample_rate: u32,
    format: SampleFormat,
    output_channels: u16,
    requested_frames: u32,
) -> Result<PeriodAlignmentPlan, ExclusiveIoError> {
    let container_bytes = u32::from(format.spec().container_bytes);
    let frame_bytes = u32::from(output_channels).saturating_mul(container_bytes);
    if frame_bytes == 0 {
        return Err(ExclusiveIoError::InvalidCapability(
            "单帧字节数不能为零".to_string(),
        ));
    }

    let dma_align = u64::from(capabilities.dma_alignment_bytes);
    let dma_lcm_bytes = lcm_u64(u64::from(frame_bytes), dma_align);
    let dma_frame_unit =
        u32::try_from(dma_lcm_bytes / u64::from(frame_bytes)).map_or(1, |v| v.max(1));

    let min_from_hns = if capabilities.backend == AudioDriverBackend::WasapiExclusiveEventDriven {
        hns_to_min_frames(capabilities.min_period_hns, sample_rate)
    } else {
        1
    };
    let effective_min = capabilities.min_buffer_frames.max(min_from_hns);
    let seed = requested_frames.max(effective_min);

    let candidate_opt = match capabilities.granularity {
        BufferGranularity::FixedSingle => {
            let fixed = capabilities.preferred_buffer_frames;
            if fixed >= effective_min
                && fixed <= capabilities.max_buffer_frames
                && (u64::from(fixed) * u64::from(frame_bytes)) % dma_align == 0
            {
                Some(fixed)
            } else {
                None
            }
        }
        BufferGranularity::PowerOfTwo => {
            let mut cur = next_power_of_two_u32(seed);
            let mut found = None;
            while let Some(v) = cur {
                if v > capabilities.max_buffer_frames {
                    break;
                }
                if (u64::from(v) * u64::from(frame_bytes)) % dma_align == 0 {
                    found = Some(v);
                    break;
                }
                cur = v.checked_mul(2);
            }
            found
        }
        BufferGranularity::FixedStep(step) => {
            let combined_step_u64 = lcm_u64(u64::from(step), u64::from(dma_frame_unit));
            match u32::try_from(combined_step_u64) {
                Ok(combined_step) => {
                    let aligned = align_up_u32(seed, combined_step);
                    match aligned {
                        Some(v) if v <= capabilities.max_buffer_frames => Some(v),
                        _ => None,
                    }
                }
                Err(_) => None,
            }
        }
    };

    let aligned_frames = match candidate_opt {
        Some(v) => v,
        None => {
            return Err(ExclusiveIoError::BufferAlignmentImpossible {
                requested_frames,
                min_frames: effective_min,
                max_frames: capabilities.max_buffer_frames,
                dma_alignment_bytes: capabilities.dma_alignment_bytes,
            });
        }
    };

    let period_hns = frames_to_hns(aligned_frames, sample_rate);
    let double_buffer_total_frames = aligned_frames.saturating_mul(2);
    let single_buffer_bytes = u64::from(aligned_frames).saturating_mul(u64::from(frame_bytes));
    let period_duration_us = frames_to_us(aligned_frames, sample_rate);
    let round_trip_latency_frames = double_buffer_total_frames
        .saturating_add(capabilities.base_input_latency_frames)
        .saturating_add(capabilities.base_output_latency_frames);
    let round_trip_latency_us = frames_to_us(round_trip_latency_frames, sample_rate);

    Ok(PeriodAlignmentPlan {
        requested_frames,
        aligned_frames,
        period_hns,
        double_buffer_total_frames,
        frame_bytes,
        single_buffer_bytes,
        dma_alignment_bytes: capabilities.dma_alignment_bytes,
        period_duration_us,
        round_trip_latency_frames,
        round_trip_latency_us,
        was_adjusted_for_alignment: aligned_frames != requested_frames,
    })
}

pub fn negotiate_exclusive_stream(
    capabilities: &DeviceHardwareCapabilities,
    request: &StreamNegotiationRequest,
) -> Result<NegotiatedStreamConfig, ExclusiveIoError> {
    capabilities.validate()?;

    if !capabilities
        .supported_sample_rates
        .contains(&request.desired_sample_rate)
    {
        return Err(ExclusiveIoError::UnsupportedSampleRate {
            requested: request.desired_sample_rate,
            supported: capabilities
                .supported_sample_rates
                .iter()
                .copied()
                .collect(),
        });
    }
    if request.input_channels > capabilities.max_input_channels {
        return Err(ExclusiveIoError::ChannelCountExceeded {
            direction: "输入",
            requested: request.input_channels,
            maximum: capabilities.max_input_channels,
        });
    }
    if request.output_channels == 0 || request.output_channels > capabilities.max_output_channels {
        return Err(ExclusiveIoError::ChannelCountExceeded {
            direction: "输出",
            requested: request.output_channels,
            maximum: capabilities.max_output_channels,
        });
    }
    if !capabilities.supported_clocks.is_empty()
        && !capabilities
            .supported_clocks
            .contains(&request.clock_source)
    {
        return Err(ExclusiveIoError::UnsupportedClockSource(
            request.clock_source,
        ));
    }

    let format = negotiate_sample_format(
        capabilities,
        request.preferred_format,
        request.allow_format_fallback,
    )?;
    let alignment = compute_aligned_period(
        capabilities,
        request.desired_sample_rate,
        format,
        request.output_channels,
        request.desired_buffer_frames,
    )?;

    Ok(NegotiatedStreamConfig {
        backend: capabilities.backend,
        session_mode: ExclusiveSessionMode::Exclusive,
        sample_rate: request.desired_sample_rate,
        format,
        input_channels: request.input_channels,
        output_channels: request.output_channels,
        clock_source: request.clock_source,
        alignment,
        output_ready_hint_enabled: capabilities.backend == AudioDriverBackend::Asio
            && capabilities.supports_output_ready_hint,
        resampler_ratio_ppm: 1_000_000,
    })
}

#[derive(Debug, Clone)]
pub struct ExclusiveBufferSwitchMachine {
    capabilities: DeviceHardwareCapabilities,
    renegotiation_policy: HotRenegotiationPolicy,
    fallback_policy: SharedFallbackPolicy,
    state: BufferSwitchState,
    active_config: Option<NegotiatedStreamConfig>,
    exclusive_target_config: Option<NegotiatedStreamConfig>,
    pending_renegotiation: Option<(HotRenegotiationRecord, NegotiatedStreamConfig)>,
    renegotiation_history: BTreeMap<u64, HotRenegotiationRecord>,
    reconnect_schedule: Option<ReconnectSchedule>,
    target_slot: DoubleBufferSlot,
    last_sample_position: Option<u64>,
    last_renegotiation_ms: Option<u64>,
    consecutive_renegotiations: u32,
    telemetry: BufferSwitchTelemetry,
    diagnostics: Vec<DiagnosticEntry>,
    next_diag_seq: u64,
}

impl ExclusiveBufferSwitchMachine {
    pub fn new(
        capabilities: DeviceHardwareCapabilities,
        renegotiation_policy: HotRenegotiationPolicy,
        fallback_policy: SharedFallbackPolicy,
    ) -> Result<Self, ExclusiveIoError> {
        capabilities.validate()?;
        fallback_policy.validate()?;
        Ok(Self {
            capabilities,
            renegotiation_policy,
            fallback_policy,
            state: BufferSwitchState::Idle,
            active_config: None,
            exclusive_target_config: None,
            pending_renegotiation: None,
            renegotiation_history: BTreeMap::new(),
            reconnect_schedule: None,
            target_slot: DoubleBufferSlot::Front,
            last_sample_position: None,
            last_renegotiation_ms: None,
            consecutive_renegotiations: 0,
            telemetry: BufferSwitchTelemetry {
                total_switches: 0,
                front_switches: 0,
                back_switches: 0,
                xrun_count: 0,
                max_callback_duration_us: 0,
                last_utilization_permille: 0,
                output_ready_signals: 0,
                renegotiation_success_count: 0,
                renegotiation_abort_count: 0,
                shared_fallback_count: 0,
                exclusive_reclaim_count: 0,
                active_epoch: 0,
            },
            diagnostics: Vec::new(),
            next_diag_seq: 1,
        })
    }

    pub fn state(&self) -> BufferSwitchState {
        self.state
    }

    pub fn active_config(&self) -> Option<&NegotiatedStreamConfig> {
        self.active_config.as_ref()
    }

    pub fn exclusive_target_config(&self) -> Option<&NegotiatedStreamConfig> {
        self.exclusive_target_config.as_ref()
    }

    pub fn reconnect_schedule(&self) -> Option<&ReconnectSchedule> {
        self.reconnect_schedule.as_ref()
    }

    pub fn telemetry(&self) -> &BufferSwitchTelemetry {
        &self.telemetry
    }

    pub fn renegotiation_history(&self) -> &BTreeMap<u64, HotRenegotiationRecord> {
        &self.renegotiation_history
    }

    pub fn diagnostics(&self) -> &[DiagnosticEntry] {
        &self.diagnostics
    }

    fn push_diagnostic(
        &mut self,
        timestamp_ms: u64,
        severity: DiagnosticSeverity,
        message: String,
    ) {
        if self.diagnostics.len() >= MAX_DIAGNOSTIC_LOG_ENTRIES {
            self.diagnostics.remove(0);
        }
        let seq = self.next_diag_seq;
        self.next_diag_seq = self.next_diag_seq.saturating_add(1);
        self.diagnostics.push(DiagnosticEntry {
            seq,
            timestamp_ms,
            severity,
            message,
        });
    }

    pub fn prepare_exclusive(
        &mut self,
        request: &StreamNegotiationRequest,
        now_ms: u64,
    ) -> Result<NegotiatedStreamConfig, ExclusiveIoError> {
        match self.state {
            BufferSwitchState::Idle | BufferSwitchState::Prepared | BufferSwitchState::Faulted => {}
            other => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: other,
                    action: "准备独占双缓冲会话".to_string(),
                });
            }
        }
        self.state = BufferSwitchState::Negotiating;
        let config = match negotiate_exclusive_stream(&self.capabilities, request) {
            Ok(cfg) => cfg,
            Err(err) => {
                self.state = BufferSwitchState::Idle;
                self.push_diagnostic(
                    now_ms,
                    DiagnosticSeverity::Error,
                    format!("独占模式参数协商失败：{}", err),
                );
                return Err(err);
            }
        };

        self.active_config = Some(config.clone());
        self.exclusive_target_config = Some(config.clone());
        self.reconnect_schedule = None;
        self.target_slot = DoubleBufferSlot::Front;
        self.last_sample_position = None;
        self.consecutive_renegotiations = 0;
        self.telemetry.active_epoch = self.telemetry.active_epoch.saturating_add(1);
        self.state = BufferSwitchState::Prepared;

        let adjust_note = if config.alignment.was_adjusted_for_alignment {
            format!(
                "（已从 {} 帧自动对齐至 {} 帧以满足 {} 字节 DMA 边界）",
                config.alignment.requested_frames,
                config.alignment.aligned_frames,
                config.alignment.dma_alignment_bytes
            )
        } else {
            String::new()
        };
        self.push_diagnostic(
            now_ms,
            DiagnosticSeverity::Info,
            format!(
                "独占双缓冲就绪：{}，{} Hz，{}，{} 帧{}，往返延迟 {} 微秒",
                config.backend.display_name(),
                config.sample_rate,
                config.format.display_name(),
                config.alignment.aligned_frames,
                adjust_note,
                config.alignment.round_trip_latency_us
            ),
        );
        Ok(config)
    }

    pub fn start_streaming(&mut self, now_ms: u64) -> Result<(), ExclusiveIoError> {
        if self.state != BufferSwitchState::Prepared {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "启动独占音频流".to_string(),
            });
        }
        self.target_slot = DoubleBufferSlot::Front;
        self.last_sample_position = None;
        self.state = BufferSwitchState::StreamingExclusive;
        self.push_diagnostic(
            now_ms,
            DiagnosticSeverity::Info,
            "独占模式双缓冲音频流已启动".to_string(),
        );
        Ok(())
    }

    pub fn stop_streaming(&mut self, now_ms: u64) -> Result<(), ExclusiveIoError> {
        match self.state {
            BufferSwitchState::StreamingExclusive
            | BufferSwitchState::StreamingSharedFallback
            | BufferSwitchState::Prepared
            | BufferSwitchState::DrainingForFallback
            | BufferSwitchState::ReconnectingExclusive => {
                self.state = BufferSwitchState::Idle;
                self.pending_renegotiation = None;
                self.reconnect_schedule = None;
                self.last_sample_position = None;
                self.target_slot = DoubleBufferSlot::Front;
                self.push_diagnostic(
                    now_ms,
                    DiagnosticSeverity::Info,
                    "音频流已停止并回到空闲状态".to_string(),
                );
                Ok(())
            }
            other => Err(ExclusiveIoError::InvalidStateTransition {
                current: other,
                action: "停止音频流".to_string(),
            }),
        }
    }

    pub fn on_buffer_switch(
        &mut self,
        event: &BufferSwitchEvent,
        now_ms: u64,
    ) -> Result<BufferSwitchStepResult, ExclusiveIoError> {
        match self.state {
            BufferSwitchState::StreamingExclusive
            | BufferSwitchState::StreamingSharedFallback
            | BufferSwitchState::DrainingForFallback => {}
            other => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: other,
                    action: "处理双缓冲切换回调".to_string(),
                });
            }
        }

        if event.slot != self.target_slot {
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Error,
                format!(
                    "检测到双缓冲槽位翻转异常：预期槽位 {}，实际槽位 {}",
                    self.target_slot.index(),
                    event.slot.index()
                ),
            );
            return Err(ExclusiveIoError::BufferSwitchSlotMismatch {
                wanted: self.target_slot,
                actual: event.slot,
            });
        }

        if let Some(prev_pos) = self.last_sample_position
            && event.sample_position < prev_pos
        {
            return Err(ExclusiveIoError::SamplePositionRegression {
                previous: prev_pos,
                actual: event.sample_position,
            });
        }

        let period_us = match &self.active_config {
            Some(cfg) => cfg.alignment.period_duration_us.max(1),
            None => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: self.state,
                    action: "读取活跃流配置".to_string(),
                });
            }
        };

        let utilization_u64 = event
            .callback_duration_us
            .saturating_mul(1000)
            .checked_div(period_us)
            .map_or(1000, |v| v);
        let utilization_permille = u32::try_from(utilization_u64).map_or(u32::MAX, |v| v);
        let xrun_detected = event.callback_duration_us > period_us;

        self.telemetry.total_switches = self.telemetry.total_switches.saturating_add(1);
        match event.slot {
            DoubleBufferSlot::Front => {
                self.telemetry.front_switches = self.telemetry.front_switches.saturating_add(1);
            }
            DoubleBufferSlot::Back => {
                self.telemetry.back_switches = self.telemetry.back_switches.saturating_add(1);
            }
        }
        if event.output_ready_signaled {
            self.telemetry.output_ready_signals =
                self.telemetry.output_ready_signals.saturating_add(1);
        }
        if event.callback_duration_us > self.telemetry.max_callback_duration_us {
            self.telemetry.max_callback_duration_us = event.callback_duration_us;
        }
        self.telemetry.last_utilization_permille = utilization_permille;
        if xrun_detected {
            self.telemetry.xrun_count = self.telemetry.xrun_count.saturating_add(1);
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Warning,
                format!(
                    "双缓冲回调超时触发欠载：耗时 {} 微秒超过周期上限 {} 微秒",
                    event.callback_duration_us, period_us
                ),
            );
        }

        self.last_sample_position = Some(event.sample_position);
        self.consecutive_renegotiations = 0;
        let next_slot = event.slot.toggle();
        self.target_slot = next_slot;

        Ok(BufferSwitchStepResult {
            sequence_id: self.telemetry.total_switches,
            slot: event.slot,
            xrun_detected,
            utilization_permille,
            next_slot: next_slot,
        })
    }

    pub fn begin_hot_renegotiation(
        &mut self,
        request: &HotRenegotiationRequest,
    ) -> Result<NegotiatedStreamConfig, ExclusiveIoError> {
        if self.state != BufferSwitchState::StreamingExclusive {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "发起采样率与块长热重协商".to_string(),
            });
        }
        if let Some(prev_ms) = self.last_renegotiation_ms {
            let elapsed = request.timestamp_ms.saturating_sub(prev_ms);
            if elapsed < self.renegotiation_policy.min_debounce_ms {
                return Err(ExclusiveIoError::RenegotiationDebounced {
                    min_interval_ms: self.renegotiation_policy.min_debounce_ms,
                    elapsed_ms: elapsed,
                });
            }
        }
        if self.consecutive_renegotiations
            >= self.renegotiation_policy.max_consecutive_renegotiations
        {
            return Err(ExclusiveIoError::RenegotiationLimitReached {
                limit: self.renegotiation_policy.max_consecutive_renegotiations,
            });
        }

        let current_cfg = match &self.active_config {
            Some(cfg) => cfg.clone(),
            None => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: self.state,
                    action: "获取当前流配置".to_string(),
                });
            }
        };

        let next_clock = request
            .target_clock_source
            .map_or(current_cfg.clock_source, |c| c);
        let neg_req = StreamNegotiationRequest {
            desired_sample_rate: request.target_sample_rate,
            desired_buffer_frames: request.target_buffer_frames,
            preferred_format: Some(current_cfg.format),
            allow_format_fallback: self.renegotiation_policy.allow_format_downgrade,
            input_channels: current_cfg.input_channels,
            output_channels: current_cfg.output_channels,
            clock_source: next_clock,
        };
        let new_cfg = negotiate_exclusive_stream(&self.capabilities, &neg_req)?;

        let next_epoch = self.telemetry.active_epoch.saturating_add(1);
        let record = HotRenegotiationRecord {
            epoch: next_epoch,
            trigger: request.trigger,
            previous_sample_rate: current_cfg.sample_rate,
            new_sample_rate: new_cfg.sample_rate,
            previous_buffer_frames: current_cfg.alignment.aligned_frames,
            new_buffer_frames: new_cfg.alignment.aligned_frames,
            started_at_ms: request.timestamp_ms,
            completed_at_ms: None,
            committed: false,
        };

        self.state = BufferSwitchState::HotRenegotiating;
        self.last_renegotiation_ms = Some(request.timestamp_ms);
        self.consecutive_renegotiations = self.consecutive_renegotiations.saturating_add(1);
        self.pending_renegotiation = Some((record, new_cfg.clone()));

        self.push_diagnostic(
            request.timestamp_ms,
            DiagnosticSeverity::Info,
            format!(
                "启动热重协商（触发源：{}）：{} Hz/{} 帧 -> {} Hz/{} 帧",
                request.trigger.display_name(),
                current_cfg.sample_rate,
                current_cfg.alignment.aligned_frames,
                new_cfg.sample_rate,
                new_cfg.alignment.aligned_frames
            ),
        );
        Ok(new_cfg)
    }

    pub fn commit_hot_renegotiation(
        &mut self,
        completed_at_ms: u64,
    ) -> Result<NegotiatedStreamConfig, ExclusiveIoError> {
        if self.state != BufferSwitchState::HotRenegotiating {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "提交热重协商结果".to_string(),
            });
        }
        let (mut record, new_cfg) = match self.pending_renegotiation.take() {
            Some(pair) => pair,
            None => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: self.state,
                    action: "提交热重协商结果".to_string(),
                });
            }
        };

        record.completed_at_ms = Some(completed_at_ms);
        record.committed = true;
        self.telemetry.active_epoch = record.epoch;
        self.telemetry.renegotiation_success_count =
            self.telemetry.renegotiation_success_count.saturating_add(1);
        self.renegotiation_history.insert(record.epoch, record);

        self.active_config = Some(new_cfg.clone());
        self.exclusive_target_config = Some(new_cfg.clone());
        self.target_slot = DoubleBufferSlot::Front;
        if !self.renegotiation_policy.preserve_transport_position {
            self.last_sample_position = None;
        }
        self.state = BufferSwitchState::StreamingExclusive;

        self.push_diagnostic(
            completed_at_ms,
            DiagnosticSeverity::Info,
            format!(
                "热重协商提交完成：当前稳定运行于 {} Hz、{} 帧、{}",
                new_cfg.sample_rate,
                new_cfg.alignment.aligned_frames,
                new_cfg.clock_source.display_name()
            ),
        );
        Ok(new_cfg)
    }

    pub fn abort_hot_renegotiation(
        &mut self,
        hardware_lost: bool,
        now_ms: u64,
    ) -> Result<BufferSwitchState, ExclusiveIoError> {
        if self.state != BufferSwitchState::HotRenegotiating {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "中止热重协商".to_string(),
            });
        }
        if let Some((mut record, _)) = self.pending_renegotiation.take() {
            record.completed_at_ms = Some(now_ms);
            record.committed = false;
            self.renegotiation_history.insert(record.epoch, record);
        }
        self.telemetry.renegotiation_abort_count =
            self.telemetry.renegotiation_abort_count.saturating_add(1);

        if hardware_lost {
            self.state = BufferSwitchState::Faulted;
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Error,
                "热重协商期间硬件句柄丢失，会话进入故障停机状态".to_string(),
            );
        } else {
            self.state = BufferSwitchState::StreamingExclusive;
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Warning,
                "热重协商已回滚，恢复原采样率与缓冲配置继续运行".to_string(),
            );
        }
        Ok(self.state)
    }

    pub fn handle_exclusive_preemption(
        &mut self,
        reason: PreemptionReason,
        now_ms: u64,
    ) -> Result<BufferSwitchState, ExclusiveIoError> {
        match self.state {
            BufferSwitchState::Prepared
            | BufferSwitchState::StreamingExclusive
            | BufferSwitchState::HotRenegotiating => {}
            other => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: other,
                    action: "处理独占设备被抢占事件".to_string(),
                });
            }
        }

        self.pending_renegotiation = None;

        if !reason.is_recoverable_via_shared_fallback() {
            self.state = BufferSwitchState::Faulted;
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Error,
                format!("独占设备不可恢复中断：{}", reason.display_name()),
            );
            return Err(ExclusiveIoError::DeviceUnrecoverable(
                reason.display_name().to_string(),
            ));
        }

        if !self.fallback_policy.enable_shared_fallback {
            self.state = BufferSwitchState::Faulted;
            self.push_diagnostic(
                now_ms,
                DiagnosticSeverity::Error,
                format!("独占设备被抢占且禁止降级：{}", reason.display_name()),
            );
            return Err(ExclusiveIoError::FallbackDisabled(reason));
        }

        self.state = BufferSwitchState::DrainingForFallback;
        let first_backoff = self.fallback_policy.compute_backoff_ms(0);
        self.reconnect_schedule = Some(ReconnectSchedule {
            attempts_made: 0,
            next_probe_at_ms: now_ms.saturating_add(first_backoff),
            last_backoff_ms: first_backoff,
            exhausted: false,
            last_reason: reason,
        });
        self.push_diagnostic(
            now_ms,
            DiagnosticSeverity::Warning,
            format!(
                "检测到独占模式被抢占（{}），正在执行 {} 帧排空淡出并切换至共享模式",
                reason.display_name(),
                self.fallback_policy.drain_fadeout_frames
            ),
        );
        Ok(self.state)
    }

    pub fn complete_fallback_to_shared(
        &mut self,
        now_ms: u64,
    ) -> Result<NegotiatedStreamConfig, ExclusiveIoError> {
        if self.state != BufferSwitchState::DrainingForFallback {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "完成共享模式平滑降级".to_string(),
            });
        }

        let target = match &self.exclusive_target_config {
            Some(cfg) => cfg.clone(),
            None => {
                return Err(ExclusiveIoError::InvalidStateTransition {
                    current: self.state,
                    action: "读取独占目标配置".to_string(),
                });
            }
        };

        let shared_sr = self.fallback_policy.shared_mix_sample_rate;
        let shared_frames = self.fallback_policy.shared_mix_period_frames;
        let shared_format = SampleFormat::Float32Ieee;
        let frame_bytes = u32::from(target.output_channels)
            .saturating_mul(u32::from(shared_format.spec().container_bytes));
        let period_hns = frames_to_hns(shared_frames, shared_sr);
        let period_duration_us = frames_to_us(shared_frames, shared_sr);
        let total_frames = shared_frames.saturating_mul(2);
        let rt_frames = total_frames
            .saturating_add(self.capabilities.base_input_latency_frames)
            .saturating_add(self.capabilities.base_output_latency_frames);
        let rt_us = frames_to_us(rt_frames, shared_sr);

        let ratio_ppm = u64::from(shared_sr)
            .saturating_mul(1_000_000)
            .checked_div(u64::from(target.sample_rate))
            .map_or(1_000_000, |v| v);

        let shared_cfg = NegotiatedStreamConfig {
            backend: AudioDriverBackend::WasapiSharedFallback,
            session_mode: ExclusiveSessionMode::SharedFallback,
            sample_rate: shared_sr,
            format: shared_format,
            input_channels: target.input_channels,
            output_channels: target.output_channels,
            clock_source: ClockSource::Internal,
            alignment: PeriodAlignmentPlan {
                requested_frames: shared_frames,
                aligned_frames: shared_frames,
                period_hns,
                double_buffer_total_frames: total_frames,
                frame_bytes,
                single_buffer_bytes: u64::from(shared_frames)
                    .saturating_mul(u64::from(frame_bytes)),
                dma_alignment_bytes: 4,
                period_duration_us,
                round_trip_latency_frames: rt_frames,
                round_trip_latency_us: rt_us,
                was_adjusted_for_alignment: false,
            },
            output_ready_hint_enabled: false,
            resampler_ratio_ppm: ratio_ppm,
        };

        self.active_config = Some(shared_cfg.clone());
        self.target_slot = DoubleBufferSlot::Front;
        self.telemetry.shared_fallback_count =
            self.telemetry.shared_fallback_count.saturating_add(1);
        self.state = BufferSwitchState::StreamingSharedFallback;

        self.push_diagnostic(
            now_ms,
            DiagnosticSeverity::Warning,
            format!(
                "已平滑降级至 WASAPI 共享模式：{} Hz，{} 帧，重采样比例 {} ppm",
                shared_sr, shared_frames, ratio_ppm
            ),
        );
        Ok(shared_cfg)
    }

    pub fn poll_exclusive_reconnect(&mut self, now_ms: u64) -> Result<bool, ExclusiveIoError> {
        if self.state != BufferSwitchState::StreamingSharedFallback {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "触发独占模式重连探测".to_string(),
            });
        }
        if !self.fallback_policy.auto_reclaim_exclusive {
            return Ok(false);
        }
        let schedule = match &mut self.reconnect_schedule {
            Some(s) => s,
            None => return Ok(false),
        };
        if now_ms < schedule.next_probe_at_ms {
            return Err(ExclusiveIoError::ReconnectNotDue {
                now_ms,
                next_probe_at_ms: schedule.next_probe_at_ms,
            });
        }
        if schedule.exhausted {
            schedule.attempts_made = 0;
            schedule.exhausted = false;
        }
        let next_attempt = schedule.attempts_made.saturating_add(1);

        self.state = BufferSwitchState::ReconnectingExclusive;
        self.push_diagnostic(
            now_ms,
            DiagnosticSeverity::Info,
            format!("正在发起第 {} 次独占模式重连探测", next_attempt),
        );
        Ok(true)
    }

    pub fn report_reconnect_outcome(
        &mut self,
        outcome: ReconnectProbeOutcome,
        now_ms: u64,
    ) -> Result<BufferSwitchState, ExclusiveIoError> {
        if self.state != BufferSwitchState::ReconnectingExclusive {
            return Err(ExclusiveIoError::InvalidStateTransition {
                current: self.state,
                action: "上报独占重连探测结果".to_string(),
            });
        }

        match outcome {
            ReconnectProbeOutcome::ExclusiveAcquired => {
                let target = match &self.exclusive_target_config {
                    Some(cfg) => cfg.clone(),
                    None => {
                        return Err(ExclusiveIoError::InvalidStateTransition {
                            current: self.state,
                            action: "恢复独占目标配置".to_string(),
                        });
                    }
                };
                self.active_config = Some(target.clone());
                self.reconnect_schedule = None;
                self.target_slot = DoubleBufferSlot::Front;
                self.telemetry.exclusive_reclaim_count =
                    self.telemetry.exclusive_reclaim_count.saturating_add(1);
                self.telemetry.active_epoch = self.telemetry.active_epoch.saturating_add(1);
                self.state = BufferSwitchState::StreamingExclusive;
                self.push_diagnostic(
                    now_ms,
                    DiagnosticSeverity::Info,
                    format!(
                        "独占模式已成功夺回并恢复：{}，{} Hz，{} 帧",
                        target.backend.display_name(),
                        target.sample_rate,
                        target.alignment.aligned_frames
                    ),
                );
                Ok(self.state)
            }
            ReconnectProbeOutcome::StillPreempted(reason) => {
                let mut exhausted_now = false;
                let next_delay_ms;
                let attempts_after;
                if let Some(schedule) = &mut self.reconnect_schedule {
                    schedule.attempts_made = schedule.attempts_made.saturating_add(1);
                    schedule.last_reason = reason;
                    attempts_after = schedule.attempts_made;
                    if schedule.attempts_made >= self.fallback_policy.max_reconnect_attempts {
                        schedule.exhausted = true;
                        exhausted_now = true;
                        next_delay_ms = self.fallback_policy.exhaustion_cooldown_ms;
                    } else {
                        next_delay_ms = self
                            .fallback_policy
                            .compute_backoff_ms(schedule.attempts_made);
                    }
                    schedule.last_backoff_ms = next_delay_ms;
                    schedule.next_probe_at_ms = now_ms.saturating_add(next_delay_ms);
                } else {
                    attempts_after = 1;
                    next_delay_ms = self.fallback_policy.compute_backoff_ms(1);
                    self.reconnect_schedule = Some(ReconnectSchedule {
                        attempts_made: attempts_after,
                        next_probe_at_ms: now_ms.saturating_add(next_delay_ms),
                        last_backoff_ms: next_delay_ms,
                        exhausted: false,
                        last_reason: reason,
                    });
                }

                self.state = BufferSwitchState::StreamingSharedFallback;
                if exhausted_now {
                    self.push_diagnostic(
                        now_ms,
                        DiagnosticSeverity::Warning,
                        format!(
                            "独占重连已连续失败 {} 次（{}），保持共享模式运行并进入 {} 毫秒冷却窗口",
                            attempts_after,
                            reason.display_name(),
                            next_delay_ms
                        ),
                    );
                } else {
                    self.push_diagnostic(
                        now_ms,
                        DiagnosticSeverity::Warning,
                        format!(
                            "第 {} 次独占重连仍被占用（{}），继续共享模式并于 {} 毫秒后重试",
                            attempts_after,
                            reason.display_name(),
                            next_delay_ms
                        ),
                    );
                }
                Ok(self.state)
            }
            ReconnectProbeOutcome::HardwareLost => {
                self.state = BufferSwitchState::Faulted;
                self.reconnect_schedule = None;
                self.push_diagnostic(
                    now_ms,
                    DiagnosticSeverity::Error,
                    "重连探测期间检测到音频硬件丢失，会话进入故障停机状态".to_string(),
                );
                Ok(self.state)
            }
        }
    }

    pub fn audit_summary(&self) -> SessionAuditSummary {
        let mode_desc = match &self.active_config {
            Some(cfg) => format!(
                "{} / {} Hz / {} / {} 帧（往返 {} 微秒）",
                cfg.backend.display_name(),
                cfg.sample_rate,
                cfg.format.display_name(),
                cfg.alignment.aligned_frames,
                cfg.alignment.round_trip_latency_us
            ),
            None => "尚未完成流参数协商".to_string(),
        };
        let summary_text = format!(
            "设备 {} 状态：{}；活跃配置：{}；累计切换 {} 次，欠载 {} 次，热重协商 {} 次，共享降级 {} 次，独占夺回 {} 次",
            self.capabilities.device_id,
            self.state.display_name(),
            mode_desc,
            self.telemetry.total_switches,
            self.telemetry.xrun_count,
            self.telemetry.renegotiation_success_count,
            self.telemetry.shared_fallback_count,
            self.telemetry.exclusive_reclaim_count
        );
        SessionAuditSummary {
            device_id: self.capabilities.device_id.clone(),
            state: self.state,
            active_config: self.active_config.clone(),
            exclusive_target_config: self.exclusive_target_config.clone(),
            reconnect_schedule: self.reconnect_schedule.clone(),
            telemetry: self.telemetry.clone(),
            summary_text,
        }
    }
}

#[cfg(test)]
mod tests;
