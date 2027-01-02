use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_SNAP_EPSILON: f64 = 0.0005;
const DEFAULT_MAX_DURATION_MS: f64 = 10_000.0;
const MIN_EXP_DECAY_LAMBDA: f64 = 0.1;
const MAX_EXP_DECAY_LAMBDA: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationWriteMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

impl AutomationWriteMode {
    pub fn is_writable(self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn returns_on_release(self) -> bool {
        matches!(self, Self::Touch)
    }

    pub fn stays_latched_after_release(self) -> bool {
        matches!(self, Self::Latch | Self::Write | Self::Trim)
    }

    pub fn is_relative(self) -> bool {
        matches!(self, Self::Trim)
    }

    pub fn default_seal_policy(self) -> SealPolicy {
        match self {
            Self::Read => SealPolicy::HoldLastValueToStop,
            Self::Touch => SealPolicy::RampToBaselineThenSeal,
            Self::Latch => SealPolicy::HoldLastValueToStop,
            Self::Write => SealPolicy::WriteEndBreakpoint,
            Self::Trim => SealPolicy::KeepRelativeTrimOffset,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchLatchFsmState {
    IdleRead,
    Armed,
    Touching,
    Latched,
    WritingAbsolute,
    TrimOffsetting,
    GlideReturning,
    Sealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReturnSlopeCurve {
    Linear,
    EaseOutCubic,
    ExponentialDecay,
    StepImmediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SealPolicy {
    WriteEndBreakpoint,
    RampToBaselineThenSeal,
    HoldLastValueToStop,
    KeepRelativeTrimOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportEvent {
    PlayStart,
    TouchBegin,
    TouchMove,
    TouchRelease,
    ModeSwitch,
    StopTransport,
    PunchOut,
    AbortDiscard,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FsmSpecError {
    InvalidSampleRate(u32),
    InvalidReturnDuration(f64),
    InvalidExpDecayLambda(f64),
    InvalidReturnTolerance(f64),
    InvalidMaxDeltaPerSec(f64),
    InvalidNormalizedValue(f64),
    InvalidTrimOffset(f64),
    InvalidTimestampOrder {
        previous: u64,
        current: u64,
    },
    UnknownLaneId(u64),
    DuplicateLaneId(u64),
    InvalidModeTransition {
        state: TouchLatchFsmState,
        event: TransportEvent,
    },
    NotFiniteValue,
}

impl fmt::Display for FsmSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "采样率非法：{sr}"),
            Self::InvalidReturnDuration(ms) => write!(f, "回弹时长非法：{ms} 毫秒"),
            Self::InvalidExpDecayLambda(lam) => write!(f, "指数衰减系数非法：{lam}"),
            Self::InvalidReturnTolerance(eps) => write!(f, "回弹吸附阈值非法：{eps}"),
            Self::InvalidMaxDeltaPerSec(rate) => write!(f, "最大变化斜率非法：{rate}"),
            Self::InvalidNormalizedValue(v) => write!(f, "归一化参数值超出范围 [0.0, 1.0]：{v}"),
            Self::InvalidTrimOffset(offset) => {
                write!(f, "相对偏移值超出范围 [-1.0, 1.0]：{offset}")
            }
            Self::InvalidTimestampOrder { previous, current } => {
                write!(f, "时间戳逆序：前值 {previous} 大于当前值 {current}")
            }
            Self::UnknownLaneId(id) => write!(f, "未找到自动化通道：{id}"),
            Self::DuplicateLaneId(id) => write!(f, "自动化通道重复注册：{id}"),
            Self::InvalidModeTransition { state, event } => {
                write!(
                    f,
                    "状态机非法转移：当前状态 {state:?} 无法处理事件 {event:?}"
                )
            }
            Self::NotFiniteValue => write!(f, "数值包含非有限浮点量"),
        }
    }
}

impl Error for FsmSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnSlopeConfig {
    pub curve: ReturnSlopeCurve,
    pub duration_ms: f64,
    pub exp_decay_lambda: f64,
    pub min_snap_epsilon: f64,
    pub max_delta_per_sec: f64,
}

impl Default for ReturnSlopeConfig {
    fn default() -> Self {
        Self {
            curve: ReturnSlopeCurve::EaseOutCubic,
            duration_ms: 250.0,
            exp_decay_lambda: 4.5,
            min_snap_epsilon: DEFAULT_MIN_SNAP_EPSILON,
            max_delta_per_sec: 8.0,
        }
    }
}

impl ReturnSlopeConfig {
    pub fn validate(&self) -> Result<(), FsmSpecError> {
        if !self.duration_ms.is_finite() {
            return Err(FsmSpecError::NotFiniteValue);
        }
        if self.duration_ms < 0.0 || self.duration_ms > DEFAULT_MAX_DURATION_MS {
            return Err(FsmSpecError::InvalidReturnDuration(self.duration_ms));
        }
        if !self.exp_decay_lambda.is_finite() {
            return Err(FsmSpecError::NotFiniteValue);
        }
        if self.exp_decay_lambda < MIN_EXP_DECAY_LAMBDA
            || self.exp_decay_lambda > MAX_EXP_DECAY_LAMBDA
        {
            return Err(FsmSpecError::InvalidExpDecayLambda(self.exp_decay_lambda));
        }
        if !self.min_snap_epsilon.is_finite() {
            return Err(FsmSpecError::NotFiniteValue);
        }
        if self.min_snap_epsilon <= 0.0 || self.min_snap_epsilon >= 0.5 {
            return Err(FsmSpecError::InvalidReturnTolerance(self.min_snap_epsilon));
        }
        if !self.max_delta_per_sec.is_finite() {
            return Err(FsmSpecError::NotFiniteValue);
        }
        if self.max_delta_per_sec <= 0.0 {
            return Err(FsmSpecError::InvalidMaxDeltaPerSec(self.max_delta_per_sec));
        }
        Ok(())
    }

    pub fn sample_progress(&self, elapsed_ms: f64) -> Result<f64, FsmSpecError> {
        self.validate()?;
        if !elapsed_ms.is_finite() {
            return Err(FsmSpecError::NotFiniteValue);
        }
        if elapsed_ms <= 0.0 {
            return Ok(0.0);
        }
        if matches!(self.curve, ReturnSlopeCurve::StepImmediate) || self.duration_ms == 0.0 {
            return Ok(1.0);
        }
        if elapsed_ms >= self.duration_ms {
            return Ok(1.0);
        }
        let u = (elapsed_ms / self.duration_ms).clamp(0.0, 1.0);
        let raw = match self.curve {
            ReturnSlopeCurve::Linear => u,
            ReturnSlopeCurve::EaseOutCubic => {
                let inv = 1.0 - u;
                1.0 - inv * inv * inv
            }
            ReturnSlopeCurve::ExponentialDecay => {
                let denom = 1.0 - (-self.exp_decay_lambda).exp();
                if denom <= 0.0 {
                    1.0
                } else {
                    (1.0 - (-self.exp_decay_lambda * u).exp()) / denom
                }
            }
            ReturnSlopeCurve::StepImmediate => 1.0,
        };
        Ok(raw.clamp(0.0, 1.0))
    }

    pub fn interpolate(
        &self,
        start_value: f64,
        baseline_value: f64,
        elapsed_ms: f64,
    ) -> Result<f64, FsmSpecError> {
        validate_normalized(start_value)?;
        validate_normalized(baseline_value)?;
        let progress = self.sample_progress(elapsed_ms)?;
        let interpolated = start_value + (baseline_value - start_value) * progress;
        let clamped = interpolated.clamp(0.0, 1.0);
        if (clamped - baseline_value).abs() <= self.min_snap_epsilon || progress >= 1.0 {
            Ok(baseline_value)
        } else {
            Ok(clamped)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub sample_pos: u64,
    pub value: f64,
    pub is_seal_point: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SealRecord {
    pub lane_id: u64,
    pub stop_sample: u64,
    pub final_value: f64,
    pub baseline_value: f64,
    pub mode: AutomationWriteMode,
    pub policy: SealPolicy,
    pub points_emitted: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FsmTransition {
    pub lane_id: u64,
    pub at_sample: u64,
    pub from_state: TouchLatchFsmState,
    pub to_state: TouchLatchFsmState,
    pub event: TransportEvent,
    pub output_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneSpec {
    pub lane_id: u64,
    pub mode: AutomationWriteMode,
    pub slope: ReturnSlopeConfig,
    pub seal_policy: SealPolicy,
    pub sample_rate_hz: u32,
}

impl LaneSpec {
    pub fn validate(&self) -> Result<(), FsmSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(FsmSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        self.slope.validate()
    }
}

#[derive(Debug, Clone)]
struct LaneRuntime {
    spec: LaneSpec,
    state: TouchLatchFsmState,
    playing: bool,
    touched: bool,
    current_value: f64,
    baseline_value: f64,
    trim_offset: f64,
    glide_start_value: f64,
    glide_start_sample: u64,
    last_sample: u64,
    points: Vec<AutomationPoint>,
    transitions: Vec<FsmTransition>,
}

impl LaneRuntime {
    fn check_timestamp(&self, at_sample: u64) -> Result<(), FsmSpecError> {
        if at_sample < self.last_sample {
            return Err(FsmSpecError::InvalidTimestampOrder {
                previous: self.last_sample,
                current: at_sample,
            });
        }
        Ok(())
    }

    fn record_point(&mut self, sample_pos: u64, value: f64, is_seal_point: bool) {
        self.points.push(AutomationPoint {
            sample_pos,
            value,
            is_seal_point,
        });
    }

    fn push_transition(
        &mut self,
        at_sample: u64,
        to_state: TouchLatchFsmState,
        event: TransportEvent,
        output_value: f64,
    ) -> FsmTransition {
        let transition = FsmTransition {
            lane_id: self.spec.lane_id,
            at_sample,
            from_state: self.state,
            to_state,
            event,
            output_value,
        };
        self.state = to_state;
        self.last_sample = at_sample;
        self.transitions.push(transition);
        transition
    }
}

#[derive(Debug, Clone, Default)]
pub struct AutomationModeFsmEngine {
    lanes: BTreeMap<u64, LaneRuntime>,
    sealed_lanes: BTreeSet<u64>,
    last_seal_records: BTreeMap<u64, SealRecord>,
}

impl AutomationModeFsmEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_lane(
        &mut self,
        spec: LaneSpec,
        initial_baseline: f64,
    ) -> Result<(), FsmSpecError> {
        spec.validate()?;
        validate_normalized(initial_baseline)?;
        if self.lanes.contains_key(&spec.lane_id) {
            return Err(FsmSpecError::DuplicateLaneId(spec.lane_id));
        }
        let initial_state = if spec.mode.is_writable() {
            TouchLatchFsmState::Armed
        } else {
            TouchLatchFsmState::IdleRead
        };
        let runtime = LaneRuntime {
            spec,
            state: initial_state,
            playing: false,
            touched: false,
            current_value: initial_baseline,
            baseline_value: initial_baseline,
            trim_offset: 0.0,
            glide_start_value: initial_baseline,
            glide_start_sample: 0,
            last_sample: 0,
            points: Vec::new(),
            transitions: Vec::new(),
        };
        self.lanes.insert(spec.lane_id, runtime);
        Ok(())
    }

    pub fn start_transport(&mut self, at_sample: u64) -> Result<(), FsmSpecError> {
        for lane in self.lanes.values_mut() {
            lane.check_timestamp(at_sample)?;
        }
        self.sealed_lanes.clear();
        for lane in self.lanes.values_mut() {
            lane.playing = true;
            lane.touched = false;
            lane.trim_offset = 0.0;
            let next_state = match lane.spec.mode {
                AutomationWriteMode::Read => TouchLatchFsmState::IdleRead,
                AutomationWriteMode::Touch => TouchLatchFsmState::Armed,
                AutomationWriteMode::Latch => TouchLatchFsmState::Armed,
                AutomationWriteMode::Write => TouchLatchFsmState::WritingAbsolute,
                AutomationWriteMode::Trim => TouchLatchFsmState::Armed,
            };
            lane.push_transition(
                at_sample,
                next_state,
                TransportEvent::PlayStart,
                lane.baseline_value,
            );
            if matches!(next_state, TouchLatchFsmState::WritingAbsolute) {
                lane.record_point(at_sample, lane.current_value, false);
            }
        }
        Ok(())
    }

    pub fn switch_mode(
        &mut self,
        lane_id: u64,
        new_mode: AutomationWriteMode,
        at_sample: u64,
    ) -> Result<TouchLatchFsmState, FsmSpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        lane.spec.mode = new_mode;
        lane.spec.seal_policy = new_mode.default_seal_policy();
        let next_state = if !lane.playing {
            if new_mode.is_writable() {
                TouchLatchFsmState::Armed
            } else {
                TouchLatchFsmState::IdleRead
            }
        } else {
            match new_mode {
                AutomationWriteMode::Read => {
                    lane.touched = false;
                    TouchLatchFsmState::IdleRead
                }
                AutomationWriteMode::Touch => {
                    if lane.touched {
                        TouchLatchFsmState::Touching
                    } else {
                        TouchLatchFsmState::Armed
                    }
                }
                AutomationWriteMode::Latch => {
                    if lane.touched {
                        TouchLatchFsmState::Latched
                    } else {
                        TouchLatchFsmState::Armed
                    }
                }
                AutomationWriteMode::Write => TouchLatchFsmState::WritingAbsolute,
                AutomationWriteMode::Trim => {
                    if lane.touched {
                        TouchLatchFsmState::TrimOffsetting
                    } else {
                        TouchLatchFsmState::Armed
                    }
                }
            }
        };
        let out = lane.current_value;
        lane.push_transition(at_sample, next_state, TransportEvent::ModeSwitch, out);
        if next_state != TouchLatchFsmState::Sealed {
            self.sealed_lanes.remove(&lane_id);
        }
        Ok(next_state)
    }

    pub fn begin_touch(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        value: f64,
        baseline: f64,
    ) -> Result<FsmTransition, FsmSpecError> {
        validate_normalized(value)?;
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        if !lane.playing || lane.spec.mode == AutomationWriteMode::Read {
            return Err(FsmSpecError::InvalidModeTransition {
                state: lane.state,
                event: TransportEvent::TouchBegin,
            });
        }
        lane.touched = true;
        lane.baseline_value = baseline;
        let next_state = match lane.spec.mode {
            AutomationWriteMode::Touch => {
                lane.current_value = value;
                TouchLatchFsmState::Touching
            }
            AutomationWriteMode::Latch => {
                lane.current_value = value;
                TouchLatchFsmState::Latched
            }
            AutomationWriteMode::Write => {
                lane.current_value = value;
                TouchLatchFsmState::WritingAbsolute
            }
            AutomationWriteMode::Trim => {
                lane.trim_offset = (value - baseline).clamp(-1.0, 1.0);
                lane.current_value = apply_trim_offset(baseline, lane.trim_offset)?;
                TouchLatchFsmState::TrimOffsetting
            }
            AutomationWriteMode::Read => TouchLatchFsmState::IdleRead,
        };
        lane.record_point(at_sample, lane.current_value, false);
        let out = lane.current_value;
        self.sealed_lanes.remove(&lane_id);
        Ok(lane.push_transition(at_sample, next_state, TransportEvent::TouchBegin, out))
    }

    pub fn update_touch(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        value: f64,
        baseline: f64,
    ) -> Result<f64, FsmSpecError> {
        validate_normalized(value)?;
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        if !matches!(
            lane.state,
            TouchLatchFsmState::Touching
                | TouchLatchFsmState::Latched
                | TouchLatchFsmState::WritingAbsolute
                | TouchLatchFsmState::TrimOffsetting
        ) {
            return Err(FsmSpecError::InvalidModeTransition {
                state: lane.state,
                event: TransportEvent::TouchMove,
            });
        }
        lane.baseline_value = baseline;
        if lane.spec.mode.is_relative() {
            lane.trim_offset = (value - baseline).clamp(-1.0, 1.0);
            lane.current_value = apply_trim_offset(baseline, lane.trim_offset)?;
        } else {
            lane.current_value = value;
        }
        lane.last_sample = at_sample;
        lane.record_point(at_sample, lane.current_value, false);
        Ok(lane.current_value)
    }

    pub fn release_touch(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        baseline: f64,
    ) -> Result<FsmTransition, FsmSpecError> {
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        if !lane.touched && lane.state != TouchLatchFsmState::Touching {
            return Err(FsmSpecError::InvalidModeTransition {
                state: lane.state,
                event: TransportEvent::TouchRelease,
            });
        }
        lane.touched = false;
        lane.baseline_value = baseline;
        let next_state = match lane.spec.mode {
            AutomationWriteMode::Touch => {
                if lane.spec.slope.duration_ms == 0.0
                    || matches!(lane.spec.slope.curve, ReturnSlopeCurve::StepImmediate)
                    || (lane.current_value - baseline).abs() <= lane.spec.slope.min_snap_epsilon
                {
                    lane.current_value = baseline;
                    lane.record_point(at_sample, baseline, false);
                    TouchLatchFsmState::Armed
                } else {
                    lane.glide_start_value = lane.current_value;
                    lane.glide_start_sample = at_sample;
                    TouchLatchFsmState::GlideReturning
                }
            }
            AutomationWriteMode::Latch => TouchLatchFsmState::Latched,
            AutomationWriteMode::Write => TouchLatchFsmState::WritingAbsolute,
            AutomationWriteMode::Trim => TouchLatchFsmState::TrimOffsetting,
            AutomationWriteMode::Read => TouchLatchFsmState::IdleRead,
        };
        let out = lane.current_value;
        Ok(lane.push_transition(at_sample, next_state, TransportEvent::TouchRelease, out))
    }

    pub fn step_tick(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        baseline: f64,
    ) -> Result<f64, FsmSpecError> {
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        lane.baseline_value = baseline;
        match lane.state {
            TouchLatchFsmState::IdleRead | TouchLatchFsmState::Armed => {
                lane.current_value = baseline;
                lane.last_sample = at_sample;
            }
            TouchLatchFsmState::Touching => {
                lane.last_sample = at_sample;
                lane.record_point(at_sample, lane.current_value, false);
            }
            TouchLatchFsmState::Latched | TouchLatchFsmState::WritingAbsolute => {
                lane.last_sample = at_sample;
                lane.record_point(at_sample, lane.current_value, false);
            }
            TouchLatchFsmState::TrimOffsetting => {
                let target = apply_trim_offset(baseline, lane.trim_offset)?;
                lane.current_value = target;
                lane.last_sample = at_sample;
                lane.record_point(at_sample, target, false);
            }
            TouchLatchFsmState::GlideReturning => {
                let delta = at_sample.saturating_sub(lane.glide_start_sample);
                let elapsed_ms = compute_glide_elapsed_ms(delta, lane.spec.sample_rate_hz)?;
                let next_value =
                    lane.spec
                        .slope
                        .interpolate(lane.glide_start_value, baseline, elapsed_ms)?;
                lane.current_value = next_value;
                lane.last_sample = at_sample;
                lane.record_point(at_sample, next_value, false);
                if (next_value - baseline).abs() <= lane.spec.slope.min_snap_epsilon
                    || elapsed_ms >= lane.spec.slope.duration_ms
                {
                    lane.current_value = baseline;
                    lane.push_transition(
                        at_sample,
                        TouchLatchFsmState::Armed,
                        TransportEvent::TouchMove,
                        baseline,
                    );
                }
            }
            TouchLatchFsmState::Sealed => {
                lane.last_sample = at_sample;
            }
        }
        Ok(lane.current_value)
    }

    pub fn punch_out(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        baseline: f64,
    ) -> Result<SealRecord, FsmSpecError> {
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        let record = seal_lane_runtime(lane, at_sample, baseline, TransportEvent::PunchOut)?;
        self.sealed_lanes.insert(lane_id);
        self.last_seal_records.insert(lane_id, record);
        Ok(record)
    }

    pub fn stop_transport(
        &mut self,
        at_sample: u64,
        baselines: &BTreeMap<u64, f64>,
    ) -> Result<Vec<SealRecord>, FsmSpecError> {
        for (&lane_id, lane) in &self.lanes {
            lane.check_timestamp(at_sample)?;
            if let Some(&b) = baselines.get(&lane_id) {
                validate_normalized(b)?;
            }
        }
        let mut records = Vec::new();
        for (&lane_id, lane) in &mut self.lanes {
            let baseline = baselines
                .get(&lane_id)
                .copied()
                .unwrap_or(lane.baseline_value);
            let record =
                seal_lane_runtime(lane, at_sample, baseline, TransportEvent::StopTransport)?;
            lane.playing = false;
            lane.touched = false;
            self.sealed_lanes.insert(lane_id);
            self.last_seal_records.insert(lane_id, record);
            records.push(record);
        }
        Ok(records)
    }

    pub fn abort_and_discard(
        &mut self,
        lane_id: u64,
        at_sample: u64,
        baseline: f64,
    ) -> Result<FsmTransition, FsmSpecError> {
        validate_normalized(baseline)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))?;
        lane.check_timestamp(at_sample)?;
        lane.touched = false;
        lane.playing = false;
        lane.trim_offset = 0.0;
        lane.current_value = baseline;
        lane.baseline_value = baseline;
        lane.points.clear();
        let next_state = if lane.spec.mode.is_writable() {
            TouchLatchFsmState::Armed
        } else {
            TouchLatchFsmState::IdleRead
        };
        self.sealed_lanes.remove(&lane_id);
        self.last_seal_records.remove(&lane_id);
        Ok(lane.push_transition(
            at_sample,
            next_state,
            TransportEvent::AbortDiscard,
            baseline,
        ))
    }

    pub fn lane_state(&self, lane_id: u64) -> Result<TouchLatchFsmState, FsmSpecError> {
        self.lanes
            .get(&lane_id)
            .map(|l| l.state)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))
    }

    pub fn lane_value(&self, lane_id: u64) -> Result<f64, FsmSpecError> {
        self.lanes
            .get(&lane_id)
            .map(|l| l.current_value)
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))
    }

    pub fn lane_points(&self, lane_id: u64) -> Result<&[AutomationPoint], FsmSpecError> {
        self.lanes
            .get(&lane_id)
            .map(|l| l.points.as_slice())
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))
    }

    pub fn lane_transitions(&self, lane_id: u64) -> Result<&[FsmTransition], FsmSpecError> {
        self.lanes
            .get(&lane_id)
            .map(|l| l.transitions.as_slice())
            .ok_or(FsmSpecError::UnknownLaneId(lane_id))
    }

    pub fn sealed_lane_ids(&self) -> &BTreeSet<u64> {
        &self.sealed_lanes
    }

    pub fn seal_record(&self, lane_id: u64) -> Option<&SealRecord> {
        self.last_seal_records.get(&lane_id)
    }
}

pub fn validate_normalized(value: f64) -> Result<(), FsmSpecError> {
    if !value.is_finite() {
        return Err(FsmSpecError::NotFiniteValue);
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(FsmSpecError::InvalidNormalizedValue(value));
    }
    Ok(())
}

pub fn apply_trim_offset(baseline: f64, offset: f64) -> Result<f64, FsmSpecError> {
    validate_normalized(baseline)?;
    if !offset.is_finite() {
        return Err(FsmSpecError::NotFiniteValue);
    }
    if !(-1.0..=1.0).contains(&offset) {
        return Err(FsmSpecError::InvalidTrimOffset(offset));
    }
    Ok((baseline + offset).clamp(0.0, 1.0))
}

pub fn compute_glide_elapsed_ms(
    sample_delta: u64,
    sample_rate_hz: u32,
) -> Result<f64, FsmSpecError> {
    if sample_rate_hz == 0 {
        return Err(FsmSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok((sample_delta as f64) * 1000.0 / (sample_rate_hz as f64))
}

fn seal_lane_runtime(
    lane: &mut LaneRuntime,
    at_sample: u64,
    baseline: f64,
    event: TransportEvent,
) -> Result<SealRecord, FsmSpecError> {
    lane.baseline_value = baseline;
    let mut emitted = 0usize;
    let final_value = match lane.spec.seal_policy {
        SealPolicy::WriteEndBreakpoint => {
            lane.record_point(at_sample, lane.current_value, true);
            emitted += 1;
            lane.current_value
        }
        SealPolicy::RampToBaselineThenSeal => {
            if (lane.current_value - baseline).abs() > lane.spec.slope.min_snap_epsilon {
                let midpoint = lane.current_value + (baseline - lane.current_value) * 0.5;
                lane.record_point(at_sample, midpoint.clamp(0.0, 1.0), false);
                emitted += 1;
            }
            lane.record_point(at_sample, baseline, true);
            emitted += 1;
            baseline
        }
        SealPolicy::HoldLastValueToStop => {
            lane.record_point(at_sample, lane.current_value, true);
            emitted += 1;
            lane.current_value
        }
        SealPolicy::KeepRelativeTrimOffset => {
            let trimmed = apply_trim_offset(baseline, lane.trim_offset)?;
            lane.record_point(at_sample, trimmed, true);
            emitted += 1;
            trimmed
        }
    };
    lane.current_value = final_value;
    lane.push_transition(at_sample, TouchLatchFsmState::Sealed, event, final_value);
    Ok(SealRecord {
        lane_id: lane.spec.lane_id,
        stop_sample: at_sample,
        final_value,
        baseline_value: baseline,
        mode: lane.spec.mode,
        policy: lane.spec.seal_policy,
        points_emitted: emitted,
    })
}

#[cfg(test)]
mod tests;
