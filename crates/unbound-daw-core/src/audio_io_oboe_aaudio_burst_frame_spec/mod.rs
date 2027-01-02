use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ_DEFAULT: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ_DEFAULT: u32 = 192_000;
const MIN_CHANNEL_COUNT_DEFAULT: u16 = 1;
const MAX_CHANNEL_COUNT_DEFAULT: u16 = 16;
const MIN_FRAMES_PER_BURST_DEFAULT: u32 = 16;
const MAX_FRAMES_PER_BURST_DEFAULT: u32 = 4_096;
const MAX_CAPACITY_FRAMES_DEFAULT: u32 = 65_536;
const MIN_BURSTS_SHARED_DEFAULT: u32 = 2;
const MIN_BURSTS_EXCLUSIVE_DEFAULT: u32 = 2;
const MAX_BURSTS_LOW_LATENCY_DEFAULT: u32 = 8;
const MIN_API_LEVEL_AAUDIO_DEFAULT: u32 = 26;
const MIN_API_LEVEL_EXCLUSIVE_MMAP_DEFAULT: u32 = 27;
const XRUN_INCREASE_THRESHOLD_DEFAULT: u32 = 2;
const MIN_SWITCH_COOLDOWN_MS_DEFAULT: u64 = 250;
const MAX_LATENCY_MS_LOW_LATENCY_DEFAULT: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OboeAudioApi {
    Unspecified,
    OpenSlEs,
    AAudio,
}

impl OboeAudioApi {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unspecified => "未指定",
            Self::OpenSlEs => "OpenSL ES",
            Self::AAudio => "AAudio",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SharingMode {
    Shared,
    Exclusive,
}

impl SharingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Shared => "共享模式",
            Self::Exclusive => "独占模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerformanceMode {
    None,
    PowerSaving,
    LowLatency,
}

impl PerformanceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "默认模式",
            Self::PowerSaving => "省电模式",
            Self::LowLatency => "低延迟模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamDirection {
    Output,
    Input,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferTuningAction {
    Keep,
    IncreaseToMinimum,
    AlignUpToBurstMultiple,
    CapToCapacity,
    ReduceForLowLatency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchDecision {
    AllowImmediate,
    AllowWithFallbackToShared,
    RejectUnsupportedApi,
    RejectCooldownActive,
    RejectInvalidBuffer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OboeBurstPolicy {
    pub min_sample_rate_hz: u32,
    pub max_sample_rate_hz: u32,
    pub min_channel_count: u16,
    pub max_channel_count: u16,
    pub min_frames_per_burst: u32,
    pub max_frames_per_burst: u32,
    pub max_capacity_frames: u32,
    pub min_bursts_shared: u32,
    pub min_bursts_exclusive: u32,
    pub max_bursts_low_latency: u32,
    pub min_api_level_aaudio: u32,
    pub min_api_level_exclusive_mmap: u32,
    pub xrun_increase_threshold: u32,
    pub min_switch_cooldown_ms: u64,
    pub max_latency_ms_low_latency: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamProfile {
    pub stream_id: String,
    pub api: OboeAudioApi,
    pub android_api_level: u32,
    pub direction: StreamDirection,
    pub sharing_mode: SharingMode,
    pub performance_mode: PerformanceMode,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frames_per_burst: u32,
    pub buffer_size_frames: u32,
    pub buffer_capacity_frames: u32,
    pub xrun_count: u32,
    pub mmap_supported: bool,
    pub exclusive_supported: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BurstAlignmentReport {
    pub stream_id: String,
    pub frames_per_burst: u32,
    pub current_buffer_frames: u32,
    pub recommended_buffer_frames: u32,
    pub burst_count: u32,
    pub is_burst_aligned: bool,
    pub estimated_latency_ms: f64,
    pub action: BufferTuningAction,
    pub notes_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeSwitchRequest {
    pub current: StreamProfile,
    pub target_sharing_mode: SharingMode,
    pub target_performance_mode: PerformanceMode,
    pub target_buffer_bursts: u32,
    pub elapsed_since_last_switch_ms: u64,
    pub allow_shared_fallback: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeSwitchPlan {
    pub stream_id: String,
    pub decision: SwitchDecision,
    pub effective_sharing_mode: SharingMode,
    pub effective_performance_mode: PerformanceMode,
    pub effective_api: OboeAudioApi,
    pub target_buffer_frames: u32,
    pub estimated_latency_ms: f64,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchAuditSummary {
    pub total_streams: usize,
    pub valid_streams: usize,
    pub invalid_streams: usize,
    pub aligned_streams: usize,
    pub exclusive_ready_streams: usize,
    pub api_counts: BTreeMap<String, usize>,
    pub sharing_counts: BTreeMap<String, usize>,
    pub invalid_reasons: BTreeMap<String, String>,
    pub unique_sample_rates: BTreeSet<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OboeBurstSpecError {
    InvalidPolicy(String),
    EmptyStreamId,
    SampleRateOutOfRange {
        sample_rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    ChannelCountOutOfRange {
        channel_count: u16,
        min_channels: u16,
        max_channels: u16,
    },
    FramesPerBurstOutOfRange {
        frames_per_burst: u32,
        min_frames: u32,
        max_frames: u32,
    },
    CapacityOutOfRange {
        capacity_frames: u32,
        min_required_frames: u32,
        max_frames: u32,
    },
    BufferExceedsCapacity {
        buffer_frames: u32,
        capacity_frames: u32,
    },
    ZeroBufferSize,
    ArithmeticOverflow {
        context: String,
    },
    AAudioRequiresNewerApi {
        api_level: u32,
        min_api_level: u32,
    },
    ExclusiveRequiresAAudio {
        api: OboeAudioApi,
    },
    InvalidTargetBurstCount {
        requested_bursts: u32,
        min_bursts: u32,
        max_bursts: u32,
    },
    DuplicateStreamId {
        stream_id: String,
    },
}

impl OboeBurstSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy(detail) => format!("策略配置无效：{detail}"),
            Self::EmptyStreamId => "音频流标识不能为空".to_string(),
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => format!("采样率 {sample_rate_hz} Hz 超出允许范围 [{min_hz}, {max_hz}] Hz"),
            Self::ChannelCountOutOfRange {
                channel_count,
                min_channels,
                max_channels,
            } => format!("声道数 {channel_count} 超出允许范围 [{min_channels}, {max_channels}]"),
            Self::FramesPerBurstOutOfRange {
                frames_per_burst,
                min_frames,
                max_frames,
            } => format!("突发帧数 {frames_per_burst} 超出允许范围 [{min_frames}, {max_frames}]"),
            Self::CapacityOutOfRange {
                capacity_frames,
                min_required_frames,
                max_frames,
            } => format!(
                "缓冲区容量 {capacity_frames} 帧超出允许范围 [{min_required_frames}, {max_frames}]"
            ),
            Self::BufferExceedsCapacity {
                buffer_frames,
                capacity_frames,
            } => format!("缓冲区大小 {buffer_frames} 帧超过总容量 {capacity_frames} 帧"),
            Self::ZeroBufferSize => "缓冲区大小必须大于 0 帧".to_string(),
            Self::ArithmeticOverflow { context } => {
                format!("计算发生整数溢出：{context}")
            }
            Self::AAudioRequiresNewerApi {
                api_level,
                min_api_level,
            } => format!("AAudio 后端需要 Android API 级别 >= {min_api_level}，当前为 {api_level}"),
            Self::ExclusiveRequiresAAudio { api } => {
                format!("独占模式仅支持 AAudio 后端，当前后端为 {}", api.label_zh())
            }
            Self::InvalidTargetBurstCount {
                requested_bursts,
                min_bursts,
                max_bursts,
            } => {
                format!("目标突发倍数 {requested_bursts} 超出允许范围 [{min_bursts}, {max_bursts}]")
            }
            Self::DuplicateStreamId { stream_id } => {
                format!("批次中存在重复的音频流标识：{stream_id}")
            }
        }
    }
}

impl fmt::Display for OboeBurstSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for OboeBurstSpecError {}

pub fn default_oboe_burst_policy() -> OboeBurstPolicy {
    OboeBurstPolicy {
        min_sample_rate_hz: MIN_SAMPLE_RATE_HZ_DEFAULT,
        max_sample_rate_hz: MAX_SAMPLE_RATE_HZ_DEFAULT,
        min_channel_count: MIN_CHANNEL_COUNT_DEFAULT,
        max_channel_count: MAX_CHANNEL_COUNT_DEFAULT,
        min_frames_per_burst: MIN_FRAMES_PER_BURST_DEFAULT,
        max_frames_per_burst: MAX_FRAMES_PER_BURST_DEFAULT,
        max_capacity_frames: MAX_CAPACITY_FRAMES_DEFAULT,
        min_bursts_shared: MIN_BURSTS_SHARED_DEFAULT,
        min_bursts_exclusive: MIN_BURSTS_EXCLUSIVE_DEFAULT,
        max_bursts_low_latency: MAX_BURSTS_LOW_LATENCY_DEFAULT,
        min_api_level_aaudio: MIN_API_LEVEL_AAUDIO_DEFAULT,
        min_api_level_exclusive_mmap: MIN_API_LEVEL_EXCLUSIVE_MMAP_DEFAULT,
        xrun_increase_threshold: XRUN_INCREASE_THRESHOLD_DEFAULT,
        min_switch_cooldown_ms: MIN_SWITCH_COOLDOWN_MS_DEFAULT,
        max_latency_ms_low_latency: MAX_LATENCY_MS_LOW_LATENCY_DEFAULT,
    }
}

pub fn validate_policy(policy: &OboeBurstPolicy) -> Result<(), OboeBurstSpecError> {
    if policy.min_sample_rate_hz == 0 || policy.min_sample_rate_hz > policy.max_sample_rate_hz {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "采样率上下界非法".to_string(),
        ));
    }
    if policy.min_channel_count == 0 || policy.min_channel_count > policy.max_channel_count {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "声道数上下界非法".to_string(),
        ));
    }
    if policy.min_frames_per_burst == 0 || policy.min_frames_per_burst > policy.max_frames_per_burst
    {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "突发帧数上下界非法".to_string(),
        ));
    }
    if policy.max_capacity_frames < policy.min_frames_per_burst {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "最大缓冲区容量不能小于最小突发帧数".to_string(),
        ));
    }
    if policy.min_bursts_shared == 0 || policy.min_bursts_exclusive == 0 {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "最小突发倍数必须大于 0".to_string(),
        ));
    }
    if policy.max_bursts_low_latency < policy.min_bursts_shared
        || policy.max_bursts_low_latency < policy.min_bursts_exclusive
    {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "低延迟最大突发倍数不能小于最小突发倍数".to_string(),
        ));
    }
    if !policy.max_latency_ms_low_latency.is_finite() || policy.max_latency_ms_low_latency <= 0.0 {
        return Err(OboeBurstSpecError::InvalidPolicy(
            "低延迟最大延迟阈值必须为正有限值".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_stream_profile(
    profile: &StreamProfile,
    policy: &OboeBurstPolicy,
) -> Result<(), OboeBurstSpecError> {
    validate_policy(policy)?;
    if profile.stream_id.trim().is_empty() {
        return Err(OboeBurstSpecError::EmptyStreamId);
    }
    if profile.sample_rate_hz < policy.min_sample_rate_hz
        || profile.sample_rate_hz > policy.max_sample_rate_hz
    {
        return Err(OboeBurstSpecError::SampleRateOutOfRange {
            sample_rate_hz: profile.sample_rate_hz,
            min_hz: policy.min_sample_rate_hz,
            max_hz: policy.max_sample_rate_hz,
        });
    }
    if profile.channel_count < policy.min_channel_count
        || profile.channel_count > policy.max_channel_count
    {
        return Err(OboeBurstSpecError::ChannelCountOutOfRange {
            channel_count: profile.channel_count,
            min_channels: policy.min_channel_count,
            max_channels: policy.max_channel_count,
        });
    }
    if profile.frames_per_burst < policy.min_frames_per_burst
        || profile.frames_per_burst > policy.max_frames_per_burst
    {
        return Err(OboeBurstSpecError::FramesPerBurstOutOfRange {
            frames_per_burst: profile.frames_per_burst,
            min_frames: policy.min_frames_per_burst,
            max_frames: policy.max_frames_per_burst,
        });
    }
    if profile.buffer_capacity_frames < profile.frames_per_burst
        || profile.buffer_capacity_frames > policy.max_capacity_frames
    {
        return Err(OboeBurstSpecError::CapacityOutOfRange {
            capacity_frames: profile.buffer_capacity_frames,
            min_required_frames: profile.frames_per_burst,
            max_frames: policy.max_capacity_frames,
        });
    }
    if profile.buffer_size_frames == 0 {
        return Err(OboeBurstSpecError::ZeroBufferSize);
    }
    if profile.buffer_size_frames > profile.buffer_capacity_frames {
        return Err(OboeBurstSpecError::BufferExceedsCapacity {
            buffer_frames: profile.buffer_size_frames,
            capacity_frames: profile.buffer_capacity_frames,
        });
    }
    if profile.api == OboeAudioApi::AAudio
        && profile.android_api_level < policy.min_api_level_aaudio
    {
        return Err(OboeBurstSpecError::AAudioRequiresNewerApi {
            api_level: profile.android_api_level,
            min_api_level: policy.min_api_level_aaudio,
        });
    }
    if profile.sharing_mode == SharingMode::Exclusive && profile.api != OboeAudioApi::AAudio {
        return Err(OboeBurstSpecError::ExclusiveRequiresAAudio { api: profile.api });
    }
    Ok(())
}

pub fn compute_latency_ms(frames: u32, sample_rate_hz: u32) -> Result<f64, OboeBurstSpecError> {
    if sample_rate_hz == 0 {
        return Err(OboeBurstSpecError::SampleRateOutOfRange {
            sample_rate_hz,
            min_hz: 1,
            max_hz: MAX_SAMPLE_RATE_HZ_DEFAULT,
        });
    }
    Ok((f64::from(frames) * 1000.0) / f64::from(sample_rate_hz))
}

pub fn align_buffer_to_burst(
    frames: u32,
    frames_per_burst: u32,
    capacity_frames: u32,
) -> Result<u32, OboeBurstSpecError> {
    if frames_per_burst == 0 {
        return Err(OboeBurstSpecError::FramesPerBurstOutOfRange {
            frames_per_burst,
            min_frames: 1,
            max_frames: MAX_FRAMES_PER_BURST_DEFAULT,
        });
    }
    if capacity_frames < frames_per_burst {
        return Err(OboeBurstSpecError::CapacityOutOfRange {
            capacity_frames,
            min_required_frames: frames_per_burst,
            max_frames: MAX_CAPACITY_FRAMES_DEFAULT,
        });
    }
    let remainder = frames % frames_per_burst;
    let rounded = if frames == 0 {
        frames_per_burst
    } else if remainder == 0 {
        frames
    } else {
        frames
            .checked_add(frames_per_burst - remainder)
            .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
                context: "缓冲区帧数向上对齐突发帧倍数".to_string(),
            })?
    };
    if rounded <= capacity_frames {
        Ok(rounded)
    } else {
        Ok((capacity_frames / frames_per_burst) * frames_per_burst)
    }
}

pub fn evaluate_burst_alignment(
    profile: &StreamProfile,
    policy: &OboeBurstPolicy,
) -> Result<BurstAlignmentReport, OboeBurstSpecError> {
    validate_stream_profile(profile, policy)?;
    let is_burst_aligned = profile
        .buffer_size_frames
        .is_multiple_of(profile.frames_per_burst);
    let min_bursts = match profile.sharing_mode {
        SharingMode::Shared => policy.min_bursts_shared,
        SharingMode::Exclusive => policy.min_bursts_exclusive,
    };
    let min_frames = profile
        .frames_per_burst
        .checked_mul(min_bursts)
        .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
            context: "计算最小突发倍数对应帧数".to_string(),
        })?;
    let mut notes_zh = Vec::new();
    let max_aligned_capacity =
        (profile.buffer_capacity_frames / profile.frames_per_burst) * profile.frames_per_burst;
    let mut recommended = align_buffer_to_burst(
        profile.buffer_size_frames,
        profile.frames_per_burst,
        profile.buffer_capacity_frames,
    )?;
    let mut action = if is_burst_aligned {
        BufferTuningAction::Keep
    } else {
        notes_zh.push("当前缓冲区大小未对齐突发帧整数倍".to_string());
        BufferTuningAction::AlignUpToBurstMultiple
    };

    if recommended < min_frames {
        if min_frames <= profile.buffer_capacity_frames {
            recommended = min_frames;
            action = BufferTuningAction::IncreaseToMinimum;
            notes_zh.push(format!(
                "低于 {} 所需最小突发倍数 {min_bursts}",
                profile.sharing_mode.label_zh()
            ));
        } else {
            recommended = max_aligned_capacity;
            action = BufferTuningAction::CapToCapacity;
            notes_zh
                .push("缓冲区总容量不足以容纳最小突发倍数，已收敛至容量下最大对齐值".to_string());
        }
    }

    if profile.xrun_count >= policy.xrun_increase_threshold {
        let bumped = recommended
            .checked_add(profile.frames_per_burst)
            .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
                context: "欠载扩容增加一个突发帧周期".to_string(),
            })?;
        if bumped <= max_aligned_capacity {
            recommended = bumped;
            action = BufferTuningAction::IncreaseToMinimum;
            notes_zh.push(format!(
                "检测到 {} 次欠载/过载（阈值 {}），建议增加 1 个突发帧周期",
                profile.xrun_count, policy.xrun_increase_threshold
            ));
        } else {
            recommended = max_aligned_capacity;
            action = BufferTuningAction::CapToCapacity;
            notes_zh.push("欠载扩容受限于总容量上限".to_string());
        }
    }

    if profile.performance_mode == PerformanceMode::LowLatency {
        let max_low_latency_frames = profile
            .frames_per_burst
            .checked_mul(policy.max_bursts_low_latency)
            .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
                context: "计算低延迟最大允许帧数".to_string(),
            })?;
        if recommended > max_low_latency_frames {
            recommended = max_low_latency_frames.min(max_aligned_capacity);
            action = BufferTuningAction::ReduceForLowLatency;
            notes_zh.push(format!(
                "低延迟模式下建议将突发倍数限制在 {} 以内",
                policy.max_bursts_low_latency
            ));
        }
    }

    let burst_count = recommended / profile.frames_per_burst;
    let estimated_latency_ms = compute_latency_ms(recommended, profile.sample_rate_hz)?;
    if profile.performance_mode == PerformanceMode::LowLatency
        && estimated_latency_ms > policy.max_latency_ms_low_latency
    {
        notes_zh.push(format!(
            "预估缓冲延迟 {:.2} ms 高于低延迟目标上限 {:.2} ms",
            estimated_latency_ms, policy.max_latency_ms_low_latency
        ));
    }

    if notes_zh.is_empty() {
        notes_zh.push("缓冲区已与突发帧对齐且满足当前模式约束".to_string());
    }

    Ok(BurstAlignmentReport {
        stream_id: profile.stream_id.clone(),
        frames_per_burst: profile.frames_per_burst,
        current_buffer_frames: profile.buffer_size_frames,
        recommended_buffer_frames: recommended,
        burst_count,
        is_burst_aligned,
        estimated_latency_ms,
        action,
        notes_zh,
    })
}

pub fn plan_sharing_mode_switch(
    req: &ModeSwitchRequest,
    policy: &OboeBurstPolicy,
) -> Result<ModeSwitchPlan, OboeBurstSpecError> {
    validate_stream_profile(&req.current, policy)?;
    let min_bursts = match req.target_sharing_mode {
        SharingMode::Shared => policy.min_bursts_shared,
        SharingMode::Exclusive => policy.min_bursts_exclusive,
    };
    let max_bursts = policy.max_bursts_low_latency;
    if req.target_buffer_bursts < min_bursts || req.target_buffer_bursts > max_bursts {
        return Err(OboeBurstSpecError::InvalidTargetBurstCount {
            requested_bursts: req.target_buffer_bursts,
            min_bursts,
            max_bursts,
        });
    }

    let target_frames = req
        .current
        .frames_per_burst
        .checked_mul(req.target_buffer_bursts)
        .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
            context: "计算目标模式切换缓冲帧数".to_string(),
        })?;
    let current_latency_ms =
        compute_latency_ms(req.current.buffer_size_frames, req.current.sample_rate_hz)?;

    if req.elapsed_since_last_switch_ms < policy.min_switch_cooldown_ms {
        return Ok(ModeSwitchPlan {
            stream_id: req.current.stream_id.clone(),
            decision: SwitchDecision::RejectCooldownActive,
            effective_sharing_mode: req.current.sharing_mode,
            effective_performance_mode: req.current.performance_mode,
            effective_api: req.current.api,
            target_buffer_frames: req.current.buffer_size_frames,
            estimated_latency_ms: current_latency_ms,
            reason_zh: format!(
                "距离上次切换仅 {} ms，尚未达到冷却时间 {} ms",
                req.elapsed_since_last_switch_ms, policy.min_switch_cooldown_ms
            ),
        });
    }

    if target_frames > req.current.buffer_capacity_frames {
        return Ok(ModeSwitchPlan {
            stream_id: req.current.stream_id.clone(),
            decision: SwitchDecision::RejectInvalidBuffer,
            effective_sharing_mode: req.current.sharing_mode,
            effective_performance_mode: req.current.performance_mode,
            effective_api: req.current.api,
            target_buffer_frames: req.current.buffer_size_frames,
            estimated_latency_ms: current_latency_ms,
            reason_zh: format!(
                "目标缓冲大小 {target_frames} 帧超出总容量 {} 帧",
                req.current.buffer_capacity_frames
            ),
        });
    }

    let target_latency_ms = compute_latency_ms(target_frames, req.current.sample_rate_hz)?;

    if req.target_sharing_mode == SharingMode::Exclusive {
        let aaudio_ready = req.current.api == OboeAudioApi::AAudio
            && req.current.android_api_level >= policy.min_api_level_exclusive_mmap;
        let device_ready = req.current.exclusive_supported && req.current.mmap_supported;
        if !aaudio_ready || !device_ready {
            if req.allow_shared_fallback {
                let fallback_bursts = req.target_buffer_bursts.max(policy.min_bursts_shared);
                let fallback_frames = req
                    .current
                    .frames_per_burst
                    .checked_mul(fallback_bursts)
                    .ok_or_else(|| OboeBurstSpecError::ArithmeticOverflow {
                        context: "计算共享回退模式缓冲帧数".to_string(),
                    })?;
                if fallback_frames > req.current.buffer_capacity_frames {
                    return Ok(ModeSwitchPlan {
                        stream_id: req.current.stream_id.clone(),
                        decision: SwitchDecision::RejectInvalidBuffer,
                        effective_sharing_mode: req.current.sharing_mode,
                        effective_performance_mode: req.current.performance_mode,
                        effective_api: req.current.api,
                        target_buffer_frames: req.current.buffer_size_frames,
                        estimated_latency_ms: current_latency_ms,
                        reason_zh: "共享回退所需缓冲帧数超过总容量".to_string(),
                    });
                }
                let fallback_latency_ms =
                    compute_latency_ms(fallback_frames, req.current.sample_rate_hz)?;
                return Ok(ModeSwitchPlan {
                    stream_id: req.current.stream_id.clone(),
                    decision: SwitchDecision::AllowWithFallbackToShared,
                    effective_sharing_mode: SharingMode::Shared,
                    effective_performance_mode: req.target_performance_mode,
                    effective_api: req.current.api,
                    target_buffer_frames: fallback_frames,
                    estimated_latency_ms: fallback_latency_ms,
                    reason_zh: "设备或后端不满足 AAudio 独占 MMAP 条件，已允许回退为共享模式"
                        .to_string(),
                });
            }
            return Ok(ModeSwitchPlan {
                stream_id: req.current.stream_id.clone(),
                decision: SwitchDecision::RejectUnsupportedApi,
                effective_sharing_mode: req.current.sharing_mode,
                effective_performance_mode: req.current.performance_mode,
                effective_api: req.current.api,
                target_buffer_frames: req.current.buffer_size_frames,
                estimated_latency_ms: current_latency_ms,
                reason_zh: "当前设备或后端不支持 AAudio 独占 MMAP 模式且禁止共享回退".to_string(),
            });
        }
    }

    Ok(ModeSwitchPlan {
        stream_id: req.current.stream_id.clone(),
        decision: SwitchDecision::AllowImmediate,
        effective_sharing_mode: req.target_sharing_mode,
        effective_performance_mode: req.target_performance_mode,
        effective_api: req.current.api,
        target_buffer_frames: target_frames,
        estimated_latency_ms: target_latency_ms,
        reason_zh: format!(
            "已允许切换至{}{}",
            req.target_sharing_mode.label_zh(),
            req.target_performance_mode.label_zh()
        ),
    })
}

pub fn audit_stream_batch(
    profiles: &[StreamProfile],
    policy: &OboeBurstPolicy,
) -> Result<BatchAuditSummary, OboeBurstSpecError> {
    validate_policy(policy)?;
    let mut seen_ids = BTreeSet::new();
    let mut api_counts = BTreeMap::new();
    let mut sharing_counts = BTreeMap::new();
    let mut invalid_reasons = BTreeMap::new();
    let mut unique_sample_rates = BTreeSet::new();
    let mut valid_streams = 0usize;
    let mut invalid_streams = 0usize;
    let mut aligned_streams = 0usize;
    let mut exclusive_ready_streams = 0usize;

    for profile in profiles {
        if !seen_ids.insert(profile.stream_id.clone()) {
            return Err(OboeBurstSpecError::DuplicateStreamId {
                stream_id: profile.stream_id.clone(),
            });
        }
        *api_counts
            .entry(profile.api.label_zh().to_string())
            .or_insert(0) += 1;
        *sharing_counts
            .entry(profile.sharing_mode.label_zh().to_string())
            .or_insert(0) += 1;
        unique_sample_rates.insert(profile.sample_rate_hz);

        match validate_stream_profile(profile, policy) {
            Ok(()) => {
                valid_streams += 1;
                if profile
                    .buffer_size_frames
                    .is_multiple_of(profile.frames_per_burst)
                {
                    aligned_streams += 1;
                }
                if profile.api == OboeAudioApi::AAudio
                    && profile.android_api_level >= policy.min_api_level_exclusive_mmap
                    && profile.mmap_supported
                    && profile.exclusive_supported
                {
                    exclusive_ready_streams += 1;
                }
            }
            Err(err) => {
                invalid_streams += 1;
                invalid_reasons.insert(profile.stream_id.clone(), err.message_zh());
            }
        }
    }

    Ok(BatchAuditSummary {
        total_streams: profiles.len(),
        valid_streams,
        invalid_streams,
        aligned_streams,
        exclusive_ready_streams,
        api_counts,
        sharing_counts,
        invalid_reasons,
        unique_sample_rates,
    })
}

#[cfg(test)]
mod tests;
