use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_TIME_SIG_VALUE: u8 = 32;
const MAX_NEGATIVE_BARS: u32 = 16;
const MAX_COUNT_IN_BARS: u32 = 8;
const MAX_TAKE_LANES: u32 = 64;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportRecordPhase {
    Stopped,
    CountIn,
    PreRoll,
    Recording,
    PunchOutFade,
    PostRoll,
    CycleWrap,
}

impl TransportRecordPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::CountIn => "预备拍",
            Self::PreRoll => "预卷",
            Self::Recording => "插录中",
            Self::PunchOutFade => "切出淡化",
            Self::PostRoll => "后卷",
            Self::CycleWrap => "循环回绕",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PunchSpecError {
    InvalidSampleRate,
    InvalidTempo,
    InvalidTimeSignature,
    InvalidPunchRange,
    NegativePunchPosition,
    InvalidCrossfadeWindow,
    InvalidCycleRange,
    InvalidStateTransition {
        from: TransportRecordPhase,
        to: TransportRecordPhase,
    },
    NegativeBarFloorExceeded,
    InvalidCountInBars,
    InvalidMonitorSwitchLatency,
    TakeLaneLimitExceeded,
    NonMonotonicCursor,
}

impl fmt::Display for PunchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于 0"),
            Self::InvalidTempo => write!(f, "速度必须为位于合理范围内的有限正数"),
            Self::InvalidTimeSignature => write!(f, "拍号分子与分母必须有效且分母为 2 的幂"),
            Self::InvalidPunchRange => write!(f, "插录切出点必须严格大于切入点"),
            Self::NegativePunchPosition => write!(f, "插录采样位置不能为负数"),
            Self::InvalidCrossfadeWindow => write!(f, "交叉淡化窗口长度超过插录区间或可用缓冲"),
            Self::InvalidCycleRange => write!(f, "循环结束点必须严格大于起始点"),
            Self::InvalidStateTransition { from, to } => write!(
                f,
                "非法的录音状态转移：从「{}」到「{}」",
                from.label_zh(),
                to.label_zh()
            ),
            Self::NegativeBarFloorExceeded => write!(f, "负小节边界超出允许上限"),
            Self::InvalidCountInBars => write!(f, "预备拍小节数超出允许上限"),
            Self::InvalidMonitorSwitchLatency => write!(f, "监听切换提前量超出预卷可用范围"),
            Self::TakeLaneLimitExceeded => write!(f, "循环插录录音轨数量超过上限"),
            Self::NonMonotonicCursor => write!(f, "传输游标位置必须单调递增"),
        }
    }
}

impl Error for PunchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, PunchSpecError> {
        let valid_num = numerator >= 1 && numerator <= MAX_TIME_SIG_VALUE;
        let valid_den =
            denominator >= 1 && denominator <= MAX_TIME_SIG_VALUE && denominator.is_power_of_two();
        if !valid_num || !valid_den {
            return Err(PunchSpecError::InvalidTimeSignature);
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn samples_per_beat(self, sample_rate: u32, bpm: f64) -> Result<u64, PunchSpecError> {
        if sample_rate == 0 {
            return Err(PunchSpecError::InvalidSampleRate);
        }
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(PunchSpecError::InvalidTempo);
        }
        let quarter_seconds = 60.0 / bpm;
        let beat_scale = 4.0 / f64::from(self.denominator);
        let beat_samples = (quarter_seconds * beat_scale * f64::from(sample_rate)).round();
        if !beat_samples.is_finite() || beat_samples < 1.0 {
            return Err(PunchSpecError::InvalidTempo);
        }
        Ok(beat_samples as u64)
    }

    pub fn samples_per_bar(self, sample_rate: u32, bpm: f64) -> Result<u64, PunchSpecError> {
        let beat = self.samples_per_beat(sample_rate, bpm)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(PunchSpecError::InvalidTempo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreRollConfig {
    pub pre_roll_bars: u32,
    pub post_roll_bars: u32,
    pub count_in_bars: u32,
    pub count_in_enabled: bool,
    pub min_negative_bars: u32,
    pub clamp_to_song_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreRollWindow {
    pub anchor_start_sample: u64,
    pub anchor_end_sample: u64,
    pub effective_start_sample: i64,
    pub effective_end_sample: i64,
    pub count_in_start_sample: i64,
    pub count_in_duration_samples: u64,
    pub clamped_at_song_start: bool,
    pub clamped_at_negative_floor: bool,
}

pub fn compute_preroll_window(
    anchor_start: u64,
    anchor_end: u64,
    sample_rate: u32,
    bpm: f64,
    sig: TimeSignature,
    config: &PreRollConfig,
) -> Result<PreRollWindow, PunchSpecError> {
    if anchor_end <= anchor_start {
        return Err(PunchSpecError::InvalidPunchRange);
    }
    if config.min_negative_bars > MAX_NEGATIVE_BARS {
        return Err(PunchSpecError::NegativeBarFloorExceeded);
    }
    if config.count_in_bars > MAX_COUNT_IN_BARS {
        return Err(PunchSpecError::InvalidCountInBars);
    }
    let bar_samples = sig.samples_per_bar(sample_rate, bpm)?;
    let pre_samples = bar_samples.saturating_mul(u64::from(config.pre_roll_bars));
    let post_samples = bar_samples.saturating_mul(u64::from(config.post_roll_bars));
    let count_in_duration_samples = if config.count_in_enabled {
        bar_samples.saturating_mul(u64::from(config.count_in_bars))
    } else {
        0
    };

    let anchor_start_i64 =
        i64::try_from(anchor_start).map_err(|_| PunchSpecError::NegativePunchPosition)?;
    let anchor_end_i64 =
        i64::try_from(anchor_end).map_err(|_| PunchSpecError::NegativePunchPosition)?;
    let pre_i64 = i64::try_from(pre_samples).map_err(|_| PunchSpecError::NegativePunchPosition)?;
    let post_i64 =
        i64::try_from(post_samples).map_err(|_| PunchSpecError::NegativePunchPosition)?;
    let count_in_i64 = i64::try_from(count_in_duration_samples)
        .map_err(|_| PunchSpecError::NegativePunchPosition)?;

    let raw_start = anchor_start_i64.saturating_sub(pre_i64);
    let mut clamped_at_song_start = false;
    let mut clamped_at_negative_floor = false;

    let effective_start_sample = if config.clamp_to_song_start {
        if raw_start < 0 {
            clamped_at_song_start = true;
            0
        } else {
            raw_start
        }
    } else {
        let floor_samples = bar_samples.saturating_mul(u64::from(config.min_negative_bars));
        let floor_i64 =
            -i64::try_from(floor_samples).map_err(|_| PunchSpecError::NegativeBarFloorExceeded)?;
        if raw_start < floor_i64 {
            clamped_at_negative_floor = true;
            floor_i64
        } else {
            raw_start
        }
    };

    let raw_count_in_start = effective_start_sample.saturating_sub(count_in_i64);
    let count_in_start_sample = if config.clamp_to_song_start {
        if raw_count_in_start < 0 {
            clamped_at_song_start = true;
            0
        } else {
            raw_count_in_start
        }
    } else {
        let floor_samples = bar_samples.saturating_mul(u64::from(config.min_negative_bars));
        let floor_i64 =
            -i64::try_from(floor_samples).map_err(|_| PunchSpecError::NegativeBarFloorExceeded)?;
        if raw_count_in_start < floor_i64 {
            clamped_at_negative_floor = true;
            floor_i64
        } else {
            raw_count_in_start
        }
    };

    let effective_end_sample = anchor_end_i64.saturating_add(post_i64);

    Ok(PreRollWindow {
        anchor_start_sample: anchor_start,
        anchor_end_sample: anchor_end,
        effective_start_sample,
        effective_end_sample,
        count_in_start_sample,
        count_in_duration_samples,
        clamped_at_song_start,
        clamped_at_negative_floor,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeDirection {
    In,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub start_sample: u64,
    pub end_sample: u64,
    pub direction: FadeDirection,
}

impl CrossfadeWindow {
    pub fn duration_samples(self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn contains(self, sample: u64) -> bool {
        sample >= self.start_sample && sample < self.end_sample
    }

    pub fn incoming_gain(self, sample: u64) -> f64 {
        let duration = self.duration_samples();
        if duration == 0 {
            return match self.direction {
                FadeDirection::In => {
                    if sample >= self.start_sample {
                        1.0
                    } else {
                        0.0
                    }
                }
                FadeDirection::Out => {
                    if sample < self.start_sample {
                        1.0
                    } else {
                        0.0
                    }
                }
            };
        }
        if sample < self.start_sample {
            return match self.direction {
                FadeDirection::In => 0.0,
                FadeDirection::Out => 1.0,
            };
        }
        if sample >= self.end_sample {
            return match self.direction {
                FadeDirection::In => 1.0,
                FadeDirection::Out => 0.0,
            };
        }
        let progress = (sample - self.start_sample) as f64 / duration as f64;
        let angle = progress * FRAC_PI_2;
        match self.direction {
            FadeDirection::In => angle.sin(),
            FadeDirection::Out => angle.cos(),
        }
    }

    pub fn existing_gain(self, sample: u64) -> f64 {
        let incoming = self.incoming_gain(sample);
        (1.0 - incoming * incoming).max(0.0).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoPunchConfig {
    pub enabled: bool,
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub crossfade_in_samples: u64,
    pub crossfade_out_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchTriggerPlan {
    pub enabled: bool,
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub crossfade_in: CrossfadeWindow,
    pub crossfade_out: CrossfadeWindow,
    pub record_duration_samples: u64,
    pub pre_fade_arm_sample: u64,
    pub post_fade_release_sample: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchSampleDecision {
    pub is_recording: bool,
    pub in_crossfade: bool,
    pub incoming_gain: f64,
    pub existing_gain: f64,
}

pub fn validate_trigger_plan(
    config: &AutoPunchConfig,
    available_before_in: u64,
    available_after_out: u64,
) -> Result<PunchTriggerPlan, PunchSpecError> {
    if config.punch_out_sample <= config.punch_in_sample {
        return Err(PunchSpecError::InvalidPunchRange);
    }
    let duration = config.punch_out_sample - config.punch_in_sample;
    if config.crossfade_in_samples > available_before_in
        || config.crossfade_out_samples > available_after_out
    {
        return Err(PunchSpecError::InvalidCrossfadeWindow);
    }
    if config.crossfade_in_samples > duration || config.crossfade_out_samples > duration {
        return Err(PunchSpecError::InvalidCrossfadeWindow);
    }
    if config
        .crossfade_in_samples
        .saturating_add(config.crossfade_out_samples)
        > duration
    {
        return Err(PunchSpecError::InvalidCrossfadeWindow);
    }
    let pre_fade_arm_sample = config
        .punch_in_sample
        .checked_sub(config.crossfade_in_samples)
        .ok_or(PunchSpecError::NegativePunchPosition)?;
    let post_fade_release_sample = config
        .punch_out_sample
        .checked_add(config.crossfade_out_samples)
        .ok_or(PunchSpecError::InvalidCrossfadeWindow)?;

    let crossfade_in = CrossfadeWindow {
        start_sample: pre_fade_arm_sample,
        end_sample: config.punch_in_sample,
        direction: FadeDirection::In,
    };
    let crossfade_out = CrossfadeWindow {
        start_sample: config.punch_out_sample,
        end_sample: post_fade_release_sample,
        direction: FadeDirection::Out,
    };

    Ok(PunchTriggerPlan {
        enabled: config.enabled,
        punch_in_sample: config.punch_in_sample,
        punch_out_sample: config.punch_out_sample,
        crossfade_in,
        crossfade_out,
        record_duration_samples: duration,
        pre_fade_arm_sample,
        post_fade_release_sample,
    })
}

pub fn evaluate_punch_sample(plan: &PunchTriggerPlan, sample: u64) -> PunchSampleDecision {
    if !plan.enabled {
        return PunchSampleDecision {
            is_recording: false,
            in_crossfade: false,
            incoming_gain: 0.0,
            existing_gain: 1.0,
        };
    }
    if plan.crossfade_in.contains(sample) {
        let incoming = plan.crossfade_in.incoming_gain(sample);
        let existing = plan.crossfade_in.existing_gain(sample);
        return PunchSampleDecision {
            is_recording: true,
            in_crossfade: true,
            incoming_gain: incoming,
            existing_gain: existing,
        };
    }
    if sample >= plan.punch_in_sample && sample < plan.punch_out_sample {
        return PunchSampleDecision {
            is_recording: true,
            in_crossfade: false,
            incoming_gain: 1.0,
            existing_gain: 0.0,
        };
    }
    if plan.crossfade_out.contains(sample) {
        let incoming = plan.crossfade_out.incoming_gain(sample);
        let existing = plan.crossfade_out.existing_gain(sample);
        return PunchSampleDecision {
            is_recording: true,
            in_crossfade: true,
            incoming_gain: incoming,
            existing_gain: existing,
        };
    }
    PunchSampleDecision {
        is_recording: false,
        in_crossfade: false,
        incoming_gain: 0.0,
        existing_gain: 1.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitoringMode {
    Off,
    Input,
    AutoTape,
    AutoPunch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorState {
    PlaybackOnly,
    LiveInput,
    CrossfadeToInput,
    CrossfadeToPlayback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorSwitchValidation {
    pub mode: MonitoringMode,
    pub switch_to_input_sample: Option<u64>,
    pub switch_to_playback_sample: Option<u64>,
    pub lead_samples: u64,
    pub within_preroll_budget: bool,
}

impl MonitorSwitchValidation {
    pub fn state_at(
        self,
        sample: u64,
        is_transport_stopped: bool,
        is_record_armed: bool,
        punch_plan: &PunchTriggerPlan,
    ) -> MonitorState {
        if !is_record_armed {
            return MonitorState::PlaybackOnly;
        }
        match self.mode {
            MonitoringMode::Off => MonitorState::PlaybackOnly,
            MonitoringMode::Input => MonitorState::LiveInput,
            MonitoringMode::AutoTape => {
                if is_transport_stopped {
                    return MonitorState::LiveInput;
                }
                if let (Some(on_at), Some(off_at)) =
                    (self.switch_to_input_sample, self.switch_to_playback_sample)
                {
                    if sample >= on_at && sample < punch_plan.punch_in_sample {
                        return MonitorState::CrossfadeToInput;
                    }
                    if sample >= punch_plan.punch_in_sample && sample < punch_plan.punch_out_sample
                    {
                        return MonitorState::LiveInput;
                    }
                    if sample >= punch_plan.punch_out_sample && sample < off_at {
                        return MonitorState::CrossfadeToPlayback;
                    }
                }
                MonitorState::PlaybackOnly
            }
            MonitoringMode::AutoPunch => {
                if !punch_plan.enabled {
                    return MonitorState::PlaybackOnly;
                }
                if punch_plan.crossfade_in.contains(sample) {
                    return MonitorState::CrossfadeToInput;
                }
                if sample >= punch_plan.punch_in_sample && sample < punch_plan.punch_out_sample {
                    return MonitorState::LiveInput;
                }
                if punch_plan.crossfade_out.contains(sample) {
                    return MonitorState::CrossfadeToPlayback;
                }
                MonitorState::PlaybackOnly
            }
        }
    }
}

pub fn validate_monitor_switch(
    mode: MonitoringMode,
    punch_plan: &PunchTriggerPlan,
    preroll_start_sample: i64,
    lead_samples: u64,
) -> Result<MonitorSwitchValidation, PunchSpecError> {
    let punch_in_i64 = i64::try_from(punch_plan.punch_in_sample)
        .map_err(|_| PunchSpecError::NegativePunchPosition)?;
    let available_preroll = if punch_in_i64 >= preroll_start_sample {
        (punch_in_i64 - preroll_start_sample) as u64
    } else {
        0
    };
    if matches!(mode, MonitoringMode::AutoTape | MonitoringMode::AutoPunch)
        && lead_samples > available_preroll
    {
        return Err(PunchSpecError::InvalidMonitorSwitchLatency);
    }

    let (switch_to_input_sample, switch_to_playback_sample) = match mode {
        MonitoringMode::Off | MonitoringMode::Input => (None, None),
        MonitoringMode::AutoTape => {
            let on_at = punch_plan.pre_fade_arm_sample.saturating_sub(lead_samples);
            let off_at = punch_plan.post_fade_release_sample;
            (Some(on_at), Some(off_at))
        }
        MonitoringMode::AutoPunch => (
            Some(punch_plan.pre_fade_arm_sample),
            Some(punch_plan.post_fade_release_sample),
        ),
    };

    Ok(MonitorSwitchValidation {
        mode,
        switch_to_input_sample,
        switch_to_playback_sample,
        lead_samples,
        within_preroll_budget: lead_samples <= available_preroll,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleMode {
    Disabled,
    StackedTakes,
    Overdub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleConfig {
    pub mode: CycleMode,
    pub loop_start_sample: u64,
    pub loop_end_sample: u64,
    pub max_takes: u32,
}

impl CycleConfig {
    pub fn validate(self) -> Result<(), PunchSpecError> {
        if self.mode == CycleMode::Disabled {
            return Ok(());
        }
        if self.loop_end_sample <= self.loop_start_sample {
            return Err(PunchSpecError::InvalidCycleRange);
        }
        if self.max_takes == 0 || self.max_takes > MAX_TAKE_LANES {
            return Err(PunchSpecError::TakeLaneLimitExceeded);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeLaneRecord {
    pub take_index: u32,
    pub cycle_index: u32,
    pub start_sample: u64,
    pub end_sample: u64,
    pub committed: bool,
    pub overdub_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PunchEvent {
    EnteredCountIn {
        start_sample: i64,
        duration_samples: u64,
    },
    EnteredPreRoll {
        start_sample: i64,
    },
    MonitorSwitched {
        to: MonitorState,
        at_sample: u64,
    },
    PunchInTriggered {
        at_sample: u64,
    },
    PunchOutTriggered {
        at_sample: u64,
    },
    EnteredPostRoll {
        at_sample: u64,
    },
    TakeCommitted {
        take_index: u32,
        cycle_index: u32,
        start_sample: u64,
        end_sample: u64,
    },
    CycleWrapped {
        next_cycle_index: u32,
        wrapped_to_sample: u64,
    },
    TransportStopped {
        at_sample: i64,
    },
}

pub fn can_transition(from: TransportRecordPhase, to: TransportRecordPhase) -> bool {
    matches!(
        (from, to),
        (TransportRecordPhase::Stopped, TransportRecordPhase::CountIn)
            | (TransportRecordPhase::Stopped, TransportRecordPhase::PreRoll)
            | (
                TransportRecordPhase::Stopped,
                TransportRecordPhase::Recording
            )
            | (TransportRecordPhase::CountIn, TransportRecordPhase::PreRoll)
            | (
                TransportRecordPhase::CountIn,
                TransportRecordPhase::Recording
            )
            | (TransportRecordPhase::CountIn, TransportRecordPhase::Stopped)
            | (
                TransportRecordPhase::PreRoll,
                TransportRecordPhase::Recording
            )
            | (TransportRecordPhase::PreRoll, TransportRecordPhase::Stopped)
            | (
                TransportRecordPhase::Recording,
                TransportRecordPhase::PunchOutFade
            )
            | (
                TransportRecordPhase::Recording,
                TransportRecordPhase::PostRoll
            )
            | (
                TransportRecordPhase::Recording,
                TransportRecordPhase::CycleWrap
            )
            | (
                TransportRecordPhase::Recording,
                TransportRecordPhase::Stopped
            )
            | (
                TransportRecordPhase::PunchOutFade,
                TransportRecordPhase::PostRoll
            )
            | (
                TransportRecordPhase::PunchOutFade,
                TransportRecordPhase::CycleWrap
            )
            | (
                TransportRecordPhase::PunchOutFade,
                TransportRecordPhase::Stopped
            )
            | (
                TransportRecordPhase::PostRoll,
                TransportRecordPhase::Stopped
            )
            | (
                TransportRecordPhase::PostRoll,
                TransportRecordPhase::CycleWrap
            )
            | (
                TransportRecordPhase::CycleWrap,
                TransportRecordPhase::Recording
            )
            | (
                TransportRecordPhase::CycleWrap,
                TransportRecordPhase::Stopped
            )
    )
}

#[derive(Debug, Clone)]
pub struct PunchStateMachine {
    phase: TransportRecordPhase,
    preroll: PreRollWindow,
    punch_plan: PunchTriggerPlan,
    cycle: CycleConfig,
    monitor: MonitorSwitchValidation,
    last_cursor_sample: Option<i64>,
    current_cycle_index: u32,
    active_take_start: Option<u64>,
    takes: Vec<TakeLaneRecord>,
    events: Vec<PunchEvent>,
    current_monitor_state: MonitorState,
}

impl PunchStateMachine {
    pub fn new(
        preroll: PreRollWindow,
        punch_plan: PunchTriggerPlan,
        cycle: CycleConfig,
        monitor: MonitorSwitchValidation,
    ) -> Result<Self, PunchSpecError> {
        cycle.validate()?;
        Ok(Self {
            phase: TransportRecordPhase::Stopped,
            preroll,
            punch_plan,
            cycle,
            monitor,
            last_cursor_sample: None,
            current_cycle_index: 0,
            active_take_start: None,
            takes: Vec::new(),
            events: Vec::new(),
            current_monitor_state: MonitorState::PlaybackOnly,
        })
    }

    pub fn phase(&self) -> TransportRecordPhase {
        self.phase
    }

    pub fn takes(&self) -> &[TakeLaneRecord] {
        &self.takes
    }

    pub fn events(&self) -> &[PunchEvent] {
        &self.events
    }

    pub fn current_cycle_index(&self) -> u32 {
        self.current_cycle_index
    }

    pub fn current_monitor_state(&self) -> MonitorState {
        self.current_monitor_state
    }

    fn transition_to(&mut self, next: TransportRecordPhase) -> Result<(), PunchSpecError> {
        if !can_transition(self.phase, next) {
            return Err(PunchSpecError::InvalidStateTransition {
                from: self.phase,
                to: next,
            });
        }
        self.phase = next;
        Ok(())
    }

    fn emit_monitor_change(
        &mut self,
        cursor_u64: u64,
        is_stopped: bool,
        batch: &mut Vec<PunchEvent>,
    ) {
        let next = self
            .monitor
            .state_at(cursor_u64, is_stopped, true, &self.punch_plan);
        if next != self.current_monitor_state {
            self.current_monitor_state = next;
            let event = PunchEvent::MonitorSwitched {
                to: next,
                at_sample: cursor_u64,
            };
            self.events.push(event);
            batch.push(event);
        }
    }

    pub fn start_recording(&mut self) -> Result<Vec<PunchEvent>, PunchSpecError> {
        let mut batch = Vec::new();
        self.last_cursor_sample = None;
        if self.preroll.count_in_duration_samples > 0 {
            self.transition_to(TransportRecordPhase::CountIn)?;
            let ev = PunchEvent::EnteredCountIn {
                start_sample: self.preroll.count_in_start_sample,
                duration_samples: self.preroll.count_in_duration_samples,
            };
            self.events.push(ev);
            batch.push(ev);
            self.last_cursor_sample = Some(self.preroll.count_in_start_sample);
        } else if self.preroll.effective_start_sample < self.punch_plan.punch_in_sample as i64 {
            self.transition_to(TransportRecordPhase::PreRoll)?;
            let ev = PunchEvent::EnteredPreRoll {
                start_sample: self.preroll.effective_start_sample,
            };
            self.events.push(ev);
            batch.push(ev);
            self.last_cursor_sample = Some(self.preroll.effective_start_sample);
        } else {
            self.transition_to(TransportRecordPhase::Recording)?;
            let at = self.punch_plan.punch_in_sample;
            self.active_take_start = Some(at);
            self.emit_monitor_change(at, false, &mut batch);
            let ev = PunchEvent::PunchInTriggered { at_sample: at };
            self.events.push(ev);
            batch.push(ev);
            self.last_cursor_sample = Some(at as i64);
        }
        Ok(batch)
    }

    pub fn advance_to(&mut self, cursor_sample: i64) -> Result<Vec<PunchEvent>, PunchSpecError> {
        if self.phase == TransportRecordPhase::Stopped {
            return Err(PunchSpecError::InvalidStateTransition {
                from: self.phase,
                to: TransportRecordPhase::Recording,
            });
        }
        if let Some(prev) = self.last_cursor_sample
            && cursor_sample < prev
        {
            return Err(PunchSpecError::NonMonotonicCursor);
        }
        self.last_cursor_sample = Some(cursor_sample);

        let mut batch = Vec::new();
        let cursor_u64 = cursor_sample.max(0) as u64;
        let punch_in_i64 = self.punch_plan.punch_in_sample as i64;
        let punch_out_i64 = self.punch_plan.punch_out_sample as i64;
        let post_release_i64 = self.punch_plan.post_fade_release_sample as i64;

        if self.phase == TransportRecordPhase::CountIn
            && cursor_sample >= self.preroll.effective_start_sample
        {
            self.transition_to(TransportRecordPhase::PreRoll)?;
            let ev = PunchEvent::EnteredPreRoll {
                start_sample: self.preroll.effective_start_sample,
            };
            self.events.push(ev);
            batch.push(ev);
        }

        if self.phase == TransportRecordPhase::PreRoll {
            self.emit_monitor_change(cursor_u64, false, &mut batch);
            if cursor_sample >= punch_in_i64 {
                self.transition_to(TransportRecordPhase::Recording)?;
                self.active_take_start = Some(self.punch_plan.punch_in_sample);
                self.emit_monitor_change(self.punch_plan.punch_in_sample, false, &mut batch);
                let ev = PunchEvent::PunchInTriggered {
                    at_sample: self.punch_plan.punch_in_sample,
                };
                self.events.push(ev);
                batch.push(ev);
            }
        }

        if self.phase == TransportRecordPhase::Recording && cursor_sample >= punch_out_i64 {
            let take_end = self.punch_plan.punch_out_sample;
            self.commit_take(take_end, &mut batch)?;
            if self.punch_plan.crossfade_out.duration_samples() > 0 {
                self.transition_to(TransportRecordPhase::PunchOutFade)?;
                self.emit_monitor_change(take_end, false, &mut batch);
                let ev = PunchEvent::PunchOutTriggered {
                    at_sample: take_end,
                };
                self.events.push(ev);
                batch.push(ev);
            } else {
                let ev = PunchEvent::PunchOutTriggered {
                    at_sample: take_end,
                };
                self.events.push(ev);
                batch.push(ev);
                self.handle_post_punch_out(cursor_sample, &mut batch)?;
            }
        }

        if self.phase == TransportRecordPhase::PunchOutFade && cursor_sample >= post_release_i64 {
            self.handle_post_punch_out(cursor_sample, &mut batch)?;
        }

        if self.phase == TransportRecordPhase::PostRoll {
            self.emit_monitor_change(cursor_u64, false, &mut batch);
            if self.cycle.mode != CycleMode::Disabled && cursor_u64 >= self.cycle.loop_end_sample {
                self.wrap_cycle(&mut batch)?;
            } else if cursor_sample >= self.preroll.effective_end_sample {
                self.transition_to(TransportRecordPhase::Stopped)?;
                let ev = PunchEvent::TransportStopped {
                    at_sample: cursor_sample,
                };
                self.events.push(ev);
                batch.push(ev);
            }
        }

        Ok(batch)
    }

    fn commit_take(
        &mut self,
        end_sample: u64,
        batch: &mut Vec<PunchEvent>,
    ) -> Result<(), PunchSpecError> {
        let start_sample = self
            .active_take_start
            .take()
            .unwrap_or(self.punch_plan.punch_in_sample);
        if self.takes.len() as u32 >= self.cycle.max_takes && self.cycle.mode != CycleMode::Disabled
        {
            return Err(PunchSpecError::TakeLaneLimitExceeded);
        }
        let take_index = self.takes.len() as u32;
        let rec = TakeLaneRecord {
            take_index,
            cycle_index: self.current_cycle_index,
            start_sample,
            end_sample,
            committed: true,
            overdub_mode: self.cycle.mode == CycleMode::Overdub,
        };
        self.takes.push(rec);
        let ev = PunchEvent::TakeCommitted {
            take_index,
            cycle_index: self.current_cycle_index,
            start_sample,
            end_sample,
        };
        self.events.push(ev);
        batch.push(ev);
        Ok(())
    }

    fn handle_post_punch_out(
        &mut self,
        cursor_sample: i64,
        batch: &mut Vec<PunchEvent>,
    ) -> Result<(), PunchSpecError> {
        let cursor_u64 = cursor_sample.max(0) as u64;
        if self.cycle.mode != CycleMode::Disabled && cursor_u64 >= self.cycle.loop_end_sample {
            self.wrap_cycle(batch)?;
            return Ok(());
        }
        self.transition_to(TransportRecordPhase::PostRoll)?;
        let ev = PunchEvent::EnteredPostRoll {
            at_sample: cursor_u64,
        };
        self.events.push(ev);
        batch.push(ev);
        self.emit_monitor_change(cursor_u64, false, batch);
        if cursor_sample >= self.preroll.effective_end_sample {
            self.transition_to(TransportRecordPhase::Stopped)?;
            let stop_ev = PunchEvent::TransportStopped {
                at_sample: cursor_sample,
            };
            self.events.push(stop_ev);
            batch.push(stop_ev);
        }
        Ok(())
    }

    fn wrap_cycle(&mut self, batch: &mut Vec<PunchEvent>) -> Result<(), PunchSpecError> {
        if self.takes.len() as u32 >= self.cycle.max_takes {
            return Err(PunchSpecError::TakeLaneLimitExceeded);
        }
        self.transition_to(TransportRecordPhase::CycleWrap)?;
        self.current_cycle_index = self.current_cycle_index.saturating_add(1);
        let wrapped = self.cycle.loop_start_sample;
        let wrap_ev = PunchEvent::CycleWrapped {
            next_cycle_index: self.current_cycle_index,
            wrapped_to_sample: wrapped,
        };
        self.events.push(wrap_ev);
        batch.push(wrap_ev);

        self.transition_to(TransportRecordPhase::Recording)?;
        self.active_take_start = Some(wrapped);
        self.last_cursor_sample = Some(wrapped as i64);
        self.emit_monitor_change(wrapped, false, batch);
        let in_ev = PunchEvent::PunchInTriggered { at_sample: wrapped };
        self.events.push(in_ev);
        batch.push(in_ev);
        Ok(())
    }

    pub fn stop(&mut self, at_sample: i64) -> Result<Vec<PunchEvent>, PunchSpecError> {
        let mut batch = Vec::new();
        if self.phase == TransportRecordPhase::Stopped {
            return Ok(batch);
        }
        if let Some(start) = self.active_take_start {
            let end_u64 = at_sample.max(start as i64) as u64;
            if end_u64 > start {
                self.commit_take(end_u64, &mut batch)?;
            } else {
                self.active_take_start = None;
            }
        }
        self.transition_to(TransportRecordPhase::Stopped)?;
        self.emit_monitor_change(at_sample.max(0) as u64, true, &mut batch);
        let ev = PunchEvent::TransportStopped { at_sample };
        self.events.push(ev);
        batch.push(ev);
        Ok(batch)
    }
}

#[cfg(test)]
mod tests;
