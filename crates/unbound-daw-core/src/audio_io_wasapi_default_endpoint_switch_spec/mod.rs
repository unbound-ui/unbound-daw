use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_DEBOUNCE_WINDOW_MS: u64 = 120;
const DEFAULT_MAX_MIGRATION_ATTEMPTS: u32 = 3;
const DEFAULT_CROSSFADE_FRAMES: u32 = 256;
const DEFAULT_DRAIN_TIMEOUT_MS: u64 = 80;
const DEFAULT_MAX_HISTORY_LEN: usize = 64;
const RT_GLITCH_BUDGET_US: u64 = 15_000;
const HUNDRED_NS_PER_SECOND: u64 = 10_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiDataFlow {
    Render,
    Capture,
}

impl WasapiDataFlow {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Render => "渲染输出",
            Self::Capture => "采集输入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiRole {
    Console,
    Multimedia,
    Communications,
}

impl WasapiRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Console => "控制台默认",
            Self::Multimedia => "多媒体默认",
            Self::Communications => "通信默认",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

impl WasapiShareMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Shared => "共享模式",
            Self::Exclusive => "独占模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiSampleFormat {
    Pcm16,
    Pcm24In32,
    Pcm32Int,
    Float32,
}

impl WasapiSampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24In32 | Self::Pcm32Int | Self::Float32 => 4,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pcm16 => "16 位定点整数",
            Self::Pcm24In32 => "24 位对齐 32 位容器",
            Self::Pcm32Int => "32 位定点整数",
            Self::Float32 => "32 位浮点",
        }
    }

    fn priority_rank(self) -> u8 {
        match self {
            Self::Float32 => 4,
            Self::Pcm32Int => 3,
            Self::Pcm24In32 => 2,
            Self::Pcm16 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiEndpointState {
    Active,
    Disabled,
    NotPresent,
    Unplugged,
}

impl WasapiEndpointState {
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Active)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "可用",
            Self::Disabled => "已禁用",
            Self::NotPresent => "不存在",
            Self::Unplugged => "已拔出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchError {
    EmptyEndpointId,
    EmptyFriendlyName,
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBufferFrames {
        frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    InvalidPeriodRange {
        min_frames: u32,
        max_frames: u32,
    },
    EmptySupportedSet(&'static str),
    DuplicateEndpoint(String),
    EndpointNotFound(String),
    EndpointUnavailable {
        endpoint_id: String,
        state: WasapiEndpointState,
    },
    FlowMismatch {
        endpoint_id: String,
        expected: WasapiDataFlow,
        actual: WasapiDataFlow,
    },
    NoCompatibleFormat {
        endpoint_id: String,
        detail: String,
    },
    ExclusiveModeForbidden {
        endpoint_id: String,
    },
    InvalidPhase {
        expected: &'static str,
        actual: MigrationPhase,
    },
    NoActiveStream,
    NoPendingEvent,
    NoActivePlan,
    InvalidPolicy(String),
    RollbackUnavailable,
    CrossfadeTooLong {
        crossfade_frames: u32,
        max_allowed: u32,
    },
}

impl SwitchError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyEndpointId => "端点标识符不能为空".to_string(),
            Self::EmptyFriendlyName => "端点显示名称不能为空".to_string(),
            Self::InvalidSampleRate(rate) => format!("采样率无效：{} 赫兹，必须大于 0", rate),
            Self::InvalidChannelCount(ch) => format!("声道数无效：{}，必须在 1 至 64 之间", ch),
            Self::InvalidBufferFrames {
                frames,
                min_frames,
                max_frames,
            } => format!(
                "缓冲帧数 {} 超出有效范围 [{}, {}]",
                frames, min_frames, max_frames
            ),
            Self::InvalidPeriodRange {
                min_frames,
                max_frames,
            } => format!(
                "周期帧数范围无效：最小值 {} 大于最大值 {} 或包含 0",
                min_frames, max_frames
            ),
            Self::EmptySupportedSet(field) => format!("端点能力集合不能为空：{}", field),
            Self::DuplicateEndpoint(id) => format!("端点已存在，禁止重复注册：{}", id),
            Self::EndpointNotFound(id) => format!("未找到指定音频端点：{}", id),
            Self::EndpointUnavailable { endpoint_id, state } => {
                format!(
                    "音频端点 {} 当前不可用，状态为{}",
                    endpoint_id,
                    state.label_zh()
                )
            }
            Self::FlowMismatch {
                endpoint_id,
                expected,
                actual,
            } => format!(
                "端点 {} 数据流方向不匹配：期望{}，实际{}",
                endpoint_id,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::NoCompatibleFormat {
                endpoint_id,
                detail,
            } => format!("端点 {} 无兼容音频格式：{}", endpoint_id, detail),
            Self::ExclusiveModeForbidden { endpoint_id } => {
                format!(
                    "端点 {} 不支持独占模式且策略禁止降级至共享模式",
                    endpoint_id
                )
            }
            Self::InvalidPhase { expected, actual } => {
                format!(
                    "热迁移状态机阶段无效：期望{}，当前处于{}",
                    expected,
                    actual.label_zh()
                )
            }
            Self::NoActiveStream => "当前没有已激活的音频流，无法执行热迁移操作".to_string(),
            Self::NoPendingEvent => "当前没有待处理的默认端点切换事件".to_string(),
            Self::NoActivePlan => "当前没有正在执行的迁移计划".to_string(),
            Self::InvalidPolicy(reason) => format!("端点切换策略配置无效：{}", reason),
            Self::RollbackUnavailable => "回滚目标端点不可用或不存在".to_string(),
            Self::CrossfadeTooLong {
                crossfade_frames,
                max_allowed,
            } => format!("淡入淡出帧数 {} 超出上限 {}", crossfade_frames, max_allowed),
        }
    }
}

impl fmt::Display for SwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_format: WasapiSampleFormat,
    pub buffer_frames: u32,
    pub share_mode: WasapiShareMode,
    pub channel_mask: u32,
    pub period_100ns: u64,
}

impl AudioStreamFormat {
    pub fn validate(&self) -> Result<(), SwitchError> {
        if self.sample_rate_hz == 0 {
            return Err(SwitchError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(SwitchError::InvalidChannelCount(self.channels));
        }
        if self.buffer_frames == 0 {
            return Err(SwitchError::InvalidBufferFrames {
                frames: self.buffer_frames,
                min_frames: 1,
                max_frames: 65_536,
            });
        }
        Ok(())
    }

    pub fn frame_size_bytes(&self) -> usize {
        self.sample_format
            .bytes_per_sample()
            .saturating_mul(self.channels as usize)
    }

    pub fn block_duration_us(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        (self.buffer_frames as u64)
            .saturating_mul(1_000_000)
            .saturating_div(self.sample_rate_hz as u64)
    }

    pub fn exact_match(&self, other: &Self) -> bool {
        self.sample_rate_hz == other.sample_rate_hz
            && self.channels == other.channels
            && self.sample_format == other.sample_format
            && self.share_mode == other.share_mode
    }

    pub fn requires_resampling(&self, target: &Self) -> bool {
        self.sample_rate_hz != target.sample_rate_hz
    }

    pub fn requires_channel_remap(&self, target: &Self) -> bool {
        self.channels != target.channels
    }
}

pub fn compute_period_100ns(frames: u32, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    (frames as u64)
        .saturating_mul(HUNDRED_NS_PER_SECOND)
        .saturating_div(sample_rate_hz as u64)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointCapabilities {
    pub endpoint_id: String,
    pub friendly_name: String,
    pub flow: WasapiDataFlow,
    pub state: WasapiEndpointState,
    pub mix_format: AudioStreamFormat,
    pub supported_rates_hz: BTreeSet<u32>,
    pub supported_channels: BTreeSet<u16>,
    pub supported_formats: BTreeSet<WasapiSampleFormat>,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub supports_exclusive: bool,
    pub supports_event_driven: bool,
    pub hardware_latency_us: u64,
}

impl EndpointCapabilities {
    pub fn validate(&self) -> Result<(), SwitchError> {
        if self.endpoint_id.trim().is_empty() {
            return Err(SwitchError::EmptyEndpointId);
        }
        if self.friendly_name.trim().is_empty() {
            return Err(SwitchError::EmptyFriendlyName);
        }
        self.mix_format.validate()?;
        if self.supported_rates_hz.is_empty() {
            return Err(SwitchError::EmptySupportedSet("支持的采样率集合"));
        }
        if self.supported_channels.is_empty() {
            return Err(SwitchError::EmptySupportedSet("支持的声道数集合"));
        }
        if self.supported_formats.is_empty() {
            return Err(SwitchError::EmptySupportedSet("支持的采样格式集合"));
        }
        if self.min_period_frames == 0 || self.min_period_frames > self.max_period_frames {
            return Err(SwitchError::InvalidPeriodRange {
                min_frames: self.min_period_frames,
                max_frames: self.max_period_frames,
            });
        }
        Ok(())
    }

    pub fn supports_format(&self, fmt: &AudioStreamFormat) -> bool {
        if fmt.share_mode == WasapiShareMode::Exclusive && !self.supports_exclusive {
            return false;
        }
        self.supported_rates_hz.contains(&fmt.sample_rate_hz)
            && self.supported_channels.contains(&fmt.channels)
            && self.supported_formats.contains(&fmt.sample_format)
    }

    fn clamp_buffer_frames(&self, requested: u32) -> u32 {
        requested.clamp(self.min_period_frames, self.max_period_frames)
    }

    fn best_sample_format(&self, preferred: WasapiSampleFormat) -> Option<WasapiSampleFormat> {
        if self.supported_formats.contains(&preferred) {
            return Some(preferred);
        }
        self.supported_formats
            .iter()
            .copied()
            .max_by_key(|fmt| fmt.priority_rank())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NegotiationStrategy {
    ExactPreserve,
    SampleFormatAdjust,
    MatchMixFormat,
    ResampleOnly,
    ChannelRemapOnly,
    ResampleAndRemap,
    DowngradeToShared,
    FallbackDefault,
}

impl NegotiationStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactPreserve => "精确保持原格式",
            Self::SampleFormatAdjust => "调整采样位深格式",
            Self::MatchMixFormat => "匹配系统混音格式",
            Self::ResampleOnly => "仅重采样",
            Self::ChannelRemapOnly => "仅声道重映射",
            Self::ResampleAndRemap => "重采样并声道重映射",
            Self::DowngradeToShared => "由独占降级至共享模式",
            Self::FallbackDefault => "回退至端点默认混音格式",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationOutcome {
    pub selected_format: AudioStreamFormat,
    pub strategy: NegotiationStrategy,
    pub needs_resampler: bool,
    pub needs_channel_remap: bool,
    pub dropped_from_exclusive: bool,
    pub ratio_num: u64,
    pub ratio_den: u64,
    pub notes_zh: Vec<String>,
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    if a == 0 { 1 } else { a }
}

pub fn reduced_resample_ratio(source_rate_hz: u32, target_rate_hz: u32) -> (u64, u64) {
    let src = source_rate_hz as u64;
    let dst = target_rate_hz as u64;
    if src == 0 || dst == 0 {
        return (1, 1);
    }
    let divisor = gcd_u64(src, dst);
    (dst / divisor, src / divisor)
}

pub fn negotiate_format(
    current: &AudioStreamFormat,
    target: &EndpointCapabilities,
    allow_exclusive_downgrade: bool,
) -> Result<NegotiationOutcome, SwitchError> {
    current.validate()?;
    target.validate()?;

    if !target.state.is_usable() {
        return Err(SwitchError::EndpointUnavailable {
            endpoint_id: target.endpoint_id.clone(),
            state: target.state,
        });
    }

    let mut notes_zh = Vec::new();
    let mut dropped_from_exclusive = false;
    let desired_share_mode =
        if current.share_mode == WasapiShareMode::Exclusive && !target.supports_exclusive {
            if !allow_exclusive_downgrade {
                return Err(SwitchError::ExclusiveModeForbidden {
                    endpoint_id: target.endpoint_id.clone(),
                });
            }
            dropped_from_exclusive = true;
            notes_zh.push("目标端点不支持独占模式，已降级为共享模式".to_string());
            WasapiShareMode::Shared
        } else {
            current.share_mode
        };

    let selected_sample_format = target
        .best_sample_format(current.sample_format)
        .ok_or_else(|| SwitchError::NoCompatibleFormat {
            endpoint_id: target.endpoint_id.clone(),
            detail: "目标端点未声明任何可用采样格式".to_string(),
        })?;

    let clamped_frames = target.clamp_buffer_frames(current.buffer_frames);
    if clamped_frames != current.buffer_frames {
        notes_zh.push(format!(
            "缓冲帧数从 {} 调整至端点支持值 {}",
            current.buffer_frames, clamped_frames
        ));
    }

    let has_rate = target.supported_rates_hz.contains(&current.sample_rate_hz);
    let has_channels = target.supported_channels.contains(&current.channels);

    let (selected_rate, selected_channels, strategy) = if has_rate && has_channels {
        let strat = if dropped_from_exclusive {
            NegotiationStrategy::DowngradeToShared
        } else if selected_sample_format == current.sample_format {
            NegotiationStrategy::ExactPreserve
        } else {
            notes_zh.push(format!(
                "采样格式从{}调整为{}",
                current.sample_format.label_zh(),
                selected_sample_format.label_zh()
            ));
            NegotiationStrategy::SampleFormatAdjust
        };
        (current.sample_rate_hz, current.channels, strat)
    } else if !has_rate && has_channels {
        let mix_rate = target.mix_format.sample_rate_hz;
        let rate = if target.supported_rates_hz.contains(&mix_rate) {
            mix_rate
        } else if let Some(first_rate) = target.supported_rates_hz.iter().copied().next() {
            first_rate
        } else {
            return Err(SwitchError::NoCompatibleFormat {
                endpoint_id: target.endpoint_id.clone(),
                detail: "无可用采样率".to_string(),
            });
        };
        notes_zh.push(format!(
            "目标端点不支持 {} 赫兹，已启用重采样至 {} 赫兹",
            current.sample_rate_hz, rate
        ));
        let strat = if dropped_from_exclusive {
            NegotiationStrategy::DowngradeToShared
        } else {
            NegotiationStrategy::ResampleOnly
        };
        (rate, current.channels, strat)
    } else if has_rate && !has_channels {
        let mix_ch = target.mix_format.channels;
        let ch = if target.supported_channels.contains(&mix_ch) {
            mix_ch
        } else if let Some(first_ch) = target.supported_channels.iter().copied().next() {
            first_ch
        } else {
            return Err(SwitchError::NoCompatibleFormat {
                endpoint_id: target.endpoint_id.clone(),
                detail: "无可用声道配置".to_string(),
            });
        };
        notes_zh.push(format!(
            "目标端点不支持 {} 声道，已启用声道重映射至 {} 声道",
            current.channels, ch
        ));
        let strat = if dropped_from_exclusive {
            NegotiationStrategy::DowngradeToShared
        } else {
            NegotiationStrategy::ChannelRemapOnly
        };
        (current.sample_rate_hz, ch, strat)
    } else {
        let mix_rate = target.mix_format.sample_rate_hz;
        let mix_ch = target.mix_format.channels;
        let strat = if target.supported_rates_hz.contains(&mix_rate)
            && target.supported_channels.contains(&mix_ch)
        {
            notes_zh.push(format!(
                "采用目标端点系统混音格式 {} 赫兹 / {} 声道",
                mix_rate, mix_ch
            ));
            if dropped_from_exclusive {
                NegotiationStrategy::DowngradeToShared
            } else {
                NegotiationStrategy::MatchMixFormat
            }
        } else {
            notes_zh.push("目标端点能力与当前流不重合，回退至默认混音格式".to_string());
            NegotiationStrategy::FallbackDefault
        };
        let _ = NegotiationStrategy::ResampleAndRemap;
        (mix_rate, mix_ch, strat)
    };

    let selected_format = AudioStreamFormat {
        sample_rate_hz: selected_rate,
        channels: selected_channels,
        sample_format: selected_sample_format,
        buffer_frames: clamped_frames,
        share_mode: desired_share_mode,
        channel_mask: target.mix_format.channel_mask,
        period_100ns: compute_period_100ns(clamped_frames, selected_rate),
    };

    let needs_resampler = current.requires_resampling(&selected_format);
    let needs_channel_remap = current.requires_channel_remap(&selected_format);
    let (ratio_num, ratio_den) =
        reduced_resample_ratio(current.sample_rate_hz, selected_format.sample_rate_hz);

    let effective_strategy = if needs_resampler
        && needs_channel_remap
        && strategy == NegotiationStrategy::MatchMixFormat
    {
        NegotiationStrategy::ResampleAndRemap
    } else {
        strategy
    };

    Ok(NegotiationOutcome {
        selected_format,
        strategy: effective_strategy,
        needs_resampler,
        needs_channel_remap,
        dropped_from_exclusive,
        ratio_num,
        ratio_den,
        notes_zh,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultDeviceChangedEvent {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub flow: WasapiDataFlow,
    pub role: WasapiRole,
    pub new_endpoint_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleBindingPolicy {
    pub followed_flow: WasapiDataFlow,
    pub followed_roles: BTreeSet<WasapiRole>,
    pub debounce_window_ms: u64,
    pub coalesce_rapid_switches: bool,
    pub allow_exclusive_downgrade: bool,
    pub max_migration_attempts: u32,
    pub crossfade_frames: u32,
    pub drain_timeout_ms: u64,
    pub auto_rollback_on_failure: bool,
}

impl RoleBindingPolicy {
    pub fn daw_default() -> Self {
        let mut followed_roles = BTreeSet::new();
        followed_roles.insert(WasapiRole::Console);
        followed_roles.insert(WasapiRole::Multimedia);
        Self {
            followed_flow: WasapiDataFlow::Render,
            followed_roles,
            debounce_window_ms: DEFAULT_DEBOUNCE_WINDOW_MS,
            coalesce_rapid_switches: true,
            allow_exclusive_downgrade: true,
            max_migration_attempts: DEFAULT_MAX_MIGRATION_ATTEMPTS,
            crossfade_frames: DEFAULT_CROSSFADE_FRAMES,
            drain_timeout_ms: DEFAULT_DRAIN_TIMEOUT_MS,
            auto_rollback_on_failure: true,
        }
    }

    pub fn validate(&self) -> Result<(), SwitchError> {
        if self.followed_roles.is_empty() {
            return Err(SwitchError::InvalidPolicy(
                "至少需要订阅一个系统音频角色".to_string(),
            ));
        }
        if self.max_migration_attempts == 0 {
            return Err(SwitchError::InvalidPolicy(
                "最大迁移重试次数必须大于 0".to_string(),
            ));
        }
        if self.crossfade_frames > 16_384 {
            return Err(SwitchError::CrossfadeTooLong {
                crossfade_frames: self.crossfade_frames,
                max_allowed: 16_384,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventFilterDecision {
    Accept,
    IgnoreFlowMismatch,
    IgnoreRoleMismatch,
    IgnoreSameEndpoint,
    CoalescePending,
    NoEndpointFallbackSilence,
}

impl EventFilterDecision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Accept => "接受并进入热迁移防抖",
            Self::IgnoreFlowMismatch => "忽略：数据流方向不匹配",
            Self::IgnoreRoleMismatch => "忽略：系统角色未订阅",
            Self::IgnoreSameEndpoint => "忽略：与当前激活端点相同",
            Self::CoalescePending => "已合并至待迁移队列",
            Self::NoEndpointFallbackSilence => "无可用默认端点，切入静音兜底",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MigrationPhase {
    Idle,
    Debouncing,
    DrainingOldEndpoint,
    NegotiatingTarget,
    OpeningNewEndpoint,
    WarmupCrossfade,
    Switched,
    RollingBack,
    SilentFallback,
    Failed,
}

impl MigrationPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲稳态",
            Self::Debouncing => "切换防抖中",
            Self::DrainingOldEndpoint => "旧端点排空",
            Self::NegotiatingTarget => "格式重协商中",
            Self::OpeningNewEndpoint => "打开新端点",
            Self::WarmupCrossfade => "预热与淡入淡出",
            Self::Switched => "已完成切换",
            Self::RollingBack => "回滚旧端点中",
            Self::SilentFallback => "静音兜底运行",
            Self::Failed => "迁移失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationTransitionRecord {
    pub epoch: u64,
    pub timestamp_ms: u64,
    pub from_phase: MigrationPhase,
    pub to_phase: MigrationPhase,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveStreamContext {
    pub endpoint_id: String,
    pub format: AudioStreamFormat,
    pub role: WasapiRole,
    pub flow: WasapiDataFlow,
    pub epoch: u64,
    pub total_switch_count: u64,
    pub silent_fallback_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationBudgetReport {
    pub drain_budget_ms: u64,
    pub crossfade_duration_us: u64,
    pub expected_gap_us: u64,
    pub within_rt_glitch_budget: bool,
    pub estimated_latency_delta_us: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub epoch: u64,
    pub source_endpoint_id: String,
    pub target_endpoint_id: String,
    pub negotiation: NegotiationOutcome,
    pub budget: MigrationBudgetReport,
    pub rollback_endpoint_id: Option<String>,
    pub rollback_format: Option<AudioStreamFormat>,
    pub steps_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WasapiEndpointSwitchEngine {
    policy: RoleBindingPolicy,
    endpoints: BTreeMap<String, EndpointCapabilities>,
    active: Option<ActiveStreamContext>,
    phase: MigrationPhase,
    pending_event: Option<DefaultDeviceChangedEvent>,
    last_event_ms: Option<u64>,
    active_plan: Option<MigrationPlan>,
    previous_active: Option<ActiveStreamContext>,
    history: Vec<MigrationTransitionRecord>,
    max_history_len: usize,
    attempt_count: u32,
    next_epoch: u64,
}

impl WasapiEndpointSwitchEngine {
    pub fn new(policy: RoleBindingPolicy) -> Result<Self, SwitchError> {
        policy.validate()?;
        Ok(Self {
            policy,
            endpoints: BTreeMap::new(),
            active: None,
            phase: MigrationPhase::Idle,
            pending_event: None,
            last_event_ms: None,
            active_plan: None,
            previous_active: None,
            history: Vec::new(),
            max_history_len: DEFAULT_MAX_HISTORY_LEN,
            attempt_count: 0,
            next_epoch: 1,
        })
    }

    pub fn policy(&self) -> &RoleBindingPolicy {
        &self.policy
    }

    pub fn phase(&self) -> MigrationPhase {
        self.phase
    }

    pub fn active(&self) -> Option<&ActiveStreamContext> {
        self.active.as_ref()
    }

    pub fn active_plan(&self) -> Option<&MigrationPlan> {
        self.active_plan.as_ref()
    }

    pub fn pending_event(&self) -> Option<&DefaultDeviceChangedEvent> {
        self.pending_event.as_ref()
    }

    pub fn history(&self) -> &[MigrationTransitionRecord] {
        &self.history
    }

    pub fn endpoints(&self) -> &BTreeMap<String, EndpointCapabilities> {
        &self.endpoints
    }

    pub fn register_endpoint(&mut self, cap: EndpointCapabilities) -> Result<(), SwitchError> {
        cap.validate()?;
        if self.endpoints.contains_key(&cap.endpoint_id) {
            return Err(SwitchError::DuplicateEndpoint(cap.endpoint_id));
        }
        self.endpoints.insert(cap.endpoint_id.clone(), cap);
        Ok(())
    }

    pub fn update_endpoint_state(
        &mut self,
        endpoint_id: &str,
        state: WasapiEndpointState,
    ) -> Result<(), SwitchError> {
        let ep = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| SwitchError::EndpointNotFound(endpoint_id.to_string()))?;
        ep.state = state;
        Ok(())
    }

    pub fn activate_initial(
        &mut self,
        endpoint_id: &str,
        format: AudioStreamFormat,
        role: WasapiRole,
    ) -> Result<ActiveStreamContext, SwitchError> {
        format.validate()?;
        let ep = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| SwitchError::EndpointNotFound(endpoint_id.to_string()))?;
        if ep.flow != self.policy.followed_flow {
            return Err(SwitchError::FlowMismatch {
                endpoint_id: endpoint_id.to_string(),
                expected: self.policy.followed_flow,
                actual: ep.flow,
            });
        }
        if !ep.state.is_usable() {
            return Err(SwitchError::EndpointUnavailable {
                endpoint_id: endpoint_id.to_string(),
                state: ep.state,
            });
        }

        let ctx = ActiveStreamContext {
            endpoint_id: endpoint_id.to_string(),
            format,
            role,
            flow: ep.flow,
            epoch: self.next_epoch,
            total_switch_count: 0,
            silent_fallback_active: false,
        };
        self.active = Some(ctx.clone());
        self.phase = MigrationPhase::Idle;
        self.pending_event = None;
        self.active_plan = None;
        self.previous_active = None;
        self.attempt_count = 0;
        Ok(ctx)
    }

    pub fn evaluate_event(&self, event: &DefaultDeviceChangedEvent) -> EventFilterDecision {
        if event.flow != self.policy.followed_flow {
            return EventFilterDecision::IgnoreFlowMismatch;
        }
        if !self.policy.followed_roles.contains(&event.role) {
            return EventFilterDecision::IgnoreRoleMismatch;
        }
        let target_id = match &event.new_endpoint_id {
            Some(id) if !id.trim().is_empty() => id,
            _ => return EventFilterDecision::NoEndpointFallbackSilence,
        };
        if let Some(active) = &self.active {
            if !active.silent_fallback_active && active.endpoint_id == *target_id {
                return EventFilterDecision::IgnoreSameEndpoint;
            }
        }
        if self.phase == MigrationPhase::Debouncing && self.policy.coalesce_rapid_switches {
            return EventFilterDecision::CoalescePending;
        }
        EventFilterDecision::Accept
    }

    pub fn submit_event(
        &mut self,
        event: DefaultDeviceChangedEvent,
    ) -> Result<EventFilterDecision, SwitchError> {
        let decision = self.evaluate_event(&event);
        match decision {
            EventFilterDecision::IgnoreFlowMismatch
            | EventFilterDecision::IgnoreRoleMismatch
            | EventFilterDecision::IgnoreSameEndpoint => Ok(decision),
            EventFilterDecision::NoEndpointFallbackSilence => {
                let ts = event.timestamp_ms;
                self.pending_event = None;
                self.active_plan = None;
                if let Some(active) = self.active.as_mut() {
                    active.silent_fallback_active = true;
                }
                self.transition_to(
                    MigrationPhase::SilentFallback,
                    ts,
                    "系统无可用默认音频端点，切换至静音时钟兜底运行",
                );
                Ok(decision)
            }
            EventFilterDecision::CoalescePending => {
                self.last_event_ms = Some(event.timestamp_ms);
                self.pending_event = Some(event);
                Ok(decision)
            }
            EventFilterDecision::Accept => {
                self.last_event_ms = Some(event.timestamp_ms);
                let ts = event.timestamp_ms;
                self.pending_event = Some(event);
                self.attempt_count = 0;
                self.transition_to(
                    MigrationPhase::Debouncing,
                    ts,
                    "收到默认端点变更通知，启动防抖窗口",
                );
                Ok(decision)
            }
        }
    }

    pub fn advance_debounce(&mut self, now_ms: u64) -> Result<Option<MigrationPlan>, SwitchError> {
        if self.phase != MigrationPhase::Debouncing {
            return Err(SwitchError::InvalidPhase {
                expected: "切换防抖中",
                actual: self.phase,
            });
        }
        let last_ms = self.last_event_ms.ok_or(SwitchError::NoPendingEvent)?;
        if now_ms.saturating_sub(last_ms) < self.policy.debounce_window_ms {
            return Ok(None);
        }

        let event = self
            .pending_event
            .take()
            .ok_or(SwitchError::NoPendingEvent)?;
        let target_id = match event.new_endpoint_id {
            Some(id) if !id.trim().is_empty() => id,
            _ => {
                self.transition_to(
                    MigrationPhase::SilentFallback,
                    now_ms,
                    "防抖结束时目标端点为空，切入静音兜底",
                );
                return Ok(None);
            }
        };

        let active = self.active.clone().ok_or(SwitchError::NoActiveStream)?;
        let target_cap = self
            .endpoints
            .get(&target_id)
            .ok_or_else(|| SwitchError::EndpointNotFound(target_id.clone()))?
            .clone();

        if target_cap.flow != self.policy.followed_flow {
            return Err(SwitchError::FlowMismatch {
                endpoint_id: target_id,
                expected: self.policy.followed_flow,
                actual: target_cap.flow,
            });
        }

        let old_latency_us = self
            .endpoints
            .get(&active.endpoint_id)
            .map(|ep| {
                ep.hardware_latency_us
                    .saturating_add(active.format.block_duration_us())
            })
            .unwrap_or_else(|| active.format.block_duration_us());

        self.transition_to(
            MigrationPhase::NegotiatingTarget,
            now_ms,
            "防抖窗口结束，开始目标端点格式重协商",
        );

        let negotiation = negotiate_format(
            &active.format,
            &target_cap,
            self.policy.allow_exclusive_downgrade,
        )?;

        let new_latency_us = target_cap
            .hardware_latency_us
            .saturating_add(negotiation.selected_format.block_duration_us());
        let crossfade_duration_us = if negotiation.selected_format.sample_rate_hz == 0 {
            0
        } else {
            (self.policy.crossfade_frames as u64)
                .saturating_mul(1_000_000)
                .saturating_div(negotiation.selected_format.sample_rate_hz as u64)
        };
        let expected_gap_us = negotiation
            .selected_format
            .block_duration_us()
            .saturating_add(crossfade_duration_us);
        let budget = MigrationBudgetReport {
            drain_budget_ms: self.policy.drain_timeout_ms,
            crossfade_duration_us,
            expected_gap_us,
            within_rt_glitch_budget: expected_gap_us <= RT_GLITCH_BUDGET_US,
            estimated_latency_delta_us: new_latency_us as i64 - old_latency_us as i64,
        };

        let mut steps_zh = vec![
            format!("排空旧端点 {} 尾帧缓冲", active.endpoint_id),
            format!(
                "按{}策略打开新端点 {}（{} 赫兹 / {} 声道）",
                negotiation.strategy.label_zh(),
                target_id,
                negotiation.selected_format.sample_rate_hz,
                negotiation.selected_format.channels
            ),
        ];
        if negotiation.needs_resampler {
            steps_zh.push(format!(
                "激活无分配重采样桥接，比例 {}:{}",
                negotiation.ratio_num, negotiation.ratio_den
            ));
        }
        if negotiation.needs_channel_remap {
            steps_zh.push("激活声道重映射矩阵".to_string());
        }
        steps_zh.push(format!(
            "执行 {} 帧无缝淡入淡出完成热迁移",
            self.policy.crossfade_frames
        ));

        self.next_epoch = self.next_epoch.saturating_add(1);
        let plan = MigrationPlan {
            epoch: self.next_epoch,
            source_endpoint_id: active.endpoint_id.clone(),
            target_endpoint_id: target_id,
            negotiation,
            budget,
            rollback_endpoint_id: Some(active.endpoint_id.clone()),
            rollback_format: Some(active.format.clone()),
            steps_zh,
        };

        self.previous_active = Some(active);
        self.active_plan = Some(plan.clone());
        self.attempt_count = self.attempt_count.saturating_add(1);
        self.transition_to(
            MigrationPhase::DrainingOldEndpoint,
            now_ms,
            "格式重协商成功，开始排空旧端点",
        );

        Ok(Some(plan))
    }

    pub fn confirm_drain_complete(&mut self, now_ms: u64) -> Result<MigrationPhase, SwitchError> {
        if self.phase != MigrationPhase::DrainingOldEndpoint {
            return Err(SwitchError::InvalidPhase {
                expected: "旧端点排空",
                actual: self.phase,
            });
        }
        self.transition_to(
            MigrationPhase::OpeningNewEndpoint,
            now_ms,
            "旧端点排空完成，打开并初始化新端点音频客户端",
        );
        Ok(self.phase)
    }

    pub fn confirm_new_endpoint_opened(
        &mut self,
        now_ms: u64,
    ) -> Result<MigrationPhase, SwitchError> {
        if self.phase != MigrationPhase::OpeningNewEndpoint {
            return Err(SwitchError::InvalidPhase {
                expected: "打开新端点",
                actual: self.phase,
            });
        }
        self.transition_to(
            MigrationPhase::WarmupCrossfade,
            now_ms,
            "新端点已就绪，开始预热与淡入淡出",
        );
        Ok(self.phase)
    }

    pub fn confirm_crossfade_complete(
        &mut self,
        now_ms: u64,
    ) -> Result<ActiveStreamContext, SwitchError> {
        if self.phase != MigrationPhase::WarmupCrossfade {
            return Err(SwitchError::InvalidPhase {
                expected: "预热与淡入淡出",
                actual: self.phase,
            });
        }
        let plan = self.active_plan.take().ok_or(SwitchError::NoActivePlan)?;
        let prev_count = self
            .previous_active
            .as_ref()
            .map(|ctx| ctx.total_switch_count)
            .unwrap_or(0);
        let role = self
            .previous_active
            .as_ref()
            .map(|ctx| ctx.role)
            .unwrap_or(WasapiRole::Console);

        let updated = ActiveStreamContext {
            endpoint_id: plan.target_endpoint_id,
            format: plan.negotiation.selected_format,
            role,
            flow: self.policy.followed_flow,
            epoch: plan.epoch,
            total_switch_count: prev_count.saturating_add(1),
            silent_fallback_active: false,
        };
        self.active = Some(updated.clone());
        self.previous_active = None;
        self.attempt_count = 0;

        self.transition_to(MigrationPhase::Switched, now_ms, "热迁移与淡入淡出已完成");
        self.transition_to(MigrationPhase::Idle, now_ms, "恢复至空闲稳态监控");
        Ok(updated)
    }

    pub fn report_open_failure(
        &mut self,
        now_ms: u64,
        detail_zh: &str,
    ) -> Result<MigrationPhase, SwitchError> {
        if self.phase != MigrationPhase::OpeningNewEndpoint
            && self.phase != MigrationPhase::WarmupCrossfade
        {
            return Err(SwitchError::InvalidPhase {
                expected: "打开新端点或预热与淡入淡出",
                actual: self.phase,
            });
        }

        if self.policy.auto_rollback_on_failure && self.previous_active.is_some() {
            let reason = format!("新端点初始化失败（{}），触发自动回滚", detail_zh);
            self.transition_to(MigrationPhase::RollingBack, now_ms, &reason);
            Ok(self.phase)
        } else if self.attempt_count < self.policy.max_migration_attempts {
            self.attempt_count = self.attempt_count.saturating_add(1);
            let reason = format!(
                "新端点初始化失败（{}），第 {} 次重试打开",
                detail_zh, self.attempt_count
            );
            self.transition_to(MigrationPhase::OpeningNewEndpoint, now_ms, &reason);
            Ok(self.phase)
        } else {
            let reason = format!("新端点初始化连续失败（{}），迁移终止", detail_zh);
            self.transition_to(MigrationPhase::Failed, now_ms, &reason);
            Ok(self.phase)
        }
    }

    pub fn complete_rollback(&mut self, now_ms: u64) -> Result<ActiveStreamContext, SwitchError> {
        if self.phase != MigrationPhase::RollingBack {
            return Err(SwitchError::InvalidPhase {
                expected: "回滚旧端点中",
                actual: self.phase,
            });
        }
        let prev = self
            .previous_active
            .take()
            .ok_or(SwitchError::RollbackUnavailable)?;
        self.active_plan = None;
        self.active = Some(prev.clone());
        self.transition_to(
            MigrationPhase::Idle,
            now_ms,
            "已回滚至切换前旧端点并恢复稳态",
        );
        Ok(prev)
    }

    pub fn render_status_report_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("状态机阶段：{}", self.phase.label_zh()));
        lines.push(format!("已注册端点数：{}", self.endpoints.len()));
        lines.push(format!(
            "订阅流方向：{}",
            self.policy.followed_flow.label_zh()
        ));
        if let Some(active) = &self.active {
            lines.push(format!(
                "当前端点：{}（{} 赫兹 / {} 声道 / {}，切换次数 {}）",
                active.endpoint_id,
                active.format.sample_rate_hz,
                active.format.channels,
                active.format.share_mode.label_zh(),
                active.total_switch_count
            ));
        } else {
            lines.push("当前端点：无".to_string());
        }
        lines.push(format!("历史迁移记录数：{}", self.history.len()));
        lines.join("\n")
    }

    fn transition_to(&mut self, next: MigrationPhase, timestamp_ms: u64, reason_zh: &str) {
        let record = MigrationTransitionRecord {
            epoch: self.next_epoch,
            timestamp_ms,
            from_phase: self.phase,
            to_phase: next,
            reason_zh: reason_zh.to_string(),
        };
        self.history.push(record);
        if self.history.len() > self.max_history_len {
            let overflow = self.history.len() - self.max_history_len;
            self.history.drain(0..overflow);
        }
        self.phase = next;
    }
}

#[cfg(test)]
mod tests;
