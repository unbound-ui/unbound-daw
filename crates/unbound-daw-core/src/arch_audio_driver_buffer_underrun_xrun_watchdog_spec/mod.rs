use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_TRANSITION_HISTORY: usize = 128;
const SNAPSHOT_HEADER: &str = "XRUN_WATCHDOG_SPEC_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogError {
    EmptyIdentifier { field: &'static str },
    InvalidIdentifierChars { field: &'static str, value: String },
    InvalidSampleRate { hz: u32 },
    InvalidBufferLadder { reason: String },
    UnsupportedBufferSize { frames: u32 },
    InvalidPolicyThreshold { field: &'static str, detail: String },
    NonMonotonicCallback { previous_seq: u64, current_seq: u64 },
    NonMonotonicTimestamp { previous_ms: u64, current_ms: u64 },
    UnknownEndpoint { endpoint_id: String },
    DuplicateEndpoint { endpoint_id: String },
    SnapshotFormatError { line: usize, detail: String },
    SnapshotChecksumMismatch { declared: u64, actual: u64 },
    InvariantViolation { code: &'static str, detail: String },
}

impl fmt::Display for WatchdogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {} 不能为空标识符", field)
            }
            Self::InvalidIdentifierChars { field, value } => {
                write!(f, "字段 {} 包含非法字符或超出长度限制：{}", field, value)
            }
            Self::InvalidSampleRate { hz } => {
                write!(f, "不支持的音频采样率：{} 赫兹", hz)
            }
            Self::InvalidBufferLadder { reason } => {
                write!(f, "缓冲步进阶梯配置无效：{}", reason)
            }
            Self::UnsupportedBufferSize { frames } => {
                write!(f, "缓冲区帧数 {} 不在当前驱动合法阶梯范围内", frames)
            }
            Self::InvalidPolicyThreshold { field, detail } => {
                write!(f, "看门狗策略阈值 {} 非法：{}", field, detail)
            }
            Self::NonMonotonicCallback {
                previous_seq,
                current_seq,
            } => {
                write!(
                    f,
                    "音频回调序号未单调递增：上次为 {}，本次为 {}",
                    previous_seq, current_seq
                )
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "音频回调时间戳倒退：上次为 {} 毫秒，本次为 {} 毫秒",
                    previous_ms, current_ms
                )
            }
            Self::UnknownEndpoint { endpoint_id } => {
                write!(f, "未找到指定的音频驱动端点：{}", endpoint_id)
            }
            Self::DuplicateEndpoint { endpoint_id } => {
                write!(f, "音频驱动端点已存在，禁止重复注册：{}", endpoint_id)
            }
            Self::SnapshotFormatError { line, detail } => {
                write!(f, "看门狗快照第 {} 行解析失败：{}", line, detail)
            }
            Self::SnapshotChecksumMismatch { declared, actual } => {
                write!(
                    f,
                    "看门狗快照校验和不匹配：期望 {:016x}，实际 {:016x}",
                    declared, actual
                )
            }
            Self::InvariantViolation { code, detail } => {
                write!(f, "看门狗状态不变量校验失败 [{}]：{}", code, detail)
            }
        }
    }
}

impl Error for WatchdogError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DriverEndpointId(String);

impl DriverEndpointId {
    pub fn new(raw: impl Into<String>) -> Result<Self, WatchdogError> {
        let value = raw.into();
        if value.is_empty() {
            return Err(WatchdogError::EmptyIdentifier {
                field: "endpoint_id",
            });
        }
        if value.len() > 64 {
            return Err(WatchdogError::InvalidIdentifierChars {
                field: "endpoint_id",
                value,
            });
        }
        let valid = value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'));
        if !valid {
            return Err(WatchdogError::InvalidIdentifierChars {
                field: "endpoint_id",
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DriverEndpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriverBackendKind {
    Asio,
    CoreAudio,
    WasapiExclusive,
    WasapiShared,
    Alsa,
    Jack,
    PipeWire,
}

impl DriverBackendKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Asio => "asio",
            Self::CoreAudio => "coreaudio",
            Self::WasapiExclusive => "wasapi_exclusive",
            Self::WasapiShared => "wasapi_shared",
            Self::Alsa => "alsa",
            Self::Jack => "jack",
            Self::PipeWire => "pipewire",
        }
    }

    pub fn from_str_tag(tag: &str) -> Option<Self> {
        match tag {
            "asio" => Some(Self::Asio),
            "coreaudio" => Some(Self::CoreAudio),
            "wasapi_exclusive" => Some(Self::WasapiExclusive),
            "wasapi_shared" => Some(Self::WasapiShared),
            "alsa" => Some(Self::Alsa),
            "jack" => Some(Self::Jack),
            "pipewire" => Some(Self::PipeWire),
            _ => None,
        }
    }

    pub fn min_safe_frames(&self) -> u32 {
        match self {
            Self::Asio | Self::CoreAudio | Self::Jack => 32,
            Self::WasapiExclusive | Self::Alsa | Self::PipeWire => 64,
            Self::WasapiShared => 128,
        }
    }

    pub fn supports_shadow_swap(&self) -> bool {
        matches!(
            self,
            Self::CoreAudio | Self::Jack | Self::PipeWire | Self::Asio
        )
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Asio => "ASIO 专业低延迟驱动",
            Self::CoreAudio => "CoreAudio 原生驱动",
            Self::WasapiExclusive => "WASAPI 独占模式驱动",
            Self::WasapiShared => "WASAPI 共享混音驱动",
            Self::Alsa => "ALSA 直接硬件驱动",
            Self::Jack => "JACK 实时音频服务",
            Self::PipeWire => "PipeWire 图谱音频驱动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunKind {
    OutputUnderrun,
    InputOverrun,
    DuplexSlip,
    CallbackTimeout,
    ClockDiscontinuity,
}

impl XRunKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OutputUnderrun => "output_underrun",
            Self::InputOverrun => "input_overrun",
            Self::DuplexSlip => "duplex_slip",
            Self::CallbackTimeout => "callback_timeout",
            Self::ClockDiscontinuity => "clock_discontinuity",
        }
    }

    pub fn from_str_tag(tag: &str) -> Option<Self> {
        match tag {
            "output_underrun" => Some(Self::OutputUnderrun),
            "input_overrun" => Some(Self::InputOverrun),
            "duplex_slip" => Some(Self::DuplexSlip),
            "callback_timeout" => Some(Self::CallbackTimeout),
            "clock_discontinuity" => Some(Self::ClockDiscontinuity),
            _ => None,
        }
    }

    pub fn severity_weight(&self) -> u32 {
        match self {
            Self::InputOverrun => 1,
            Self::OutputUnderrun => 2,
            Self::DuplexSlip => 2,
            Self::ClockDiscontinuity => 3,
            Self::CallbackTimeout => 3,
        }
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::OutputUnderrun => "输出缓冲欠载",
            Self::InputOverrun => "输入缓冲溢出",
            Self::DuplexSlip => "全双工同步滑移",
            Self::CallbackTimeout => "实时回调超时",
            Self::ClockDiscontinuity => "采样时钟跳变中断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatchdogHealthState {
    Healthy,
    JitterWarning,
    XRunBurst,
    EscalatingBuffer,
    CooldownHold,
    StabilizingProbe,
    StepDownProbing,
    FaultFallback,
}

impl WatchdogHealthState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::JitterWarning => "jitter_warning",
            Self::XRunBurst => "xrun_burst",
            Self::EscalatingBuffer => "escalating_buffer",
            Self::CooldownHold => "cooldown_hold",
            Self::StabilizingProbe => "stabilizing_probe",
            Self::StepDownProbing => "step_down_probing",
            Self::FaultFallback => "fault_fallback",
        }
    }

    pub fn from_str_tag(tag: &str) -> Option<Self> {
        match tag {
            "healthy" => Some(Self::Healthy),
            "jitter_warning" => Some(Self::JitterWarning),
            "xrun_burst" => Some(Self::XRunBurst),
            "escalating_buffer" => Some(Self::EscalatingBuffer),
            "cooldown_hold" => Some(Self::CooldownHold),
            "stabilizing_probe" => Some(Self::StabilizingProbe),
            "step_down_probing" => Some(Self::StepDownProbing),
            "fault_fallback" => Some(Self::FaultFallback),
            _ => None,
        }
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Healthy => "健康稳定",
            Self::JitterWarning => "抖动预警",
            Self::XRunBurst => "欠载突发",
            Self::EscalatingBuffer => "缓冲升档中",
            Self::CooldownHold => "升档冷却保持",
            Self::StabilizingProbe => "稳定观测期",
            Self::StepDownProbing => "降档试探期",
            Self::FaultFallback => "故障兜底保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttributionFactor {
    DspGraphSpike,
    PluginLoadAnomaly,
    OsSchedulerPreemption,
    PageFaultOrAlloc,
    DiskStreamStarvation,
    UsbIrqContention,
    ThermalThrottling,
    ClockDriftMismatch,
    DriverBufferStarvation,
}

impl AttributionFactor {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DspGraphSpike => "dsp_graph_spike",
            Self::PluginLoadAnomaly => "plugin_load_anomaly",
            Self::OsSchedulerPreemption => "os_scheduler_preemption",
            Self::PageFaultOrAlloc => "page_fault_or_alloc",
            Self::DiskStreamStarvation => "disk_stream_starvation",
            Self::UsbIrqContention => "usb_irq_contention",
            Self::ThermalThrottling => "thermal_throttling",
            Self::ClockDriftMismatch => "clock_drift_mismatch",
            Self::DriverBufferStarvation => "driver_buffer_starvation",
        }
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::DspGraphSpike => "音频图谱算力尖峰",
            Self::PluginLoadAnomaly => "单插件耗时异常",
            Self::OsSchedulerPreemption => "系统调度线程抢占",
            Self::PageFaultOrAlloc => "实时线程缺页或堆分配",
            Self::DiskStreamStarvation => "磁盘流式预读饥饿",
            Self::UsbIrqContention => "总线中断竞争延迟",
            Self::ThermalThrottling => "处理器温控降频",
            Self::ClockDriftMismatch => "外部时钟漂移失步",
            Self::DriverBufferStarvation => "驱动环形缓冲余量不足",
        }
    }

    pub fn remediation_hint_zh(&self) -> &'static str {
        match self {
            Self::DspGraphSpike => "建议适当提升缓冲区或冻结高负载混音轨",
            Self::PluginLoadAnomaly => "建议检查高耗时插件并启用旁路或离线渲染",
            Self::OsSchedulerPreemption => "建议关闭后台高占用进程并确认实时线程优先级",
            Self::PageFaultOrAlloc => "建议锁定实时音频内存页并排查热路径分配",
            Self::DiskStreamStarvation => "建议增大磁盘流式预读缓存或迁移素材至高速固态盘",
            Self::UsbIrqContention => "建议将声卡接入独立主机控制器并避免共享扩展坞",
            Self::ThermalThrottling => "建议切换高性能电源计划并改善散热条件",
            Self::ClockDriftMismatch => "建议统一主从字时钟源并校准异步重采样器",
            Self::DriverBufferStarvation => "建议执行缓冲区升档并延长稳定观测窗口",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandoffStrategy {
    ZeroCrossingCrossfade,
    MuteRampSwitch,
    ImmediateRingReset,
    DualBufferShadowSwap,
}

impl HandoffStrategy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ZeroCrossingCrossfade => "zero_crossing_crossfade",
            Self::MuteRampSwitch => "mute_ramp_switch",
            Self::ImmediateRingReset => "immediate_ring_reset",
            Self::DualBufferShadowSwap => "dual_buffer_shadow_swap",
        }
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::ZeroCrossingCrossfade => "过零点淡入淡出无缝切换",
            Self::MuteRampSwitch => "短时静音斜坡切换",
            Self::ImmediateRingReset => "环形缓冲立即重置",
            Self::DualBufferShadowSwap => "双缓冲影子原子切换",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffPlan {
    pub strategy: HandoffStrategy,
    pub crossfade_frames: u32,
    pub fade_duration_us: u64,
    pub requires_stream_restart: bool,
}

impl HandoffPlan {
    pub fn build(
        from_frames: u32,
        to_frames: u32,
        sample_rate_hz: u32,
        backend: DriverBackendKind,
        prefer_shadow_swap: bool,
        is_emergency: bool,
    ) -> Self {
        let strategy = if is_emergency && to_frames >= from_frames.saturating_mul(2) {
            HandoffStrategy::MuteRampSwitch
        } else if prefer_shadow_swap && backend.supports_shadow_swap() {
            HandoffStrategy::DualBufferShadowSwap
        } else if backend == DriverBackendKind::WasapiShared {
            HandoffStrategy::ImmediateRingReset
        } else {
            HandoffStrategy::ZeroCrossingCrossfade
        };
        let crossfade_frames = match strategy {
            HandoffStrategy::DualBufferShadowSwap => 32,
            HandoffStrategy::ZeroCrossingCrossfade => 64,
            HandoffStrategy::MuteRampSwitch => 128,
            HandoffStrategy::ImmediateRingReset => 0,
        };
        let fade_duration_us = if sample_rate_hz == 0 {
            0
        } else {
            (u64::from(crossfade_frames) * 1_000_000) / u64::from(sample_rate_hz)
        };
        let requires_stream_restart = !matches!(strategy, HandoffStrategy::DualBufferShadowSwap);
        Self {
            strategy,
            crossfade_frames,
            fade_duration_us,
            requires_stream_restart,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferLadder {
    steps: Vec<u32>,
}

impl BufferLadder {
    pub fn new(steps: Vec<u32>) -> Result<Self, WatchdogError> {
        let ladder = Self { steps };
        ladder.validate()?;
        Ok(ladder)
    }

    pub fn standard_studio() -> Self {
        Self {
            steps: vec![32, 64, 128, 256, 512, 1024, 2048],
        }
    }

    pub fn standard_live() -> Self {
        Self {
            steps: vec![64, 128, 256, 512, 1024],
        }
    }

    pub fn standard_broadcast() -> Self {
        Self {
            steps: vec![128, 256, 512, 1024, 2048, 4096],
        }
    }

    pub fn validate(&self) -> Result<(), WatchdogError> {
        if self.steps.len() < 2 {
            return Err(WatchdogError::InvalidBufferLadder {
                reason: "至少需要两个不同的缓冲档位".to_string(),
            });
        }
        let mut prev = 0u32;
        for &frames in &self.steps {
            if frames < 16 || frames > 16384 {
                return Err(WatchdogError::InvalidBufferLadder {
                    reason: format!("缓冲帧数 {} 超出合法区间 16 至 16384", frames),
                });
            }
            if frames <= prev {
                return Err(WatchdogError::InvalidBufferLadder {
                    reason: "缓冲阶梯必须严格递增且无重复项".to_string(),
                });
            }
            prev = frames;
        }
        Ok(())
    }

    pub fn steps(&self) -> &[u32] {
        &self.steps
    }

    pub fn min_frames(&self) -> u32 {
        match self.steps.first() {
            Some(&v) => v,
            None => 64,
        }
    }

    pub fn max_frames(&self) -> u32 {
        match self.steps.last() {
            Some(&v) => v,
            None => 2048,
        }
    }

    pub fn index_of(&self, frames: u32) -> Option<usize> {
        self.steps.binary_search(&frames).ok()
    }

    pub fn contains(&self, frames: u32) -> bool {
        self.index_of(frames).is_some()
    }

    pub fn step_up(
        &self,
        current: u32,
        jump: usize,
        sample_rate_hz: u32,
        max_latency_us: u64,
    ) -> Option<u32> {
        let idx = self.index_of(current)?;
        let target_idx = idx.saturating_add(jump.max(1)).min(self.steps.len() - 1);
        let mut chosen = None;
        let mut cursor = idx + 1;
        while cursor <= target_idx {
            let candidate = self.steps[cursor];
            if Self::latency_us(candidate, sample_rate_hz) <= max_latency_us {
                chosen = Some(candidate);
            }
            cursor += 1;
        }
        chosen
    }

    pub fn step_down(&self, current: u32, floor_frames: u32) -> Option<u32> {
        let idx = self.index_of(current)?;
        if idx == 0 {
            return None;
        }
        let candidate = self.steps[idx - 1];
        if candidate < floor_frames {
            None
        } else {
            Some(candidate)
        }
    }

    pub fn latency_us(frames: u32, sample_rate_hz: u32) -> u64 {
        if sample_rate_hz == 0 {
            return 0;
        }
        (u64::from(frames) * 1_000_000) / u64::from(sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogPolicy {
    pub profile_name: String,
    pub sample_rate_hz: u32,
    pub ladder: BufferLadder,
    pub initial_frames: u32,
    pub max_allowed_latency_us: u64,
    pub jitter_window_size: usize,
    pub warning_utilization_bps: u32,
    pub critical_utilization_bps: u32,
    pub burst_xrun_threshold: u32,
    pub burst_window_ms: u64,
    pub cooldown_after_step_up_ms: u64,
    pub clean_callbacks_before_probe: u64,
    pub probe_duration_callbacks: u64,
    pub max_flaps_per_window: u32,
    pub flap_window_ms: u64,
    pub flap_lockout_ms: u64,
    pub prefer_shadow_swap: bool,
}

impl WatchdogPolicy {
    pub fn studio_low_latency() -> Self {
        Self {
            profile_name: "studio_low_latency".to_string(),
            sample_rate_hz: 48_000,
            ladder: BufferLadder::standard_studio(),
            initial_frames: 64,
            max_allowed_latency_us: 25_000,
            jitter_window_size: 64,
            warning_utilization_bps: 7_500,
            critical_utilization_bps: 9_200,
            burst_xrun_threshold: 2,
            burst_window_ms: 2_000,
            cooldown_after_step_up_ms: 5_000,
            clean_callbacks_before_probe: 300,
            probe_duration_callbacks: 120,
            max_flaps_per_window: 3,
            flap_window_ms: 30_000,
            flap_lockout_ms: 60_000,
            prefer_shadow_swap: true,
        }
    }

    pub fn live_stage_safe() -> Self {
        Self {
            profile_name: "live_stage_safe".to_string(),
            sample_rate_hz: 48_000,
            ladder: BufferLadder::standard_live(),
            initial_frames: 128,
            max_allowed_latency_us: 22_000,
            jitter_window_size: 96,
            warning_utilization_bps: 7_000,
            critical_utilization_bps: 8_800,
            burst_xrun_threshold: 2,
            burst_window_ms: 3_000,
            cooldown_after_step_up_ms: 10_000,
            clean_callbacks_before_probe: 600,
            probe_duration_callbacks: 240,
            max_flaps_per_window: 2,
            flap_window_ms: 60_000,
            flap_lockout_ms: 180_000,
            prefer_shadow_swap: true,
        }
    }

    pub fn broadcast_ultra_stable() -> Self {
        Self {
            profile_name: "broadcast_ultra_stable".to_string(),
            sample_rate_hz: 48_000,
            ladder: BufferLadder::standard_broadcast(),
            initial_frames: 256,
            max_allowed_latency_us: 90_000,
            jitter_window_size: 128,
            warning_utilization_bps: 6_500,
            critical_utilization_bps: 8_500,
            burst_xrun_threshold: 1,
            burst_window_ms: 5_000,
            cooldown_after_step_up_ms: 15_000,
            clean_callbacks_before_probe: 1_200,
            probe_duration_callbacks: 400,
            max_flaps_per_window: 2,
            flap_window_ms: 120_000,
            flap_lockout_ms: 300_000,
            prefer_shadow_swap: true,
        }
    }

    pub fn mobile_power_saving() -> Self {
        Self {
            profile_name: "mobile_power_saving".to_string(),
            sample_rate_hz: 44_100,
            ladder: BufferLadder::standard_broadcast(),
            initial_frames: 256,
            max_allowed_latency_us: 95_000,
            jitter_window_size: 48,
            warning_utilization_bps: 7_800,
            critical_utilization_bps: 9_300,
            burst_xrun_threshold: 3,
            burst_window_ms: 4_000,
            cooldown_after_step_up_ms: 8_000,
            clean_callbacks_before_probe: 500,
            probe_duration_callbacks: 160,
            max_flaps_per_window: 3,
            flap_window_ms: 45_000,
            flap_lockout_ms: 120_000,
            prefer_shadow_swap: false,
        }
    }

    pub fn validate(&self) -> Result<(), WatchdogError> {
        if self.profile_name.trim().is_empty() {
            return Err(WatchdogError::EmptyIdentifier {
                field: "profile_name",
            });
        }
        if !matches!(
            self.sample_rate_hz,
            22_050 | 44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        ) {
            return Err(WatchdogError::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        self.ladder.validate()?;
        if !self.ladder.contains(self.initial_frames) {
            return Err(WatchdogError::UnsupportedBufferSize {
                frames: self.initial_frames,
            });
        }
        let initial_latency = BufferLadder::latency_us(self.initial_frames, self.sample_rate_hz);
        if self.max_allowed_latency_us < initial_latency {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "max_allowed_latency_us",
                detail: format!(
                    "最大允许延迟 {} 微秒小于初始缓冲延迟 {} 微秒",
                    self.max_allowed_latency_us, initial_latency
                ),
            });
        }
        if self.jitter_window_size < 4 || self.jitter_window_size > 1024 {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "jitter_window_size",
                detail: "抖动采样窗口必须在 4 至 1024 之间".to_string(),
            });
        }
        if self.warning_utilization_bps == 0
            || self.warning_utilization_bps >= self.critical_utilization_bps
            || self.critical_utilization_bps > 10_000
        {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "warning_utilization_bps",
                detail: "预警负载阈值必须严格小于临界负载阈值且不超过 10000 基点".to_string(),
            });
        }
        if self.burst_xrun_threshold == 0 || self.burst_window_ms == 0 {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "burst_xrun_threshold",
                detail: "欠载突发阈值与统计窗口必须大于零".to_string(),
            });
        }
        if self.clean_callbacks_before_probe == 0 || self.probe_duration_callbacks == 0 {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "probe_duration_callbacks",
                detail: "稳定观测回调数与降档试探回调数必须大于零".to_string(),
            });
        }
        if self.max_flaps_per_window == 0 || self.flap_window_ms == 0 {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "max_flaps_per_window",
                detail: "防抖动震荡抑制阈值与窗口必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackTelemetry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub buffer_frames: u32,
    pub dsp_exec_us: u64,
    pub callback_interval_us: u64,
    pub xrun: Option<XRunKind>,
    pub plugin_peak_us: u64,
    pub os_wakeup_delay_us: u64,
    pub page_faults: u32,
    pub disk_wait_us: u64,
    pub usb_irq_delay_us: u64,
    pub cpu_freq_throttle_bps: u32,
    pub clock_drift_ppm: i32,
}

impl CallbackTelemetry {
    pub fn healthy_sample(
        seq: u64,
        timestamp_ms: u64,
        buffer_frames: u32,
        sample_rate_hz: u32,
        dsp_exec_us: u64,
    ) -> Self {
        let nominal = BufferLadder::latency_us(buffer_frames, sample_rate_hz);
        Self {
            seq,
            timestamp_ms,
            buffer_frames,
            dsp_exec_us,
            callback_interval_us: nominal,
            xrun: None,
            plugin_peak_us: dsp_exec_us / 3,
            os_wakeup_delay_us: 15,
            page_faults: 0,
            disk_wait_us: 0,
            usb_irq_delay_us: 10,
            cpu_freq_throttle_bps: 0,
            clock_drift_ppm: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterWindowMetrics {
    pub sample_count: usize,
    pub budget_us: u64,
    pub p50_exec_us: u64,
    pub p95_exec_us: u64,
    pub p99_exec_us: u64,
    pub max_exec_us: u64,
    pub mad_interval_us: u64,
    pub ewma_utilization_bps: u32,
    pub peak_utilization_bps: u32,
    pub xrun_count_in_window: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionEvidence {
    pub factor: AttributionFactor,
    pub score_bps: u32,
    pub confidence_bps: u32,
    pub remediation_hint_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionReport {
    pub primary_factor: AttributionFactor,
    pub total_severity_bps: u32,
    pub ranked_factors: Vec<AttributionEvidence>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryDirective {
    MaintainCurrent,
    EmitWarningOnly {
        reason_zh: String,
    },
    StepUpBuffer {
        from_frames: u32,
        to_frames: u32,
        handoff: HandoffPlan,
        reason_zh: String,
    },
    BeginStepDownProbe {
        from_frames: u32,
        probe_frames: u32,
        required_clean_callbacks: u64,
        handoff: HandoffPlan,
    },
    CommitStepDown {
        committed_frames: u32,
    },
    RollbackStepDown {
        from_frames: u32,
        restored_frames: u32,
        handoff: HandoffPlan,
        reason_zh: String,
    },
    EnterFaultFallback {
        safe_frames: u32,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateTransitionRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from_state: WatchdogHealthState,
    pub to_state: WatchdogHealthState,
    pub from_frames: u32,
    pub to_frames: u32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogTickOutcome {
    pub state: WatchdogHealthState,
    pub active_frames: u32,
    pub directive: RecoveryDirective,
    pub metrics: JitterWindowMetrics,
    pub attribution: Option<AttributionReport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointWatchdog {
    endpoint_id: DriverEndpointId,
    backend: DriverBackendKind,
    policy: WatchdogPolicy,
    state: WatchdogHealthState,
    current_frames: u32,
    last_stable_frames: u32,
    last_seq: Option<u64>,
    last_timestamp_ms: Option<u64>,
    state_entered_ms: u64,
    cooldown_until_ms: u64,
    flap_lockout_until_ms: u64,
    clean_callbacks_since_xrun: u64,
    probe_clean_callbacks: u64,
    total_callbacks: u64,
    total_xruns: u64,
    step_up_count: u64,
    step_down_count: u64,
    rollback_count: u64,
    ewma_utilization_bps: u32,
    xrun_counts_by_kind: BTreeMap<XRunKind, u64>,
    recent_xrun_timestamps_ms: VecDeque<u64>,
    recent_step_timestamps_ms: VecDeque<u64>,
    telemetry_window: VecDeque<CallbackTelemetry>,
    last_attribution: Option<AttributionReport>,
    transition_history: Vec<StateTransitionRecord>,
}

impl EndpointWatchdog {
    pub fn new(
        endpoint_id: DriverEndpointId,
        backend: DriverBackendKind,
        policy: WatchdogPolicy,
    ) -> Result<Self, WatchdogError> {
        policy.validate()?;
        if policy.initial_frames < backend.min_safe_frames() {
            return Err(WatchdogError::InvalidPolicyThreshold {
                field: "initial_frames",
                detail: format!(
                    "初始缓冲 {} 帧低于 {} 驱动安全下限 {} 帧",
                    policy.initial_frames,
                    backend.chinese_label(),
                    backend.min_safe_frames()
                ),
            });
        }
        let initial_frames = policy.initial_frames;
        Ok(Self {
            endpoint_id,
            backend,
            policy,
            state: WatchdogHealthState::Healthy,
            current_frames: initial_frames,
            last_stable_frames: initial_frames,
            last_seq: None,
            last_timestamp_ms: None,
            state_entered_ms: 0,
            cooldown_until_ms: 0,
            flap_lockout_until_ms: 0,
            clean_callbacks_since_xrun: 0,
            probe_clean_callbacks: 0,
            total_callbacks: 0,
            total_xruns: 0,
            step_up_count: 0,
            step_down_count: 0,
            rollback_count: 0,
            ewma_utilization_bps: 0,
            xrun_counts_by_kind: BTreeMap::new(),
            recent_xrun_timestamps_ms: VecDeque::new(),
            recent_step_timestamps_ms: VecDeque::new(),
            telemetry_window: VecDeque::new(),
            last_attribution: None,
            transition_history: Vec::new(),
        })
    }

    pub fn endpoint_id(&self) -> &DriverEndpointId {
        &self.endpoint_id
    }

    pub fn backend(&self) -> DriverBackendKind {
        self.backend
    }

    pub fn policy(&self) -> &WatchdogPolicy {
        &self.policy
    }

    pub fn state(&self) -> WatchdogHealthState {
        self.state
    }

    pub fn current_frames(&self) -> u32 {
        self.current_frames
    }

    pub fn last_stable_frames(&self) -> u32 {
        self.last_stable_frames
    }

    pub fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub fn total_xruns(&self) -> u64 {
        self.total_xruns
    }

    pub fn step_up_count(&self) -> u64 {
        self.step_up_count
    }

    pub fn step_down_count(&self) -> u64 {
        self.step_down_count
    }

    pub fn rollback_count(&self) -> u64 {
        self.rollback_count
    }

    pub fn xrun_counts_by_kind(&self) -> &BTreeMap<XRunKind, u64> {
        &self.xrun_counts_by_kind
    }

    pub fn last_attribution(&self) -> Option<&AttributionReport> {
        self.last_attribution.as_ref()
    }

    pub fn transition_history(&self) -> &[StateTransitionRecord] {
        &self.transition_history
    }

    pub fn is_flap_locked(&self, now_ms: u64) -> bool {
        now_ms < self.flap_lockout_until_ms
    }

    pub fn current_metrics(&self) -> JitterWindowMetrics {
        compute_jitter_metrics(
            &self.telemetry_window,
            self.current_frames,
            self.policy.sample_rate_hz,
            self.ewma_utilization_bps,
        )
    }

    pub fn ingest_callback(
        &mut self,
        sample: CallbackTelemetry,
    ) -> Result<WatchdogTickOutcome, WatchdogError> {
        if let Some(prev_seq) = self.last_seq {
            if sample.seq <= prev_seq {
                return Err(WatchdogError::NonMonotonicCallback {
                    previous_seq: prev_seq,
                    current_seq: sample.seq,
                });
            }
        }
        if let Some(prev_ms) = self.last_timestamp_ms {
            if sample.timestamp_ms < prev_ms {
                return Err(WatchdogError::NonMonotonicTimestamp {
                    previous_ms: prev_ms,
                    current_ms: sample.timestamp_ms,
                });
            }
        }
        if !self.policy.ladder.contains(sample.buffer_frames) {
            return Err(WatchdogError::UnsupportedBufferSize {
                frames: sample.buffer_frames,
            });
        }

        let budget_us = BufferLadder::latency_us(sample.buffer_frames, self.policy.sample_rate_hz);
        let util_bps = compute_utilization_bps(sample.dsp_exec_us, budget_us);
        if self.total_callbacks == 0 {
            self.ewma_utilization_bps = util_bps;
        } else {
            let weighted = (u64::from(self.ewma_utilization_bps) * 3 + u64::from(util_bps)) / 4;
            self.ewma_utilization_bps = weighted.min(20_000) as u32;
        }

        self.last_seq = Some(sample.seq);
        self.last_timestamp_ms = Some(sample.timestamp_ms);
        self.total_callbacks = self.total_callbacks.saturating_add(1);

        if self.telemetry_window.len() >= self.policy.jitter_window_size {
            self.telemetry_window.pop_front();
        }
        self.telemetry_window.push_back(sample.clone());

        let now_ms = sample.timestamp_ms;
        let burst_cutoff = now_ms.saturating_sub(self.policy.burst_window_ms);
        while let Some(&front) = self.recent_xrun_timestamps_ms.front() {
            if front < burst_cutoff {
                self.recent_xrun_timestamps_ms.pop_front();
            } else {
                break;
            }
        }

        let flap_cutoff = now_ms.saturating_sub(self.policy.flap_window_ms);
        while let Some(&front) = self.recent_step_timestamps_ms.front() {
            if front < flap_cutoff {
                self.recent_step_timestamps_ms.pop_front();
            } else {
                break;
            }
        }

        let effective_xrun = sample.xrun.or_else(|| {
            if budget_us > 0 && sample.dsp_exec_us > budget_us {
                Some(XRunKind::OutputUnderrun)
            } else {
                None
            }
        });

        let metrics = self.current_metrics();
        let should_attribute = effective_xrun.is_some()
            || util_bps >= self.policy.warning_utilization_bps
            || metrics.p99_exec_us
                >= (budget_us * u64::from(self.policy.warning_utilization_bps)) / 10_000;
        let attribution = if should_attribute {
            let report = build_attribution_report(&sample, &metrics, effective_xrun);
            self.last_attribution = Some(report.clone());
            Some(report)
        } else {
            None
        };

        let directive = if let Some(kind) = effective_xrun {
            self.handle_xrun_event(sample.seq, now_ms, kind, &attribution)
        } else {
            self.handle_clean_callback(sample.seq, now_ms, util_bps, &metrics, &attribution)
        };

        let updated_metrics = self.current_metrics();
        Ok(WatchdogTickOutcome {
            state: self.state,
            active_frames: self.current_frames,
            directive,
            metrics: updated_metrics,
            attribution,
        })
    }

    fn handle_xrun_event(
        &mut self,
        seq: u64,
        now_ms: u64,
        kind: XRunKind,
        attribution: &Option<AttributionReport>,
    ) -> RecoveryDirective {
        self.total_xruns = self.total_xruns.saturating_add(1);
        *self.xrun_counts_by_kind.entry(kind).or_insert(0) += 1;
        self.recent_xrun_timestamps_ms.push_back(now_ms);
        self.clean_callbacks_since_xrun = 0;

        let cause_label = match attribution {
            Some(r) => r.primary_factor.chinese_label(),
            None => "驱动环形缓冲余量不足",
        };

        if self.state == WatchdogHealthState::StepDownProbing {
            let from_frames = self.current_frames;
            let restored_frames = self.last_stable_frames.max(from_frames);
            self.current_frames = restored_frames;
            self.probe_clean_callbacks = 0;
            self.rollback_count = self.rollback_count.saturating_add(1);
            self.record_step_and_check_flap(now_ms);
            self.cooldown_until_ms = now_ms.saturating_add(self.policy.cooldown_after_step_up_ms);
            let reason_zh = format!(
                "降档试探期发生{}（主因：{}），立即回滚至 {} 帧",
                kind.chinese_label(),
                cause_label,
                restored_frames
            );
            self.transition_to(
                seq,
                now_ms,
                WatchdogHealthState::CooldownHold,
                from_frames,
                restored_frames,
                reason_zh.clone(),
            );
            let handoff = HandoffPlan::build(
                from_frames,
                restored_frames,
                self.policy.sample_rate_hz,
                self.backend,
                self.policy.prefer_shadow_swap,
                true,
            );
            return RecoveryDirective::RollbackStepDown {
                from_frames,
                restored_frames,
                handoff,
                reason_zh,
            };
        }

        let burst_count = self.recent_xrun_timestamps_ms.len() as u32;
        let severe = kind.severity_weight() >= 3;
        if burst_count >= self.policy.burst_xrun_threshold || severe {
            let jump = if burst_count >= self.policy.burst_xrun_threshold.saturating_mul(2)
                || kind == XRunKind::CallbackTimeout
            {
                2
            } else {
                1
            };
            let from_frames = self.current_frames;
            if let Some(to_frames) = self.policy.ladder.step_up(
                from_frames,
                jump,
                self.policy.sample_rate_hz,
                self.policy.max_allowed_latency_us,
            ) {
                self.ewma_utilization_bps = ((u64::from(self.ewma_utilization_bps)
                    * u64::from(from_frames))
                    / u64::from(to_frames.max(1)))
                .min(20_000) as u32;
                self.current_frames = to_frames;
                self.last_stable_frames = to_frames;
                self.step_up_count = self.step_up_count.saturating_add(1);
                self.record_step_and_check_flap(now_ms);
                self.cooldown_until_ms =
                    now_ms.saturating_add(self.policy.cooldown_after_step_up_ms);
                let reason_zh = format!(
                    "窗口内触发 {} 次欠载且类型为{}（主因：{}），缓冲从 {} 帧升档至 {} 帧",
                    burst_count,
                    kind.chinese_label(),
                    cause_label,
                    from_frames,
                    to_frames
                );
                self.transition_to(
                    seq,
                    now_ms,
                    WatchdogHealthState::EscalatingBuffer,
                    from_frames,
                    to_frames,
                    reason_zh.clone(),
                );
                self.transition_to(
                    seq,
                    now_ms,
                    WatchdogHealthState::CooldownHold,
                    to_frames,
                    to_frames,
                    "缓冲升档完成，进入冷却保持阶段".to_string(),
                );
                let handoff = HandoffPlan::build(
                    from_frames,
                    to_frames,
                    self.policy.sample_rate_hz,
                    self.backend,
                    self.policy.prefer_shadow_swap,
                    true,
                );
                return RecoveryDirective::StepUpBuffer {
                    from_frames,
                    to_frames,
                    handoff,
                    reason_zh,
                };
            }

            let reason_zh = format!(
                "缓冲已达上限 {} 帧仍持续发生{}（主因：{}），切入故障兜底保护",
                from_frames,
                kind.chinese_label(),
                cause_label
            );
            self.transition_to(
                seq,
                now_ms,
                WatchdogHealthState::FaultFallback,
                from_frames,
                from_frames,
                reason_zh.clone(),
            );
            return RecoveryDirective::EnterFaultFallback {
                safe_frames: from_frames,
                reason_zh,
            };
        }

        let reason_zh = format!(
            "检测到偶发{}（主因：{}），暂保持 {} 帧并持续监测",
            kind.chinese_label(),
            cause_label,
            self.current_frames
        );
        self.transition_to(
            seq,
            now_ms,
            WatchdogHealthState::XRunBurst,
            self.current_frames,
            self.current_frames,
            reason_zh.clone(),
        );
        RecoveryDirective::EmitWarningOnly { reason_zh }
    }

    fn handle_clean_callback(
        &mut self,
        seq: u64,
        now_ms: u64,
        util_bps: u32,
        metrics: &JitterWindowMetrics,
        attribution: &Option<AttributionReport>,
    ) -> RecoveryDirective {
        self.clean_callbacks_since_xrun = self.clean_callbacks_since_xrun.saturating_add(1);

        if self.state == WatchdogHealthState::StepDownProbing {
            if util_bps >= self.policy.critical_utilization_bps {
                let from_frames = self.current_frames;
                let restored_frames = self.last_stable_frames.max(from_frames);
                self.current_frames = restored_frames;
                self.probe_clean_callbacks = 0;
                self.rollback_count = self.rollback_count.saturating_add(1);
                self.record_step_and_check_flap(now_ms);
                self.cooldown_until_ms =
                    now_ms.saturating_add(self.policy.cooldown_after_step_up_ms);
                let reason_zh = format!(
                    "降档试探期负载逼近临界阈值（{} 基点），提前回滚至 {} 帧",
                    util_bps, restored_frames
                );
                self.transition_to(
                    seq,
                    now_ms,
                    WatchdogHealthState::CooldownHold,
                    from_frames,
                    restored_frames,
                    reason_zh.clone(),
                );
                let handoff = HandoffPlan::build(
                    from_frames,
                    restored_frames,
                    self.policy.sample_rate_hz,
                    self.backend,
                    self.policy.prefer_shadow_swap,
                    false,
                );
                return RecoveryDirective::RollbackStepDown {
                    from_frames,
                    restored_frames,
                    handoff,
                    reason_zh,
                };
            }

            self.probe_clean_callbacks = self.probe_clean_callbacks.saturating_add(1);
            if self.probe_clean_callbacks >= self.policy.probe_duration_callbacks {
                let committed = self.current_frames;
                self.last_stable_frames = committed;
                self.probe_clean_callbacks = 0;
                self.step_down_count = self.step_down_count.saturating_add(1);
                self.transition_to(
                    seq,
                    now_ms,
                    WatchdogHealthState::Healthy,
                    committed,
                    committed,
                    format!("降档试探全部通过，正式提交缓冲档位 {} 帧", committed),
                );
                return RecoveryDirective::CommitStepDown {
                    committed_frames: committed,
                };
            }
            return RecoveryDirective::MaintainCurrent;
        }

        if util_bps >= self.policy.warning_utilization_bps
            || metrics.ewma_utilization_bps >= self.policy.warning_utilization_bps
        {
            let cause_label = match attribution {
                Some(r) => r.primary_factor.chinese_label(),
                None => "音频图谱算力尖峰",
            };
            let reason_zh = format!(
                "实时负载升至 {} 基点（均值 {} 基点，主因：{}），触发抖动预警",
                util_bps, metrics.ewma_utilization_bps, cause_label
            );
            if self.state == WatchdogHealthState::Healthy
                || self.state == WatchdogHealthState::StabilizingProbe
            {
                self.transition_to(
                    seq,
                    now_ms,
                    WatchdogHealthState::JitterWarning,
                    self.current_frames,
                    self.current_frames,
                    reason_zh.clone(),
                );
            }
            return RecoveryDirective::EmitWarningOnly { reason_zh };
        }

        match self.state {
            WatchdogHealthState::CooldownHold => {
                if now_ms >= self.cooldown_until_ms {
                    self.transition_to(
                        seq,
                        now_ms,
                        WatchdogHealthState::StabilizingProbe,
                        self.current_frames,
                        self.current_frames,
                        "冷却计时结束，转入稳定观测期".to_string(),
                    );
                }
            }
            WatchdogHealthState::JitterWarning
            | WatchdogHealthState::XRunBurst
            | WatchdogHealthState::FaultFallback => {
                if self.clean_callbacks_since_xrun >= 8 {
                    let target_state = if self.current_frames > self.policy.initial_frames {
                        WatchdogHealthState::StabilizingProbe
                    } else {
                        WatchdogHealthState::Healthy
                    };
                    self.transition_to(
                        seq,
                        now_ms,
                        target_state,
                        self.current_frames,
                        self.current_frames,
                        "连续无欠载且负载回落，恢复常规监测状态".to_string(),
                    );
                }
            }
            WatchdogHealthState::StabilizingProbe => {
                let floor = self
                    .policy
                    .initial_frames
                    .max(self.backend.min_safe_frames());
                if !self.is_flap_locked(now_ms)
                    && self.clean_callbacks_since_xrun >= self.policy.clean_callbacks_before_probe
                {
                    if let Some(probe_frames) =
                        self.policy.ladder.step_down(self.current_frames, floor)
                    {
                        let from_frames = self.current_frames;
                        self.last_stable_frames = from_frames;
                        self.current_frames = probe_frames;
                        self.probe_clean_callbacks = 0;
                        self.record_step_and_check_flap(now_ms);
                        self.transition_to(
                            seq,
                            now_ms,
                            WatchdogHealthState::StepDownProbing,
                            from_frames,
                            probe_frames,
                            format!(
                                "连续 {} 次健康回调，开启从 {} 帧至 {} 帧的降档试探",
                                self.clean_callbacks_since_xrun, from_frames, probe_frames
                            ),
                        );
                        let handoff = HandoffPlan::build(
                            from_frames,
                            probe_frames,
                            self.policy.sample_rate_hz,
                            self.backend,
                            self.policy.prefer_shadow_swap,
                            false,
                        );
                        return RecoveryDirective::BeginStepDownProbe {
                            from_frames,
                            probe_frames,
                            required_clean_callbacks: self.policy.probe_duration_callbacks,
                            handoff,
                        };
                    } else {
                        self.transition_to(
                            seq,
                            now_ms,
                            WatchdogHealthState::Healthy,
                            self.current_frames,
                            self.current_frames,
                            "已回到目标低延迟档位，切换为健康稳定态".to_string(),
                        );
                    }
                }
            }
            WatchdogHealthState::Healthy
            | WatchdogHealthState::EscalatingBuffer
            | WatchdogHealthState::StepDownProbing => {}
        }

        RecoveryDirective::MaintainCurrent
    }

    fn record_step_and_check_flap(&mut self, now_ms: u64) {
        self.recent_step_timestamps_ms.push_back(now_ms);
        if self.recent_step_timestamps_ms.len() as u32 >= self.policy.max_flaps_per_window {
            self.flap_lockout_until_ms = now_ms.saturating_add(self.policy.flap_lockout_ms);
        }
    }

    fn transition_to(
        &mut self,
        seq: u64,
        timestamp_ms: u64,
        next_state: WatchdogHealthState,
        from_frames: u32,
        to_frames: u32,
        reason_zh: String,
    ) {
        let prev = self.state;
        self.state = next_state;
        self.state_entered_ms = timestamp_ms;
        if self.transition_history.len() >= MAX_TRANSITION_HISTORY {
            self.transition_history.remove(0);
        }
        self.transition_history.push(StateTransitionRecord {
            seq,
            timestamp_ms,
            from_state: prev,
            to_state: next_state,
            from_frames,
            to_frames,
            reason_zh,
        });
    }

    pub fn audit_invariants(&self) -> Result<(), WatchdogError> {
        self.policy.validate()?;
        if !self.policy.ladder.contains(self.current_frames) {
            return Err(WatchdogError::InvariantViolation {
                code: "INV_CURRENT_FRAMES",
                detail: format!("当前缓冲 {} 帧不在合法阶梯内", self.current_frames),
            });
        }
        if !self.policy.ladder.contains(self.last_stable_frames) {
            return Err(WatchdogError::InvariantViolation {
                code: "INV_STABLE_FRAMES",
                detail: format!("历史稳定缓冲 {} 帧不在合法阶梯内", self.last_stable_frames),
            });
        }
        if self.current_frames < self.backend.min_safe_frames() {
            return Err(WatchdogError::InvariantViolation {
                code: "INV_BACKEND_FLOOR",
                detail: format!(
                    "当前缓冲 {} 帧低于后端安全下限 {} 帧",
                    self.current_frames,
                    self.backend.min_safe_frames()
                ),
            });
        }
        let summed_xruns: u64 = self.xrun_counts_by_kind.values().copied().sum();
        if summed_xruns != self.total_xruns {
            return Err(WatchdogError::InvariantViolation {
                code: "INV_XRUN_SUM",
                detail: format!(
                    "分类型欠载累计 {} 与总欠载计数 {} 不一致",
                    summed_xruns, self.total_xruns
                ),
            });
        }
        if self.telemetry_window.len() > self.policy.jitter_window_size {
            return Err(WatchdogError::InvariantViolation {
                code: "INV_WINDOW_BOUND",
                detail: "遥测滑动窗口超出策略上限".to_string(),
            });
        }
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_mix_str(&mut hash, self.endpoint_id.as_str());
        fnv1a_mix_str(&mut hash, self.backend.as_str());
        fnv1a_mix_str(&mut hash, &self.policy.profile_name);
        fnv1a_mix_str(&mut hash, self.state.as_str());
        fnv1a_mix_u64(&mut hash, u64::from(self.policy.sample_rate_hz));
        fnv1a_mix_u64(&mut hash, u64::from(self.current_frames));
        fnv1a_mix_u64(&mut hash, u64::from(self.last_stable_frames));
        fnv1a_mix_u64(&mut hash, self.total_callbacks);
        fnv1a_mix_u64(&mut hash, self.total_xruns);
        fnv1a_mix_u64(&mut hash, self.step_up_count);
        fnv1a_mix_u64(&mut hash, self.step_down_count);
        fnv1a_mix_u64(&mut hash, self.rollback_count);
        fnv1a_mix_u64(&mut hash, u64::from(self.ewma_utilization_bps));
        for (kind, count) in &self.xrun_counts_by_kind {
            fnv1a_mix_str(&mut hash, kind.as_str());
            fnv1a_mix_u64(&mut hash, *count);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XRunWatchdogCoordinator {
    endpoints: BTreeMap<DriverEndpointId, EndpointWatchdog>,
}

impl XRunWatchdogCoordinator {
    pub fn new() -> Self {
        Self {
            endpoints: BTreeMap::new(),
        }
    }

    pub fn register_endpoint(
        &mut self,
        endpoint_id: DriverEndpointId,
        backend: DriverBackendKind,
        policy: WatchdogPolicy,
    ) -> Result<(), WatchdogError> {
        if self.endpoints.contains_key(&endpoint_id) {
            return Err(WatchdogError::DuplicateEndpoint {
                endpoint_id: endpoint_id.as_str().to_string(),
            });
        }
        let watchdog = EndpointWatchdog::new(endpoint_id.clone(), backend, policy)?;
        self.endpoints.insert(endpoint_id, watchdog);
        Ok(())
    }

    pub fn unregister_endpoint(
        &mut self,
        endpoint_id: &DriverEndpointId,
    ) -> Result<EndpointWatchdog, WatchdogError> {
        self.endpoints
            .remove(endpoint_id)
            .ok_or_else(|| WatchdogError::UnknownEndpoint {
                endpoint_id: endpoint_id.as_str().to_string(),
            })
    }

    pub fn get_endpoint(&self, endpoint_id: &DriverEndpointId) -> Option<&EndpointWatchdog> {
        self.endpoints.get(endpoint_id)
    }

    pub fn endpoint_ids(&self) -> BTreeSet<DriverEndpointId> {
        self.endpoints.keys().cloned().collect()
    }

    pub fn ingest_for_endpoint(
        &mut self,
        endpoint_id: &DriverEndpointId,
        sample: CallbackTelemetry,
    ) -> Result<WatchdogTickOutcome, WatchdogError> {
        let watchdog =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| WatchdogError::UnknownEndpoint {
                    endpoint_id: endpoint_id.as_str().to_string(),
                })?;
        watchdog.ingest_callback(sample)
    }

    pub fn audit_all_invariants(&self) -> Result<(), WatchdogError> {
        for watchdog in self.endpoints.values() {
            watchdog.audit_invariants()?;
        }
        Ok(())
    }

    pub fn deterministic_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_mix_u64(&mut hash, self.endpoints.len() as u64);
        for watchdog in self.endpoints.values() {
            fnv1a_mix_u64(&mut hash, watchdog.fingerprint_fnv1a64());
        }
        hash
    }

    pub fn render_chinese_health_summary(&self) -> String {
        if self.endpoints.is_empty() {
            return "当前未注册任何音频驱动看门狗端点".to_string();
        }
        let mut lines = Vec::new();
        for (id, wd) in &self.endpoints {
            let latency_us = BufferLadder::latency_us(wd.current_frames, wd.policy.sample_rate_hz);
            let cause = match &wd.last_attribution {
                Some(a) => a.primary_factor.chinese_label(),
                None => "无异常归因",
            };
            lines.push(format!(
                "端点 {} [{}]：状态={}，缓冲={}帧（{}微秒），回调={}，欠载={}，升档={}，降档={}，回滚={}，最近归因={}",
                id.as_str(),
                wd.backend.chinese_label(),
                wd.state.chinese_label(),
                wd.current_frames,
                latency_us,
                wd.total_callbacks,
                wd.total_xruns,
                wd.step_up_count,
                wd.step_down_count,
                wd.rollback_count,
                cause
            ));
        }
        lines.join("\n")
    }

    pub fn encode_snapshot(&self) -> String {
        let mut body = String::new();
        body.push_str(SNAPSHOT_HEADER);
        body.push('\n');
        body.push_str(&format!("ENDPOINTS={}\n", self.endpoints.len()));
        for (id, wd) in &self.endpoints {
            let steps_csv = wd
                .policy
                .ladder
                .steps()
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let xruns_csv = wd
                .xrun_counts_by_kind
                .iter()
                .map(|(k, v)| format!("{}:{}", k.as_str(), v))
                .collect::<Vec<_>>()
                .join(",");
            let line = format!(
                "EP|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                id.as_str(),
                wd.backend.as_str(),
                wd.policy.profile_name,
                wd.policy.sample_rate_hz,
                steps_csv,
                wd.policy.initial_frames,
                wd.policy.max_allowed_latency_us,
                wd.policy.jitter_window_size,
                wd.policy.warning_utilization_bps,
                wd.policy.critical_utilization_bps,
                wd.policy.burst_xrun_threshold,
                wd.policy.burst_window_ms,
                wd.policy.cooldown_after_step_up_ms,
                wd.policy.clean_callbacks_before_probe,
                wd.policy.probe_duration_callbacks,
                wd.policy.max_flaps_per_window,
                wd.policy.flap_window_ms,
                wd.policy.flap_lockout_ms,
                u8::from(wd.policy.prefer_shadow_swap),
                wd.state.as_str(),
                wd.current_frames,
                wd.last_stable_frames,
                wd.total_callbacks,
                wd.total_xruns,
                wd.step_up_count,
                wd.step_down_count,
                format!(
                    "{}|{}|{}",
                    wd.rollback_count, wd.ewma_utilization_bps, xruns_csv
                )
            );
            body.push_str(&line);
        }
        let checksum = fnv1a_bytes(body.as_bytes());
        body.push_str(&format!("CHECKSUM={:016x}\n", checksum));
        body
    }

    pub fn decode_snapshot(input: &str) -> Result<Self, WatchdogError> {
        let lines: Vec<&str> = input.lines().collect();
        if lines.len() < 3 {
            return Err(WatchdogError::SnapshotFormatError {
                line: 1,
                detail: "快照内容不完整，缺少头部或校验行".to_string(),
            });
        }
        if lines[0] != SNAPSHOT_HEADER {
            return Err(WatchdogError::SnapshotFormatError {
                line: 1,
                detail: format!("未知快照版本头：{}", lines[0]),
            });
        }
        let last_idx = lines.len() - 1;
        let checksum_line = lines[last_idx];
        let declared_hex = checksum_line.strip_prefix("CHECKSUM=").ok_or_else(|| {
            WatchdogError::SnapshotFormatError {
                line: last_idx + 1,
                detail: "末尾缺少 CHECKSUM 校验行".to_string(),
            }
        })?;
        let declared_checksum = u64::from_str_radix(declared_hex, 16).map_err(|_| {
            WatchdogError::SnapshotFormatError {
                line: last_idx + 1,
                detail: "校验和十六进制格式非法".to_string(),
            }
        })?;

        let mut body = String::new();
        for line in &lines[..last_idx] {
            body.push_str(line);
            body.push('\n');
        }
        let actual_checksum = fnv1a_bytes(body.as_bytes());
        if actual_checksum != declared_checksum {
            return Err(WatchdogError::SnapshotChecksumMismatch {
                declared: declared_checksum,
                actual: actual_checksum,
            });
        }

        let count_str = lines[1].strip_prefix("ENDPOINTS=").ok_or_else(|| {
            WatchdogError::SnapshotFormatError {
                line: 2,
                detail: "缺少 ENDPOINTS 计数声明".to_string(),
            }
        })?;
        let declared_count: usize =
            count_str
                .parse()
                .map_err(|_| WatchdogError::SnapshotFormatError {
                    line: 2,
                    detail: "ENDPOINTS 计数格式非法".to_string(),
                })?;

        let mut coordinator = Self::new();
        for (offset, &raw_line) in lines[2..last_idx].iter().enumerate() {
            let line_no = offset + 3;
            let parts: Vec<&str> = raw_line.split('|').collect();
            if parts.len() != 30 || parts[0] != "EP" {
                return Err(WatchdogError::SnapshotFormatError {
                    line: line_no,
                    detail: format!("端点记录字段数量异常：实际为 {}", parts.len()),
                });
            }
            let endpoint_id = DriverEndpointId::new(parts[1])?;
            let backend = DriverBackendKind::from_str_tag(parts[2]).ok_or_else(|| {
                WatchdogError::SnapshotFormatError {
                    line: line_no,
                    detail: format!("未知驱动后端类型：{}", parts[2]),
                }
            })?;
            let steps: Result<Vec<u32>, _> = parts[5]
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<u32>())
                .collect();
            let steps = steps.map_err(|_| WatchdogError::SnapshotFormatError {
                line: line_no,
                detail: "缓冲阶梯数字解析失败".to_string(),
            })?;
            let ladder = BufferLadder::new(steps)?;
            let policy = WatchdogPolicy {
                profile_name: parts[3].to_string(),
                sample_rate_hz: parse_u32_field(parts[4], line_no, "sample_rate_hz")?,
                ladder,
                initial_frames: parse_u32_field(parts[6], line_no, "initial_frames")?,
                max_allowed_latency_us: parse_u64_field(
                    parts[7],
                    line_no,
                    "max_allowed_latency_us",
                )?,
                jitter_window_size: parse_usize_field(parts[8], line_no, "jitter_window_size")?,
                warning_utilization_bps: parse_u32_field(
                    parts[9],
                    line_no,
                    "warning_utilization_bps",
                )?,
                critical_utilization_bps: parse_u32_field(
                    parts[10],
                    line_no,
                    "critical_utilization_bps",
                )?,
                burst_xrun_threshold: parse_u32_field(parts[11], line_no, "burst_xrun_threshold")?,
                burst_window_ms: parse_u64_field(parts[12], line_no, "burst_window_ms")?,
                cooldown_after_step_up_ms: parse_u64_field(
                    parts[13],
                    line_no,
                    "cooldown_after_step_up_ms",
                )?,
                clean_callbacks_before_probe: parse_u64_field(
                    parts[14],
                    line_no,
                    "clean_callbacks_before_probe",
                )?,
                probe_duration_callbacks: parse_u64_field(
                    parts[15],
                    line_no,
                    "probe_duration_callbacks",
                )?,
                max_flaps_per_window: parse_u32_field(parts[16], line_no, "max_flaps_per_window")?,
                flap_window_ms: parse_u64_field(parts[17], line_no, "flap_window_ms")?,
                flap_lockout_ms: parse_u64_field(parts[18], line_no, "flap_lockout_ms")?,
                prefer_shadow_swap: parse_u32_field(parts[19], line_no, "prefer_shadow_swap")? != 0,
            };

            let mut wd = EndpointWatchdog::new(endpoint_id.clone(), backend, policy)?;
            wd.state = WatchdogHealthState::from_str_tag(parts[20]).ok_or_else(|| {
                WatchdogError::SnapshotFormatError {
                    line: line_no,
                    detail: format!("未知看门狗健康状态：{}", parts[20]),
                }
            })?;
            wd.current_frames = parse_u32_field(parts[21], line_no, "current_frames")?;
            wd.last_stable_frames = parse_u32_field(parts[22], line_no, "last_stable_frames")?;
            wd.total_callbacks = parse_u64_field(parts[23], line_no, "total_callbacks")?;
            wd.total_xruns = parse_u64_field(parts[24], line_no, "total_xruns")?;
            wd.step_up_count = parse_u64_field(parts[25], line_no, "step_up_count")?;
            wd.step_down_count = parse_u64_field(parts[26], line_no, "step_down_count")?;
            wd.rollback_count = parse_u64_field(parts[27], line_no, "rollback_count")?;
            wd.ewma_utilization_bps = parse_u32_field(parts[28], line_no, "ewma_utilization_bps")?;

            if !parts[29].is_empty() {
                for entry in parts[29].split(',') {
                    let mut kv = entry.split(':');
                    let k_str = match kv.next() {
                        Some(s) => s,
                        None => "",
                    };
                    let v_str = match kv.next() {
                        Some(s) => s,
                        None => "",
                    };
                    let kind = XRunKind::from_str_tag(k_str).ok_or_else(|| {
                        WatchdogError::SnapshotFormatError {
                            line: line_no,
                            detail: format!("未知欠载统计类型：{}", k_str),
                        }
                    })?;
                    let cnt = parse_u64_field(v_str, line_no, "xrun_kind_count")?;
                    wd.xrun_counts_by_kind.insert(kind, cnt);
                }
            }
            wd.audit_invariants()?;
            if coordinator.endpoints.contains_key(&endpoint_id) {
                return Err(WatchdogError::DuplicateEndpoint {
                    endpoint_id: endpoint_id.as_str().to_string(),
                });
            }
            coordinator.endpoints.insert(endpoint_id, wd);
        }

        if coordinator.endpoints.len() != declared_count {
            return Err(WatchdogError::SnapshotFormatError {
                line: 2,
                detail: format!(
                    "声明端点数量 {} 与实际解析数量 {} 不一致",
                    declared_count,
                    coordinator.endpoints.len()
                ),
            });
        }
        Ok(coordinator)
    }
}

fn parse_u32_field(raw: &str, line: usize, name: &str) -> Result<u32, WatchdogError> {
    raw.parse::<u32>()
        .map_err(|_| WatchdogError::SnapshotFormatError {
            line,
            detail: format!("字段 {} 整数解析失败：{}", name, raw),
        })
}

fn parse_u64_field(raw: &str, line: usize, name: &str) -> Result<u64, WatchdogError> {
    raw.parse::<u64>()
        .map_err(|_| WatchdogError::SnapshotFormatError {
            line,
            detail: format!("字段 {} 长整数解析失败：{}", name, raw),
        })
}

fn parse_usize_field(raw: &str, line: usize, name: &str) -> Result<usize, WatchdogError> {
    raw.parse::<usize>()
        .map_err(|_| WatchdogError::SnapshotFormatError {
            line,
            detail: format!("字段 {} 尺寸值解析失败：{}", name, raw),
        })
}

pub fn compute_utilization_bps(exec_us: u64, budget_us: u64) -> u32 {
    if budget_us == 0 {
        return 10_000;
    }
    let scaled = exec_us.saturating_mul(10_000) / budget_us;
    scaled.min(20_000) as u32
}

fn percentile_sorted(sorted: &[u64], num: usize, den: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let last = sorted.len() - 1;
    let idx = (last.saturating_mul(num) + den / 2) / den;
    sorted[idx.min(last)]
}

fn compute_jitter_metrics(
    window: &VecDeque<CallbackTelemetry>,
    current_frames: u32,
    sample_rate_hz: u32,
    ewma_utilization_bps: u32,
) -> JitterWindowMetrics {
    let budget_us = BufferLadder::latency_us(current_frames, sample_rate_hz);
    if window.is_empty() {
        return JitterWindowMetrics {
            sample_count: 0,
            budget_us,
            p50_exec_us: 0,
            p95_exec_us: 0,
            p99_exec_us: 0,
            max_exec_us: 0,
            mad_interval_us: 0,
            ewma_utilization_bps,
            peak_utilization_bps: 0,
            xrun_count_in_window: 0,
        };
    }

    let mut execs: Vec<u64> = window.iter().map(|s| s.dsp_exec_us).collect();
    execs.sort_unstable();
    let p50_exec_us = percentile_sorted(&execs, 50, 100);
    let p95_exec_us = percentile_sorted(&execs, 95, 100);
    let p99_exec_us = percentile_sorted(&execs, 99, 100);
    let max_exec_us = match execs.last() {
        Some(&v) => v,
        None => 0,
    };

    let mut intervals: Vec<u64> = window.iter().map(|s| s.callback_interval_us).collect();
    intervals.sort_unstable();
    let median_interval = percentile_sorted(&intervals, 50, 100);
    let mut abs_devs: Vec<u64> = intervals
        .iter()
        .map(|&v| v.abs_diff(median_interval))
        .collect();
    abs_devs.sort_unstable();
    let mad_interval_us = percentile_sorted(&abs_devs, 50, 100);

    let peak_utilization_bps = compute_utilization_bps(max_exec_us, budget_us);
    let xrun_count_in_window = window.iter().filter(|s| s.xrun.is_some()).count() as u32;

    JitterWindowMetrics {
        sample_count: window.len(),
        budget_us,
        p50_exec_us,
        p95_exec_us,
        p99_exec_us,
        max_exec_us,
        mad_interval_us,
        ewma_utilization_bps,
        peak_utilization_bps,
        xrun_count_in_window,
    }
}

pub fn build_attribution_report(
    sample: &CallbackTelemetry,
    metrics: &JitterWindowMetrics,
    xrun: Option<XRunKind>,
) -> AttributionReport {
    let budget = metrics.budget_us.max(1);
    let mut scores: BTreeMap<AttributionFactor, u32> = BTreeMap::new();

    if sample.dsp_exec_us > 0 {
        let ratio = compute_utilization_bps(sample.dsp_exec_us, budget);
        if ratio >= 6_000 {
            scores.insert(AttributionFactor::DspGraphSpike, ratio.min(10_000));
        }
    }

    if sample.plugin_peak_us > 0 {
        let plugin_share = compute_utilization_bps(sample.plugin_peak_us, budget);
        if sample.plugin_peak_us.saturating_mul(100) >= sample.dsp_exec_us.saturating_mul(55)
            && plugin_share >= 4_000
        {
            let boosted = plugin_share.saturating_add(1_500).min(10_000);
            scores.insert(AttributionFactor::PluginLoadAnomaly, boosted);
        }
    }

    if sample.os_wakeup_delay_us > 0 {
        let wake_bps = compute_utilization_bps(sample.os_wakeup_delay_us, budget);
        if wake_bps >= 1_200 {
            let scaled = wake_bps.saturating_mul(2).min(10_000);
            scores.insert(AttributionFactor::OsSchedulerPreemption, scaled);
        }
    }

    if sample.page_faults > 0 {
        let pf_score = sample.page_faults.saturating_mul(1_800).min(10_000);
        scores.insert(AttributionFactor::PageFaultOrAlloc, pf_score);
    }

    if sample.disk_wait_us > 0 {
        let disk_bps = compute_utilization_bps(sample.disk_wait_us, budget);
        if disk_bps >= 1_500 {
            let scaled = disk_bps.saturating_mul(2).min(10_000);
            scores.insert(AttributionFactor::DiskStreamStarvation, scaled);
        }
    }

    if sample.usb_irq_delay_us > 0 {
        let usb_bps = compute_utilization_bps(sample.usb_irq_delay_us, budget);
        if usb_bps >= 1_200 {
            let scaled = usb_bps.saturating_mul(2).min(10_000);
            scores.insert(AttributionFactor::UsbIrqContention, scaled);
        }
    }

    if sample.cpu_freq_throttle_bps >= 1_500 {
        let scaled = sample
            .cpu_freq_throttle_bps
            .saturating_add(1_500)
            .min(10_000);
        scores.insert(AttributionFactor::ThermalThrottling, scaled);
    }

    let abs_drift = sample.clock_drift_ppm.unsigned_abs();
    if abs_drift >= 50 || xrun == Some(XRunKind::ClockDiscontinuity) {
        let drift_score = if xrun == Some(XRunKind::ClockDiscontinuity) {
            9_500
        } else {
            abs_drift.saturating_mul(30).min(10_000)
        };
        scores.insert(AttributionFactor::ClockDriftMismatch, drift_score);
    }

    if scores.is_empty() {
        let fallback_score = if xrun.is_some() { 6_500 } else { 3_000 };
        scores.insert(AttributionFactor::DriverBufferStarvation, fallback_score);
    }

    let total_score: u64 = scores.values().map(|&v| u64::from(v)).sum::<u64>().max(1);
    let mut ranked: Vec<AttributionEvidence> = scores
        .into_iter()
        .map(|(factor, score_bps)| {
            let confidence_bps = ((u64::from(score_bps) * 10_000) / total_score).min(10_000) as u32;
            AttributionEvidence {
                factor,
                score_bps,
                confidence_bps,
                remediation_hint_zh: factor.remediation_hint_zh(),
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.score_bps
            .cmp(&a.score_bps)
            .then_with(|| a.factor.cmp(&b.factor))
    });

    let primary = match ranked.first() {
        Some(e) => e.factor,
        None => AttributionFactor::DriverBufferStarvation,
    };
    let top_score = match ranked.first() {
        Some(e) => e.score_bps,
        None => 0,
    };
    let xrun_desc = match xrun {
        Some(k) => k.chinese_label(),
        None => "高抖动负载",
    };
    let summary_zh = format!(
        "本次{}主因归类为{}（严重度 {} 基点），{}",
        xrun_desc,
        primary.chinese_label(),
        top_score,
        primary.remediation_hint_zh()
    );

    AttributionReport {
        primary_factor: primary,
        total_severity_bps: top_score,
        ranked_factors: ranked,
        summary_zh,
    }
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_mix_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_mix_str(hash: &mut u64, text: &str) {
    for &b in text.as_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}
