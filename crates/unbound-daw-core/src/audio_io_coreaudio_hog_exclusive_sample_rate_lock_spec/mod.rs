use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioRateLockError {
    EmptyDeviceId,
    InvalidSampleRate {
        rate_hz: u64,
    },
    UnsupportedSampleRate {
        requested_hz: u64,
        policy_name: String,
    },
    HogModeConflict {
        current_owner_pid: u32,
        requester_pid: u32,
    },
    HogModeRequired {
        device_id: String,
    },
    InvalidClockSource {
        source_id: u32,
    },
    ClockSourceUnlocked {
        source_id: u32,
        state_label: String,
    },
    InvalidFadeDuration {
        duration_ms: u32,
    },
    InvalidRampSamples {
        samples: u64,
    },
    NegotiationTimeout {
        elapsed_ms: u64,
        timeout_ms: u64,
    },
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidStateTransition {
        from_phase: String,
        to_phase: String,
    },
    EmptyBufferSlice,
}

impl fmt::Display for CoreAudioRateLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "音频设备标识不能为空"),
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率参数无效：{rate_hz} Hz")
            }
            Self::UnsupportedSampleRate {
                requested_hz,
                policy_name,
            } => write!(
                f,
                "设备不支持目标采样率 {requested_hz} Hz（协商策略：{policy_name}）"
            ),
            Self::HogModeConflict {
                current_owner_pid,
                requester_pid,
            } => write!(
                f,
                "独占模式冲突：当前持有进程 {current_owner_pid}，请求进程 {requester_pid}"
            ),
            Self::HogModeRequired { device_id } => {
                write!(f, "设备 {device_id} 尚未进入独占模式，无法执行受控切换")
            }
            Self::InvalidClockSource { source_id } => {
                write!(f, "时钟源标识无效：{source_id}")
            }
            Self::ClockSourceUnlocked {
                source_id,
                state_label,
            } => write!(
                f,
                "时钟源 {source_id} 未处于锁定状态，当前状态：{state_label}"
            ),
            Self::InvalidFadeDuration { duration_ms } => {
                write!(f, "防爆音渐变时长无效：{duration_ms} ms")
            }
            Self::InvalidRampSamples { samples } => {
                write!(f, "防爆音斜坡采样点数无效：{samples}")
            }
            Self::NegotiationTimeout {
                elapsed_ms,
                timeout_ms,
            } => write!(
                f,
                "采样率切换协商超时：已耗时 {elapsed_ms} ms，上限 {timeout_ms} ms"
            ),
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => write!(
                f,
                "单调时间戳异常回退：前值 {previous_ns} ns，当前 {current_ns} ns"
            ),
            Self::InvalidStateTransition {
                from_phase,
                to_phase,
            } => write!(
                f,
                "非法的会话状态转移：无法从 {from_phase} 切换至 {to_phase}"
            ),
            Self::EmptyBufferSlice => write!(f, "音频缓冲区切片为空，无法施加静音包络"),
        }
    }
}

impl Error for CoreAudioRateLockError {}

#[derive(Debug, Clone, PartialEq)]
pub enum SampleRateRange {
    Discrete(u64),
    Continuous { min_hz: u64, max_hz: u64 },
}

impl SampleRateRange {
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Discrete(rate) => *rate > 0,
            Self::Continuous { min_hz, max_hz } => *min_hz > 0 && *max_hz >= *min_hz,
        }
    }

    pub fn contains(&self, rate_hz: u64) -> bool {
        match self {
            Self::Discrete(rate) => *rate == rate_hz,
            Self::Continuous { min_hz, max_hz } => rate_hz >= *min_hz && rate_hz <= *max_hz,
        }
    }

    pub fn nearest_candidate(&self, target_hz: u64) -> Option<u64> {
        if !self.is_valid() || target_hz == 0 {
            return None;
        }
        match self {
            Self::Discrete(rate) => Some(*rate),
            Self::Continuous { min_hz, max_hz } => Some(target_hz.clamp(*min_hz, *max_hz)),
        }
    }

    pub fn upper_bound(&self) -> u64 {
        match self {
            Self::Discrete(rate) => *rate,
            Self::Continuous { max_hz, .. } => *max_hz,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RateNegotiationPolicy {
    ExactOnly,
    NearestWithinTolerance { max_ppm: u64 },
    HighestSupported,
    FallbackOrder(Vec<u64>),
}

impl RateNegotiationPolicy {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ExactOnly => "精确匹配",
            Self::NearestWithinTolerance { .. } => "容差邻近匹配",
            Self::HighestSupported => "最高支持采样率",
            Self::FallbackOrder(_) => "回退优先级列表",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NominalRateSpec {
    pub requested_hz: u64,
    pub timeout_ms: u64,
    pub require_hog_mode: bool,
    pub require_clock_lock: bool,
    pub policy: RateNegotiationPolicy,
}

impl NominalRateSpec {
    pub fn new(requested_hz: u64, policy: RateNegotiationPolicy) -> Self {
        Self {
            requested_hz,
            timeout_ms: 1500,
            require_hog_mode: true,
            require_clock_lock: true,
            policy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateNegotiationResult {
    pub requested_hz: u64,
    pub negotiated_hz: u64,
    pub deviation_ppm: u64,
    pub exact_match: bool,
    pub policy_used: String,
}

fn compute_deviation_ppm(requested_hz: u64, candidate_hz: u64) -> u64 {
    if requested_hz == 0 {
        return u64::MAX;
    }
    let diff = requested_hz.abs_diff(candidate_hz) as u128;
    let ppm = diff.saturating_mul(1_000_000) / (requested_hz as u128);
    if ppm > u64::MAX as u128 {
        u64::MAX
    } else {
        ppm as u64
    }
}

fn is_supported(ranges: &[SampleRateRange], rate_hz: u64) -> bool {
    if rate_hz == 0 {
        return false;
    }
    ranges.iter().any(|r| r.is_valid() && r.contains(rate_hz))
}

pub fn negotiate_nominal_rate(
    ranges: &[SampleRateRange],
    spec: &NominalRateSpec,
) -> Result<RateNegotiationResult, CoreAudioRateLockError> {
    if spec.requested_hz == 0 {
        return Err(CoreAudioRateLockError::InvalidSampleRate {
            rate_hz: spec.requested_hz,
        });
    }

    let policy_name = spec.policy.label().to_string();

    match &spec.policy {
        RateNegotiationPolicy::ExactOnly => {
            if is_supported(ranges, spec.requested_hz) {
                Ok(RateNegotiationResult {
                    requested_hz: spec.requested_hz,
                    negotiated_hz: spec.requested_hz,
                    deviation_ppm: 0,
                    exact_match: true,
                    policy_used: policy_name,
                })
            } else {
                Err(CoreAudioRateLockError::UnsupportedSampleRate {
                    requested_hz: spec.requested_hz,
                    policy_name,
                })
            }
        }
        RateNegotiationPolicy::NearestWithinTolerance { max_ppm } => {
            let mut best: Option<(u64, u64)> = None;
            for range in ranges {
                if let Some(candidate) = range.nearest_candidate(spec.requested_hz) {
                    let ppm = compute_deviation_ppm(spec.requested_hz, candidate);
                    if ppm <= *max_ppm {
                        let replace = match best {
                            None => true,
                            Some((best_ppm, best_rate)) => {
                                ppm < best_ppm || (ppm == best_ppm && candidate > best_rate)
                            }
                        };
                        if replace {
                            best = Some((ppm, candidate));
                        }
                    }
                }
            }
            match best {
                Some((deviation_ppm, negotiated_hz)) => Ok(RateNegotiationResult {
                    requested_hz: spec.requested_hz,
                    negotiated_hz,
                    deviation_ppm,
                    exact_match: negotiated_hz == spec.requested_hz,
                    policy_used: policy_name,
                }),
                None => Err(CoreAudioRateLockError::UnsupportedSampleRate {
                    requested_hz: spec.requested_hz,
                    policy_name,
                }),
            }
        }
        RateNegotiationPolicy::HighestSupported => {
            let mut highest: Option<u64> = None;
            for range in ranges {
                if range.is_valid() {
                    let top = range.upper_bound();
                    highest = match highest {
                        None => Some(top),
                        Some(current) if top > current => Some(top),
                        Some(current) => Some(current),
                    };
                }
            }
            match highest {
                Some(negotiated_hz) => Ok(RateNegotiationResult {
                    requested_hz: spec.requested_hz,
                    negotiated_hz,
                    deviation_ppm: compute_deviation_ppm(spec.requested_hz, negotiated_hz),
                    exact_match: negotiated_hz == spec.requested_hz,
                    policy_used: policy_name,
                }),
                None => Err(CoreAudioRateLockError::UnsupportedSampleRate {
                    requested_hz: spec.requested_hz,
                    policy_name,
                }),
            }
        }
        RateNegotiationPolicy::FallbackOrder(order) => {
            for candidate in order {
                if is_supported(ranges, *candidate) {
                    return Ok(RateNegotiationResult {
                        requested_hz: spec.requested_hz,
                        negotiated_hz: *candidate,
                        deviation_ppm: compute_deviation_ppm(spec.requested_hz, *candidate),
                        exact_match: *candidate == spec.requested_hz,
                        policy_used: policy_name,
                    });
                }
            }
            Err(CoreAudioRateLockError::UnsupportedSampleRate {
                requested_hz: spec.requested_hz,
                policy_name,
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HogModeState {
    Shared,
    Exclusive { owner_pid: u32, acquired_at_ns: u64 },
}

impl HogModeState {
    pub fn is_exclusive_owned_by(&self, pid: u32) -> bool {
        match self {
            Self::Shared => false,
            Self::Exclusive { owner_pid, .. } => *owner_pid == pid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogModeController {
    device_id: String,
    state: HogModeState,
    last_timestamp_ns: u64,
}

impl HogModeController {
    pub fn new(device_id: impl Into<String>) -> Result<Self, CoreAudioRateLockError> {
        let id = device_id.into();
        if id.trim().is_empty() {
            return Err(CoreAudioRateLockError::EmptyDeviceId);
        }
        Ok(Self {
            device_id: id,
            state: HogModeState::Shared,
            last_timestamp_ns: 0,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn state(&self) -> &HogModeState {
        &self.state
    }

    fn advance_timestamp(&mut self, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        if now_ns < self.last_timestamp_ns {
            return Err(CoreAudioRateLockError::NonMonotonicTimestamp {
                previous_ns: self.last_timestamp_ns,
                current_ns: now_ns,
            });
        }
        self.last_timestamp_ns = now_ns;
        Ok(())
    }

    pub fn acquire(&mut self, owner_pid: u32, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        self.advance_timestamp(now_ns)?;
        match &self.state {
            HogModeState::Shared => {
                self.state = HogModeState::Exclusive {
                    owner_pid,
                    acquired_at_ns: now_ns,
                };
                Ok(())
            }
            HogModeState::Exclusive {
                owner_pid: current_owner_pid,
                ..
            } => {
                if *current_owner_pid == owner_pid {
                    Ok(())
                } else {
                    Err(CoreAudioRateLockError::HogModeConflict {
                        current_owner_pid: *current_owner_pid,
                        requester_pid: owner_pid,
                    })
                }
            }
        }
    }

    pub fn release(
        &mut self,
        requester_pid: u32,
        now_ns: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        self.advance_timestamp(now_ns)?;
        match &self.state {
            HogModeState::Shared => Ok(()),
            HogModeState::Exclusive {
                owner_pid: current_owner_pid,
                ..
            } => {
                if *current_owner_pid == requester_pid {
                    self.state = HogModeState::Shared;
                    Ok(())
                } else {
                    Err(CoreAudioRateLockError::HogModeConflict {
                        current_owner_pid: *current_owner_pid,
                        requester_pid,
                    })
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSourceKind {
    InternalOscillator,
    ExternalWordClock,
    Spdif,
    Adat,
    AesEbu,
    NetworkPtp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSourceInfo {
    pub source_id: u32,
    pub name: String,
    pub kind: ClockSourceKind,
    pub supports_rate_lock: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClockLockState {
    Locked,
    Acquiring,
    Drifting { offset_ppm: f64 },
    Unlocked,
    Lost,
}

impl ClockLockState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Locked => "已锁定",
            Self::Acquiring => "锁定中",
            Self::Drifting { .. } => "频率漂移",
            Self::Unlocked => "未锁定",
            Self::Lost => "时钟丢失",
        }
    }

    pub fn is_locked(&self) -> bool {
        matches!(self, Self::Locked)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLockEvent {
    pub source_id: u32,
    pub timestamp_ns: u64,
    pub previous: ClockLockState,
    pub current: ClockLockState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLockMonitor {
    sources: BTreeMap<u32, ClockSourceInfo>,
    verified_ids: BTreeSet<u32>,
    active_source_id: Option<u32>,
    current_state: ClockLockState,
    drift_threshold_ppm: f64,
    last_timestamp_ns: u64,
    pending_events: Vec<ClockLockEvent>,
}

impl ClockLockMonitor {
    pub fn new(drift_threshold_ppm: f64) -> Self {
        let sanitized = if drift_threshold_ppm.is_finite() && drift_threshold_ppm > 0.0 {
            drift_threshold_ppm
        } else {
            25.0
        };
        Self {
            sources: BTreeMap::new(),
            verified_ids: BTreeSet::new(),
            active_source_id: None,
            current_state: ClockLockState::Unlocked,
            drift_threshold_ppm: sanitized,
            last_timestamp_ns: 0,
            pending_events: Vec::new(),
        }
    }

    pub fn register_source(&mut self, info: ClockSourceInfo) -> Result<(), CoreAudioRateLockError> {
        if info.source_id == 0 {
            return Err(CoreAudioRateLockError::InvalidClockSource {
                source_id: info.source_id,
            });
        }
        let id = info.source_id;
        if info.supports_rate_lock {
            self.verified_ids.insert(id);
        }
        self.sources.insert(id, info);
        Ok(())
    }

    pub fn select_active_source(&mut self, source_id: u32) -> Result<(), CoreAudioRateLockError> {
        if !self.sources.contains_key(&source_id) {
            return Err(CoreAudioRateLockError::InvalidClockSource { source_id });
        }
        self.active_source_id = Some(source_id);
        Ok(())
    }

    pub fn observe_state(
        &mut self,
        source_id: u32,
        observed: ClockLockState,
        timestamp_ns: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        if !self.sources.contains_key(&source_id) {
            return Err(CoreAudioRateLockError::InvalidClockSource { source_id });
        }
        if timestamp_ns < self.last_timestamp_ns {
            return Err(CoreAudioRateLockError::NonMonotonicTimestamp {
                previous_ns: self.last_timestamp_ns,
                current_ns: timestamp_ns,
            });
        }
        self.last_timestamp_ns = timestamp_ns;

        let normalized = match observed {
            ClockLockState::Drifting { offset_ppm }
                if offset_ppm.is_finite() && offset_ppm.abs() <= self.drift_threshold_ppm =>
            {
                ClockLockState::Locked
            }
            other => other,
        };

        if self.active_source_id == Some(source_id) && self.current_state != normalized {
            let previous = self.current_state.clone();
            self.current_state = normalized.clone();
            self.pending_events.push(ClockLockEvent {
                source_id,
                timestamp_ns,
                previous,
                current: normalized,
            });
        }
        Ok(())
    }

    pub fn is_rate_switch_safe(&self) -> bool {
        match self.active_source_id {
            Some(id) => self.verified_ids.contains(&id) && self.current_state.is_locked(),
            None => false,
        }
    }

    pub fn active_source_id(&self) -> Option<u32> {
        self.active_source_id
    }

    pub fn current_state(&self) -> &ClockLockState {
        &self.current_state
    }

    pub fn drain_events(&mut self) -> Vec<ClockLockEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn verified_source_ids(&self) -> BTreeSet<u32> {
        self.verified_ids.clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiPopPhase {
    Idle,
    FadeOut,
    MuteHold,
    FadeIn,
}

impl AntiPopPhase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Idle => "直通",
            Self::FadeOut => "淡出静音",
            Self::MuteHold => "全静音保持",
            Self::FadeIn => "淡入恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiPopCurve {
    Linear,
    CosineHalf,
    EqualPower,
    Exponential,
}

impl AntiPopCurve {
    pub fn evaluate_fade_in(self, progress: f64) -> f64 {
        let p = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => p,
            Self::CosineHalf => 0.5 * (1.0 - (PI * p).cos()),
            Self::EqualPower => (0.5 * PI * p).sin(),
            Self::Exponential => p * p,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntiPopConfig {
    pub fade_out_ms: u32,
    pub mute_hold_ms: u32,
    pub fade_in_ms: u32,
    pub curve: AntiPopCurve,
}

impl AntiPopConfig {
    pub fn new(
        fade_out_ms: u32,
        mute_hold_ms: u32,
        fade_in_ms: u32,
        curve: AntiPopCurve,
    ) -> Result<Self, CoreAudioRateLockError> {
        if fade_out_ms == 0 {
            return Err(CoreAudioRateLockError::InvalidFadeDuration {
                duration_ms: fade_out_ms,
            });
        }
        if fade_in_ms == 0 {
            return Err(CoreAudioRateLockError::InvalidFadeDuration {
                duration_ms: fade_in_ms,
            });
        }
        Ok(Self {
            fade_out_ms,
            mute_hold_ms,
            fade_in_ms,
            curve,
        })
    }

    pub fn ramp_samples(
        duration_ms: u32,
        sample_rate_hz: u64,
    ) -> Result<u64, CoreAudioRateLockError> {
        if sample_rate_hz == 0 {
            return Err(CoreAudioRateLockError::InvalidSampleRate {
                rate_hz: sample_rate_hz,
            });
        }
        if duration_ms == 0 {
            return Ok(0);
        }
        let samples = (sample_rate_hz.saturating_mul(duration_ms as u64) + 999) / 1000;
        if samples == 0 {
            return Err(CoreAudioRateLockError::InvalidRampSamples { samples });
        }
        Ok(samples)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AntiPopMuteController {
    config: AntiPopConfig,
    phase: AntiPopPhase,
    cursor_samples: u64,
    fade_out_samples: u64,
    mute_hold_samples: u64,
    fade_in_samples: u64,
}

impl AntiPopMuteController {
    pub fn new(config: AntiPopConfig, sample_rate_hz: u64) -> Result<Self, CoreAudioRateLockError> {
        let fade_out_samples = AntiPopConfig::ramp_samples(config.fade_out_ms, sample_rate_hz)?;
        let mute_hold_samples = AntiPopConfig::ramp_samples(config.mute_hold_ms, sample_rate_hz)?;
        let fade_in_samples = AntiPopConfig::ramp_samples(config.fade_in_ms, sample_rate_hz)?;
        Ok(Self {
            config,
            phase: AntiPopPhase::Idle,
            cursor_samples: 0,
            fade_out_samples,
            mute_hold_samples,
            fade_in_samples,
        })
    }

    pub fn phase(&self) -> AntiPopPhase {
        self.phase
    }

    pub fn trigger_fade_out(&mut self) {
        self.phase = AntiPopPhase::FadeOut;
        self.cursor_samples = 0;
    }

    pub fn enter_mute_hold(&mut self) {
        self.phase = AntiPopPhase::MuteHold;
        self.cursor_samples = 0;
    }

    pub fn trigger_fade_in(
        &mut self,
        new_sample_rate_hz: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        let updated_fade_in =
            AntiPopConfig::ramp_samples(self.config.fade_in_ms, new_sample_rate_hz)?;
        let updated_fade_out =
            AntiPopConfig::ramp_samples(self.config.fade_out_ms, new_sample_rate_hz)?;
        let updated_hold =
            AntiPopConfig::ramp_samples(self.config.mute_hold_ms, new_sample_rate_hz)?;
        self.fade_in_samples = updated_fade_in;
        self.fade_out_samples = updated_fade_out;
        self.mute_hold_samples = updated_hold;
        self.phase = AntiPopPhase::FadeIn;
        self.cursor_samples = 0;
        Ok(())
    }

    pub fn next_gain(&mut self) -> f64 {
        match self.phase {
            AntiPopPhase::Idle => 1.0,
            AntiPopPhase::FadeOut => {
                let total = self.fade_out_samples.max(1);
                let progress = (self.cursor_samples as f64) / (total as f64);
                let gain = 1.0 - self.config.curve.evaluate_fade_in(progress);
                self.cursor_samples = self.cursor_samples.saturating_add(1);
                if self.cursor_samples >= total {
                    self.phase = AntiPopPhase::MuteHold;
                    self.cursor_samples = 0;
                }
                gain.clamp(0.0, 1.0)
            }
            AntiPopPhase::MuteHold => {
                self.cursor_samples = self.cursor_samples.saturating_add(1);
                0.0
            }
            AntiPopPhase::FadeIn => {
                let total = self.fade_in_samples.max(1);
                let progress = (self.cursor_samples.saturating_add(1) as f64) / (total as f64);
                let gain = self.config.curve.evaluate_fade_in(progress);
                self.cursor_samples = self.cursor_samples.saturating_add(1);
                if self.cursor_samples >= total {
                    self.phase = AntiPopPhase::Idle;
                    self.cursor_samples = 0;
                }
                gain.clamp(0.0, 1.0)
            }
        }
    }

    pub fn apply_to_buffer(&mut self, samples: &mut [f32]) -> Result<f64, CoreAudioRateLockError> {
        if samples.is_empty() {
            return Err(CoreAudioRateLockError::EmptyBufferSlice);
        }
        let mut last_gain = 1.0;
        for sample in samples.iter_mut() {
            let gain = self.next_gain();
            *sample = ((*sample as f64) * gain) as f32;
            last_gain = gain;
        }
        Ok(last_gain)
    }

    pub fn mute_hold_samples(&self) -> u64 {
        self.mute_hold_samples
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateSwitchPhase {
    Steady,
    MutedForSwitch,
    Negotiating,
    WaitingClockLock,
    RecoveringAudio,
    Aborted,
}

impl RateSwitchPhase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Steady => "稳定运行",
            Self::MutedForSwitch => "防爆音静音中",
            Self::Negotiating => "采样率协商中",
            Self::WaitingClockLock => "等待时钟锁定",
            Self::RecoveringAudio => "音频淡入恢复",
            Self::Aborted => "已中止回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSwitchTicket {
    pub ticket_id: u64,
    pub previous_hz: u64,
    pub target_hz: u64,
    pub started_at_ns: u64,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RateLockSessionSnapshot {
    pub device_id: String,
    pub current_rate_hz: u64,
    pub phase: RateSwitchPhase,
    pub hog_state: HogModeState,
    pub clock_state: ClockLockState,
    pub anti_pop_phase: AntiPopPhase,
    pub audit_entries: usize,
    pub verified_clock_sources: BTreeSet<u32>,
}

#[derive(Debug, Clone)]
pub struct CoreAudioRateLockSession {
    hog: HogModeController,
    monitor: ClockLockMonitor,
    anti_pop: AntiPopMuteController,
    current_rate_hz: u64,
    phase: RateSwitchPhase,
    active_ticket: Option<RateSwitchTicket>,
    next_ticket_id: u64,
    audit_log: BTreeMap<u64, String>,
}

impl CoreAudioRateLockSession {
    pub fn new(
        device_id: impl Into<String>,
        initial_rate_hz: u64,
        drift_threshold_ppm: f64,
        anti_pop_config: AntiPopConfig,
    ) -> Result<Self, CoreAudioRateLockError> {
        if initial_rate_hz == 0 {
            return Err(CoreAudioRateLockError::InvalidSampleRate {
                rate_hz: initial_rate_hz,
            });
        }
        let hog = HogModeController::new(device_id)?;
        let monitor = ClockLockMonitor::new(drift_threshold_ppm);
        let anti_pop = AntiPopMuteController::new(anti_pop_config, initial_rate_hz)?;
        let mut audit_log = BTreeMap::new();
        audit_log.insert(0, format!("会话初始化，初始采样率 {initial_rate_hz} Hz"));
        Ok(Self {
            hog,
            monitor,
            anti_pop,
            current_rate_hz: initial_rate_hz,
            phase: RateSwitchPhase::Steady,
            active_ticket: None,
            next_ticket_id: 1,
            audit_log,
        })
    }

    fn record_audit(&mut self, seq_ns: u64, message: String) {
        let key = match self.audit_log.keys().next_back() {
            Some(last) if *last >= seq_ns => last.saturating_add(1),
            _ => seq_ns,
        };
        self.audit_log.insert(key, message);
    }

    pub fn acquire_hog_mode(
        &mut self,
        owner_pid: u32,
        now_ns: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        self.hog.acquire(owner_pid, now_ns)?;
        self.record_audit(now_ns, format!("进程 {owner_pid} 已获取独占模式"));
        Ok(())
    }

    pub fn release_hog_mode(
        &mut self,
        owner_pid: u32,
        now_ns: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        self.hog.release(owner_pid, now_ns)?;
        self.record_audit(now_ns, format!("进程 {owner_pid} 已释放独占模式"));
        Ok(())
    }

    pub fn register_clock_source(
        &mut self,
        info: ClockSourceInfo,
    ) -> Result<(), CoreAudioRateLockError> {
        let id = info.source_id;
        self.monitor.register_source(info)?;
        self.record_audit(id as u64, format!("已注册时钟源 {id}"));
        Ok(())
    }

    pub fn select_clock_source(&mut self, source_id: u32) -> Result<(), CoreAudioRateLockError> {
        self.monitor.select_active_source(source_id)?;
        self.record_audit(source_id as u64, format!("已切换活动时钟源至 {source_id}"));
        Ok(())
    }

    pub fn update_clock_state(
        &mut self,
        source_id: u32,
        state: ClockLockState,
        now_ns: u64,
    ) -> Result<(), CoreAudioRateLockError> {
        let label = state.label().to_string();
        self.monitor.observe_state(source_id, state, now_ns)?;
        self.record_audit(now_ns, format!("时钟源 {source_id} 状态更新为 {label}"));
        Ok(())
    }

    pub fn begin_hot_switch(
        &mut self,
        owner_pid: u32,
        ranges: &[SampleRateRange],
        spec: &NominalRateSpec,
        now_ns: u64,
    ) -> Result<RateSwitchTicket, CoreAudioRateLockError> {
        if self.phase != RateSwitchPhase::Steady && self.phase != RateSwitchPhase::Aborted {
            return Err(CoreAudioRateLockError::InvalidStateTransition {
                from_phase: self.phase.label().to_string(),
                to_phase: RateSwitchPhase::MutedForSwitch.label().to_string(),
            });
        }
        if spec.require_hog_mode && !self.hog.state().is_exclusive_owned_by(owner_pid) {
            return Err(CoreAudioRateLockError::HogModeRequired {
                device_id: self.hog.device_id().to_string(),
            });
        }
        if spec.require_clock_lock && !self.monitor.is_rate_switch_safe() {
            let source_id = match self.monitor.active_source_id() {
                Some(id) => id,
                None => 0,
            };
            return Err(CoreAudioRateLockError::ClockSourceUnlocked {
                source_id,
                state_label: self.monitor.current_state().label().to_string(),
            });
        }

        let negotiation = negotiate_nominal_rate(ranges, spec)?;
        self.anti_pop.trigger_fade_out();
        self.phase = RateSwitchPhase::MutedForSwitch;

        let ticket = RateSwitchTicket {
            ticket_id: self.next_ticket_id,
            previous_hz: self.current_rate_hz,
            target_hz: negotiation.negotiated_hz,
            started_at_ns: now_ns,
            timeout_ms: spec.timeout_ms,
        };
        self.next_ticket_id = self.next_ticket_id.saturating_add(1);
        self.active_ticket = Some(ticket.clone());
        self.record_audit(
            now_ns,
            format!(
                "启动热切换工单 {}：{} Hz -> {} Hz",
                ticket.ticket_id, ticket.previous_hz, ticket.target_hz
            ),
        );
        Ok(ticket)
    }

    pub fn apply_anti_pop_buffer(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<f64, CoreAudioRateLockError> {
        self.anti_pop.apply_to_buffer(buffer)
    }

    pub fn mark_negotiating(&mut self, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        if self.phase != RateSwitchPhase::MutedForSwitch {
            return Err(CoreAudioRateLockError::InvalidStateTransition {
                from_phase: self.phase.label().to_string(),
                to_phase: RateSwitchPhase::Negotiating.label().to_string(),
            });
        }
        self.anti_pop.enter_mute_hold();
        self.phase = RateSwitchPhase::Negotiating;
        self.record_audit(now_ns, "静音保持已就绪，正在协商标称采样率".to_string());
        Ok(())
    }

    pub fn confirm_hardware_rate(&mut self, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        if self.phase != RateSwitchPhase::Negotiating {
            return Err(CoreAudioRateLockError::InvalidStateTransition {
                from_phase: self.phase.label().to_string(),
                to_phase: RateSwitchPhase::WaitingClockLock.label().to_string(),
            });
        }
        let ticket = match &self.active_ticket {
            Some(t) => t.clone(),
            None => {
                return Err(CoreAudioRateLockError::InvalidStateTransition {
                    from_phase: self.phase.label().to_string(),
                    to_phase: RateSwitchPhase::WaitingClockLock.label().to_string(),
                });
            }
        };
        if now_ns < ticket.started_at_ns {
            return Err(CoreAudioRateLockError::NonMonotonicTimestamp {
                previous_ns: ticket.started_at_ns,
                current_ns: now_ns,
            });
        }
        let elapsed_ms = (now_ns - ticket.started_at_ns) / 1_000_000;
        if elapsed_ms > ticket.timeout_ms {
            self.phase = RateSwitchPhase::Aborted;
            self.active_ticket = None;
            self.record_audit(now_ns, format!("热切换超时中止，已耗时 {elapsed_ms} ms"));
            return Err(CoreAudioRateLockError::NegotiationTimeout {
                elapsed_ms,
                timeout_ms: ticket.timeout_ms,
            });
        }
        self.current_rate_hz = ticket.target_hz;
        self.phase = RateSwitchPhase::WaitingClockLock;
        self.record_audit(
            now_ns,
            format!(
                "硬件采样率已切换至 {} Hz，等待时钟重新锁定",
                ticket.target_hz
            ),
        );
        Ok(())
    }

    pub fn finalize_after_clock_lock(&mut self, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        if self.phase != RateSwitchPhase::WaitingClockLock {
            return Err(CoreAudioRateLockError::InvalidStateTransition {
                from_phase: self.phase.label().to_string(),
                to_phase: RateSwitchPhase::RecoveringAudio.label().to_string(),
            });
        }
        if !self.monitor.is_rate_switch_safe() {
            let source_id = match self.monitor.active_source_id() {
                Some(id) => id,
                None => 0,
            };
            return Err(CoreAudioRateLockError::ClockSourceUnlocked {
                source_id,
                state_label: self.monitor.current_state().label().to_string(),
            });
        }
        self.anti_pop.trigger_fade_in(self.current_rate_hz)?;
        self.phase = RateSwitchPhase::RecoveringAudio;
        self.active_ticket = None;
        self.record_audit(now_ns, "时钟已重新锁定，开始淡入恢复音频".to_string());
        Ok(())
    }

    pub fn complete_recovery(&mut self, now_ns: u64) -> Result<(), CoreAudioRateLockError> {
        if self.phase != RateSwitchPhase::RecoveringAudio {
            return Err(CoreAudioRateLockError::InvalidStateTransition {
                from_phase: self.phase.label().to_string(),
                to_phase: RateSwitchPhase::Steady.label().to_string(),
            });
        }
        self.phase = RateSwitchPhase::Steady;
        self.record_audit(now_ns, "防爆音恢复完成，会话回到稳定运行".to_string());
        Ok(())
    }

    pub fn abort_and_rollback(&mut self, now_ns: u64) {
        if let Some(ticket) = self.active_ticket.take() {
            self.current_rate_hz = ticket.previous_hz;
        }
        self.phase = RateSwitchPhase::Aborted;
        self.anti_pop.enter_mute_hold();
        self.record_audit(
            now_ns,
            format!("热切换中止并回滚至 {} Hz", self.current_rate_hz),
        );
    }

    pub fn snapshot(&self) -> RateLockSessionSnapshot {
        RateLockSessionSnapshot {
            device_id: self.hog.device_id().to_string(),
            current_rate_hz: self.current_rate_hz,
            phase: self.phase,
            hog_state: self.hog.state().clone(),
            clock_state: self.monitor.current_state().clone(),
            anti_pop_phase: self.anti_pop.phase(),
            audit_entries: self.audit_log.len(),
            verified_clock_sources: self.monitor.verified_source_ids(),
        }
    }

    pub fn drain_clock_events(&mut self) -> Vec<ClockLockEvent> {
        self.monitor.drain_events()
    }
}

#[cfg(test)]
mod tests;
