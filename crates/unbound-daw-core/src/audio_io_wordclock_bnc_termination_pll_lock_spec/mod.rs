use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateHz {
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
}

impl SampleRateHz {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate88200 => 88_200,
            Self::Rate96000 => 96_000,
            Self::Rate176400 => 176_400,
            Self::Rate192000 => 192_000,
        }
    }

    pub fn try_from_hz(hz: u32) -> Result<Self, WordClockError> {
        match hz {
            44_100 => Ok(Self::Rate44100),
            48_000 => Ok(Self::Rate48000),
            88_200 => Ok(Self::Rate88200),
            96_000 => Ok(Self::Rate96000),
            176_400 => Ok(Self::Rate176400),
            192_000 => Ok(Self::Rate192000),
            _ => Err(WordClockError::UnsupportedSampleRate { hz }),
        }
    }

    pub fn is_48k_family(self) -> bool {
        matches!(self, Self::Rate48000 | Self::Rate96000 | Self::Rate192000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WordClockRateMode {
    SingleSpeed,
    SuperClock256x,
}

impl WordClockRateMode {
    pub fn multiplier(self) -> u64 {
        match self {
            Self::SingleSpeed => 1,
            Self::SuperClock256x => 256,
        }
    }

    pub fn wire_frequency_hz(self, rate: SampleRateHz) -> Result<u64, WordClockError> {
        let base = u64::from(rate.as_u32());
        let mult = self.multiplier();
        base.checked_mul(mult)
            .ok_or(WordClockError::FrequencyOverflow {
                base_hz: rate.as_u32(),
                multiplier: mult,
            })
    }

    pub fn nominal_period_ps(self, rate: SampleRateHz) -> Result<u64, WordClockError> {
        let freq = self.wire_frequency_hz(rate)?;
        if freq == 0 {
            return Err(WordClockError::InvalidFrequency { hz: 0 });
        }
        Ok(1_000_000_000_000_u64 / freq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TerminationState {
    Unknown,
    UnderTerminatedHighZ,
    Nominal75Ohm,
    DoubleTerminatedLowZ,
    ShortOrOpenFault,
}

impl TerminationState {
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Nominal75Ohm)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unknown => "未知端接状态",
            Self::UnderTerminatedHighZ => "高阻欠端接（缺少 75 欧姆终端）",
            Self::Nominal75Ohm => "标称 75 欧姆正常端接",
            Self::DoubleTerminatedLowZ => "双端接低阻（约 37.5 欧姆）",
            Self::ShortOrOpenFault => "BNC 开路或短路故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminationThresholds {
    pub nominal_min_ohm: f64,
    pub nominal_max_ohm: f64,
    pub double_term_min_ohm: f64,
    pub double_term_max_ohm: f64,
    pub high_z_min_ohm: f64,
    pub open_fault_ohm: f64,
    pub short_fault_ohm: f64,
    pub hysteresis_ohm: f64,
    pub debounce_samples: u32,
}

impl Default for TerminationThresholds {
    fn default() -> Self {
        Self {
            nominal_min_ohm: 67.5,
            nominal_max_ohm: 82.5,
            double_term_min_ohm: 30.0,
            double_term_max_ohm: 45.0,
            high_z_min_ohm: 110.0,
            open_fault_ohm: 1_000.0,
            short_fault_ohm: 10.0,
            hysteresis_ohm: 2.5,
            debounce_samples: 4,
        }
    }
}

impl TerminationThresholds {
    pub fn validate(&self) -> Result<(), WordClockError> {
        if !self.nominal_min_ohm.is_finite()
            || !self.nominal_max_ohm.is_finite()
            || !self.double_term_min_ohm.is_finite()
            || !self.double_term_max_ohm.is_finite()
            || !self.high_z_min_ohm.is_finite()
            || !self.open_fault_ohm.is_finite()
            || !self.short_fault_ohm.is_finite()
            || !self.hysteresis_ohm.is_finite()
        {
            return Err(WordClockError::InvalidThreshold {
                reason: "端接阻抗阈值必须为有限数值".to_string(),
            });
        }
        if self.short_fault_ohm <= 0.0
            || self.short_fault_ohm >= self.double_term_min_ohm
            || self.double_term_min_ohm >= self.double_term_max_ohm
            || self.double_term_max_ohm >= self.nominal_min_ohm
            || self.nominal_min_ohm >= self.nominal_max_ohm
            || self.nominal_max_ohm >= self.high_z_min_ohm
            || self.high_z_min_ohm >= self.open_fault_ohm
        {
            return Err(WordClockError::InvalidThreshold {
                reason: "端接阻抗阈值区间必须严格递增且大于零".to_string(),
            });
        }
        if self.hysteresis_ohm < 0.0 || self.debounce_samples == 0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "端接滞回带宽不得为负且去抖计数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct BncTerminationDetector {
    thresholds: TerminationThresholds,
    state: TerminationState,
    pending_state: Option<TerminationState>,
    pending_count: u32,
    last_impedance_ohm: f64,
    transition_count: u64,
}

impl BncTerminationDetector {
    pub fn new(thresholds: TerminationThresholds) -> Result<Self, WordClockError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            state: TerminationState::Unknown,
            pending_state: None,
            pending_count: 0,
            last_impedance_ohm: 0.0,
            transition_count: 0,
        })
    }

    pub fn state(&self) -> TerminationState {
        self.state
    }

    pub fn last_impedance_ohm(&self) -> f64 {
        self.last_impedance_ohm
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn classify_raw(&self, impedance_ohm: f64) -> TerminationState {
        let t = &self.thresholds;
        let h = t.hysteresis_ohm;
        if self.state == TerminationState::Nominal75Ohm
            && impedance_ohm >= (t.nominal_min_ohm - h)
            && impedance_ohm <= (t.nominal_max_ohm + h)
        {
            return TerminationState::Nominal75Ohm;
        }
        if impedance_ohm <= t.short_fault_ohm || impedance_ohm >= t.open_fault_ohm {
            TerminationState::ShortOrOpenFault
        } else if impedance_ohm >= t.nominal_min_ohm && impedance_ohm <= t.nominal_max_ohm {
            TerminationState::Nominal75Ohm
        } else if impedance_ohm >= t.double_term_min_ohm && impedance_ohm <= t.double_term_max_ohm {
            TerminationState::DoubleTerminatedLowZ
        } else if impedance_ohm >= t.high_z_min_ohm {
            TerminationState::UnderTerminatedHighZ
        } else if impedance_ohm < t.nominal_min_ohm {
            TerminationState::DoubleTerminatedLowZ
        } else {
            TerminationState::UnderTerminatedHighZ
        }
    }

    pub fn observe(
        &mut self,
        impedance_ohm: f64,
    ) -> Result<Option<TerminationState>, WordClockError> {
        if !impedance_ohm.is_finite() || impedance_ohm < 0.0 {
            return Err(WordClockError::InvalidImpedance { impedance_ohm });
        }
        self.last_impedance_ohm = impedance_ohm;
        let candidate = self.classify_raw(impedance_ohm);
        if candidate == self.state {
            self.pending_state = None;
            self.pending_count = 0;
            return Ok(None);
        }
        if self.pending_state == Some(candidate) {
            self.pending_count = self.pending_count.saturating_add(1);
        } else {
            self.pending_state = Some(candidate);
            self.pending_count = 1;
        }
        if self.pending_count >= self.thresholds.debounce_samples {
            self.state = candidate;
            self.pending_state = None;
            self.pending_count = 0;
            self.transition_count = self.transition_count.saturating_add(1);
            return Ok(Some(candidate));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    DriftWarning,
    Holdover,
    Faulted,
}

impl PllLockState {
    pub fn is_stable_for_audio(self) -> bool {
        matches!(self, Self::Locked | Self::DriftWarning)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllLockThresholds {
    pub lock_acquire_ppm: f64,
    pub lock_release_ppm: f64,
    pub drift_warning_ppm: f64,
    pub unlock_fault_ppm: f64,
    pub max_phase_error_ns: f64,
    pub ema_alpha: f64,
    pub acquire_frames: u32,
    pub release_frames: u32,
}

impl Default for PllLockThresholds {
    fn default() -> Self {
        Self {
            lock_acquire_ppm: 5.0,
            lock_release_ppm: 12.0,
            drift_warning_ppm: 8.0,
            unlock_fault_ppm: 25.0,
            max_phase_error_ns: 250.0,
            ema_alpha: 0.25,
            acquire_frames: 8,
            release_frames: 4,
        }
    }
}

impl PllLockThresholds {
    pub fn validate(&self) -> Result<(), WordClockError> {
        if !self.lock_acquire_ppm.is_finite()
            || !self.lock_release_ppm.is_finite()
            || !self.drift_warning_ppm.is_finite()
            || !self.unlock_fault_ppm.is_finite()
            || !self.max_phase_error_ns.is_finite()
            || !self.ema_alpha.is_finite()
        {
            return Err(WordClockError::InvalidThreshold {
                reason: "PLL 锁相环阈值必须为有限数值".to_string(),
            });
        }
        if self.lock_acquire_ppm <= 0.0
            || self.drift_warning_ppm <= self.lock_acquire_ppm
            || self.lock_release_ppm <= self.drift_warning_ppm
            || self.unlock_fault_ppm <= self.lock_release_ppm
        {
            return Err(WordClockError::InvalidThreshold {
                reason: "PLL PPM 阈值必须满足 0 < 锁定 < 警告 < 失锁 < 故障".to_string(),
            });
        }
        if self.max_phase_error_ns <= 0.0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "最大相位误差阈值必须大于零".to_string(),
            });
        }
        if self.ema_alpha <= 0.0 || self.ema_alpha > 1.0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "EMA 平滑系数必须位于 (0, 1] 区间".to_string(),
            });
        }
        if self.acquire_frames == 0 || self.release_frames == 0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "锁定与失锁确认帧数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllSample {
    pub ppm_offset: f64,
    pub phase_error_ns: f64,
    pub signal_present: bool,
}

#[derive(Debug, Clone)]
pub struct PllDriftMonitor {
    thresholds: PllLockThresholds,
    state: PllLockState,
    smoothed_ppm: f64,
    peak_abs_ppm: f64,
    last_phase_error_ns: f64,
    good_streak: u32,
    bad_streak: u32,
    lock_transitions: u64,
}

impl PllDriftMonitor {
    pub fn new(thresholds: PllLockThresholds) -> Result<Self, WordClockError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            state: PllLockState::Unlocked,
            smoothed_ppm: 0.0,
            peak_abs_ppm: 0.0,
            last_phase_error_ns: 0.0,
            good_streak: 0,
            bad_streak: 0,
            lock_transitions: 0,
        })
    }

    pub fn state(&self) -> PllLockState {
        self.state
    }

    pub fn smoothed_ppm(&self) -> f64 {
        self.smoothed_ppm
    }

    pub fn peak_abs_ppm(&self) -> f64 {
        self.peak_abs_ppm
    }

    pub fn last_phase_error_ns(&self) -> f64 {
        self.last_phase_error_ns
    }

    pub fn lock_transitions(&self) -> u64 {
        self.lock_transitions
    }

    pub fn reset_peak(&mut self) {
        self.peak_abs_ppm = 0.0;
    }

    pub fn update(&mut self, sample: PllSample) -> Result<Option<PllLockState>, WordClockError> {
        if !sample.ppm_offset.is_finite() || !sample.phase_error_ns.is_finite() {
            return Err(WordClockError::InvalidPllSample {
                reason: "PLL 采样中的频偏或相位误差必须为有限数值".to_string(),
            });
        }
        let prev = self.state;
        self.last_phase_error_ns = sample.phase_error_ns;

        if !sample.signal_present {
            self.good_streak = 0;
            self.bad_streak = self.bad_streak.saturating_add(1);
            self.state = match self.state {
                PllLockState::Locked | PllLockState::DriftWarning => PllLockState::Holdover,
                PllLockState::Holdover if self.bad_streak >= self.thresholds.release_frames => {
                    PllLockState::Faulted
                }
                PllLockState::Acquiring => PllLockState::Unlocked,
                other => other,
            };
            if self.state != prev {
                self.lock_transitions = self.lock_transitions.saturating_add(1);
                return Ok(Some(self.state));
            }
            return Ok(None);
        }

        let alpha = self.thresholds.ema_alpha;
        self.smoothed_ppm = alpha * sample.ppm_offset + (1.0 - alpha) * self.smoothed_ppm;
        let abs_ppm = sample.ppm_offset.abs();
        let abs_smooth = self.smoothed_ppm.abs();
        let abs_phase = sample.phase_error_ns.abs();
        if abs_ppm > self.peak_abs_ppm {
            self.peak_abs_ppm = abs_ppm;
        }

        let t = &self.thresholds;
        let phase_ok = abs_phase <= t.max_phase_error_ns;

        if abs_ppm >= t.unlock_fault_ppm {
            self.good_streak = 0;
            self.bad_streak = self.bad_streak.saturating_add(1);
            if self.bad_streak >= t.release_frames {
                self.state = PllLockState::Faulted;
            } else {
                self.state = PllLockState::Holdover;
            }
        } else {
            match self.state {
                PllLockState::Unlocked | PllLockState::Faulted => {
                    self.bad_streak = 0;
                    if abs_ppm <= t.lock_acquire_ppm && phase_ok {
                        self.good_streak = 1;
                        self.state = PllLockState::Acquiring;
                    } else {
                        self.good_streak = 0;
                    }
                }
                PllLockState::Acquiring | PllLockState::Holdover => {
                    if abs_ppm <= t.lock_acquire_ppm && phase_ok {
                        self.bad_streak = 0;
                        self.good_streak = self.good_streak.saturating_add(1);
                        if self.good_streak >= t.acquire_frames {
                            self.state = PllLockState::Locked;
                        }
                    } else {
                        self.good_streak = 0;
                        self.bad_streak = self.bad_streak.saturating_add(1);
                        if self.bad_streak >= t.release_frames {
                            self.state = PllLockState::Unlocked;
                        }
                    }
                }
                PllLockState::Locked => {
                    if abs_smooth >= t.lock_release_ppm || !phase_ok {
                        self.good_streak = 0;
                        self.bad_streak = self.bad_streak.saturating_add(1);
                        if self.bad_streak >= t.release_frames {
                            self.state = PllLockState::Holdover;
                        } else {
                            self.state = PllLockState::DriftWarning;
                        }
                    } else if abs_smooth >= t.drift_warning_ppm {
                        self.bad_streak = 0;
                        self.state = PllLockState::DriftWarning;
                    } else {
                        self.bad_streak = 0;
                        self.good_streak = self.good_streak.saturating_add(1);
                    }
                }
                PllLockState::DriftWarning => {
                    if abs_smooth <= t.lock_acquire_ppm && phase_ok {
                        self.bad_streak = 0;
                        self.good_streak = self.good_streak.saturating_add(1);
                        if self.good_streak >= t.acquire_frames {
                            self.state = PllLockState::Locked;
                        }
                    } else if abs_smooth >= t.lock_release_ppm || !phase_ok {
                        self.good_streak = 0;
                        self.bad_streak = self.bad_streak.saturating_add(1);
                        if self.bad_streak >= t.release_frames {
                            self.state = PllLockState::Holdover;
                        }
                    }
                }
            }
        }

        if self.state != prev {
            self.lock_transitions = self.lock_transitions.saturating_add(1);
            return Ok(Some(self.state));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSource {
    ExternalWordClock,
    InternalCrystal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FailoverPolicy {
    ManualLock,
    AutoFallbackStayInternal,
    AutoFallbackAndRecover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadePhase {
    Idle,
    FadeOutExternal,
    HoldInternal,
    FadeInExternal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailoverConfig {
    pub policy: FailoverPolicy,
    pub fade_out_samples: u32,
    pub fade_in_samples: u32,
    pub recovery_cooldown_frames: u32,
    pub max_flap_count: u32,
}

impl Default for FailoverConfig {
    fn default() -> Self {
        Self {
            policy: FailoverPolicy::AutoFallbackAndRecover,
            fade_out_samples: 256,
            fade_in_samples: 512,
            recovery_cooldown_frames: 16,
            max_flap_count: 3,
        }
    }
}

impl FailoverConfig {
    pub fn validate(&self) -> Result<(), WordClockError> {
        if self.fade_out_samples == 0 || self.fade_in_samples == 0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "无爆音淡出与淡入采样数必须大于零".to_string(),
            });
        }
        if self.recovery_cooldown_frames == 0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "自动恢复冷却帧数必须大于零".to_string(),
            });
        }
        if self.max_flap_count == 0 {
            return Err(WordClockError::InvalidThreshold {
                reason: "防抖动熔断最大切换次数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockFaultFlag {
    TerminationAbnormal,
    PllDriftWarning,
    PllUnlockedOrHoldover,
    FlapCircuitBreakerTripped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockEventRecord {
    pub frame_index: u64,
    pub source: ClockSource,
    pub crossfade: CrossfadePhase,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockTelemetrySnapshot {
    pub frame_index: u64,
    pub sample_rate: SampleRateHz,
    pub rate_mode: WordClockRateMode,
    pub wire_frequency_hz: u64,
    pub active_source: ClockSource,
    pub crossfade_phase: CrossfadePhase,
    pub external_gain: f64,
    pub internal_gain: f64,
    pub termination_state: TerminationState,
    pub pll_state: PllLockState,
    pub smoothed_ppm: f64,
    pub peak_abs_ppm: f64,
    pub flap_count: u32,
    pub recovery_locked_out: bool,
    pub active_faults: BTreeSet<ClockFaultFlag>,
}

#[derive(Debug, Clone)]
pub struct WordClockController {
    sample_rate: SampleRateHz,
    rate_mode: WordClockRateMode,
    termination: BncTerminationDetector,
    pll: PllDriftMonitor,
    failover: FailoverConfig,
    active_source: ClockSource,
    crossfade: CrossfadePhase,
    fade_progress: u32,
    stable_recovery_frames: u32,
    flap_count: u32,
    recovery_locked_out: bool,
    frame_index: u64,
    active_faults: BTreeSet<ClockFaultFlag>,
    event_log: BTreeMap<u64, ClockEventRecord>,
}

impl WordClockController {
    pub fn new(
        sample_rate: SampleRateHz,
        rate_mode: WordClockRateMode,
        termination_thresholds: TerminationThresholds,
        pll_thresholds: PllLockThresholds,
        failover: FailoverConfig,
    ) -> Result<Self, WordClockError> {
        failover.validate()?;
        let termination = BncTerminationDetector::new(termination_thresholds)?;
        let pll = PllDriftMonitor::new(pll_thresholds)?;
        Ok(Self {
            sample_rate,
            rate_mode,
            termination,
            pll,
            failover,
            active_source: ClockSource::ExternalWordClock,
            crossfade: CrossfadePhase::Idle,
            fade_progress: 0,
            stable_recovery_frames: 0,
            flap_count: 0,
            recovery_locked_out: false,
            frame_index: 0,
            active_faults: BTreeSet::new(),
            event_log: BTreeMap::new(),
        })
    }

    pub fn active_source(&self) -> ClockSource {
        self.active_source
    }

    pub fn crossfade_phase(&self) -> CrossfadePhase {
        self.crossfade
    }

    pub fn active_faults(&self) -> &BTreeSet<ClockFaultFlag> {
        &self.active_faults
    }

    pub fn event_log(&self) -> &BTreeMap<u64, ClockEventRecord> {
        &self.event_log
    }

    pub fn gains(&self) -> (f64, f64) {
        match self.crossfade {
            CrossfadePhase::Idle => match self.active_source {
                ClockSource::ExternalWordClock => (1.0, 0.0),
                ClockSource::InternalCrystal => (0.0, 1.0),
            },
            CrossfadePhase::HoldInternal => (0.0, 1.0),
            CrossfadePhase::FadeOutExternal => {
                let ratio =
                    f64::from(self.fade_progress) / f64::from(self.failover.fade_out_samples);
                let clamped = ratio.clamp(0.0, 1.0);
                (1.0 - clamped, clamped)
            }
            CrossfadePhase::FadeInExternal => {
                let ratio =
                    f64::from(self.fade_progress) / f64::from(self.failover.fade_in_samples);
                let clamped = ratio.clamp(0.0, 1.0);
                (clamped, 1.0 - clamped)
            }
        }
    }

    pub fn advance_fade_samples(&mut self, samples: u32) {
        match self.crossfade {
            CrossfadePhase::FadeOutExternal => {
                self.fade_progress = self
                    .fade_progress
                    .saturating_add(samples)
                    .min(self.failover.fade_out_samples);
                if self.fade_progress >= self.failover.fade_out_samples {
                    self.active_source = ClockSource::InternalCrystal;
                    self.crossfade = CrossfadePhase::HoldInternal;
                    self.fade_progress = 0;
                    self.record_event("淡出完成，已平滑切换至内部晶振时钟");
                }
            }
            CrossfadePhase::FadeInExternal => {
                self.fade_progress = self
                    .fade_progress
                    .saturating_add(samples)
                    .min(self.failover.fade_in_samples);
                if self.fade_progress >= self.failover.fade_in_samples {
                    self.active_source = ClockSource::ExternalWordClock;
                    self.crossfade = CrossfadePhase::Idle;
                    self.fade_progress = 0;
                    self.record_event("淡入完成，已平滑恢复至外部字时钟");
                }
            }
            CrossfadePhase::Idle | CrossfadePhase::HoldInternal => {}
        }
    }

    pub fn step_frame(
        &mut self,
        impedance_ohm: f64,
        pll_sample: PllSample,
    ) -> Result<ClockTelemetrySnapshot, WordClockError> {
        self.frame_index = self.frame_index.saturating_add(1);
        let term_changed = self.termination.observe(impedance_ohm)?;
        let pll_changed = self.pll.update(pll_sample)?;

        if let Some(new_term) = term_changed {
            self.record_event(new_term.label_zh());
        }
        if let Some(new_pll) = pll_changed {
            let msg = match new_pll {
                PllLockState::Unlocked => "PLL 处于失锁状态",
                PllLockState::Acquiring => "PLL 正在捕抓外部字时钟相位",
                PllLockState::Locked => "PLL 已稳定锁定外部字时钟",
                PllLockState::DriftWarning => "PLL 频偏进入警告区间",
                PllLockState::Holdover => "PLL 进入保持模式",
                PllLockState::Faulted => "PLL 发生失锁故障",
            };
            self.record_event(msg);
        }

        self.refresh_fault_flags();
        let healthy_external =
            self.termination.state().is_usable() && self.pll.state() == PllLockState::Locked;
        let external_critical = matches!(
            self.termination.state(),
            TerminationState::ShortOrOpenFault
                | TerminationState::DoubleTerminatedLowZ
                | TerminationState::UnderTerminatedHighZ
        ) || matches!(
            self.pll.state(),
            PllLockState::Holdover | PllLockState::Faulted
        );

        if external_critical && self.failover.policy != FailoverPolicy::ManualLock {
            self.stable_recovery_frames = 0;
            if self.active_source == ClockSource::ExternalWordClock
                && self.crossfade == CrossfadePhase::Idle
            {
                self.crossfade = CrossfadePhase::FadeOutExternal;
                self.fade_progress = 0;
                self.flap_count = self.flap_count.saturating_add(1);
                if self.flap_count >= self.failover.max_flap_count {
                    self.recovery_locked_out = true;
                    self.active_faults
                        .insert(ClockFaultFlag::FlapCircuitBreakerTripped);
                    self.record_event("触发时钟抖动熔断，锁定内部晶振避免反复切换");
                } else {
                    self.record_event("检测到外部字时钟异常，启动无爆音淡出回落内部晶振");
                }
            } else if self.crossfade == CrossfadePhase::FadeInExternal {
                self.crossfade = CrossfadePhase::FadeOutExternal;
                self.fade_progress = 0;
                self.record_event("自动恢复期间再次异常，立即退回内部晶振淡出");
            }
        } else if healthy_external
            && self.failover.policy == FailoverPolicy::AutoFallbackAndRecover
            && !self.recovery_locked_out
            && self.active_source == ClockSource::InternalCrystal
            && self.crossfade == CrossfadePhase::HoldInternal
        {
            self.stable_recovery_frames = self.stable_recovery_frames.saturating_add(1);
            if self.stable_recovery_frames >= self.failover.recovery_cooldown_frames {
                self.crossfade = CrossfadePhase::FadeInExternal;
                self.fade_progress = 0;
                self.stable_recovery_frames = 0;
                self.record_event("外部字时钟冷却稳定完成，启动无爆音淡入恢复");
            }
        } else if !healthy_external {
            self.stable_recovery_frames = 0;
        }

        self.snapshot()
    }

    pub fn manual_reset_recovery_lockout(&mut self) {
        self.recovery_locked_out = false;
        self.flap_count = 0;
        self.stable_recovery_frames = 0;
        self.active_faults
            .remove(&ClockFaultFlag::FlapCircuitBreakerTripped);
        self.record_event("已手动解除抖动熔断，允许重新评估自动恢复");
    }

    pub fn snapshot(&self) -> Result<ClockTelemetrySnapshot, WordClockError> {
        let (external_gain, internal_gain) = self.gains();
        let wire_frequency_hz = self.rate_mode.wire_frequency_hz(self.sample_rate)?;
        Ok(ClockTelemetrySnapshot {
            frame_index: self.frame_index,
            sample_rate: self.sample_rate,
            rate_mode: self.rate_mode,
            wire_frequency_hz,
            active_source: self.active_source,
            crossfade_phase: self.crossfade,
            external_gain,
            internal_gain,
            termination_state: self.termination.state(),
            pll_state: self.pll.state(),
            smoothed_ppm: self.pll.smoothed_ppm(),
            peak_abs_ppm: self.pll.peak_abs_ppm(),
            flap_count: self.flap_count,
            recovery_locked_out: self.recovery_locked_out,
            active_faults: self.active_faults.clone(),
        })
    }

    fn refresh_fault_flags(&mut self) {
        if self.termination.state().is_usable()
            || self.termination.state() == TerminationState::Unknown
        {
            self.active_faults
                .remove(&ClockFaultFlag::TerminationAbnormal);
        } else {
            self.active_faults
                .insert(ClockFaultFlag::TerminationAbnormal);
        }

        match self.pll.state() {
            PllLockState::DriftWarning => {
                self.active_faults.insert(ClockFaultFlag::PllDriftWarning);
                self.active_faults
                    .remove(&ClockFaultFlag::PllUnlockedOrHoldover);
            }
            PllLockState::Holdover | PllLockState::Faulted | PllLockState::Unlocked => {
                self.active_faults
                    .insert(ClockFaultFlag::PllUnlockedOrHoldover);
                self.active_faults.remove(&ClockFaultFlag::PllDriftWarning);
            }
            PllLockState::Locked | PllLockState::Acquiring => {
                self.active_faults.remove(&ClockFaultFlag::PllDriftWarning);
                self.active_faults
                    .remove(&ClockFaultFlag::PllUnlockedOrHoldover);
            }
        }
    }

    fn record_event(&mut self, message_zh: &str) {
        let key = self
            .frame_index
            .saturating_mul(100)
            .saturating_add(u64::try_from(self.event_log.len()).unwrap_or(u64::MAX));
        self.event_log.insert(
            key,
            ClockEventRecord {
                frame_index: self.frame_index,
                source: self.active_source,
                crossfade: self.crossfade,
                message_zh: message_zh.to_string(),
            },
        );
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WordClockError {
    UnsupportedSampleRate { hz: u32 },
    FrequencyOverflow { base_hz: u32, multiplier: u64 },
    InvalidFrequency { hz: u64 },
    InvalidThreshold { reason: String },
    InvalidImpedance { impedance_ohm: f64 },
    InvalidPllSample { reason: String },
}

impl fmt::Display for WordClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { hz } => {
                write!(f, "不支持的字时钟采样率：{} Hz", hz)
            }
            Self::FrequencyOverflow {
                base_hz,
                multiplier,
            } => {
                write!(
                    f,
                    "字时钟倍频计算溢出：基准 {} Hz × {}",
                    base_hz, multiplier
                )
            }
            Self::InvalidFrequency { hz } => {
                write!(f, "无效的字时钟频率：{} Hz", hz)
            }
            Self::InvalidThreshold { reason } => {
                write!(f, "字时钟阈值配置非法：{}", reason)
            }
            Self::InvalidImpedance { impedance_ohm } => {
                write!(f, "无效的 BNC 端接阻抗读数：{} 欧姆", impedance_ohm)
            }
            Self::InvalidPllSample { reason } => {
                write!(f, "无效的 PLL 采样数据：{}", reason)
            }
        }
    }
}

impl core::error::Error for WordClockError {}

#[cfg(test)]
mod tests;
