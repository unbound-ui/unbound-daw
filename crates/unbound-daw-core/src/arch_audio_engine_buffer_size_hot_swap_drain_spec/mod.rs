use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotSwapError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBufferSize {
        frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    BufferSizeNotPowerOfTwo {
        frames: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidCrossfadeFrames {
        frames: u32,
    },
    InvalidDrainTimeout {
        timeout_us: u64,
    },
    InvalidEndpointId {
        id: String,
    },
    DuplicateEndpoint {
        id: String,
    },
    EndpointNotFound {
        id: String,
    },
    DuplicateRequestId {
        request_id: String,
    },
    SameBufferSizeRequested {
        frames: u32,
    },
    SwapAlreadyInProgress {
        endpoint_id: String,
        current_phase: SwapPhase,
    },
    CooldownActive {
        endpoint_id: String,
        remaining_us: u64,
    },
    InvalidPhaseTransition {
        from: SwapPhase,
        to: SwapPhase,
    },
    NoActiveSwap {
        endpoint_id: String,
    },
    DrainIncomplete {
        remaining_frames: u64,
        in_flight_callbacks: u32,
    },
    DrainTimeoutExceeded {
        elapsed_us: u64,
        timeout_us: u64,
    },
    UnderrunThresholdExceeded {
        observed: u32,
        max_allowed: u32,
    },
    ReclamationQueueFull {
        capacity: usize,
    },
    InvalidEpoch {
        requested: u64,
        current: u64,
    },
    BufferJumpRatioExceeded {
        from_frames: u32,
        to_frames: u32,
        max_ratio: u32,
    },
    PolicyRangeInvalid {
        min_frames: u32,
        max_frames: u32,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for HotSwapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率无效: {} Hz，不在受支持列表中", rate_hz)
            }
            Self::InvalidBufferSize {
                frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲区大小无效: {} 帧，允许范围为 {} 到 {} 帧",
                frames, min_frames, max_frames
            ),
            Self::BufferSizeNotPowerOfTwo { frames } => {
                write!(f, "缓冲区大小 {} 帧不是 2 的整数次幂", frames)
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "通道数无效: {}，必须在 1 到 256 之间", channels)
            }
            Self::InvalidCrossfadeFrames { frames } => {
                write!(f, "交叉淡入淡出帧数无效: {}，必须大于 0", frames)
            }
            Self::InvalidDrainTimeout { timeout_us } => {
                write!(f, "排空超时时间无效: {} 微秒，必须大于 0", timeout_us)
            }
            Self::InvalidEndpointId { id } => {
                write!(f, "端点标识无效: '{}'", id)
            }
            Self::DuplicateEndpoint { id } => {
                write!(f, "端点 '{}' 已存在，无法重复注册", id)
            }
            Self::EndpointNotFound { id } => {
                write!(f, "未找到端点 '{}'", id)
            }
            Self::DuplicateRequestId { request_id } => {
                write!(f, "请求标识 '{}' 已处理，拒绝重复提交", request_id)
            }
            Self::SameBufferSizeRequested { frames } => {
                write!(f, "目标缓冲区大小与当前值相同: {} 帧", frames)
            }
            Self::SwapAlreadyInProgress {
                endpoint_id,
                current_phase,
            } => write!(
                f,
                "端点 '{}' 当前正在执行热切换，阶段为 {}",
                endpoint_id,
                current_phase.label()
            ),
            Self::CooldownActive {
                endpoint_id,
                remaining_us,
            } => write!(
                f,
                "端点 '{}' 处于切换冷却期，剩余 {} 微秒",
                endpoint_id, remaining_us
            ),
            Self::InvalidPhaseTransition { from, to } => write!(
                f,
                "非法状态转换: 不能从 {} 直接转换到 {}",
                from.label(),
                to.label()
            ),
            Self::NoActiveSwap { endpoint_id } => {
                write!(f, "端点 '{}' 当前没有进行中的热切换任务", endpoint_id)
            }
            Self::DrainIncomplete {
                remaining_frames,
                in_flight_callbacks,
            } => write!(
                f,
                "旧缓冲区排空未完成: 剩余 {} 帧，在途回调 {} 个",
                remaining_frames, in_flight_callbacks
            ),
            Self::DrainTimeoutExceeded {
                elapsed_us,
                timeout_us,
            } => write!(
                f,
                "旧缓冲区排空超时: 已耗时 {} 微秒，超过上限 {} 微秒",
                elapsed_us, timeout_us
            ),
            Self::UnderrunThresholdExceeded {
                observed,
                max_allowed,
            } => write!(
                f,
                "欠载次数超限: 观测到 {} 次，上限为 {} 次",
                observed, max_allowed
            ),
            Self::ReclamationQueueFull { capacity } => {
                write!(f, "延迟回收队列已满，当前容量上限为 {}", capacity)
            }
            Self::InvalidEpoch { requested, current } => write!(
                f,
                "纪元编号无效: 请求 {}，不能超过当前纪元 {}",
                requested, current
            ),
            Self::BufferJumpRatioExceeded {
                from_frames,
                to_frames,
                max_ratio,
            } => write!(
                f,
                "缓冲区大小跳变倍数超限: 从 {} 帧切换到 {} 帧，允许最大倍数为 {}",
                from_frames, to_frames, max_ratio
            ),
            Self::PolicyRangeInvalid {
                min_frames,
                max_frames,
            } => write!(
                f,
                "策略缓冲区范围无效: 最小值 {} 帧不能大于最大值 {} 帧",
                min_frames, max_frames
            ),
            Self::InvariantViolation { detail } => {
                write!(f, "不变量审计失败: {}", detail)
            }
        }
    }
}

impl Error for HotSwapError {}

pub type Result<T> = std::result::Result<T, HotSwapError>;

fn is_supported_sample_rate(rate_hz: u32) -> bool {
    matches!(
        rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwapReason {
    UserPreference,
    DropoutMitigation,
    LowLatencyMonitoring,
    PowerSaving,
    DeviceReconfigure,
    PluginCompensation,
}

impl SwapReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserPreference => "用户偏好调整",
            Self::DropoutMitigation => "丢帧缓解",
            Self::LowLatencyMonitoring => "低延迟监听",
            Self::PowerSaving => "节能降载",
            Self::DeviceReconfigure => "设备重配置",
            Self::PluginCompensation => "插件延迟补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwapPriority {
    Normal,
    High,
    Emergency,
}

impl SwapPriority {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "普通",
            Self::High => "高优",
            Self::Emergency => "紧急",
        }
    }

    pub fn bypasses_cooldown(self) -> bool {
        matches!(self, Self::Emergency)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    CosineHalf,
    RaisedCosine,
}

impl CrossfadeCurve {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "线性包络",
            Self::EqualPower => "等功率包络",
            Self::CosineHalf => "半余弦包络",
            Self::RaisedCosine => "升余弦包络",
        }
    }

    pub fn evaluate(self, frame_index: u32, total_frames: u32) -> Result<(f64, f64)> {
        if total_frames == 0 {
            return Err(HotSwapError::InvalidCrossfadeFrames { frames: 0 });
        }
        let clamped = frame_index.min(total_frames);
        let t = f64::from(clamped) / f64::from(total_frames);
        let (out_gain, in_gain) = match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::CosineHalf => {
                let in_g = 0.5 * (1.0 - (t * PI).cos());
                (1.0 - in_g, in_g)
            }
            Self::RaisedCosine => {
                let angle = t * PI;
                let fade_out = 0.5 * (1.0 + angle.cos());
                let fade_in = 0.5 * (1.0 - angle.cos());
                (fade_out, fade_in)
            }
        };
        Ok((out_gain, in_gain))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub channels: u16,
    pub ring_periods: u16,
}

impl BufferConfig {
    pub fn new(
        sample_rate_hz: u32,
        buffer_frames: u32,
        channels: u16,
        ring_periods: u16,
    ) -> Result<Self> {
        if !is_supported_sample_rate(sample_rate_hz) {
            return Err(HotSwapError::InvalidSampleRate {
                rate_hz: sample_rate_hz,
            });
        }
        if buffer_frames == 0 || !buffer_frames.is_power_of_two() {
            return Err(HotSwapError::BufferSizeNotPowerOfTwo {
                frames: buffer_frames,
            });
        }
        if channels == 0 || channels > 256 {
            return Err(HotSwapError::InvalidChannelCount { channels });
        }
        let safe_periods = ring_periods.max(2);
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
            channels,
            ring_periods: safe_periods,
        })
    }

    pub fn period_duration_us(self) -> u64 {
        (u64::from(self.buffer_frames) * 1_000_000) / u64::from(self.sample_rate_hz)
    }

    pub fn total_ring_frames(self) -> u64 {
        u64::from(self.buffer_frames) * u64::from(self.ring_periods)
    }

    pub fn ring_bytes_f32(self) -> u64 {
        self.total_ring_frames() * u64::from(self.channels) * 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferPolicy {
    pub min_frames: u32,
    pub max_frames: u32,
    pub require_power_of_two: bool,
    pub max_jump_ratio: u32,
    pub cooldown_us: u64,
    pub default_crossfade_frames: u32,
    pub drain_timeout_us: u64,
    pub max_underruns_before_rollback: u32,
    pub curve: CrossfadeCurve,
    pub reclamation_capacity: usize,
}

impl Default for BufferPolicy {
    fn default() -> Self {
        Self {
            min_frames: 32,
            max_frames: 4096,
            require_power_of_two: true,
            max_jump_ratio: 16,
            cooldown_us: 250_000,
            default_crossfade_frames: 128,
            drain_timeout_us: 500_000,
            max_underruns_before_rollback: 3,
            curve: CrossfadeCurve::EqualPower,
            reclamation_capacity: 64,
        }
    }
}

impl BufferPolicy {
    pub fn validate(&self) -> Result<()> {
        if self.min_frames == 0 || self.min_frames > self.max_frames {
            return Err(HotSwapError::PolicyRangeInvalid {
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        if self.default_crossfade_frames == 0 {
            return Err(HotSwapError::InvalidCrossfadeFrames { frames: 0 });
        }
        if self.drain_timeout_us == 0 {
            return Err(HotSwapError::InvalidDrainTimeout { timeout_us: 0 });
        }
        Ok(())
    }

    pub fn validate_transition(
        &self,
        from: BufferConfig,
        to_frames: u32,
        priority: SwapPriority,
    ) -> Result<()> {
        self.validate()?;
        if to_frames < self.min_frames || to_frames > self.max_frames {
            return Err(HotSwapError::InvalidBufferSize {
                frames: to_frames,
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        if self.require_power_of_two && !to_frames.is_power_of_two() {
            return Err(HotSwapError::BufferSizeNotPowerOfTwo { frames: to_frames });
        }
        if to_frames == from.buffer_frames {
            return Err(HotSwapError::SameBufferSizeRequested { frames: to_frames });
        }
        if self.max_jump_ratio > 0 && !matches!(priority, SwapPriority::Emergency) {
            let larger = from.buffer_frames.max(to_frames);
            let smaller = from.buffer_frames.min(to_frames).max(1);
            if larger / smaller > self.max_jump_ratio
                || (larger / smaller == self.max_jump_ratio && larger % smaller != 0)
            {
                return Err(HotSwapError::BufferJumpRatioExceeded {
                    from_frames: from.buffer_frames,
                    to_frames,
                    max_ratio: self.max_jump_ratio,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwapPhase {
    Steady,
    PreparingNewRing,
    Crossfading,
    DrainingOld,
    Committing,
    RollingBack,
    FaultFallback,
}

impl SwapPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steady => "稳态运行",
            Self::PreparingNewRing => "准备新环形缓冲区",
            Self::Crossfading => "交叉淡入淡出",
            Self::DrainingOld => "平滑排空旧缓冲区",
            Self::Committing => "提交切换",
            Self::RollingBack => "回滚恢复",
            Self::FaultFallback => "故障回退",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::Steady => matches!(next, Self::PreparingNewRing),
            Self::PreparingNewRing => matches!(
                next,
                Self::Crossfading | Self::RollingBack | Self::FaultFallback
            ),
            Self::Crossfading => matches!(
                next,
                Self::DrainingOld | Self::RollingBack | Self::FaultFallback
            ),
            Self::DrainingOld => matches!(
                next,
                Self::Committing | Self::RollingBack | Self::FaultFallback
            ),
            Self::Committing => matches!(next, Self::Steady | Self::FaultFallback),
            Self::RollingBack => matches!(next, Self::Steady | Self::FaultFallback),
            Self::FaultFallback => matches!(next, Self::Steady),
        }
    }

    pub fn is_busy(self) -> bool {
        !matches!(self, Self::Steady)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapRequest {
    pub request_id: String,
    pub endpoint_id: String,
    pub target_buffer_frames: u32,
    pub reason: SwapReason,
    pub priority: SwapPriority,
    pub crossfade_frames: Option<u32>,
    pub now_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapTicket {
    pub request_id: String,
    pub endpoint_id: String,
    pub from_config: BufferConfig,
    pub to_config: BufferConfig,
    pub target_epoch: u64,
    pub reason: SwapReason,
    pub priority: SwapPriority,
    pub curve: CrossfadeCurve,
    pub crossfade_frames: u32,
    pub crossfaded_frames: u32,
    pub started_us: u64,
    pub deadline_us: u64,
    pub drain_initial_frames: u64,
    pub drained_frames: u64,
    pub in_flight_callbacks: u32,
    pub underrun_count: u32,
    pub zero_crossing_offset: u32,
}

impl SwapTicket {
    pub fn drain_remaining_frames(&self) -> u64 {
        self.drain_initial_frames
            .saturating_sub(self.drained_frames)
    }

    pub fn drain_is_complete(&self) -> bool {
        self.drain_remaining_frames() == 0 && self.in_flight_callbacks == 0
    }

    pub fn drain_progress_ratio(&self) -> f64 {
        if self.drain_initial_frames == 0 {
            return 1.0;
        }
        (self.drained_frames.min(self.drain_initial_frames) as f64)
            / (self.drain_initial_frames as f64)
    }

    pub fn is_timed_out(&self, now_us: u64) -> bool {
        now_us > self.deadline_us
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapOutcome {
    Committed,
    RolledBack,
    FaultRecovered,
}

impl SwapOutcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Committed => "切换已提交",
            Self::RolledBack => "已回滚至原配置",
            Self::FaultRecovered => "故障回退已完成恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredResource {
    pub endpoint_id: String,
    pub retire_epoch: u64,
    pub buffer_frames: u32,
    pub size_bytes: u64,
    pub retired_at_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclamationQueue {
    capacity: usize,
    pending: Vec<RetiredResource>,
    reclaimed_count: u64,
    reclaimed_bytes: u64,
}

impl ReclamationQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            pending: Vec::new(),
            reclaimed_count: 0,
            reclaimed_bytes: 0,
        }
    }

    pub fn enqueue(&mut self, resource: RetiredResource) -> Result<()> {
        if self.pending.len() >= self.capacity {
            return Err(HotSwapError::ReclamationQueueFull {
                capacity: self.capacity,
            });
        }
        self.pending.push(resource);
        Ok(())
    }

    pub fn reclaim_up_to_epoch(&mut self, safe_epoch: u64) -> Vec<RetiredResource> {
        let mut reclaimed = Vec::new();
        let mut kept = Vec::with_capacity(self.pending.len());
        for item in self.pending.drain(..) {
            if item.retire_epoch <= safe_epoch {
                self.reclaimed_count = self.reclaimed_count.saturating_add(1);
                self.reclaimed_bytes = self.reclaimed_bytes.saturating_add(item.size_bytes);
                reclaimed.push(item);
            } else {
                kept.push(item);
            }
        }
        self.pending = kept;
        reclaimed
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn pending_bytes(&self) -> u64 {
        self.pending.iter().map(|item| item.size_bytes).sum()
    }

    pub fn reclaimed_count(&self) -> u64 {
        self.reclaimed_count
    }

    pub fn reclaimed_bytes(&self) -> u64 {
        self.reclaimed_bytes
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointHotSwapState {
    pub endpoint_id: String,
    pub active_config: BufferConfig,
    pub phase: SwapPhase,
    pub epoch: u64,
    pub last_swap_finished_us: Option<u64>,
    pub active_ticket: Option<SwapTicket>,
    pub committed_swaps: u64,
    pub rollback_count: u64,
    pub fault_fallback_count: u64,
    pub last_outcome: Option<SwapOutcome>,
}

impl EndpointHotSwapState {
    pub fn new(endpoint_id: String, initial_config: BufferConfig) -> Result<Self> {
        if endpoint_id.trim().is_empty() {
            return Err(HotSwapError::InvalidEndpointId { id: endpoint_id });
        }
        Ok(Self {
            endpoint_id,
            active_config: initial_config,
            phase: SwapPhase::Steady,
            epoch: 1,
            last_swap_finished_us: None,
            active_ticket: None,
            committed_swaps: 0,
            rollback_count: 0,
            fault_fallback_count: 0,
            last_outcome: None,
        })
    }

    fn transition_to(&mut self, next: SwapPhase) -> Result<()> {
        if !self.phase.can_transition_to(next) {
            return Err(HotSwapError::InvalidPhaseTransition {
                from: self.phase,
                to: next,
            });
        }
        self.phase = next;
        Ok(())
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub endpoint_count: usize,
    pub busy_endpoints: usize,
    pub pending_reclamation_items: usize,
    pub pending_reclamation_bytes: u64,
    pub checksum: u64,
    pub healthy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotSwapCoordinator {
    policy: BufferPolicy,
    endpoints: BTreeMap<String, EndpointHotSwapState>,
    seen_requests: BTreeSet<String>,
    reclamation: ReclamationQueue,
}

impl HotSwapCoordinator {
    pub fn new(policy: BufferPolicy) -> Result<Self> {
        policy.validate()?;
        Ok(Self {
            reclamation: ReclamationQueue::new(policy.reclamation_capacity),
            policy,
            endpoints: BTreeMap::new(),
            seen_requests: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> BufferPolicy {
        self.policy
    }

    pub fn register_endpoint(&mut self, endpoint_id: String, config: BufferConfig) -> Result<()> {
        if endpoint_id.trim().is_empty() {
            return Err(HotSwapError::InvalidEndpointId { id: endpoint_id });
        }
        if self.endpoints.contains_key(&endpoint_id) {
            return Err(HotSwapError::DuplicateEndpoint { id: endpoint_id });
        }
        self.policy.validate_transition(
            BufferConfig::new(
                config.sample_rate_hz,
                if config.buffer_frames == self.policy.min_frames {
                    self.policy.max_frames
                } else {
                    self.policy.min_frames
                },
                config.channels,
                config.ring_periods,
            )?,
            config.buffer_frames,
            SwapPriority::Emergency,
        )?;
        let state = EndpointHotSwapState::new(endpoint_id.clone(), config)?;
        self.endpoints.insert(endpoint_id, state);
        Ok(())
    }

    pub fn endpoint(&self, endpoint_id: &str) -> Option<&EndpointHotSwapState> {
        self.endpoints.get(endpoint_id)
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn reclamation(&self) -> &ReclamationQueue {
        &self.reclamation
    }

    pub fn request_swap(&mut self, req: SwapRequest) -> Result<SwapTicket> {
        if req.endpoint_id.trim().is_empty() {
            return Err(HotSwapError::InvalidEndpointId {
                id: req.endpoint_id,
            });
        }
        if self.seen_requests.contains(&req.request_id) {
            return Err(HotSwapError::DuplicateRequestId {
                request_id: req.request_id,
            });
        }
        let state = self.endpoints.get_mut(&req.endpoint_id).ok_or_else(|| {
            HotSwapError::EndpointNotFound {
                id: req.endpoint_id.clone(),
            }
        })?;
        if state.phase.is_busy() {
            return Err(HotSwapError::SwapAlreadyInProgress {
                endpoint_id: state.endpoint_id.clone(),
                current_phase: state.phase,
            });
        }
        if !req.priority.bypasses_cooldown()
            && let Some(last_done) = state.last_swap_finished_us
        {
            let elapsed = req.now_us.saturating_sub(last_done);
            if elapsed < self.policy.cooldown_us {
                return Err(HotSwapError::CooldownActive {
                    endpoint_id: state.endpoint_id.clone(),
                    remaining_us: self.policy.cooldown_us - elapsed,
                });
            }
        }
        self.policy.validate_transition(
            state.active_config,
            req.target_buffer_frames,
            req.priority,
        )?;
        let crossfade_frames = req
            .crossfade_frames
            .unwrap_or(self.policy.default_crossfade_frames);
        if crossfade_frames == 0 {
            return Err(HotSwapError::InvalidCrossfadeFrames { frames: 0 });
        }
        let to_config = BufferConfig::new(
            state.active_config.sample_rate_hz,
            req.target_buffer_frames,
            state.active_config.channels,
            state.active_config.ring_periods,
        )?;
        let target_epoch = state.epoch.saturating_add(1);
        let ticket = SwapTicket {
            request_id: req.request_id.clone(),
            endpoint_id: state.endpoint_id.clone(),
            from_config: state.active_config,
            to_config,
            target_epoch,
            reason: req.reason,
            priority: req.priority,
            curve: self.policy.curve,
            crossfade_frames,
            crossfaded_frames: 0,
            started_us: req.now_us,
            deadline_us: req.now_us.saturating_add(self.policy.drain_timeout_us),
            drain_initial_frames: state.active_config.total_ring_frames(),
            drained_frames: 0,
            in_flight_callbacks: 0,
            underrun_count: 0,
            zero_crossing_offset: 0,
        };
        state.transition_to(SwapPhase::PreparingNewRing)?;
        state.active_ticket = Some(ticket.clone());
        self.seen_requests.insert(req.request_id);
        Ok(ticket)
    }

    pub fn begin_crossfade(
        &mut self,
        endpoint_id: &str,
        in_flight_callbacks: u32,
        zero_crossing_offset: u32,
    ) -> Result<()> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        state.transition_to(SwapPhase::Crossfading)?;
        let ticket = state
            .active_ticket
            .as_mut()
            .ok_or_else(|| HotSwapError::NoActiveSwap {
                endpoint_id: endpoint_id.to_owned(),
            })?;
        ticket.in_flight_callbacks = in_flight_callbacks;
        ticket.zero_crossing_offset = zero_crossing_offset;
        Ok(())
    }

    pub fn advance_crossfade(&mut self, endpoint_id: &str, frames: u32) -> Result<(f64, f64)> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        if state.phase != SwapPhase::Crossfading {
            return Err(HotSwapError::InvalidPhaseTransition {
                from: state.phase,
                to: SwapPhase::Crossfading,
            });
        }
        let ticket = state
            .active_ticket
            .as_mut()
            .ok_or_else(|| HotSwapError::NoActiveSwap {
                endpoint_id: endpoint_id.to_owned(),
            })?;
        ticket.crossfaded_frames = ticket
            .crossfaded_frames
            .saturating_add(frames)
            .min(ticket.crossfade_frames);
        ticket
            .curve
            .evaluate(ticket.crossfaded_frames, ticket.crossfade_frames)
    }

    pub fn begin_drain(&mut self, endpoint_id: &str) -> Result<()> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        state.transition_to(SwapPhase::DrainingOld)?;
        Ok(())
    }

    pub fn record_drain_progress(
        &mut self,
        endpoint_id: &str,
        drained_frames: u64,
        in_flight_callbacks: u32,
        now_us: u64,
    ) -> Result<bool> {
        let timeout_us = self.policy.drain_timeout_us;
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        if state.phase != SwapPhase::DrainingOld {
            return Err(HotSwapError::InvalidPhaseTransition {
                from: state.phase,
                to: SwapPhase::DrainingOld,
            });
        }
        let ticket = state
            .active_ticket
            .as_mut()
            .ok_or_else(|| HotSwapError::NoActiveSwap {
                endpoint_id: endpoint_id.to_owned(),
            })?;
        if ticket.is_timed_out(now_us) {
            return Err(HotSwapError::DrainTimeoutExceeded {
                elapsed_us: now_us.saturating_sub(ticket.started_us),
                timeout_us,
            });
        }
        ticket.drained_frames = ticket
            .drained_frames
            .saturating_add(drained_frames)
            .min(ticket.drain_initial_frames);
        ticket.in_flight_callbacks = in_flight_callbacks;
        Ok(ticket.drain_is_complete())
    }

    pub fn record_underrun(&mut self, endpoint_id: &str, count: u32) -> Result<u32> {
        let max_allowed = self.policy.max_underruns_before_rollback;
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        let ticket = state
            .active_ticket
            .as_mut()
            .ok_or_else(|| HotSwapError::NoActiveSwap {
                endpoint_id: endpoint_id.to_owned(),
            })?;
        ticket.underrun_count = ticket.underrun_count.saturating_add(count);
        if ticket.underrun_count > max_allowed {
            return Err(HotSwapError::UnderrunThresholdExceeded {
                observed: ticket.underrun_count,
                max_allowed,
            });
        }
        Ok(ticket.underrun_count)
    }

    pub fn commit_swap(&mut self, endpoint_id: &str, now_us: u64) -> Result<BufferConfig> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        if state.phase != SwapPhase::DrainingOld {
            return Err(HotSwapError::InvalidPhaseTransition {
                from: state.phase,
                to: SwapPhase::Committing,
            });
        }
        let ticket = state
            .active_ticket
            .as_ref()
            .ok_or_else(|| HotSwapError::NoActiveSwap {
                endpoint_id: endpoint_id.to_owned(),
            })?;
        if !ticket.drain_is_complete() {
            return Err(HotSwapError::DrainIncomplete {
                remaining_frames: ticket.drain_remaining_frames(),
                in_flight_callbacks: ticket.in_flight_callbacks,
            });
        }
        let retired = RetiredResource {
            endpoint_id: state.endpoint_id.clone(),
            retire_epoch: state.epoch,
            buffer_frames: ticket.from_config.buffer_frames,
            size_bytes: ticket.from_config.ring_bytes_f32(),
            retired_at_us: now_us,
        };
        let new_config = ticket.to_config;
        let new_epoch = ticket.target_epoch;
        self.reclamation.enqueue(retired)?;
        state.transition_to(SwapPhase::Committing)?;
        state.active_config = new_config;
        state.epoch = new_epoch;
        state.active_ticket = None;
        state.committed_swaps = state.committed_swaps.saturating_add(1);
        state.last_swap_finished_us = Some(now_us);
        state.last_outcome = Some(SwapOutcome::Committed);
        state.transition_to(SwapPhase::Steady)?;
        Ok(new_config)
    }

    pub fn trigger_rollback(&mut self, endpoint_id: &str, now_us: u64) -> Result<BufferConfig> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        state.transition_to(SwapPhase::RollingBack)?;
        let restored = state.active_config;
        state.active_ticket = None;
        state.rollback_count = state.rollback_count.saturating_add(1);
        state.last_swap_finished_us = Some(now_us);
        state.last_outcome = Some(SwapOutcome::RolledBack);
        state.transition_to(SwapPhase::Steady)?;
        Ok(restored)
    }

    pub fn enter_fault_fallback(&mut self, endpoint_id: &str) -> Result<()> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        state.transition_to(SwapPhase::FaultFallback)?;
        state.fault_fallback_count = state.fault_fallback_count.saturating_add(1);
        Ok(())
    }

    pub fn complete_fault_recovery(
        &mut self,
        endpoint_id: &str,
        now_us: u64,
    ) -> Result<BufferConfig> {
        let state =
            self.endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        if state.phase != SwapPhase::FaultFallback {
            return Err(HotSwapError::InvalidPhaseTransition {
                from: state.phase,
                to: SwapPhase::Steady,
            });
        }
        state.active_ticket = None;
        state.last_swap_finished_us = Some(now_us);
        state.last_outcome = Some(SwapOutcome::FaultRecovered);
        state.transition_to(SwapPhase::Steady)?;
        Ok(state.active_config)
    }

    pub fn reclaim_retired(
        &mut self,
        endpoint_id: &str,
        safe_epoch: u64,
    ) -> Result<Vec<RetiredResource>> {
        let state =
            self.endpoints
                .get(endpoint_id)
                .ok_or_else(|| HotSwapError::EndpointNotFound {
                    id: endpoint_id.to_owned(),
                })?;
        if safe_epoch > state.epoch {
            return Err(HotSwapError::InvalidEpoch {
                requested: safe_epoch,
                current: state.epoch,
            });
        }
        Ok(self.reclamation.reclaim_up_to_epoch(safe_epoch))
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for (id, state) in &self.endpoints {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &state.active_config.sample_rate_hz.to_le_bytes());
            hash = fnv1a_update(hash, &state.active_config.buffer_frames.to_le_bytes());
            hash = fnv1a_update(hash, &state.epoch.to_le_bytes());
            hash = fnv1a_update(hash, &[state.phase as u8]);
            hash = fnv1a_update(hash, &state.committed_swaps.to_le_bytes());
            hash = fnv1a_update(hash, &state.rollback_count.to_le_bytes());
            hash = fnv1a_update(hash, &state.fault_fallback_count.to_le_bytes());
        }
        hash = fnv1a_update(hash, &self.reclamation.pending_len().to_le_bytes());
        hash = fnv1a_update(hash, &self.reclamation.reclaimed_count().to_le_bytes());
        hash
    }

    pub fn audit_invariants(&self) -> Result<AuditReport> {
        let mut busy_endpoints = 0usize;
        for (id, state) in &self.endpoints {
            if state.endpoint_id != *id {
                return Err(HotSwapError::InvariantViolation {
                    detail: format!("端点键 '{}' 与内部标识 '{}' 不一致", id, state.endpoint_id),
                });
            }
            if state.epoch == 0 {
                return Err(HotSwapError::InvariantViolation {
                    detail: format!("端点 '{}' 纪元编号不能为 0", id),
                });
            }
            if state.phase == SwapPhase::Steady && state.active_ticket.is_some() {
                return Err(HotSwapError::InvariantViolation {
                    detail: format!("端点 '{}' 处于稳态但仍持有活动票据", id),
                });
            }
            if matches!(
                state.phase,
                SwapPhase::PreparingNewRing | SwapPhase::Crossfading | SwapPhase::DrainingOld
            ) && state.active_ticket.is_none()
            {
                return Err(HotSwapError::InvariantViolation {
                    detail: format!("端点 '{}' 处于切换阶段但缺失活动票据", id),
                });
            }
            if state.phase.is_busy() {
                busy_endpoints = busy_endpoints.saturating_add(1);
            }
        }
        Ok(AuditReport {
            endpoint_count: self.endpoints.len(),
            busy_endpoints,
            pending_reclamation_items: self.reclamation.pending_len(),
            pending_reclamation_bytes: self.reclamation.pending_bytes(),
            checksum: self.state_checksum(),
            healthy: true,
        })
    }

    pub fn diagnostic_summary(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "热切换协调器状态: 端点数={}, 待回收项={}, 已回收项={}, 校验和={:#018x}",
            self.endpoints.len(),
            self.reclamation.pending_len(),
            self.reclamation.reclaimed_count(),
            self.state_checksum()
        ));
        for state in self.endpoints.values() {
            lines.push(format!(
                "端点={} 阶段={} 缓冲区={}帧 纪元={} 成功={} 回滚={} 故障回退={}",
                state.endpoint_id,
                state.phase.label(),
                state.active_config.buffer_frames,
                state.epoch,
                state.committed_swaps,
                state.rollback_count,
                state.fault_fallback_count
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
