use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_ALLOWED_BUFFER_FRAMES: u32 = 16_384;
const MIN_ALLOWED_SAMPLE_RATE: u32 = 8_000;
const MAX_ALLOWED_SAMPLE_RATE: u32 = 384_000;
const MAX_PERIOD_COUNT: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriverBackend {
    Asio,
    WasapiExclusive,
    WasapiShared,
    CoreAudio,
    Jack,
    Alsa,
}

impl DriverBackend {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Asio => "asio",
            Self::WasapiExclusive => "wasapi_exclusive",
            Self::WasapiShared => "wasapi_shared",
            Self::CoreAudio => "core_audio",
            Self::Jack => "jack",
            Self::Alsa => "alsa",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Asio => "ASIO 独占驱动",
            Self::WasapiExclusive => "WASAPI 独占模式",
            Self::WasapiShared => "WASAPI 共享模式",
            Self::CoreAudio => "CoreAudio 驱动",
            Self::Jack => "JACK 低延迟服务",
            Self::Alsa => "ALSA 硬件直通",
        }
    }

    pub fn supports_exclusive_hardware(self) -> bool {
        matches!(
            self,
            Self::Asio | Self::WasapiExclusive | Self::CoreAudio | Self::Alsa
        )
    }

    pub fn recommended_min_frames(self) -> u32 {
        match self {
            Self::Asio => 32,
            Self::WasapiExclusive => 64,
            Self::WasapiShared => 256,
            Self::CoreAudio => 32,
            Self::Jack => 64,
            Self::Alsa => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAlignment {
    Any,
    PowerOfTwo,
    MultipleOf(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareConstraints {
    pub backend: DriverBackend,
    pub supported_sample_rates: Vec<u32>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub preferred_buffer_frames: u32,
    pub alignment: BufferAlignment,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub period_count: u32,
}

impl HardwareConstraints {
    pub fn validate(&self) -> Result<(), BufferSpecError> {
        if self.supported_sample_rates.is_empty() {
            return Err(BufferSpecError::EmptySampleRateList);
        }
        for &rate in &self.supported_sample_rates {
            if !(MIN_ALLOWED_SAMPLE_RATE..=MAX_ALLOWED_SAMPLE_RATE).contains(&rate) {
                return Err(BufferSpecError::InvalidSampleRate(rate));
            }
        }
        if self.min_buffer_frames == 0 || self.max_buffer_frames == 0 {
            return Err(BufferSpecError::ZeroBufferFrames);
        }
        if self.min_buffer_frames > self.max_buffer_frames {
            return Err(BufferSpecError::InvalidBufferRange {
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
            });
        }
        if self.max_buffer_frames > MAX_ALLOWED_BUFFER_FRAMES {
            return Err(BufferSpecError::BufferExceedsLimit {
                requested: self.max_buffer_frames,
                limit: MAX_ALLOWED_BUFFER_FRAMES,
            });
        }
        if self.preferred_buffer_frames < self.min_buffer_frames
            || self.preferred_buffer_frames > self.max_buffer_frames
        {
            return Err(BufferSpecError::PreferredOutOfRange {
                preferred: self.preferred_buffer_frames,
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
            });
        }
        if let BufferAlignment::MultipleOf(step) = self.alignment
            && step == 0
        {
            return Err(BufferSpecError::ZeroAlignmentStep);
        }
        if self.period_count == 0 || self.period_count > MAX_PERIOD_COUNT {
            return Err(BufferSpecError::InvalidPeriodCount {
                count: self.period_count,
                max_count: MAX_PERIOD_COUNT,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationRequest {
    pub sample_rate_hz: u32,
    pub target_buffer_frames: u32,
    pub max_round_trip_ms: f64,
    pub require_low_latency: bool,
}

impl NegotiationRequest {
    pub fn validate(&self) -> Result<(), BufferSpecError> {
        if !(MIN_ALLOWED_SAMPLE_RATE..=MAX_ALLOWED_SAMPLE_RATE).contains(&self.sample_rate_hz) {
            return Err(BufferSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.target_buffer_frames == 0 {
            return Err(BufferSpecError::ZeroBufferFrames);
        }
        if !self.max_round_trip_ms.is_finite() || self.max_round_trip_ms <= 0.0 {
            return Err(BufferSpecError::InvalidLatencyBudget);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedBufferPlan {
    pub backend: DriverBackend,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub period_count: u32,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub round_trip_frames: u32,
    pub round_trip_ms: f64,
    pub aligned_from_frames: u32,
    pub clamped: bool,
    pub within_latency_budget: bool,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XrunKind {
    Underrun,
    Overrun,
    CallbackTimeout,
    DeviceReset,
}

impl XrunKind {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Underrun => "underrun",
            Self::Overrun => "overrun",
            Self::CallbackTimeout => "callback_timeout",
            Self::DeviceReset => "device_reset",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryState {
    Nominal,
    Monitoring,
    SteppingUp,
    HoldingElevated,
    SteppingDown,
    DeviceRecoveryRequired,
    LockedSafeMode,
}

impl RecoveryState {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Nominal => "正常运行",
            Self::Monitoring => "异常观察",
            Self::SteppingUp => "缓冲扩容中",
            Self::HoldingElevated => "高位保持",
            Self::SteppingDown => "缓冲回缩中",
            Self::DeviceRecoveryRequired => "需要设备重建",
            Self::LockedSafeMode => "安全模式锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub xrun_threshold_for_step_up: u32,
    pub consecutive_reset_limit: u32,
    pub step_up_multiplier: u32,
    pub stable_callbacks_for_step_down: u64,
    pub cooldown_callbacks: u64,
    pub max_auto_buffer_frames: u32,
    pub safe_mode_buffer_frames: u32,
}

impl RecoveryPolicy {
    pub fn validate(&self) -> Result<(), BufferSpecError> {
        if self.xrun_threshold_for_step_up == 0 {
            return Err(BufferSpecError::InvalidRecoveryThreshold);
        }
        if self.consecutive_reset_limit == 0 {
            return Err(BufferSpecError::InvalidResetLimit);
        }
        if self.step_up_multiplier < 2 {
            return Err(BufferSpecError::InvalidStepMultiplier(
                self.step_up_multiplier,
            ));
        }
        if self.stable_callbacks_for_step_down == 0 {
            return Err(BufferSpecError::InvalidStableCallbackCount);
        }
        if self.max_auto_buffer_frames == 0 || self.safe_mode_buffer_frames == 0 {
            return Err(BufferSpecError::ZeroBufferFrames);
        }
        if self.safe_mode_buffer_frames < self.max_auto_buffer_frames {
            return Err(BufferSpecError::SafeModeBelowAutoMax {
                safe_mode: self.safe_mode_buffer_frames,
                auto_max: self.max_auto_buffer_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryDecision {
    KeepCurrent,
    RaiseBuffer(u32),
    LowerBuffer(u32),
    TriggerDeviceReset,
    EnterSafeMode(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecoverySnapshot {
    pub backend: DriverBackend,
    pub state: RecoveryState,
    pub sample_rate_hz: u32,
    pub base_buffer_frames: u32,
    pub current_buffer_frames: u32,
    pub round_trip_ms: f64,
    pub total_xruns: u64,
    pub consecutive_resets: u32,
    pub stable_callbacks: u64,
    pub cooldown_remaining: u64,
    pub revision: u64,
    pub counts_by_kind: BTreeMap<String, u64>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferSpecError {
    EmptySampleRateList,
    InvalidSampleRate(u32),
    UnsupportedSampleRate(u32),
    ZeroBufferFrames,
    InvalidBufferRange {
        min_frames: u32,
        max_frames: u32,
    },
    BufferExceedsLimit {
        requested: u32,
        limit: u32,
    },
    PreferredOutOfRange {
        preferred: u32,
        min_frames: u32,
        max_frames: u32,
    },
    ZeroAlignmentStep,
    InvalidPeriodCount {
        count: u32,
        max_count: u32,
    },
    InvalidLatencyBudget,
    LatencyBudgetExceeded {
        actual_ms_milli: u64,
        budget_ms_milli: u64,
    },
    AlignmentOverflow {
        frames: u32,
        max_frames: u32,
    },
    ExclusiveModeUnavailable(DriverBackend),
    InvalidRecoveryThreshold,
    InvalidResetLimit,
    InvalidStepMultiplier(u32),
    InvalidStableCallbackCount,
    SafeModeBelowAutoMax {
        safe_mode: u32,
        auto_max: u32,
    },
    NoPendingDeviceReset,
}

impl fmt::Display for BufferSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySampleRateList => write!(f, "硬件支持的采样率列表不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率超出合法范围：{rate} Hz"),
            Self::UnsupportedSampleRate(rate) => write!(f, "当前音频设备不支持采样率：{rate} Hz"),
            Self::ZeroBufferFrames => write!(f, "缓冲帧数必须大于零"),
            Self::InvalidBufferRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲帧数范围无效：最小 {min_frames} 帧大于最大 {max_frames} 帧"
            ),
            Self::BufferExceedsLimit { requested, limit } => {
                write!(f, "缓冲帧数超出上限：请求 {requested} 帧，上限 {limit} 帧")
            }
            Self::PreferredOutOfRange {
                preferred,
                min_frames,
                max_frames,
            } => write!(
                f,
                "首选缓冲帧数 {preferred} 超出设备区间 [{min_frames}, {max_frames}]"
            ),
            Self::ZeroAlignmentStep => write!(f, "缓冲对齐步长必须大于零"),
            Self::InvalidPeriodCount { count, max_count } => {
                write!(f, "周期数量无效：{count}（允许范围 1..={max_count}）")
            }
            Self::InvalidLatencyBudget => write!(f, "往返延迟预算必须为大于零的有限数值"),
            Self::LatencyBudgetExceeded {
                actual_ms_milli,
                budget_ms_milli,
            } => {
                let actual = *actual_ms_milli as f64 / 1000.0;
                let budget = *budget_ms_milli as f64 / 1000.0;
                write!(
                    f,
                    "协商结果超出往返延迟预算：实际 {actual:.3} ms，预算 {budget:.3} ms"
                )
            }
            Self::AlignmentOverflow { frames, max_frames } => {
                write!(
                    f,
                    "缓冲帧数对齐后溢出：原始 {frames} 帧，上限 {max_frames} 帧"
                )
            }
            Self::ExclusiveModeUnavailable(backend) => {
                write!(
                    f,
                    "驱动后端 {} 不支持低延迟独占硬件路径",
                    backend.display_name()
                )
            }
            Self::InvalidRecoveryThreshold => write!(f, "欠载扩容触发阈值必须大于零"),
            Self::InvalidResetLimit => write!(f, "连续设备重建次数上限必须大于零"),
            Self::InvalidStepMultiplier(mult) => {
                write!(f, "缓冲扩容倍率必须至少为 2，当前为 {mult}")
            }
            Self::InvalidStableCallbackCount => write!(f, "缓冲回缩所需的稳定回调次数必须大于零"),
            Self::SafeModeBelowAutoMax {
                safe_mode,
                auto_max,
            } => write!(
                f,
                "安全模式缓冲帧数 {safe_mode} 不能小于自动扩容上限 {auto_max}"
            ),
            Self::NoPendingDeviceReset => write!(f, "当前状态没有待确认的设备重建请求"),
        }
    }
}

impl Error for BufferSpecError {}

fn fnv1a_extend(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_extend(hash, &value.to_le_bytes())
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_extend(hash, &value.to_le_bytes())
}

pub fn align_buffer_frames(
    frames: u32,
    alignment: BufferAlignment,
    max_frames: u32,
) -> Result<u32, BufferSpecError> {
    if frames == 0 || max_frames == 0 {
        return Err(BufferSpecError::ZeroBufferFrames);
    }
    let aligned = match alignment {
        BufferAlignment::Any => frames,
        BufferAlignment::PowerOfTwo => frames
            .checked_next_power_of_two()
            .ok_or(BufferSpecError::AlignmentOverflow { frames, max_frames })?,
        BufferAlignment::MultipleOf(step) => {
            if step == 0 {
                return Err(BufferSpecError::ZeroAlignmentStep);
            }
            let remainder = frames % step;
            if remainder == 0 {
                frames
            } else {
                frames
                    .checked_add(step - remainder)
                    .ok_or(BufferSpecError::AlignmentOverflow { frames, max_frames })?
            }
        }
    };
    if aligned > max_frames {
        return Err(BufferSpecError::AlignmentOverflow { frames, max_frames });
    }
    Ok(aligned)
}

pub fn calculate_round_trip_frames(
    buffer_frames: u32,
    period_count: u32,
    input_latency_frames: u32,
    output_latency_frames: u32,
) -> u32 {
    buffer_frames
        .saturating_mul(period_count)
        .saturating_add(input_latency_frames)
        .saturating_add(output_latency_frames)
}

pub fn frames_to_ms(frames: u32, sample_rate_hz: u32) -> Result<f64, BufferSpecError> {
    if sample_rate_hz == 0 {
        return Err(BufferSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(f64::from(frames) * 1000.0 / f64::from(sample_rate_hz))
}

fn compute_plan_checksum(
    backend: DriverBackend,
    sample_rate_hz: u32,
    buffer_frames: u32,
    period_count: u32,
    round_trip_frames: u32,
    clamped: bool,
    within_latency_budget: bool,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_extend(hash, backend.as_code().as_bytes());
    hash = fnv1a_u32(hash, sample_rate_hz);
    hash = fnv1a_u32(hash, buffer_frames);
    hash = fnv1a_u32(hash, period_count);
    hash = fnv1a_u32(hash, round_trip_frames);
    hash = fnv1a_extend(hash, &[u8::from(clamped), u8::from(within_latency_budget)]);
    hash
}

pub fn negotiate_buffer_plan(
    constraints: &HardwareConstraints,
    request: &NegotiationRequest,
) -> Result<NegotiatedBufferPlan, BufferSpecError> {
    constraints.validate()?;
    request.validate()?;

    if !constraints
        .supported_sample_rates
        .contains(&request.sample_rate_hz)
    {
        return Err(BufferSpecError::UnsupportedSampleRate(
            request.sample_rate_hz,
        ));
    }
    if request.require_low_latency && !constraints.backend.supports_exclusive_hardware() {
        return Err(BufferSpecError::ExclusiveModeUnavailable(
            constraints.backend,
        ));
    }

    let min_floor = constraints
        .min_buffer_frames
        .max(constraints.backend.recommended_min_frames())
        .min(constraints.max_buffer_frames);
    let clamped_target = request
        .target_buffer_frames
        .clamp(min_floor, constraints.max_buffer_frames);
    let clamped = clamped_target != request.target_buffer_frames;

    let buffer_frames = match align_buffer_frames(
        clamped_target,
        constraints.alignment,
        constraints.max_buffer_frames,
    ) {
        Ok(value) => value,
        Err(_) => align_buffer_frames(
            constraints.preferred_buffer_frames,
            constraints.alignment,
            constraints.max_buffer_frames,
        )?,
    };

    let round_trip_frames = calculate_round_trip_frames(
        buffer_frames,
        constraints.period_count,
        constraints.input_latency_frames,
        constraints.output_latency_frames,
    );
    let round_trip_ms = frames_to_ms(round_trip_frames, request.sample_rate_hz)?;
    let within_latency_budget = round_trip_ms <= request.max_round_trip_ms;

    if request.require_low_latency && !within_latency_budget {
        let actual_ms_milli = (round_trip_ms * 1000.0).round().max(0.0) as u64;
        let budget_ms_milli = (request.max_round_trip_ms * 1000.0).round().max(0.0) as u64;
        return Err(BufferSpecError::LatencyBudgetExceeded {
            actual_ms_milli,
            budget_ms_milli,
        });
    }

    let checksum_fnv1a64 = compute_plan_checksum(
        constraints.backend,
        request.sample_rate_hz,
        buffer_frames,
        constraints.period_count,
        round_trip_frames,
        clamped,
        within_latency_budget,
    );

    Ok(NegotiatedBufferPlan {
        backend: constraints.backend,
        sample_rate_hz: request.sample_rate_hz,
        buffer_frames,
        period_count: constraints.period_count,
        input_latency_frames: constraints.input_latency_frames,
        output_latency_frames: constraints.output_latency_frames,
        round_trip_frames,
        round_trip_ms,
        aligned_from_frames: clamped_target,
        clamped,
        within_latency_budget,
        checksum_fnv1a64,
    })
}

pub struct BufferRecoveryEngine {
    constraints: HardwareConstraints,
    policy: RecoveryPolicy,
    sample_rate_hz: u32,
    base_buffer_frames: u32,
    current_buffer_frames: u32,
    state: RecoveryState,
    window_xruns: u32,
    consecutive_resets: u32,
    stable_callbacks: u64,
    cooldown_remaining: u64,
    revision: u64,
    counts_by_kind: BTreeMap<String, u64>,
}

impl BufferRecoveryEngine {
    pub fn new(
        plan: &NegotiatedBufferPlan,
        constraints: HardwareConstraints,
        policy: RecoveryPolicy,
    ) -> Result<Self, BufferSpecError> {
        constraints.validate()?;
        policy.validate()?;
        if !constraints
            .supported_sample_rates
            .contains(&plan.sample_rate_hz)
        {
            return Err(BufferSpecError::UnsupportedSampleRate(plan.sample_rate_hz));
        }
        if plan.buffer_frames < constraints.min_buffer_frames
            || plan.buffer_frames > constraints.max_buffer_frames
        {
            return Err(BufferSpecError::PreferredOutOfRange {
                preferred: plan.buffer_frames,
                min_frames: constraints.min_buffer_frames,
                max_frames: constraints.max_buffer_frames,
            });
        }
        Ok(Self {
            constraints,
            policy,
            sample_rate_hz: plan.sample_rate_hz,
            base_buffer_frames: plan.buffer_frames,
            current_buffer_frames: plan.buffer_frames,
            state: RecoveryState::Nominal,
            window_xruns: 0,
            consecutive_resets: 0,
            stable_callbacks: 0,
            cooldown_remaining: 0,
            revision: 0,
            counts_by_kind: BTreeMap::new(),
        })
    }

    pub fn record_xrun(&mut self, kind: XrunKind) -> RecoveryDecision {
        self.revision = self.revision.saturating_add(1);
        let entry = self
            .counts_by_kind
            .entry(kind.as_key().to_string())
            .or_insert(0);
        *entry = entry.saturating_add(1);
        self.stable_callbacks = 0;

        if self.state == RecoveryState::LockedSafeMode {
            return RecoveryDecision::KeepCurrent;
        }

        if kind == XrunKind::DeviceReset {
            self.consecutive_resets = self.consecutive_resets.saturating_add(1);
            if self.consecutive_resets >= self.policy.consecutive_reset_limit {
                return self.enter_safe_mode();
            }
            self.state = RecoveryState::DeviceRecoveryRequired;
            return RecoveryDecision::TriggerDeviceReset;
        }

        self.window_xruns = self.window_xruns.saturating_add(1);
        if self.cooldown_remaining > 0 {
            self.state = RecoveryState::HoldingElevated;
            return RecoveryDecision::KeepCurrent;
        }

        if self.window_xruns < self.policy.xrun_threshold_for_step_up {
            self.state = RecoveryState::Monitoring;
            return RecoveryDecision::KeepCurrent;
        }

        self.window_xruns = 0;
        let auto_cap = self
            .policy
            .max_auto_buffer_frames
            .min(self.constraints.max_buffer_frames);
        let proposed = self
            .current_buffer_frames
            .saturating_mul(self.policy.step_up_multiplier);

        if self.current_buffer_frames >= auto_cap {
            return self.enter_safe_mode();
        }

        let target = match align_buffer_frames(
            proposed.min(auto_cap),
            self.constraints.alignment,
            self.constraints.max_buffer_frames,
        ) {
            Ok(value) => value,
            Err(_) => auto_cap,
        };

        if target <= self.current_buffer_frames {
            return self.enter_safe_mode();
        }

        self.current_buffer_frames = target;
        self.cooldown_remaining = self.policy.cooldown_callbacks;
        self.state = RecoveryState::SteppingUp;
        RecoveryDecision::RaiseBuffer(target)
    }

    pub fn record_clean_callback(&mut self) -> RecoveryDecision {
        self.revision = self.revision.saturating_add(1);
        if self.state == RecoveryState::LockedSafeMode
            || self.state == RecoveryState::DeviceRecoveryRequired
        {
            return RecoveryDecision::KeepCurrent;
        }

        if self.cooldown_remaining > 0 {
            self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
            if self.cooldown_remaining == 0 && self.current_buffer_frames > self.base_buffer_frames
            {
                self.state = RecoveryState::HoldingElevated;
            }
            return RecoveryDecision::KeepCurrent;
        }

        self.stable_callbacks = self.stable_callbacks.saturating_add(1);
        if self.current_buffer_frames <= self.base_buffer_frames {
            self.window_xruns = 0;
            self.consecutive_resets = 0;
            self.state = RecoveryState::Nominal;
            return RecoveryDecision::KeepCurrent;
        }

        if self.stable_callbacks < self.policy.stable_callbacks_for_step_down {
            self.state = RecoveryState::HoldingElevated;
            return RecoveryDecision::KeepCurrent;
        }

        self.stable_callbacks = 0;
        let halved = (self.current_buffer_frames / self.policy.step_up_multiplier)
            .max(self.base_buffer_frames);
        let lowered = match align_buffer_frames(
            halved,
            self.constraints.alignment,
            self.constraints.max_buffer_frames,
        ) {
            Ok(value) => value,
            Err(_) => self.base_buffer_frames,
        }
        .max(self.base_buffer_frames);

        self.current_buffer_frames = lowered;
        self.cooldown_remaining = self.policy.cooldown_callbacks;
        if lowered == self.base_buffer_frames {
            self.consecutive_resets = 0;
            self.state = RecoveryState::Nominal;
        } else {
            self.state = RecoveryState::SteppingDown;
        }
        RecoveryDecision::LowerBuffer(lowered)
    }

    pub fn acknowledge_device_reset(&mut self) -> Result<u32, BufferSpecError> {
        if self.state != RecoveryState::DeviceRecoveryRequired {
            return Err(BufferSpecError::NoPendingDeviceReset);
        }
        self.revision = self.revision.saturating_add(1);
        self.window_xruns = 0;
        self.cooldown_remaining = self.policy.cooldown_callbacks;
        self.state = if self.current_buffer_frames > self.base_buffer_frames {
            RecoveryState::HoldingElevated
        } else {
            RecoveryState::Nominal
        };
        Ok(self.current_buffer_frames)
    }

    pub fn snapshot(&self) -> RecoverySnapshot {
        let round_trip_frames = calculate_round_trip_frames(
            self.current_buffer_frames,
            self.constraints.period_count,
            self.constraints.input_latency_frames,
            self.constraints.output_latency_frames,
        );
        let round_trip_ms = match frames_to_ms(round_trip_frames, self.sample_rate_hz) {
            Ok(value) => value,
            Err(_) => 0.0,
        };
        let total_xruns = self.counts_by_kind.values().copied().sum();

        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_extend(hash, self.constraints.backend.as_code().as_bytes());
        hash = fnv1a_extend(hash, self.state.display_name().as_bytes());
        hash = fnv1a_u32(hash, self.sample_rate_hz);
        hash = fnv1a_u32(hash, self.base_buffer_frames);
        hash = fnv1a_u32(hash, self.current_buffer_frames);
        hash = fnv1a_u64(hash, total_xruns);
        hash = fnv1a_u64(hash, self.revision);
        for (key, count) in &self.counts_by_kind {
            hash = fnv1a_extend(hash, key.as_bytes());
            hash = fnv1a_u64(hash, *count);
        }

        RecoverySnapshot {
            backend: self.constraints.backend,
            state: self.state,
            sample_rate_hz: self.sample_rate_hz,
            base_buffer_frames: self.base_buffer_frames,
            current_buffer_frames: self.current_buffer_frames,
            round_trip_ms,
            total_xruns,
            consecutive_resets: self.consecutive_resets,
            stable_callbacks: self.stable_callbacks,
            cooldown_remaining: self.cooldown_remaining,
            revision: self.revision,
            counts_by_kind: self.counts_by_kind.clone(),
            checksum_fnv1a64: hash,
        }
    }

    fn enter_safe_mode(&mut self) -> RecoveryDecision {
        let safe_target = self
            .policy
            .safe_mode_buffer_frames
            .min(self.constraints.max_buffer_frames);
        self.current_buffer_frames = safe_target;
        self.cooldown_remaining = 0;
        self.state = RecoveryState::LockedSafeMode;
        RecoveryDecision::EnterSafeMode(safe_target)
    }
}

#[cfg(test)]
mod tests;
