#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EXP_RETURN_DECAY: f64 = 5.0;
const FLOAT_TOLERANCE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ControllerId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationWriteMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WritePostStopFallback {
    ToTouch,
    ToLatch,
    ToRead,
    StayWrite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimReleaseBehavior {
    ReturnToZeroOffset,
    HoldOffsetUntilStop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnSlopeCurve {
    Linear,
    ExponentialEaseOut,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReturnSlopeSpec {
    pub duration_samples: u64,
    pub curve: ReturnSlopeCurve,
    pub snap_epsilon: f64,
}

impl ReturnSlopeSpec {
    pub fn linear(duration_samples: u64, snap_epsilon: f64) -> Self {
        Self {
            duration_samples,
            curve: ReturnSlopeCurve::Linear,
            snap_epsilon,
        }
    }

    pub fn validate(&self) -> Result<(), AutomationModeError> {
        if !self.snap_epsilon.is_finite() || self.snap_epsilon < 0.0 {
            return Err(AutomationModeError::InvalidEpsilon {
                value: self.snap_epsilon,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerKind {
    HardwareMotorFader,
    HardwareEncoder,
    MidiCcSurface,
    OscRemote,
    UiMouseDrag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictArbitrationPolicy {
    PriorityThenLatestTouch,
    FirstTouchLock,
    LastTouchWins,
    RejectOnConflict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerDescriptor {
    pub id: ControllerId,
    pub kind: ControllerKind,
    pub priority: u8,
    pub supports_touch_sense: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArbitrationRejectReason {
    ModeIsReadOnly,
    TransportNotRunning,
    LowerPriorityThanActive,
    LockedByFirstTouch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchArbitrationDecision {
    Granted {
        controller_id: ControllerId,
        preempted: Option<ControllerId>,
    },
    Ignored {
        active_controller_id: Option<ControllerId>,
        reason: ArbitrationRejectReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationPoint {
    pub position_samples: u64,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationLaneConfig {
    pub lane_id: LaneId,
    pub mode: AutomationWriteMode,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub return_slope: ReturnSlopeSpec,
    pub write_post_stop_fallback: WritePostStopFallback,
    pub trim_release_behavior: TrimReleaseBehavior,
    pub arbitration_policy: ConflictArbitrationPolicy,
    pub thinning_value_epsilon: f64,
    pub thinning_min_interval_samples: u64,
}

impl AutomationLaneConfig {
    pub fn normalized_default(lane_id: LaneId, mode: AutomationWriteMode) -> Self {
        Self {
            lane_id,
            mode,
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            return_slope: ReturnSlopeSpec {
                duration_samples: 4800,
                curve: ReturnSlopeCurve::ExponentialEaseOut,
                snap_epsilon: 0.0005,
            },
            write_post_stop_fallback: WritePostStopFallback::ToTouch,
            trim_release_behavior: TrimReleaseBehavior::ReturnToZeroOffset,
            arbitration_policy: ConflictArbitrationPolicy::PriorityThenLatestTouch,
            thinning_value_epsilon: 0.0005,
            thinning_min_interval_samples: 64,
        }
    }

    pub fn validate(&self) -> Result<(), AutomationModeError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(AutomationModeError::InvalidValueRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !self.default_value.is_finite()
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(AutomationModeError::InvalidDefaultValue {
                value: self.default_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !self.thinning_value_epsilon.is_finite() || self.thinning_value_epsilon < 0.0 {
            return Err(AutomationModeError::InvalidEpsilon {
                value: self.thinning_value_epsilon,
            });
        }
        self.return_slope.validate()?;
        Ok(())
    }

    pub fn clamp_value(&self, value: f64) -> f64 {
        value.clamp(self.min_value, self.max_value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneWritePhase {
    Idle,
    Reading,
    ArmedWaitingTouch,
    Touching,
    Latched,
    ReturningToCurve,
    OverwritingPass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldControllerInput {
    value_or_delta: f64,
    touch_sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ActiveTouchSession {
    controller_id: ControllerId,
    touch_sequence: u64,
    current_value: f64,
    trim_offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ReturnRampState {
    start_samples: u64,
    end_samples: u64,
    start_value_or_offset: f64,
    curve: ReturnSlopeCurve,
    is_trim_offset: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct PendingWritePass {
    start_samples: u64,
    end_samples: u64,
    is_trim_pass: bool,
    captured_points: Vec<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSummary {
    pub lane_id: LaneId,
    pub mode_before_stop: AutomationWriteMode,
    pub mode_after_stop: AutomationWriteMode,
    pub committed_ranges: Vec<(u64, u64)>,
    pub raw_point_count: usize,
    pub written_point_count: usize,
    pub thinned_point_count: usize,
    pub total_lane_points: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneSnapshot {
    pub lane_id: LaneId,
    pub mode: AutomationWriteMode,
    pub phase: LaneWritePhase,
    pub transport_running: bool,
    pub playhead_samples: u64,
    pub active_controller: Option<ControllerId>,
    pub latched_value: Option<f64>,
    pub active_trim_offset: f64,
    pub pending_point_count: usize,
    pub committed_point_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AutomationModeError {
    InvalidValueRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidDefaultValue {
        value: f64,
        min_value: f64,
        max_value: f64,
    },
    NonFiniteInput {
        value: f64,
    },
    InvalidEpsilon {
        value: f64,
    },
    ControllerNotRegistered {
        controller_id: ControllerId,
    },
    DuplicateController {
        controller_id: ControllerId,
    },
    DuplicateLane {
        lane_id: LaneId,
    },
    LaneNotFound {
        lane_id: LaneId,
    },
    PlayheadRegression {
        current_samples: u64,
        requested_samples: u64,
    },
    ControllerConflict {
        active_controller_id: ControllerId,
        incoming_controller_id: ControllerId,
    },
    TouchNotHeld {
        controller_id: ControllerId,
    },
    InvalidBaselineCurve,
}

impl fmt::Display for AutomationModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValueRange {
                min_value,
                max_value,
            } => write!(
                f,
                "自动化参数值域无效：最小值 {min_value} 必须严格小于最大值 {max_value} 且均为有限数"
            ),
            Self::InvalidDefaultValue {
                value,
                min_value,
                max_value,
            } => write!(
                f,
                "自动化默认值 {value} 超出有效值域 [{min_value}, {max_value}]"
            ),
            Self::NonFiniteInput { value } => {
                write!(f, "自动化输入数值无效：{value} 不是有限实数")
            }
            Self::InvalidEpsilon { value } => {
                write!(f, "抽稀或回弹吸附阈值无效：{value} 必须为非负有限数")
            }
            Self::ControllerNotRegistered { controller_id } => {
                write!(f, "控制器 {} 尚未注册，无法参与触摸仲裁", controller_id.0)
            }
            Self::DuplicateController { controller_id } => {
                write!(f, "控制器 {} 重复注册", controller_id.0)
            }
            Self::DuplicateLane { lane_id } => {
                write!(f, "自动化轨道 {} 重复注册", lane_id.0)
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {} 的自动化轨道", lane_id.0)
            }
            Self::PlayheadRegression {
                current_samples,
                requested_samples,
            } => write!(
                f,
                "播放头采样位置不可倒退：当前位置 {current_samples}，请求位置 {requested_samples}"
            ),
            Self::ControllerConflict {
                active_controller_id,
                incoming_controller_id,
            } => write!(
                f,
                "多控制器触摸冲突：轨道已被控制器 {} 占用，拒绝控制器 {} 接管",
                active_controller_id.0, incoming_controller_id.0
            ),
            Self::TouchNotHeld { controller_id } => {
                write!(f, "控制器 {} 当前未处于触摸按住状态", controller_id.0)
            }
            Self::InvalidBaselineCurve => {
                write!(f, "初始自动化曲线节点必须按采样位置严格递增且数值在值域内")
            }
        }
    }
}

impl Error for AutomationModeError {}

pub fn evaluate_return_factor(progress: f64, curve: ReturnSlopeCurve) -> f64 {
    if !progress.is_finite() {
        return 0.0;
    }
    let t = progress.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 1.0;
    }
    if t >= 1.0 {
        return 0.0;
    }
    match curve {
        ReturnSlopeCurve::Linear => 1.0 - t,
        ReturnSlopeCurve::ExponentialEaseOut => {
            let denom = 1.0 - (-EXP_RETURN_DECAY).exp();
            let decayed = ((-EXP_RETURN_DECAY * t).exp() - (-EXP_RETURN_DECAY).exp()) / denom;
            decayed.clamp(0.0, 1.0)
        }
        ReturnSlopeCurve::SCurve => {
            let smooth = t * t * (3.0 - 2.0 * t);
            (1.0 - smooth).clamp(0.0, 1.0)
        }
    }
}

fn evaluate_map_curve(points: &BTreeMap<u64, f64>, pos: u64, default_value: f64) -> f64 {
    if points.is_empty() {
        return default_value;
    }
    if let Some(&exact) = points.get(&pos) {
        return exact;
    }
    let prev = points.range(..pos).next_back();
    let next = points.range(pos..).next();
    match (prev, next) {
        (Some((&x0, &y0)), Some((&x1, &y1))) => {
            if x1 <= x0 {
                return y1;
            }
            let ratio = (pos - x0) as f64 / (x1 - x0) as f64;
            y0 + (y1 - y0) * ratio
        }
        (Some((_, &y0)), None) => y0,
        (None, Some((_, &y1))) => y1,
        (None, None) => default_value,
    }
}

fn evaluate_vec_curve(points: &[AutomationPoint], pos: u64, default_value: f64) -> f64 {
    if points.is_empty() {
        return default_value;
    }
    if pos <= points[0].position_samples {
        return points[0].value;
    }
    let last_index = points.len() - 1;
    if pos >= points[last_index].position_samples {
        return points[last_index].value;
    }
    match points.binary_search_by_key(&pos, |p| p.position_samples) {
        Ok(idx) => points[idx].value,
        Err(idx) => {
            let left = points[idx - 1];
            let right = points[idx];
            let span = (right.position_samples - left.position_samples) as f64;
            let ratio = (pos - left.position_samples) as f64 / span;
            left.value + (right.value - left.value) * ratio
        }
    }
}

fn deduplicate_sorted_points(points: &[AutomationPoint]) -> Vec<AutomationPoint> {
    let mut by_pos: BTreeMap<u64, f64> = BTreeMap::new();
    for point in points {
        by_pos.insert(point.position_samples, point.value);
    }
    by_pos
        .into_iter()
        .map(|(position_samples, value)| AutomationPoint {
            position_samples,
            value,
        })
        .collect()
}

pub fn thin_automation_points(
    points: &[AutomationPoint],
    value_epsilon: f64,
    min_interval_samples: u64,
) -> Vec<AutomationPoint> {
    let deduped = deduplicate_sorted_points(points);
    if deduped.len() <= 2 {
        return deduped;
    }
    let mut kept = Vec::with_capacity(deduped.len());
    kept.push(deduped[0]);
    let mut idx = 1;
    while idx + 1 < deduped.len() {
        let prev = kept[kept.len() - 1];
        let curr = deduped[idx];
        let next = deduped[idx + 1];
        let dt_prev = curr.position_samples.saturating_sub(prev.position_samples);
        let span = next.position_samples.saturating_sub(prev.position_samples);
        let interpolated = if span == 0 {
            prev.value
        } else {
            let ratio = dt_prev as f64 / span as f64;
            prev.value + (next.value - prev.value) * ratio
        };
        let deviation = (curr.value - interpolated).abs();
        let too_close_and_flat =
            dt_prev < min_interval_samples && (curr.value - prev.value).abs() <= value_epsilon;
        let collinear = deviation <= value_epsilon;
        if !too_close_and_flat && !collinear {
            kept.push(curr);
        }
        idx += 1;
    }
    if let Some(&last) = deduped.last() {
        kept.push(last);
    }
    kept
}

#[derive(Clone, Debug)]
pub struct AutomationLaneMachine {
    config: AutomationLaneConfig,
    baseline_points: BTreeMap<u64, f64>,
    controllers: BTreeMap<ControllerId, ControllerDescriptor>,
    held_controllers: BTreeMap<ControllerId, HeldControllerInput>,
    transport_running: bool,
    playhead_samples: u64,
    phase: LaneWritePhase,
    active_touch: Option<ActiveTouchSession>,
    latched_value: Option<f64>,
    latched_trim_offset: Option<f64>,
    return_ramp: Option<ReturnRampState>,
    active_pass: Option<PendingWritePass>,
    completed_passes: Vec<PendingWritePass>,
    touch_sequence_counter: u64,
}

impl AutomationLaneMachine {
    pub fn new(
        config: AutomationLaneConfig,
        baseline: &[AutomationPoint],
    ) -> Result<Self, AutomationModeError> {
        config.validate()?;
        let mut baseline_points = BTreeMap::new();
        let mut prev_pos: Option<u64> = None;
        for point in baseline {
            if !point.value.is_finite()
                || point.value < config.min_value
                || point.value > config.max_value
            {
                return Err(AutomationModeError::InvalidBaselineCurve);
            }
            if let Some(last_pos) = prev_pos
                && point.position_samples <= last_pos
            {
                return Err(AutomationModeError::InvalidBaselineCurve);
            }
            prev_pos = Some(point.position_samples);
            baseline_points.insert(point.position_samples, point.value);
        }
        Ok(Self {
            config,
            baseline_points,
            controllers: BTreeMap::new(),
            held_controllers: BTreeMap::new(),
            transport_running: false,
            playhead_samples: 0,
            phase: LaneWritePhase::Idle,
            active_touch: None,
            latched_value: None,
            latched_trim_offset: None,
            return_ramp: None,
            active_pass: None,
            completed_passes: Vec::new(),
            touch_sequence_counter: 0,
        })
    }

    pub fn config(&self) -> &AutomationLaneConfig {
        &self.config
    }

    pub fn register_controller(
        &mut self,
        descriptor: ControllerDescriptor,
    ) -> Result<(), AutomationModeError> {
        if self.controllers.contains_key(&descriptor.id) {
            return Err(AutomationModeError::DuplicateController {
                controller_id: descriptor.id,
            });
        }
        self.controllers.insert(descriptor.id, descriptor);
        Ok(())
    }

    pub fn unregister_controller(
        &mut self,
        controller_id: ControllerId,
    ) -> Result<(), AutomationModeError> {
        if !self.controllers.contains_key(&controller_id) {
            return Err(AutomationModeError::ControllerNotRegistered { controller_id });
        }
        if self.held_controllers.contains_key(&controller_id) {
            self.touch_up(controller_id)?;
        }
        self.controllers.remove(&controller_id);
        Ok(())
    }

    pub fn set_mode(&mut self, mode: AutomationWriteMode) -> Result<(), AutomationModeError> {
        if self.config.mode == mode {
            return Ok(());
        }
        self.finalize_active_pass();
        self.active_touch = None;
        self.held_controllers.clear();
        self.latched_value = None;
        self.latched_trim_offset = None;
        self.return_ramp = None;
        self.config.mode = mode;
        if self.transport_running {
            self.enter_running_phase_for_mode();
        } else {
            self.phase = LaneWritePhase::Idle;
        }
        Ok(())
    }

    pub fn start_transport(&mut self, start_samples: u64) -> Result<(), AutomationModeError> {
        self.transport_running = true;
        self.playhead_samples = start_samples;
        self.active_touch = None;
        self.held_controllers.clear();
        self.latched_value = None;
        self.latched_trim_offset = None;
        self.return_ramp = None;
        self.active_pass = None;
        self.completed_passes.clear();
        self.enter_running_phase_for_mode();
        Ok(())
    }

    fn enter_running_phase_for_mode(&mut self) {
        match self.config.mode {
            AutomationWriteMode::Read => {
                self.phase = LaneWritePhase::Reading;
            }
            AutomationWriteMode::Touch | AutomationWriteMode::Latch | AutomationWriteMode::Trim => {
                self.phase = LaneWritePhase::ArmedWaitingTouch;
            }
            AutomationWriteMode::Write => {
                let start_val = self.evaluate_committed_at(self.playhead_samples);
                self.latched_value = Some(start_val);
                self.phase = LaneWritePhase::OverwritingPass;
                self.begin_or_continue_pass(false, self.playhead_samples, start_val);
            }
        }
    }

    pub fn advance_playhead(&mut self, target_samples: u64) -> Result<f64, AutomationModeError> {
        if target_samples < self.playhead_samples {
            return Err(AutomationModeError::PlayheadRegression {
                current_samples: self.playhead_samples,
                requested_samples: target_samples,
            });
        }
        self.playhead_samples = target_samples;
        if !self.transport_running {
            return Ok(self.evaluate_committed_at(target_samples));
        }

        if let Some(ramp) = self.return_ramp {
            let (still_ramping, sampled) = self.sample_return_ramp(ramp, target_samples);
            self.record_pass_sample(target_samples, sampled);
            if !still_ramping {
                self.return_ramp = None;
                self.finalize_active_pass();
                self.phase = LaneWritePhase::ArmedWaitingTouch;
            }
            return Ok(self.evaluate_live_output(target_samples));
        }

        match self.phase {
            LaneWritePhase::Touching => {
                if let Some(session) = self.active_touch {
                    let stored = if self.config.mode == AutomationWriteMode::Trim {
                        session.trim_offset
                    } else {
                        session.current_value
                    };
                    self.record_pass_sample(target_samples, stored);
                }
            }
            LaneWritePhase::Latched => {
                if self.config.mode == AutomationWriteMode::Trim {
                    if let Some(offset) = self.latched_trim_offset {
                        self.record_pass_sample(target_samples, offset);
                    }
                } else if let Some(val) = self.latched_value {
                    self.record_pass_sample(target_samples, val);
                }
            }
            LaneWritePhase::OverwritingPass => {
                if let Some(val) = self.latched_value {
                    self.record_pass_sample(target_samples, val);
                }
            }
            LaneWritePhase::Idle
            | LaneWritePhase::Reading
            | LaneWritePhase::ArmedWaitingTouch
            | LaneWritePhase::ReturningToCurve => {}
        }

        Ok(self.evaluate_live_output(target_samples))
    }

    pub fn touch_down(
        &mut self,
        controller_id: ControllerId,
        value_or_delta: f64,
    ) -> Result<TouchArbitrationDecision, AutomationModeError> {
        if !value_or_delta.is_finite() {
            return Err(AutomationModeError::NonFiniteInput {
                value: value_or_delta,
            });
        }
        let incoming = match self.controllers.get(&controller_id).copied() {
            Some(desc) => desc,
            None => {
                return Err(AutomationModeError::ControllerNotRegistered { controller_id });
            }
        };
        if !self.transport_running {
            return Ok(TouchArbitrationDecision::Ignored {
                active_controller_id: None,
                reason: ArbitrationRejectReason::TransportNotRunning,
            });
        }
        if self.config.mode == AutomationWriteMode::Read {
            return Ok(TouchArbitrationDecision::Ignored {
                active_controller_id: None,
                reason: ArbitrationRejectReason::ModeIsReadOnly,
            });
        }

        self.touch_sequence_counter = self.touch_sequence_counter.saturating_add(1);
        let seq = self.touch_sequence_counter;
        let normalized_input = self.normalize_controller_input(value_or_delta);

        if let Some(active) = self.active_touch
            && active.controller_id != controller_id
        {
            let active_desc = self.controllers.get(&active.controller_id).copied().ok_or(
                AutomationModeError::ControllerNotRegistered {
                    controller_id: active.controller_id,
                },
            )?;
            match self.config.arbitration_policy {
                ConflictArbitrationPolicy::RejectOnConflict => {
                    return Err(AutomationModeError::ControllerConflict {
                        active_controller_id: active.controller_id,
                        incoming_controller_id: controller_id,
                    });
                }
                ConflictArbitrationPolicy::FirstTouchLock => {
                    self.held_controllers.insert(
                        controller_id,
                        HeldControllerInput {
                            value_or_delta: normalized_input,
                            touch_sequence: seq,
                        },
                    );
                    return Ok(TouchArbitrationDecision::Ignored {
                        active_controller_id: Some(active.controller_id),
                        reason: ArbitrationRejectReason::LockedByFirstTouch,
                    });
                }
                ConflictArbitrationPolicy::PriorityThenLatestTouch => {
                    let wins = incoming.priority > active_desc.priority
                        || (incoming.priority == active_desc.priority
                            && (seq > active.touch_sequence
                                || (seq == active.touch_sequence && incoming.id < active_desc.id)));
                    if !wins {
                        self.held_controllers.insert(
                            controller_id,
                            HeldControllerInput {
                                value_or_delta: normalized_input,
                                touch_sequence: seq,
                            },
                        );
                        return Ok(TouchArbitrationDecision::Ignored {
                            active_controller_id: Some(active.controller_id),
                            reason: ArbitrationRejectReason::LowerPriorityThanActive,
                        });
                    }
                }
                ConflictArbitrationPolicy::LastTouchWins => {}
            }
        }

        let preempted = self
            .active_touch
            .map(|s| s.controller_id)
            .filter(|&id| id != controller_id);

        self.held_controllers.insert(
            controller_id,
            HeldControllerInput {
                value_or_delta: normalized_input,
                touch_sequence: seq,
            },
        );
        self.apply_active_controller_session(controller_id, seq, normalized_input);

        Ok(TouchArbitrationDecision::Granted {
            controller_id,
            preempted,
        })
    }

    pub fn move_controller(
        &mut self,
        controller_id: ControllerId,
        value_or_delta: f64,
    ) -> Result<Option<f64>, AutomationModeError> {
        if !value_or_delta.is_finite() {
            return Err(AutomationModeError::NonFiniteInput {
                value: value_or_delta,
            });
        }
        if !self.controllers.contains_key(&controller_id) {
            return Err(AutomationModeError::ControllerNotRegistered { controller_id });
        }
        let normalized_input = self.normalize_controller_input(value_or_delta);
        let held = match self.held_controllers.get_mut(&controller_id) {
            Some(entry) => entry,
            None => {
                return Err(AutomationModeError::TouchNotHeld { controller_id });
            }
        };
        held.value_or_delta = normalized_input;

        if let Some(mut session) = self.active_touch
            && session.controller_id == controller_id
        {
            if self.config.mode == AutomationWriteMode::Trim {
                session.trim_offset = normalized_input;
                let base = self.evaluate_committed_at(self.playhead_samples);
                session.current_value = self.config.clamp_value(base + normalized_input);
                self.latched_trim_offset = Some(normalized_input);
                self.record_pass_sample(self.playhead_samples, normalized_input);
            } else {
                session.current_value = normalized_input;
                self.latched_value = Some(normalized_input);
                self.record_pass_sample(self.playhead_samples, normalized_input);
            }
            self.active_touch = Some(session);
            return Ok(Some(self.evaluate_live_output(self.playhead_samples)));
        }

        Ok(None)
    }

    pub fn touch_up(&mut self, controller_id: ControllerId) -> Result<(), AutomationModeError> {
        if !self.controllers.contains_key(&controller_id) {
            return Err(AutomationModeError::ControllerNotRegistered { controller_id });
        }
        if self.held_controllers.remove(&controller_id).is_none() {
            return Err(AutomationModeError::TouchNotHeld { controller_id });
        }

        let was_active = self
            .active_touch
            .is_some_and(|session| session.controller_id == controller_id);
        if !was_active {
            return Ok(());
        }

        let released_session = self.active_touch.take();

        if let Some((next_id, next_held)) = self.select_fallback_held_controller() {
            self.apply_active_controller_session(
                next_id,
                next_held.touch_sequence,
                next_held.value_or_delta,
            );
            return Ok(());
        }

        if !self.transport_running {
            self.phase = LaneWritePhase::Idle;
            return Ok(());
        }

        match self.config.mode {
            AutomationWriteMode::Read => {
                self.phase = LaneWritePhase::Reading;
            }
            AutomationWriteMode::Touch => {
                if let Some(session) = released_session {
                    self.begin_return_ramp(session.current_value, false);
                }
            }
            AutomationWriteMode::Latch => {
                if let Some(session) = released_session {
                    self.latched_value = Some(session.current_value);
                }
                self.phase = LaneWritePhase::Latched;
            }
            AutomationWriteMode::Write => {
                if let Some(session) = released_session {
                    self.latched_value = Some(session.current_value);
                }
                self.phase = LaneWritePhase::OverwritingPass;
            }
            AutomationWriteMode::Trim => {
                if let Some(session) = released_session {
                    match self.config.trim_release_behavior {
                        TrimReleaseBehavior::ReturnToZeroOffset => {
                            self.begin_return_ramp(session.trim_offset, true);
                        }
                        TrimReleaseBehavior::HoldOffsetUntilStop => {
                            self.latched_trim_offset = Some(session.trim_offset);
                            self.phase = LaneWritePhase::Latched;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn stop_transport_and_commit(&mut self) -> Result<CommitSummary, AutomationModeError> {
        let mode_before_stop = self.config.mode;

        if self.transport_running {
            if let Some(ramp) = self.return_ramp.take() {
                let (_, sampled) = self.sample_return_ramp(ramp, self.playhead_samples);
                self.record_pass_sample(self.playhead_samples, sampled);
            } else if let Some(session) = self.active_touch {
                let stored = if self.config.mode == AutomationWriteMode::Trim {
                    session.trim_offset
                } else {
                    session.current_value
                };
                self.record_pass_sample(self.playhead_samples, stored);
            } else if self.phase == LaneWritePhase::Latched {
                if self.config.mode == AutomationWriteMode::Trim {
                    if let Some(offset) = self.latched_trim_offset {
                        self.record_pass_sample(self.playhead_samples, offset);
                    }
                } else if let Some(val) = self.latched_value {
                    self.record_pass_sample(self.playhead_samples, val);
                }
            } else if self.phase == LaneWritePhase::OverwritingPass
                && let Some(val) = self.latched_value
            {
                self.record_pass_sample(self.playhead_samples, val);
            }
        }

        self.finalize_active_pass();
        self.transport_running = false;
        self.active_touch = None;
        self.held_controllers.clear();
        self.latched_value = None;
        self.latched_trim_offset = None;
        self.return_ramp = None;
        self.phase = LaneWritePhase::Idle;

        let passes = std::mem::take(&mut self.completed_passes);
        let mut committed_ranges = Vec::with_capacity(passes.len());
        let mut raw_point_count = 0usize;
        let mut written_point_count = 0usize;

        for pass in passes {
            if pass.captured_points.is_empty() {
                continue;
            }
            committed_ranges.push((pass.start_samples, pass.end_samples));
            if pass.is_trim_pass {
                let (raw_len, kept_len) = self.commit_trim_pass(&pass);
                raw_point_count = raw_point_count.saturating_add(raw_len);
                written_point_count = written_point_count.saturating_add(kept_len);
            } else {
                let (raw_len, kept_len) = self.commit_absolute_pass(&pass);
                raw_point_count = raw_point_count.saturating_add(raw_len);
                written_point_count = written_point_count.saturating_add(kept_len);
            }
        }

        if self.config.mode == AutomationWriteMode::Write {
            self.config.mode = match self.config.write_post_stop_fallback {
                WritePostStopFallback::ToTouch => AutomationWriteMode::Touch,
                WritePostStopFallback::ToLatch => AutomationWriteMode::Latch,
                WritePostStopFallback::ToRead => AutomationWriteMode::Read,
                WritePostStopFallback::StayWrite => AutomationWriteMode::Write,
            };
        }

        let thinned_point_count = raw_point_count.saturating_sub(written_point_count);
        Ok(CommitSummary {
            lane_id: self.config.lane_id,
            mode_before_stop,
            mode_after_stop: self.config.mode,
            committed_ranges,
            raw_point_count,
            written_point_count,
            thinned_point_count,
            total_lane_points: self.baseline_points.len(),
        })
    }

    pub fn evaluate_committed_at(&self, pos_samples: u64) -> f64 {
        evaluate_map_curve(
            &self.baseline_points,
            pos_samples,
            self.config.default_value,
        )
    }

    pub fn evaluate_live_output(&self, pos_samples: u64) -> f64 {
        if !self.transport_running {
            return self.evaluate_committed_at(pos_samples);
        }
        if let Some(ramp) = self.return_ramp {
            let (_, sampled) = self.sample_return_ramp(ramp, pos_samples);
            if ramp.is_trim_offset {
                let base = self.evaluate_committed_at(pos_samples);
                return self.config.clamp_value(base + sampled);
            }
            return self.config.clamp_value(sampled);
        }
        if let Some(session) = self.active_touch {
            if self.config.mode == AutomationWriteMode::Trim {
                let base = self.evaluate_committed_at(pos_samples);
                return self.config.clamp_value(base + session.trim_offset);
            }
            return self.config.clamp_value(session.current_value);
        }
        if self.phase == LaneWritePhase::Latched {
            if self.config.mode == AutomationWriteMode::Trim {
                if let Some(offset) = self.latched_trim_offset {
                    let base = self.evaluate_committed_at(pos_samples);
                    return self.config.clamp_value(base + offset);
                }
            } else if let Some(val) = self.latched_value {
                return self.config.clamp_value(val);
            }
        }
        if self.phase == LaneWritePhase::OverwritingPass
            && let Some(val) = self.latched_value
        {
            return self.config.clamp_value(val);
        }
        self.evaluate_committed_at(pos_samples)
    }

    pub fn committed_points(&self) -> Vec<AutomationPoint> {
        self.baseline_points
            .iter()
            .map(|(&position_samples, &value)| AutomationPoint {
                position_samples,
                value,
            })
            .collect()
    }

    pub fn snapshot(&self) -> LaneSnapshot {
        let mut pending_point_count = self
            .active_pass
            .as_ref()
            .map_or(0, |p| p.captured_points.len());
        for pass in &self.completed_passes {
            pending_point_count = pending_point_count.saturating_add(pass.captured_points.len());
        }
        let active_trim_offset = if let Some(ramp) = self.return_ramp
            && ramp.is_trim_offset
        {
            self.sample_return_ramp(ramp, self.playhead_samples).1
        } else if let Some(session) = self.active_touch
            && self.config.mode == AutomationWriteMode::Trim
        {
            session.trim_offset
        } else if self.config.mode == AutomationWriteMode::Trim {
            match self.latched_trim_offset {
                Some(offset) => offset,
                None => 0.0,
            }
        } else {
            0.0
        };
        LaneSnapshot {
            lane_id: self.config.lane_id,
            mode: self.config.mode,
            phase: self.phase,
            transport_running: self.transport_running,
            playhead_samples: self.playhead_samples,
            active_controller: self.active_touch.map(|s| s.controller_id),
            latched_value: self.latched_value,
            active_trim_offset,
            pending_point_count,
            committed_point_count: self.baseline_points.len(),
        }
    }

    fn normalize_controller_input(&self, value_or_delta: f64) -> f64 {
        if self.config.mode == AutomationWriteMode::Trim {
            let max_span = self.config.max_value - self.config.min_value;
            value_or_delta.clamp(-max_span, max_span)
        } else {
            self.config.clamp_value(value_or_delta)
        }
    }

    fn apply_active_controller_session(
        &mut self,
        controller_id: ControllerId,
        touch_sequence: u64,
        normalized_input: f64,
    ) {
        self.return_ramp = None;
        let is_trim = self.config.mode == AutomationWriteMode::Trim;
        let (current_value, trim_offset, pass_sample) = if is_trim {
            let base = self.evaluate_committed_at(self.playhead_samples);
            let combined = self.config.clamp_value(base + normalized_input);
            self.latched_trim_offset = Some(normalized_input);
            (combined, normalized_input, normalized_input)
        } else {
            self.latched_value = Some(normalized_input);
            (normalized_input, 0.0, normalized_input)
        };
        self.active_touch = Some(ActiveTouchSession {
            controller_id,
            touch_sequence,
            current_value,
            trim_offset,
        });
        self.phase = LaneWritePhase::Touching;
        self.begin_or_continue_pass(is_trim, self.playhead_samples, pass_sample);
    }

    fn select_fallback_held_controller(&self) -> Option<(ControllerId, HeldControllerInput)> {
        let mut best: Option<(ControllerId, ControllerDescriptor, HeldControllerInput)> = None;
        for (&id, &held) in &self.held_controllers {
            let desc = match self.controllers.get(&id).copied() {
                Some(d) => d,
                None => continue,
            };
            let is_better = match best {
                None => true,
                Some((best_id, best_desc, best_held)) => match self.config.arbitration_policy {
                    ConflictArbitrationPolicy::FirstTouchLock => {
                        held.touch_sequence < best_held.touch_sequence
                    }
                    ConflictArbitrationPolicy::LastTouchWins => {
                        held.touch_sequence > best_held.touch_sequence
                            || (held.touch_sequence == best_held.touch_sequence
                                && desc.priority > best_desc.priority)
                    }
                    ConflictArbitrationPolicy::PriorityThenLatestTouch
                    | ConflictArbitrationPolicy::RejectOnConflict => {
                        desc.priority > best_desc.priority
                            || (desc.priority == best_desc.priority
                                && (held.touch_sequence > best_held.touch_sequence
                                    || (held.touch_sequence == best_held.touch_sequence
                                        && id < best_id)))
                    }
                },
            };
            if is_better {
                best = Some((id, desc, held));
            }
        }
        best.map(|(id, _, held)| (id, held))
    }

    fn begin_return_ramp(&mut self, start_value_or_offset: f64, is_trim_offset: bool) {
        let duration = self.config.return_slope.duration_samples;
        let target_now = if is_trim_offset {
            0.0
        } else {
            self.evaluate_committed_at(self.playhead_samples)
        };
        if duration == 0
            || (start_value_or_offset - target_now).abs()
                <= self.config.return_slope.snap_epsilon + FLOAT_TOLERANCE
        {
            self.record_pass_sample(self.playhead_samples, target_now);
            self.return_ramp = None;
            self.finalize_active_pass();
            self.phase = LaneWritePhase::ArmedWaitingTouch;
            return;
        }
        let end_samples = self.playhead_samples.saturating_add(duration);
        self.return_ramp = Some(ReturnRampState {
            start_samples: self.playhead_samples,
            end_samples,
            start_value_or_offset,
            curve: self.config.return_slope.curve,
            is_trim_offset,
        });
        self.phase = LaneWritePhase::ReturningToCurve;
    }

    fn sample_return_ramp(&self, ramp: ReturnRampState, pos_samples: u64) -> (bool, f64) {
        let target = if ramp.is_trim_offset {
            0.0
        } else {
            self.evaluate_committed_at(pos_samples)
        };
        if pos_samples >= ramp.end_samples || ramp.end_samples <= ramp.start_samples {
            return (false, target);
        }
        let elapsed = pos_samples.saturating_sub(ramp.start_samples) as f64;
        let total = (ramp.end_samples - ramp.start_samples) as f64;
        let factor = evaluate_return_factor(elapsed / total, ramp.curve);
        let value = target + (ramp.start_value_or_offset - target) * factor;
        if (value - target).abs() <= self.config.return_slope.snap_epsilon + FLOAT_TOLERANCE {
            return (false, target);
        }
        (true, value)
    }

    fn begin_or_continue_pass(&mut self, is_trim_pass: bool, pos_samples: u64, value: f64) {
        let same_kind = self
            .active_pass
            .as_ref()
            .is_some_and(|p| p.is_trim_pass == is_trim_pass);
        if !same_kind {
            self.finalize_active_pass();
            self.active_pass = Some(PendingWritePass {
                start_samples: pos_samples,
                end_samples: pos_samples,
                is_trim_pass,
                captured_points: vec![AutomationPoint {
                    position_samples: pos_samples,
                    value,
                }],
            });
        } else {
            self.record_pass_sample(pos_samples, value);
        }
    }

    fn record_pass_sample(&mut self, pos_samples: u64, value: f64) {
        if let Some(pass) = self.active_pass.as_mut() {
            if pos_samples > pass.end_samples {
                pass.end_samples = pos_samples;
            }
            if let Some(last) = pass.captured_points.last_mut()
                && last.position_samples == pos_samples
            {
                last.value = value;
                return;
            }
            pass.captured_points.push(AutomationPoint {
                position_samples: pos_samples,
                value,
            });
        }
    }

    fn finalize_active_pass(&mut self) {
        if let Some(pass) = self.active_pass.take()
            && !pass.captured_points.is_empty()
        {
            self.completed_passes.push(pass);
        }
    }

    fn commit_absolute_pass(&mut self, pass: &PendingWritePass) -> (usize, usize) {
        let raw_len = pass.captured_points.len();
        let thinned = thin_automation_points(
            &pass.captured_points,
            self.config.thinning_value_epsilon,
            self.config.thinning_min_interval_samples,
        );
        let kept_len = thinned.len();
        let stale_keys: Vec<u64> = self
            .baseline_points
            .range(pass.start_samples..=pass.end_samples)
            .map(|(&pos, _)| pos)
            .collect();
        for key in stale_keys {
            self.baseline_points.remove(&key);
        }
        for point in thinned {
            self.baseline_points
                .insert(point.position_samples, self.config.clamp_value(point.value));
        }
        (raw_len, kept_len)
    }

    fn commit_trim_pass(&mut self, pass: &PendingWritePass) -> (usize, usize) {
        let trim_curve = deduplicate_sorted_points(&pass.captured_points);
        let mut sample_positions = BTreeSet::new();
        for (&pos, _) in self
            .baseline_points
            .range(pass.start_samples..=pass.end_samples)
        {
            sample_positions.insert(pos);
        }
        for point in &trim_curve {
            sample_positions.insert(point.position_samples);
        }
        let mut baked = Vec::with_capacity(sample_positions.len());
        for pos in sample_positions {
            let base = self.evaluate_committed_at(pos);
            let offset = evaluate_vec_curve(&trim_curve, pos, 0.0);
            baked.push(AutomationPoint {
                position_samples: pos,
                value: self.config.clamp_value(base + offset),
            });
        }
        let raw_len = baked.len();
        let thinned = thin_automation_points(
            &baked,
            self.config.thinning_value_epsilon,
            self.config.thinning_min_interval_samples,
        );
        let kept_len = thinned.len();
        let stale_keys: Vec<u64> = self
            .baseline_points
            .range(pass.start_samples..=pass.end_samples)
            .map(|(&pos, _)| pos)
            .collect();
        for key in stale_keys {
            self.baseline_points.remove(&key);
        }
        for point in thinned {
            self.baseline_points
                .insert(point.position_samples, point.value);
        }
        (raw_len, kept_len)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AutomationControllerRack {
    lanes: BTreeMap<LaneId, AutomationLaneMachine>,
    global_controllers: BTreeMap<ControllerId, ControllerDescriptor>,
}

impl AutomationControllerRack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_lane(
        &mut self,
        config: AutomationLaneConfig,
        baseline: &[AutomationPoint],
    ) -> Result<(), AutomationModeError> {
        let lane_id = config.lane_id;
        if self.lanes.contains_key(&lane_id) {
            return Err(AutomationModeError::DuplicateLane { lane_id });
        }
        let mut machine = AutomationLaneMachine::new(config, baseline)?;
        for &desc in self.global_controllers.values() {
            machine.register_controller(desc)?;
        }
        self.lanes.insert(lane_id, machine);
        Ok(())
    }

    pub fn register_global_controller(
        &mut self,
        descriptor: ControllerDescriptor,
    ) -> Result<(), AutomationModeError> {
        if self.global_controllers.contains_key(&descriptor.id) {
            return Err(AutomationModeError::DuplicateController {
                controller_id: descriptor.id,
            });
        }
        for lane in self.lanes.values_mut() {
            lane.register_controller(descriptor)?;
        }
        self.global_controllers.insert(descriptor.id, descriptor);
        Ok(())
    }

    pub fn lane(&self, lane_id: LaneId) -> Result<&AutomationLaneMachine, AutomationModeError> {
        self.lanes
            .get(&lane_id)
            .ok_or(AutomationModeError::LaneNotFound { lane_id })
    }

    pub fn lane_mut(
        &mut self,
        lane_id: LaneId,
    ) -> Result<&mut AutomationLaneMachine, AutomationModeError> {
        self.lanes
            .get_mut(&lane_id)
            .ok_or(AutomationModeError::LaneNotFound { lane_id })
    }

    pub fn start_all(&mut self, start_samples: u64) -> Result<(), AutomationModeError> {
        for lane in self.lanes.values_mut() {
            lane.start_transport(start_samples)?;
        }
        Ok(())
    }

    pub fn advance_all(
        &mut self,
        target_samples: u64,
    ) -> Result<BTreeMap<LaneId, f64>, AutomationModeError> {
        let mut outputs = BTreeMap::new();
        for (&lane_id, lane) in &mut self.lanes {
            let val = lane.advance_playhead(target_samples)?;
            outputs.insert(lane_id, val);
        }
        Ok(outputs)
    }

    pub fn stop_and_commit_all(
        &mut self,
    ) -> Result<BTreeMap<LaneId, CommitSummary>, AutomationModeError> {
        let mut summaries = BTreeMap::new();
        for (&lane_id, lane) in &mut self.lanes {
            let summary = lane.stop_transport_and_commit()?;
            summaries.insert(lane_id, summary);
        }
        Ok(summaries)
    }
}
