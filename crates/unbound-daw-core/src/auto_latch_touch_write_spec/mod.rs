use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_TOUCH_RETURN_MS: f64 = 150.0;
const MAX_TOUCH_RETURN_MS: f64 = 10_000.0;
const DEFAULT_TRIM_GLIDE_MS: f64 = 30.0;
const MAX_TRIM_GLIDE_MS: f64 = 2_000.0;
const DEFAULT_CURVE_TENSION: f64 = 2.0;
const MIN_CURVE_TENSION: f64 = 0.25;
const MAX_CURVE_TENSION: f64 = 8.0;
const DEFAULT_VALUE_MIN: f64 = 0.0;
const DEFAULT_VALUE_MAX: f64 = 1.0;
const DEFAULT_TRIM_MIN: f64 = -1.0;
const DEFAULT_TRIM_MAX: f64 = 1.0;
const DEFAULT_VALUE_CHANGE_EPSILON: f64 = 1e-6;
const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;
const MAX_PASS_EVENTS: usize = 16_384;
const MAX_SPEC_LANES: usize = 256;
const MS_PER_SECOND: f64 = 1_000.0;

pub fn max_spec_lanes() -> usize {
    MAX_SPEC_LANES
}

pub fn default_touch_return_ms() -> f64 {
    DEFAULT_TOUCH_RETURN_MS
}

pub fn default_sample_rate_hz() -> f64 {
    DEFAULT_SAMPLE_RATE_HZ
}

pub fn max_pass_events() -> usize {
    MAX_PASS_EVENTS
}

pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else if fallback.is_finite() {
        fallback
    } else {
        0.0
    }
}

pub fn flush_subnormal(value: f64, fallback: f64) -> f64 {
    let clean = sanitize_finite(value, fallback);
    if clean.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        clean
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

impl AutomationMode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Touch => "touch",
            Self::Latch => "latch",
            Self::Write => "write",
            Self::Trim => "trim",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Read => "读取",
            Self::Touch => "轻触",
            Self::Latch => "锁定",
            Self::Write => "覆写",
            Self::Trim => "微调",
        }
    }

    pub fn is_write_capable(&self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn requires_touch_to_write(&self) -> bool {
        matches!(self, Self::Touch | Self::Latch | Self::Trim)
    }

    pub fn auto_downgrade_after_stop(&self, policy: WriteStopPolicy) -> Self {
        match (self, policy) {
            (Self::Write, WriteStopPolicy::DowngradeWriteToTouch) => Self::Touch,
            (Self::Write, WriteStopPolicy::DowngradeWriteToLatch) => Self::Latch,
            (_, WriteStopPolicy::RevertAllToRead) => Self::Read,
            (other, _) => *other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteActivityState {
    PlaybackReading,
    ArmedWaiting,
    TouchWriting,
    LatchWriting,
    WriteOverwriting,
    ReturningToPlayback,
    TrimReading,
    TrimWriting,
}

impl WriteActivityState {
    pub fn is_writing(&self) -> bool {
        matches!(
            self,
            Self::TouchWriting | Self::LatchWriting | Self::WriteOverwriting | Self::TrimWriting
        )
    }

    pub fn is_returning(&self) -> bool {
        matches!(self, Self::ReturningToPlayback)
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::PlaybackReading => "回放读取",
            Self::ArmedWaiting => "待命等待",
            Self::TouchWriting => "轻触写入",
            Self::LatchWriting => "锁定写入",
            Self::WriteOverwriting => "连续覆写",
            Self::ReturningToPlayback => "平滑回落",
            Self::TrimReading => "微调读取",
            Self::TrimWriting => "微调写入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReturnCurve {
    Linear,
    EqualPower,
    Exponential { tension: f64 },
    SCurve,
}

impl ReturnCurve {
    pub fn validate(&self) -> Result<(), SpecError> {
        match self {
            Self::Exponential { tension } => {
                if !tension.is_finite()
                    || *tension < MIN_CURVE_TENSION
                    || *tension > MAX_CURVE_TENSION
                {
                    Err(SpecError::InvalidCurveTension)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        }
    }

    pub fn shape(&self, progress: f64) -> f64 {
        let t = sanitize_finite(progress, 0.0).clamp(0.0, 1.0);
        let raw = match self {
            Self::Linear => t,
            Self::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::Exponential { tension } => {
                let k = sanitize_finite(*tension, DEFAULT_CURVE_TENSION)
                    .clamp(MIN_CURVE_TENSION, MAX_CURVE_TENSION);
                t.powf(k)
            }
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        };
        flush_subnormal(raw.clamp(0.0, 1.0), 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStopPolicy {
    StayInMode,
    DowngradeWriteToTouch,
    DowngradeWriteToLatch,
    RevertAllToRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimCommitPolicy {
    KeepOffset,
    BakeToLaneAndReset,
    DiscardOnStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportEvent {
    Play,
    Stop,
    LoopWrap,
    Seek,
    PunchOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    NoChange,
    EnterWrite,
    EnterTouchWrite,
    EnterLatchWrite,
    EnterTrimWrite,
    BeginReturn,
    FinishReturn,
    CommitPass,
    ModeChanged,
    SafeDowngrade,
    CancelReturnResumeWrite,
    PunchOutCommit,
    SeekReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSampleRate,
    InvalidReturnDuration,
    InvalidTrimRange,
    InvalidValueRange,
    InvalidCurveTension,
    InvalidGlideDuration,
    InvalidPassLimit,
    NonFiniteInput,
    InvalidSampleFrame,
    TooManyLanes,
    DuplicateLaneId,
    LaneNotFound,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在合法范围内",
            Self::InvalidReturnDuration => "回落平滑时长必须为有限非负数且不超过上限",
            Self::InvalidTrimRange => "微调偏移范围无效，下限不得大于上限且必须为有限实数",
            Self::InvalidValueRange => "参数值域无效，最小值必须严格小于最大值且均为有限实数",
            Self::InvalidCurveTension => "回落曲线张力必须为有限实数且在合法范围内",
            Self::InvalidGlideDuration => "微调过渡时长必须为有限非负数且不超过上限",
            Self::InvalidPassLimit => "单次写入事务的采样点上限必须大于零且不超过规格上限",
            Self::NonFiniteInput => "输入控制值必须为有限实数",
            Self::InvalidSampleFrame => "采样帧时间戳不能小于当前已推进帧",
            Self::TooManyLanes => "自动化通道数量已超过规格上限",
            Self::DuplicateLaneId => "自动化通道标识已存在，禁止重复注册",
            Self::LaneNotFound => "未找到指定的自动化通道",
        };
        f.write_str(message)
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationModeConfig {
    pub sample_rate_hz: f64,
    pub touch_return_ms: f64,
    pub return_curve: ReturnCurve,
    pub write_stop_policy: WriteStopPolicy,
    pub trim_commit_policy: TrimCommitPolicy,
    pub value_min: f64,
    pub value_max: f64,
    pub trim_min: f64,
    pub trim_max: f64,
    pub trim_glide_ms: f64,
    pub value_change_epsilon: f64,
    pub max_pass_events: usize,
}

impl AutomationModeConfig {
    pub fn default_config() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            touch_return_ms: DEFAULT_TOUCH_RETURN_MS,
            return_curve: ReturnCurve::SCurve,
            write_stop_policy: WriteStopPolicy::DowngradeWriteToLatch,
            trim_commit_policy: TrimCommitPolicy::KeepOffset,
            value_min: DEFAULT_VALUE_MIN,
            value_max: DEFAULT_VALUE_MAX,
            trim_min: DEFAULT_TRIM_MIN,
            trim_max: DEFAULT_TRIM_MAX,
            trim_glide_ms: DEFAULT_TRIM_GLIDE_MS,
            value_change_epsilon: DEFAULT_VALUE_CHANGE_EPSILON,
            max_pass_events: MAX_PASS_EVENTS,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpecError::InvalidSampleRate);
        }
        if !self.touch_return_ms.is_finite()
            || self.touch_return_ms < 0.0
            || self.touch_return_ms > MAX_TOUCH_RETURN_MS
        {
            return Err(SpecError::InvalidReturnDuration);
        }
        if !self.trim_glide_ms.is_finite()
            || self.trim_glide_ms < 0.0
            || self.trim_glide_ms > MAX_TRIM_GLIDE_MS
        {
            return Err(SpecError::InvalidGlideDuration);
        }
        self.return_curve.validate()?;
        if !self.value_min.is_finite()
            || !self.value_max.is_finite()
            || self.value_min >= self.value_max
        {
            return Err(SpecError::InvalidValueRange);
        }
        if !self.trim_min.is_finite() || !self.trim_max.is_finite() || self.trim_min > self.trim_max
        {
            return Err(SpecError::InvalidTrimRange);
        }
        if !self.value_change_epsilon.is_finite() || self.value_change_epsilon < 0.0 {
            return Err(SpecError::NonFiniteInput);
        }
        if self.max_pass_events == 0 || self.max_pass_events > MAX_PASS_EVENTS {
            return Err(SpecError::InvalidPassLimit);
        }
        Ok(())
    }

    pub fn return_duration_frames(&self) -> u64 {
        let frames = (self.touch_return_ms / MS_PER_SECOND) * self.sample_rate_hz;
        sanitize_finite(frames, 0.0).max(0.0).round() as u64
    }

    pub fn trim_glide_frames(&self) -> u64 {
        let frames = (self.trim_glide_ms / MS_PER_SECOND) * self.sample_rate_hz;
        sanitize_finite(frames, 0.0).max(0.0).round() as u64
    }

    pub fn clamp_value(&self, value: f64) -> f64 {
        let fallback = self.value_min;
        flush_subnormal(
            sanitize_finite(value, fallback).clamp(self.value_min, self.value_max),
            fallback,
        )
    }

    pub fn clamp_trim(&self, offset: f64) -> f64 {
        flush_subnormal(
            sanitize_finite(offset, 0.0).clamp(self.trim_min, self.trim_max),
            0.0,
        )
    }

    pub fn normalize_value(&self, value: f64) -> f64 {
        let span = self.value_max - self.value_min;
        if span <= 0.0 || !span.is_finite() {
            return 0.0;
        }
        let clamped = self.clamp_value(value);
        ((clamped - self.value_min) / span).clamp(0.0, 1.0)
    }

    pub fn denormalize_value(&self, normalized: f64) -> f64 {
        let t = sanitize_finite(normalized, 0.0).clamp(0.0, 1.0);
        let value = self.value_min + (self.value_max - self.value_min) * t;
        self.clamp_value(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordedPoint {
    pub frame: u64,
    pub value: f64,
    pub is_touch_edge: bool,
    pub is_trim_delta: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPass {
    pub pass_id: u64,
    pub lane_id: u64,
    pub mode_at_start: AutomationMode,
    pub start_frame: u64,
    pub end_frame: u64,
    pub points: Vec<RecordedPoint>,
    pub dropped_events: u64,
}

impl AutomationPass {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionOutcome {
    pub previous_state: WriteActivityState,
    pub next_state: WriteActivityState,
    pub kind: TransitionKind,
    pub output_value: f64,
    pub committed_pass: Option<AutomationPass>,
    pub mode_after: AutomationMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnSmoother {
    active: bool,
    start_frame: u64,
    duration_frames: u64,
    start_value: f64,
    target_value: f64,
    curve: ReturnCurve,
}

impl ReturnSmoother {
    pub fn idle() -> Self {
        Self {
            active: false,
            start_frame: 0,
            duration_frames: 0,
            start_value: 0.0,
            target_value: 0.0,
            curve: ReturnCurve::SCurve,
        }
    }

    pub fn begin(
        &mut self,
        start_frame: u64,
        duration_frames: u64,
        start_value: f64,
        target_value: f64,
        curve: ReturnCurve,
    ) {
        self.start_frame = start_frame;
        self.duration_frames = duration_frames;
        self.start_value = sanitize_finite(start_value, 0.0);
        self.target_value = sanitize_finite(target_value, self.start_value);
        self.curve = curve;
        self.active = duration_frames > 0;
    }

    pub fn cancel(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn progress_at(&self, frame: u64) -> f64 {
        if !self.active || self.duration_frames == 0 {
            return 1.0;
        }
        let elapsed = frame.saturating_sub(self.start_frame);
        if elapsed >= self.duration_frames {
            1.0
        } else {
            (elapsed as f64) / (self.duration_frames as f64)
        }
    }

    pub fn evaluate_at(&mut self, frame: u64, live_target_value: f64) -> (f64, bool) {
        let target = sanitize_finite(live_target_value, self.target_value);
        self.target_value = target;
        if !self.active || self.duration_frames == 0 {
            self.active = false;
            return (flush_subnormal(target, 0.0), true);
        }
        let raw_progress = self.progress_at(frame);
        let shaped = self.curve.shape(raw_progress);
        let interpolated = self.start_value + (target - self.start_value) * shaped;
        let finished = raw_progress >= 1.0;
        if finished {
            self.active = false;
            (flush_subnormal(target, 0.0), true)
        } else {
            (flush_subnormal(interpolated, target), false)
        }
    }
}

#[derive(Debug, Clone)]
pub struct AutomationLaneFsm {
    lane_id: u64,
    config: AutomationModeConfig,
    mode: AutomationMode,
    state: WriteActivityState,
    transport_playing: bool,
    touched: bool,
    current_frame: u64,
    last_manual_value: f64,
    last_output_value: f64,
    trim_offset: f64,
    return_smoother: ReturnSmoother,
    active_pass: Option<AutomationPass>,
    next_pass_id: u64,
    total_committed_passes: u64,
    total_dropped_events: u64,
}

impl AutomationLaneFsm {
    pub fn new(
        lane_id: u64,
        config: AutomationModeConfig,
        initial_mode: AutomationMode,
        initial_value: f64,
    ) -> Result<Self, SpecError> {
        config.validate()?;
        if !initial_value.is_finite() {
            return Err(SpecError::NonFiniteInput);
        }
        let clamped = config.clamp_value(initial_value);
        let state = Self::idle_state_for_mode(initial_mode);
        Ok(Self {
            lane_id,
            config,
            mode: initial_mode,
            state,
            transport_playing: false,
            touched: false,
            current_frame: 0,
            last_manual_value: clamped,
            last_output_value: clamped,
            trim_offset: 0.0,
            return_smoother: ReturnSmoother::idle(),
            active_pass: None,
            next_pass_id: 1,
            total_committed_passes: 0,
            total_dropped_events: 0,
        })
    }

    fn idle_state_for_mode(mode: AutomationMode) -> WriteActivityState {
        match mode {
            AutomationMode::Read => WriteActivityState::PlaybackReading,
            AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Write => {
                WriteActivityState::ArmedWaiting
            }
            AutomationMode::Trim => WriteActivityState::TrimReading,
        }
    }

    pub fn lane_id(&self) -> u64 {
        self.lane_id
    }

    pub fn mode(&self) -> AutomationMode {
        self.mode
    }

    pub fn state(&self) -> WriteActivityState {
        self.state
    }

    pub fn is_touched(&self) -> bool {
        self.touched
    }

    pub fn is_playing(&self) -> bool {
        self.transport_playing
    }

    pub fn trim_offset(&self) -> f64 {
        self.trim_offset
    }

    pub fn last_output_value(&self) -> f64 {
        self.last_output_value
    }

    pub fn last_manual_value(&self) -> f64 {
        self.last_manual_value
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn return_smoother_active(&self) -> bool {
        self.return_smoother.is_active()
    }

    pub fn has_active_pass(&self) -> bool {
        self.active_pass.is_some()
    }

    pub fn total_committed_passes(&self) -> u64 {
        self.total_committed_passes
    }

    pub fn total_dropped_events(&self) -> u64 {
        self.total_dropped_events
    }

    pub fn config(&self) -> &AutomationModeConfig {
        &self.config
    }

    pub fn reset_trim_offset(&mut self) {
        self.trim_offset = 0.0;
    }

    pub fn discard_active_pass(&mut self) -> bool {
        self.active_pass.take().is_some()
    }

    pub fn commit_active_pass(&mut self, frame: u64) -> Option<AutomationPass> {
        let mut pass = self.active_pass.take()?;
        pass.end_frame = pass.end_frame.max(frame);
        self.total_committed_passes = self.total_committed_passes.saturating_add(1);
        Some(pass)
    }

    fn ensure_pass_started(&mut self, frame: u64) {
        if self.active_pass.is_none() {
            let pass_id = self.next_pass_id;
            self.next_pass_id = self.next_pass_id.saturating_add(1);
            self.active_pass = Some(AutomationPass {
                pass_id,
                lane_id: self.lane_id,
                mode_at_start: self.mode,
                start_frame: frame,
                end_frame: frame,
                points: Vec::new(),
                dropped_events: 0,
            });
        }
    }

    fn record_point(&mut self, frame: u64, value: f64, is_touch_edge: bool, is_trim_delta: bool) {
        self.ensure_pass_started(frame);
        if let Some(pass) = self.active_pass.as_mut() {
            pass.end_frame = pass.end_frame.max(frame);
            if pass.points.len() >= self.config.max_pass_events {
                pass.dropped_events = pass.dropped_events.saturating_add(1);
                self.total_dropped_events = self.total_dropped_events.saturating_add(1);
            } else {
                pass.points.push(RecordedPoint {
                    frame,
                    value,
                    is_touch_edge,
                    is_trim_delta,
                });
            }
        }
    }

    fn advance_frame(&mut self, frame: u64) -> Result<(), SpecError> {
        if frame < self.current_frame {
            return Err(SpecError::InvalidSampleFrame);
        }
        self.current_frame = frame;
        Ok(())
    }

    fn effective_trim_output(&self, lane_playback_value: f64) -> f64 {
        self.config
            .clamp_value(lane_playback_value + self.trim_offset)
    }

    pub fn set_mode(
        &mut self,
        new_mode: AutomationMode,
        frame: u64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        self.advance_frame(frame)?;
        let prev = self.state;
        let playback = self.config.clamp_value(lane_playback_value);
        if new_mode == self.mode {
            return Ok(TransitionOutcome {
                previous_state: prev,
                next_state: self.state,
                kind: TransitionKind::NoChange,
                output_value: self.last_output_value,
                committed_pass: None,
                mode_after: self.mode,
            });
        }

        let committed_pass = self.commit_active_pass(frame);
        self.return_smoother.cancel();
        self.mode = new_mode;

        let (next_state, output_value) = if self.transport_playing {
            match new_mode {
                AutomationMode::Read => (WriteActivityState::PlaybackReading, playback),
                AutomationMode::Write => {
                    self.record_point(frame, self.last_manual_value, true, false);
                    (WriteActivityState::WriteOverwriting, self.last_manual_value)
                }
                AutomationMode::Touch => {
                    if self.touched {
                        self.record_point(frame, self.last_manual_value, true, false);
                        (WriteActivityState::TouchWriting, self.last_manual_value)
                    } else {
                        (WriteActivityState::ArmedWaiting, playback)
                    }
                }
                AutomationMode::Latch => {
                    if self.touched {
                        self.record_point(frame, self.last_manual_value, true, false);
                        (WriteActivityState::LatchWriting, self.last_manual_value)
                    } else {
                        (WriteActivityState::ArmedWaiting, playback)
                    }
                }
                AutomationMode::Trim => {
                    let trimmed = self.effective_trim_output(playback);
                    if self.touched {
                        self.record_point(frame, self.trim_offset, true, true);
                        (WriteActivityState::TrimWriting, trimmed)
                    } else {
                        (WriteActivityState::TrimReading, trimmed)
                    }
                }
            }
        } else {
            let out = if matches!(new_mode, AutomationMode::Trim) {
                self.effective_trim_output(playback)
            } else {
                playback
            };
            (Self::idle_state_for_mode(new_mode), out)
        };

        self.state = next_state;
        self.last_output_value = output_value;
        Ok(TransitionOutcome {
            previous_state: prev,
            next_state,
            kind: TransitionKind::ModeChanged,
            output_value,
            committed_pass,
            mode_after: self.mode,
        })
    }

    pub fn on_transport(
        &mut self,
        event: TransportEvent,
        frame: u64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        let playback = self.config.clamp_value(lane_playback_value);
        let prev = self.state;
        match event {
            TransportEvent::Play => {
                self.advance_frame(frame)?;
                self.transport_playing = true;
                self.return_smoother.cancel();
                let (next_state, kind, output_value) = match self.mode {
                    AutomationMode::Read => (
                        WriteActivityState::PlaybackReading,
                        TransitionKind::NoChange,
                        playback,
                    ),
                    AutomationMode::Write => {
                        self.record_point(frame, self.last_manual_value, true, false);
                        (
                            WriteActivityState::WriteOverwriting,
                            TransitionKind::EnterWrite,
                            self.last_manual_value,
                        )
                    }
                    AutomationMode::Touch => {
                        if self.touched {
                            self.record_point(frame, self.last_manual_value, true, false);
                            (
                                WriteActivityState::TouchWriting,
                                TransitionKind::EnterTouchWrite,
                                self.last_manual_value,
                            )
                        } else {
                            (
                                WriteActivityState::ArmedWaiting,
                                TransitionKind::NoChange,
                                playback,
                            )
                        }
                    }
                    AutomationMode::Latch => {
                        if self.touched {
                            self.record_point(frame, self.last_manual_value, true, false);
                            (
                                WriteActivityState::LatchWriting,
                                TransitionKind::EnterLatchWrite,
                                self.last_manual_value,
                            )
                        } else {
                            (
                                WriteActivityState::ArmedWaiting,
                                TransitionKind::NoChange,
                                playback,
                            )
                        }
                    }
                    AutomationMode::Trim => {
                        let trimmed = self.effective_trim_output(playback);
                        if self.touched {
                            self.record_point(frame, self.trim_offset, true, true);
                            (
                                WriteActivityState::TrimWriting,
                                TransitionKind::EnterTrimWrite,
                                trimmed,
                            )
                        } else {
                            (
                                WriteActivityState::TrimReading,
                                TransitionKind::NoChange,
                                trimmed,
                            )
                        }
                    }
                };
                self.state = next_state;
                self.last_output_value = output_value;
                Ok(TransitionOutcome {
                    previous_state: prev,
                    next_state,
                    kind,
                    output_value,
                    committed_pass: None,
                    mode_after: self.mode,
                })
            }
            TransportEvent::Stop => {
                self.advance_frame(frame)?;
                self.transport_playing = false;
                self.return_smoother.cancel();
                let committed_pass = self.commit_active_pass(frame);
                if matches!(self.mode, AutomationMode::Trim) {
                    match self.config.trim_commit_policy {
                        TrimCommitPolicy::KeepOffset => {}
                        TrimCommitPolicy::BakeToLaneAndReset | TrimCommitPolicy::DiscardOnStop => {
                            self.trim_offset = 0.0;
                        }
                    }
                }
                let downgraded = self
                    .mode
                    .auto_downgrade_after_stop(self.config.write_stop_policy);
                let kind = if downgraded != self.mode {
                    TransitionKind::SafeDowngrade
                } else if committed_pass.is_some() {
                    TransitionKind::CommitPass
                } else {
                    TransitionKind::NoChange
                };
                self.mode = downgraded;
                let next_state = Self::idle_state_for_mode(self.mode);
                let output_value = if matches!(self.mode, AutomationMode::Trim) {
                    self.effective_trim_output(playback)
                } else {
                    playback
                };
                self.state = next_state;
                self.last_output_value = output_value;
                Ok(TransitionOutcome {
                    previous_state: prev,
                    next_state,
                    kind,
                    output_value,
                    committed_pass,
                    mode_after: self.mode,
                })
            }
            TransportEvent::LoopWrap => {
                self.current_frame = frame;
                self.return_smoother.cancel();
                let committed_pass = self.commit_active_pass(frame);
                let next_state = if self.transport_playing {
                    match self.mode {
                        AutomationMode::Write => {
                            self.record_point(frame, self.last_manual_value, true, false);
                            WriteActivityState::WriteOverwriting
                        }
                        AutomationMode::Touch if self.touched => {
                            self.record_point(frame, self.last_manual_value, true, false);
                            WriteActivityState::TouchWriting
                        }
                        AutomationMode::Latch if self.state == WriteActivityState::LatchWriting => {
                            self.record_point(frame, self.last_manual_value, true, false);
                            WriteActivityState::LatchWriting
                        }
                        AutomationMode::Trim if self.touched => {
                            self.record_point(frame, self.trim_offset, true, true);
                            WriteActivityState::TrimWriting
                        }
                        other => Self::idle_state_for_mode(other),
                    }
                } else {
                    Self::idle_state_for_mode(self.mode)
                };
                let kind = if committed_pass.is_some() {
                    TransitionKind::CommitPass
                } else {
                    TransitionKind::SeekReset
                };
                let output_value = match next_state {
                    WriteActivityState::WriteOverwriting
                    | WriteActivityState::TouchWriting
                    | WriteActivityState::LatchWriting => self.last_manual_value,
                    WriteActivityState::TrimWriting | WriteActivityState::TrimReading => {
                        self.effective_trim_output(playback)
                    }
                    _ => playback,
                };
                self.state = next_state;
                self.last_output_value = output_value;
                Ok(TransitionOutcome {
                    previous_state: prev,
                    next_state,
                    kind,
                    output_value,
                    committed_pass,
                    mode_after: self.mode,
                })
            }
            TransportEvent::Seek => {
                self.current_frame = frame;
                self.return_smoother.cancel();
                let committed_pass = self.commit_active_pass(frame);
                let next_state = Self::idle_state_for_mode(self.mode);
                let output_value = if matches!(self.mode, AutomationMode::Trim) {
                    self.effective_trim_output(playback)
                } else {
                    playback
                };
                self.state = next_state;
                self.last_output_value = output_value;
                Ok(TransitionOutcome {
                    previous_state: prev,
                    next_state,
                    kind: TransitionKind::SeekReset,
                    output_value,
                    committed_pass,
                    mode_after: self.mode,
                })
            }
            TransportEvent::PunchOut => {
                self.advance_frame(frame)?;
                self.return_smoother.cancel();
                let committed_pass = self.commit_active_pass(frame);
                let next_state = Self::idle_state_for_mode(self.mode);
                let output_value = if matches!(self.mode, AutomationMode::Trim) {
                    self.effective_trim_output(playback)
                } else {
                    playback
                };
                self.state = next_state;
                self.last_output_value = output_value;
                Ok(TransitionOutcome {
                    previous_state: prev,
                    next_state,
                    kind: TransitionKind::PunchOutCommit,
                    output_value,
                    committed_pass,
                    mode_after: self.mode,
                })
            }
        }
    }

    pub fn on_touch_down(
        &mut self,
        frame: u64,
        manual_value: f64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        self.advance_frame(frame)?;
        let clean_manual = self.config.clamp_value(manual_value);
        let playback = self.config.clamp_value(lane_playback_value);
        let prev = self.state;
        self.touched = true;
        self.last_manual_value = clean_manual;

        if !self.transport_playing {
            let output_value = if matches!(self.mode, AutomationMode::Trim) {
                self.effective_trim_output(playback)
            } else {
                clean_manual
            };
            self.last_output_value = output_value;
            return Ok(TransitionOutcome {
                previous_state: prev,
                next_state: self.state,
                kind: TransitionKind::NoChange,
                output_value,
                committed_pass: None,
                mode_after: self.mode,
            });
        }

        let was_returning = self.return_smoother.is_active();
        if was_returning {
            self.return_smoother.cancel();
        }

        let (next_state, kind, output_value) = match self.mode {
            AutomationMode::Read => (
                WriteActivityState::PlaybackReading,
                TransitionKind::NoChange,
                playback,
            ),
            AutomationMode::Touch => {
                self.record_point(frame, clean_manual, true, false);
                let transition = if was_returning {
                    TransitionKind::CancelReturnResumeWrite
                } else {
                    TransitionKind::EnterTouchWrite
                };
                (WriteActivityState::TouchWriting, transition, clean_manual)
            }
            AutomationMode::Latch => {
                self.record_point(frame, clean_manual, true, false);
                (
                    WriteActivityState::LatchWriting,
                    TransitionKind::EnterLatchWrite,
                    clean_manual,
                )
            }
            AutomationMode::Write => {
                self.record_point(frame, clean_manual, true, false);
                (
                    WriteActivityState::WriteOverwriting,
                    TransitionKind::EnterWrite,
                    clean_manual,
                )
            }
            AutomationMode::Trim => {
                self.trim_offset = self.config.clamp_trim(clean_manual - playback);
                let trimmed = self.effective_trim_output(playback);
                self.record_point(frame, self.trim_offset, true, true);
                (
                    WriteActivityState::TrimWriting,
                    TransitionKind::EnterTrimWrite,
                    trimmed,
                )
            }
        };
        self.state = next_state;
        self.last_output_value = output_value;
        Ok(TransitionOutcome {
            previous_state: prev,
            next_state,
            kind,
            output_value,
            committed_pass: None,
            mode_after: self.mode,
        })
    }

    pub fn on_value_input(
        &mut self,
        frame: u64,
        manual_value: f64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        self.advance_frame(frame)?;
        let clean_manual = self.config.clamp_value(manual_value);
        let playback = self.config.clamp_value(lane_playback_value);
        let prev = self.state;
        let delta = (clean_manual - self.last_manual_value).abs();
        self.last_manual_value = clean_manual;

        if !self.transport_playing {
            let output_value = if matches!(self.mode, AutomationMode::Trim) {
                self.effective_trim_output(playback)
            } else {
                clean_manual
            };
            self.last_output_value = output_value;
            return Ok(TransitionOutcome {
                previous_state: prev,
                next_state: self.state,
                kind: TransitionKind::NoChange,
                output_value,
                committed_pass: None,
                mode_after: self.mode,
            });
        }

        let changed = delta > self.config.value_change_epsilon;
        let (next_state, kind, output_value) = match self.mode {
            AutomationMode::Read => (
                WriteActivityState::PlaybackReading,
                TransitionKind::NoChange,
                playback,
            ),
            AutomationMode::Touch => {
                if self.state == WriteActivityState::TouchWriting
                    || self.state == WriteActivityState::ReturningToPlayback
                {
                    if self.touched {
                        self.return_smoother.cancel();
                        self.record_point(frame, clean_manual, false, false);
                        (
                            WriteActivityState::TouchWriting,
                            TransitionKind::NoChange,
                            clean_manual,
                        )
                    } else if changed {
                        self.return_smoother.cancel();
                        self.record_point(frame, clean_manual, true, false);
                        (
                            WriteActivityState::TouchWriting,
                            TransitionKind::CancelReturnResumeWrite,
                            clean_manual,
                        )
                    } else {
                        let (smoothed, done) = self.return_smoother.evaluate_at(frame, playback);
                        if done {
                            (
                                WriteActivityState::ArmedWaiting,
                                TransitionKind::FinishReturn,
                                smoothed,
                            )
                        } else {
                            (
                                WriteActivityState::ReturningToPlayback,
                                TransitionKind::NoChange,
                                smoothed,
                            )
                        }
                    }
                } else if self.touched || changed {
                    self.record_point(frame, clean_manual, true, false);
                    (
                        WriteActivityState::TouchWriting,
                        TransitionKind::EnterTouchWrite,
                        clean_manual,
                    )
                } else {
                    (
                        WriteActivityState::ArmedWaiting,
                        TransitionKind::NoChange,
                        playback,
                    )
                }
            }
            AutomationMode::Latch => {
                if self.state == WriteActivityState::LatchWriting || self.touched || changed {
                    let kind = if self.state == WriteActivityState::LatchWriting {
                        TransitionKind::NoChange
                    } else {
                        TransitionKind::EnterLatchWrite
                    };
                    self.record_point(frame, clean_manual, kind != TransitionKind::NoChange, false);
                    (WriteActivityState::LatchWriting, kind, clean_manual)
                } else {
                    (
                        WriteActivityState::ArmedWaiting,
                        TransitionKind::NoChange,
                        playback,
                    )
                }
            }
            AutomationMode::Write => {
                self.record_point(frame, clean_manual, false, false);
                (
                    WriteActivityState::WriteOverwriting,
                    TransitionKind::NoChange,
                    clean_manual,
                )
            }
            AutomationMode::Trim => {
                if self.touched || changed {
                    self.trim_offset = self.config.clamp_trim(clean_manual - playback);
                    let trimmed = self.effective_trim_output(playback);
                    let kind = if self.state == WriteActivityState::TrimWriting {
                        TransitionKind::NoChange
                    } else {
                        TransitionKind::EnterTrimWrite
                    };
                    self.record_point(
                        frame,
                        self.trim_offset,
                        kind != TransitionKind::NoChange,
                        true,
                    );
                    (WriteActivityState::TrimWriting, kind, trimmed)
                } else {
                    let trimmed = self.effective_trim_output(playback);
                    (
                        WriteActivityState::TrimReading,
                        TransitionKind::NoChange,
                        trimmed,
                    )
                }
            }
        };

        self.state = next_state;
        self.last_output_value = output_value;
        Ok(TransitionOutcome {
            previous_state: prev,
            next_state,
            kind,
            output_value,
            committed_pass: None,
            mode_after: self.mode,
        })
    }

    pub fn on_touch_up(
        &mut self,
        frame: u64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        self.advance_frame(frame)?;
        let playback = self.config.clamp_value(lane_playback_value);
        let prev = self.state;
        self.touched = false;

        if !self.transport_playing {
            let output_value = if matches!(self.mode, AutomationMode::Trim) {
                self.effective_trim_output(playback)
            } else {
                playback
            };
            self.last_output_value = output_value;
            return Ok(TransitionOutcome {
                previous_state: prev,
                next_state: self.state,
                kind: TransitionKind::NoChange,
                output_value,
                committed_pass: None,
                mode_after: self.mode,
            });
        }

        let (next_state, kind, output_value, committed_pass) = match self.mode {
            AutomationMode::Touch if self.state == WriteActivityState::TouchWriting => {
                let dur = self.config.return_duration_frames();
                if dur == 0 {
                    let pass = self.commit_active_pass(frame);
                    (
                        WriteActivityState::ArmedWaiting,
                        TransitionKind::FinishReturn,
                        playback,
                        pass,
                    )
                } else {
                    self.return_smoother.begin(
                        frame,
                        dur,
                        self.last_manual_value,
                        playback,
                        self.config.return_curve,
                    );
                    (
                        WriteActivityState::ReturningToPlayback,
                        TransitionKind::BeginReturn,
                        self.last_manual_value,
                        None,
                    )
                }
            }
            AutomationMode::Latch if self.state == WriteActivityState::LatchWriting => {
                self.record_point(frame, self.last_manual_value, true, false);
                (
                    WriteActivityState::LatchWriting,
                    TransitionKind::NoChange,
                    self.last_manual_value,
                    None,
                )
            }
            AutomationMode::Write => (
                WriteActivityState::WriteOverwriting,
                TransitionKind::NoChange,
                self.last_manual_value,
                None,
            ),
            AutomationMode::Trim if self.state == WriteActivityState::TrimWriting => {
                let trimmed = self.effective_trim_output(playback);
                let dur = self.config.trim_glide_frames();
                if dur == 0 {
                    let pass = self.commit_active_pass(frame);
                    (
                        WriteActivityState::TrimReading,
                        TransitionKind::CommitPass,
                        trimmed,
                        pass,
                    )
                } else {
                    self.return_smoother.begin(
                        frame,
                        dur,
                        self.last_output_value,
                        trimmed,
                        self.config.return_curve,
                    );
                    (
                        WriteActivityState::ReturningToPlayback,
                        TransitionKind::BeginReturn,
                        self.last_output_value,
                        None,
                    )
                }
            }
            _ => (
                self.state,
                TransitionKind::NoChange,
                self.last_output_value,
                None,
            ),
        };

        self.state = next_state;
        self.last_output_value = output_value;
        Ok(TransitionOutcome {
            previous_state: prev,
            next_state,
            kind,
            output_value,
            committed_pass,
            mode_after: self.mode,
        })
    }

    pub fn step_frame(
        &mut self,
        frame: u64,
        lane_playback_value: f64,
    ) -> Result<TransitionOutcome, SpecError> {
        self.advance_frame(frame)?;
        let playback = self.config.clamp_value(lane_playback_value);
        let prev = self.state;

        if !self.transport_playing {
            let output_value = if matches!(self.mode, AutomationMode::Trim) {
                self.effective_trim_output(playback)
            } else {
                playback
            };
            self.last_output_value = output_value;
            return Ok(TransitionOutcome {
                previous_state: prev,
                next_state: self.state,
                kind: TransitionKind::NoChange,
                output_value,
                committed_pass: None,
                mode_after: self.mode,
            });
        }

        let (next_state, kind, output_value, committed_pass) = match self.state {
            WriteActivityState::ReturningToPlayback => {
                let target = if matches!(self.mode, AutomationMode::Trim) {
                    self.effective_trim_output(playback)
                } else {
                    playback
                };
                let (smoothed, done) = self.return_smoother.evaluate_at(frame, target);
                let out = self.config.clamp_value(smoothed);
                if done {
                    let pass = self.commit_active_pass(frame);
                    let settled = if matches!(self.mode, AutomationMode::Trim) {
                        WriteActivityState::TrimReading
                    } else {
                        WriteActivityState::ArmedWaiting
                    };
                    (settled, TransitionKind::FinishReturn, out, pass)
                } else {
                    self.record_point(frame, out, false, matches!(self.mode, AutomationMode::Trim));
                    (
                        WriteActivityState::ReturningToPlayback,
                        TransitionKind::NoChange,
                        out,
                        None,
                    )
                }
            }
            WriteActivityState::WriteOverwriting
            | WriteActivityState::LatchWriting
            | WriteActivityState::TouchWriting => (
                self.state,
                TransitionKind::NoChange,
                self.last_manual_value,
                None,
            ),
            WriteActivityState::TrimWriting | WriteActivityState::TrimReading => (
                self.state,
                TransitionKind::NoChange,
                self.effective_trim_output(playback),
                None,
            ),
            WriteActivityState::PlaybackReading | WriteActivityState::ArmedWaiting => {
                (self.state, TransitionKind::NoChange, playback, None)
            }
        };

        self.state = next_state;
        self.last_output_value = output_value;
        Ok(TransitionOutcome {
            previous_state: prev,
            next_state,
            kind,
            output_value,
            committed_pass,
            mode_after: self.mode,
        })
    }
}

#[derive(Debug, Clone)]
pub struct AutomationModeSpecBank {
    default_config: AutomationModeConfig,
    lanes: BTreeMap<u64, AutomationLaneFsm>,
}

impl AutomationModeSpecBank {
    pub fn new(default_config: AutomationModeConfig) -> Result<Self, SpecError> {
        default_config.validate()?;
        Ok(Self {
            default_config,
            lanes: BTreeMap::new(),
        })
    }

    pub fn register_lane(
        &mut self,
        lane_id: u64,
        initial_mode: AutomationMode,
        initial_value: f64,
    ) -> Result<(), SpecError> {
        if self.lanes.contains_key(&lane_id) {
            return Err(SpecError::DuplicateLaneId);
        }
        if self.lanes.len() >= MAX_SPEC_LANES {
            return Err(SpecError::TooManyLanes);
        }
        let fsm =
            AutomationLaneFsm::new(lane_id, self.default_config, initial_mode, initial_value)?;
        self.lanes.insert(lane_id, fsm);
        Ok(())
    }

    pub fn remove_lane(&mut self, lane_id: u64) -> Result<(), SpecError> {
        if self.lanes.remove(&lane_id).is_some() {
            Ok(())
        } else {
            Err(SpecError::LaneNotFound)
        }
    }

    pub fn lane(&self, lane_id: u64) -> Option<&AutomationLaneFsm> {
        self.lanes.get(&lane_id)
    }

    pub fn lane_mut(&mut self, lane_id: u64) -> Option<&mut AutomationLaneFsm> {
        self.lanes.get_mut(&lane_id)
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn set_all_modes(
        &mut self,
        new_mode: AutomationMode,
        frame: u64,
        playback_values: &BTreeMap<u64, f64>,
    ) -> Result<Vec<TransitionOutcome>, SpecError> {
        let mut outcomes = Vec::with_capacity(self.lanes.len());
        for (id, fsm) in &mut self.lanes {
            let playback = playback_values
                .get(id)
                .copied()
                .unwrap_or(fsm.last_output_value());
            outcomes.push(fsm.set_mode(new_mode, frame, playback)?);
        }
        Ok(outcomes)
    }

    pub fn on_transport_all(
        &mut self,
        event: TransportEvent,
        frame: u64,
        playback_values: &BTreeMap<u64, f64>,
    ) -> Result<Vec<TransitionOutcome>, SpecError> {
        let mut outcomes = Vec::with_capacity(self.lanes.len());
        for (id, fsm) in &mut self.lanes {
            let playback = playback_values
                .get(id)
                .copied()
                .unwrap_or(fsm.last_output_value());
            outcomes.push(fsm.on_transport(event, frame, playback)?);
        }
        Ok(outcomes)
    }

    pub fn active_writing_lanes(&self) -> Vec<u64> {
        self.lanes
            .iter()
            .filter_map(|(id, fsm)| {
                if fsm.state().is_writing() {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn returning_lanes(&self) -> Vec<u64> {
        self.lanes
            .iter()
            .filter_map(|(id, fsm)| {
                if fsm.state().is_returning() {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
