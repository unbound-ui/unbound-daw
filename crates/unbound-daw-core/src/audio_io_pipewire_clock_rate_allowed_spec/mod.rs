use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f32::consts::PI;
use std::fmt::{self, Display, Formatter};

const STANDARD_MIN_RATE_HZ: u32 = 8_000;
const STANDARD_MAX_RATE_HZ: u32 = 384_000;
const MAX_RAMP_MS: u32 = 500;
const MAX_SILENT_HOLD_MS: u32 = 2_000;
const MAX_TIMEOUT_MS: u32 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RateFamily {
    Family44k1,
    Family48k,
    Custom,
}

impl RateFamily {
    pub fn classify(rate_hz: u32) -> Self {
        if rate_hz == 0 {
            return Self::Custom;
        }
        if rate_hz.is_multiple_of(44_100)
            || (44_100u32.is_multiple_of(rate_hz) && rate_hz >= 11_025)
        {
            return Self::Family44k1;
        }
        if rate_hz.is_multiple_of(48_000) || (48_000u32.is_multiple_of(rate_hz) && rate_hz >= 8_000)
        {
            return Self::Family48k;
        }
        Self::Custom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPolicy {
    AllowAnyWhitelisted,
    SameFamilyOnly,
    LockedToDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSwitchPhase {
    Idle,
    MuteRampDown,
    HoldSilentSwitch,
    AwaitDriverConfirm,
    MuteRampUp,
    FaultRolledBack,
}

impl Display for ClockSwitchPhase {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Idle => "空闲",
            Self::MuteRampDown => "静音淡出",
            Self::HoldSilentSwitch => "静音保持切换",
            Self::AwaitDriverConfirm => "等待驱动确认",
            Self::MuteRampUp => "静音淡入",
            Self::FaultRolledBack => "故障已回滚",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiPopCurve {
    Linear,
    RaisedCosine,
    Exponential,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipeWireClockRateConfig {
    pub default_rate_hz: u32,
    pub allowed_rates_hz: BTreeSet<u32>,
    pub min_rate_hz: u32,
    pub max_rate_hz: u32,
    pub max_allowed_entries: usize,
    pub force_rate_allowed: bool,
    pub switch_policy: SwitchPolicy,
    pub hardware_supported_rates_hz: BTreeSet<u32>,
}

impl PipeWireClockRateConfig {
    pub fn studio_default() -> Self {
        let mut allowed_rates_hz = BTreeSet::new();
        allowed_rates_hz.insert(44_100);
        allowed_rates_hz.insert(48_000);
        allowed_rates_hz.insert(88_200);
        allowed_rates_hz.insert(96_000);
        allowed_rates_hz.insert(192_000);
        let hardware_supported_rates_hz = allowed_rates_hz.clone();
        Self {
            default_rate_hz: 48_000,
            allowed_rates_hz,
            min_rate_hz: 44_100,
            max_rate_hz: 192_000,
            max_allowed_entries: 16,
            force_rate_allowed: false,
            switch_policy: SwitchPolicy::AllowAnyWhitelisted,
            hardware_supported_rates_hz,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiPopMuteSpec {
    pub ramp_down_ms: u32,
    pub silent_hold_ms: u32,
    pub ramp_up_ms: u32,
    pub max_step_delta_per_sample: f32,
    pub dc_offset_tolerance: f32,
    pub curve: AntiPopCurve,
    pub timeout_ms: u32,
}

impl AntiPopMuteSpec {
    pub fn studio_default() -> Self {
        Self {
            ramp_down_ms: 8,
            silent_hold_ms: 25,
            ramp_up_ms: 12,
            max_step_delta_per_sample: 0.05,
            dc_offset_tolerance: 0.0005,
            curve: AntiPopCurve::RaisedCosine,
            timeout_ms: 2_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSwitchRequest {
    pub request_id: u64,
    pub requested_rate_hz: u32,
    pub active_client_count: u32,
    pub client_locked_rate_hz: Option<u32>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSwitchPlan {
    pub request_id: u64,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub source_family: RateFamily,
    pub target_family: RateFamily,
    pub cross_family: bool,
    pub ramp_down_frames: usize,
    pub silent_hold_frames: usize,
    pub ramp_up_frames: usize,
    pub total_mute_window_ms: u32,
    pub anti_pop_curve: AntiPopCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchAuditEntry {
    pub request_id: u64,
    pub from_rate_hz: u32,
    pub to_rate_hz: u32,
    pub phase: ClockSwitchPhase,
    pub timestamp_ms: u64,
    pub succeeded: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeWireClockRateError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidRateRange {
        min_hz: u32,
        max_hz: u32,
    },
    EmptyAllowedRates,
    TooManyAllowedRates {
        count: usize,
        limit: usize,
    },
    DefaultRateNotAllowed {
        rate_hz: u32,
    },
    RateNotInHardwareCapabilities {
        rate_hz: u32,
    },
    RateNotWhitelisted {
        rate_hz: u32,
    },
    ClockLockedToDefault {
        default_hz: u32,
        requested_hz: u32,
    },
    CrossFamilySwitchForbidden {
        from_hz: u32,
        to_hz: u32,
    },
    ClientRateConflict {
        client_hz: u32,
        requested_hz: u32,
    },
    InvalidMuteDuration {
        field: &'static str,
        value_ms: u32,
    },
    InvalidRampStepLimit,
    InvalidDcTolerance,
    InvalidPhaseTransition {
        from: ClockSwitchPhase,
        to: ClockSwitchPhase,
    },
    SwitchAlreadyInProgress {
        request_id: u64,
    },
    NoActiveSwitch,
    RequestIdMismatch {
        expected: u64,
        actual: u64,
    },
    SwitchTimedOut {
        elapsed_ms: u64,
        timeout_ms: u32,
    },
    DriverRateMismatch {
        expected_hz: u32,
        confirmed_hz: u32,
    },
    FrameCountOverflow,
    EmptyAuditLimit,
}

impl Display for PipeWireClockRateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率数值非法或超出规范范围：{rate_hz} Hz")
            }
            Self::InvalidRateRange { min_hz, max_hz } => {
                write!(
                    f,
                    "采样率范围配置非法：最小值 {min_hz} Hz，最大值 {max_hz} Hz"
                )
            }
            Self::EmptyAllowedRates => f.write_str("采样率白名单不能为空"),
            Self::TooManyAllowedRates { count, limit } => {
                write!(
                    f,
                    "采样率白名单条目数超限：当前 {count} 条，上限 {limit} 条"
                )
            }
            Self::DefaultRateNotAllowed { rate_hz } => {
                write!(f, "默认采样率 {rate_hz} Hz 未包含在允许切换白名单中")
            }
            Self::RateNotInHardwareCapabilities { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 不在硬件支持能力集合内")
            }
            Self::RateNotWhitelisted { rate_hz } => {
                write!(f, "请求的采样率 {rate_hz} Hz 未在白名单中")
            }
            Self::ClockLockedToDefault {
                default_hz,
                requested_hz,
            } => {
                write!(
                    f,
                    "时钟已锁定为默认采样率 {default_hz} Hz，拒绝切换至 {requested_hz} Hz"
                )
            }
            Self::CrossFamilySwitchForbidden { from_hz, to_hz } => {
                write!(
                    f,
                    "当前策略禁止跨倍频族切换采样率：{from_hz} Hz 至 {to_hz} Hz"
                )
            }
            Self::ClientRateConflict {
                client_hz,
                requested_hz,
            } => {
                write!(
                    f,
                    "活动客户端已锁定采样率 {client_hz} Hz，与目标采样率 {requested_hz} Hz 冲突"
                )
            }
            Self::InvalidMuteDuration { field, value_ms } => {
                write!(f, "防爆音静音参数 {field} 时长非法：{value_ms} ms")
            }
            Self::InvalidRampStepLimit => f.write_str("单采样最大步进幅值限制必须位于 (0, 1] 区间"),
            Self::InvalidDcTolerance => f.write_str("直流偏置容差必须为有限非负数且不超过 0.1"),
            Self::InvalidPhaseTransition { from, to } => {
                write!(f, "非法的时钟切换状态转移：从「{from}」至「{to}」")
            }
            Self::SwitchAlreadyInProgress { request_id } => {
                write!(f, "已有采样率热切换任务正在执行中，请求编号：{request_id}")
            }
            Self::NoActiveSwitch => f.write_str("当前没有正在执行的采样率热切换任务"),
            Self::RequestIdMismatch { expected, actual } => {
                write!(f, "热切换请求编号不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SwitchTimedOut {
                elapsed_ms,
                timeout_ms,
            } => {
                write!(
                    f,
                    "采样率热切换超时：已耗时 {elapsed_ms} ms，超时阈值 {timeout_ms} ms"
                )
            }
            Self::DriverRateMismatch {
                expected_hz,
                confirmed_hz,
            } => {
                write!(
                    f,
                    "驱动回报采样率与目标不一致：期望 {expected_hz} Hz，实际 {confirmed_hz} Hz"
                )
            }
            Self::FrameCountOverflow => f.write_str("防爆音过渡帧数计算溢出"),
            Self::EmptyAuditLimit => f.write_str("审计日志容量上限必须大于 0"),
        }
    }
}

impl Error for PipeWireClockRateError {}

pub fn validate_clock_rate_config(
    config: &PipeWireClockRateConfig,
) -> Result<(), PipeWireClockRateError> {
    if config.min_rate_hz < STANDARD_MIN_RATE_HZ
        || config.max_rate_hz > STANDARD_MAX_RATE_HZ
        || config.min_rate_hz > config.max_rate_hz
    {
        return Err(PipeWireClockRateError::InvalidRateRange {
            min_hz: config.min_rate_hz,
            max_hz: config.max_rate_hz,
        });
    }
    if config.allowed_rates_hz.is_empty() {
        return Err(PipeWireClockRateError::EmptyAllowedRates);
    }
    if config.max_allowed_entries == 0 || config.allowed_rates_hz.len() > config.max_allowed_entries
    {
        return Err(PipeWireClockRateError::TooManyAllowedRates {
            count: config.allowed_rates_hz.len(),
            limit: config.max_allowed_entries,
        });
    }
    for &rate_hz in &config.allowed_rates_hz {
        if rate_hz < config.min_rate_hz || rate_hz > config.max_rate_hz {
            return Err(PipeWireClockRateError::InvalidSampleRate { rate_hz });
        }
        if !config.hardware_supported_rates_hz.contains(&rate_hz) {
            return Err(PipeWireClockRateError::RateNotInHardwareCapabilities { rate_hz });
        }
    }
    if !config.allowed_rates_hz.contains(&config.default_rate_hz) {
        return Err(PipeWireClockRateError::DefaultRateNotAllowed {
            rate_hz: config.default_rate_hz,
        });
    }
    Ok(())
}

pub fn validate_anti_pop_spec(spec: &AntiPopMuteSpec) -> Result<(), PipeWireClockRateError> {
    if spec.ramp_down_ms == 0 || spec.ramp_down_ms > MAX_RAMP_MS {
        return Err(PipeWireClockRateError::InvalidMuteDuration {
            field: "静音淡出",
            value_ms: spec.ramp_down_ms,
        });
    }
    if spec.silent_hold_ms == 0 || spec.silent_hold_ms > MAX_SILENT_HOLD_MS {
        return Err(PipeWireClockRateError::InvalidMuteDuration {
            field: "静音保持",
            value_ms: spec.silent_hold_ms,
        });
    }
    if spec.ramp_up_ms == 0 || spec.ramp_up_ms > MAX_RAMP_MS {
        return Err(PipeWireClockRateError::InvalidMuteDuration {
            field: "静音淡入",
            value_ms: spec.ramp_up_ms,
        });
    }
    if spec.timeout_ms == 0
        || spec.timeout_ms > MAX_TIMEOUT_MS
        || spec.timeout_ms < spec.silent_hold_ms
    {
        return Err(PipeWireClockRateError::InvalidMuteDuration {
            field: "切换超时",
            value_ms: spec.timeout_ms,
        });
    }
    if !spec.max_step_delta_per_sample.is_finite()
        || spec.max_step_delta_per_sample <= 0.0
        || spec.max_step_delta_per_sample > 1.0
    {
        return Err(PipeWireClockRateError::InvalidRampStepLimit);
    }
    if !spec.dc_offset_tolerance.is_finite()
        || spec.dc_offset_tolerance < 0.0
        || spec.dc_offset_tolerance > 0.1
    {
        return Err(PipeWireClockRateError::InvalidDcTolerance);
    }
    Ok(())
}

pub fn ms_to_frames(rate_hz: u32, duration_ms: u32) -> Result<usize, PipeWireClockRateError> {
    let numerator = u64::from(rate_hz)
        .checked_mul(u64::from(duration_ms))
        .ok_or(PipeWireClockRateError::FrameCountOverflow)?;
    let frames = numerator
        .checked_add(999)
        .ok_or(PipeWireClockRateError::FrameCountOverflow)?
        / 1_000;
    usize::try_from(frames).map_err(|_| PipeWireClockRateError::FrameCountOverflow)
}

pub fn evaluate_curve_progress(curve: AntiPopCurve, progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    match curve {
        AntiPopCurve::Linear => t,
        AntiPopCurve::RaisedCosine => 0.5 * (1.0 - (PI * t).cos()),
        AntiPopCurve::Exponential => {
            let denom = 1.0 - (-5.0f32).exp();
            if denom <= f32::EPSILON {
                t
            } else {
                (1.0 - (-5.0 * t).exp()) / denom
            }
        }
    }
}

pub fn apply_anti_pop_fade_down(
    samples: &mut [f32],
    curve: AntiPopCurve,
    dc_tolerance: f32,
) -> bool {
    let len = samples.len();
    if len == 0 {
        return true;
    }
    let denom = len as f32;
    for (idx, sample) in samples.iter_mut().enumerate() {
        let progress = (idx as f32 + 1.0) / denom;
        let attenuation = 1.0 - evaluate_curve_progress(curve, progress);
        let next = *sample * attenuation;
        *sample = if next.is_finite() { next } else { 0.0 };
    }
    match samples.last() {
        Some(&tail) => tail.abs() <= dc_tolerance,
        None => true,
    }
}

pub fn apply_anti_pop_fade_up(samples: &mut [f32], curve: AntiPopCurve) -> f32 {
    let len = samples.len();
    if len == 0 {
        return 1.0;
    }
    let denom = len as f32;
    let mut last_gain = 0.0;
    for (idx, sample) in samples.iter_mut().enumerate() {
        let progress = (idx as f32 + 1.0) / denom;
        let gain = evaluate_curve_progress(curve, progress);
        last_gain = gain;
        let next = *sample * gain;
        *sample = if next.is_finite() { next } else { 0.0 };
    }
    last_gain
}

pub fn format_allowed_rates_property(rates: &BTreeSet<u32>) -> String {
    let mut out = String::from("[ ");
    for (idx, rate) in rates.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push_str(&rate.to_string());
    }
    out.push_str(" ]");
    out
}

#[derive(Debug, Clone)]
pub struct PipeWireClockRateController {
    config: PipeWireClockRateConfig,
    anti_pop: AntiPopMuteSpec,
    current_rate_hz: u32,
    phase: ClockSwitchPhase,
    active_plan: Option<RateSwitchPlan>,
    active_started_ms: Option<u64>,
    rate_usage_counts: BTreeMap<u32, u64>,
    audit_log: Vec<SwitchAuditEntry>,
    max_audit_entries: usize,
}

impl PipeWireClockRateController {
    pub fn new(
        config: PipeWireClockRateConfig,
        anti_pop: AntiPopMuteSpec,
        max_audit_entries: usize,
    ) -> Result<Self, PipeWireClockRateError> {
        validate_clock_rate_config(&config)?;
        validate_anti_pop_spec(&anti_pop)?;
        if max_audit_entries == 0 {
            return Err(PipeWireClockRateError::EmptyAuditLimit);
        }
        let current_rate_hz = config.default_rate_hz;
        let mut rate_usage_counts = BTreeMap::new();
        rate_usage_counts.insert(current_rate_hz, 1);
        Ok(Self {
            config,
            anti_pop,
            current_rate_hz,
            phase: ClockSwitchPhase::Idle,
            active_plan: None,
            active_started_ms: None,
            rate_usage_counts,
            audit_log: Vec::new(),
            max_audit_entries,
        })
    }

    pub fn current_rate_hz(&self) -> u32 {
        self.current_rate_hz
    }

    pub fn phase(&self) -> ClockSwitchPhase {
        self.phase
    }

    pub fn active_plan(&self) -> Option<&RateSwitchPlan> {
        self.active_plan.as_ref()
    }

    pub fn rate_usage_counts(&self) -> &BTreeMap<u32, u64> {
        &self.rate_usage_counts
    }

    pub fn audit_log(&self) -> &[SwitchAuditEntry] {
        &self.audit_log
    }

    pub fn format_allowed_rates(&self) -> String {
        format_allowed_rates_property(&self.config.allowed_rates_hz)
    }

    pub fn plan_rate_switch(
        &self,
        request: &RateSwitchRequest,
    ) -> Result<RateSwitchPlan, PipeWireClockRateError> {
        let target = request.requested_rate_hz;
        if target < self.config.min_rate_hz || target > self.config.max_rate_hz {
            return Err(PipeWireClockRateError::InvalidSampleRate { rate_hz: target });
        }
        if !self.config.allowed_rates_hz.contains(&target) {
            return Err(PipeWireClockRateError::RateNotWhitelisted { rate_hz: target });
        }
        if !self.config.hardware_supported_rates_hz.contains(&target) {
            return Err(PipeWireClockRateError::RateNotInHardwareCapabilities { rate_hz: target });
        }
        if self.config.switch_policy == SwitchPolicy::LockedToDefault
            && target != self.config.default_rate_hz
        {
            return Err(PipeWireClockRateError::ClockLockedToDefault {
                default_hz: self.config.default_rate_hz,
                requested_hz: target,
            });
        }
        let source_family = RateFamily::classify(self.current_rate_hz);
        let target_family = RateFamily::classify(target);
        let cross_family = source_family != target_family;
        if self.config.switch_policy == SwitchPolicy::SameFamilyOnly && cross_family {
            return Err(PipeWireClockRateError::CrossFamilySwitchForbidden {
                from_hz: self.current_rate_hz,
                to_hz: target,
            });
        }
        if request.active_client_count > 0 && !self.config.force_rate_allowed {
            if let Some(client_hz) = request.client_locked_rate_hz
                && client_hz != target
            {
                return Err(PipeWireClockRateError::ClientRateConflict {
                    client_hz,
                    requested_hz: target,
                });
            }
        }
        let ramp_down_frames = ms_to_frames(self.current_rate_hz, self.anti_pop.ramp_down_ms)?;
        let silent_hold_frames = ms_to_frames(target, self.anti_pop.silent_hold_ms)?;
        let ramp_up_frames = ms_to_frames(target, self.anti_pop.ramp_up_ms)?;
        let total_mute_window_ms = self
            .anti_pop
            .ramp_down_ms
            .checked_add(self.anti_pop.silent_hold_ms)
            .and_then(|v| v.checked_add(self.anti_pop.ramp_up_ms))
            .ok_or(PipeWireClockRateError::FrameCountOverflow)?;
        Ok(RateSwitchPlan {
            request_id: request.request_id,
            source_rate_hz: self.current_rate_hz,
            target_rate_hz: target,
            source_family,
            target_family,
            cross_family,
            ramp_down_frames,
            silent_hold_frames,
            ramp_up_frames,
            total_mute_window_ms,
            anti_pop_curve: self.anti_pop.curve,
        })
    }

    pub fn begin_rate_switch(
        &mut self,
        request: &RateSwitchRequest,
    ) -> Result<RateSwitchPlan, PipeWireClockRateError> {
        if self.phase != ClockSwitchPhase::Idle {
            if let Some(plan) = &self.active_plan {
                return Err(PipeWireClockRateError::SwitchAlreadyInProgress {
                    request_id: plan.request_id,
                });
            }
            return Err(PipeWireClockRateError::InvalidPhaseTransition {
                from: self.phase,
                to: ClockSwitchPhase::MuteRampDown,
            });
        }
        let plan = self.plan_rate_switch(request)?;
        self.phase = ClockSwitchPhase::MuteRampDown;
        self.active_plan = Some(plan.clone());
        self.active_started_ms = Some(request.timestamp_ms);
        self.record_audit(
            plan.request_id,
            plan.source_rate_hz,
            plan.target_rate_hz,
            ClockSwitchPhase::MuteRampDown,
            request.timestamp_ms,
            true,
            "已启动热切换静音淡出",
        );
        Ok(plan)
    }

    pub fn advance_to_silent_hold(
        &mut self,
        request_id: u64,
        now_ms: u64,
    ) -> Result<(), PipeWireClockRateError> {
        self.verify_active(request_id, ClockSwitchPhase::MuteRampDown, now_ms)?;
        self.phase = ClockSwitchPhase::HoldSilentSwitch;
        if let Some(plan) = self.active_plan.clone() {
            self.record_audit(
                plan.request_id,
                plan.source_rate_hz,
                plan.target_rate_hz,
                ClockSwitchPhase::HoldSilentSwitch,
                now_ms,
                true,
                "淡出完成，进入静音保持窗口",
            );
        }
        Ok(())
    }

    pub fn advance_to_driver_confirm(
        &mut self,
        request_id: u64,
        now_ms: u64,
    ) -> Result<(), PipeWireClockRateError> {
        self.verify_active(request_id, ClockSwitchPhase::HoldSilentSwitch, now_ms)?;
        self.phase = ClockSwitchPhase::AwaitDriverConfirm;
        if let Some(plan) = self.active_plan.clone() {
            self.record_audit(
                plan.request_id,
                plan.source_rate_hz,
                plan.target_rate_hz,
                ClockSwitchPhase::AwaitDriverConfirm,
                now_ms,
                true,
                "已提交采样率切换指令，等待驱动确认",
            );
        }
        Ok(())
    }

    pub fn confirm_driver_rate(
        &mut self,
        request_id: u64,
        confirmed_rate_hz: u32,
        now_ms: u64,
    ) -> Result<(), PipeWireClockRateError> {
        let plan = self.verify_active(request_id, ClockSwitchPhase::AwaitDriverConfirm, now_ms)?;
        if confirmed_rate_hz != plan.target_rate_hz {
            return Err(PipeWireClockRateError::DriverRateMismatch {
                expected_hz: plan.target_rate_hz,
                confirmed_hz: confirmed_rate_hz,
            });
        }
        self.current_rate_hz = confirmed_rate_hz;
        self.phase = ClockSwitchPhase::MuteRampUp;
        self.record_audit(
            plan.request_id,
            plan.source_rate_hz,
            plan.target_rate_hz,
            ClockSwitchPhase::MuteRampUp,
            now_ms,
            true,
            "驱动已确认目标采样率，开始静音淡入",
        );
        Ok(())
    }

    pub fn complete_ramp_up(
        &mut self,
        request_id: u64,
        now_ms: u64,
    ) -> Result<u32, PipeWireClockRateError> {
        let plan = self.verify_active(request_id, ClockSwitchPhase::MuteRampUp, now_ms)?;
        let counter = self
            .rate_usage_counts
            .entry(self.current_rate_hz)
            .or_insert(0);
        *counter = counter.saturating_add(1);
        self.phase = ClockSwitchPhase::Idle;
        self.active_plan = None;
        self.active_started_ms = None;
        self.record_audit(
            plan.request_id,
            plan.source_rate_hz,
            self.current_rate_hz,
            ClockSwitchPhase::Idle,
            now_ms,
            true,
            "热切换淡入完成并恢复正常输出",
        );
        Ok(self.current_rate_hz)
    }

    pub fn rollback_switch(
        &mut self,
        request_id: u64,
        reason: &str,
        now_ms: u64,
    ) -> Result<u32, PipeWireClockRateError> {
        let plan = self
            .active_plan
            .clone()
            .ok_or(PipeWireClockRateError::NoActiveSwitch)?;
        if plan.request_id != request_id {
            return Err(PipeWireClockRateError::RequestIdMismatch {
                expected: plan.request_id,
                actual: request_id,
            });
        }
        self.current_rate_hz = plan.source_rate_hz;
        self.phase = ClockSwitchPhase::FaultRolledBack;
        self.active_plan = None;
        self.active_started_ms = None;
        self.record_audit(
            plan.request_id,
            plan.target_rate_hz,
            plan.source_rate_hz,
            ClockSwitchPhase::FaultRolledBack,
            now_ms,
            false,
            reason,
        );
        Ok(self.current_rate_hz)
    }

    pub fn reset_fault(&mut self) -> Result<(), PipeWireClockRateError> {
        if self.phase != ClockSwitchPhase::FaultRolledBack {
            return Err(PipeWireClockRateError::InvalidPhaseTransition {
                from: self.phase,
                to: ClockSwitchPhase::Idle,
            });
        }
        self.phase = ClockSwitchPhase::Idle;
        Ok(())
    }

    pub fn verify_invariants(&self) -> Result<(), PipeWireClockRateError> {
        validate_clock_rate_config(&self.config)?;
        validate_anti_pop_spec(&self.anti_pop)?;
        if !self.config.allowed_rates_hz.contains(&self.current_rate_hz) {
            return Err(PipeWireClockRateError::RateNotWhitelisted {
                rate_hz: self.current_rate_hz,
            });
        }
        match self.phase {
            ClockSwitchPhase::Idle | ClockSwitchPhase::FaultRolledBack => {
                if self.active_plan.is_some() {
                    return Err(PipeWireClockRateError::InvalidPhaseTransition {
                        from: self.phase,
                        to: self.phase,
                    });
                }
            }
            ClockSwitchPhase::MuteRampDown
            | ClockSwitchPhase::HoldSilentSwitch
            | ClockSwitchPhase::AwaitDriverConfirm
            | ClockSwitchPhase::MuteRampUp => {
                if self.active_plan.is_none() {
                    return Err(PipeWireClockRateError::NoActiveSwitch);
                }
            }
        }
        Ok(())
    }

    fn verify_active(
        &self,
        request_id: u64,
        expected_phase: ClockSwitchPhase,
        now_ms: u64,
    ) -> Result<RateSwitchPlan, PipeWireClockRateError> {
        let plan = self
            .active_plan
            .clone()
            .ok_or(PipeWireClockRateError::NoActiveSwitch)?;
        if self.phase != expected_phase {
            return Err(PipeWireClockRateError::InvalidPhaseTransition {
                from: self.phase,
                to: expected_phase,
            });
        }
        if plan.request_id != request_id {
            return Err(PipeWireClockRateError::RequestIdMismatch {
                expected: plan.request_id,
                actual: request_id,
            });
        }
        if let Some(started_ms) = self.active_started_ms {
            let elapsed_ms = now_ms.saturating_sub(started_ms);
            if elapsed_ms > u64::from(self.anti_pop.timeout_ms) {
                return Err(PipeWireClockRateError::SwitchTimedOut {
                    elapsed_ms,
                    timeout_ms: self.anti_pop.timeout_ms,
                });
            }
        }
        Ok(plan)
    }

    #[allow(clippy::too_many_arguments)]
    fn record_audit(
        &mut self,
        request_id: u64,
        from_rate_hz: u32,
        to_rate_hz: u32,
        phase: ClockSwitchPhase,
        timestamp_ms: u64,
        succeeded: bool,
        reason: &str,
    ) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(SwitchAuditEntry {
            request_id,
            from_rate_hz,
            to_rate_hz,
            phase,
            timestamp_ms,
            succeeded,
            reason: String::from(reason),
        });
    }
}

#[cfg(test)]
mod tests;
