use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecutionTrack {
    RealtimeMonitor,
    OfflineBounce,
}

impl ExecutionTrack {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RealtimeMonitor => "实时监听",
            Self::OfflineBounce => "离线并轨",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::RealtimeMonitor => 1,
            Self::OfflineBounce => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
    X16,
}

impl OversamplingFactor {
    pub fn multiplier(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
        }
    }

    pub fn stage_count(self) -> u32 {
        match self {
            Self::X1 => 0,
            Self::X2 => 1,
            Self::X4 => 2,
            Self::X8 => 3,
            Self::X16 => 4,
        }
    }

    pub fn step_down(self) -> Option<Self> {
        match self {
            Self::X1 => None,
            Self::X2 => Some(Self::X1),
            Self::X4 => Some(Self::X2),
            Self::X8 => Some(Self::X4),
            Self::X16 => Some(Self::X8),
        }
    }

    pub fn step_up(self) -> Option<Self> {
        match self {
            Self::X1 => Some(Self::X2),
            Self::X2 => Some(Self::X4),
            Self::X4 => Some(Self::X8),
            Self::X8 => Some(Self::X16),
            Self::X16 => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1倍（无过采样）",
            Self::X2 => "2倍过采样",
            Self::X4 => "4倍过采样",
            Self::X8 => "8倍过采样",
            Self::X16 => "16倍过采样",
        }
    }

    pub fn all_ordered() -> [Self; 5] {
        [Self::X1, Self::X2, Self::X4, Self::X8, Self::X16]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterPhaseMode {
    MinimumPhase,
    HybridHalfBand,
    LinearPhase,
}

impl FilterPhaseMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MinimumPhase => "最小相位",
            Self::HybridHalfBand => "混合半带相位",
            Self::LinearPhase => "线性相位",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::MinimumPhase => 1,
            Self::HybridHalfBand => 2,
            Self::LinearPhase => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityTier {
    Bypass,
    Eco,
    Standard,
    High,
    Ultra,
    Mastering,
}

impl QualityTier {
    pub fn rank(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::Eco => 1,
            Self::Standard => 2,
            Self::High => 3,
            Self::Ultra => 4,
            Self::Mastering => 5,
        }
    }

    pub fn step_down(self) -> Option<Self> {
        match self {
            Self::Bypass => None,
            Self::Eco => Some(Self::Bypass),
            Self::Standard => Some(Self::Eco),
            Self::High => Some(Self::Standard),
            Self::Ultra => Some(Self::High),
            Self::Mastering => Some(Self::Ultra),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通",
            Self::Eco => "节能",
            Self::Standard => "标准",
            Self::High => "高质",
            Self::Ultra => "极致",
            Self::Mastering => "母带级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCategory {
    Eq,
    Dynamics,
    Saturation,
    Limiter,
    Synth,
    Reverb,
    Restoration,
    Utility,
}

impl PluginCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Eq => "均衡器",
            Self::Dynamics => "动态处理",
            Self::Saturation => "饱和染色",
            Self::Limiter => "限制器",
            Self::Synth => "合成器",
            Self::Reverb => "混响",
            Self::Restoration => "音频修复",
            Self::Utility => "工具插件",
        }
    }

    pub fn aliasing_priority(self) -> u8 {
        match self {
            Self::Saturation => 100,
            Self::Limiter => 95,
            Self::Synth => 85,
            Self::Dynamics => 70,
            Self::Eq => 50,
            Self::Restoration => 45,
            Self::Reverb => 25,
            Self::Utility => 10,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Eq => 1,
            Self::Dynamics => 2,
            Self::Saturation => 3,
            Self::Limiter => 4,
            Self::Synth => 5,
            Self::Reverb => 6,
            Self::Restoration => 7,
            Self::Utility => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackAction {
    None,
    DowngradedFactor,
    SwitchedPhaseToMinimum,
    BypassedOversampling,
    UpgradedOfflineForParity,
}

impl FallbackAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无回退",
            Self::DowngradedFactor => "已降低过采样倍率",
            Self::SwitchedPhaseToMinimum => "已切换为最小相位滤波",
            Self::BypassedOversampling => "已直通绕过过采样",
            Self::UpgradedOfflineForParity => "已提升离线档位以满足一致性约束",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::DowngradedFactor => 1,
            Self::SwitchedPhaseToMinimum => 2,
            Self::BypassedOversampling => 3,
            Self::UpgradedOfflineForParity => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyScope {
    GlobalDefault,
    CategoryDefault,
    TrackInstance,
    PluginOverride,
}

impl PolicyScope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GlobalDefault => "全局默认",
            Self::CategoryDefault => "类别默认",
            Self::TrackInstance => "轨道实例",
            Self::PluginOverride => "插件覆盖",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::GlobalDefault => 1,
            Self::CategoryDefault => 2,
            Self::TrackInstance => 3,
            Self::PluginOverride => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViolationSeverity {
    Info,
    Warning,
    Critical,
}

impl ViolationSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OversamplingError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_samples: u32,
    },
    InvalidLatencyBudget {
        detail: String,
    },
    InvalidCpuBudget {
        budget_bps: u32,
    },
    InvalidAntiAliasingThreshold {
        detail: String,
    },
    InvalidTransitionWidth {
        detail: String,
    },
    InvalidRippleSpec {
        detail: String,
    },
    InvalidAliasRiskScore {
        score: u8,
    },
    OfflineWeakerThanRealtime {
        plugin_id: String,
        realtime_tier: QualityTier,
        offline_tier: QualityTier,
    },
    DuplicatePluginCapability {
        plugin_id: String,
    },
    MissingPluginCapability {
        plugin_id: String,
    },
    EmptySupportedSet {
        plugin_id: String,
        field: &'static str,
    },
    BudgetExhausted {
        plugin_id: String,
        required_bps: u32,
        remaining_bps: u32,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for OversamplingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出有效范围（8000 至 384000 Hz）：{sample_rate_hz} Hz"
                )
            }
            Self::InvalidBufferSize { buffer_samples } => {
                write!(
                    f,
                    "缓冲大小超出有效范围（16 至 8192 采样）：{buffer_samples}"
                )
            }
            Self::InvalidLatencyBudget { detail } => {
                write!(f, "延迟预算配置无效：{detail}")
            }
            Self::InvalidCpuBudget { budget_bps } => {
                write!(f, "CPU 预算无效（必须大于 0 基点）：{budget_bps}")
            }
            Self::InvalidAntiAliasingThreshold { detail } => {
                write!(f, "抗混叠阻带衰减配置无效：{detail}")
            }
            Self::InvalidTransitionWidth { detail } => {
                write!(f, "过渡带宽度比例配置无效：{detail}")
            }
            Self::InvalidRippleSpec { detail } => {
                write!(f, "通带纹波配置无效：{detail}")
            }
            Self::InvalidAliasRiskScore { score } => {
                write!(f, "混叠风险评分超出范围（0 至 100）：{score}")
            }
            Self::OfflineWeakerThanRealtime {
                plugin_id,
                realtime_tier,
                offline_tier,
            } => {
                write!(
                    f,
                    "插件 {plugin_id} 的离线档位（{}）低于实时档位（{}），违反双轨一致性约束",
                    offline_tier.label_zh(),
                    realtime_tier.label_zh()
                )
            }
            Self::DuplicatePluginCapability { plugin_id } => {
                write!(f, "重复注册插件能力描述：{plugin_id}")
            }
            Self::MissingPluginCapability { plugin_id } => {
                write!(f, "未找到已注册的插件能力描述：{plugin_id}")
            }
            Self::EmptySupportedSet { plugin_id, field } => {
                write!(f, "插件 {plugin_id} 的支持集合不能为空：{field}")
            }
            Self::BudgetExhausted {
                plugin_id,
                required_bps,
                remaining_bps,
            } => {
                write!(
                    f,
                    "插件 {plugin_id} 导致实时 CPU 预算耗尽：需要 {required_bps} bps，剩余 {remaining_bps} bps"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "策略快照校验和不匹配：预期 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
        }
    }
}

impl Error for OversamplingError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterDesignSpec {
    pub phase_mode: FilterPhaseMode,
    pub stopband_attenuation_db: f64,
    pub passband_ripple_db: f64,
    pub transition_band_ratio: f64,
    pub fir_taps_per_stage: u32,
    pub iir_order_per_stage: u32,
}

impl FilterDesignSpec {
    pub fn validate(&self) -> Result<(), OversamplingError> {
        if !self.stopband_attenuation_db.is_finite()
            || self.stopband_attenuation_db < 36.0
            || self.stopband_attenuation_db > 180.0
        {
            return Err(OversamplingError::InvalidAntiAliasingThreshold {
                detail: format!(
                    "阻带衰减必须在 36.0 至 180.0 dB 之间，当前为 {:.2} dB",
                    self.stopband_attenuation_db
                ),
            });
        }
        if !self.passband_ripple_db.is_finite()
            || self.passband_ripple_db <= 0.0
            || self.passband_ripple_db > 1.5
        {
            return Err(OversamplingError::InvalidRippleSpec {
                detail: format!(
                    "通带纹波必须在 (0.0, 1.5] dB 之间，当前为 {:.4} dB",
                    self.passband_ripple_db
                ),
            });
        }
        if !self.transition_band_ratio.is_finite()
            || self.transition_band_ratio < 0.02
            || self.transition_band_ratio > 0.45
        {
            return Err(OversamplingError::InvalidTransitionWidth {
                detail: format!(
                    "过渡带比例必须在 0.02 至 0.45 之间，当前为 {:.4}",
                    self.transition_band_ratio
                ),
            });
        }
        Ok(())
    }

    pub fn estimated_stage_latency_samples(&self, factor: OversamplingFactor) -> u32 {
        let stages = factor.stage_count();
        if stages == 0 {
            return 0;
        }
        match self.phase_mode {
            FilterPhaseMode::MinimumPhase => {
                let order = self.iir_order_per_stage.max(2);
                stages.saturating_mul(order / 2)
            }
            FilterPhaseMode::HybridHalfBand => {
                let taps = self.fir_taps_per_stage.max(8);
                stages.saturating_mul(taps / 4)
            }
            FilterPhaseMode::LinearPhase => {
                let taps = self.fir_taps_per_stage.max(16);
                stages.saturating_mul(taps / 2)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QualityTierSpec {
    pub tier: QualityTier,
    pub track: ExecutionTrack,
    pub factor: OversamplingFactor,
    pub filter: FilterDesignSpec,
    pub cpu_multiplier_bps: u32,
    pub memory_overhead_kib_per_channel: u32,
}

impl QualityTierSpec {
    pub fn preset(tier: QualityTier, track: ExecutionTrack) -> Self {
        let (factor, phase_mode, atten, ripple, trans, taps, order, cpu_bps, mem_kib) =
            match (track, tier) {
                (_, QualityTier::Bypass) => (
                    OversamplingFactor::X1,
                    FilterPhaseMode::MinimumPhase,
                    60.0,
                    0.05,
                    0.20,
                    0,
                    0,
                    10000,
                    0,
                ),
                (ExecutionTrack::RealtimeMonitor, QualityTier::Eco) => (
                    OversamplingFactor::X2,
                    FilterPhaseMode::MinimumPhase,
                    72.0,
                    0.08,
                    0.22,
                    31,
                    4,
                    17500,
                    16,
                ),
                (ExecutionTrack::RealtimeMonitor, QualityTier::Standard) => (
                    OversamplingFactor::X2,
                    FilterPhaseMode::HybridHalfBand,
                    90.0,
                    0.03,
                    0.16,
                    47,
                    6,
                    21000,
                    32,
                ),
                (ExecutionTrack::RealtimeMonitor, QualityTier::High) => (
                    OversamplingFactor::X4,
                    FilterPhaseMode::MinimumPhase,
                    102.0,
                    0.02,
                    0.14,
                    63,
                    8,
                    38000,
                    64,
                ),
                (ExecutionTrack::RealtimeMonitor, QualityTier::Ultra) => (
                    OversamplingFactor::X4,
                    FilterPhaseMode::LinearPhase,
                    120.0,
                    0.01,
                    0.10,
                    127,
                    10,
                    49000,
                    128,
                ),
                (ExecutionTrack::RealtimeMonitor, QualityTier::Mastering) => (
                    OversamplingFactor::X8,
                    FilterPhaseMode::LinearPhase,
                    138.0,
                    0.005,
                    0.08,
                    191,
                    12,
                    92000,
                    256,
                ),
                (ExecutionTrack::OfflineBounce, QualityTier::Eco) => (
                    OversamplingFactor::X2,
                    FilterPhaseMode::HybridHalfBand,
                    96.0,
                    0.02,
                    0.14,
                    63,
                    6,
                    23000,
                    48,
                ),
                (ExecutionTrack::OfflineBounce, QualityTier::Standard) => (
                    OversamplingFactor::X4,
                    FilterPhaseMode::LinearPhase,
                    114.0,
                    0.01,
                    0.10,
                    127,
                    8,
                    46000,
                    128,
                ),
                (ExecutionTrack::OfflineBounce, QualityTier::High) => (
                    OversamplingFactor::X8,
                    FilterPhaseMode::LinearPhase,
                    132.0,
                    0.005,
                    0.08,
                    191,
                    10,
                    92000,
                    256,
                ),
                (ExecutionTrack::OfflineBounce, QualityTier::Ultra) => (
                    OversamplingFactor::X8,
                    FilterPhaseMode::LinearPhase,
                    144.0,
                    0.002,
                    0.06,
                    255,
                    12,
                    118000,
                    512,
                ),
                (ExecutionTrack::OfflineBounce, QualityTier::Mastering) => (
                    OversamplingFactor::X16,
                    FilterPhaseMode::LinearPhase,
                    156.0,
                    0.001,
                    0.05,
                    383,
                    14,
                    225000,
                    1024,
                ),
            };
        Self {
            tier,
            track,
            factor,
            filter: FilterDesignSpec {
                phase_mode,
                stopband_attenuation_db: atten,
                passband_ripple_db: ripple,
                transition_band_ratio: trans,
                fir_taps_per_stage: taps,
                iir_order_per_stage: order,
            },
            cpu_multiplier_bps: cpu_bps,
            memory_overhead_kib_per_channel: mem_kib,
        }
    }

    pub fn validate(&self) -> Result<(), OversamplingError> {
        self.filter.validate()?;
        if self.cpu_multiplier_bps < 10000 {
            return Err(OversamplingError::InvalidCpuBudget {
                budget_bps: self.cpu_multiplier_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionBudget {
    pub sample_rate_hz: u32,
    pub buffer_samples: u32,
    pub channels: u16,
    pub max_realtime_plugin_latency_samples: u32,
    pub max_realtime_chain_latency_samples: u32,
    pub max_realtime_cpu_bps: u32,
    pub max_offline_memory_kib: u32,
    pub require_offline_parity_or_higher: bool,
    pub disallow_linear_phase_in_realtime: bool,
    pub allow_auto_downgrade_in_realtime: bool,
}

impl SessionBudget {
    pub fn default_studio(sample_rate_hz: u32, buffer_samples: u32) -> Self {
        Self {
            sample_rate_hz,
            buffer_samples,
            channels: 2,
            max_realtime_plugin_latency_samples: 128,
            max_realtime_chain_latency_samples: 512,
            max_realtime_cpu_bps: 7500,
            max_offline_memory_kib: 131_072,
            require_offline_parity_or_higher: true,
            disallow_linear_phase_in_realtime: false,
            allow_auto_downgrade_in_realtime: true,
        }
    }

    pub fn low_latency_tracking(sample_rate_hz: u32, buffer_samples: u32) -> Self {
        Self {
            sample_rate_hz,
            buffer_samples,
            channels: 2,
            max_realtime_plugin_latency_samples: 32,
            max_realtime_chain_latency_samples: 128,
            max_realtime_cpu_bps: 4500,
            max_offline_memory_kib: 262_144,
            require_offline_parity_or_higher: true,
            disallow_linear_phase_in_realtime: true,
            allow_auto_downgrade_in_realtime: true,
        }
    }

    pub fn validate(&self) -> Result<(), OversamplingError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(OversamplingError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_samples < 16 || self.buffer_samples > 8192 {
            return Err(OversamplingError::InvalidBufferSize {
                buffer_samples: self.buffer_samples,
            });
        }
        if self.max_realtime_plugin_latency_samples > self.max_realtime_chain_latency_samples {
            return Err(OversamplingError::InvalidLatencyBudget {
                detail: "单插件实时延迟上限不得大于链路总延迟上限".to_string(),
            });
        }
        if self.max_realtime_cpu_bps == 0 {
            return Err(OversamplingError::InvalidCpuBudget {
                budget_bps: self.max_realtime_cpu_bps,
            });
        }
        if self.channels == 0 {
            return Err(OversamplingError::InvalidLatencyBudget {
                detail: "声道数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCapability {
    pub plugin_id: String,
    pub display_name: String,
    pub category: PluginCategory,
    pub supported_factors: BTreeSet<OversamplingFactor>,
    pub supported_phase_modes: BTreeSet<FilterPhaseMode>,
    pub base_latency_samples: u32,
    pub base_cpu_cost_bps: u32,
    pub aliasing_risk_score: u8,
}

impl PluginCapability {
    pub fn validate(&self) -> Result<(), OversamplingError> {
        if self.plugin_id.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier { field: "plugin_id" });
        }
        if self.display_name.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier {
                field: "display_name",
            });
        }
        if self.supported_factors.is_empty() {
            return Err(OversamplingError::EmptySupportedSet {
                plugin_id: self.plugin_id.clone(),
                field: "supported_factors",
            });
        }
        if self.supported_phase_modes.is_empty() {
            return Err(OversamplingError::EmptySupportedSet {
                plugin_id: self.plugin_id.clone(),
                field: "supported_phase_modes",
            });
        }
        if self.aliasing_risk_score > 100 {
            return Err(OversamplingError::InvalidAliasRiskScore {
                score: self.aliasing_risk_score,
            });
        }
        Ok(())
    }

    pub fn clamp_factor(&self, desired: OversamplingFactor) -> (OversamplingFactor, bool) {
        if self.supported_factors.contains(&desired) {
            return (desired, false);
        }
        let mut cursor = desired;
        while let Some(next) = cursor.step_down() {
            if self.supported_factors.contains(&next) {
                return (next, true);
            }
            cursor = next;
        }
        if let Some(first) = self.supported_factors.iter().copied().next() {
            return (first, true);
        }
        (OversamplingFactor::X1, true)
    }

    pub fn clamp_phase_mode(
        &self,
        desired: FilterPhaseMode,
        disallow_linear: bool,
    ) -> (FilterPhaseMode, bool) {
        let candidate = if disallow_linear && desired == FilterPhaseMode::LinearPhase {
            FilterPhaseMode::MinimumPhase
        } else {
            desired
        };
        let mut changed = candidate != desired;
        if self.supported_phase_modes.contains(&candidate) {
            return (candidate, changed);
        }
        for fallback in [
            FilterPhaseMode::MinimumPhase,
            FilterPhaseMode::HybridHalfBand,
            FilterPhaseMode::LinearPhase,
        ] {
            if disallow_linear && fallback == FilterPhaseMode::LinearPhase {
                continue;
            }
            if self.supported_phase_modes.contains(&fallback) {
                changed = true;
                return (fallback, changed);
            }
        }
        if let Some(any_mode) = self.supported_phase_modes.iter().copied().next() {
            return (any_mode, true);
        }
        (FilterPhaseMode::MinimumPhase, true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualTrackPolicy {
    pub realtime_tier: QualityTier,
    pub offline_tier: QualityTier,
    pub locked: bool,
}

impl DualTrackPolicy {
    pub fn new(realtime_tier: QualityTier, offline_tier: QualityTier, locked: bool) -> Self {
        Self {
            realtime_tier,
            offline_tier,
            locked,
        }
    }

    pub fn tier_for_track(self, track: ExecutionTrack) -> QualityTier {
        match track {
            ExecutionTrack::RealtimeMonitor => self.realtime_tier,
            ExecutionTrack::OfflineBounce => self.offline_tier,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceEstimate {
    pub latency_samples: u32,
    pub latency_micros: u64,
    pub cpu_cost_bps: u32,
    pub memory_kib: u32,
    pub effective_nyquist_hz: u32,
}

pub fn estimate_plugin_cost(
    capability: &PluginCapability,
    tier_spec: &QualityTierSpec,
    factor: OversamplingFactor,
    phase_mode: FilterPhaseMode,
    budget: &SessionBudget,
) -> ResourceEstimate {
    let mut filter = tier_spec.filter.clone();
    filter.phase_mode = phase_mode;
    let stage_latency = filter.estimated_stage_latency_samples(factor);
    let latency_samples = capability
        .base_latency_samples
        .saturating_add(stage_latency);
    let latency_micros = if budget.sample_rate_hz > 0 {
        (latency_samples as u64)
            .saturating_mul(1_000_000)
            .saturating_div(budget.sample_rate_hz as u64)
    } else {
        0
    };
    let ratio = if tier_spec.factor.multiplier() > 0 {
        factor.multiplier() as f64 / tier_spec.factor.multiplier() as f64
    } else {
        1.0
    };
    let base_mult = (tier_spec.cpu_multiplier_bps as f64 / 10_000.0) * ratio.max(0.5);
    let phase_factor = match phase_mode {
        FilterPhaseMode::MinimumPhase => 0.90,
        FilterPhaseMode::HybridHalfBand => 1.00,
        FilterPhaseMode::LinearPhase => 1.18,
    };
    let cpu_cost_bps = if factor == OversamplingFactor::X1 {
        capability.base_cpu_cost_bps
    } else {
        ((capability.base_cpu_cost_bps as f64) * base_mult * phase_factor).round() as u32
    };
    let mem_per_ch = if factor == OversamplingFactor::X1 {
        0
    } else {
        ((tier_spec.memory_overhead_kib_per_channel as f64) * ratio.max(0.25)).round() as u32
    };
    let memory_kib = mem_per_ch.saturating_mul(budget.channels as u32);
    let effective_nyquist_hz = (budget.sample_rate_hz / 2).saturating_mul(factor.multiplier());
    ResourceEstimate {
        latency_samples,
        latency_micros,
        cpu_cost_bps,
        memory_kib,
        effective_nyquist_hz,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticNote {
    pub severity: ViolationSeverity,
    pub plugin_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPluginConfig {
    pub plugin_id: String,
    pub track_id: String,
    pub track: ExecutionTrack,
    pub applied_scope: PolicyScope,
    pub tier: QualityTier,
    pub factor: OversamplingFactor,
    pub phase_mode: FilterPhaseMode,
    pub fallback: FallbackAction,
    pub locked: bool,
    pub estimate: ResourceEstimate,
    pub notes: Vec<DiagnosticNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionResolutionPlan {
    pub track_id: String,
    pub track: ExecutionTrack,
    pub items: Vec<ResolvedPluginConfig>,
    pub total_latency_samples: u32,
    pub total_cpu_bps: u32,
    pub total_memory_kib: u32,
    pub compliance_score_bps: u32,
    pub warnings_count: u32,
    pub critical_count: u32,
    pub checksum_fnv1a64: u64,
}

impl SessionResolutionPlan {
    pub fn render_summary_zh(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "轨道 {} [{}] 过采样策略决议：插件数 {}，总延迟 {} 采样，总 CPU 估算 {} bps，内存 {} KiB，合规评分 {} bps，警告 {} 条，严重 {} 条，校验和 0x{:016x}",
            self.track_id,
            self.track.label_zh(),
            self.items.len(),
            self.total_latency_samples,
            self.total_cpu_bps,
            self.total_memory_kib,
            self.compliance_score_bps,
            self.warnings_count,
            self.critical_count,
            self.checksum_fnv1a64
        ));
        for item in &self.items {
            out.push_str(&format!(
                "\n- {}：档位={}，倍率={}，相位={}，作用域={}，回退={}，延迟={}采样，CPU={}bps",
                item.plugin_id,
                item.tier.label_zh(),
                item.factor.label_zh(),
                item.phase_mode.label_zh(),
                item.applied_scope.label_zh(),
                item.fallback.label_zh(),
                item.estimate.latency_samples,
                item.estimate.cpu_cost_bps
            ));
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySnapshot {
    pub label: String,
    pub realtime_plan: SessionResolutionPlan,
    pub offline_plan: SessionResolutionPlan,
    pub integrity_checksum: u64,
}

impl PolicySnapshot {
    pub fn compute_integrity_checksum(
        label: &str,
        realtime_plan: &SessionResolutionPlan,
        offline_plan: &SessionResolutionPlan,
    ) -> u64 {
        let mut h = Fnv1a64::new();
        h.update_str(label);
        h.update_u64(realtime_plan.checksum_fnv1a64);
        h.update_u64(offline_plan.checksum_fnv1a64);
        h.update_u32(realtime_plan.total_cpu_bps);
        h.update_u32(offline_plan.total_memory_kib);
        h.finish()
    }

    pub fn verify_integrity(&self) -> Result<(), OversamplingError> {
        let actual =
            Self::compute_integrity_checksum(&self.label, &self.realtime_plan, &self.offline_plan);
        if actual != self.integrity_checksum {
            return Err(OversamplingError::ChecksumMismatch {
                expected: self.integrity_checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginConfigDelta {
    pub plugin_id: String,
    pub track: ExecutionTrack,
    pub old_factor: OversamplingFactor,
    pub new_factor: OversamplingFactor,
    pub old_phase: FilterPhaseMode,
    pub new_phase: FilterPhaseMode,
    pub latency_delta_samples: i64,
    pub cpu_delta_bps: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub changed_entries: Vec<PluginConfigDelta>,
    pub added_plugins: BTreeSet<String>,
    pub removed_plugins: BTreeSet<String>,
}

pub fn diff_snapshots(previous: &PolicySnapshot, next: &PolicySnapshot) -> SnapshotDiff {
    let mut changed_entries = Vec::new();
    let mut added_plugins = BTreeSet::new();
    let mut removed_plugins = BTreeSet::new();

    for track in [
        ExecutionTrack::RealtimeMonitor,
        ExecutionTrack::OfflineBounce,
    ] {
        let prev_plan = match track {
            ExecutionTrack::RealtimeMonitor => &previous.realtime_plan,
            ExecutionTrack::OfflineBounce => &previous.offline_plan,
        };
        let next_plan = match track {
            ExecutionTrack::RealtimeMonitor => &next.realtime_plan,
            ExecutionTrack::OfflineBounce => &next.offline_plan,
        };

        let mut prev_map: BTreeMap<&str, &ResolvedPluginConfig> = BTreeMap::new();
        for item in &prev_plan.items {
            prev_map.insert(item.plugin_id.as_str(), item);
        }
        let mut next_map: BTreeMap<&str, &ResolvedPluginConfig> = BTreeMap::new();
        for item in &next_plan.items {
            next_map.insert(item.plugin_id.as_str(), item);
        }

        for (pid, next_item) in &next_map {
            match prev_map.get(pid) {
                None => {
                    added_plugins.insert((*pid).to_string());
                }
                Some(prev_item) => {
                    let changed = prev_item.factor != next_item.factor
                        || prev_item.phase_mode != next_item.phase_mode
                        || prev_item.estimate.latency_samples != next_item.estimate.latency_samples
                        || prev_item.estimate.cpu_cost_bps != next_item.estimate.cpu_cost_bps;
                    if changed {
                        changed_entries.push(PluginConfigDelta {
                            plugin_id: (*pid).to_string(),
                            track,
                            old_factor: prev_item.factor,
                            new_factor: next_item.factor,
                            old_phase: prev_item.phase_mode,
                            new_phase: next_item.phase_mode,
                            latency_delta_samples: next_item.estimate.latency_samples as i64
                                - prev_item.estimate.latency_samples as i64,
                            cpu_delta_bps: next_item.estimate.cpu_cost_bps as i64
                                - prev_item.estimate.cpu_cost_bps as i64,
                        });
                    }
                }
            }
        }
        for pid in prev_map.keys() {
            if !next_map.contains_key(pid) {
                removed_plugins.insert((*pid).to_string());
            }
        }
    }

    SnapshotDiff {
        changed_entries,
        added_plugins,
        removed_plugins,
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn update_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= *byte as u64;
            self.state = self.state.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn update_u8(&mut self, value: u8) {
        self.update_bytes(&[value]);
    }

    fn update_u32(&mut self, value: u32) {
        self.update_bytes(&value.to_le_bytes());
    }

    fn update_u64(&mut self, value: u64) {
        self.update_bytes(&value.to_le_bytes());
    }

    fn update_str(&mut self, value: &str) {
        self.update_u32(value.len() as u32);
        self.update_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[derive(Debug, Clone)]
pub struct OversamplingPolicyEngine {
    global_default: DualTrackPolicy,
    category_policies: BTreeMap<PluginCategory, DualTrackPolicy>,
    track_policies: BTreeMap<String, DualTrackPolicy>,
    plugin_overrides: BTreeMap<String, DualTrackPolicy>,
    capabilities: BTreeMap<String, PluginCapability>,
}

impl OversamplingPolicyEngine {
    pub fn new(global_default: DualTrackPolicy) -> Self {
        let mut category_policies = BTreeMap::new();
        category_policies.insert(
            PluginCategory::Saturation,
            DualTrackPolicy::new(QualityTier::Standard, QualityTier::High, false),
        );
        category_policies.insert(
            PluginCategory::Limiter,
            DualTrackPolicy::new(QualityTier::High, QualityTier::Ultra, false),
        );
        category_policies.insert(
            PluginCategory::Utility,
            DualTrackPolicy::new(QualityTier::Bypass, QualityTier::Bypass, false),
        );
        category_policies.insert(
            PluginCategory::Reverb,
            DualTrackPolicy::new(QualityTier::Bypass, QualityTier::Eco, false),
        );
        Self {
            global_default,
            category_policies,
            track_policies: BTreeMap::new(),
            plugin_overrides: BTreeMap::new(),
            capabilities: BTreeMap::new(),
        }
    }

    pub fn register_capability(
        &mut self,
        capability: PluginCapability,
    ) -> Result<(), OversamplingError> {
        capability.validate()?;
        if self.capabilities.contains_key(&capability.plugin_id) {
            return Err(OversamplingError::DuplicatePluginCapability {
                plugin_id: capability.plugin_id,
            });
        }
        self.capabilities
            .insert(capability.plugin_id.clone(), capability);
        Ok(())
    }

    pub fn set_category_policy(&mut self, category: PluginCategory, policy: DualTrackPolicy) {
        self.category_policies.insert(category, policy);
    }

    pub fn set_track_policy(
        &mut self,
        track_id: &str,
        policy: DualTrackPolicy,
    ) -> Result<(), OversamplingError> {
        if track_id.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier { field: "track_id" });
        }
        self.track_policies.insert(track_id.to_string(), policy);
        Ok(())
    }

    pub fn set_plugin_override(
        &mut self,
        plugin_id: &str,
        policy: DualTrackPolicy,
    ) -> Result<(), OversamplingError> {
        if plugin_id.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier { field: "plugin_id" });
        }
        if !self.capabilities.contains_key(plugin_id) {
            return Err(OversamplingError::MissingPluginCapability {
                plugin_id: plugin_id.to_string(),
            });
        }
        self.plugin_overrides.insert(plugin_id.to_string(), policy);
        Ok(())
    }

    fn effective_dual_policy(
        &self,
        plugin_id: &str,
        track_id: &str,
        category: PluginCategory,
    ) -> (PolicyScope, DualTrackPolicy) {
        if let Some(policy) = self.plugin_overrides.get(plugin_id) {
            return (PolicyScope::PluginOverride, *policy);
        }
        if let Some(policy) = self.track_policies.get(track_id) {
            return (PolicyScope::TrackInstance, *policy);
        }
        if let Some(policy) = self.category_policies.get(&category) {
            return (PolicyScope::CategoryDefault, *policy);
        }
        (PolicyScope::GlobalDefault, self.global_default)
    }

    pub fn resolve_for_plugin(
        &self,
        plugin_id: &str,
        track_id: &str,
        track: ExecutionTrack,
        budget: &SessionBudget,
    ) -> Result<ResolvedPluginConfig, OversamplingError> {
        budget.validate()?;
        if track_id.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier { field: "track_id" });
        }
        let capability = self.capabilities.get(plugin_id).ok_or_else(|| {
            OversamplingError::MissingPluginCapability {
                plugin_id: plugin_id.to_string(),
            }
        })?;
        let (applied_scope, dual_policy) =
            self.effective_dual_policy(plugin_id, track_id, capability.category);

        let mut tier = dual_policy.tier_for_track(track);
        let mut fallback = FallbackAction::None;
        let mut notes = Vec::new();

        if track == ExecutionTrack::OfflineBounce
            && budget.require_offline_parity_or_higher
            && dual_policy.offline_tier.rank() < dual_policy.realtime_tier.rank()
        {
            if dual_policy.locked {
                return Err(OversamplingError::OfflineWeakerThanRealtime {
                    plugin_id: plugin_id.to_string(),
                    realtime_tier: dual_policy.realtime_tier,
                    offline_tier: dual_policy.offline_tier,
                });
            }
            tier = dual_policy.realtime_tier;
            fallback = FallbackAction::UpgradedOfflineForParity;
            notes.push(DiagnosticNote {
                severity: ViolationSeverity::Warning,
                plugin_id: plugin_id.to_string(),
                message_zh: format!(
                    "离线档位低于实时档位（{}），已自动提升为 {}",
                    dual_policy.realtime_tier.label_zh(),
                    tier.label_zh()
                ),
            });
        }

        let tier_spec = QualityTierSpec::preset(tier, track);
        tier_spec.validate()?;

        let (mut factor, factor_clamped) = capability.clamp_factor(tier_spec.factor);
        if factor_clamped {
            fallback = FallbackAction::DowngradedFactor;
            notes.push(DiagnosticNote {
                severity: ViolationSeverity::Info,
                plugin_id: plugin_id.to_string(),
                message_zh: format!(
                    "插件不支持 {}，已自动钳位至 {}",
                    tier_spec.factor.label_zh(),
                    factor.label_zh()
                ),
            });
        }

        let disallow_linear =
            track == ExecutionTrack::RealtimeMonitor && budget.disallow_linear_phase_in_realtime;
        let (mut phase_mode, phase_clamped) =
            capability.clamp_phase_mode(tier_spec.filter.phase_mode, disallow_linear);
        if phase_clamped {
            if fallback == FallbackAction::None {
                fallback = FallbackAction::SwitchedPhaseToMinimum;
            }
            notes.push(DiagnosticNote {
                severity: ViolationSeverity::Info,
                plugin_id: plugin_id.to_string(),
                message_zh: format!(
                    "相位模式已从 {} 调整为 {}",
                    tier_spec.filter.phase_mode.label_zh(),
                    phase_mode.label_zh()
                ),
            });
        }

        let mut estimate = estimate_plugin_cost(capability, &tier_spec, factor, phase_mode, budget);

        if track == ExecutionTrack::RealtimeMonitor
            && !dual_policy.locked
            && budget.allow_auto_downgrade_in_realtime
            && estimate.latency_samples > budget.max_realtime_plugin_latency_samples
        {
            if phase_mode == FilterPhaseMode::LinearPhase
                && capability
                    .supported_phase_modes
                    .contains(&FilterPhaseMode::MinimumPhase)
            {
                phase_mode = FilterPhaseMode::MinimumPhase;
                fallback = FallbackAction::SwitchedPhaseToMinimum;
                estimate = estimate_plugin_cost(capability, &tier_spec, factor, phase_mode, budget);
                notes.push(DiagnosticNote {
                    severity: ViolationSeverity::Warning,
                    plugin_id: plugin_id.to_string(),
                    message_zh: "实时延迟超出单插件上限，已自动从线性相位切换为最小相位"
                        .to_string(),
                });
            }

            while estimate.latency_samples > budget.max_realtime_plugin_latency_samples {
                if let Some(next_factor) = factor.step_down() {
                    let (clamped, _) = capability.clamp_factor(next_factor);
                    if clamped == factor {
                        break;
                    }
                    factor = clamped;
                    fallback = if factor == OversamplingFactor::X1 {
                        FallbackAction::BypassedOversampling
                    } else {
                        FallbackAction::DowngradedFactor
                    };
                    estimate =
                        estimate_plugin_cost(capability, &tier_spec, factor, phase_mode, budget);
                } else {
                    break;
                }
            }

            if estimate.latency_samples > budget.max_realtime_plugin_latency_samples {
                notes.push(DiagnosticNote {
                    severity: ViolationSeverity::Critical,
                    plugin_id: plugin_id.to_string(),
                    message_zh: format!(
                        "降级后延迟 {} 采样仍高于预算上限 {} 采样",
                        estimate.latency_samples, budget.max_realtime_plugin_latency_samples
                    ),
                });
            }
        }

        if budget.sample_rate_hz <= 48_000
            && capability.aliasing_risk_score >= 70
            && factor == OversamplingFactor::X1
        {
            notes.push(DiagnosticNote {
                severity: ViolationSeverity::Warning,
                plugin_id: plugin_id.to_string(),
                message_zh: format!(
                    "高混叠风险插件（评分 {}）在 {} Hz 下处于无过采样状态",
                    capability.aliasing_risk_score, budget.sample_rate_hz
                ),
            });
        }

        Ok(ResolvedPluginConfig {
            plugin_id: plugin_id.to_string(),
            track_id: track_id.to_string(),
            track,
            applied_scope,
            tier,
            factor,
            phase_mode,
            fallback,
            locked: dual_policy.locked,
            estimate,
            notes,
        })
    }

    pub fn plan_session(
        &self,
        plugin_order: &[&str],
        track_id: &str,
        track: ExecutionTrack,
        budget: &SessionBudget,
    ) -> Result<SessionResolutionPlan, OversamplingError> {
        let mut items = Vec::with_capacity(plugin_order.len());
        for pid in plugin_order {
            items.push(self.resolve_for_plugin(pid, track_id, track, budget)?);
        }

        if track == ExecutionTrack::RealtimeMonitor && budget.allow_auto_downgrade_in_realtime {
            let mut total_cpu: u32 = items.iter().map(|i| i.estimate.cpu_cost_bps).sum();
            let mut total_lat: u32 = items.iter().map(|i| i.estimate.latency_samples).sum();

            if total_cpu > budget.max_realtime_cpu_bps
                || total_lat > budget.max_realtime_chain_latency_samples
            {
                let mut indices: Vec<usize> = (0..items.len()).collect();
                indices.sort_by_key(|idx| {
                    let pid = items[*idx].plugin_id.as_str();
                    let prio = self
                        .capabilities
                        .get(pid)
                        .map(|c| c.category.aliasing_priority())
                        .unwrap_or(50);
                    (prio, *idx)
                });

                for idx in indices {
                    if total_cpu <= budget.max_realtime_cpu_bps
                        && total_lat <= budget.max_realtime_chain_latency_samples
                    {
                        break;
                    }
                    if items[idx].locked {
                        continue;
                    }
                    let pid = items[idx].plugin_id.clone();
                    let Some(cap) = self.capabilities.get(&pid) else {
                        continue;
                    };
                    let tier_spec = QualityTierSpec::preset(items[idx].tier, track);
                    while (total_cpu > budget.max_realtime_cpu_bps
                        || total_lat > budget.max_realtime_chain_latency_samples)
                        && items[idx].factor != OversamplingFactor::X1
                    {
                        let Some(next_factor) = items[idx].factor.step_down() else {
                            break;
                        };
                        let (clamped, _) = cap.clamp_factor(next_factor);
                        if clamped == items[idx].factor {
                            break;
                        }
                        let old_cpu = items[idx].estimate.cpu_cost_bps;
                        let old_lat = items[idx].estimate.latency_samples;
                        let new_est = estimate_plugin_cost(
                            cap,
                            &tier_spec,
                            clamped,
                            items[idx].phase_mode,
                            budget,
                        );
                        items[idx].factor = clamped;
                        items[idx].fallback = if clamped == OversamplingFactor::X1 {
                            FallbackAction::BypassedOversampling
                        } else {
                            FallbackAction::DowngradedFactor
                        };
                        items[idx].estimate = new_est;
                        items[idx].notes.push(DiagnosticNote {
                            severity: ViolationSeverity::Warning,
                            plugin_id: pid.clone(),
                            message_zh: "受链路全局实时预算限制，已按低混叠优先级自动降级"
                                .to_string(),
                        });
                        total_cpu = total_cpu
                            .saturating_sub(old_cpu)
                            .saturating_add(items[idx].estimate.cpu_cost_bps);
                        total_lat = total_lat
                            .saturating_sub(old_lat)
                            .saturating_add(items[idx].estimate.latency_samples);
                    }
                }
            }
        }

        let total_latency_samples: u32 = items.iter().map(|i| i.estimate.latency_samples).sum();
        let total_cpu_bps: u32 = items.iter().map(|i| i.estimate.cpu_cost_bps).sum();
        let total_memory_kib: u32 = items.iter().map(|i| i.estimate.memory_kib).sum();

        let mut warnings_count = 0u32;
        let mut critical_count = 0u32;
        for item in &items {
            for note in &item.notes {
                match note.severity {
                    ViolationSeverity::Info => {}
                    ViolationSeverity::Warning => warnings_count = warnings_count.saturating_add(1),
                    ViolationSeverity::Critical => {
                        critical_count = critical_count.saturating_add(1)
                    }
                }
            }
        }

        let mut score = 10_000u32;
        if track == ExecutionTrack::RealtimeMonitor {
            if total_cpu_bps > budget.max_realtime_cpu_bps {
                score = score.saturating_sub(2500);
            }
            if total_latency_samples > budget.max_realtime_chain_latency_samples {
                score = score.saturating_sub(2500);
            }
        } else if total_memory_kib > budget.max_offline_memory_kib {
            score = score.saturating_sub(2000);
        }
        score = score
            .saturating_sub(warnings_count.saturating_mul(200))
            .saturating_sub(critical_count.saturating_mul(1000));

        let mut hasher = Fnv1a64::new();
        hasher.update_str(track_id);
        hasher.update_u8(track.code());
        for item in &items {
            hasher.update_str(&item.plugin_id);
            hasher.update_u8(item.applied_scope.code());
            hasher.update_u8(item.tier.rank());
            hasher.update_u32(item.factor.multiplier());
            hasher.update_u8(item.phase_mode.code());
            hasher.update_u8(item.fallback.code());
            hasher.update_u32(item.estimate.latency_samples);
            hasher.update_u32(item.estimate.cpu_cost_bps);
        }
        let checksum_fnv1a64 = hasher.finish();

        Ok(SessionResolutionPlan {
            track_id: track_id.to_string(),
            track,
            items,
            total_latency_samples,
            total_cpu_bps,
            total_memory_kib,
            compliance_score_bps: score,
            warnings_count,
            critical_count,
            checksum_fnv1a64,
        })
    }

    pub fn capture_snapshot(
        &self,
        label: &str,
        plugin_order: &[&str],
        track_id: &str,
        budget: &SessionBudget,
    ) -> Result<PolicySnapshot, OversamplingError> {
        if label.trim().is_empty() {
            return Err(OversamplingError::EmptyIdentifier { field: "label" });
        }
        let realtime_plan = self.plan_session(
            plugin_order,
            track_id,
            ExecutionTrack::RealtimeMonitor,
            budget,
        )?;
        let offline_plan = self.plan_session(
            plugin_order,
            track_id,
            ExecutionTrack::OfflineBounce,
            budget,
        )?;
        let integrity_checksum =
            PolicySnapshot::compute_integrity_checksum(label, &realtime_plan, &offline_plan);
        Ok(PolicySnapshot {
            label: label.to_string(),
            realtime_plan,
            offline_plan,
            integrity_checksum,
        })
    }
}

#[cfg(test)]
mod tests;
