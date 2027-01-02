use core::f64::consts::FRAC_PI_2;
use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverloadSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidLoadThreshold {
        field_name: &'static str,
        value_permille: u16,
    },
    InvalidThresholdOrdering {
        safe_resume_permille: u16,
        warn_permille: u16,
        trip_permille: u16,
    },
    InvalidConsecutiveTripBlocks {
        blocks: u32,
    },
    InvalidXrunBurstConfig {
        window_ms: u64,
        trip_count: u32,
    },
    InvalidFadeDuration {
        field_name: &'static str,
        duration_ms: u32,
    },
    InvalidBackoffConfig {
        initial_ms: u64,
        max_ms: u64,
        multiplier_num: u32,
        multiplier_den: u32,
        jitter_permille: u16,
    },
    InvalidRecoveryProbeBlocks {
        blocks: u32,
    },
    InvalidStableResetWindow {
        window_ms: u64,
    },
    InvalidLatchLimit {
        limit: u32,
    },
    InvalidBlockFrames {
        frames: u32,
    },
    InvalidBlockLoad {
        load_permille: u16,
    },
    InvalidChannelId,
    InvalidChannelLoad {
        channel_id: String,
        load_permille: u16,
    },
    DuplicateChannelId {
        channel_id: String,
    },
    UnknownChannelId {
        channel_id: String,
    },
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    InvalidStateForOperation {
        current_state: ProtectionState,
        operation: &'static str,
    },
}

impl fmt::Display for OverloadSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围，当前值为 {} 赫兹，允许区间为 8000 至 384000 赫兹",
                    sample_rate_hz
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(
                    f,
                    "缓冲帧数超出允许范围，当前值为 {} 帧，允许区间为 16 至 8192 帧",
                    buffer_frames
                )
            }
            Self::InvalidLoadThreshold {
                field_name,
                value_permille,
            } => {
                write!(
                    f,
                    "负载阈值参数 {} 无效，当前千分比为 {}，允许区间为 1 至 1000",
                    field_name, value_permille
                )
            }
            Self::InvalidThresholdOrdering {
                safe_resume_permille,
                warn_permille,
                trip_permille,
            } => {
                write!(
                    f,
                    "负载阈值顺序无效，必须满足安全恢复阈值 {} 小于预警阈值 {} 且小于触发阈值 {}",
                    safe_resume_permille, warn_permille, trip_permille
                )
            }
            Self::InvalidConsecutiveTripBlocks { blocks } => {
                write!(
                    f,
                    "连续过载触发块数无效，当前值为 {}，必须至少为 1 块",
                    blocks
                )
            }
            Self::InvalidXrunBurstConfig {
                window_ms,
                trip_count,
            } => {
                write!(
                    f,
                    "缓冲异常突发窗口配置无效，窗口时长为 {} 毫秒，触发次数为 {}，二者均须大于零",
                    window_ms, trip_count
                )
            }
            Self::InvalidFadeDuration {
                field_name,
                duration_ms,
            } => {
                write!(
                    f,
                    "淡变时长参数 {} 无效，当前值为 {} 毫秒，允许区间为 1 至 5000 毫秒",
                    field_name, duration_ms
                )
            }
            Self::InvalidBackoffConfig {
                initial_ms,
                max_ms,
                multiplier_num,
                multiplier_den,
                jitter_permille,
            } => {
                write!(
                    f,
                    "自动恢复退避配置无效，初始退避 {} 毫秒，上限 {} 毫秒，倍率 {}/{}，抖动千分比 {}",
                    initial_ms, max_ms, multiplier_num, multiplier_den, jitter_permille
                )
            }
            Self::InvalidRecoveryProbeBlocks { blocks } => {
                write!(
                    f,
                    "恢复探测稳定块数无效，当前值为 {}，必须至少为 1 块",
                    blocks
                )
            }
            Self::InvalidStableResetWindow { window_ms } => {
                write!(
                    f,
                    "稳定归零窗口时长无效，当前值为 {} 毫秒，必须大于零",
                    window_ms
                )
            }
            Self::InvalidLatchLimit { limit } => {
                write!(
                    f,
                    "连续熔断锁定上限无效，当前值为 {}，必须至少为 1 次",
                    limit
                )
            }
            Self::InvalidBlockFrames { frames } => {
                write!(f, "音频块帧数无效，当前值为 {}，必须大于零", frames)
            }
            Self::InvalidBlockLoad { load_permille } => {
                write!(
                    f,
                    "音频块负载指标超出上限，当前千分比为 {}，允许最大值为 2000",
                    load_permille
                )
            }
            Self::InvalidChannelId => write!(f, "音频通路标识不可为空或仅包含空白字符"),
            Self::InvalidChannelLoad {
                channel_id,
                load_permille,
            } => {
                write!(
                    f,
                    "音频通路 {} 的预估负载千分比 {} 无效，允许最大值为 1000",
                    channel_id, load_permille
                )
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "音频通路标识 {} 已注册，不可重复添加", channel_id)
            }
            Self::UnknownChannelId { channel_id } => {
                write!(f, "未找到指定的音频通路标识 {}", channel_id)
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "音频块时间戳不可倒退，上一时间戳为 {} 毫秒，当前时间戳为 {} 毫秒",
                    previous_ms, current_ms
                )
            }
            Self::InvalidStateForOperation {
                current_state,
                operation,
            } => {
                write!(
                    f,
                    "当前保护状态 {} 不允许执行操作 {}",
                    current_state.label_zh(),
                    operation
                )
            }
        }
    }
}

impl std::error::Error for OverloadSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverloadTriggerKind {
    DspLoadSpike,
    BufferUnderrun,
    BufferOverrun,
    DeadlineMiss,
    DenormalStorm,
    PluginFault,
}

impl OverloadTriggerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DspLoadSpike => "实时处理负载过载",
            Self::BufferUnderrun => "输出缓冲欠载",
            Self::BufferOverrun => "输入缓冲溢载",
            Self::DeadlineMiss => "回调截止时间违约",
            Self::DenormalStorm => "异常浮点峰值风暴",
            Self::PluginFault => "插件处理故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveKind {
    Linear,
    CosineSCurve,
    EqualPower,
    Exponential,
}

impl FadeCurveKind {
    pub fn evaluate_gain_progress(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::CosineSCurve => 0.5 * (1.0 - (PI * t).cos()),
            Self::EqualPower => (FRAC_PI_2 * t).sin(),
            Self::Exponential => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let k = 4.0_f64;
                    ((k * t).exp() - 1.0) / (k.exp() - 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionState {
    Normal,
    Warning,
    FadingOut,
    MutedBackoff,
    RecoveryProbing,
    FadingIn,
    LatchedFault,
}

impl ProtectionState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常输出",
            Self::Warning => "高负载预警",
            Self::FadingOut => "软静音淡出中",
            Self::MutedBackoff => "静音退避冷却中",
            Self::RecoveryProbing => "自动恢复探测中",
            Self::FadingIn => "平滑淡入恢复中",
            Self::LatchedFault => "连续过载锁定熔断",
        }
    }

    pub fn is_audio_protected(self) -> bool {
        matches!(
            self,
            Self::FadingOut | Self::MutedBackoff | Self::RecoveryProbing | Self::LatchedFault
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    MasterBus,
    MonitorBus,
    AuxReturn,
    InstrumentTrack,
    AudioTrack,
    SidechainFeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassPriority {
    CriticalKeep,
    SheddableNormal,
    SheddableFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelProtectionNode {
    pub channel_id: String,
    pub role: ChannelRole,
    pub priority: BypassPriority,
    pub estimated_dsp_permille: u16,
    pub bypassed: bool,
}

impl ChannelProtectionNode {
    pub fn new(
        channel_id: impl Into<String>,
        role: ChannelRole,
        priority: BypassPriority,
        estimated_dsp_permille: u16,
    ) -> Result<Self, OverloadSpecError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(OverloadSpecError::InvalidChannelId);
        }
        if estimated_dsp_permille > 1000 {
            return Err(OverloadSpecError::InvalidChannelLoad {
                channel_id: id,
                load_permille: estimated_dsp_permille,
            });
        }
        let effective_priority = match role {
            ChannelRole::MasterBus | ChannelRole::MonitorBus => BypassPriority::CriticalKeep,
            _ => priority,
        };
        Ok(Self {
            channel_id: id,
            role,
            priority: effective_priority,
            estimated_dsp_permille,
            bypassed: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadPolicyConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub warn_load_permille: u16,
    pub trip_load_permille: u16,
    pub safe_resume_load_permille: u16,
    pub consecutive_trip_blocks: u32,
    pub xrun_burst_window_ms: u64,
    pub xrun_burst_trip_count: u32,
    pub fade_out_ms: u32,
    pub fade_in_ms: u32,
    pub fade_out_curve: FadeCurveKind,
    pub fade_in_curve: FadeCurveKind,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub backoff_multiplier_num: u32,
    pub backoff_multiplier_den: u32,
    pub jitter_permille: u16,
    pub recovery_probe_blocks: u32,
    pub stable_reset_window_ms: u64,
    pub max_consecutive_trips_before_latch: u32,
    pub shed_non_critical_on_trip: bool,
}

impl OverloadPolicyConfig {
    pub fn studio_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            warn_load_permille: 750,
            trip_load_permille: 920,
            safe_resume_load_permille: 600,
            consecutive_trip_blocks: 3,
            xrun_burst_window_ms: 1_000,
            xrun_burst_trip_count: 2,
            fade_out_ms: 15,
            fade_in_ms: 35,
            fade_out_curve: FadeCurveKind::CosineSCurve,
            fade_in_curve: FadeCurveKind::CosineSCurve,
            initial_backoff_ms: 250,
            max_backoff_ms: 8_000,
            backoff_multiplier_num: 2,
            backoff_multiplier_den: 1,
            jitter_permille: 100,
            recovery_probe_blocks: 6,
            stable_reset_window_ms: 5_000,
            max_consecutive_trips_before_latch: 5,
            shed_non_critical_on_trip: true,
        }
    }

    pub fn validate(&self) -> Result<(), OverloadSpecError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(OverloadSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(16..=8_192).contains(&self.buffer_frames) {
            return Err(OverloadSpecError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if self.safe_resume_load_permille == 0 || self.safe_resume_load_permille > 1_000 {
            return Err(OverloadSpecError::InvalidLoadThreshold {
                field_name: "安全恢复负载阈值",
                value_permille: self.safe_resume_load_permille,
            });
        }
        if self.warn_load_permille == 0 || self.warn_load_permille > 1_000 {
            return Err(OverloadSpecError::InvalidLoadThreshold {
                field_name: "预警负载阈值",
                value_permille: self.warn_load_permille,
            });
        }
        if self.trip_load_permille == 0 || self.trip_load_permille > 1_000 {
            return Err(OverloadSpecError::InvalidLoadThreshold {
                field_name: "过载触发负载阈值",
                value_permille: self.trip_load_permille,
            });
        }
        if !(self.safe_resume_load_permille < self.warn_load_permille
            && self.warn_load_permille < self.trip_load_permille)
        {
            return Err(OverloadSpecError::InvalidThresholdOrdering {
                safe_resume_permille: self.safe_resume_load_permille,
                warn_permille: self.warn_load_permille,
                trip_permille: self.trip_load_permille,
            });
        }
        if self.consecutive_trip_blocks == 0 {
            return Err(OverloadSpecError::InvalidConsecutiveTripBlocks {
                blocks: self.consecutive_trip_blocks,
            });
        }
        if self.xrun_burst_window_ms == 0 || self.xrun_burst_trip_count == 0 {
            return Err(OverloadSpecError::InvalidXrunBurstConfig {
                window_ms: self.xrun_burst_window_ms,
                trip_count: self.xrun_burst_trip_count,
            });
        }
        if !(1..=5_000).contains(&self.fade_out_ms) {
            return Err(OverloadSpecError::InvalidFadeDuration {
                field_name: "软静音淡出时长",
                duration_ms: self.fade_out_ms,
            });
        }
        if !(1..=5_000).contains(&self.fade_in_ms) {
            return Err(OverloadSpecError::InvalidFadeDuration {
                field_name: "恢复淡入时长",
                duration_ms: self.fade_in_ms,
            });
        }
        if self.initial_backoff_ms == 0
            || self.max_backoff_ms < self.initial_backoff_ms
            || self.backoff_multiplier_den == 0
            || self.backoff_multiplier_num <= self.backoff_multiplier_den
            || self.jitter_permille > 250
        {
            return Err(OverloadSpecError::InvalidBackoffConfig {
                initial_ms: self.initial_backoff_ms,
                max_ms: self.max_backoff_ms,
                multiplier_num: self.backoff_multiplier_num,
                multiplier_den: self.backoff_multiplier_den,
                jitter_permille: self.jitter_permille,
            });
        }
        if self.recovery_probe_blocks == 0 {
            return Err(OverloadSpecError::InvalidRecoveryProbeBlocks {
                blocks: self.recovery_probe_blocks,
            });
        }
        if self.stable_reset_window_ms == 0 {
            return Err(OverloadSpecError::InvalidStableResetWindow {
                window_ms: self.stable_reset_window_ms,
            });
        }
        if self.max_consecutive_trips_before_latch == 0 {
            return Err(OverloadSpecError::InvalidLatchLimit {
                limit: self.max_consecutive_trips_before_latch,
            });
        }
        Ok(())
    }

    pub fn block_duration_us(&self) -> u64 {
        let frames = u64::from(self.buffer_frames);
        let rate = u64::from(self.sample_rate_hz).max(1);
        frames.saturating_mul(1_000_000) / rate
    }

    pub fn fade_out_frames(&self) -> u64 {
        let rate = u64::from(self.sample_rate_hz);
        let ms = u64::from(self.fade_out_ms);
        rate.saturating_mul(ms).div_ceil(1_000).max(1)
    }

    pub fn fade_in_frames(&self) -> u64 {
        let rate = u64::from(self.sample_rate_hz);
        let ms = u64::from(self.fade_in_ms);
        rate.saturating_mul(ms).div_ceil(1_000).max(1)
    }

    pub fn compute_backoff_ms(&self, attempt: u32, deterministic_seed: u64) -> u64 {
        let exponent = attempt.saturating_sub(1).min(30);
        let mut base = self.initial_backoff_ms as u128;
        let num = u128::from(self.backoff_multiplier_num);
        let den = u128::from(self.backoff_multiplier_den.max(1));
        let cap = u128::from(self.max_backoff_ms);
        for _ in 0..exponent {
            base = base.saturating_mul(num) / den;
            if base >= cap {
                base = cap;
                break;
            }
        }
        let clamped_base = base.min(cap) as u64;
        if self.jitter_permille == 0 {
            return clamped_base.max(1);
        }
        let spread = clamped_base.saturating_mul(u64::from(self.jitter_permille)) / 1_000;
        if spread == 0 {
            return clamped_base.max(1);
        }
        let hash = splitmix64(
            deterministic_seed ^ (u64::from(attempt).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        );
        let span = spread.saturating_mul(2).saturating_add(1);
        let offset = hash % span;
        let jittered = clamped_base.saturating_sub(spread).saturating_add(offset);
        jittered.clamp(1, self.max_backoff_ms)
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlockTelemetry {
    pub timestamp_ms: u64,
    pub frames: u32,
    pub dsp_load_permille: u16,
    pub xrun_count: u32,
    pub overrun_count: u32,
    pub deadline_missed: bool,
    pub denormal_detected: bool,
    pub faulty_channel_id: Option<String>,
}

impl AudioBlockTelemetry {
    pub fn healthy(timestamp_ms: u64, frames: u32, dsp_load_permille: u16) -> Self {
        Self {
            timestamp_ms,
            frames,
            dsp_load_permille,
            xrun_count: 0,
            overrun_count: 0,
            deadline_missed: false,
            denormal_detected: false,
            faulty_channel_id: None,
        }
    }

    pub fn validate(&self) -> Result<(), OverloadSpecError> {
        if self.frames == 0 {
            return Err(OverloadSpecError::InvalidBlockFrames {
                frames: self.frames,
            });
        }
        if self.dsp_load_permille > 2_000 {
            return Err(OverloadSpecError::InvalidBlockLoad {
                load_permille: self.dsp_load_permille,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtectionAction {
    HoldNormal,
    EmitWarning {
        dsp_load_permille: u16,
        consecutive_overload_blocks: u32,
    },
    BeginSoftMute {
        fade_frames: u64,
        reason: OverloadTriggerKind,
        backoff_attempt: u32,
    },
    HoldMutedBackoff {
        remaining_ms: u64,
        attempt: u32,
    },
    BeginRecoveryProbe {
        required_blocks: u32,
    },
    BeginSoftFadeIn {
        fade_frames: u64,
    },
    CompleteRecovery {
        total_recoveries: u64,
    },
    ResetBackoffAfterStability,
    LatchFault {
        total_consecutive_trips: u32,
        reason: OverloadTriggerKind,
    },
    ShedChannels {
        channel_ids: Vec<String>,
    },
    RestoreChannels {
        channel_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectionEvent {
    pub timestamp_ms: u64,
    pub from_state: ProtectionState,
    pub to_state: ProtectionState,
    pub reason: Option<OverloadTriggerKind>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockDecision {
    pub state: ProtectionState,
    pub start_gain: f64,
    pub end_gain: f64,
    pub actions: Vec<ProtectionAction>,
    pub backoff_attempt: u32,
    pub consecutive_trips: u32,
    pub active_shed_channels: BTreeSet<String>,
    pub recent_xrun_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverloadGuardSnapshot {
    pub state: ProtectionState,
    pub current_gain: f64,
    pub backoff_attempt: u32,
    pub consecutive_trips: u32,
    pub backoff_deadline_ms: u64,
    pub consecutive_overload_blocks: u32,
    pub consecutive_probe_ok_blocks: u32,
    pub active_shed_channels: BTreeSet<String>,
    pub trip_counts_by_kind: BTreeMap<OverloadTriggerKind, u64>,
    pub total_muted_ms: u64,
    pub total_recoveries: u64,
    pub registered_channel_count: usize,
    pub event_count: usize,
}

#[derive(Debug, Clone)]
pub struct AudioEngineOverloadGuard {
    config: OverloadPolicyConfig,
    state: ProtectionState,
    current_gain: f64,
    ramp_start_gain: f64,
    ramp_target_gain: f64,
    ramp_elapsed_frames: u64,
    ramp_total_frames: u64,
    consecutive_overload_blocks: u32,
    consecutive_probe_ok_blocks: u32,
    backoff_attempt: u32,
    consecutive_trips: u32,
    backoff_deadline_ms: u64,
    normal_since_ms: Option<u64>,
    last_timestamp_ms: Option<u64>,
    xrun_history: Vec<(u64, u32)>,
    channels: BTreeMap<String, ChannelProtectionNode>,
    shed_channels: BTreeSet<String>,
    trip_counts_by_kind: BTreeMap<OverloadTriggerKind, u64>,
    total_muted_ms: u64,
    total_recoveries: u64,
    event_log: Vec<ProtectionEvent>,
}

impl AudioEngineOverloadGuard {
    pub fn new(config: OverloadPolicyConfig) -> Result<Self, OverloadSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ProtectionState::Normal,
            current_gain: 1.0,
            ramp_start_gain: 1.0,
            ramp_target_gain: 1.0,
            ramp_elapsed_frames: 0,
            ramp_total_frames: 0,
            consecutive_overload_blocks: 0,
            consecutive_probe_ok_blocks: 0,
            backoff_attempt: 0,
            consecutive_trips: 0,
            backoff_deadline_ms: 0,
            normal_since_ms: None,
            last_timestamp_ms: None,
            xrun_history: Vec::new(),
            channels: BTreeMap::new(),
            shed_channels: BTreeSet::new(),
            trip_counts_by_kind: BTreeMap::new(),
            total_muted_ms: 0,
            total_recoveries: 0,
            event_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &OverloadPolicyConfig {
        &self.config
    }

    pub fn state(&self) -> ProtectionState {
        self.state
    }

    pub fn current_gain(&self) -> f64 {
        self.current_gain
    }

    pub fn event_log(&self) -> &[ProtectionEvent] {
        &self.event_log
    }

    pub fn update_config(&mut self, config: OverloadPolicyConfig) -> Result<(), OverloadSpecError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn register_channel(
        &mut self,
        node: ChannelProtectionNode,
    ) -> Result<(), OverloadSpecError> {
        if node.channel_id.trim().is_empty() {
            return Err(OverloadSpecError::InvalidChannelId);
        }
        if node.estimated_dsp_permille > 1_000 {
            return Err(OverloadSpecError::InvalidChannelLoad {
                channel_id: node.channel_id,
                load_permille: node.estimated_dsp_permille,
            });
        }
        if self.channels.contains_key(&node.channel_id) {
            return Err(OverloadSpecError::DuplicateChannelId {
                channel_id: node.channel_id,
            });
        }
        self.channels.insert(node.channel_id.clone(), node);
        Ok(())
    }

    pub fn unregister_channel(&mut self, channel_id: &str) -> Result<(), OverloadSpecError> {
        if self.channels.remove(channel_id).is_none() {
            return Err(OverloadSpecError::UnknownChannelId {
                channel_id: channel_id.to_string(),
            });
        }
        self.shed_channels.remove(channel_id);
        Ok(())
    }

    pub fn snapshot(&self) -> OverloadGuardSnapshot {
        OverloadGuardSnapshot {
            state: self.state,
            current_gain: self.current_gain,
            backoff_attempt: self.backoff_attempt,
            consecutive_trips: self.consecutive_trips,
            backoff_deadline_ms: self.backoff_deadline_ms,
            consecutive_overload_blocks: self.consecutive_overload_blocks,
            consecutive_probe_ok_blocks: self.consecutive_probe_ok_blocks,
            active_shed_channels: self.shed_channels.clone(),
            trip_counts_by_kind: self.trip_counts_by_kind.clone(),
            total_muted_ms: self.total_muted_ms,
            total_recoveries: self.total_recoveries,
            registered_channel_count: self.channels.len(),
            event_count: self.event_log.len(),
        }
    }

    pub fn manual_unlatch_and_probe(
        &mut self,
        now_ms: u64,
    ) -> Result<BlockDecision, OverloadSpecError> {
        self.check_monotonic_timestamp(now_ms)?;
        if self.state != ProtectionState::LatchedFault {
            return Err(OverloadSpecError::InvalidStateForOperation {
                current_state: self.state,
                operation: "解除锁定并进入恢复探测",
            });
        }
        let prev = self.state;
        self.state = ProtectionState::RecoveryProbing;
        self.consecutive_trips = 0;
        self.consecutive_probe_ok_blocks = 0;
        self.consecutive_overload_blocks = 0;
        self.backoff_attempt = 1;
        self.current_gain = 0.0;
        self.last_timestamp_ms = Some(now_ms);
        self.record_event(
            now_ms,
            prev,
            self.state,
            None,
            "人工确认解除熔断锁定，进入自动恢复探测阶段".to_string(),
        );
        Ok(BlockDecision {
            state: self.state,
            start_gain: 0.0,
            end_gain: 0.0,
            actions: vec![ProtectionAction::BeginRecoveryProbe {
                required_blocks: self.config.recovery_probe_blocks,
            }],
            backoff_attempt: self.backoff_attempt,
            consecutive_trips: self.consecutive_trips,
            active_shed_channels: self.shed_channels.clone(),
            recent_xrun_count: self.recent_xrun_total(now_ms),
        })
    }

    pub fn manual_reset(&mut self, now_ms: u64) -> Result<(), OverloadSpecError> {
        self.check_monotonic_timestamp(now_ms)?;
        let prev = self.state;
        self.state = ProtectionState::Normal;
        self.current_gain = 1.0;
        self.ramp_start_gain = 1.0;
        self.ramp_target_gain = 1.0;
        self.ramp_elapsed_frames = 0;
        self.ramp_total_frames = 0;
        self.consecutive_overload_blocks = 0;
        self.consecutive_probe_ok_blocks = 0;
        self.backoff_attempt = 0;
        self.consecutive_trips = 0;
        self.backoff_deadline_ms = 0;
        self.normal_since_ms = Some(now_ms);
        self.last_timestamp_ms = Some(now_ms);
        self.xrun_history.clear();
        for node in self.channels.values_mut() {
            node.bypassed = false;
        }
        self.shed_channels.clear();
        self.record_event(
            now_ms,
            prev,
            ProtectionState::Normal,
            None,
            "人工执行过载保护全量复位并恢复全部通路".to_string(),
        );
        Ok(())
    }

    pub fn process_block(
        &mut self,
        telemetry: &AudioBlockTelemetry,
    ) -> Result<BlockDecision, OverloadSpecError> {
        telemetry.validate()?;
        self.check_monotonic_timestamp(telemetry.timestamp_ms)?;
        let delta_ms = match self.last_timestamp_ms {
            Some(prev) => telemetry.timestamp_ms.saturating_sub(prev),
            None => 0,
        };
        if matches!(
            self.state,
            ProtectionState::MutedBackoff
                | ProtectionState::RecoveryProbing
                | ProtectionState::LatchedFault
        ) {
            self.total_muted_ms = self.total_muted_ms.saturating_add(delta_ms);
        }
        self.last_timestamp_ms = Some(telemetry.timestamp_ms);

        let block_xruns = telemetry.xrun_count.saturating_add(telemetry.overrun_count);
        if block_xruns > 0 {
            self.xrun_history
                .push((telemetry.timestamp_ms, block_xruns));
        }
        self.prune_xrun_history(telemetry.timestamp_ms);
        let recent_xrun_count = self.recent_xrun_total(telemetry.timestamp_ms);

        let start_gain = self.current_gain;
        let mut actions = Vec::new();
        let immediate_trigger = self.detect_immediate_trigger(telemetry, recent_xrun_count);

        match self.state {
            ProtectionState::Normal | ProtectionState::Warning => {
                if let Some(reason) = immediate_trigger {
                    self.trigger_soft_mute(telemetry, reason, &mut actions);
                    self.advance_fade_out_step(telemetry, &mut actions);
                } else if telemetry.dsp_load_permille >= self.config.trip_load_permille {
                    self.consecutive_overload_blocks =
                        self.consecutive_overload_blocks.saturating_add(1);
                    if self.consecutive_overload_blocks >= self.config.consecutive_trip_blocks {
                        self.trigger_soft_mute(
                            telemetry,
                            OverloadTriggerKind::DspLoadSpike,
                            &mut actions,
                        );
                        self.advance_fade_out_step(telemetry, &mut actions);
                    } else {
                        if self.state != ProtectionState::Warning {
                            let prev = self.state;
                            self.state = ProtectionState::Warning;
                            self.normal_since_ms = None;
                            self.record_event(
                                telemetry.timestamp_ms,
                                prev,
                                ProtectionState::Warning,
                                Some(OverloadTriggerKind::DspLoadSpike),
                                "实时负载突破触发线，进入连续计数预警状态".to_string(),
                            );
                        }
                        actions.push(ProtectionAction::EmitWarning {
                            dsp_load_permille: telemetry.dsp_load_permille,
                            consecutive_overload_blocks: self.consecutive_overload_blocks,
                        });
                    }
                } else if telemetry.dsp_load_permille >= self.config.warn_load_permille {
                    self.consecutive_overload_blocks = 0;
                    if self.state != ProtectionState::Warning {
                        let prev = self.state;
                        self.state = ProtectionState::Warning;
                        self.normal_since_ms = None;
                        self.record_event(
                            telemetry.timestamp_ms,
                            prev,
                            ProtectionState::Warning,
                            None,
                            "实时负载进入预警区间".to_string(),
                        );
                    }
                    actions.push(ProtectionAction::EmitWarning {
                        dsp_load_permille: telemetry.dsp_load_permille,
                        consecutive_overload_blocks: 0,
                    });
                } else {
                    self.consecutive_overload_blocks = 0;
                    if self.state == ProtectionState::Warning {
                        let prev = self.state;
                        self.state = ProtectionState::Normal;
                        self.normal_since_ms = Some(telemetry.timestamp_ms);
                        self.record_event(
                            telemetry.timestamp_ms,
                            prev,
                            ProtectionState::Normal,
                            None,
                            "实时负载回落至安全区间，解除预警".to_string(),
                        );
                    } else if self.normal_since_ms.is_none() {
                        self.normal_since_ms = Some(telemetry.timestamp_ms);
                    }
                    self.check_stable_backoff_reset(telemetry.timestamp_ms, &mut actions);
                    if actions.is_empty() {
                        actions.push(ProtectionAction::HoldNormal);
                    }
                }
            }
            ProtectionState::FadingOut => {
                self.advance_fade_out_step(telemetry, &mut actions);
            }
            ProtectionState::MutedBackoff => {
                self.current_gain = 0.0;
                if telemetry.timestamp_ms >= self.backoff_deadline_ms {
                    let block_is_safe = immediate_trigger.is_none()
                        && telemetry.dsp_load_permille <= self.config.safe_resume_load_permille;
                    if block_is_safe {
                        let prev = self.state;
                        self.state = ProtectionState::RecoveryProbing;
                        self.consecutive_probe_ok_blocks = 1;
                        self.record_event(
                            telemetry.timestamp_ms,
                            prev,
                            ProtectionState::RecoveryProbing,
                            None,
                            "退避冷却期结束且负载安全，进入恢复探测阶段".to_string(),
                        );
                        actions.push(ProtectionAction::BeginRecoveryProbe {
                            required_blocks: self.config.recovery_probe_blocks,
                        });
                        if self.consecutive_probe_ok_blocks >= self.config.recovery_probe_blocks {
                            self.begin_fade_in(telemetry, &mut actions);
                        }
                    } else {
                        let extra_wait = self.config.compute_backoff_ms(
                            self.backoff_attempt.max(1),
                            telemetry.timestamp_ms,
                        );
                        self.backoff_deadline_ms =
                            telemetry.timestamp_ms.saturating_add(extra_wait);
                        actions.push(ProtectionAction::HoldMutedBackoff {
                            remaining_ms: extra_wait,
                            attempt: self.backoff_attempt,
                        });
                    }
                } else {
                    let remaining_ms = self
                        .backoff_deadline_ms
                        .saturating_sub(telemetry.timestamp_ms);
                    actions.push(ProtectionAction::HoldMutedBackoff {
                        remaining_ms,
                        attempt: self.backoff_attempt,
                    });
                }
            }
            ProtectionState::RecoveryProbing => {
                self.current_gain = 0.0;
                let probe_failed_reason = immediate_trigger.or_else(|| {
                    if telemetry.dsp_load_permille > self.config.safe_resume_load_permille {
                        Some(OverloadTriggerKind::DspLoadSpike)
                    } else {
                        None
                    }
                });
                if let Some(reason) = probe_failed_reason {
                    self.handle_probe_failure(telemetry, reason, &mut actions);
                } else {
                    self.consecutive_probe_ok_blocks =
                        self.consecutive_probe_ok_blocks.saturating_add(1);
                    if self.consecutive_probe_ok_blocks >= self.config.recovery_probe_blocks {
                        self.begin_fade_in(telemetry, &mut actions);
                    } else {
                        actions.push(ProtectionAction::BeginRecoveryProbe {
                            required_blocks: self
                                .config
                                .recovery_probe_blocks
                                .saturating_sub(self.consecutive_probe_ok_blocks),
                        });
                    }
                }
            }
            ProtectionState::FadingIn => {
                let re_trip_reason = immediate_trigger.or_else(|| {
                    if telemetry.dsp_load_permille >= self.config.trip_load_permille {
                        Some(OverloadTriggerKind::DspLoadSpike)
                    } else {
                        None
                    }
                });
                if let Some(reason) = re_trip_reason {
                    self.trigger_soft_mute(telemetry, reason, &mut actions);
                    self.advance_fade_out_step(telemetry, &mut actions);
                } else {
                    self.advance_fade_in_step(telemetry, &mut actions);
                }
            }
            ProtectionState::LatchedFault => {
                self.current_gain = 0.0;
                let reason = match immediate_trigger {
                    Some(kind) => kind,
                    None => OverloadTriggerKind::DspLoadSpike,
                };
                actions.push(ProtectionAction::LatchFault {
                    total_consecutive_trips: self.consecutive_trips,
                    reason,
                });
            }
        }

        Ok(BlockDecision {
            state: self.state,
            start_gain,
            end_gain: self.current_gain,
            actions,
            backoff_attempt: self.backoff_attempt,
            consecutive_trips: self.consecutive_trips,
            active_shed_channels: self.shed_channels.clone(),
            recent_xrun_count,
        })
    }

    pub fn apply_gain_ramp_to_buffer(
        start_gain: f64,
        end_gain: f64,
        curve: FadeCurveKind,
        samples: &mut [f64],
    ) {
        let len = samples.len();
        if len == 0 {
            return;
        }
        let s0 = start_gain.clamp(0.0, 1.0);
        let s1 = end_gain.clamp(0.0, 1.0);
        if len == 1 {
            samples[0] *= s1;
            return;
        }
        let denom = (len - 1) as f64;
        for (idx, sample) in samples.iter_mut().enumerate() {
            let linear_t = (idx as f64) / denom;
            let shaped = curve.evaluate_gain_progress(linear_t);
            let gain = s0 + (s1 - s0) * shaped;
            *sample *= gain;
        }
    }

    fn check_monotonic_timestamp(&self, now_ms: u64) -> Result<(), OverloadSpecError> {
        if let Some(prev) = self.last_timestamp_ms {
            if now_ms < prev {
                return Err(OverloadSpecError::TimestampRegression {
                    previous_ms: prev,
                    current_ms: now_ms,
                });
            }
        }
        Ok(())
    }

    fn prune_xrun_history(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.config.xrun_burst_window_ms);
        self.xrun_history.retain(|(ts, _)| *ts >= cutoff);
    }

    fn recent_xrun_total(&self, now_ms: u64) -> u32 {
        let cutoff = now_ms.saturating_sub(self.config.xrun_burst_window_ms);
        self.xrun_history
            .iter()
            .filter(|(ts, _)| *ts >= cutoff)
            .fold(0_u32, |acc, (_, count)| acc.saturating_add(*count))
    }

    fn detect_immediate_trigger(
        &self,
        telemetry: &AudioBlockTelemetry,
        recent_xrun_count: u32,
    ) -> Option<OverloadTriggerKind> {
        if telemetry.faulty_channel_id.is_some() {
            return Some(OverloadTriggerKind::PluginFault);
        }
        if telemetry.denormal_detected {
            return Some(OverloadTriggerKind::DenormalStorm);
        }
        if telemetry.deadline_missed {
            return Some(OverloadTriggerKind::DeadlineMiss);
        }
        if recent_xrun_count >= self.config.xrun_burst_trip_count {
            if telemetry.overrun_count > telemetry.xrun_count {
                return Some(OverloadTriggerKind::BufferOverrun);
            }
            return Some(OverloadTriggerKind::BufferUnderrun);
        }
        None
    }

    fn trigger_soft_mute(
        &mut self,
        telemetry: &AudioBlockTelemetry,
        reason: OverloadTriggerKind,
        actions: &mut Vec<ProtectionAction>,
    ) {
        let prev = self.state;
        self.consecutive_overload_blocks = 0;
        self.consecutive_probe_ok_blocks = 0;
        self.normal_since_ms = None;
        self.backoff_attempt = self.backoff_attempt.saturating_add(1);
        self.consecutive_trips = self.consecutive_trips.saturating_add(1);
        let counter = self.trip_counts_by_kind.entry(reason).or_insert(0);
        *counter = counter.saturating_add(1);

        let fade_frames = self.config.fade_out_frames();
        self.ramp_start_gain = self.current_gain;
        self.ramp_target_gain = 0.0;
        self.ramp_elapsed_frames = 0;
        self.ramp_total_frames = fade_frames;
        self.state = ProtectionState::FadingOut;

        self.record_event(
            telemetry.timestamp_ms,
            prev,
            ProtectionState::FadingOut,
            Some(reason),
            format!("触发过载保护软静音淡出，原因：{}", reason.label_zh()),
        );
        actions.push(ProtectionAction::BeginSoftMute {
            fade_frames,
            reason,
            backoff_attempt: self.backoff_attempt,
        });

        if self.config.shed_non_critical_on_trip {
            let shed = self.shed_channels_for_overload(telemetry);
            if !shed.is_empty() {
                actions.push(ProtectionAction::ShedChannels { channel_ids: shed });
            }
        }
    }

    fn advance_fade_out_step(
        &mut self,
        telemetry: &AudioBlockTelemetry,
        actions: &mut Vec<ProtectionAction>,
    ) {
        self.ramp_elapsed_frames = self
            .ramp_elapsed_frames
            .saturating_add(u64::from(telemetry.frames));
        let total = self.ramp_total_frames.max(1);
        let progress = (self.ramp_elapsed_frames as f64) / (total as f64);
        let shaped = self
            .config
            .fade_out_curve
            .evaluate_gain_progress(progress.min(1.0));
        self.current_gain = (self.ramp_start_gain * (1.0 - shaped)).clamp(0.0, 1.0);

        if self.ramp_elapsed_frames >= total {
            self.current_gain = 0.0;
            let prev = self.state;
            if self.consecutive_trips >= self.config.max_consecutive_trips_before_latch {
                self.state = ProtectionState::LatchedFault;
                self.backoff_deadline_ms = 0;
                self.record_event(
                    telemetry.timestamp_ms,
                    prev,
                    ProtectionState::LatchedFault,
                    None,
                    format!(
                        "连续触发过载保护达到上限 {} 次，进入锁定熔断态",
                        self.consecutive_trips
                    ),
                );
                actions.push(ProtectionAction::LatchFault {
                    total_consecutive_trips: self.consecutive_trips,
                    reason: OverloadTriggerKind::DspLoadSpike,
                });
            } else {
                let wait_ms = self
                    .config
                    .compute_backoff_ms(self.backoff_attempt, telemetry.timestamp_ms);
                self.backoff_deadline_ms = telemetry.timestamp_ms.saturating_add(wait_ms);
                self.state = ProtectionState::MutedBackoff;
                self.record_event(
                    telemetry.timestamp_ms,
                    prev,
                    ProtectionState::MutedBackoff,
                    None,
                    format!(
                        "软静音淡出完成，进入第 {} 阶退避冷却，时长 {} 毫秒",
                        self.backoff_attempt, wait_ms
                    ),
                );
                actions.push(ProtectionAction::HoldMutedBackoff {
                    remaining_ms: wait_ms,
                    attempt: self.backoff_attempt,
                });
            }
        }
    }

    fn handle_probe_failure(
        &mut self,
        telemetry: &AudioBlockTelemetry,
        reason: OverloadTriggerKind,
        actions: &mut Vec<ProtectionAction>,
    ) {
        let prev = self.state;
        self.consecutive_probe_ok_blocks = 0;
        self.backoff_attempt = self.backoff_attempt.saturating_add(1);
        self.consecutive_trips = self.consecutive_trips.saturating_add(1);
        let counter = self.trip_counts_by_kind.entry(reason).or_insert(0);
        *counter = counter.saturating_add(1);

        if self.consecutive_trips >= self.config.max_consecutive_trips_before_latch {
            self.state = ProtectionState::LatchedFault;
            self.backoff_deadline_ms = 0;
            self.record_event(
                telemetry.timestamp_ms,
                prev,
                ProtectionState::LatchedFault,
                Some(reason),
                format!(
                    "恢复探测失败且连续过载达到上限 {} 次，进入锁定熔断态",
                    self.consecutive_trips
                ),
            );
            actions.push(ProtectionAction::LatchFault {
                total_consecutive_trips: self.consecutive_trips,
                reason,
            });
            return;
        }

        let wait_ms = self
            .config
            .compute_backoff_ms(self.backoff_attempt, telemetry.timestamp_ms);
        self.backoff_deadline_ms = telemetry.timestamp_ms.saturating_add(wait_ms);
        self.state = ProtectionState::MutedBackoff;
        self.record_event(
            telemetry.timestamp_ms,
            prev,
            ProtectionState::MutedBackoff,
            Some(reason),
            format!(
                "恢复探测未通过，退避升级至第 {} 阶，冷却 {} 毫秒",
                self.backoff_attempt, wait_ms
            ),
        );
        actions.push(ProtectionAction::HoldMutedBackoff {
            remaining_ms: wait_ms,
            attempt: self.backoff_attempt,
        });
    }

    fn begin_fade_in(
        &mut self,
        telemetry: &AudioBlockTelemetry,
        actions: &mut Vec<ProtectionAction>,
    ) {
        let prev = self.state;
        let fade_frames = self.config.fade_in_frames();
        self.ramp_start_gain = self.current_gain;
        self.ramp_target_gain = 1.0;
        self.ramp_elapsed_frames = 0;
        self.ramp_total_frames = fade_frames;
        self.state = ProtectionState::FadingIn;
        self.record_event(
            telemetry.timestamp_ms,
            prev,
            ProtectionState::FadingIn,
            None,
            "恢复探测全部通过，开始平滑淡入恢复音频输出".to_string(),
        );
        actions.push(ProtectionAction::BeginSoftFadeIn { fade_frames });
    }

    fn advance_fade_in_step(
        &mut self,
        telemetry: &AudioBlockTelemetry,
        actions: &mut Vec<ProtectionAction>,
    ) {
        self.ramp_elapsed_frames = self
            .ramp_elapsed_frames
            .saturating_add(u64::from(telemetry.frames));
        let total = self.ramp_total_frames.max(1);
        let progress = (self.ramp_elapsed_frames as f64) / (total as f64);
        let shaped = self
            .config
            .fade_in_curve
            .evaluate_gain_progress(progress.min(1.0));
        self.current_gain = (self.ramp_start_gain
            + (self.ramp_target_gain - self.ramp_start_gain) * shaped)
            .clamp(0.0, 1.0);

        if self.ramp_elapsed_frames >= total {
            self.current_gain = 1.0;
            let prev = self.state;
            self.state = ProtectionState::Normal;
            self.normal_since_ms = Some(telemetry.timestamp_ms);
            self.total_recoveries = self.total_recoveries.saturating_add(1);
            self.record_event(
                telemetry.timestamp_ms,
                prev,
                ProtectionState::Normal,
                None,
                "平滑淡入完成，音频引擎恢复正常输出".to_string(),
            );
            actions.push(ProtectionAction::CompleteRecovery {
                total_recoveries: self.total_recoveries,
            });
        }
    }

    fn check_stable_backoff_reset(&mut self, now_ms: u64, actions: &mut Vec<ProtectionAction>) {
        let Some(since_ms) = self.normal_since_ms else {
            return;
        };
        let elapsed = now_ms.saturating_sub(since_ms);
        if elapsed < self.config.stable_reset_window_ms {
            return;
        }
        if self.backoff_attempt > 0 || self.consecutive_trips > 0 {
            self.backoff_attempt = 0;
            self.consecutive_trips = 0;
            self.record_event(
                now_ms,
                ProtectionState::Normal,
                ProtectionState::Normal,
                None,
                "系统持续稳定运行超过归零窗口，退避阶数与连续触发计数已重置".to_string(),
            );
            actions.push(ProtectionAction::ResetBackoffAfterStability);
        }
        if !self.shed_channels.is_empty() {
            let mut restored = Vec::new();
            for id in self.shed_channels.iter() {
                if let Some(node) = self.channels.get_mut(id) {
                    node.bypassed = false;
                    restored.push(id.clone());
                }
            }
            self.shed_channels.clear();
            if !restored.is_empty() {
                actions.push(ProtectionAction::RestoreChannels {
                    channel_ids: restored,
                });
            }
        }
    }

    fn shed_channels_for_overload(&mut self, telemetry: &AudioBlockTelemetry) -> Vec<String> {
        let mut newly_shed = Vec::new();
        if let Some(faulty_id) = &telemetry.faulty_channel_id {
            if let Some(node) = self.channels.get_mut(faulty_id) {
                if node.priority != BypassPriority::CriticalKeep && !node.bypassed {
                    node.bypassed = true;
                    self.shed_channels.insert(faulty_id.clone());
                    newly_shed.push(faulty_id.clone());
                }
            }
        }

        let mut projected_load = i32::from(telemetry.dsp_load_permille);
        let target_load = i32::from(self.config.safe_resume_load_permille);
        if projected_load <= target_load {
            return newly_shed;
        }

        let mut candidates: Vec<(u8, u16, String)> = self
            .channels
            .values()
            .filter(|node| !node.bypassed && node.priority != BypassPriority::CriticalKeep)
            .map(|node| {
                let tier = match node.priority {
                    BypassPriority::SheddableFirst => 0,
                    BypassPriority::SheddableNormal => 1,
                    BypassPriority::CriticalKeep => 2,
                };
                (tier, node.estimated_dsp_permille, node.channel_id.clone())
            })
            .collect();

        candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        for (_, load, id) in candidates {
            if projected_load <= target_load {
                break;
            }
            if let Some(node) = self.channels.get_mut(&id) {
                node.bypassed = true;
                self.shed_channels.insert(id.clone());
                newly_shed.push(id);
                projected_load = projected_load.saturating_sub(i32::from(load));
            }
        }

        newly_shed
    }

    fn record_event(
        &mut self,
        timestamp_ms: u64,
        from_state: ProtectionState,
        to_state: ProtectionState,
        reason: Option<OverloadTriggerKind>,
        detail_zh: String,
    ) {
        self.event_log.push(ProtectionEvent {
            timestamp_ms,
            from_state,
            to_state,
            reason,
            detail_zh,
        });
    }
}

#[cfg(test)]
mod tests;
