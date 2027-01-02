use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
    X16,
    X32,
}

impl OversamplingFactor {
    pub fn multiplier(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
            Self::X32 => 32,
        }
    }

    pub fn stages(self) -> u8 {
        match self {
            Self::X1 => 0,
            Self::X2 => 1,
            Self::X4 => 2,
            Self::X8 => 3,
            Self::X16 => 4,
            Self::X32 => 5,
        }
    }

    pub fn from_multiplier(value: u32) -> Result<Self, PolicyError> {
        match value {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            8 => Ok(Self::X8),
            16 => Ok(Self::X16),
            32 => Ok(Self::X32),
            _ => Err(PolicyError::new(
                PolicyIssueCode::InvalidFactor,
                format!("不支持的过采样倍率：{value}，仅允许 1/2/4/8/16/32"),
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::X1 => "1x",
            Self::X2 => "2x",
            Self::X4 => "4x",
            Self::X8 => "8x",
            Self::X16 => "16x",
            Self::X32 => "32x",
        }
    }

    pub fn all() -> Vec<Self> {
        vec![Self::X1, Self::X2, Self::X4, Self::X8, Self::X16, Self::X32]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseMode {
    MinimumPhase,
    LinearPhase,
    Hybrid,
}

impl PhaseMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MinimumPhase => "最小相位",
            Self::LinearPhase => "线性相位",
            Self::Hybrid => "混合相位",
        }
    }

    pub fn has_pre_ringing(self) -> bool {
        matches!(self, Self::LinearPhase | Self::Hybrid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterQuality {
    Draft,
    Standard,
    Mastering,
    Ultra,
}

impl FilterQuality {
    pub fn rank(self) -> u8 {
        match self {
            Self::Draft => 0,
            Self::Standard => 1,
            Self::Mastering => 2,
            Self::Ultra => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Standard => "标准",
            Self::Mastering => "母带",
            Self::Ultra => "极致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperatingContext {
    LiveTracking,
    Mixing,
    Mastering,
    OfflineBounce,
}

impl OperatingContext {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LiveTracking => "实时监听录制",
            Self::Mixing => "混音",
            Self::Mastering => "母带处理",
            Self::OfflineBounce => "离线并轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchTrigger {
    ManualUser,
    PresetRecall,
    BypassToggle,
    ContextChange,
    AutomationLane,
}

impl SwitchTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManualUser => "用户手动切换",
            Self::PresetRecall => "预设召回",
            Self::BypassToggle => "旁通切换",
            Self::ContextChange => "运行场景变更",
            Self::AutomationLane => "自动化包络触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionStrategy {
    HardCut,
    Crossfade,
    DualPathParallel,
    QueuedAtBlockBoundary,
}

impl TransitionStrategy {
    pub fn is_click_free(self) -> bool {
        !matches!(self, Self::HardCut)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::HardCut => "硬切换",
            Self::Crossfade => "交叉淡化",
            Self::DualPathParallel => "双路径并行切换",
            Self::QueuedAtBlockBoundary => "块边界排队切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationMode {
    ImmediateJump,
    RampedDelayLine,
    FrozenBufferAlign,
    PostBounceTrim,
}

impl CompensationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ImmediateJump => "即时跳变补偿",
            Self::RampedDelayLine => "斜坡延迟线平滑补偿",
            Self::FrozenBufferAlign => "冻结缓冲对齐",
            Self::PostBounceTrim => "并轨后裁剪对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCategory {
    Eq,
    Compressor,
    Limiter,
    Saturator,
    Reverb,
    Utility,
}

impl PluginCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "均衡器",
            Self::Compressor => "压缩器",
            Self::Limiter => "限制器",
            Self::Saturator => "饱和失真",
            Self::Reverb => "混响",
            Self::Utility => "工具类",
        }
    }

    pub fn prefers_linear_for_mastering(self) -> bool {
        matches!(self, Self::Eq | Self::Limiter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyIssueCode {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidFactor,
    InvalidFilterSpec,
    InvalidContextBudget,
    InvalidSwitchingPolicy,
    InvalidPluginProfile,
    FilterSpecNotFound,
    ContextBudgetNotFound,
    SwitchingPolicyNotFound,
    PluginNotFound,
    UnsupportedPluginMode,
    AutomationSwitchForbidden,
    PdcLimitExceeded,
    NumericOverflow,
}

impl PolicyIssueCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率非法",
            Self::InvalidBlockSize => "块大小非法",
            Self::InvalidFactor => "过采样倍率非法",
            Self::InvalidFilterSpec => "滤波器规范非法",
            Self::InvalidContextBudget => "场景预算非法",
            Self::InvalidSwitchingPolicy => "切换策略非法",
            Self::InvalidPluginProfile => "插件配置非法",
            Self::FilterSpecNotFound => "未找到滤波器规范",
            Self::ContextBudgetNotFound => "未找到场景预算",
            Self::SwitchingPolicyNotFound => "未找到切换策略",
            Self::PluginNotFound => "未找到插件配置",
            Self::UnsupportedPluginMode => "插件不支持目标模式",
            Self::AutomationSwitchForbidden => "禁止自动化触发模式切换",
            Self::PdcLimitExceeded => "超出延迟补偿上限",
            Self::NumericOverflow => "数值计算溢出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError {
    pub code: PolicyIssueCode,
    pub message: String,
}

impl PolicyError {
    pub fn new(code: PolicyIssueCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.as_str(), self.message)
    }
}

impl Error for PolicyError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterSpec {
    pub factor: OversamplingFactor,
    pub phase_mode: PhaseMode,
    pub quality: FilterQuality,
    pub tap_count: u32,
    pub stopband_attenuation_db: f64,
    pub passband_ripple_db: f64,
    pub transition_band_ratio: f64,
    pub group_delay_samples_at_base: u64,
    pub pre_ringing_samples_at_base: u64,
    pub cpu_cost_weight: f64,
    pub memory_bytes: u64,
}

impl FilterSpec {
    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.factor == OversamplingFactor::X1 {
            if self.group_delay_samples_at_base != 0 || self.pre_ringing_samples_at_base != 0 {
                return Err(PolicyError::new(
                    PolicyIssueCode::InvalidFilterSpec,
                    "1x 直通模式不允许存在群延迟或预振铃采样",
                ));
            }
        } else if self.tap_count == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "过采样倍率大于 1x 时滤波器抽头数必须大于 0",
            ));
        }

        if !self.stopband_attenuation_db.is_finite() || self.stopband_attenuation_db < 0.0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "阻带衰减值必须为非负有限实数",
            ));
        }

        if !self.passband_ripple_db.is_finite() || self.passband_ripple_db < 0.0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "通带纹波值必须为非负有限实数",
            ));
        }

        if !self.transition_band_ratio.is_finite()
            || self.transition_band_ratio <= 0.0
            || self.transition_band_ratio >= 0.5
        {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "过渡带比例必须位于 (0.0, 0.5) 区间",
            ));
        }

        if !self.cpu_cost_weight.is_finite() || self.cpu_cost_weight < 0.0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "处理器开销权重必须为非负有限实数",
            ));
        }

        if self.phase_mode == PhaseMode::MinimumPhase && self.pre_ringing_samples_at_base != 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "最小相位模式不应存在预振铃采样",
            ));
        }

        if self.pre_ringing_samples_at_base > self.group_delay_samples_at_base {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidFilterSpec,
                "预振铃采样数不能超过总群延迟采样数",
            ));
        }

        Ok(())
    }

    pub fn estimated_latency_ms(&self, sample_rate_hz: u32) -> Result<f64, PolicyError> {
        if sample_rate_hz == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSampleRate,
                "采样率必须大于 0",
            ));
        }
        Ok((self.group_delay_samples_at_base as f64) * 1000.0 / (sample_rate_hz as f64))
    }

    pub fn supports_zero_pre_ringing(&self) -> bool {
        self.pre_ringing_samples_at_base == 0
    }

    pub fn is_linear_symmetric(&self) -> bool {
        self.phase_mode == PhaseMode::LinearPhase
            && (self.factor == OversamplingFactor::X1 || self.tap_count % 2 == 1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextBudget {
    pub context: OperatingContext,
    pub max_latency_samples: u64,
    pub max_latency_ms: f64,
    pub max_pre_ringing_samples: u64,
    pub max_cpu_weight: f64,
    pub allow_linear_phase: bool,
    pub preferred_factor: OversamplingFactor,
    pub fallback_factor: OversamplingFactor,
}

impl ContextBudget {
    pub fn validate(&self) -> Result<(), PolicyError> {
        if !self.max_latency_ms.is_finite() || self.max_latency_ms < 0.0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidContextBudget,
                "场景最大延迟毫秒数必须为非负有限实数",
            ));
        }
        if !self.max_cpu_weight.is_finite() || self.max_cpu_weight <= 0.0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidContextBudget,
                "场景最大处理器开销权重必须为正有限实数",
            ));
        }
        if self.fallback_factor.multiplier() > self.preferred_factor.multiplier() {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidContextBudget,
                "降级回退倍率不能高于首选倍率",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchingPolicy {
    pub strategy: TransitionStrategy,
    pub compensation_mode: CompensationMode,
    pub crossfade_samples: u64,
    pub max_delta_samples_per_block: u64,
    pub block_size_samples: u32,
    pub allow_automation_switch: bool,
    pub require_click_free_mute: bool,
    pub preserve_plugin_state: bool,
}

impl SwitchingPolicy {
    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.block_size_samples == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSwitchingPolicy,
                "切换策略块大小必须大于 0",
            ));
        }
        if matches!(
            self.strategy,
            TransitionStrategy::Crossfade | TransitionStrategy::DualPathParallel
        ) && self.crossfade_samples == 0
        {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSwitchingPolicy,
                "交叉淡化或双路径切换策略必须配置大于 0 的淡化采样数",
            ));
        }
        if self.compensation_mode == CompensationMode::RampedDelayLine
            && self.max_delta_samples_per_block == 0
        {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSwitchingPolicy,
                "斜坡延迟线补偿必须配置每块最大步进采样数",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginOversamplingProfile {
    pub plugin_id: String,
    pub plugin_name: String,
    pub category: PluginCategory,
    pub supported_factors: BTreeSet<OversamplingFactor>,
    pub supported_phases: BTreeSet<PhaseMode>,
    pub default_factor: OversamplingFactor,
    pub default_phase: PhaseMode,
    pub nonlinear_harmonic_risk: f64,
    pub supports_dual_path_transition: bool,
    pub base_internal_latency_samples: u64,
}

impl PluginOversamplingProfile {
    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.plugin_id.trim().is_empty() {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件标识不能为空",
            ));
        }
        if self.plugin_name.trim().is_empty() {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件名称不能为空",
            ));
        }
        if self.supported_factors.is_empty() {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件必须至少支持一种过采样倍率",
            ));
        }
        if self.supported_phases.is_empty() {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件必须至少支持一种相位模式",
            ));
        }
        if !self.supported_factors.contains(&self.default_factor) {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件默认过采样倍率必须位于支持列表中",
            ));
        }
        if !self.supported_phases.contains(&self.default_phase) {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "插件默认相位模式必须位于支持列表中",
            ));
        }
        if !self.nonlinear_harmonic_risk.is_finite()
            || self.nonlinear_harmonic_risk < 0.0
            || self.nonlinear_harmonic_risk > 1.0
        {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidPluginProfile,
                "非线性谐波混叠风险必须位于 [0.0, 1.0] 区间",
            ));
        }
        Ok(())
    }

    pub fn supports(&self, factor: OversamplingFactor, phase: PhaseMode) -> bool {
        self.supported_factors.contains(&factor) && self.supported_phases.contains(&phase)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchRequest {
    pub plugin_id: String,
    pub context: OperatingContext,
    pub trigger: SwitchTrigger,
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub current_factor: OversamplingFactor,
    pub current_phase: PhaseMode,
    pub current_quality: FilterQuality,
    pub target_factor: OversamplingFactor,
    pub target_phase: PhaseMode,
    pub target_quality: FilterQuality,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyCompensationPlan {
    pub from_factor: OversamplingFactor,
    pub to_factor: OversamplingFactor,
    pub from_phase: PhaseMode,
    pub to_phase: PhaseMode,
    pub from_total_latency_samples: u64,
    pub to_total_latency_samples: u64,
    pub latency_delta_samples: i64,
    pub strategy: TransitionStrategy,
    pub compensation_mode: CompensationMode,
    pub crossfade_samples: u64,
    pub ramp_blocks_required: u64,
    pub align_buffer_samples: u64,
    pub click_free: bool,
    pub pdc_update_required: bool,
    pub phase_alignment_preserved: bool,
    pub estimated_transient_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolicyDecision {
    pub plugin_id: String,
    pub approved: bool,
    pub effective_factor: OversamplingFactor,
    pub effective_phase: PhaseMode,
    pub effective_quality: FilterQuality,
    pub degraded: bool,
    pub compensation_plan: LatencyCompensationPlan,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainLatencyEntry {
    pub slot_index: u32,
    pub plugin_id: String,
    pub bypassed: bool,
    pub base_latency_samples: u64,
    pub oversampling_latency_samples: u64,
    pub total_latency_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainLatencySummary {
    pub track_id: String,
    pub entries: Vec<ChainLatencyEntry>,
    pub max_single_latency_samples: u64,
    pub total_chain_latency_samples: u64,
    pub pdc_headroom_samples: u64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OversamplingPolicySpec {
    pub spec_version: String,
    pub sample_rate_hz: u32,
    pub default_block_size: u32,
    pub filter_specs: BTreeMap<(OversamplingFactor, PhaseMode, FilterQuality), FilterSpec>,
    pub context_budgets: BTreeMap<OperatingContext, ContextBudget>,
    pub switching_policies: BTreeMap<OperatingContext, SwitchingPolicy>,
    pub plugin_profiles: BTreeMap<String, PluginOversamplingProfile>,
    pub global_pdc_limit_samples: u64,
    pub audit_history: Vec<PolicyDecision>,
}

fn build_default_filter_spec(
    factor: OversamplingFactor,
    phase_mode: PhaseMode,
    quality: FilterQuality,
) -> FilterSpec {
    let stages = factor.stages() as u64;
    if factor == OversamplingFactor::X1 {
        return FilterSpec {
            factor,
            phase_mode,
            quality,
            tap_count: 1,
            stopband_attenuation_db: 144.0,
            passband_ripple_db: 0.0,
            transition_band_ratio: 0.25,
            group_delay_samples_at_base: 0,
            pre_ringing_samples_at_base: 0,
            cpu_cost_weight: 0.0,
            memory_bytes: 0,
        };
    }

    let q_mul = match quality {
        FilterQuality::Draft => 1u64,
        FilterQuality::Standard => 2u64,
        FilterQuality::Mastering => 4u64,
        FilterQuality::Ultra => 8u64,
    };

    let (stopband, ripple, transition, phase_cpu_factor) = match quality {
        FilterQuality::Draft => (72.0, 0.05, 0.18, 0.8),
        FilterQuality::Standard => (96.0, 0.01, 0.12, 1.0),
        FilterQuality::Mastering => (120.0, 0.002, 0.08, 1.35),
        FilterQuality::Ultra => (140.0, 0.0005, 0.05, 1.9),
    };

    let tap_count = ((16 * q_mul + 1) * stages.max(1)).min(u32::MAX as u64) as u32;
    let odd_tap_count = if tap_count % 2 == 0 {
        tap_count + 1
    } else {
        tap_count
    };

    let (group_delay, pre_ringing, phase_weight) = match phase_mode {
        PhaseMode::MinimumPhase => (stages * (3 * q_mul), 0, 1.0),
        PhaseMode::LinearPhase => {
            let gd = stages * (8 * q_mul);
            (gd, gd / 2, 1.65)
        }
        PhaseMode::Hybrid => {
            let gd = stages * (5 * q_mul);
            (gd, gd / 4, 1.3)
        }
    };

    let cpu_cost_weight = (factor.multiplier() as f64) * 0.35 * phase_cpu_factor * phase_weight;
    let memory_bytes = (odd_tap_count as u64) * 8 * (factor.multiplier() as u64);

    FilterSpec {
        factor,
        phase_mode,
        quality,
        tap_count: odd_tap_count,
        stopband_attenuation_db: stopband,
        passband_ripple_db: ripple,
        transition_band_ratio: transition,
        group_delay_samples_at_base: group_delay,
        pre_ringing_samples_at_base: pre_ringing,
        cpu_cost_weight,
        memory_bytes,
    }
}

fn build_default_context_budgets() -> BTreeMap<OperatingContext, ContextBudget> {
    let mut map = BTreeMap::new();
    map.insert(
        OperatingContext::LiveTracking,
        ContextBudget {
            context: OperatingContext::LiveTracking,
            max_latency_samples: 64,
            max_latency_ms: 1.5,
            max_pre_ringing_samples: 0,
            max_cpu_weight: 2.5,
            allow_linear_phase: false,
            preferred_factor: OversamplingFactor::X2,
            fallback_factor: OversamplingFactor::X1,
        },
    );
    map.insert(
        OperatingContext::Mixing,
        ContextBudget {
            context: OperatingContext::Mixing,
            max_latency_samples: 512,
            max_latency_ms: 12.0,
            max_pre_ringing_samples: 128,
            max_cpu_weight: 10.0,
            allow_linear_phase: true,
            preferred_factor: OversamplingFactor::X4,
            fallback_factor: OversamplingFactor::X2,
        },
    );
    map.insert(
        OperatingContext::Mastering,
        ContextBudget {
            context: OperatingContext::Mastering,
            max_latency_samples: 4096,
            max_latency_ms: 95.0,
            max_pre_ringing_samples: 2048,
            max_cpu_weight: 40.0,
            allow_linear_phase: true,
            preferred_factor: OversamplingFactor::X8,
            fallback_factor: OversamplingFactor::X4,
        },
    );
    map.insert(
        OperatingContext::OfflineBounce,
        ContextBudget {
            context: OperatingContext::OfflineBounce,
            max_latency_samples: 32768,
            max_latency_ms: 750.0,
            max_pre_ringing_samples: 16384,
            max_cpu_weight: 256.0,
            allow_linear_phase: true,
            preferred_factor: OversamplingFactor::X16,
            fallback_factor: OversamplingFactor::X4,
        },
    );
    map
}

fn build_default_switching_policies(
    default_block_size: u32,
) -> BTreeMap<OperatingContext, SwitchingPolicy> {
    let mut map = BTreeMap::new();
    map.insert(
        OperatingContext::LiveTracking,
        SwitchingPolicy {
            strategy: TransitionStrategy::Crossfade,
            compensation_mode: CompensationMode::RampedDelayLine,
            crossfade_samples: 128,
            max_delta_samples_per_block: 16,
            block_size_samples: default_block_size,
            allow_automation_switch: false,
            require_click_free_mute: true,
            preserve_plugin_state: true,
        },
    );
    map.insert(
        OperatingContext::Mixing,
        SwitchingPolicy {
            strategy: TransitionStrategy::DualPathParallel,
            compensation_mode: CompensationMode::RampedDelayLine,
            crossfade_samples: 256,
            max_delta_samples_per_block: 64,
            block_size_samples: default_block_size,
            allow_automation_switch: false,
            require_click_free_mute: true,
            preserve_plugin_state: true,
        },
    );
    map.insert(
        OperatingContext::Mastering,
        SwitchingPolicy {
            strategy: TransitionStrategy::DualPathParallel,
            compensation_mode: CompensationMode::FrozenBufferAlign,
            crossfade_samples: 512,
            max_delta_samples_per_block: 128,
            block_size_samples: default_block_size,
            allow_automation_switch: false,
            require_click_free_mute: true,
            preserve_plugin_state: true,
        },
    );
    map.insert(
        OperatingContext::OfflineBounce,
        SwitchingPolicy {
            strategy: TransitionStrategy::QueuedAtBlockBoundary,
            compensation_mode: CompensationMode::PostBounceTrim,
            crossfade_samples: 0,
            max_delta_samples_per_block: 0,
            block_size_samples: default_block_size,
            allow_automation_switch: true,
            require_click_free_mute: false,
            preserve_plugin_state: true,
        },
    );
    map
}

impl OversamplingPolicySpec {
    pub fn new_default(sample_rate_hz: u32, default_block_size: u32) -> Result<Self, PolicyError> {
        if sample_rate_hz == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSampleRate,
                "采样率必须大于 0",
            ));
        }
        if default_block_size == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidBlockSize,
                "默认块大小必须大于 0",
            ));
        }

        let mut filter_specs = BTreeMap::new();
        let phases = [
            PhaseMode::MinimumPhase,
            PhaseMode::LinearPhase,
            PhaseMode::Hybrid,
        ];
        let qualities = [
            FilterQuality::Draft,
            FilterQuality::Standard,
            FilterQuality::Mastering,
            FilterQuality::Ultra,
        ];

        for factor in OversamplingFactor::all() {
            for phase in phases {
                for quality in qualities {
                    let spec = build_default_filter_spec(factor, phase, quality);
                    filter_specs.insert((factor, phase, quality), spec);
                }
            }
        }

        Ok(Self {
            spec_version: "1.0.0".to_string(),
            sample_rate_hz,
            default_block_size,
            filter_specs,
            context_budgets: build_default_context_budgets(),
            switching_policies: build_default_switching_policies(default_block_size),
            plugin_profiles: BTreeMap::new(),
            global_pdc_limit_samples: 65536,
            audit_history: Vec::new(),
        })
    }

    pub fn register_filter_spec(&mut self, spec: FilterSpec) -> Result<(), PolicyError> {
        spec.validate()?;
        self.filter_specs
            .insert((spec.factor, spec.phase_mode, spec.quality), spec);
        Ok(())
    }

    pub fn register_plugin(
        &mut self,
        profile: PluginOversamplingProfile,
    ) -> Result<(), PolicyError> {
        profile.validate()?;
        self.plugin_profiles
            .insert(profile.plugin_id.clone(), profile);
        Ok(())
    }

    pub fn set_context_budget(&mut self, budget: ContextBudget) -> Result<(), PolicyError> {
        budget.validate()?;
        self.context_budgets.insert(budget.context, budget);
        Ok(())
    }

    pub fn set_switching_policy(
        &mut self,
        context: OperatingContext,
        policy: SwitchingPolicy,
    ) -> Result<(), PolicyError> {
        policy.validate()?;
        self.switching_policies.insert(context, policy);
        Ok(())
    }

    pub fn lookup_filter_spec(
        &self,
        factor: OversamplingFactor,
        phase: PhaseMode,
        quality: FilterQuality,
    ) -> Result<&FilterSpec, PolicyError> {
        self.filter_specs
            .get(&(factor, phase, quality))
            .ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::FilterSpecNotFound,
                    format!(
                        "未找到滤波器规范：倍率={}，相位={}，质量={}",
                        factor.as_str(),
                        phase.as_str(),
                        quality.as_str()
                    ),
                )
            })
    }

    pub fn validate(&self) -> Result<(), Vec<PolicyError>> {
        let mut errors = Vec::new();
        if self.sample_rate_hz == 0 {
            errors.push(PolicyError::new(
                PolicyIssueCode::InvalidSampleRate,
                "策略规范采样率必须大于 0",
            ));
        }
        if self.default_block_size == 0 {
            errors.push(PolicyError::new(
                PolicyIssueCode::InvalidBlockSize,
                "策略规范默认块大小必须大于 0",
            ));
        }
        if self.global_pdc_limit_samples == 0 {
            errors.push(PolicyError::new(
                PolicyIssueCode::PdcLimitExceeded,
                "全局延迟补偿上限必须大于 0",
            ));
        }
        for spec in self.filter_specs.values() {
            if let Err(err) = spec.validate() {
                errors.push(err);
            }
        }
        for budget in self.context_budgets.values() {
            if let Err(err) = budget.validate() {
                errors.push(err);
            }
        }
        for policy in self.switching_policies.values() {
            if let Err(err) = policy.validate() {
                errors.push(err);
            }
        }
        for profile in self.plugin_profiles.values() {
            if let Err(err) = profile.validate() {
                errors.push(err);
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn recommend_for_context(
        &self,
        plugin_id: &str,
        context: OperatingContext,
    ) -> Result<(OversamplingFactor, PhaseMode, FilterQuality), PolicyError> {
        let profile = self.plugin_profiles.get(plugin_id).ok_or_else(|| {
            PolicyError::new(
                PolicyIssueCode::PluginNotFound,
                format!("未注册插件：{plugin_id}"),
            )
        })?;
        let budget = self.context_budgets.get(&context).ok_or_else(|| {
            PolicyError::new(
                PolicyIssueCode::ContextBudgetNotFound,
                format!("未配置场景预算：{}", context.as_str()),
            )
        })?;

        let desired_phase = match context {
            OperatingContext::LiveTracking => PhaseMode::MinimumPhase,
            OperatingContext::Mixing => {
                if profile.nonlinear_harmonic_risk >= 0.7 {
                    PhaseMode::Hybrid
                } else {
                    PhaseMode::MinimumPhase
                }
            }
            OperatingContext::Mastering | OperatingContext::OfflineBounce => {
                if profile.category.prefers_linear_for_mastering()
                    && profile.supported_phases.contains(&PhaseMode::LinearPhase)
                {
                    PhaseMode::LinearPhase
                } else {
                    profile.default_phase
                }
            }
        };

        let phase = if !budget.allow_linear_phase && desired_phase == PhaseMode::LinearPhase {
            if profile.supported_phases.contains(&PhaseMode::MinimumPhase) {
                PhaseMode::MinimumPhase
            } else {
                profile.default_phase
            }
        } else if profile.supported_phases.contains(&desired_phase) {
            desired_phase
        } else if profile.supported_phases.contains(&PhaseMode::MinimumPhase) {
            PhaseMode::MinimumPhase
        } else {
            profile.default_phase
        };

        let quality = match context {
            OperatingContext::LiveTracking => FilterQuality::Draft,
            OperatingContext::Mixing => FilterQuality::Standard,
            OperatingContext::Mastering => FilterQuality::Mastering,
            OperatingContext::OfflineBounce => FilterQuality::Ultra,
        };

        let mut candidate_factors: Vec<OversamplingFactor> =
            profile.supported_factors.iter().copied().collect();
        candidate_factors.sort_by(|a, b| b.multiplier().cmp(&a.multiplier()));

        let max_target_mul = if profile.nonlinear_harmonic_risk >= 0.8
            && matches!(
                context,
                OperatingContext::Mastering | OperatingContext::OfflineBounce
            ) {
            budget.preferred_factor.multiplier().saturating_mul(2)
        } else {
            budget.preferred_factor.multiplier()
        };

        for factor in candidate_factors {
            if factor.multiplier() > max_target_mul {
                continue;
            }
            if let Ok(spec) = self.lookup_filter_spec(factor, phase, quality) {
                let lat_ms = spec.estimated_latency_ms(self.sample_rate_hz)?;
                let total_lat = profile
                    .base_internal_latency_samples
                    .saturating_add(spec.group_delay_samples_at_base);
                if total_lat <= budget.max_latency_samples
                    && lat_ms <= budget.max_latency_ms
                    && spec.pre_ringing_samples_at_base <= budget.max_pre_ringing_samples
                    && spec.cpu_cost_weight <= budget.max_cpu_weight
                {
                    return Ok((factor, phase, quality));
                }
            }
        }

        Ok((
            if profile.supported_factors.contains(&budget.fallback_factor) {
                budget.fallback_factor
            } else {
                profile.default_factor
            },
            phase,
            FilterQuality::Draft,
        ))
    }

    pub fn build_compensation_plan(
        &self,
        request: &SwitchRequest,
        from_spec: &FilterSpec,
        to_spec: &FilterSpec,
        plugin: &PluginOversamplingProfile,
    ) -> Result<LatencyCompensationPlan, PolicyError> {
        let policy = self
            .switching_policies
            .get(&request.context)
            .ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::SwitchingPolicyNotFound,
                    format!("未配置切换策略：{}", request.context.as_str()),
                )
            })?;

        let from_total = plugin
            .base_internal_latency_samples
            .checked_add(from_spec.group_delay_samples_at_base)
            .ok_or_else(|| {
                PolicyError::new(PolicyIssueCode::NumericOverflow, "源总延迟计算溢出")
            })?;

        let to_total = plugin
            .base_internal_latency_samples
            .checked_add(to_spec.group_delay_samples_at_base)
            .ok_or_else(|| {
                PolicyError::new(PolicyIssueCode::NumericOverflow, "目标总延迟计算溢出")
            })?;

        let delta = (to_total as i128) - (from_total as i128);
        let delta_i64 = i64::try_from(delta)
            .map_err(|_| PolicyError::new(PolicyIssueCode::NumericOverflow, "延迟差值超出范围"))?;
        let abs_delta = delta_i64.unsigned_abs();

        let strategy = if policy.strategy == TransitionStrategy::DualPathParallel
            && !plugin.supports_dual_path_transition
        {
            TransitionStrategy::Crossfade
        } else {
            policy.strategy
        };

        let ramp_blocks_required = if policy.compensation_mode == CompensationMode::RampedDelayLine
            && policy.max_delta_samples_per_block > 0
            && abs_delta > 0
        {
            abs_delta.div_ceil(policy.max_delta_samples_per_block)
        } else {
            0
        };

        let align_buffer_samples = match strategy {
            TransitionStrategy::DualPathParallel => from_total.max(to_total),
            TransitionStrategy::Crossfade => abs_delta,
            TransitionStrategy::QueuedAtBlockBoundary => {
                let bs = request.block_size_samples.max(1) as u64;
                abs_delta.div_ceil(bs).saturating_mul(bs)
            }
            TransitionStrategy::HardCut => 0,
        };

        let effective_crossfade = match strategy {
            TransitionStrategy::Crossfade | TransitionStrategy::DualPathParallel => {
                policy.crossfade_samples
            }
            TransitionStrategy::HardCut | TransitionStrategy::QueuedAtBlockBoundary => 0,
        };

        let transient_samples = effective_crossfade
            .max(ramp_blocks_required.saturating_mul(request.block_size_samples.max(1) as u64));
        let estimated_transient_ms = if request.sample_rate_hz > 0 {
            (transient_samples as f64) * 1000.0 / (request.sample_rate_hz as f64)
        } else {
            0.0
        };

        let phase_alignment_preserved = from_spec.phase_mode == to_spec.phase_mode
            || (from_spec.phase_mode == PhaseMode::LinearPhase
                && to_spec.phase_mode == PhaseMode::LinearPhase)
            || strategy == TransitionStrategy::DualPathParallel;

        Ok(LatencyCompensationPlan {
            from_factor: from_spec.factor,
            to_factor: to_spec.factor,
            from_phase: from_spec.phase_mode,
            to_phase: to_spec.phase_mode,
            from_total_latency_samples: from_total,
            to_total_latency_samples: to_total,
            latency_delta_samples: delta_i64,
            strategy,
            compensation_mode: policy.compensation_mode,
            crossfade_samples: effective_crossfade,
            ramp_blocks_required,
            align_buffer_samples,
            click_free: strategy.is_click_free() || abs_delta == 0,
            pdc_update_required: delta_i64 != 0,
            phase_alignment_preserved,
            estimated_transient_ms,
        })
    }

    pub fn evaluate_switch(
        &mut self,
        request: &SwitchRequest,
    ) -> Result<PolicyDecision, PolicyError> {
        if request.sample_rate_hz == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidSampleRate,
                "切换请求采样率必须大于 0",
            ));
        }
        if request.block_size_samples == 0 {
            return Err(PolicyError::new(
                PolicyIssueCode::InvalidBlockSize,
                "切换请求块大小必须大于 0",
            ));
        }

        let plugin = self
            .plugin_profiles
            .get(&request.plugin_id)
            .cloned()
            .ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::PluginNotFound,
                    format!("未注册插件：{}", request.plugin_id),
                )
            })?;

        let budget = self
            .context_budgets
            .get(&request.context)
            .cloned()
            .ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::ContextBudgetNotFound,
                    format!("未配置场景预算：{}", request.context.as_str()),
                )
            })?;

        let policy = self
            .switching_policies
            .get(&request.context)
            .cloned()
            .ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::SwitchingPolicyNotFound,
                    format!("未配置切换策略：{}", request.context.as_str()),
                )
            })?;

        if request.trigger == SwitchTrigger::AutomationLane && !policy.allow_automation_switch {
            return Err(PolicyError::new(
                PolicyIssueCode::AutomationSwitchForbidden,
                format!(
                    "当前场景「{}」禁止通过自动化包络切换过采样策略",
                    request.context.as_str()
                ),
            ));
        }

        if !plugin.supports(request.current_factor, request.current_phase) {
            return Err(PolicyError::new(
                PolicyIssueCode::UnsupportedPluginMode,
                format!(
                    "插件「{}」不支持当前模式：{}/{}",
                    plugin.plugin_name,
                    request.current_factor.as_str(),
                    request.current_phase.as_str()
                ),
            ));
        }

        let mut reasons = Vec::new();
        let mut warnings = Vec::new();
        let mut degraded = false;

        let mut effective_factor = request.target_factor;
        let mut effective_phase = request.target_phase;
        let mut effective_quality = request.target_quality;

        if !plugin.supports(effective_factor, effective_phase) {
            effective_factor = plugin.default_factor;
            effective_phase = plugin.default_phase;
            degraded = true;
            warnings.push(format!(
                "插件不支持目标组合，已回退至默认模式 {}/{}",
                effective_factor.as_str(),
                effective_phase.as_str()
            ));
        }

        if !budget.allow_linear_phase && effective_phase == PhaseMode::LinearPhase {
            if plugin.supported_phases.contains(&PhaseMode::MinimumPhase) {
                effective_phase = PhaseMode::MinimumPhase;
                degraded = true;
                reasons.push(format!(
                    "场景「{}」禁用线性相位，已自动降级为最小相位",
                    request.context.as_str()
                ));
            } else {
                warnings.push("插件仅支持线性相位，无法在实时场景降级为最小相位".to_string());
            }
        }

        let from_spec = self
            .lookup_filter_spec(
                request.current_factor,
                request.current_phase,
                request.current_quality,
            )?
            .clone();

        let mut target_spec = self
            .lookup_filter_spec(effective_factor, effective_phase, effective_quality)?
            .clone();

        let total_latency = plugin
            .base_internal_latency_samples
            .saturating_add(target_spec.group_delay_samples_at_base);
        let lat_ms = target_spec.estimated_latency_ms(request.sample_rate_hz)?;

        let violates_budget = total_latency > budget.max_latency_samples
            || lat_ms > budget.max_latency_ms
            || target_spec.pre_ringing_samples_at_base > budget.max_pre_ringing_samples
            || target_spec.cpu_cost_weight > budget.max_cpu_weight;

        if violates_budget {
            degraded = true;
            let (rec_factor, rec_phase, rec_quality) =
                self.recommend_for_context(&plugin.plugin_id, request.context)?;
            effective_factor = rec_factor;
            effective_phase = rec_phase;
            effective_quality = rec_quality;
            target_spec = self
                .lookup_filter_spec(effective_factor, effective_phase, effective_quality)?
                .clone();
            reasons.push(format!(
                "目标配置超出场景「{}」预算，已收敛为 {}/{}/{}",
                request.context.as_str(),
                effective_factor.as_str(),
                effective_phase.as_str(),
                effective_quality.as_str()
            ));
        }

        let effective_total = plugin
            .base_internal_latency_samples
            .saturating_add(target_spec.group_delay_samples_at_base);

        if effective_total > self.global_pdc_limit_samples {
            return Err(PolicyError::new(
                PolicyIssueCode::PdcLimitExceeded,
                format!(
                    "插件「{}」总延迟 {} 采样超出全局延迟补偿上限 {} 采样",
                    plugin.plugin_name, effective_total, self.global_pdc_limit_samples
                ),
            ));
        }

        if policy.strategy == TransitionStrategy::DualPathParallel
            && !plugin.supports_dual_path_transition
        {
            warnings.push("插件不支持双路径并行切换，已回退为交叉淡化切换".to_string());
        }

        let compensation_plan =
            self.build_compensation_plan(request, &from_spec, &target_spec, &plugin)?;

        if compensation_plan.pdc_update_required {
            reasons.push(format!(
                "切换将引起 {} 采样延迟变化，需更新全局延迟补偿",
                compensation_plan.latency_delta_samples
            ));
        }

        if !compensation_plan.phase_alignment_preserved {
            warnings.push("切换跨越不同相位模式，可能引入瞬态相位对齐差异".to_string());
        }

        let approved = !policy.require_click_free_mute || compensation_plan.click_free;
        if !approved {
            reasons.push("当前策略要求无爆音切换，但计划为硬切换且存在延迟跳变".to_string());
        }

        let decision = PolicyDecision {
            plugin_id: request.plugin_id.clone(),
            approved,
            effective_factor,
            effective_phase,
            effective_quality,
            degraded,
            compensation_plan,
            reasons,
            warnings,
        };

        self.audit_history.push(decision.clone());
        Ok(decision)
    }

    pub fn compute_chain_latency(
        &self,
        track_id: &str,
        slot_selections: &[(
            u32,
            String,
            bool,
            OversamplingFactor,
            PhaseMode,
            FilterQuality,
        )],
        context: OperatingContext,
    ) -> Result<ChainLatencySummary, PolicyError> {
        let budget = self.context_budgets.get(&context).ok_or_else(|| {
            PolicyError::new(
                PolicyIssueCode::ContextBudgetNotFound,
                format!("未配置场景预算：{}", context.as_str()),
            )
        })?;

        let mut entries = Vec::with_capacity(slot_selections.len());
        let mut max_single = 0u64;
        let mut total_chain = 0u64;

        for (slot_index, plugin_id, bypassed, factor, phase, quality) in slot_selections {
            let profile = self.plugin_profiles.get(plugin_id).ok_or_else(|| {
                PolicyError::new(
                    PolicyIssueCode::PluginNotFound,
                    format!("未注册插件：{plugin_id}"),
                )
            })?;

            let os_latency = if *bypassed {
                0
            } else {
                self.lookup_filter_spec(*factor, *phase, *quality)?
                    .group_delay_samples_at_base
            };
            let base_latency = if *bypassed {
                0
            } else {
                profile.base_internal_latency_samples
            };
            let slot_total = base_latency.saturating_add(os_latency);

            max_single = max_single.max(slot_total);
            total_chain = total_chain.saturating_add(slot_total);

            entries.push(ChainLatencyEntry {
                slot_index: *slot_index,
                plugin_id: plugin_id.clone(),
                bypassed: *bypassed,
                base_latency_samples: base_latency,
                oversampling_latency_samples: os_latency,
                total_latency_samples: slot_total,
            });
        }

        let pdc_headroom_samples = self.global_pdc_limit_samples.saturating_sub(total_chain);
        let within_budget = total_chain <= budget.max_latency_samples
            && total_chain <= self.global_pdc_limit_samples;

        Ok(ChainLatencySummary {
            track_id: track_id.to_string(),
            entries,
            max_single_latency_samples: max_single,
            total_chain_latency_samples: total_chain,
            pdc_headroom_samples,
            within_budget,
        })
    }

    pub fn compute_parallel_alignment_delays(
        &self,
        branches: &BTreeMap<String, u64>,
    ) -> BTreeMap<String, u64> {
        let max_latency = branches.values().copied().max().unwrap_or(0);
        let mut delays = BTreeMap::new();
        for (name, latency) in branches {
            delays.insert(name.clone(), max_latency.saturating_sub(*latency));
        }
        delays
    }

    pub fn export_snapshot_summary(&self) -> String {
        format!(
            "过采样策略规范版本={} 采样率={}Hz 默认块={} 滤波器条目={} 场景预算={} 切换策略={} 已注册插件={} 审计记录={}",
            self.spec_version,
            self.sample_rate_hz,
            self.default_block_size,
            self.filter_specs.len(),
            self.context_budgets.len(),
            self.switching_policies.len(),
            self.plugin_profiles.len(),
            self.audit_history.len(),
        )
    }
}

#[cfg(test)]
mod tests;
