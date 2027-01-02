use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrainPolicy {
    WaitFullSilence,
    FadeOutAndZero,
    TailPreserveSwitch,
    ImmediateMuteCut,
}

impl DrainPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WaitFullSilence => "等待完全静音",
            Self::FadeOutAndZero => "淡出并清零",
            Self::TailPreserveSwitch => "保留尾音切换",
            Self::ImmediateMuteCut => "立即静音硬切",
        }
    }

    pub fn has_click_risk(self) -> bool {
        matches!(self, Self::ImmediateMuteCut)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
    Exponential,
}

impl FadeCurve {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::RaisedCosine => "升余弦",
            Self::Exponential => "指数",
        }
    }

    pub fn evaluate(self, progress: f64) -> f64 {
        let t = if progress.is_nan() {
            0.0
        } else if progress <= 0.0 {
            0.0
        } else if progress >= 1.0 {
            1.0
        } else {
            progress
        };

        let value = match self {
            Self::Linear => t,
            Self::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::RaisedCosine => 0.5 * (1.0 - (t * std::f64::consts::PI).cos()),
            Self::Exponential => {
                if t == 0.0 {
                    0.0
                } else if t == 1.0 {
                    1.0
                } else {
                    t * t * t
                }
            }
        };

        if value.is_nan() {
            0.0
        } else if value < 0.0 {
            0.0
        } else if value > 1.0 {
            1.0
        } else {
            value
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchTrigger {
    UserPreference,
    PluginLatencyChange,
    DeviceReconfigure,
    CpuOverloadAutoFallback,
    PowerSaveMode,
}

impl SwitchTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserPreference => "用户设置变更",
            Self::PluginLatencyChange => "插件延迟变化",
            Self::DeviceReconfigure => "音频设备重配置",
            Self::CpuOverloadAutoFallback => "CPU过载自动降级",
            Self::PowerSaveMode => "节能模式切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchPhase {
    Idle,
    PendingValidation,
    QuiescingInputs,
    FadingOut,
    DrainingPdc,
    DrainingReverbTails,
    SwappingBuffers,
    PrimingNewBuffer,
    FadingIn,
    Completed,
    RolledBack,
    Aborted,
}

impl SwitchPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::PendingValidation => "待校验",
            Self::QuiescingInputs => "静默输入",
            Self::FadingOut => "淡出中",
            Self::DrainingPdc => "排空PDC延迟",
            Self::DrainingReverbTails => "排空混响尾音",
            Self::SwappingBuffers => "交换缓冲区",
            Self::PrimingNewBuffer => "预热新缓冲区",
            Self::FadingIn => "淡入中",
            Self::Completed => "已完成",
            Self::RolledBack => "已回滚",
            Self::Aborted => "已中止",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::RolledBack | Self::Aborted)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        if matches!(next, Self::Aborted | Self::RolledBack) {
            return !matches!(
                self,
                Self::Idle | Self::Completed | Self::Aborted | Self::RolledBack
            );
        }
        match self {
            Self::Idle => matches!(next, Self::PendingValidation),
            Self::PendingValidation => {
                matches!(next, Self::QuiescingInputs | Self::SwappingBuffers)
            }
            Self::QuiescingInputs => {
                matches!(
                    next,
                    Self::FadingOut | Self::DrainingPdc | Self::SwappingBuffers
                )
            }
            Self::FadingOut => matches!(
                next,
                Self::DrainingPdc | Self::DrainingReverbTails | Self::SwappingBuffers
            ),
            Self::DrainingPdc => matches!(next, Self::DrainingReverbTails | Self::SwappingBuffers),
            Self::DrainingReverbTails => matches!(next, Self::SwappingBuffers),
            Self::SwappingBuffers => matches!(next, Self::PrimingNewBuffer),
            Self::PrimingNewBuffer => matches!(next, Self::FadingIn | Self::Completed),
            Self::FadingIn => matches!(next, Self::Completed),
            Self::Completed | Self::RolledBack | Self::Aborted => matches!(next, Self::Idle),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeDrainCategory {
    AudioTrack,
    AuxBus,
    MasterBus,
    InstrumentPlugin,
    EffectPlugin,
    HardwareInsert,
    DelayCompensationLine,
}

impl NodeDrainCategory {
    pub fn drain_priority(self) -> u8 {
        match self {
            Self::InstrumentPlugin => 0,
            Self::AudioTrack => 1,
            Self::EffectPlugin => 2,
            Self::HardwareInsert => 3,
            Self::DelayCompensationLine => 4,
            Self::AuxBus => 5,
            Self::MasterBus => 6,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::AuxBus => "辅助总线",
            Self::MasterBus => "主总线",
            Self::InstrumentPlugin => "乐器插件",
            Self::EffectPlugin => "效果器插件",
            Self::HardwareInsert => "硬件插入",
            Self::DelayCompensationLine => "延迟补偿线",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrainSpecError {
    InvalidSampleRate(u32),
    InvalidBufferSize { size: u32, reason: &'static str },
    NonPowerOfTwoBufferSize(u32),
    UnchangedBufferSize(u32),
    InvalidFadeRange { min_frames: u32, max_frames: u32 },
    InvalidTimeoutMs(u64),
    InvalidSilenceThreshold(f32),
    InvalidRingMultiplier(u32),
    SwitchAlreadyActive(SwitchPhase),
    NoActiveSwitch,
    IllegalPhaseTransition { from: SwitchPhase, to: SwitchPhase },
    NodeAlreadyRegistered(String),
    NodeNotFound(String),
    NodeCapacityExceeded { limit: usize },
    PolicyForbidden(DrainPolicy),
    NonMonotonicFrameClock { previous: u64, current: u64 },
    NonMonotonicElapsedClock { previous: u64, current: u64 },
    XRunLimitExceeded { count: u32, limit: u32 },
    DrainTimeoutExceeded { elapsed_ms: u64, limit_ms: u64 },
    RollbackUnavailable,
    PdcOverflow { total_frames: u64 },
    EmptyAllowedSizes,
    InvalidChannelCount(u16),
}

impl fmt::Display for DrainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} Hz 超出有效范围（8000..=384000 Hz）")
            }
            Self::InvalidBufferSize { size, reason } => {
                write!(f, "缓冲尺寸 {size} 帧无效：{reason}")
            }
            Self::NonPowerOfTwoBufferSize(size) => {
                write!(f, "当前策略要求缓冲尺寸为 2 的幂次，实际收到 {size} 帧")
            }
            Self::UnchangedBufferSize(size) => {
                write!(f, "目标缓冲尺寸与当前缓冲尺寸相同，均为 {size} 帧")
            }
            Self::InvalidFadeRange {
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "淡出帧数范围无效：最小 {min_frames} 帧，最大 {max_frames} 帧"
                )
            }
            Self::InvalidTimeoutMs(ms) => {
                write!(f, "排空超时时间无效：{ms} 毫秒，必须在 1..=30000 毫秒之间")
            }
            Self::InvalidSilenceThreshold(db) => {
                write!(
                    f,
                    "静音阈值无效：{db:.2} dBFS，必须为有限数值且位于 -160.0..=-6.0 之间"
                )
            }
            Self::InvalidRingMultiplier(mult) => {
                write!(f, "环形缓冲区预留倍数无效：{mult}，必须在 1..=16 之间")
            }
            Self::SwitchAlreadyActive(phase) => {
                write!(
                    f,
                    "当前已存在进行中的切换流程，处于阶段：{}",
                    phase.as_str()
                )
            }
            Self::NoActiveSwitch => write!(f, "当前没有活跃的缓冲尺寸切换流程"),
            Self::IllegalPhaseTransition { from, to } => {
                write!(
                    f,
                    "不允许从阶段「{}」直接转换到「{}」",
                    from.as_str(),
                    to.as_str()
                )
            }
            Self::NodeAlreadyRegistered(id) => {
                write!(f, "音频图节点已注册，禁止重复登记：{id}")
            }
            Self::NodeNotFound(id) => write!(f, "未找到指定的音频图节点：{id}"),
            Self::NodeCapacityExceeded { limit } => {
                write!(f, "音频图节点数量超出配置上限：{limit}")
            }
            Self::PolicyForbidden(policy) => {
                write!(f, "当前配置禁止使用排空策略：{}", policy.as_str())
            }
            Self::NonMonotonicFrameClock { previous, current } => {
                write!(f, "帧时钟出现回退：前一时刻 {previous}，当前时刻 {current}")
            }
            Self::NonMonotonicElapsedClock { previous, current } => {
                write!(
                    f,
                    "耗时时钟出现回退：前一时刻 {previous} ms，当前时刻 {current} ms"
                )
            }
            Self::XRunLimitExceeded { count, limit } => {
                write!(f, "切换期间欠载次数 {count} 超过允许上限 {limit}")
            }
            Self::DrainTimeoutExceeded {
                elapsed_ms,
                limit_ms,
            } => {
                write!(f, "排空耗时 {elapsed_ms} 毫秒超过超时上限 {limit_ms} 毫秒")
            }
            Self::RollbackUnavailable => write!(f, "当前切换状态没有可回滚的历史缓冲尺寸快照"),
            Self::PdcOverflow { total_frames } => {
                write!(f, "总延迟补偿帧数 {total_frames} 发生溢出或超出安全边界")
            }
            Self::EmptyAllowedSizes => write!(f, "允许的缓冲尺寸集合不能为空"),
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数 {ch} 无效，必须在 1..=1024 之间")
            }
        }
    }
}

impl std::error::Error for DrainSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferSwitchConfig {
    pub allowed_sizes: BTreeSet<u32>,
    pub require_power_of_two: bool,
    pub min_fade_out_frames: u32,
    pub max_fade_out_frames: u32,
    pub min_fade_in_frames: u32,
    pub max_drain_timeout_ms: u64,
    pub silence_threshold_dbfs: f32,
    pub max_xrun_tolerance: u32,
    pub allow_immediate_cut: bool,
    pub allow_auto_rollback: bool,
    pub preserve_pdc_order: bool,
    pub max_concurrent_nodes: usize,
    pub ring_reserve_multiplier: u32,
    pub cooldown_ms: u64,
    pub max_history_entries: usize,
    pub default_fade_curve: FadeCurve,
}

impl BufferSwitchConfig {
    pub fn studio_low_jitter() -> Self {
        let mut allowed_sizes = BTreeSet::new();
        for size in [64_u32, 128, 256, 512, 1024, 2048] {
            allowed_sizes.insert(size);
        }
        Self {
            allowed_sizes,
            require_power_of_two: true,
            min_fade_out_frames: 64,
            max_fade_out_frames: 2048,
            min_fade_in_frames: 64,
            max_drain_timeout_ms: 1500,
            silence_threshold_dbfs: -96.0,
            max_xrun_tolerance: 2,
            allow_immediate_cut: false,
            allow_auto_rollback: true,
            preserve_pdc_order: true,
            max_concurrent_nodes: 512,
            ring_reserve_multiplier: 4,
            cooldown_ms: 100,
            max_history_entries: 64,
            default_fade_curve: FadeCurve::RaisedCosine,
        }
    }

    pub fn live_zero_dropout() -> Self {
        let mut allowed_sizes = BTreeSet::new();
        for size in [32_u32, 64, 128, 256, 512, 1024] {
            allowed_sizes.insert(size);
        }
        Self {
            allowed_sizes,
            require_power_of_two: true,
            min_fade_out_frames: 32,
            max_fade_out_frames: 512,
            min_fade_in_frames: 32,
            max_drain_timeout_ms: 500,
            silence_threshold_dbfs: -84.0,
            max_xrun_tolerance: 1,
            allow_immediate_cut: false,
            allow_auto_rollback: true,
            preserve_pdc_order: true,
            max_concurrent_nodes: 256,
            ring_reserve_multiplier: 3,
            cooldown_ms: 250,
            max_history_entries: 64,
            default_fade_curve: FadeCurve::EqualPower,
        }
    }

    pub fn mastering_tail_safe() -> Self {
        let mut allowed_sizes = BTreeSet::new();
        for size in [128_u32, 256, 512, 1024, 2048, 4096, 8192] {
            allowed_sizes.insert(size);
        }
        Self {
            allowed_sizes,
            require_power_of_two: true,
            min_fade_out_frames: 256,
            max_fade_out_frames: 8192,
            min_fade_in_frames: 256,
            max_drain_timeout_ms: 5000,
            silence_threshold_dbfs: -120.0,
            max_xrun_tolerance: 3,
            allow_immediate_cut: false,
            allow_auto_rollback: true,
            preserve_pdc_order: true,
            max_concurrent_nodes: 1024,
            ring_reserve_multiplier: 6,
            cooldown_ms: 200,
            max_history_entries: 128,
            default_fade_curve: FadeCurve::RaisedCosine,
        }
    }

    pub fn emergency_recovery() -> Self {
        let mut allowed_sizes = BTreeSet::new();
        for size in [64_u32, 128, 256, 512, 1024, 2048, 4096] {
            allowed_sizes.insert(size);
        }
        Self {
            allowed_sizes,
            require_power_of_two: false,
            min_fade_out_frames: 16,
            max_fade_out_frames: 1024,
            min_fade_in_frames: 16,
            max_drain_timeout_ms: 200,
            silence_threshold_dbfs: -60.0,
            max_xrun_tolerance: 8,
            allow_immediate_cut: true,
            allow_auto_rollback: true,
            preserve_pdc_order: false,
            max_concurrent_nodes: 512,
            ring_reserve_multiplier: 2,
            cooldown_ms: 50,
            max_history_entries: 64,
            default_fade_curve: FadeCurve::Linear,
        }
    }

    pub fn validate(&self) -> Result<(), DrainSpecError> {
        if self.allowed_sizes.is_empty() {
            return Err(DrainSpecError::EmptyAllowedSizes);
        }
        for &size in &self.allowed_sizes {
            validate_buffer_size_bounds(size)?;
            if self.require_power_of_two && !size.is_power_of_two() {
                return Err(DrainSpecError::NonPowerOfTwoBufferSize(size));
            }
        }
        if self.min_fade_out_frames == 0 || self.min_fade_out_frames > self.max_fade_out_frames {
            return Err(DrainSpecError::InvalidFadeRange {
                min_frames: self.min_fade_out_frames,
                max_frames: self.max_fade_out_frames,
            });
        }
        if self.max_drain_timeout_ms == 0 || self.max_drain_timeout_ms > 30_000 {
            return Err(DrainSpecError::InvalidTimeoutMs(self.max_drain_timeout_ms));
        }
        if !self.silence_threshold_dbfs.is_finite()
            || self.silence_threshold_dbfs < -160.0
            || self.silence_threshold_dbfs > -6.0
        {
            return Err(DrainSpecError::InvalidSilenceThreshold(
                self.silence_threshold_dbfs,
            ));
        }
        if self.ring_reserve_multiplier == 0 || self.ring_reserve_multiplier > 16 {
            return Err(DrainSpecError::InvalidRingMultiplier(
                self.ring_reserve_multiplier,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelDrainState {
    pub node_id: String,
    pub category: NodeDrainCategory,
    pub remaining_pdc_frames: u64,
    pub initial_pdc_frames: u64,
    pub tail_rms_dbfs: f32,
    pub active_voices: u32,
    pub drained: bool,
    pub bypassed_on_timeout: bool,
    pub last_update_frame: u64,
}

impl ChannelDrainState {
    pub fn new(
        node_id: String,
        category: NodeDrainCategory,
        pdc_frames: u64,
        tail_rms_dbfs: f32,
        active_voices: u32,
    ) -> Self {
        Self {
            node_id,
            category,
            remaining_pdc_frames: pdc_frames,
            initial_pdc_frames: pdc_frames,
            tail_rms_dbfs,
            active_voices,
            drained: false,
            bypassed_on_timeout: false,
            last_update_frame: 0,
        }
    }

    pub fn is_quiet(&self, silence_threshold_dbfs: f32) -> bool {
        self.tail_rms_dbfs.is_finite()
            && self.tail_rms_dbfs <= silence_threshold_dbfs
            && self.active_voices == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRequest {
    pub request_id: u64,
    pub target_buffer_size: u32,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub policy: DrainPolicy,
    pub fade_curve: FadeCurve,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub trigger: SwitchTrigger,
    pub requested_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseTransitionRecord {
    pub from: SwitchPhase,
    pub to: SwitchPhase,
    pub at_frame: u64,
    pub elapsed_ms: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyMetrics {
    pub old_block_duration_ms: f64,
    pub new_block_duration_ms: f64,
    pub transition_overhead_ms: f64,
    pub estimated_peak_memory_bytes: u64,
    pub safety_margin_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrainAuditReport {
    pub request_id: u64,
    pub final_phase: SwitchPhase,
    pub previous_buffer_size: u32,
    pub active_buffer_size: u32,
    pub target_buffer_size: u32,
    pub policy: DrainPolicy,
    pub trigger: SwitchTrigger,
    pub total_frames_drained: u64,
    pub total_elapsed_ms: u64,
    pub xrun_count: u32,
    pub total_nodes: usize,
    pub drained_nodes: usize,
    pub bypassed_nodes: usize,
    pub click_risk_detected: bool,
    pub warning_flags: BTreeSet<String>,
    pub phase_history: Vec<PhaseTransitionRecord>,
    pub fingerprint_fnv1a64: u64,
}

pub struct HotSwitchDrainCoordinator {
    config: BufferSwitchConfig,
    current_buffer_size: u32,
    current_sample_rate_hz: u32,
    current_channel_count: u16,
    phase: SwitchPhase,
    active_request: Option<SwitchRequest>,
    previous_buffer_snapshot: Option<u32>,
    nodes: BTreeMap<String, ChannelDrainState>,
    phase_history: Vec<PhaseTransitionRecord>,
    warning_flags: BTreeSet<String>,
    frame_clock: u64,
    elapsed_clock_ms: u64,
    switch_start_ms: u64,
    last_completed_ms: Option<u64>,
    fade_out_progress_frames: u32,
    fade_in_progress_frames: u32,
    primed_frames: u32,
    total_frames_drained: u64,
    xrun_count: u32,
    rollback_reason: Option<String>,
}

impl HotSwitchDrainCoordinator {
    pub fn new(
        config: BufferSwitchConfig,
        initial_buffer_size: u32,
        sample_rate_hz: u32,
        channel_count: u16,
    ) -> Result<Self, DrainSpecError> {
        config.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        validate_channel_count(channel_count)?;
        validate_buffer_size_for_config(&config, initial_buffer_size)?;
        Ok(Self {
            config,
            current_buffer_size: initial_buffer_size,
            current_sample_rate_hz: sample_rate_hz,
            current_channel_count: channel_count,
            phase: SwitchPhase::Idle,
            active_request: None,
            previous_buffer_snapshot: None,
            nodes: BTreeMap::new(),
            phase_history: Vec::new(),
            warning_flags: BTreeSet::new(),
            frame_clock: 0,
            elapsed_clock_ms: 0,
            switch_start_ms: 0,
            last_completed_ms: None,
            fade_out_progress_frames: 0,
            fade_in_progress_frames: 0,
            primed_frames: 0,
            total_frames_drained: 0,
            xrun_count: 0,
            rollback_reason: None,
        })
    }

    pub fn config(&self) -> &BufferSwitchConfig {
        &self.config
    }

    pub fn phase(&self) -> SwitchPhase {
        self.phase
    }

    pub fn current_buffer_size(&self) -> u32 {
        self.current_buffer_size
    }

    pub fn current_sample_rate_hz(&self) -> u32 {
        self.current_sample_rate_hz
    }

    pub fn nodes(&self) -> &BTreeMap<String, ChannelDrainState> {
        &self.nodes
    }

    pub fn register_node(&mut self, node: ChannelDrainState) -> Result<(), DrainSpecError> {
        if self.nodes.len() >= self.config.max_concurrent_nodes {
            return Err(DrainSpecError::NodeCapacityExceeded {
                limit: self.config.max_concurrent_nodes,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(DrainSpecError::NodeAlreadyRegistered(node.node_id));
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn update_node_progress(
        &mut self,
        node_id: &str,
        remaining_pdc_frames: u64,
        tail_rms_dbfs: f32,
        active_voices: u32,
    ) -> Result<(), DrainSpecError> {
        let threshold = self.config.silence_threshold_dbfs;
        let now_frame = self.frame_clock;
        let Some(node) = self.nodes.get_mut(node_id) else {
            return Err(DrainSpecError::NodeNotFound(node_id.to_string()));
        };
        node.remaining_pdc_frames = remaining_pdc_frames;
        node.tail_rms_dbfs = tail_rms_dbfs;
        node.active_voices = active_voices;
        node.last_update_frame = now_frame;
        if node.remaining_pdc_frames == 0 && node.is_quiet(threshold) {
            node.drained = true;
        }
        Ok(())
    }

    pub fn request_switch(&mut self, request: SwitchRequest) -> Result<(), DrainSpecError> {
        if !matches!(self.phase, SwitchPhase::Idle) && !self.phase.is_terminal() {
            return Err(DrainSpecError::SwitchAlreadyActive(self.phase));
        }
        validate_sample_rate(request.sample_rate_hz)?;
        validate_channel_count(request.channel_count)?;
        validate_buffer_size_for_config(&self.config, request.target_buffer_size)?;
        if request.target_buffer_size == self.current_buffer_size {
            return Err(DrainSpecError::UnchangedBufferSize(
                request.target_buffer_size,
            ));
        }
        if request.policy == DrainPolicy::ImmediateMuteCut && !self.config.allow_immediate_cut {
            return Err(DrainSpecError::PolicyForbidden(request.policy));
        }
        if request.fade_out_frames < self.config.min_fade_out_frames
            || request.fade_out_frames > self.config.max_fade_out_frames
        {
            return Err(DrainSpecError::InvalidFadeRange {
                min_frames: self.config.min_fade_out_frames,
                max_frames: self.config.max_fade_out_frames,
            });
        }
        if request.fade_in_frames < self.config.min_fade_in_frames {
            return Err(DrainSpecError::InvalidFadeRange {
                min_frames: self.config.min_fade_in_frames,
                max_frames: self.config.max_fade_out_frames,
            });
        }
        if request.requested_at_ms < self.elapsed_clock_ms {
            return Err(DrainSpecError::NonMonotonicElapsedClock {
                previous: self.elapsed_clock_ms,
                current: request.requested_at_ms,
            });
        }

        if let Some(last_done) = self.last_completed_ms {
            if request.requested_at_ms.saturating_sub(last_done) < self.config.cooldown_ms {
                self.warning_flags.insert("切换冷却期内触发".to_string());
            }
        }

        if self.phase.is_terminal() {
            self.phase = SwitchPhase::Idle;
        }
        self.phase_history.clear();
        self.warning_flags.clear();
        self.rollback_reason = None;
        self.fade_out_progress_frames = 0;
        self.fade_in_progress_frames = 0;
        self.primed_frames = 0;
        self.total_frames_drained = 0;
        self.xrun_count = 0;
        self.elapsed_clock_ms = request.requested_at_ms;
        self.switch_start_ms = request.requested_at_ms;
        self.previous_buffer_snapshot = Some(self.current_buffer_size);

        for node in self.nodes.values_mut() {
            node.drained = false;
            node.bypassed_on_timeout = false;
            node.remaining_pdc_frames = node.initial_pdc_frames;
        }

        let _total_pdc = self.total_remaining_pdc_frames()?;
        if request.policy.has_click_risk() {
            self.warning_flags
                .insert("立即静音硬切存在爆音风险".to_string());
        }

        let policy = request.policy;
        self.active_request = Some(request);
        self.transition_to(SwitchPhase::PendingValidation, "收到缓冲尺寸热切换请求")?;
        if policy == DrainPolicy::ImmediateMuteCut {
            self.transition_to(SwitchPhase::SwappingBuffers, "紧急硬切策略跳过排空阶段")?;
        } else {
            self.transition_to(SwitchPhase::QuiescingInputs, "校验通过，开始静默输入")?;
        }
        Ok(())
    }

    pub fn advance_frame(
        &mut self,
        delta_frames: u32,
        now_elapsed_ms: u64,
        new_xruns: u32,
    ) -> Result<SwitchPhase, DrainSpecError> {
        if self.active_request.is_none() || matches!(self.phase, SwitchPhase::Idle) {
            return Err(DrainSpecError::NoActiveSwitch);
        }
        if self.phase.is_terminal() {
            return Ok(self.phase);
        }
        if now_elapsed_ms < self.elapsed_clock_ms {
            return Err(DrainSpecError::NonMonotonicElapsedClock {
                previous: self.elapsed_clock_ms,
                current: now_elapsed_ms,
            });
        }
        let next_frame = self
            .frame_clock
            .checked_add(u64::from(delta_frames))
            .ok_or(DrainSpecError::NonMonotonicFrameClock {
                previous: self.frame_clock,
                current: u64::MAX,
            })?;
        self.frame_clock = next_frame;
        self.elapsed_clock_ms = now_elapsed_ms;
        self.total_frames_drained = self
            .total_frames_drained
            .saturating_add(u64::from(delta_frames));
        self.xrun_count = self.xrun_count.saturating_add(new_xruns);

        if self.xrun_count > self.config.max_xrun_tolerance {
            if self.config.allow_auto_rollback && self.previous_buffer_snapshot.is_some() {
                let reason = format!(
                    "欠载次数 {} 超过阈值 {}，触发自动回滚",
                    self.xrun_count, self.config.max_xrun_tolerance
                );
                self.warning_flags.insert("欠载超限自动回滚".to_string());
                self.rollback(&reason)?;
                return Ok(self.phase);
            }
            return Err(DrainSpecError::XRunLimitExceeded {
                count: self.xrun_count,
                limit: self.config.max_xrun_tolerance,
            });
        }

        let switch_elapsed = self.elapsed_clock_ms.saturating_sub(self.switch_start_ms);
        if switch_elapsed > self.config.max_drain_timeout_ms {
            self.mark_pending_nodes_bypassed();
            self.warning_flags
                .insert("排空超时强制旁路未完成节点".to_string());
            if matches!(
                self.phase,
                SwitchPhase::QuiescingInputs
                    | SwitchPhase::FadingOut
                    | SwitchPhase::DrainingPdc
                    | SwitchPhase::DrainingReverbTails
            ) {
                self.transition_to(SwitchPhase::SwappingBuffers, "排空超时，强制进入缓冲区交换")?;
                return Ok(self.phase);
            }
        }

        let Some(req) = self.active_request.clone() else {
            return Err(DrainSpecError::NoActiveSwitch);
        };

        self.step_nodes_pdc(u64::from(delta_frames));

        match self.phase {
            SwitchPhase::QuiescingInputs => {
                self.transition_to(SwitchPhase::FadingOut, "输入已静默，进入淡出阶段")?;
            }
            SwitchPhase::FadingOut => {
                self.fade_out_progress_frames =
                    self.fade_out_progress_frames.saturating_add(delta_frames);
                if self.fade_out_progress_frames >= req.fade_out_frames {
                    match req.policy {
                        DrainPolicy::FadeOutAndZero => {
                            self.transition_to(
                                SwitchPhase::SwappingBuffers,
                                "淡出完成并清零，进入缓冲区交换",
                            )?;
                        }
                        DrainPolicy::WaitFullSilence | DrainPolicy::TailPreserveSwitch => {
                            self.transition_to(
                                SwitchPhase::DrainingPdc,
                                "淡出完成，开始排空 PDC 延迟线",
                            )?;
                        }
                        DrainPolicy::ImmediateMuteCut => {
                            self.transition_to(SwitchPhase::SwappingBuffers, "硬切进入交换")?;
                        }
                    }
                }
            }
            SwitchPhase::DrainingPdc => {
                if self.all_pdc_drained() {
                    self.transition_to(
                        SwitchPhase::DrainingReverbTails,
                        "PDC 延迟已排空，开始排空混响尾音",
                    )?;
                }
            }
            SwitchPhase::DrainingReverbTails => {
                if self.all_nodes_quiet() {
                    self.transition_to(
                        SwitchPhase::SwappingBuffers,
                        "所有尾音静音，准备交换缓冲区",
                    )?;
                }
            }
            SwitchPhase::SwappingBuffers => {
                self.current_buffer_size = req.target_buffer_size;
                self.current_sample_rate_hz = req.sample_rate_hz;
                self.current_channel_count = req.channel_count;
                self.transition_to(
                    SwitchPhase::PrimingNewBuffer,
                    "缓冲区已切换，开始预热新缓冲",
                )?;
            }
            SwitchPhase::PrimingNewBuffer => {
                self.primed_frames = self.primed_frames.saturating_add(delta_frames);
                if self.primed_frames >= req.target_buffer_size {
                    if req.policy == DrainPolicy::ImmediateMuteCut {
                        self.last_completed_ms = Some(self.elapsed_clock_ms);
                        self.transition_to(SwitchPhase::Completed, "硬切预热完成")?;
                    } else {
                        self.transition_to(SwitchPhase::FadingIn, "新缓冲预热完成，进入淡入恢复")?;
                    }
                }
            }
            SwitchPhase::FadingIn => {
                self.fade_in_progress_frames =
                    self.fade_in_progress_frames.saturating_add(delta_frames);
                if self.fade_in_progress_frames >= req.fade_in_frames {
                    self.last_completed_ms = Some(self.elapsed_clock_ms);
                    self.transition_to(SwitchPhase::Completed, "淡入完成，热切换成功")?;
                }
            }
            SwitchPhase::Idle
            | SwitchPhase::PendingValidation
            | SwitchPhase::Completed
            | SwitchPhase::RolledBack
            | SwitchPhase::Aborted => {}
        }

        Ok(self.phase)
    }

    pub fn rollback(&mut self, reason: &str) -> Result<(), DrainSpecError> {
        let Some(prev) = self.previous_buffer_snapshot else {
            return Err(DrainSpecError::RollbackUnavailable);
        };
        if self.phase.is_terminal() || matches!(self.phase, SwitchPhase::Idle) {
            return Err(DrainSpecError::IllegalPhaseTransition {
                from: self.phase,
                to: SwitchPhase::RolledBack,
            });
        }
        self.current_buffer_size = prev;
        self.rollback_reason = Some(reason.to_string());
        self.transition_to(SwitchPhase::RolledBack, reason)
    }

    pub fn abort(&mut self, reason: &str) -> Result<(), DrainSpecError> {
        if self.phase.is_terminal() || matches!(self.phase, SwitchPhase::Idle) {
            return Err(DrainSpecError::IllegalPhaseTransition {
                from: self.phase,
                to: SwitchPhase::Aborted,
            });
        }
        self.rollback_reason = Some(reason.to_string());
        self.transition_to(SwitchPhase::Aborted, reason)
    }

    pub fn apply_fade_gain_to_block(&self, samples: &mut [f32], is_fade_in: bool) {
        let Some(req) = &self.active_request else {
            return;
        };
        let total = samples.len();
        if total == 0 {
            return;
        }
        let target_frames = if is_fade_in {
            req.fade_in_frames.max(1)
        } else {
            req.fade_out_frames.max(1)
        };
        let base = if is_fade_in {
            self.fade_in_progress_frames
        } else {
            self.fade_out_progress_frames
        };

        for (idx, sample) in samples.iter_mut().enumerate() {
            let step = base.saturating_add(idx as u32);
            let progress = (f64::from(step) / f64::from(target_frames)).clamp(0.0, 1.0);
            let curve_val = req.fade_curve.evaluate(progress);
            let gain = if is_fade_in {
                curve_val
            } else {
                1.0 - curve_val
            };
            let next = f64::from(*sample) * gain;
            *sample = if next.is_finite() { next as f32 } else { 0.0 };
        }
    }

    pub fn ordered_drain_node_ids(&self) -> Vec<String> {
        let mut items: Vec<(u8, &str)> = self
            .nodes
            .values()
            .map(|n| (n.category.drain_priority(), n.node_id.as_str()))
            .collect();
        if self.config.preserve_pdc_order {
            items.sort();
        }
        items.into_iter().map(|(_, id)| id.to_string()).collect()
    }

    pub fn compute_latency_metrics(&self) -> Result<LatencyMetrics, DrainSpecError> {
        let Some(req) = &self.active_request else {
            return Err(DrainSpecError::NoActiveSwitch);
        };
        let prev = self
            .previous_buffer_snapshot
            .unwrap_or(self.current_buffer_size);
        let rate = f64::from(req.sample_rate_hz);
        let old_ms = (f64::from(prev) / rate) * 1000.0;
        let new_ms = (f64::from(req.target_buffer_size) / rate) * 1000.0;
        let fade_ms =
            (f64::from(req.fade_out_frames.saturating_add(req.fade_in_frames)) / rate) * 1000.0;
        let peak_buf = u64::from(prev.max(req.target_buffer_size));
        let channels = u64::from(req.channel_count);
        let multiplier = u64::from(self.config.ring_reserve_multiplier);
        let bytes = peak_buf
            .saturating_mul(channels)
            .saturating_mul(multiplier)
            .saturating_mul(4);
        let margin = if new_ms > 0.0 {
            (self.config.max_drain_timeout_ms as f64) / new_ms
        } else {
            0.0
        };
        Ok(LatencyMetrics {
            old_block_duration_ms: old_ms,
            new_block_duration_ms: new_ms,
            transition_overhead_ms: fade_ms,
            estimated_peak_memory_bytes: bytes,
            safety_margin_ratio: margin,
        })
    }

    pub fn audit_report(&self) -> Result<DrainAuditReport, DrainSpecError> {
        let Some(req) = &self.active_request else {
            return Err(DrainSpecError::NoActiveSwitch);
        };
        let prev = self
            .previous_buffer_snapshot
            .unwrap_or(self.current_buffer_size);
        let drained_nodes = self.nodes.values().filter(|n| n.drained).count();
        let bypassed_nodes = self
            .nodes
            .values()
            .filter(|n| n.bypassed_on_timeout)
            .count();
        let click_risk = req.policy.has_click_risk() || bypassed_nodes > 0;
        let total_elapsed = self.elapsed_clock_ms.saturating_sub(self.switch_start_ms);

        let mut fp = 0xcbf29ce484222325_u64;
        fp = fnv1a_update_u64(fp, req.request_id);
        fp = fnv1a_update_u64(fp, u64::from(prev));
        fp = fnv1a_update_u64(fp, u64::from(self.current_buffer_size));
        fp = fnv1a_update_u64(fp, u64::from(req.target_buffer_size));
        fp = fnv1a_update_u64(fp, self.phase as u64);
        fp = fnv1a_update_u64(fp, req.policy as u64);
        fp = fnv1a_update_u64(fp, self.total_frames_drained);
        fp = fnv1a_update_u64(fp, u64::from(self.xrun_count));
        fp = fnv1a_update_u64(fp, drained_nodes as u64);
        fp = fnv1a_update_u64(fp, bypassed_nodes as u64);

        Ok(DrainAuditReport {
            request_id: req.request_id,
            final_phase: self.phase,
            previous_buffer_size: prev,
            active_buffer_size: self.current_buffer_size,
            target_buffer_size: req.target_buffer_size,
            policy: req.policy,
            trigger: req.trigger,
            total_frames_drained: self.total_frames_drained,
            total_elapsed_ms: total_elapsed,
            xrun_count: self.xrun_count,
            total_nodes: self.nodes.len(),
            drained_nodes,
            bypassed_nodes,
            click_risk_detected: click_risk,
            warning_flags: self.warning_flags.clone(),
            phase_history: self.phase_history.clone(),
            fingerprint_fnv1a64: fp,
        })
    }

    fn transition_to(&mut self, next: SwitchPhase, reason: &str) -> Result<(), DrainSpecError> {
        if !self.phase.can_transition_to(next) {
            return Err(DrainSpecError::IllegalPhaseTransition {
                from: self.phase,
                to: next,
            });
        }
        let rec = PhaseTransitionRecord {
            from: self.phase,
            to: next,
            at_frame: self.frame_clock,
            elapsed_ms: self.elapsed_clock_ms,
            reason: reason.to_string(),
        };
        if self.phase_history.len() >= self.config.max_history_entries {
            self.phase_history.remove(0);
        }
        self.phase_history.push(rec);
        self.phase = next;
        Ok(())
    }

    fn step_nodes_pdc(&mut self, delta_frames: u64) {
        let threshold = self.config.silence_threshold_dbfs;
        let now_frame = self.frame_clock;
        for node in self.nodes.values_mut() {
            if node.remaining_pdc_frames > 0 {
                node.remaining_pdc_frames = node.remaining_pdc_frames.saturating_sub(delta_frames);
            }
            node.last_update_frame = now_frame;
            if node.remaining_pdc_frames == 0 && node.is_quiet(threshold) {
                node.drained = true;
            }
        }
    }

    fn all_pdc_drained(&self) -> bool {
        self.nodes
            .values()
            .all(|n| n.remaining_pdc_frames == 0 || n.bypassed_on_timeout)
    }

    fn all_nodes_quiet(&self) -> bool {
        let threshold = self.config.silence_threshold_dbfs;
        self.nodes.values().all(|n| {
            n.bypassed_on_timeout || (n.remaining_pdc_frames == 0 && n.is_quiet(threshold))
        })
    }

    fn mark_pending_nodes_bypassed(&mut self) {
        let threshold = self.config.silence_threshold_dbfs;
        for node in self.nodes.values_mut() {
            if !node.drained && (node.remaining_pdc_frames > 0 || !node.is_quiet(threshold)) {
                node.bypassed_on_timeout = true;
            }
        }
    }

    fn total_remaining_pdc_frames(&self) -> Result<u64, DrainSpecError> {
        let mut total = 0_u64;
        for node in self.nodes.values() {
            total = total.checked_add(node.remaining_pdc_frames).ok_or(
                DrainSpecError::PdcOverflow {
                    total_frames: u64::MAX,
                },
            )?;
        }
        Ok(total)
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), DrainSpecError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(DrainSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_channel_count(channel_count: u16) -> Result<(), DrainSpecError> {
    if channel_count == 0 || channel_count > 1024 {
        return Err(DrainSpecError::InvalidChannelCount(channel_count));
    }
    Ok(())
}

fn validate_buffer_size_bounds(size: u32) -> Result<(), DrainSpecError> {
    if size < 16 {
        return Err(DrainSpecError::InvalidBufferSize {
            size,
            reason: "缓冲尺寸过小，必须不低于 16 帧",
        });
    }
    if size > 16_384 {
        return Err(DrainSpecError::InvalidBufferSize {
            size,
            reason: "缓冲尺寸过大，必须不超过 16384 帧",
        });
    }
    Ok(())
}

fn validate_buffer_size_for_config(
    config: &BufferSwitchConfig,
    size: u32,
) -> Result<(), DrainSpecError> {
    validate_buffer_size_bounds(size)?;
    if config.require_power_of_two && !size.is_power_of_two() {
        return Err(DrainSpecError::NonPowerOfTwoBufferSize(size));
    }
    if !config.allowed_sizes.contains(&size) {
        return Err(DrainSpecError::InvalidBufferSize {
            size,
            reason: "缓冲尺寸不在当前策略允许集合内",
        });
    }
    Ok(())
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests;
