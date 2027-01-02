use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MAX_WINDOW_CALLBACKS: u32 = 4_096;
const PPM_SCALE: u32 = 1_000_000;
const NS_PER_SECOND: u128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryState {
    Normal,
    Degraded,
    SafeMuteTripped,
    RecoveryFadeIn,
    FaultLatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TripReason {
    XrunWindowExceeded,
    DspLoadOverload,
    CombinedXrunAndLoad,
    RecoveryProbeFailed,
    ManualMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadePhase {
    Unity,
    FadingOut,
    Muted,
    FadingIn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackRecoveryError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidXrunWindow {
        window_callbacks: u32,
    },
    InvalidXrunThresholds {
        warn: u32,
        trip: u32,
        window_callbacks: u32,
    },
    InvalidDspLoadThresholds {
        warn_ppm: u32,
        trip_ppm: u32,
    },
    InvalidOverloadCount {
        sustained_overload_callbacks: u32,
    },
    InvalidRecoveryParameters {
        stable_callbacks: u32,
        max_attempts: u32,
    },
    NonMonotonicSequence {
        expected_after: u64,
        got: u64,
    },
    InvalidJackLoad {
        load_ppm: u32,
    },
    ResetNotAllowed {
        state: RecoveryState,
    },
}

impl fmt::Display for JackRecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{sample_rate_hz} Hz（需在 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz 之间）"
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(
                    f,
                    "缓冲帧数无效：{buffer_frames}（需为 2 的幂且在 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES} 之间）"
                )
            }
            Self::InvalidXrunWindow { window_callbacks } => {
                write!(
                    f,
                    "XRun 统计窗口回调数无效：{window_callbacks}（需在 1..={MAX_WINDOW_CALLBACKS} 之间）"
                )
            }
            Self::InvalidXrunThresholds {
                warn,
                trip,
                window_callbacks,
            } => {
                write!(
                    f,
                    "XRun 阈值无效：告警={warn}，熔断={trip}，窗口={window_callbacks}（需满足 1 <= 告警 <= 熔断 <= 窗口）"
                )
            }
            Self::InvalidDspLoadThresholds { warn_ppm, trip_ppm } => {
                write!(
                    f,
                    "DSP 负载阈值无效：告警={warn_ppm} ppm，熔断={trip_ppm} ppm（需满足 1 <= 告警 <= 熔断 <= {PPM_SCALE}）"
                )
            }
            Self::InvalidOverloadCount {
                sustained_overload_callbacks,
            } => {
                write!(
                    f,
                    "连续过载回调阈值无效：{sustained_overload_callbacks}（需大于 0）"
                )
            }
            Self::InvalidRecoveryParameters {
                stable_callbacks,
                max_attempts,
            } => {
                write!(
                    f,
                    "恢复参数无效：稳定回调数={stable_callbacks}，最大恢复尝试次数={max_attempts}（均需大于 0）"
                )
            }
            Self::NonMonotonicSequence {
                expected_after,
                got,
            } => {
                write!(
                    f,
                    "回调序号非严格递增：期望大于 {expected_after}，实际为 {got}"
                )
            }
            Self::InvalidJackLoad { load_ppm } => {
                write!(
                    f,
                    "JACK 上报负载超出范围：{load_ppm} ppm（需在 0..={PPM_SCALE} 之间）"
                )
            }
            Self::ResetNotAllowed { state } => {
                write!(f, "当前状态 {:?} 无需执行故障锁定手动复位", state)
            }
        }
    }
}

impl Error for JackRecoveryError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackCallbackBudgetConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub xrun_window_callbacks: u32,
    pub xrun_warn_threshold: u32,
    pub xrun_trip_threshold: u32,
    pub dsp_load_warn_ppm: u32,
    pub dsp_load_trip_ppm: u32,
    pub sustained_overload_callbacks: u32,
    pub safe_mute_fade_out_callbacks: u32,
    pub recovery_fade_in_callbacks: u32,
    pub recovery_cooldown_callbacks: u32,
    pub stable_callbacks_for_recovery: u32,
    pub max_recovery_attempts: u32,
}

impl Default for JackCallbackBudgetConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            xrun_window_callbacks: 64,
            xrun_warn_threshold: 2,
            xrun_trip_threshold: 4,
            dsp_load_warn_ppm: 750_000,
            dsp_load_trip_ppm: 900_000,
            sustained_overload_callbacks: 3,
            safe_mute_fade_out_callbacks: 4,
            recovery_fade_in_callbacks: 4,
            recovery_cooldown_callbacks: 8,
            stable_callbacks_for_recovery: 4,
            max_recovery_attempts: 3,
        }
    }
}

impl JackCallbackBudgetConfig {
    pub fn validate(&self) -> Result<(), JackRecoveryError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(JackRecoveryError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES
            || self.buffer_frames > MAX_BUFFER_FRAMES
            || !self.buffer_frames.is_power_of_two()
        {
            return Err(JackRecoveryError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if self.xrun_window_callbacks == 0 || self.xrun_window_callbacks > MAX_WINDOW_CALLBACKS {
            return Err(JackRecoveryError::InvalidXrunWindow {
                window_callbacks: self.xrun_window_callbacks,
            });
        }
        if self.xrun_warn_threshold == 0
            || self.xrun_warn_threshold > self.xrun_trip_threshold
            || self.xrun_trip_threshold > self.xrun_window_callbacks
        {
            return Err(JackRecoveryError::InvalidXrunThresholds {
                warn: self.xrun_warn_threshold,
                trip: self.xrun_trip_threshold,
                window_callbacks: self.xrun_window_callbacks,
            });
        }
        if self.dsp_load_warn_ppm == 0
            || self.dsp_load_warn_ppm > self.dsp_load_trip_ppm
            || self.dsp_load_trip_ppm > PPM_SCALE
        {
            return Err(JackRecoveryError::InvalidDspLoadThresholds {
                warn_ppm: self.dsp_load_warn_ppm,
                trip_ppm: self.dsp_load_trip_ppm,
            });
        }
        if self.sustained_overload_callbacks == 0 {
            return Err(JackRecoveryError::InvalidOverloadCount {
                sustained_overload_callbacks: self.sustained_overload_callbacks,
            });
        }
        if self.stable_callbacks_for_recovery == 0 || self.max_recovery_attempts == 0 {
            return Err(JackRecoveryError::InvalidRecoveryParameters {
                stable_callbacks: self.stable_callbacks_for_recovery,
                max_attempts: self.max_recovery_attempts,
            });
        }
        Ok(())
    }

    pub fn block_deadline_ns(&self) -> u64 {
        let numerator = u128::from(self.buffer_frames).saturating_mul(NS_PER_SECOND);
        let denominator = u128::from(self.sample_rate_hz.max(1));
        let deadline = numerator / denominator;
        u64::try_from(deadline).unwrap_or(u64::MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackSample {
    pub seq: u64,
    pub exec_time_ns: u64,
    pub xrun_occurred: bool,
    pub jack_reported_load_ppm: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackAction {
    pub state: RecoveryState,
    pub target_gain_ppm: u32,
    pub fade_phase: FadePhase,
    pub dsp_load_ppm: u32,
    pub window_xrun_count: u32,
    pub consecutive_overload: u32,
    pub consecutive_stable: u32,
    pub active_trip_reason: Option<TripReason>,
    pub state_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoverySnapshot {
    pub current_state: RecoveryState,
    pub active_trip_reason: Option<TripReason>,
    pub current_gain_ppm: u32,
    pub last_seq: Option<u64>,
    pub total_callbacks: u64,
    pub total_xruns: u64,
    pub window_xrun_count: u32,
    pub peak_dsp_load_ppm: u32,
    pub avg_dsp_load_ppm: u32,
    pub total_trips: u64,
    pub recovery_attempts: u64,
    pub successful_recoveries: u64,
    pub trip_counts_by_reason: BTreeMap<TripReason, u64>,
}

#[derive(Debug, Clone)]
pub struct XrunSlidingWindow {
    capacity_callbacks: u32,
    xrun_seqs: BTreeSet<u64>,
}

impl XrunSlidingWindow {
    pub fn new(capacity_callbacks: u32) -> Self {
        Self {
            capacity_callbacks: capacity_callbacks.max(1),
            xrun_seqs: BTreeSet::new(),
        }
    }

    pub fn record(&mut self, seq: u64, xrun_occurred: bool) -> u32 {
        let span = u64::from(self.capacity_callbacks.saturating_sub(1));
        let min_keep = seq.saturating_sub(span);
        while let Some(&oldest) = self.xrun_seqs.first() {
            if oldest < min_keep {
                self.xrun_seqs.remove(&oldest);
            } else {
                break;
            }
        }
        if xrun_occurred {
            self.xrun_seqs.insert(seq);
        }
        u32::try_from(self.xrun_seqs.len()).unwrap_or(u32::MAX)
    }

    pub fn clear(&mut self) {
        self.xrun_seqs.clear();
    }

    pub fn active_count(&self) -> u32 {
        u32::try_from(self.xrun_seqs.len()).unwrap_or(u32::MAX)
    }
}

#[derive(Debug, Clone)]
pub struct JackXrunRecoveryController {
    config: JackCallbackBudgetConfig,
    deadline_ns: u64,
    state: RecoveryState,
    active_trip_reason: Option<TripReason>,
    xrun_window: XrunSlidingWindow,
    last_seq: Option<u64>,
    current_gain_ppm: u32,
    fade_phase: FadePhase,
    fade_step: u32,
    cooldown_remaining: u32,
    consecutive_overload: u32,
    consecutive_stable: u32,
    recovery_attempts_in_cycle: u32,
    total_callbacks: u64,
    total_xruns: u64,
    dsp_load_sum_ppm: u128,
    peak_dsp_load_ppm: u32,
    total_trips: u64,
    recovery_attempts_total: u64,
    successful_recoveries: u64,
    trip_counts_by_reason: BTreeMap<TripReason, u64>,
}

impl JackXrunRecoveryController {
    pub fn new(config: JackCallbackBudgetConfig) -> Result<Self, JackRecoveryError> {
        config.validate()?;
        let deadline_ns = config.block_deadline_ns();
        let xrun_window = XrunSlidingWindow::new(config.xrun_window_callbacks);
        Ok(Self {
            config,
            deadline_ns,
            state: RecoveryState::Normal,
            active_trip_reason: None,
            xrun_window,
            last_seq: None,
            current_gain_ppm: PPM_SCALE,
            fade_phase: FadePhase::Unity,
            fade_step: 0,
            cooldown_remaining: 0,
            consecutive_overload: 0,
            consecutive_stable: 0,
            recovery_attempts_in_cycle: 0,
            total_callbacks: 0,
            total_xruns: 0,
            dsp_load_sum_ppm: 0,
            peak_dsp_load_ppm: 0,
            total_trips: 0,
            recovery_attempts_total: 0,
            successful_recoveries: 0,
            trip_counts_by_reason: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &JackCallbackBudgetConfig {
        &self.config
    }

    pub fn state(&self) -> RecoveryState {
        self.state
    }

    pub fn process_callback(
        &mut self,
        sample: CallbackSample,
    ) -> Result<CallbackAction, JackRecoveryError> {
        if let Some(prev) = self.last_seq
            && sample.seq <= prev
        {
            return Err(JackRecoveryError::NonMonotonicSequence {
                expected_after: prev,
                got: sample.seq,
            });
        }
        if let Some(load_ppm) = sample.jack_reported_load_ppm
            && load_ppm > PPM_SCALE
        {
            return Err(JackRecoveryError::InvalidJackLoad { load_ppm });
        }

        let prev_state = self.state;
        self.last_seq = Some(sample.seq);
        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if sample.xrun_occurred {
            self.total_xruns = self.total_xruns.saturating_add(1);
        }

        let window_xrun_count = self.xrun_window.record(sample.seq, sample.xrun_occurred);
        let computed_load = self.compute_load_ppm(sample.exec_time_ns);
        let dsp_load_ppm = match sample.jack_reported_load_ppm {
            Some(reported) => computed_load.max(reported),
            None => computed_load,
        };
        self.dsp_load_sum_ppm = self
            .dsp_load_sum_ppm
            .saturating_add(u128::from(dsp_load_ppm));
        if dsp_load_ppm > self.peak_dsp_load_ppm {
            self.peak_dsp_load_ppm = dsp_load_ppm;
        }

        let load_warn = dsp_load_ppm >= self.config.dsp_load_warn_ppm;
        let load_trip = dsp_load_ppm >= self.config.dsp_load_trip_ppm;
        let xrun_warn = window_xrun_count >= self.config.xrun_warn_threshold;
        let xrun_trip = window_xrun_count >= self.config.xrun_trip_threshold;

        if load_trip {
            self.consecutive_overload = self.consecutive_overload.saturating_add(1);
        } else {
            self.consecutive_overload = 0;
        }

        let is_healthy_tick = !sample.xrun_occurred && !load_warn;
        if is_healthy_tick {
            self.consecutive_stable = self.consecutive_stable.saturating_add(1);
        } else {
            self.consecutive_stable = 0;
        }

        let sustained_overload =
            self.consecutive_overload >= self.config.sustained_overload_callbacks;

        match self.state {
            RecoveryState::Normal | RecoveryState::Degraded => {
                if let Some(reason) = Self::classify_trip(xrun_trip, sustained_overload) {
                    self.enter_safe_mute(reason);
                } else if xrun_warn || load_warn {
                    self.state = RecoveryState::Degraded;
                    self.fade_phase = FadePhase::Unity;
                    self.current_gain_ppm = PPM_SCALE;
                } else {
                    self.state = RecoveryState::Normal;
                    self.fade_phase = FadePhase::Unity;
                    self.current_gain_ppm = PPM_SCALE;
                    self.active_trip_reason = None;
                }
            }
            RecoveryState::SafeMuteTripped => {
                self.advance_fade_out();
                if self.cooldown_remaining > 0 {
                    self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
                }
                if self.cooldown_remaining == 0
                    && self.fade_phase == FadePhase::Muted
                    && self.consecutive_stable >= self.config.stable_callbacks_for_recovery
                {
                    if self.recovery_attempts_in_cycle >= self.config.max_recovery_attempts {
                        self.state = RecoveryState::FaultLatched;
                    } else {
                        self.recovery_attempts_in_cycle =
                            self.recovery_attempts_in_cycle.saturating_add(1);
                        self.recovery_attempts_total =
                            self.recovery_attempts_total.saturating_add(1);
                        self.state = RecoveryState::RecoveryFadeIn;
                        self.fade_phase = FadePhase::FadingIn;
                        self.fade_step = 0;
                        self.advance_fade_in();
                    }
                }
            }
            RecoveryState::RecoveryFadeIn => {
                if sample.xrun_occurred || load_trip {
                    if self.recovery_attempts_in_cycle >= self.config.max_recovery_attempts {
                        self.record_trip(TripReason::RecoveryProbeFailed);
                        self.state = RecoveryState::FaultLatched;
                        self.current_gain_ppm = 0;
                        self.fade_phase = FadePhase::Muted;
                        self.cooldown_remaining = 0;
                    } else {
                        self.enter_safe_mute(TripReason::RecoveryProbeFailed);
                    }
                } else {
                    self.advance_fade_in();
                    if self.current_gain_ppm >= PPM_SCALE {
                        self.state = RecoveryState::Normal;
                        self.fade_phase = FadePhase::Unity;
                        self.active_trip_reason = None;
                        self.recovery_attempts_in_cycle = 0;
                        self.xrun_window.clear();
                        self.successful_recoveries = self.successful_recoveries.saturating_add(1);
                    }
                }
            }
            RecoveryState::FaultLatched => {
                self.current_gain_ppm = 0;
                self.fade_phase = FadePhase::Muted;
            }
        }

        Ok(CallbackAction {
            state: self.state,
            target_gain_ppm: self.current_gain_ppm,
            fade_phase: self.fade_phase,
            dsp_load_ppm,
            window_xrun_count,
            consecutive_overload: self.consecutive_overload,
            consecutive_stable: self.consecutive_stable,
            active_trip_reason: self.active_trip_reason,
            state_changed: self.state != prev_state,
        })
    }

    pub fn evaluate_batch(
        &mut self,
        samples: &[CallbackSample],
    ) -> Result<Vec<CallbackAction>, JackRecoveryError> {
        let mut actions = Vec::with_capacity(samples.len());
        for &sample in samples {
            actions.push(self.process_callback(sample)?);
        }
        Ok(actions)
    }

    pub fn force_safe_mute(&mut self) -> CallbackAction {
        let prev_state = self.state;
        self.enter_safe_mute(TripReason::ManualMute);
        self.advance_fade_out();
        CallbackAction {
            state: self.state,
            target_gain_ppm: self.current_gain_ppm,
            fade_phase: self.fade_phase,
            dsp_load_ppm: 0,
            window_xrun_count: self.xrun_window.active_count(),
            consecutive_overload: self.consecutive_overload,
            consecutive_stable: self.consecutive_stable,
            active_trip_reason: self.active_trip_reason,
            state_changed: self.state != prev_state,
        }
    }

    pub fn manual_reset(&mut self) -> Result<CallbackAction, JackRecoveryError> {
        match self.state {
            RecoveryState::FaultLatched | RecoveryState::SafeMuteTripped => {
                self.state = RecoveryState::Normal;
                self.active_trip_reason = None;
                self.current_gain_ppm = PPM_SCALE;
                self.fade_phase = FadePhase::Unity;
                self.fade_step = 0;
                self.cooldown_remaining = 0;
                self.consecutive_overload = 0;
                self.consecutive_stable = 0;
                self.recovery_attempts_in_cycle = 0;
                self.xrun_window.clear();
                Ok(CallbackAction {
                    state: self.state,
                    target_gain_ppm: self.current_gain_ppm,
                    fade_phase: self.fade_phase,
                    dsp_load_ppm: 0,
                    window_xrun_count: 0,
                    consecutive_overload: 0,
                    consecutive_stable: 0,
                    active_trip_reason: None,
                    state_changed: true,
                })
            }
            other => Err(JackRecoveryError::ResetNotAllowed { state: other }),
        }
    }

    pub fn apply_fade_gain_f32(&self, samples: &mut [f32]) -> u32 {
        let gain = (f64::from(self.current_gain_ppm) / f64::from(PPM_SCALE)) as f32;
        for sample in samples.iter_mut() {
            let scaled = if sample.is_finite() {
                *sample * gain
            } else {
                0.0
            };
            *sample = if scaled.abs() < 1.0e-20 { 0.0 } else { scaled };
        }
        u32::try_from(samples.len()).unwrap_or(u32::MAX)
    }

    pub fn snapshot(&self) -> RecoverySnapshot {
        let avg_dsp_load_ppm = if self.total_callbacks == 0 {
            0
        } else {
            let avg = self.dsp_load_sum_ppm / u128::from(self.total_callbacks);
            u32::try_from(avg).unwrap_or(PPM_SCALE)
        };
        RecoverySnapshot {
            current_state: self.state,
            active_trip_reason: self.active_trip_reason,
            current_gain_ppm: self.current_gain_ppm,
            last_seq: self.last_seq,
            total_callbacks: self.total_callbacks,
            total_xruns: self.total_xruns,
            window_xrun_count: self.xrun_window.active_count(),
            peak_dsp_load_ppm: self.peak_dsp_load_ppm,
            avg_dsp_load_ppm,
            total_trips: self.total_trips,
            recovery_attempts: self.recovery_attempts_total,
            successful_recoveries: self.successful_recoveries,
            trip_counts_by_reason: self.trip_counts_by_reason.clone(),
        }
    }

    fn classify_trip(xrun_trip: bool, sustained_overload: bool) -> Option<TripReason> {
        match (xrun_trip, sustained_overload) {
            (true, true) => Some(TripReason::CombinedXrunAndLoad),
            (true, false) => Some(TripReason::XrunWindowExceeded),
            (false, true) => Some(TripReason::DspLoadOverload),
            (false, false) => None,
        }
    }

    fn compute_load_ppm(&self, exec_time_ns: u64) -> u32 {
        if self.deadline_ns == 0 {
            return PPM_SCALE;
        }
        let numerator = u128::from(exec_time_ns).saturating_mul(u128::from(PPM_SCALE));
        let ratio = numerator / u128::from(self.deadline_ns);
        let clamped = ratio.min(u128::from(PPM_SCALE));
        u32::try_from(clamped).unwrap_or(PPM_SCALE)
    }

    fn record_trip(&mut self, reason: TripReason) {
        self.active_trip_reason = Some(reason);
        self.total_trips = self.total_trips.saturating_add(1);
        let counter = self.trip_counts_by_reason.entry(reason).or_insert(0);
        *counter = counter.saturating_add(1);
    }

    fn enter_safe_mute(&mut self, reason: TripReason) {
        self.record_trip(reason);
        self.state = RecoveryState::SafeMuteTripped;
        self.consecutive_stable = 0;
        self.cooldown_remaining = self.config.recovery_cooldown_callbacks;
        self.fade_step = 0;
        if self.config.safe_mute_fade_out_callbacks == 0 {
            self.current_gain_ppm = 0;
            self.fade_phase = FadePhase::Muted;
        } else {
            self.fade_phase = FadePhase::FadingOut;
        }
    }

    fn advance_fade_out(&mut self) {
        let total_steps = self.config.safe_mute_fade_out_callbacks;
        if total_steps == 0 || self.fade_phase == FadePhase::Muted {
            self.current_gain_ppm = 0;
            self.fade_phase = FadePhase::Muted;
            return;
        }
        self.fade_step = self.fade_step.saturating_add(1).min(total_steps);
        let remaining = total_steps.saturating_sub(self.fade_step);
        let gain =
            u64::from(PPM_SCALE).saturating_mul(u64::from(remaining)) / u64::from(total_steps);
        self.current_gain_ppm = u32::try_from(gain).unwrap_or(0);
        if self.fade_step >= total_steps {
            self.current_gain_ppm = 0;
            self.fade_phase = FadePhase::Muted;
        } else {
            self.fade_phase = FadePhase::FadingOut;
        }
    }

    fn advance_fade_in(&mut self) {
        let total_steps = self.config.recovery_fade_in_callbacks;
        if total_steps == 0 {
            self.current_gain_ppm = PPM_SCALE;
            self.fade_phase = FadePhase::Unity;
            return;
        }
        self.fade_step = self.fade_step.saturating_add(1).min(total_steps);
        let gain =
            u64::from(PPM_SCALE).saturating_mul(u64::from(self.fade_step)) / u64::from(total_steps);
        self.current_gain_ppm = u32::try_from(gain).unwrap_or(PPM_SCALE);
        if self.fade_step >= total_steps {
            self.current_gain_ppm = PPM_SCALE;
            self.fade_phase = FadePhase::Unity;
        } else {
            self.fade_phase = FadePhase::FadingIn;
        }
    }
}

#[cfg(test)]
mod tests;
