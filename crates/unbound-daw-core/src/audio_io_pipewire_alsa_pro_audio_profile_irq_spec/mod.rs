use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const STANDARD_RATES_HZ: [u32; 8] = [
    44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
];
const MIN_ALLOWED_QUANTUM: u32 = 16;
const MAX_ALLOWED_QUANTUM: u32 = 8_192;
const MAX_ALLOWED_PERIODS: u32 = 16;
const MAX_ALLOWED_HEADROOM_US: u32 = 20_000;
const MAX_ALLOWED_CHANNELS: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PipeWireCardProfile {
    ProAudio,
    DuplexStereo,
    AnalogOutputOnly,
    Off,
}

impl PipeWireCardProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProAudio => "pro-audio",
            Self::DuplexStereo => "output:analog-stereo+input:analog-stereo",
            Self::AnalogOutputOnly => "output:analog-stereo",
            Self::Off => "off",
        }
    }

    pub fn is_pro_audio(self) -> bool {
        matches!(self, Self::ProAudio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaSampleFormat {
    S32Le,
    S24_3Le,
    S24Le,
    S16Le,
    F32Le,
}

impl AlsaSampleFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::S32Le => "S32LE",
            Self::S24_3Le => "S24_3LE",
            Self::S24Le => "S24LE",
            Self::S16Le => "S16LE",
            Self::F32Le => "F32LE",
        }
    }

    pub fn bit_depth(self) -> u8 {
        match self {
            Self::S32Le | Self::F32Le => 32,
            Self::S24_3Le | Self::S24Le => 24,
            Self::S16Le => 16,
        }
    }

    pub fn bytes_per_sample(self) -> u8 {
        match self {
            Self::S32Le | Self::F32Le | Self::S24Le => 4,
            Self::S24_3Le => 3,
            Self::S16Le => 2,
        }
    }

    pub fn is_lossless_24bit_or_higher(self) -> bool {
        self.bit_depth() >= 24
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResampleQualityMode {
    Disabled,
    Linear,
    SincFast,
    SincHigh,
}

impl ResampleQualityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Linear => "linear",
            Self::SincFast => "sinc-fast",
            Self::SincHigh => "sinc-high",
        }
    }

    pub fn is_disabled(self) -> bool {
        matches!(self, Self::Disabled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSyncSource {
    HardwareDac,
    WordClock,
    PtpNetwork,
    InternalSoftware,
}

impl ClockSyncSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HardwareDac => "hardware-dac",
            Self::WordClock => "word-clock",
            Self::PtpNetwork => "ptp-network",
            Self::InternalSoftware => "internal-software",
        }
    }

    pub fn is_hardware_locked(self) -> bool {
        !matches!(self, Self::InternalSoftware)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IrqBatchMode {
    Disabled,
    Adaptive,
    FixedMultiplier,
}

impl IrqBatchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Adaptive => "adaptive",
            Self::FixedMultiplier => "fixed-multiplier",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyNodeName,
    InvalidSampleRate(u32),
    UnsupportedAllowedRate(u32),
    QuantumOutOfRange {
        quantum: u32,
        min: u32,
        max: u32,
    },
    NonPowerOfTwoQuantum(u32),
    InvalidQuantumBounds {
        min: u32,
        max: u32,
    },
    InvalidIrqBatchFrames {
        batch_frames: u32,
        quantum: u32,
    },
    InvalidPeriodCount(u32),
    NonProAudioProfile(PipeWireCardProfile),
    ResamplingForbidden {
        requested_rate: u32,
        hardware_rate: u32,
    },
    ClockRateMismatch {
        node_rate: u32,
        graph_rate: u32,
    },
    InvalidHeadroomUs(u32),
    DuplicateNodeName(String),
    DuplicateDeviceChannel {
        node_name: String,
        channel_index: u32,
    },
    NodeNotFound(String),
    InvalidChannelCount(u32),
    InvalidLatencyBudgetUs {
        actual_us: u64,
        budget_us: u64,
    },
    ZeroActiveNodes,
    InvalidBatchMultiplier {
        batch_frames: u32,
        quantum: u32,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeName => write!(f, "节点名称不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "不支持的采样率: {rate} Hz"),
            Self::UnsupportedAllowedRate(rate) => write!(f, "允许采样率集合未包含: {rate} Hz"),
            Self::QuantumOutOfRange { quantum, min, max } => {
                write!(f, "量子帧数 {quantum} 超出允许范围 [{min}, {max}]")
            }
            Self::NonPowerOfTwoQuantum(quantum) => {
                write!(f, "量子帧数 {quantum} 必须为 2 的幂次")
            }
            Self::InvalidQuantumBounds { min, max } => {
                write!(f, "量子帧数边界无效: min={min}, max={max}")
            }
            Self::InvalidIrqBatchFrames {
                batch_frames,
                quantum,
            } => {
                write!(
                    f,
                    "中断批处理帧数 {batch_frames} 无效（当前量子帧数 {quantum}）"
                )
            }
            Self::InvalidPeriodCount(periods) => {
                write!(
                    f,
                    "硬件缓冲周期数 {periods} 必须在 2 到 {MAX_ALLOWED_PERIODS} 之间"
                )
            }
            Self::NonProAudioProfile(profile) => {
                write!(
                    f,
                    "当前声卡配置文件 {} 不是 Pro-Audio 模式",
                    profile.as_str()
                )
            }
            Self::ResamplingForbidden {
                requested_rate,
                hardware_rate,
            } => {
                write!(
                    f,
                    "无重采样直通规范禁止隐式重采样: 请求 {requested_rate} Hz，硬件 {hardware_rate} Hz"
                )
            }
            Self::ClockRateMismatch {
                node_rate,
                graph_rate,
            } => {
                write!(
                    f,
                    "节点采样率 {node_rate} Hz 与图主时钟 {graph_rate} Hz 不一致"
                )
            }
            Self::InvalidHeadroomUs(headroom_us) => {
                write!(
                    f,
                    "中断余量 {headroom_us} 微秒超出上限 {MAX_ALLOWED_HEADROOM_US} 微秒"
                )
            }
            Self::DuplicateNodeName(name) => write!(f, "节点名称重复: {name}"),
            Self::DuplicateDeviceChannel {
                node_name,
                channel_index,
            } => {
                write!(f, "节点 {node_name} 存在重复通道索引: {channel_index}")
            }
            Self::NodeNotFound(name) => write!(f, "未找到指定节点: {name}"),
            Self::InvalidChannelCount(count) => {
                write!(
                    f,
                    "通道数量 {count} 必须在 1 到 {MAX_ALLOWED_CHANNELS} 之间"
                )
            }
            Self::InvalidLatencyBudgetUs {
                actual_us,
                budget_us,
            } => {
                write!(f, "往返延迟 {actual_us} 微秒超出预算 {budget_us} 微秒")
            }
            Self::ZeroActiveNodes => write!(f, "音频图中至少需要一个活动节点"),
            Self::InvalidBatchMultiplier {
                batch_frames,
                quantum,
            } => {
                write!(
                    f,
                    "固定倍率中断批处理帧数 {batch_frames} 必须为量子帧数 {quantum} 的正整数倍"
                )
            }
        }
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProAudioClockConfig {
    pub default_rate_hz: u32,
    pub allowed_rates_hz: BTreeSet<u32>,
    pub default_quantum: u32,
    pub min_quantum: u32,
    pub max_quantum: u32,
    pub force_quantum: Option<u32>,
    pub sync_source: ClockSyncSource,
}

impl ProAudioClockConfig {
    pub fn default_studio_48k() -> Self {
        let mut allowed_rates_hz = BTreeSet::new();
        allowed_rates_hz.insert(44_100);
        allowed_rates_hz.insert(48_000);
        allowed_rates_hz.insert(88_200);
        allowed_rates_hz.insert(96_000);
        Self {
            default_rate_hz: 48_000,
            allowed_rates_hz,
            default_quantum: 64,
            min_quantum: 32,
            max_quantum: 1_024,
            force_quantum: Some(64),
            sync_source: ClockSyncSource::HardwareDac,
        }
    }

    pub fn supports_rate(&self, rate_hz: u32) -> bool {
        self.allowed_rates_hz.contains(&rate_hz)
    }

    pub fn effective_quantum(&self) -> u32 {
        match self.force_quantum {
            Some(q) => q,
            None => self.default_quantum,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !is_standard_rate(self.default_rate_hz) {
            return Err(SpecError::InvalidSampleRate(self.default_rate_hz));
        }
        for &rate in &self.allowed_rates_hz {
            if !is_standard_rate(rate) {
                return Err(SpecError::InvalidSampleRate(rate));
            }
        }
        if !self.allowed_rates_hz.contains(&self.default_rate_hz) {
            return Err(SpecError::UnsupportedAllowedRate(self.default_rate_hz));
        }
        if self.min_quantum < MIN_ALLOWED_QUANTUM
            || self.max_quantum > MAX_ALLOWED_QUANTUM
            || self.min_quantum > self.max_quantum
        {
            return Err(SpecError::InvalidQuantumBounds {
                min: self.min_quantum,
                max: self.max_quantum,
            });
        }
        validate_quantum(self.default_quantum, self.min_quantum, self.max_quantum)?;
        if let Some(forced) = self.force_quantum {
            validate_quantum(forced, self.min_quantum, self.max_quantum)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrqBatchPolicy {
    pub mode: IrqBatchMode,
    pub batch_frames: u32,
    pub period_count: u32,
    pub headroom_us: u32,
    pub disable_mmap: bool,
    pub tsched_disabled: bool,
    pub max_wakeup_jitter_us: u32,
}

impl IrqBatchPolicy {
    pub fn default_low_latency(quantum: u32) -> Self {
        Self {
            mode: IrqBatchMode::FixedMultiplier,
            batch_frames: quantum,
            period_count: 3,
            headroom_us: 256,
            disable_mmap: false,
            tsched_disabled: true,
            max_wakeup_jitter_us: 150,
        }
    }

    pub fn effective_batch_frames(&self, quantum: u32) -> u32 {
        match self.mode {
            IrqBatchMode::Disabled => quantum,
            IrqBatchMode::Adaptive | IrqBatchMode::FixedMultiplier => self.batch_frames,
        }
    }

    pub fn hardware_buffer_frames(&self, quantum: u32) -> u32 {
        let base = self.effective_batch_frames(quantum);
        base.saturating_mul(self.period_count)
    }

    pub fn wakeup_interval_us(&self, quantum: u32, sample_rate_hz: u32) -> u64 {
        if sample_rate_hz == 0 {
            return 0;
        }
        let frames = u64::from(self.effective_batch_frames(quantum));
        frames.saturating_mul(1_000_000) / u64::from(sample_rate_hz)
    }

    pub fn wakeup_rate_hz(&self, quantum: u32, sample_rate_hz: u32) -> f64 {
        let frames = self.effective_batch_frames(quantum);
        if frames == 0 || sample_rate_hz == 0 {
            return 0.0;
        }
        f64::from(sample_rate_hz) / f64::from(frames)
    }

    pub fn validate(&self, quantum: u32) -> Result<(), SpecError> {
        if self.period_count < 2 || self.period_count > MAX_ALLOWED_PERIODS {
            return Err(SpecError::InvalidPeriodCount(self.period_count));
        }
        if self.headroom_us > MAX_ALLOWED_HEADROOM_US {
            return Err(SpecError::InvalidHeadroomUs(self.headroom_us));
        }
        match self.mode {
            IrqBatchMode::Disabled => Ok(()),
            IrqBatchMode::Adaptive => {
                if self.batch_frames == 0 || self.batch_frames < quantum {
                    return Err(SpecError::InvalidIrqBatchFrames {
                        batch_frames: self.batch_frames,
                        quantum,
                    });
                }
                Ok(())
            }
            IrqBatchMode::FixedMultiplier => {
                if quantum == 0 || self.batch_frames == 0 || self.batch_frames % quantum != 0 {
                    return Err(SpecError::InvalidBatchMultiplier {
                        batch_frames: self.batch_frames,
                        quantum,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipeWireNodeConfig {
    pub node_name: String,
    pub profile: PipeWireCardProfile,
    pub sample_format: AlsaSampleFormat,
    pub channel_count: u32,
    pub clock_rate_hz: u32,
    pub requested_quantum: u32,
    pub resample_mode: ResampleQualityMode,
    pub irq_policy: IrqBatchPolicy,
    pub is_hardware_master: bool,
    pub assigned_channels: BTreeSet<u32>,
}

impl PipeWireNodeConfig {
    pub fn validate_against_clock(&self, clock: &ProAudioClockConfig) -> Result<(), SpecError> {
        if self.node_name.trim().is_empty() {
            return Err(SpecError::EmptyNodeName);
        }
        if !self.profile.is_pro_audio() {
            return Err(SpecError::NonProAudioProfile(self.profile));
        }
        if self.channel_count == 0 || self.channel_count > MAX_ALLOWED_CHANNELS {
            return Err(SpecError::InvalidChannelCount(self.channel_count));
        }
        if !is_standard_rate(self.clock_rate_hz) {
            return Err(SpecError::InvalidSampleRate(self.clock_rate_hz));
        }
        if !clock.supports_rate(self.clock_rate_hz) {
            return Err(SpecError::UnsupportedAllowedRate(self.clock_rate_hz));
        }
        if self.clock_rate_hz != clock.default_rate_hz {
            return Err(SpecError::ClockRateMismatch {
                node_rate: self.clock_rate_hz,
                graph_rate: clock.default_rate_hz,
            });
        }
        if !self.resample_mode.is_disabled() {
            return Err(SpecError::ResamplingForbidden {
                requested_rate: self.clock_rate_hz,
                hardware_rate: clock.default_rate_hz,
            });
        }
        validate_quantum(self.requested_quantum, clock.min_quantum, clock.max_quantum)?;
        self.irq_policy.validate(self.requested_quantum)?;
        if !self.assigned_channels.is_empty() {
            for &ch in &self.assigned_channels {
                if ch >= self.channel_count {
                    return Err(SpecError::InvalidChannelCount(ch));
                }
            }
        }
        Ok(())
    }

    pub fn export_wireplumber_rule(&self, clock: &ProAudioClockConfig) -> WirePlumberRuleExport {
        let mut properties = BTreeMap::new();
        properties.insert(
            "device.profile".to_string(),
            self.profile.as_str().to_string(),
        );
        properties.insert(
            "audio.format".to_string(),
            self.sample_format.as_str().to_string(),
        );
        properties.insert("audio.rate".to_string(), self.clock_rate_hz.to_string());
        properties.insert("audio.channels".to_string(), self.channel_count.to_string());
        properties.insert(
            "resample.quality".to_string(),
            if self.resample_mode.is_disabled() {
                "0".to_string()
            } else {
                self.resample_mode.as_str().to_string()
            },
        );
        properties.insert("api.alsa.disable-batch".to_string(), "true".to_string());
        properties.insert(
            "api.alsa.disable-mmap".to_string(),
            if self.irq_policy.disable_mmap {
                "true".to_string()
            } else {
                "false".to_string()
            },
        );
        properties.insert(
            "api.alsa.disable-tsched".to_string(),
            if self.irq_policy.tsched_disabled {
                "true".to_string()
            } else {
                "false".to_string()
            },
        );
        properties.insert(
            "api.alsa.period-size".to_string(),
            self.irq_policy
                .effective_batch_frames(self.requested_quantum)
                .to_string(),
        );
        properties.insert(
            "api.alsa.period-num".to_string(),
            self.irq_policy.period_count.to_string(),
        );
        properties.insert(
            "api.alsa.headroom".to_string(),
            self.irq_policy.headroom_us.to_string(),
        );
        properties.insert("clock.rate".to_string(), clock.default_rate_hz.to_string());
        properties.insert(
            "clock.quantum".to_string(),
            clock.effective_quantum().to_string(),
        );
        properties.insert(
            "clock.min-quantum".to_string(),
            clock.min_quantum.to_string(),
        );
        properties.insert(
            "clock.max-quantum".to_string(),
            clock.max_quantum.to_string(),
        );
        properties.insert(
            "node.pause-on-idle".to_string(),
            if self.is_hardware_master {
                "false".to_string()
            } else {
                "true".to_string()
            },
        );
        WirePlumberRuleExport {
            node_name: self.node_name.clone(),
            properties,
        }
    }

    pub fn build_passthrough_report(&self, clock: &ProAudioClockConfig) -> PassthroughAuditReport {
        let effective_quantum_frames = clock.effective_quantum().max(self.requested_quantum);
        let effective_irq_batch_frames = self
            .irq_policy
            .effective_batch_frames(effective_quantum_frames);
        let hardware_buffer_frames = self
            .irq_policy
            .hardware_buffer_frames(effective_quantum_frames);
        let roundtrip_latency_us = calculate_roundtrip_latency_us(
            hardware_buffer_frames,
            self.irq_policy.headroom_us,
            self.clock_rate_hz,
        );
        let irq_wakeup_rate_hz = self
            .irq_policy
            .wakeup_rate_hz(effective_quantum_frames, self.clock_rate_hz);
        let zero_resampling_verified = self.resample_mode.is_disabled()
            && self.clock_rate_hz == clock.default_rate_hz
            && self.profile.is_pro_audio();
        PassthroughAuditReport {
            node_name: self.node_name.clone(),
            zero_resampling_verified,
            effective_quantum_frames,
            effective_irq_batch_frames,
            roundtrip_latency_us,
            irq_wakeup_rate_hz,
            hardware_buffer_frames,
            bit_depth: self.sample_format.bit_depth(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PassthroughAuditReport {
    pub node_name: String,
    pub zero_resampling_verified: bool,
    pub effective_quantum_frames: u32,
    pub effective_irq_batch_frames: u32,
    pub roundtrip_latency_us: u64,
    pub irq_wakeup_rate_hz: f64,
    pub hardware_buffer_frames: u32,
    pub bit_depth: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WirePlumberRuleExport {
    pub node_name: String,
    pub properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProAudioGraphSpec {
    pub clock: ProAudioClockConfig,
    pub latency_budget_us: u64,
    pub nodes: BTreeMap<String, PipeWireNodeConfig>,
}

impl ProAudioGraphSpec {
    pub fn new(clock: ProAudioClockConfig, latency_budget_us: u64) -> Result<Self, SpecError> {
        clock.validate()?;
        Ok(Self {
            clock,
            latency_budget_us,
            nodes: BTreeMap::new(),
        })
    }

    pub fn register_node(&mut self, node: PipeWireNodeConfig) -> Result<(), SpecError> {
        node.validate_against_clock(&self.clock)?;
        if self.nodes.contains_key(&node.node_name) {
            return Err(SpecError::DuplicateNodeName(node.node_name));
        }
        let mut seen = BTreeSet::new();
        for &ch in &node.assigned_channels {
            if !seen.insert(ch) {
                return Err(SpecError::DuplicateDeviceChannel {
                    node_name: node.node_name,
                    channel_index: ch,
                });
            }
        }
        self.nodes.insert(node.node_name.clone(), node);
        Ok(())
    }

    pub fn remove_node(&mut self, node_name: &str) -> Result<PipeWireNodeConfig, SpecError> {
        self.nodes
            .remove(node_name)
            .ok_or_else(|| SpecError::NodeNotFound(node_name.to_string()))
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn total_active_channels(&self) -> u32 {
        self.nodes.values().map(|n| n.channel_count).sum()
    }

    pub fn validate_all(&self) -> Result<(), SpecError> {
        self.clock.validate()?;
        if self.nodes.is_empty() {
            return Err(SpecError::ZeroActiveNodes);
        }
        for node in self.nodes.values() {
            node.validate_against_clock(&self.clock)?;
            let report = node.build_passthrough_report(&self.clock);
            if report.roundtrip_latency_us > self.latency_budget_us {
                return Err(SpecError::InvalidLatencyBudgetUs {
                    actual_us: report.roundtrip_latency_us,
                    budget_us: self.latency_budget_us,
                });
            }
        }
        Ok(())
    }

    pub fn audit_passthrough_all(&self) -> Vec<PassthroughAuditReport> {
        self.nodes
            .values()
            .map(|node| node.build_passthrough_report(&self.clock))
            .collect()
    }

    pub fn export_all_rules(&self) -> Vec<WirePlumberRuleExport> {
        self.nodes
            .values()
            .map(|node| node.export_wireplumber_rule(&self.clock))
            .collect()
    }

    pub fn detect_irq_overrun_risk(&self, max_allowed_jitter_us: u32) -> BTreeSet<String> {
        let mut risky = BTreeSet::new();
        for node in self.nodes.values() {
            let interval_us = node
                .irq_policy
                .wakeup_interval_us(self.clock.effective_quantum(), self.clock.default_rate_hz);
            let jitter_limit = u64::from(
                node.irq_policy
                    .max_wakeup_jitter_us
                    .max(max_allowed_jitter_us),
            );
            if interval_us > 0 && jitter_limit * 4 >= interval_us {
                risky.insert(node.node_name.clone());
            }
        }
        risky
    }
}

pub fn calculate_roundtrip_latency_us(
    hardware_buffer_frames: u32,
    headroom_us: u32,
    sample_rate_hz: u32,
) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let buffer_us =
        u64::from(hardware_buffer_frames).saturating_mul(1_000_000) / u64::from(sample_rate_hz);
    buffer_us.saturating_add(u64::from(headroom_us))
}

pub fn recommend_quantum_for_latency(
    target_roundtrip_us: u64,
    period_count: u32,
    sample_rate_hz: u32,
) -> Option<u32> {
    if target_roundtrip_us == 0 || period_count == 0 || sample_rate_hz == 0 {
        return None;
    }
    let max_frames_total =
        target_roundtrip_us.saturating_mul(u64::from(sample_rate_hz)) / 1_000_000;
    let max_quantum = max_frames_total / u64::from(period_count);
    let mut best = None;
    let mut candidate = MIN_ALLOWED_QUANTUM;
    while candidate <= MAX_ALLOWED_QUANTUM {
        if u64::from(candidate) <= max_quantum {
            best = Some(candidate);
        } else {
            break;
        }
        candidate = candidate.saturating_mul(2);
    }
    best
}

fn is_standard_rate(rate_hz: u32) -> bool {
    STANDARD_RATES_HZ.contains(&rate_hz)
}

fn validate_quantum(quantum: u32, min_quantum: u32, max_quantum: u32) -> Result<(), SpecError> {
    if quantum < min_quantum || quantum > max_quantum {
        return Err(SpecError::QuantumOutOfRange {
            quantum,
            min: min_quantum,
            max: max_quantum,
        });
    }
    if !quantum.is_power_of_two() {
        return Err(SpecError::NonPowerOfTwoQuantum(quantum));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
